//! da-1mof — A6: Apply --last-state and --moment to start/end/switch.

use crate::common;
use datum_parse::time::chrono_compat::timestamp;

use common::run_cli;
use datum_core::action::Action;
use datum_core::db::Db;
use datum_core::entry::Verb;
use datum_core::test_util::{fresh_db, spec_builder};
use datum_parse::time::{now_timestamp, utc_now};

#[test]
fn stop_last_state_closes_most_recent_open_block() {
    let db = fresh_db();

    // Open a block, then close it with `stop --last-state`.
    run_cli(&["start", "working"], &db).expect("start");
    run_cli(&["stop", "working", "--last-state", "true"], &db).expect("stop --last-state");

    // Two entries: the start and the closing stop.
    let entries = datum_core::test_util::logged_entries(&db, "working");
    assert_eq!(entries.len(), 2, "expected start + stop");

    // The stop entry records the prior active state under extra_data.last_state.
    let stop = entries
        .iter()
        .find(|e| e.verb == Verb::Switch)
        .expect("stop entry exists");
    let extra = stop.data.as_ref().expect("extra_data present");
    assert_eq!(
        extra.get("last_state"),
        Some(&serde_json::json!(true)),
        "start opens state=true; stop --last-state records that",
    );

    // After the stop, the active state is false (block closed).
    let active = db
        .get_active_state(
            "working",
            timestamp(utc_now() + chrono::Duration::seconds(1)),
        )
        .unwrap();
    assert_eq!(active, serde_json::json!(false));
}

#[test]
fn stop_last_state_errors_when_no_open_block() {
    let db = fresh_db();
    let err = run_cli(&["stop", "mood", "-l", "happy"], &db).expect_err("no open block → error");
    assert!(
        err.to_string().contains("No open block"),
        "error should mention missing open block, got: {err}"
    );
}

#[test]
fn switch_to_same_state_is_surfaced_live_not_stored() {
    // S6 supersedes the old dedup-error behavior: a switch whose value
    // equals the field's current active state still lands. da-acft:
    // `repeated_state` is now computed live from `entries` rather than
    // stored as a row in `integrity_warnings`, so assert via the live
    // query — `list_integrity_warnings` no longer returns it.
    use datum_core::integrity::{self, IntegrityKind, ListFilter};
    let db = fresh_db();

    run_cli(&["switch", "mood", "happy", "-t=-1"], &db).expect("first switch");
    run_cli(&["switch", "mood", "happy"], &db).expect("repeat switch must not error");

    let entries = datum_core::test_util::logged_entries(&db, "mood");
    assert_eq!(entries.len(), 2, "both switches landed");

    let stored = db
        .list_integrity_warnings(&ListFilter {
            kind: Some(IntegrityKind::SameStateRepeat),
            pending: Some(true),
        })
        .unwrap();
    assert!(
        stored.is_empty(),
        "da-acft: no stored same_state_repeat rows; live query is the source of truth",
    );

    let hits = integrity::list_repeated_states(db.conn()).unwrap();
    assert_eq!(
        hits.len(),
        1,
        "live query should flag the trailing `happy` repeat",
    );
    assert_eq!(hits[0].field, "mood");
}

/// da-0sjt8 (vividn, 2026-10-12): a moment of the state in force — «ran
/// 10k» at the end of a run — carries data, not a repeat. Typed as a
/// compound switch it is one MOMENT point-switch (da-xkx16); typed bare, a MOMENT
/// point. A block inside the run does not matter.
#[test]
fn same_state_moment_is_not_a_repeat() {
    use datum_core::integrity;
    for tail in [
        &[
            "switch",
            "body",
            "run",
            "-m",
            "distanceKm=10",
            "-t=-10",
            ",",
            "switch",
            "body",
            "stretch",
        ][..],
        &["switch", "body", "run", "-m", "distanceKm=10", "-t=-10"][..],
    ] {
        let db = fresh_db();
        run_cli(&["switch", "body", "run", "-t=-70"], &db).expect("run");
        run_cli(&["switch", "body", "lift", "-t=-50", "3"], &db).expect("lift block");
        run_cli(tail, &db).expect("moment");

        let moment = datum_core::test_util::logged_entries(&db, "body")
            .into_iter()
            .find(|e| e.data.is_some())
            .expect("the moment landed");
        assert!(
            moment.dur.as_ref().is_some_and(|d| d.is_instant()),
            "{tail:?}: {:?}",
            moment.dur
        );
        let hits = integrity::list_repeated_states(db.conn()).unwrap();
        assert!(
            hits.is_empty(),
            "{tail:?}: a same-state moment flagged: {hits:?}"
        );
    }
}

#[test]
fn switch_to_different_state_is_not_a_repeat() {
    use datum_core::integrity;
    let db = fresh_db();

    run_cli(&["switch", "mood", "happy", "-t=-1"], &db).expect("first switch");
    run_cli(&["switch", "mood", "sad"], &db).expect("switch to sad");

    let hits = integrity::list_repeated_states(db.conn()).unwrap();
    assert!(
        hits.is_empty(),
        "genuine state change should not show up as a repeated state",
    );
}

#[test]
fn switch_last_state_assertion_match_files_no_conflict() {
    // S6: `-L=<v>` is an assertion. When it matches the computed prior state,
    // no mismatch is filed.
    use datum_core::integrity::{IntegrityKind, ListFilter};
    let db = fresh_db();

    run_cli(&["switch", "mood", "happy", "-t=-2"], &db).expect("seed happy");
    run_cli(&["switch", "mood", "sad", "-L=happy"], &db).expect("assertion matches");

    let conflicts = db
        .list_integrity_warnings(&ListFilter {
            kind: Some(IntegrityKind::LastStateMismatch),
            pending: Some(true),
        })
        .unwrap();
    assert!(conflicts.is_empty(), "matching assertion files no conflict");

    // The assertion is persisted on the triggering entry regardless.
    let sad = db
        .entries_for_field("mood", None)
        .unwrap()
        .into_iter()
        .find(|e| e.state.as_ref() == Some(&serde_json::json!("sad")))
        .expect("sad entry present");
    assert_eq!(
        sad.user_asserted_last_state,
        Some(serde_json::json!("happy"))
    );
}

#[test]
fn switch_last_state_assertion_mismatch_files_conflict() {
    // S6: `-L=<v>` asserts something that disagrees with history → file a
    // `last_state_mismatch` conflict, but still land the entry.
    use datum_core::integrity::{IntegrityKind, ListFilter};
    let db = fresh_db();

    run_cli(&["switch", "mood", "happy", "-t=-2"], &db).expect("seed happy");
    // User thinks prior state was "sad", but history says "happy".
    run_cli(&["switch", "mood", "grumpy", "-l=sad"], &db).expect("assertion still lands");

    let entries = datum_core::test_util::logged_entries(&db, "mood");
    assert_eq!(entries.len(), 2, "grumpy entry still lands");

    let conflicts = db
        .list_integrity_warnings(&ListFilter {
            kind: Some(IntegrityKind::LastStateMismatch),
            pending: Some(true),
        })
        .unwrap();
    assert_eq!(conflicts.len(), 1, "one last_state_mismatch filed");
    assert_eq!(
        conflicts[0].local_entry.user_asserted_last_state,
        Some(serde_json::json!("sad"))
    );
}

/// da-n86g3: `-l` takes its value as v2's `-L` did, so `-l happy` is the
/// assertion and not `-l` plus a duration `happy`; a bare one is refused,
/// as a bare `-L` is (da-ovnf9).
#[test]
fn last_state_takes_the_next_word_as_its_value() {
    let db = fresh_db();
    run_cli(&["switch", "mood", "happy", "-t=-1"], &db).expect("first switch");
    run_cli(&["switch", "mood", "sad", "-l", "happy"], &db).expect("-l happy");

    let sad = db
        .entries_for_field("mood", None)
        .unwrap()
        .into_iter()
        .find(|e| e.state.as_ref() == Some(&serde_json::json!("sad")))
        .expect("sad entry present");
    assert_eq!(
        sad.user_asserted_last_state,
        Some(serde_json::json!("happy"))
    );
    assert_eq!(sad.dur, None, "`happy` is not a duration");

    for (bare, flag) in [
        (&["switch", "mood", "ok", "-l"][..], "-l/--last-state"),
        (&["end", "mood", "--last-state"], "-l/--last-state"),
        (&["switch", "mood", "ok", "-L"], "-L/--ensure-last-state"),
        (
            &["end", "mood", "--ensure-last-state"],
            "-L/--ensure-last-state",
        ),
    ] {
        let err = run_cli(bare, &db).expect_err("a bare -l or -L is a usage error");
        assert!(err.to_string().contains(flag), "{bare:?}: {err}");
    }
}

#[test]
fn switch_moment_records_point_in_time() {
    let db = fresh_db();
    // da-gvcen: declare the field up front — a FIRST log declares its own
    // field in a `following_state`, which makes it a compound verb. What
    // is under test here is the `--moment` rule, not the declaration.
    run_cli(&["setup", "mood", "--verb", "switch"], &db).expect("declare mood");
    run_cli(&["switch", "mood", "happy", "--moment"], &db).expect("moment switch");

    let entries = datum_core::test_util::logged_entries(&db, "mood");
    assert_eq!(entries.len(), 1);
    let e = &entries[0];

    // da-64yd: `switch foo -m` records a MOMENT (mirrors `start -m`), not a
    // zero-span PT0S. A moment anchors a time but spans nothing.
    e.at.as_ref().expect("at set");
    assert!(
        e.dur.as_ref().is_some_and(datum_core::dur::Dur::is_moment),
        "--moment must set dur to MOMENT, got {:?}",
        e.dur
    );
    assert!(
        e.computed_start_time().is_none(),
        "MOMENT carries no span to walk back over"
    );
    assert_eq!(e.verb, Verb::Point);

    // Short-flag form (-m) also works.
    let db2 = fresh_db();
    run_cli(&["switch", "mood", "happy", "-m"], &db2).expect("short -m");
    let e2 = &datum_core::test_util::logged_entries(&db2, "mood")[0];
    assert!(
        e2.dur.as_ref().is_some_and(datum_core::dur::Dur::is_moment),
        "short -m must set dur to MOMENT, got {:?}",
        e2.dur
    );
    assert!(e2.computed_start_time().is_none());
}

/// da-xkx16 (vividn, 2026-11-02: «dur=0 should probably get set to
/// MOMENT»): a zero duration typed in any spelling, on any command, is
/// stored as the moment it is and read as a `point`. Each is its field's
/// second entry, so no first-log declaration rides along.
#[test]
fn a_zero_duration_is_stored_as_a_moment() {
    let lines: [&[&str]; 7] = [
        &["on", "nap", "-y", "-t", "21:30", "0"],
        &["occur", "tea", "-y", "-t", "21:40", "dur=0"],
        &["occur", "tea", "-y", "-t", "21:41", "dur=PT0S"],
        &["start", "nap", "-y", "-t", "21:42", "0m"],
        &["stop", "nap", "-y", "-t", "21:43", "0m±1m"],
        &["occur", "tea", "-y", "start_time=21:44", "end_time=21:44"],
        &["occur", "tea", "-y", "start_time=21:45", "dur=0"],
    ];
    for line in lines {
        let db = fresh_db();
        run_cli(&[line[0], line[1], "-y", "-t", "20:00"], &db).expect("first entry");
        run_cli(line, &db).expect("zero duration");
        let entries = datum_core::test_util::logged_entries(&db, line[1]);
        let e = entries
            .iter()
            .max_by_key(|e| e.at.as_ref().map(|t| t.utc()))
            .unwrap();
        assert_eq!(
            e.dur
                .as_ref()
                .map(datum_core::dur::Dur::to_storage_string)
                .as_deref(),
            Some("MOMENT"),
            "{line:?}"
        );
        assert_eq!(e.verb, Verb::Point, "{line:?}");
    }
    // An update to a zero duration is one too.
    let db = fresh_db();
    run_cli(&["occur", "tea", "-y", "-t", "20:00"], &db).expect("first entry");
    run_cli(&["start", "tea", "-y", "-t", "21:00", "10m"], &db).expect("block");
    let last = |db: &Db| {
        datum_core::test_util::logged_entries(db, "tea")
            .into_iter()
            .max_by_key(|e| e.at.as_ref().map(|t| t.utc()))
            .unwrap()
    };
    let hid = last(&db).hid.to_string();
    run_cli(&["update", &hid, "dur=0"], &db).expect("update");
    let e = last(&db);
    assert!(
        e.dur.as_ref().is_some_and(datum_core::dur::Dur::is_moment),
        "{:?}",
        e.dur
    );
}

#[test]
fn derived_alias_from_spec_routes_to_switch() {
    let db = fresh_db();

    // Define a spec with allowed states — each state is a word, read live
    // from the spec, expanding to `change <field> <state>` (da-oklbf).
    spec_builder("mood").verb(Action::Switch).save(&db);
    let mut spec = db.load_spec("mood").unwrap().unwrap();
    spec.allowed_states = Some(vec!["happy".into(), "sad".into()]);
    db.save_field_spec(&spec).unwrap();

    // Sanity: the state's word resolves.
    let happy_alias = db.lookup_alias("happy").unwrap().expect("happy alias");
    assert_eq!(happy_alias.expands_to, "change mood happy");

    // `datum happy` → `datum switch mood happy` — routed through the CLI pre-pass.
    run_cli(&["happy"], &db).expect("derived alias dispatch");

    let entries = datum_core::test_util::logged_entries(&db, "mood");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].verb, Verb::Switch);
    assert_eq!(entries[0].state.as_ref(), Some(&serde_json::json!("happy")));
}

#[test]
fn find_open_block_returns_none_when_no_state() {
    let db: Db = fresh_db();
    assert!(db
        .find_open_block("nothing", now_timestamp())
        .unwrap()
        .is_none());
}
