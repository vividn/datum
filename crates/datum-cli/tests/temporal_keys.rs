//! da-mjwq: `start_time=` / `end_time=` on a log line are lifted onto the
//! row — `at` and `dur` — through the parser `-t` uses, on every
//! verb that can carry a duration (`add`, `note`, `start`, `switch`,
//! `occur`). Nothing of the keys stays in `data`.
//!
//! Under the reference semantics (da-zwct) a block's `at` is its
//! END and the duration precedes it, so `start posture start_time=4pm 15`
//! is the block 16:00–16:15: the row `start posture -t 16:15 15` writes.
//! Every assertion here is on `at` / `dur` values, never on "a
//! block exists".

use crate::common;
use datum_parse::time::TimestampExt;

use common::run_cli;
use datum_core::db::Db;
use datum_core::entry::Entry;
use datum_core::integrity::{IntegrityKind, ListFilter};
use datum_core::test_util::{freeze_time, fresh_db};
use serde_json::{json, Value};

/// The rows of `field`, oldest first.
fn rows(db: &Db, field: &str) -> Vec<Entry> {
    let mut rows = datum_core::test_util::logged_entries(db, field);
    rows.sort_by_key(|e| e.at.as_ref().map(|t| t.timestamp()));
    rows
}

fn only(db: &Db, field: &str) -> Entry {
    let rows = rows(db, field);
    assert_eq!(rows.len(), 1, "one row for {field}, got {}", rows.len());
    rows.into_iter().next().unwrap()
}

/// The row as everything downstream reads it: the time-anchored columns,
/// the state and the data — everything but the hid and the write times.
fn shape(e: &Entry) -> Value {
    json!({
        "at": e.at.as_ref().map(|t| t.timestamp().to_rfc3339()),
        "at_uncertainty": e.at_uncertainty(),
        "dur": e.dur.as_ref().map(|d| d.to_storage_string()),
        "state": e.state,
        "data": e.data,
        "user_asserted_last_state": e.user_asserted_last_state,
    })
}

fn occur_utc(e: &Entry) -> String {
    e.at.as_ref()
        .expect("row has a time")
        .timestamp()
        .to_rfc3339()
}

fn dur(e: &Entry) -> Option<String> {
    e.dur.as_ref().map(|d| d.to_storage_string())
}

/// vividn's line: `start field start_time=4pm 15` "essentially equivalent
/// to `start field -t 16:15 15`". The block is 16:00–16:15, so its twin
/// is the `-t 16:15` row (at is the END) — equal in every column
/// but the hid and the write times.
#[test]
fn start_time_with_a_duration_is_the_row_its_t_twin_writes() {
    let _g = freeze_time("2026-09-10T12:00:00");
    let keyed = fresh_db();
    run_cli(&["start", "posture", "start_time=4pm", "15"], &keyed).expect("keyed");
    let flagged = fresh_db();
    run_cli(&["start", "posture", "-t", "16:15", "15"], &flagged).expect("-t twin");

    let keyed = only(&keyed, "posture");
    let flagged = only(&flagged, "posture");
    assert_eq!(shape(&keyed), shape(&flagged));
    assert_eq!(dur(&keyed).as_deref(), Some("PT15M"));
    assert_eq!(
        keyed.at.as_ref().unwrap().civil(),
        "2026-09-10T16:15:00".parse().unwrap(),
        "the block ENDS at 16:15; the fifteen minutes precede it"
    );
    assert_eq!(keyed.data, None, "start_time= is consumed, not stored");
}

/// `start posture start_time=-20 end_time=-5` at a pinned clock: the
/// block ends five minutes ago and lasted fifteen. Both offsets resolve
/// against ONE reading of the clock — with two, the span came out
/// 14m59s.
#[test]
fn start_and_end_pair_lands_the_block_between_them() {
    let _g = freeze_time("2026-09-10T12:00:00Z");
    let db = fresh_db();
    run_cli(&["start", "posture", "start_time=-20", "end_time=-5"], &db).expect("pair");

    let e = only(&db, "posture");
    assert_eq!(occur_utc(&e), "2026-09-10T11:55:00+00:00");
    assert_eq!(dur(&e).as_deref(), Some("PT15M"));
    assert_eq!(e.state, Some(json!(true)));
    assert_eq!(e.data, None, "no start_time/end_time keys in data");
}

/// `end_time=` alone on `start` closes the field's open block at E — the
/// action becomes `end`, so the row is the one `end posture -t -5` writes.
/// Through an alias `posture → start posture`, `posture end_time=-5` is
/// the same row: one alias serves both directions.
#[test]
fn end_time_alone_on_start_is_end_at_that_time() {
    let _g = freeze_time("2026-09-10T12:00:00Z");
    let keyed = fresh_db();
    run_cli(&["start", "posture", "-t", "-30"], &keyed).unwrap();
    run_cli(&["start", "posture", "end_time=-5"], &keyed).expect("end_time= alone");

    let flagged = fresh_db();
    run_cli(&["start", "posture", "-t", "-30"], &flagged).unwrap();
    run_cli(&["end", "posture", "-t", "-5"], &flagged).expect("end -t -5");

    let aliased = fresh_db();
    run_cli(&["alias", "set", "posture", "start posture"], &aliased).unwrap();
    run_cli(&["posture", "-t", "-30"], &aliased).unwrap();
    run_cli(&["posture", "end_time=-5"], &aliased).expect("alias end_time=");

    let want = shape(&rows(&flagged, "posture")[1]);
    assert_eq!(want["state"], json!(false), "an end row");
    assert_eq!(want["at"], json!("2026-09-10T11:55:00+00:00"));
    assert_eq!(shape(&rows(&keyed, "posture")[1]), want);
    assert_eq!(shape(&rows(&aliased, "posture")[1]), want);
}

/// `start_time=S` alone on `start` is the open block that began at S:
/// `-t S`, nothing more.
#[test]
fn start_time_alone_on_start_opens_the_block_there() {
    let _g = freeze_time("2026-09-10T12:00:00Z");
    let db = fresh_db();
    run_cli(&["start", "posture", "start_time=-30"], &db).unwrap();
    let e = only(&db, "posture");
    assert_eq!(occur_utc(&e), "2026-09-10T11:30:00+00:00");
    assert_eq!(dur(&e), None, "open block: no duration");
    assert_eq!(e.state, Some(json!(true)));
    assert_eq!(e.data, None);
}

/// `end_time=E` alone on `add` / `occur` is a point at E.
#[test]
fn end_time_alone_on_add_and_occur_is_a_point_there() {
    let _g = freeze_time("2026-09-10T12:00:00Z");
    let db = fresh_db();
    run_cli(&["add", "thing", "--id", "k", "end_time=-5"], &db).expect("add");
    run_cli(&["occur", "ping", "end_time=-5"], &db).expect("occur");
    for field in ["thing", "ping"] {
        let e = only(&db, field);
        assert_eq!(occur_utc(&e), "2026-09-10T11:55:00+00:00", "{field}");
        assert!(
            e.dur
                .as_ref()
                .is_none_or(|d| d.to_storage_string() == "MOMENT"),
            "{field}: a point, got dur {:?}",
            dur(&e)
        );
        assert_eq!(e.data, None, "{field}");
    }
}

/// `start_time=S` with a duration on `occur` / `add` (`dur=`, since those
/// verbs have no trailing-duration slot): the block S..S+dur.
#[test]
fn start_time_with_dur_key_on_occur_and_add_ends_at_start_plus_dur() {
    let _g = freeze_time("2026-09-10T12:00:00Z");
    let db = fresh_db();
    run_cli(&["occur", "ev", "start_time=-60", "dur=15"], &db).expect("occur");
    run_cli(
        &["add", "thing", "--id", "j", "start_time=-60", "dur=15"],
        &db,
    )
    .expect("add");
    for field in ["ev", "thing"] {
        let e = only(&db, field);
        assert_eq!(occur_utc(&e), "2026-09-10T11:15:00+00:00", "{field}");
        assert_eq!(dur(&e).as_deref(), Some("PT15M"), "{field}");
    }
}

#[test]
fn reversed_pair_is_an_error_not_a_negative_duration() {
    let _g = freeze_time("2026-09-10T12:00:00Z");
    let db = fresh_db();
    let err = run_cli(&["start", "posture", "start_time=-5", "end_time=-20"], &db)
        .expect_err("end before start");
    assert!(err.to_string().contains("before"), "got: {err}");
    assert!(rows(&db, "posture").is_empty(), "nothing written");
}

#[test]
fn a_pair_plus_a_duration_is_an_error() {
    let _g = freeze_time("2026-09-10T12:00:00Z");
    let db = fresh_db();
    let err = run_cli(
        &["start", "posture", "start_time=-20", "end_time=-5", "10"],
        &db,
    )
    .expect_err("three specs of two degrees of freedom");
    assert!(err.to_string().contains("duration"), "got: {err}");
}

/// `-t` and a key both set the time; the error names both.
#[test]
fn t_flag_with_a_key_is_an_error_naming_both() {
    let db = fresh_db();
    let err = run_cli(&["start", "posture", "-t", "16:00", "start_time=4pm"], &db)
        .expect_err("-t and start_time=");
    let msg = err.to_string();
    assert!(
        msg.contains("-t") && msg.contains("start_time="),
        "got: {msg}"
    );

    let err = run_cli(&["start", "posture", "-T", "end_time=-5"], &db).expect_err("-T and a key");
    assert!(err.to_string().contains("end_time="), "got: {err}");
}

/// `switch mood STATE end_time=E` is `end mood -t E -l=STATE`: it closes
/// the block at E and asserts that STATE is what was open. The row records
/// the actual prior state as `last_state` and the asserted one on the
/// entry; when they disagree, `datum check` reports `last_state_mismatch`.
#[test]
fn end_time_alone_on_switch_is_end_asserting_the_state() {
    let _g = freeze_time("2026-09-10T12:00:00Z");
    let keyed = fresh_db();
    run_cli(&["switch", "mood", "happy", "-t", "-30"], &keyed).unwrap();
    run_cli(&["switch", "mood", "happy", "end_time=-5"], &keyed).expect("switch end_time=");

    let flagged = fresh_db();
    run_cli(&["switch", "mood", "happy", "-t", "-30"], &flagged).unwrap();
    run_cli(&["end", "mood", "-t", "-5", "-l=happy"], &flagged).expect("end -l=happy");

    let want = shape(&rows(&flagged, "mood")[1]);
    assert_eq!(want["at"], json!("2026-09-10T11:55:00+00:00"));
    assert_eq!(want["state"], json!(false));
    assert_eq!(want["data"], json!({"last_state": "happy"}));
    assert_eq!(want["user_asserted_last_state"], json!("happy"));
    assert_eq!(shape(&rows(&keyed, "mood")[1]), want);

    // The assertion is checked: `sad` was not what was open.
    let wrong = fresh_db();
    run_cli(&["switch", "mood", "happy", "-t", "-30"], &wrong).unwrap();
    run_cli(&["switch", "mood", "sad", "end_time=-5"], &wrong).expect("still lands");
    run_cli(&["check"], &wrong).expect("check runs");
    let mismatches = wrong
        .list_integrity_warnings(&ListFilter {
            kind: Some(IntegrityKind::LastStateMismatch),
            pending: Some(true),
        })
        .unwrap();
    assert_eq!(mismatches.len(), 1, "one last_state_mismatch");
    let row = &mismatches[0].local_entry;
    assert_eq!(row.user_asserted_last_state, Some(json!("sad")));
    assert_eq!(occur_utc(row), "2026-09-10T11:55:00+00:00");
}

/// The drawing agrees with the row (the da-zwct test shape): after the
/// pair, the block ends on the now-line less five minutes and lasted
/// fifteen. The now-line is the render's own reading of the clock, which a
/// frozen clock reaches through the same `clock::now()` as the wall clock.
///
/// Near midnight the block straddles two days (da-tyggo): at 00:03 it lies
/// wholly in yesterday, at 00:10 it is cut in two. So two days are drawn
/// and the block's slices summed across them — the wall clock left this
/// test red for the first twenty minutes of every day, reading today alone.
#[test]
fn dayview_draws_the_pair_ending_five_minutes_before_now() {
    for now in [
        "2026-09-10T00:03:00",
        "2026-09-10T00:10:00",
        "2026-09-10T12:00:00",
    ] {
        let _g = freeze_time(now);
        let db = fresh_db();
        run_cli(&["start", "posture", "start_time=-20", "end_time=-5"], &db).unwrap();

        let tmp = tempfile::NamedTempFile::with_suffix(".json").unwrap();
        let path = tmp.path().to_str().unwrap().to_string();
        run_cli(
            &[
                "dayview", "-n", "2", "--width", "2400", "--json", "-o", &path,
            ],
            &db,
        )
        .expect("dayview --json");
        let json: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();

        // Minutes since yesterday's midnight, from a band's pixels.
        let minute = json["time_axis_extent"].as_f64().expect("time_axis_extent") / (24.0 * 60.0);
        let at = |day: usize, px: f64| day as f64 * 24.0 * 60.0 + px / minute;
        let days = json["days"].as_array().unwrap();
        assert_eq!(days.len(), 2, "{now}: yesterday and today");
        let now_line = at(
            1,
            days[1]["now_time_pos"].as_f64().expect("today's now-line"),
        );
        let mut slices = vec![];
        for (i, day) in days.iter().enumerate() {
            let fields = day["fields"].as_array().unwrap();
            for f in fields.iter().filter(|f| f["field"] == "posture") {
                for b in f["blocks"].as_array().unwrap() {
                    let offset = b["time_offset"].as_f64().unwrap();
                    let extent = b["time_extent"].as_f64().unwrap();
                    slices.push((at(i, offset), at(i, offset + extent)));
                }
            }
        }

        let end = slices.last().expect("posture rendered").1;
        let lasted: f64 = slices.iter().map(|(s, e)| e - s).sum();
        assert!(
            (end - (now_line - 5.0)).abs() < 1e-6,
            "{now}: the block ends five minutes before the now-line: {slices:?}, now-line {now_line}"
        );
        assert!(
            (lasted - 15.0).abs() < 1e-6,
            "{now}: and lasted fifteen minutes: {slices:?}"
        );
    }
}

/// Relative and absolute forms through the key parse exactly as through
/// `-t`: same instant, same uncertainty. One parser.
#[test]
fn key_values_parse_as_t_does() {
    let _g = freeze_time("2026-09-10T12:00:00");
    for raw in [
        "-20",
        "4pm",
        "16:15",
        "2026-09-10T16:15",
        "-20±5m",
        "yesterday",
    ] {
        let db = fresh_db();
        let key = format!("start_time={raw}");
        run_cli(&["start", "keyed", &key], &db).unwrap_or_else(|e| panic!("{key}: {e}"));
        run_cli(&["start", "flagged", "-t", raw], &db).unwrap_or_else(|e| panic!("-t {raw}: {e}"));
        let keyed = only(&db, "keyed");
        let flagged = only(&db, "flagged");
        assert_eq!(occur_utc(&keyed), occur_utc(&flagged), "{raw}");
        assert_eq!(keyed.at_uncertainty(), flagged.at_uncertainty(), "{raw}");
        assert_eq!(dur(&keyed), dur(&flagged), "{raw}");
    }
}

/// Only the two lifted keys leave `data`. Any other `*time` key keeps the
/// suffix typing it always had and stays in the payload.
#[test]
fn other_time_keys_stay_in_data() {
    let _g = freeze_time("2026-09-10T12:00:00Z");
    let db = fresh_db();
    run_cli(&["occur", "sleep", "wake_time=7am"], &db).unwrap();
    let e = only(&db, "sleep");
    assert_eq!(occur_utc(&e), "2026-09-10T12:00:00+00:00", "logged now");
    let wake = &e.data.as_ref().expect("data")["wake_time"];
    let wake = datum_parse::time::DatumTime::from_v2_json(wake).expect("an instant");
    assert_eq!(wake.civil().time().to_string(), "07:00:00");
}

/// da-1ekos: a `+` duration runs forward from the entry's time, so
/// `-t -60 dur=+5` is the row `start_time=-60 dur=5` writes, the block
/// an hour ago to five minutes past it, by the key or the trailing slot, on a start and a moment.
#[test]
fn a_plus_duration_is_the_row_start_time_writes() {
    let _g = freeze_time("2026-09-10T12:00:00Z");
    for (verb, field) in [("start", "posture"), ("occur", "ev")] {
        let keyed = fresh_db();
        run_cli(&[verb, field, "start_time=-60", "dur=5"], &keyed).unwrap();
        let want = shape(&only(&keyed, field));
        assert_eq!(want["at"], json!("2026-09-10T11:05:00+00:00"));
        let mut lines = vec![vec![verb, field, "-t", "-60", "dur=+5"]];
        if verb == "start" {
            lines.push(vec![verb, field, "-t", "-60", "+5"]);
        }
        for line in lines {
            let db = fresh_db();
            run_cli(&line, &db).expect("a +duration");
            assert_eq!(shape(&only(&db, field)), want, "{line:?}");
        }
    }
}

/// With no `-t` it starts now, and so ends five minutes ahead; a plain
/// `dur=5` still ends at the entry's time.
#[test]
fn a_plus_duration_starts_now_and_a_plain_one_still_ends_there() {
    let _g = freeze_time("2026-09-10T12:00:00Z");
    let db = fresh_db();
    run_cli(&["start", "ahead", "dur=+5"], &db).unwrap();
    run_cli(&["start", "behind", "-t", "-60", "dur=5"], &db).unwrap();
    let ahead = only(&db, "ahead");
    assert_eq!(occur_utc(&ahead), "2026-09-10T12:05:00+00:00");
    assert_eq!(dur(&ahead).as_deref(), Some("PT5M"));
    assert_eq!(occur_utc(&only(&db, "behind")), "2026-09-10T11:00:00+00:00");
}

/// A `+` with `end_time=` puts the entry's time at both ends of the
/// block, and `-T` leaves it none: each refused naming what it clashes
/// with, nothing written. With `start_time=` the two agree.
#[test]
fn a_plus_duration_refuses_end_time_and_no_timestamp() {
    let _g = freeze_time("2026-09-10T12:00:00Z");
    let db = fresh_db();
    let err = run_cli(&["start", "posture", "end_time=-60", "dur=+5"], &db)
        .expect_err("end_time= and a +duration");
    assert!(err.to_string().contains("end_time="), "got: {err}");
    let err = run_cli(&["occur", "ev", "-T", "dur=+5"], &db).expect_err("-T and a +duration");
    assert!(err.to_string().contains("-T"), "got: {err}");
    assert!(rows(&db, "posture").is_empty() && rows(&db, "ev").is_empty());

    run_cli(&["start", "agreed", "start_time=-60", "dur=+5"], &db).unwrap();
    assert_eq!(occur_utc(&only(&db, "agreed")), "2026-09-10T11:05:00+00:00");
}

/// da_v41svk4k: an end computed on a day no typed time may have is refused,
/// naming where it would land, and nothing is stored, no side of a list and
/// no field; the calendar's last day still is.
#[test]
fn an_end_past_the_calendar_is_refused() {
    let _g = freeze_time("2026-09-10T12:00:00Z");
    let db = fresh_db();
    for (line, lands) in [
        (&["start_time=2026-01-01", "dur=+3000000d"][..], "+10239-"),
        (&["start_time=2026-01-01", "3000000d"], "+10239-"),
        (&["start_time=2026-01-01T10:00", "3000000d"], "+10239-"),
        (&["dur=+3000000d"], "+10240-"),
        (&["start_time=2026-01-01", "dur=+99999999d"], "shifted by"),
        (&["start_time=9999-12-29", "1d"], "9999-12-30"),
    ] {
        for field in ["far", "far,away"] {
            let argv = [&["on", field][..], line].concat();
            let msg = format!("{:#}", run_cli(&argv, &db).expect_err("past the calendar"));
            assert!(
                msg.contains(lands) && msg.contains("outside the calendar"),
                "{argv:?}: {msg}"
            );
            assert!(db.list_entries(&Default::default()).unwrap().is_empty());
        }
    }
    run_cli(&["on", "last", "start_time=9999-12-28", "dur=+1d"], &db).unwrap();
    let last = only(&db, "last").at.unwrap().civil().date();
    assert_eq!(last.to_string(), "9999-12-29");
}

/// da_3e1edbmx: so is a start computed there, whichever way the duration is
/// typed; `at` less a duration that stays inside still logs.
#[test]
fn a_start_past_the_calendar_is_refused() {
    let _g = freeze_time("2026-09-10T12:00:00Z");
    let db = fresh_db();
    run_cli(&["setup", "act", "--kind", "change"], &db).unwrap();
    run_cli(&["change", "act", "rest"], &db).unwrap();
    let held = db.list_entries(&Default::default()).unwrap().len();
    for argv in [
        &["on", "far", "5000000d"][..],
        &["on", "far,away", "5000000d"],
        &["off", "far", "5000000d"],
        &["moment", "far", "dur=5000000d"],
        &["on", "far", "end_time=10:00", "dur=5000000d"],
        &["on", "far", "-d", "2026-01-01", "5000000d"],
        &["on", "far", "at=2026-01-01T10:00", "5000000d"],
        &[
            "change", "act", "rest", "5000000d", ",", "change", "act", "run",
        ],
        &[
            "change",
            "act",
            "end",
            "99999999d",
            ",",
            "change",
            "act",
            "run",
        ],
    ] {
        let msg = format!("{:#}", run_cli(argv, &db).expect_err("past the calendar"));
        assert!(msg.contains("outside the calendar"), "{argv:?}: {msg}");
        let now = db.list_entries(&Default::default()).unwrap().len();
        assert_eq!(now, held, "{argv:?} stored a row");
    }
    run_cli(&["on", "near", "3d"], &db).unwrap();
    assert_eq!(only(&db, "near").duration_seconds(), Some(3 * 86_400));
}

/// da_n5gktrva: so is one an update's duration or a retime's move puts there,
/// and nothing of a list is stored.
#[test]
fn a_start_moved_past_the_calendar_is_refused() {
    let _g = freeze_time("2026-09-10T12:00:00Z");
    let db = fresh_db();
    run_cli(&["on", "near", "10000d"], &db).unwrap();
    run_cli(&["on", "far", "10000d"], &db).unwrap();
    let held = [only(&db, "near"), only(&db, "far")];
    let shapes = held.each_ref().map(shape);
    let ids = format!("{},{}", held[0].hid, held[1].hid);
    let far = held[1].hid.as_str();
    for argv in [
        &["update", far, "dur=5000000d"][..],
        &["update", &ids, "dur=5000000d"],
        &["update", far, "at=-105192000h"],
        &["retime", far, "--offset", "-4383000d"],
        &["retime", &ids, "--offset", "-4383000d"],
        &["retime", far, "-r", "-t", "-105192000h"],
    ] {
        let msg = format!("{:#}", run_cli(argv, &db).expect_err("past the calendar"));
        assert!(msg.contains("outside the calendar"), "{argv:?}: {msg}");
        let now = [only(&db, "near"), only(&db, "far")].each_ref().map(shape);
        assert_eq!(now, shapes, "{argv:?}");
    }
    run_cli(&["update", far, "dur=4d"], &db).unwrap();
    run_cli(&["retime", far, "--offset", "-1d"], &db).unwrap();
    assert_eq!(only(&db, "far").duration_seconds(), Some(4 * 86_400));
}

// ── da_2nrtf3zb: every time form against every duration form ────────────
//
// Expected values come from docs/dev/cli.md («Time flags»), never from a
// run; the six cells it left open are vividn's rulings of 2026-12-28 (da_tz9b1sq2).

/// Each duration column: none, plain, forward, zero.
const ON_A_CLOCK: [&str; 4] = ["", "dur=30m", "dur=+30m", "dur=0"];
const ON_A_DAY: [&str; 4] = ["", "dur=3d", "dur=+3d", "dur=0"];

/// The row `line` (split at spaces) writes on a fresh db, or its refusal.
fn cell(line: &str) -> Result<Value, String> {
    let _g = freeze_time("2026-09-10T14:00:00");
    let db = fresh_db();
    let argv: Vec<&str> = line.split_whitespace().collect();
    match run_cli(&argv, &db) {
        Ok(()) => Ok(shape(&only(&db, "g"))),
        Err(e) => {
            assert!(rows(&db, "g").is_empty(), "{line}: refused, yet stored");
            Err(format!("{e:#}"))
        }
    }
}

#[test]
fn time_forms_the_docs_call_equal_write_the_same_row() {
    let same = |a: String, b: String| assert_eq!(cell(&a).ok(), cell(&b).ok(), "{a} | {b}");
    for d in ON_A_CLOCK {
        same(
            format!("on g at=2026-01-05T10:00 {d}"),
            format!("on g -t 2026-01-05T10:00 {d}"),
        );
        // da_m6365nue: beside a day the key is that day's clock, in any order.
        let clock = format!("on g -d 2026-01-05 -t 10:00 {d}");
        assert!(cell(&clock).is_ok(), "{clock}");
        same(format!("on g -d 2026-01-05 at=10:00 {d}"), clock.clone());
        same(format!("on g -d 2026-01-05 {d} at=10:00"), clock.clone());
        same(format!("on g -d 2026-01-05 at=\"10:00\" {d}"), clock);
        for day in ["-d 2026-01-05", "-D"] {
            let refused = format!("on g {day} -t now {d}");
            same(format!("on g {day} at=now {d}"), refused);
        }
    }
    // A null is no duration, so a whole day takes it.
    let bare = cell("on g -d 2026-01-05");
    assert!(bare.is_ok(), "{bare:?}");
    assert_eq!(cell("on g -d 2026-01-05 dur=null"), bare);
    for d in ON_A_DAY {
        let day = format!("on g -t 2026-01-05 {d}");
        same(format!("on g -d 2026-01-05 {d}"), day.clone());
        same(format!("on g at=2026-01-05 {d}"), day.clone());
        same(format!("on g at=\"2026-01-05\" {d}"), day);
        same(
            format!("on g -D at=2026-01-05T18:30 {d}"),
            format!("on g -D -t 2026-01-05T18:30 {d}"),
        );
    }
    // Relative to now, or to its day, and never to an end the duration moved.
    for d in ["", "dur=30m", "dur=+30m", "dur=+11h", "dur=0"] {
        same(format!("on g at=now {d}"), format!("on g -t now {d}"));
        same(format!("on g at=-2h {d}"), format!("on g -t -2h {d}"));
        // Quoted, the key reads the same.
        same(format!("on g at=\"now\" {d}"), format!("on g -t now {d}"));
        same(format!("on g at=\"-2h\" {d}"), format!("on g -t -2h {d}"));
        same(
            format!("on g at=10:00 {d}"),
            format!("on g -t 2026-09-10T10:00 {d}"),
        );
    }
    for (a, b) in [
        // A `*_time` key is parsed as `-t` is; start_time=S D ends at S + D.
        (
            "on g start_time=2026-01-05T10:00",
            "on g -t 2026-01-05T10:00",
        ),
        (
            "on g start_time=2026-01-05T10:00 dur=30m",
            "on g -t 2026-01-05T10:30 dur=30m",
        ),
        (
            "on g start_time=2026-01-05T10:00 dur=30m",
            "on g -t 2026-01-05T10:00 dur=+30m",
        ),
        (
            "on g start_time=2026-01-05T10:00 dur=+30m",
            "on g start_time=2026-01-05T10:00 dur=30m",
        ),
        (
            "on g start_time=2026-01-05T10:00 dur=0",
            "on g -t 2026-01-05T10:00 dur=0",
        ),
        (
            "on g end_time=2026-01-05T10:00 dur=0",
            "on g -t 2026-01-05T10:00 dur=0",
        ),
        (
            "on g start_time=2026-01-05 dur=3d",
            "on g -t 2026-01-08 dur=3d",
        ),
        (
            "on g end_time=2026-01-05T10:00",
            "off g -t 2026-01-05T10:00",
        ),
        (
            "on g end_time=2026-01-05T10:00 dur=30m",
            "on g -t 2026-01-05T10:00 dur=30m",
        ),
        (
            "on g start_time=2026-01-05T09:30 end_time=2026-01-05T10:00",
            "on g -t 2026-01-05T10:00 dur=30m",
        ),
    ] {
        same(a.into(), b.into());
    }
}

/// One absolute value a class of the above, so an error both sides share
/// is still red: the row's end (`at`) and its length, `None` for a zero's too.
#[test]
fn each_time_form_lands_where_the_docs_say() {
    for (line, at, secs) in [
        ("on g -t 2026-01-05T10:00", "2026-01-05T10:00", None),
        (
            "on g -t 2026-01-05T10:00 dur=30m",
            "2026-01-05T10:00",
            Some(1800),
        ),
        (
            "on g -t 2026-01-05T10:00 dur=+30m",
            "2026-01-05T10:30",
            Some(1800),
        ),
        (
            "on g start_time=2026-01-05T10:00 dur=+30m",
            "2026-01-05T10:30",
            Some(1800),
        ),
        ("on g -t 2026-01-05T10:00 dur=0", "2026-01-05T10:00", None),
        (
            "on g end_time=2026-01-05T10:00 dur=0",
            "2026-01-05T10:00",
            None,
        ),
        ("off g -t 2026-01-05T10:00", "2026-01-05T10:00", None),
        ("on g -t 2026-01-05", "2026-01-05T00:00", None),
        (
            "on g -t 2026-01-05 dur=3d",
            "2026-01-05T00:00",
            Some(3 * 86_400),
        ),
        // vividn, 2026-12-28: «at=jan1 dur=+3d should start jan1 and go forward».
        (
            "on g at=2026-01-01 dur=+3d",
            "2026-01-04T00:00",
            Some(3 * 86_400),
        ),
        // Now is 14:00 in any zone: the eleven hours cross midnight, the clock's day stays.
        (
            "on g at=10:00 dur=+11h",
            "2026-09-10T21:00",
            Some(11 * 3600),
        ),
        ("on g at=-2h dur=+30m", "2026-09-10T12:30", Some(1800)),
        ("on g at=now dur=+30m", "2026-09-10T14:30", Some(1800)),
        ("on g -D -t 2026-01-05T18:30", "2026-01-05T00:00", None),
        (
            "on g -D -t 2026-01-05T18:30 dur=3d",
            "2026-01-05T00:00",
            Some(3 * 86_400),
        ),
        (
            "on g -D -t 2026-01-05T18:30 dur=+3d",
            "2026-01-08T00:00",
            Some(3 * 86_400),
        ),
    ] {
        let _g = freeze_time("2026-09-10T14:00:00");
        let db = fresh_db();
        run_cli(&line.split(' ').collect::<Vec<_>>(), &db).expect(line);
        let row = only(&db, "g");
        let want = at.parse().unwrap();
        assert_eq!(row.at.as_ref().unwrap().civil(), want, "{line}");
        assert_eq!(row.duration_seconds(), secs, "{line}");
    }
}

/// What a length of `None` above does not tell apart: a day, and a moment.
#[test]
fn an_at_key_naming_a_day_is_a_whole_day_and_a_zero_at_an_end_is_a_moment() {
    let day = cell("on g at=2026-01-05").unwrap();
    assert_eq!(day["at_uncertainty"], "P1D");
    let moment = cell("on g end_time=2026-01-05T10:00 dur=0").unwrap();
    assert_eq!(moment["dur"], "MOMENT");
    assert_eq!(moment["state"], true);
}

#[test]
fn a_time_and_duration_the_docs_refuse_are_refused_by_name() {
    for (line, names) in [
        ("on g end_time=2026-01-05T10:00 dur=+30m", "end_time="),
        ("on g -T dur=+30m", "-T"),
        ("on g -d 2026-01-05 dur=13h", "a duration in days"),
        ("on g -D -t 2026-01-05T18:30 dur=13h", "a duration in days"),
        ("on g at=2026-01-05 dur=13h", "a duration in days"),
        ("on g -T at=2026-01-05 dur=13h", "a duration in days"),
        ("on g -d 2026-01-05 dur=0", "a duration in days"),
        ("on g -d 2026-01-05 dur=0d", "a duration in days"),
        ("on g -D -t 2026-01-05T18:30 dur=0", "a duration in days"),
        (
            "on g -t 2026-01-05T10:00 start_time=2026-01-05T09:00",
            "start_time=",
        ),
        (
            "on g -t 2026-01-05T10:00 end_time=2026-01-05T11:00",
            "end_time=",
        ),
    ] {
        let said = cell(line).expect_err(line);
        assert!(said.contains(names), "{line}: {said}");
    }
}
