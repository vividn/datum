//! Regression tests for `datum retime` quick-id resolution (da-obes).
//!
//! Before da-obes, `retime` resolved its positional through
//! `resolve_quickid_single`, which never split on commas. So vividn's
//! repro `retime '_,__'` errored with `Entry not found: _,__` even
//! though `get '_,__'` happily showed both rows. retime now routes the
//! default (non-bulk-filter) path through the same comma-aware
//! `resolve_batch` helper that get/del/update share, applying the shift
//! to every resolved entry.

use crate::common;

use common::run_cli;
use datum_core::test_util::{entry_builder, fresh_db};
use jiff::{SignedDuration, Timestamp};
use serde_json::json;

fn utc(s: &str) -> Timestamp {
    datum_parse::time::parse_utc(s).unwrap()
}

/// A point at `at` (RFC 3339) carrying the zone `tz`, and its hid.
fn point_in(db: &datum_core::db::Db, field: &str, at: &str, tz: &str) -> String {
    let t = datum_core::time::DatumTime::from_utc_and_tz(utc(at), tz).unwrap();
    let e = entry_builder(field).time_start(t).state(json!(1));
    e.insert(db).hid.to_string()
}

fn time_of(db: &datum_core::db::Db, hid: &str) -> datum_core::time::DatumTime {
    db.get_entry(hid).unwrap().at.unwrap()
}

/// da-jix52: on an entry at 2026-10-05 09:15 (Berlin), `retime <hid> 1040`
/// gives 10:40 on THAT day — not 1040 minutes later, and not 10:40 today —
/// and `+5` gives 09:20. The entry's own zone is what its day is read in, so
/// the host's does not matter. A positional alone reads from the entry; a
/// time flag reads from now (da-1f9d5), unless `-r`.
#[test]
fn retime_positional_and_t_are_read_from_the_entrys_own_time() {
    // 09:15 in Berlin (+02:00), retimed by `argv` in a database of its own.
    let retimed = |argv: &[&str]| {
        let db = fresh_db();
        let hid = point_in(&db, "coffee", "2026-10-05T07:15:00Z", "Europe/Berlin");
        run_cli(&[&["retime", &hid][..], argv].concat(), &db).unwrap();
        time_of(&db, &hid)
    };
    for (argv, want) in [
        (&["1040"][..], "2026-10-05T08:40:00Z"),
        (&["+5"], "2026-10-05T07:20:00Z"),
        (&["-1h"], "2026-10-05T06:15:00Z"),
        // da-ciajj: the sign is every unit's — these were 06:45, -60 + 30.
        (&["-1h30m"], "2026-10-05T05:45:00Z"),
        (&["-1h 30m"], "2026-10-05T05:45:00Z"),
        (&["-1:30"], "2026-10-05T05:45:00Z"),
        (&["-r", "-t", "-1h30m"], "2026-10-05T05:45:00Z"),
        (&["-r", "-t", "+5"], "2026-10-05T07:20:00Z"),
        (&["+1h30m"], "2026-10-05T08:45:00Z"),
        (&["yesterday 10am"], "2026-10-04T08:00:00Z"),
    ] {
        let after = retimed(argv);
        assert_eq!(after.timestamp(), utc(want), "{argv:?}");
        assert_eq!(after.timezone(), Some("Europe/Berlin"));
    }
    // A day word alone is that day, whole, as `occur -t yesterday` logs it.
    let after = retimed(&["yesterday"]);
    assert_eq!(after.timestamp(), utc("2026-10-03T22:00:00Z"));
    assert_eq!(after.uncertainty.as_deref(), Some("P1D"));
}

/// da-1f9d5 (vividn, 2026-11-15: «retime -tttt should be absolute not
/// relative (ie relative to now rather than relative to the occur time).
/// Only with -rtttt should it be relative (or without flags and -3
/// minutes)»): on an entry at 14:00 yesterday, now 18:00, a time flag reads
/// from now, in the zone a log's is (the `timezone` field's here), `-r`
/// makes it a shift of the entry's time, and a positional alone reads from
/// the entry. A day alone keeps the entry's clock (da-bjxr6).
#[test]
fn retime_flags_read_from_now_and_r_or_a_positional_from_the_entry() {
    use datum_parse::time::clock::{install, uninstall, MockClock};
    let now = datum_core::time::DatumTime::from_utc_and_tz(
        "2026-11-10T18:00:00Z".parse::<jiff::Timestamp>().unwrap(),
        "UTC",
    );
    let prev = install(std::sync::Arc::new(MockClock::new(now.unwrap())));
    let retimed = |argv: &[&str]| {
        let db = fresh_db();
        run_cli(
            &["switch", "timezone", "UTC", "-t", "2026-11-01T00:00"],
            &db,
        )
        .unwrap();
        let hid = point_in(&db, "coffee", "2026-11-09T14:00:00Z", "UTC");
        run_cli(&[&["retime", &hid][..], argv].concat(), &db).unwrap();
        time_of(&db, &hid)
    };
    let cases = [
        (&["-qqq"][..], "2026-11-10T17:45:00Z"),
        (&["-tttt"], "2026-11-10T17:57:00Z"),
        (&["-t", "10:40"], "2026-11-10T10:40:00Z"),
        (&["-y", "-t", "9"], "2026-11-09T09:00:00Z"),
        (&["-yy"], "2026-11-08T14:00:00Z"),
        (&["-rqqq"], "2026-11-09T13:45:00Z"),
        (&["-r", "-qqq"], "2026-11-09T13:45:00Z"),
        (&["-rtttt"], "2026-11-09T13:57:00Z"),
        (&["-ryy"], "2026-11-07T14:00:00Z"),
        (&["-3"], "2026-11-09T13:57:00Z"),
        (&["1040"], "2026-11-09T10:40:00Z"),
    ];
    let got: Vec<_> = cases.iter().map(|(argv, _)| retimed(argv)).collect();
    let whole = retimed(&["-yD"]);
    uninstall();
    if let Some(p) = prev {
        install(p);
    }
    for ((argv, want), after) in cases.iter().zip(got) {
        assert_eq!(after.timestamp(), utc(want), "{argv:?}");
    }
    assert_eq!(whole.timestamp(), utc("2026-11-09T00:00:00Z"));
    assert_eq!(whole.uncertainty.as_deref(), Some("P1D"));
}

/// da-fdc7o: `update <hid> at=T` reads T as `retime <hid> T` does,
/// which is `-t`'s grammar whole. An unsigned duration (`30m`, `90`) is
/// refused in `-t`'s words and the entry stays put: it used to move the
/// entry that much LATER. The rest land where they did at 38539b02.
#[test]
fn update_at_reads_its_value_as_retime_does() {
    let start = "2026-10-05T07:15:00Z";
    // 09:15 in Berlin, then `verb <hid> arg`: where it lands, or the refusal.
    let after = |verb: &str, arg: &str| {
        let db = fresh_db();
        let hid = point_in(&db, "coffee", start, "Europe/Berlin");
        // `--` keeps retime's `-5m` a word; after it update's key would be
        // one too (da-gqy3b), so update's comes without it.
        let dd = if verb == "retime" { "--" } else { "" };
        let argv: Vec<&str> = [verb, &hid, dd, arg]
            .into_iter()
            .filter(|w| !w.is_empty())
            .collect();
        let ran = run_cli(&argv, &db).map_err(|e| e.to_string());
        let at = time_of(&db, &hid).timestamp();
        assert!(
            ran.is_ok() || at == utc(start),
            "{verb} {arg}: refused, yet moved"
        );
        ran.map(|()| at)
    };
    for (token, want) in [
        ("-5m", Some("2026-10-05T07:10:00Z")),
        ("+1h", Some("2026-10-05T08:15:00Z")),
        ("-30s", Some("2026-10-05T07:14:30Z")),
        ("-1h30m", Some("2026-10-05T05:45:00Z")),
        ("+90m", Some("2026-10-05T08:45:00Z")),
        ("-1.5h", Some("2026-10-05T05:45:00Z")),
        ("-1d", Some("2026-10-04T07:15:00Z")),
        ("+3H", None),
        ("-5", Some("2026-10-05T07:10:00Z")),
        ("+5", Some("2026-10-05T07:20:00Z")),
        ("-30 minutes", Some("2026-10-05T06:45:00Z")),
        ("11:00", Some("2026-10-05T09:00:00Z")),
        ("8", Some("2026-10-05T06:00:00Z")),
        ("5pm", Some("2026-10-05T15:00:00Z")),
        ("+5x", None),
        ("now", Some(start)),
        ("2026-10-01T10:00:00Z", Some("2026-10-01T10:00:00Z")),
        ("2026-10-01T10:00:00+02:00", Some("2026-10-01T08:00:00Z")),
        ("30m", None),
        ("90", None),
        ("1h", None),
        ("PT30M", None),
        ("1.5", None),
    ] {
        // A refused `at=` says what `-t` says, and why the name is taken.
        let reason = format!(". {}", datum_core::entry::AT_RESERVED);
        let plain = |e: String| e.trim_end_matches(&reason).to_string();
        for key in ["at", "at"] {
            let updated = after("update", &format!("{key}={token}")).map_err(plain);
            assert_eq!(updated, after("retime", token), "{key}={token}");
        }
        let updated = after("update", &format!("at={token}")).map_err(plain);
        assert_eq!(updated.ok(), want.map(utc), "{token}");
    }
}

/// da-jix52: a comma list resolves each entry against its own time — two
/// entries on two days, in two zones, each go to 10:40 on their own day.
#[test]
fn retime_batch_reads_each_entry_from_its_own_time() {
    let db = fresh_db();
    let berlin = point_in(&db, "coffee", "2026-10-05T07:15:00Z", "Europe/Berlin");
    // 23:30 on Oct 1 in Tokyo, which is still Oct 1 in UTC and in Berlin.
    let tokyo = point_in(&db, "tea", "2026-10-01T14:30:00Z", "Asia/Tokyo");

    run_cli(&["retime", &format!("{berlin},{tokyo}"), "1040"], &db).unwrap();

    assert_eq!(
        time_of(&db, &berlin).timestamp(),
        utc("2026-10-05T08:40:00Z")
    );
    assert_eq!(
        time_of(&db, &tokyo).timestamp(),
        utc("2026-10-01T01:40:00Z")
    );
    assert_eq!(time_of(&db, &tokyo).timezone(), Some("Asia/Tokyo"));

    // The bulk filter is the same path: every row from its own time.
    run_cli(&["retime", "--field", "tea", "-r", "-t", "+5"], &db).unwrap();
    assert_eq!(
        time_of(&db, &tokyo).timestamp(),
        utc("2026-10-01T01:45:00Z")
    );
    assert_eq!(
        time_of(&db, &berlin).timestamp(),
        utc("2026-10-05T08:40:00Z")
    );
}

/// A relative time states no clock time, so the entry's uncertainty rides
/// along as it did under the old minutes shift; a clock time replaces it.
#[test]
fn retime_relative_time_keeps_the_uncertainty_a_clock_time_replaces() {
    let db = fresh_db();
    let mut t = datum_core::time::DatumTime::from_utc_and_tz(
        "2026-10-05T07:15:00Z".parse::<jiff::Timestamp>().unwrap(),
        "Europe/Berlin",
    )
    .unwrap();
    t.uncertainty = Some("PT150S".into());
    let hid = entry_builder("coffee").time_start(t).insert(&db).hid;

    run_cli(&["retime", &hid, "+5"], &db).unwrap();
    let after = time_of(&db, &hid);
    assert_eq!(after.timestamp(), utc("2026-10-05T07:20:00Z"));
    assert_eq!(after.uncertainty.as_deref(), Some("PT150S"));

    run_cli(&["retime", &hid, "1040"], &db).unwrap();
    assert_eq!(time_of(&db, &hid).uncertainty, None);
}

/// da-471ai: `-r -y` is the day before with the clock kept, on both of
/// Berlin's DST nights. 2026-10-25 is 25 h long and 2026-03-29 is 23, so a
/// day taken as 24 h left 23:30 at 00:30 on the same date, or at 22:30.
#[test]
fn retime_relative_day_is_a_calendar_day_beside_a_dst_change() {
    // 23:30 on the day before each change, and 23:30 on the day of it.
    let nights = [
        ("2026-10-24T21:30:00Z", "2026-10-25T22:30:00Z"),
        ("2026-03-28T22:30:00Z", "2026-03-29T21:30:00Z"),
    ];
    for (eve, night) in nights {
        for (from, argv, want, plus) in [
            (night, &["-r", "-y"][..], eve, 0),
            (night, &["-r", "-d", "-1"], eve, 0),
            (eve, &["-r", "-d", "+1"], night, 0),
            (night, &["-r", "-y", "-t", "+5"], eve, 5),
        ] {
            let db = fresh_db();
            let hid = point_in(&db, "coffee", from, "Europe/Berlin");
            run_cli(&[&["retime", &hid][..], argv].concat(), &db).unwrap();
            let after = time_of(&db, &hid);
            let want = utc(want) + SignedDuration::from_mins(plus);
            assert_eq!(after.timestamp(), want, "{from} {argv:?}");
            // The clock is kept: the day is not stripped to a whole one.
            assert_eq!(after.uncertainty, None, "{from} {argv:?}");
        }
        // The bulk filter is the same path: every row from its own time.
        let db = fresh_db();
        let hid = point_in(&db, "coffee", night, "Europe/Berlin");
        run_cli(&["retime", "--field", "coffee", "-r", "-y"], &db).unwrap();
        assert_eq!(time_of(&db, &hid).timestamp(), utc(eve));
    }
}

/// `-r` alone is no shift, not "now", and an absolute form under it is
/// still refused with nothing moved.
#[test]
fn retime_relative_refuses_absolute_forms_and_alone_moves_nothing() {
    let db = fresh_db();
    let at = "2026-10-05T07:15:00Z";
    let hid = point_in(&db, "coffee", at, "Europe/Berlin");

    run_cli(&["retime", &hid, "-r"], &db).unwrap();
    assert_eq!(time_of(&db, &hid).timestamp(), utc(at));

    // A relative day word is a shift like any other, and no shift states
    // how well the time is known.
    let mut t = time_of(&db, &hid);
    t.uncertainty = Some("PT150S".into());
    let known = entry_builder("tea").time_start(t).insert(&db).hid;
    for word in ["tomorrow", "yesterday"] {
        run_cli(&["retime", &known, "-r", "-t", word], &db).unwrap();
    }
    run_cli(&["retime", &known, "-r", "-q", "-t", "+5"], &db).unwrap();
    assert_eq!(time_of(&db, &known).timestamp(), utc(at));
    assert_eq!(time_of(&db, &known).uncertainty.as_deref(), Some("PT150S"));

    for (argv, says) in [
        (&["-t", "10:40"][..], "absolute clock-time forms"),
        (&["-t", "2026-10-01T10:00:00Z"], "absolute clock-time forms"),
        (&["-d", "2026-10-01"], "absolute date forms"),
        (&["-d", "monday"], "absolute date forms"),
        (&["-t", "monday"], "absolute date forms"),
    ] {
        let msg = run_cli(&[&["retime", &hid, "-r"][..], argv].concat(), &db)
            .unwrap_err()
            .to_string();
        assert!(msg.contains(says), "{argv:?}: {msg}");
        assert_eq!(time_of(&db, &hid).timestamp(), utc(at), "{argv:?} moved it");
    }
}

/// da-jix52: an unsigned number after the id is a clock time now, so the
/// old `retime <id> 30` (minutes) is refused with the way to write it,
/// rather than moving the entry somewhere unasked.
#[test]
fn retime_unsigned_number_is_a_clock_time_not_minutes() {
    let db = fresh_db();
    let at = "2026-10-05T07:15:00Z";
    let hid = point_in(&db, "coffee", at, "Europe/Berlin");

    let msg = run_cli(&["retime", &hid, "30"], &db)
        .unwrap_err()
        .to_string();
    assert!(msg.contains("use '+30' or '-30'"), "{msg}");
    assert_eq!(time_of(&db, &hid).timestamp(), utc(at), "nothing moved");
}

/// vividn's repro: `retime '_,__'` must shift BOTH the most-recent and
/// second-most-recent entries, not error on the literal comma string.
#[test]
fn retime_comma_underscore_shifts_all() {
    let db = fresh_db();
    // `__` (older) and `_` (most recent) by at.
    let older = entry_builder("coffee")
        .time_start_utc(utc("2024-01-01T08:00:00Z"))
        .state(json!(1))
        .insert(&db);
    let newer = entry_builder("mood")
        .time_start_utc(utc("2024-01-01T09:00:00Z"))
        .state(json!("ok"))
        .insert(&db);

    run_cli(&["retime", "_,__", "--offset", "1h"], &db).expect("retime '_,__' must resolve both");

    // hid is stable across a retime (slug is derived from at and
    // changes), so read each row back by hid.
    let after_newer = db.get_entry(newer.hid.as_str()).unwrap();
    let after_older = db.get_entry(older.hid.as_str()).unwrap();
    assert_eq!(
        after_newer.at.unwrap().timestamp(),
        utc("2024-01-01T10:00:00Z")
    );
    assert_eq!(
        after_older.at.unwrap().timestamp(),
        utc("2024-01-01T09:00:00Z")
    );
}

/// The same unification reaches explicit hid-prefix tokens: a
/// comma-joined pair shifts both named entries by the same amount.
#[test]
fn retime_comma_hid_prefixes_shift_both() {
    let db = fresh_db();
    let a = entry_builder("coffee")
        .time_start_utc(utc("2024-01-01T08:00:00Z"))
        .state(json!(1))
        .insert(&db);
    let b = entry_builder("mood")
        .time_start_utc(utc("2024-01-01T09:00:00Z"))
        .state(json!("ok"))
        .insert(&db);

    let pattern = format!("{},{}", &a.hid.as_str()[..4], &b.hid.as_str()[..4]);
    run_cli(&["retime", &pattern, "--offset", "30m"], &db).expect("retime by hid-prefix pair");

    let after_a = db.get_entry(a.hid.as_str()).unwrap();
    let after_b = db.get_entry(b.hid.as_str()).unwrap();
    assert_eq!(after_a.at.unwrap().timestamp(), utc("2024-01-01T08:30:00Z"));
    assert_eq!(after_b.at.unwrap().timestamp(), utc("2024-01-01T09:30:00Z"));
}

/// A single, unambiguous quick-id still resolves and shifts exactly one
/// entry — the comma path must not regress the scalar case.
#[test]
fn retime_single_quickid_unchanged() {
    let db = fresh_db();
    let only = entry_builder("coffee")
        .time_start_utc(utc("2024-01-01T08:00:00Z"))
        .state(json!(1))
        .insert(&db);

    run_cli(&["retime", only.hid.as_str(), "--offset", "1h"], &db).expect("single retime");

    let after = db.get_entry(only.hid.as_str()).unwrap();
    assert_eq!(after.at.unwrap().timestamp(), utc("2024-01-01T09:00:00Z"));
}

/// da_he4rvtji: a shift to a day no typed time may have is refused, naming
/// the entry and where it would land, and nothing of the list is stored.
#[test]
fn retime_past_the_calendar_is_refused_by_name() {
    let db = fresh_db();
    let far = point_in(&db, "tea", "-9000-01-01T08:00:00Z", "UTC");
    let near = point_in(&db, "coffee", "2026-09-12T08:00:00Z", "Europe/Berlin");
    let list = format!("{far},{near}");
    let slug = db.get_entry(&near).unwrap().slug.to_string();
    for (shift, names) in [
        (&["--offset", "P3000000D"][..], [&*slug, "+10240-"]),
        (&["--offset", "P99999999D"], ["tea:", "shifted by"]),
        // As a typed time's: the day, at the calendar's edge.
        (
            &["-r", "-t", "+72000000h"],
            ["9999-12-31", "outside the calendar"],
        ),
    ] {
        let argv = [&["retime", &list][..], shift].concat();
        let msg = format!("{:#}", run_cli(&argv, &db).unwrap_err());
        assert!(names.iter().all(|n| msg.contains(n)), "{msg}");
        assert_eq!(time_of(&db, &far).timestamp(), utc("-9000-01-01T08:00:00Z"));
        assert_eq!(time_of(&db, &near).timestamp(), utc("2026-09-12T08:00:00Z"));
    }
}

/// A comma list naming an unresolvable token surfaces the resolution
/// error rather than silently shifting only the resolvable rows.
#[test]
fn retime_comma_with_missing_token_errors() {
    let db = fresh_db();
    let a = entry_builder("coffee")
        .time_start_utc(utc("2024-01-01T08:00:00Z"))
        .state(json!(1))
        .insert(&db);

    let pattern = format!("{},zzzzzzzz", &a.hid.as_str()[..4]);
    let err = run_cli(&["retime", &pattern, "--offset", "1h"], &db)
        .expect_err("a missing token must error");
    let msg = format!("{err:?}");
    assert!(
        msg.contains("zzzzzzzz") || msg.to_lowercase().contains("not found"),
        "missing token should surface in the error: {msg}"
    );
}

/// da_hs79znw9: two entries of one field to one time collide, so neither
/// moves and the refusal names both slugs; of two fields, both move.
#[test]
fn retime_of_two_entries_to_one_time_moves_both_or_neither() {
    let db = fresh_db();
    let at = ["2026-10-05T07:15:00Z", "2026-10-05T08:15:00Z"];
    let a = point_in(&db, "coffee", at[0], "Europe/Berlin");
    let b = point_in(&db, "coffee", at[1], "Europe/Berlin");
    let tea = point_in(&db, "tea", at[1], "Europe/Berlin");
    let slug = db.get_entry(&b).unwrap().slug;

    for how in [&["0955"][..], &["-t", "2026-10-05T09:55:00+02:00"]] {
        let ids = format!("{a},{b}");
        let line = [&["retime", &ids][..], how].concat();
        let err = run_cli(&line, &db).unwrap_err();
        let msg = format!("{err:#}");
        for says in ["nothing was changed", slug.as_str(), "already taken"] {
            assert!(msg.contains(says), "{line:?}: {msg}");
        }
        assert_eq!(datum_cli::exit_code(Err(err)), datum_cli::EXIT_DUPLICATE);
        assert_eq!(time_of(&db, &a).timestamp(), utc(at[0]), "{line:?}");
        assert_eq!(time_of(&db, &b).timestamp(), utc(at[1]), "{line:?}");
    }

    run_cli(&["retime", &format!("{a},{tea}"), "0955"], &db).unwrap();
    for hid in [&a, &tea] {
        assert_eq!(time_of(&db, hid).timestamp(), utc("2026-10-05T07:55:00Z"));
    }
}

/// da_b9tk7q08: entries a shift moves onto each other's old times all move,
/// and `undo` and `redo` take them back and forth;
/// onto an entry that stays, none does.
#[test]
fn retime_shifts_consecutive_entries_past_each_other() {
    let start = [
        "2026-10-05T10:00:00Z",
        "2026-10-05T10:05:00Z",
        "2026-10-05T10:10:00Z",
    ];
    let later = [
        "2026-10-05T10:05:00Z",
        "2026-10-05T10:10:00Z",
        "2026-10-05T10:15:00Z",
    ];
    let earlier = [
        "2026-10-05T09:55:00Z",
        "2026-10-05T10:00:00Z",
        "2026-10-05T10:05:00Z",
    ];
    for (n, id, windowed) in [
        (2, "%at%", false),
        (3, "%at%", false),
        (3, "%at%", true),
        (3, "cup%raw%", false),
        (3, "cup%raw%", true),
    ] {
        for (how, want) in [
            (&["--offset", "+5m"][..], later),
            (&["--offset=-5m"], earlier),
            (&["-r", "-t", "+5"], later),
            (&["-r", "-t", "-5"], earlier),
        ] {
            let db = fresh_db();
            let hids: Vec<_> = (start[..n].iter().zip('a'..))
                .map(|(at, raw)| {
                    let hid = point_in(&db, "coffee", at, "UTC");
                    let id = id.replace("%raw%", &raw.to_string());
                    run_cli(&["update", &hid, "--id", &id], &db).unwrap();
                    hid
                })
                .collect();
            let ids = hids.join(",");
            let which = if windowed {
                &["--field", "coffee"][..]
            } else {
                &[ids.as_str()]
            };
            let line = [&["retime"], which, how].concat();
            let check = |want: &[&str], did: &str| {
                for (hid, at) in hids.iter().zip(want) {
                    let e = db.get_entry(hid).unwrap();
                    assert_eq!(e.at.unwrap().timestamp(), utc(at), "{id} {line:?} {did}");
                    assert_eq!(e.superseded_by, None, "{id} {line:?} {did}");
                }
            };
            run_cli(&line, &db).unwrap_or_else(|e| panic!("{id} {line:?}: {e:#}"));
            check(&want, "moved");
            run_cli(&["undo"], &db).unwrap_or_else(|e| panic!("{id} {line:?} undo: {e:#}"));
            check(&start, "undone");
            run_cli(&["redo"], &db).unwrap_or_else(|e| panic!("{id} {line:?} redo: {e:#}"));
            check(&want, "redone");
        }
    }

    let db = fresh_db();
    let hids = start.map(|at| point_in(&db, "coffee", at, "UTC"));
    let ids = hids[..2].join(",");
    let err = run_cli(&["retime", &ids, "--offset", "+5m"], &db).unwrap_err();
    assert!(format!("{err:#}").contains("already taken"), "{err:#}");
    for (hid, at) in hids.iter().zip(start) {
        assert_eq!(time_of(&db, hid).timestamp(), utc(at));
    }
}

/// da_hs79znw9: an id with no time in it is not said to be rekeyed when the
/// time it moves to is taken.
#[test]
fn retime_onto_a_taken_time_names_the_holder() {
    let db = fresh_db();
    let held = point_in(&db, "coffee", "2026-10-05T07:15:00Z", "UTC");
    run_cli(&["update", &held, "--id", "first"], &db).unwrap();
    let moved = point_in(&db, "coffee", "2026-10-05T08:15:00Z", "UTC");
    run_cli(&["update", &moved, "--id", "second"], &db).unwrap();

    let err = run_cli(&["retime", &moved, "0715"], &db).unwrap_err();
    let msg = format!("{err:#}");
    let says = "Cannot save coffee:second: time already taken by coffee:first";
    assert!(msg.contains(says), "{msg}");
}

/// da-bgq2: a retime that moved nothing is an error, not a success with a
/// `Retimed 0` line. The bulk-filter path is the way to get here — a
/// field with no live timed rows selects nothing at all.
#[test]
fn retime_bulk_filter_matching_nothing_errors() {
    let db = fresh_db();
    entry_builder("coffee")
        .time_start_utc(utc("2024-01-01T08:00:00Z"))
        .state(json!(1))
        .insert(&db);

    let err = run_cli(&["retime", "--field", "tea", "--offset", "1h"], &db)
        .expect_err("a filter that matches no rows must not report success");
    assert!(
        format!("{err:?}").contains("no entries retimed"),
        "unexpected error: {err:?}"
    );
}

/// da-496ai: since da-q1k4p a lone unsigned number is an id, so `retime 30`
/// meant as the old shift of `_LAST` names no entry. The error says how to
/// write the shift; a non-numeric miss, or a number beside a time arg (the
/// shift it suggests would be refused there) or a shift of its own, gets
/// no such hint.
#[test]
fn retime_lone_unsigned_number_not_found_hints_signed_shift() {
    let db = fresh_db();
    // A fixed hid: a random one begins with `30` one run in 1296, and then
    // `retime 30` finds it by prefix (da-jd7vp).
    let mut e = entry_builder("coffee")
        .time_start_utc(utc("2024-01-01T08:00:00Z"))
        .state(json!(1))
        .build();
    e.hid = datum_core::ids::Hid("a00000000000".into());
    db.insert_entry(&e).unwrap();

    let msg = run_cli(&["retime", "30"], &db).unwrap_err().to_string();
    assert!(msg.contains("Entry not found: 30"), "{msg}");
    assert!(
        msg.contains("to shift _LAST by 30 minutes, write `retime +30`"),
        "{msg}"
    );

    // The message alone: under RUST_BACKTRACE a `{:?}` carries a backtrace.
    let msg = run_cli(&["retime", "zzzzzzzz"], &db)
        .unwrap_err()
        .to_string();
    assert!(msg.contains("Entry not found: zzzzzzzz"), "{msg}");
    assert!(!msg.contains("to shift _LAST"), "{msg}");

    // Past i64::MAX the suggested `retime +N` could not parse as an offset.
    let msg = run_cli(&["retime", "9999999999999999999"], &db)
        .unwrap_err()
        .to_string();
    assert!(!msg.contains("to shift _LAST"), "{msg}");

    for beside in [
        &["-t", "0930"][..],
        &["--offset", "1h"],
        &["-r", "-t", "+5"],
        &["5"],
    ] {
        let argv = [&["retime", "30"][..], beside].concat();
        let msg = run_cli(&argv, &db).unwrap_err().to_string();
        assert!(msg.contains("Entry not found: 30"), "{argv:?}: {msg}");
        assert!(!msg.contains("to shift _LAST"), "{argv:?}: {msg}");
    }
}

/// da-1d0v2: `retime -T` takes the time away, turning a start into a note
/// about its state rather than moving it to now.
#[test]
fn retime_no_timestamp_makes_a_start_a_note() {
    let db = fresh_db();
    let start = entry_builder("work")
        .time_start_utc(utc("2024-01-01T08:00:00Z"))
        .state(json!(true))
        .insert(&db);

    run_cli(&["retime", start.hid.as_str(), "-T"], &db).expect("retime -T");

    let after = db.get_entry(start.hid.as_str()).unwrap();
    assert!(after.at.is_none(), "got {:?}", after.at);
    assert_eq!(after.verb, datum_core::entry::Verb::Point);
    assert_eq!(after.state, Some(json!(true)));
}

/// da-amc4h: a retime echoes as every write does, a header and the entry's
/// line, its time `old → new` where a create puts its time: for a moment and
/// a block, and as one document a row under `--show json`.
#[test]
fn retime_echoes_the_header_then_the_moved_line() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("r.db");
    let datum = |args: &[&str]| {
        let out = crate::common::datum()
            .env("DATUM_DB", &db)
            .env("DATUM_HOME", tmp.path())
            .env("DATUM_CONFIG_HOME", tmp.path())
            .env("NO_COLOR", "1")
            .env("TZ", "UTC")
            .args(args)
            .output()
            .expect("spawn datum");
        assert!(out.status.success(), "{args:?}: {out:?}");
        String::from_utf8(out.stdout).unwrap()
    };
    datum(&["moment", "coffee", "-y", "-t", "09:00"]);
    datum(&["start", "walk", "-y", "-t", "10:00", "30m"]);
    for (field, to, line) in [
        (
            "coffee",
            "09:30",
            "-1d 09:00:00+0 → -1d 09:30:00+0  coffee  ●",
        ),
        (
            "walk",
            "11:00",
            "-1d 10:00:00+0 → -1d 11:00:00+0  walk   on   30m",
        ),
    ] {
        let printed = datum(&["retime", field, "-y", "-t", to]);
        let lines: Vec<&str> = printed.lines().collect();
        let header: Vec<&str> = lines[0].split(' ').collect();
        assert_eq!((header.len(), header[0]), (3, "RETIME"), "{printed}");
        let slug = header[2];
        assert!(slug.starts_with(&format!("{field}:")), "{printed}");
        assert!(slug.ends_with(&format!("T{to}:00.000Z")), "{printed}");
        assert_eq!(lines[1..], [line], "{printed}");
    }
    let doc: serde_json::Value = serde_json::from_str(&datum(&[
        "retime", "coffee", "-y", "-t", "09:40", "--show", "json",
    ]))
    .unwrap();
    let doc = &doc["docs"][0];
    assert_eq!(doc["action"], "RETIME");
    assert_eq!(doc["info_time"], "-1d 09:30:00+0 → -1d 09:40:00+0");
    // da-bjxr6: `-yy` keeps the clock, so the new side says it, dated; it
    // was the date alone, a whole day.
    let doc: serde_json::Value =
        serde_json::from_str(&datum(&["retime", "coffee", "-yy", "--show", "json"])).unwrap();
    let moved = doc["docs"][0]["info_time"].as_str().unwrap().to_string();
    let (_, new) = moved.split_once(" → ").unwrap();
    assert!(new.ends_with(" 09:40:00+0"), "{moved}");
}

/// da-bjxr6: on an entry, `-r -y` and `-r -d -1` move it that many days at
/// its own clock, a calendar day in its zone (vividn, 2026-11-07: «retime
/// -y would work to move an entry to the same time, just a day in the
/// past»), `-d <date>` to that date at its clock, and `-d <date> -D` makes
/// it that whole day. These were all `P1D`. Without `-r`, `-y` counts from
/// today (da-1f9d5): `retime_flags_read_from_now_and_r_or_a_positional_from_the_entry`.
#[test]
fn retime_a_day_back_keeps_the_entrys_clock_and_d_makes_it_all_day() {
    // 14:20 in Berlin on 2026-10-26, the day after the clocks went back, so
    // `-yy` taken as 48 h would land at 15:20.
    let retimed = |argv: &[&str]| {
        let db = fresh_db();
        let hid = point_in(&db, "coffee", "2026-10-26T13:20:00Z", "Europe/Berlin");
        run_cli(&[&["retime", &hid][..], argv].concat(), &db).unwrap();
        time_of(&db, &hid)
    };
    for (argv, want) in [
        (&["-r", "-y"][..], "2026-10-25T13:20:00Z"),
        (&["-ryy"], "2026-10-24T12:20:00Z"),
        (&["-r", "-d", "-1"], "2026-10-25T13:20:00Z"),
        (&["-d", "2026-10-01"], "2026-10-01T12:20:00Z"),
    ] {
        let after = retimed(argv);
        assert_eq!(after.timestamp(), utc(want), "{argv:?}");
        assert_eq!(after.uncertainty, None, "{argv:?}");
        assert_eq!(after.timezone(), Some("Europe/Berlin"));
    }
    // A whole day from the flags is read in the zone a log's is, the host's
    // here, so the line names Berlin's (da-1f9d5).
    for argv in [
        &["-d", "2026-10-25", "-D", "-z", "Europe/Berlin"][..],
        &["-Dd", "2026-10-25", "-z", "Europe/Berlin"],
    ] {
        let after = retimed(argv);
        assert_eq!(after.timestamp(), utc("2026-10-24T22:00:00Z"), "{argv:?}");
        assert_eq!(after.uncertainty.as_deref(), Some("P1D"), "{argv:?}");
    }

    // A period keeps its length, ending at its own clock a day back.
    let db = fresh_db();
    let tz = |at: &str| {
        datum_core::time::DatumTime::from_utc_and_tz(
            at.parse::<jiff::Timestamp>().unwrap(),
            "Europe/Berlin",
        )
    };
    let walk = entry_builder("walk")
        .time_start(tz("2026-10-26T13:00:00Z").unwrap())
        .time_end(tz("2026-10-26T13:30:00Z").unwrap())
        .state(json!(true))
        .insert(&db);
    let (hid, dur) = (walk.hid.to_string(), walk.dur.clone());
    let before = walk.at.unwrap().timestamp();
    run_cli(&["retime", &hid, "-r", "-y"], &db).unwrap();
    let after = db.get_entry(&hid).unwrap();
    let at = after.at.unwrap();
    assert_eq!(at.timestamp(), before - SignedDuration::from_hours(24));
    assert_eq!((after.dur, at.uncertainty), (dur, None));

    // An entry that is a whole day stays a whole day, the day before.
    let db = fresh_db();
    let hid = point_in(&db, "coffee", "2026-10-26T13:20:00Z", "Europe/Berlin");
    run_cli(
        &[
            "retime",
            &hid,
            "-d",
            "2026-10-26",
            "-D",
            "-z",
            "Europe/Berlin",
        ],
        &db,
    )
    .unwrap();
    run_cli(&["retime", &hid, "-r", "-y"], &db).unwrap();
    let after = time_of(&db, &hid);
    assert_eq!(after.timestamp(), utc("2026-10-24T22:00:00Z"));
    assert_eq!(after.uncertainty.as_deref(), Some("P1D"));
}

/// da_c4qp7gec: after an undo `_LAST` names only the undone entry, so a bare
/// command, which defaults to it, says so and how to name one instead.
#[test]
fn bare_commands_after_an_undo_say_the_last_write_was_undone() {
    let db = fresh_db();
    run_cli(&["switch", "mood", "calm", "-y", "-t", "09:00"], &db).unwrap();
    run_cli(&["switch", "mood", "tired", "-y", "-t", "15:00"], &db).unwrap();
    run_cli(&["undo"], &db).unwrap();
    for argv in [
        &["retime", "-y"][..],
        &["rekey", "a=b"],
        &["update", "a=1"],
        &["get"],
        &["comment", "_LAST", "hi"],
    ] {
        let msg = run_cli(argv, &db).unwrap_err().to_string();
        assert!(
            msg.contains("the last write (_LAST) was undone"),
            "{argv:?}: {msg}"
        );
        assert!(msg.contains("name an entry"), "{argv:?}: {msg}");
    }
}
