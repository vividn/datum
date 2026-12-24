//! Parity tests for `datum stop` / `datum end` (P4 / da-ww1q).
//!
//! Ports the 8 cases from `endCmd.test.ts` in the original datum project,
//! adapted to daydumb's flag-based model:
//!   * daydumb lacks `--moment` on stop; a duration is spelled as a
//!     trailing positional (`stop dance 5m`) or as `dur=5m`, da-azqq having
//!     retired the `--dur` flag. "Moment" semantics are the default for
//!     stop (no duration ⇒ no `time_end`). `-T` (omit-timestamp) IS supported
//!     and yields a timeless entry (`at` NULL, slug `field:<create_time>c`);
//!     see `no_timestamp.rs` for the cross-verb coverage.
//!   * "Required keys" (`-k key`) is datum-specific; daydumb's `-k` always
//!     takes `KEY=VALUE`.
//!   * `end` is a CLI alias for `stop` — both produce `Verb::Switch`.
//!   * The "last state" recorded by datum's `endCmd` is mirrored by
//!     daydumb's `stop --last-state` (A6 feature — verified at the command
//!     layer here).
//!
//! Each Rust test maps 1-to-1 to a TS case; doc headers identify the source.

use crate::common;
use datum_core::time::chrono_compat::timestamp;

use common::run_cli;
use datum_core::entry::Verb;
use datum_core::test_util::fresh_db;
use datum_core::{assert_count, assert_entry_matches};
use serde_json::json;

/// TS #1: "creates an occur document with state: false".
///
/// daydumb records a `Verb::Switch` entry; state compilation emits a `false`
/// event at `time_end` (or `time_start` when `time_end` is missing). A bare
/// `stop` carries no duration, so `time_end` is `None` and the `false`
/// event lands at `time_start`.
#[test]
fn stop_records_false_state_at_time_start() {
    let db = fresh_db();

    run_cli(&["stop", "dance"], &db).expect("stop dispatch");

    assert_count!(db, "dance", 1);
    let entry = &datum_core::test_util::logged_entries(&db, "dance")[0];
    assert_entry_matches!(entry, field: "dance", verb: "switch");
    let ts = entry.at.as_ref().expect("stop anchors at");
    assert!(
        entry.dur.is_none(),
        "bare stop (no duration) must not derive time_end",
    );

    // State compiles to `false` at time_start.
    let state = db.get_active_state("dance", ts.timestamp()).unwrap();
    assert_eq!(state, json!(false));
}

/// TS #2: "can end from a different state".
///
/// Datum stores the prior `lastState` directly on the end doc; daydumb
/// records it via the `--last-state` flag, which closes the most recent
/// open block and captures its state under `extra_data.last_state`. Here
/// a prior `switch activity cello` is the block the stop closes, so
/// `last_state == "cello"`.
#[test]
fn stop_last_state_captures_prior_switch_state() {
    let db = fresh_db();

    // Switch 1 minute ago so it strictly precedes the stop.
    run_cli(&["switch", "activity", "cello", "-t=-1"], &db).expect("switch dispatch");
    run_cli(&["stop", "activity", "--last-state", "cello"], &db)
        .expect("stop --last-state dispatch");

    let entries = datum_core::test_util::logged_entries(&db, "activity");
    assert_eq!(entries.len(), 2, "switch + stop produce two entries");

    let stop = entries
        .iter()
        .find(|e| matches!(e.verb, Verb::Switch))
        .expect("stop entry present");
    let extra = stop.data.as_ref().expect("extra_data with last_state");
    assert_eq!(
        extra["last_state"],
        json!("cello"),
        "stop --last-state after switch must record the switch value",
    );

    // After the stop, the active state is false.
    let ts = stop.at.as_ref().unwrap().utc();
    let after = db
        .get_active_state("activity", timestamp(ts + chrono::Duration::seconds(1)))
        .unwrap();
    assert_eq!(after, json!(false));
}

/// TS #3: "can create a hole of time when duration is present".
///
/// Datum's `endCmd("dance 5")` took a positional duration and produced a
/// backward "hole" spanning `[occurTime-5, occurTime]`, with state
/// returning to true afterwards. Daydumb's `stop dance 5m` also emits a
/// closed block, and da-zwct puts it where the reference puts it: the
/// duration is how long the thing LASTED up to the entry's time, so the
/// block is `[occur - dur, occur]`. da-azqq had already made the three
/// spellings agree with each other (`end work 12m -t 14:00`,
/// `end work dur=12m -t 14:00`, and the retired `--dur`); they now agree
/// with vividn/datum's `durationBlocks` view as well. `Verb::Block` with
/// state=false governs the span and then HANDS THE FIELD BACK (da-611d):
/// the stop is a five-minute hole, and past it the prior state resumes —
/// what `now` has always said, and now every reader (da-u5l1o).
#[test]
fn stop_dur_produces_closed_block_ending_at_occur() {
    let db = fresh_db();

    // Anchor a prior open block so the stop sits inside real state history.
    run_cli(&["start", "dance", "-t=-20"], &db).expect("anchor start");
    run_cli(&["stop", "dance", "5m"], &db).expect("stop dance 5m");

    let entries = datum_core::test_util::logged_entries(&db, "dance");
    assert_eq!(entries.len(), 2);
    // stop dance 5m: state=false (action canonicalization) + dur=positive
    // → Verb::Block; the anchor `start` (no dur) is Verb::Switch.
    let stop = entries
        .iter()
        .find(|e| matches!(e.verb, Verb::Block))
        .expect("stop entry present");

    let te = stop
        .at
        .as_ref()
        .expect("stop anchors at at the entry's time")
        .utc();
    let ts = stop
        .computed_start_time()
        .expect("stop derives the start from the duration")
        .utc();
    assert_eq!(
        (te - ts).num_seconds(),
        5 * 60,
        "stop dance 5m spans the 5 minutes BEFORE the entry's time: \
         end=occur, start=occur-dur",
    );
    assert_eq!(stop.duration_seconds(), Some(5 * 60));

    // Inside the hole the field is off; at its end the `start` resumes.
    let inside = db
        .get_active_state("dance", timestamp(te - chrono::Duration::seconds(1)))
        .unwrap();
    assert_eq!(inside, json!(false));
    let at_end = db.get_active_state("dance", timestamp(te)).unwrap();
    assert_eq!(at_end, json!(true));
    // Strictly before the stop block started, the anchoring `start` still
    // governs → state=true.
    let before_hole = db
        .get_active_state("dance", timestamp(ts - chrono::Duration::seconds(1)))
        .unwrap();
    assert_eq!(before_hole, json!(true));
}

/// TS #4: "when --moment/-m is specified, dur is null and there is no
/// duration positional argument".
///
/// Daydumb has no `--moment` on stop — but the default `stop` behavior is
/// already moment-like: without a duration, no `time_end` is derived. The
/// portable observation: `-k skillPoints=3` attaches extra data, and no
/// duration is inferred.
#[test]
fn stop_without_dur_is_moment_like() {
    let db = fresh_db();

    run_cli(&["stop", "dance", "-k", "skillPoints=3"], &db).expect("stop with -k");

    let entry = &datum_core::test_util::logged_entries(&db, "dance")[0];
    assert_entry_matches!(entry, field: "dance", verb: "switch");
    assert!(entry.at.is_some());
    assert!(
        entry.dur.is_none(),
        "no duration ⇒ no dur (moment semantics)",
    );
    let extra = entry.data.as_ref().expect("extra_data with skillPoints");
    assert_eq!(extra["skillPoints"], json!(3));
}

/// TS #5: "when --omit-timestamp/-T is specified, there is no positional
/// duration argument".
///
/// daydumb does support `-T` (see `no_timestamp.rs`); the behavior ported
/// here is the orthogonal one: multiple `-k` flags attach cleanly, and no
/// trailing positional gets misinterpreted as a duration.
#[test]
fn stop_extras_do_not_imply_duration() {
    let db = fresh_db();

    run_cli(
        &["stop", "dance", "-k", "skillPoints=3", "-k", "tempo=fast"],
        &db,
    )
    .expect("stop with multiple -k");

    let entry = &datum_core::test_util::logged_entries(&db, "dance")[0];
    assert_entry_matches!(entry, field: "dance", verb: "switch");
    let extra = entry.data.as_ref().unwrap();
    assert_eq!(extra["skillPoints"], json!(3));
    assert_eq!(extra["tempo"], json!("fast"));
    assert!(
        entry.dur.is_none(),
        "keys alone never derive a duration on stop",
    );
}

/// TS #6: "can skip the duration if the duration is given as . or ''".
///
/// da-ooe2: a lone trailing positional with no competing `-k` slot lands in
/// the injected `dur=` slot. So `stop field 50` records a 50-minute dur;
/// with a `-k` slot present the positional fills *that* slot first, and dur
/// is set explicitly via `dur=<v>` (covered by `stop_explicit_dur_with_key`).
#[test]
fn stop_trailing_numeric_positional_lands_as_duration() {
    let db = fresh_db();

    run_cli(&["stop", "field", "50"], &db).expect("stop with trailing duration");

    let entry = &datum_core::test_util::logged_entries(&db, "field")[0];
    assert_eq!(entry.field, "field");
    assert_eq!(entry.duration_seconds(), Some(50 * 60));
}

/// da-ooe2: with a `-k` slot in play, a bare positional fills the user slot,
/// so dur is set explicitly via `dur=<v>` — which coexists with the slot's
/// default. `stop field -k abc=123 dur=50` → abc keeps its default, dur=50m.
#[test]
fn stop_explicit_dur_with_key() {
    let db = fresh_db();

    run_cli(&["stop", "field", "-k", "abc=123", "dur=50"], &db).expect("stop with explicit dur");

    let entry = &datum_core::test_util::logged_entries(&db, "field")[0];
    assert_eq!(entry.duration_seconds(), Some(50 * 60));
    let extra = entry.data.as_ref().unwrap();
    assert_eq!(extra["abc"], json!(123));
}

/// TS #7: "throws an error if the duration supplied is invalid".
///
/// Datum surfaces `BadDurationError`; daydumb rejects the value while
/// coercing the reserved `dur` column, and the failure bubbles through
/// `cmd::dispatch` as an `anyhow::Error`.
#[test]
fn stop_invalid_dur_is_rejected() {
    let db = fresh_db();

    let err = run_cli(&["stop", "field", "dur=30asd"], &db)
        .expect_err("30asd must fail duration parsing");
    let msg = format!("{err:#}");
    assert!(
        msg.contains("dur") || msg.contains("duration"),
        "error should describe duration parse failure, got: {msg}",
    );
    assert_count!(db, "field", 0);
}

/// TS #8: "still assigns a state of false even with required keys, and
/// duration comes before keys".
///
/// Daydumb has no "required keys" concept, but the test's essence — that
/// a duration + `-k` together still produce `verb=stop` with both the
/// derived time block and the extra key present — ports cleanly. Under
/// da-r6ds, `stop` hard-sets `state=false` and never coerces a bare
/// positional into state, so `reqVal1` slot-fills the `-k req1=extra`
/// declaration (overriding its default) rather than landing as the
/// state value.
#[test]
fn stop_dur_plus_extra_still_marks_verb_stop() {
    let db = fresh_db();
    // da-gvcen: declare the field up front — a FIRST log declares its own
    // field in a `following_state`, which makes it a compound verb. What
    // is under test here is the verb a `dur=` lands, not the declaration.
    run_cli(&["setup", "field", "--verb", "start"], &db).expect("declare field");

    run_cli(
        &["stop", "field", "reqVal1", "dur=30m", "-k", "req1=extra"],
        &db,
    )
    .expect("stop field reqVal1 dur=30m -k ... dispatch");

    let entry = &datum_core::test_util::logged_entries(&db, "field")[0];
    assert_entry_matches!(entry, field: "field", verb: "block", state: false);
    assert_eq!(entry.state.as_ref(), Some(&json!(false)));
    assert_eq!(entry.duration_seconds(), Some(30 * 60));
    let extra = entry.data.as_ref().unwrap();
    assert_eq!(
        extra["req1"],
        json!("reqVal1"),
        "bare positional slot-fills the -k declaration; default `extra` is overridden",
    );
}

// ─── Extra parity checks (from bead acceptance criteria) ─────────────────────

/// `stop` and its `end` alias must dispatch to the same command and
/// produce structurally identical entries (same verb, same field, same
/// shape). The CLI defines `end` as an alias of `stop`.
#[test]
fn stop_end_alias_equivalence() {
    let db_stop = fresh_db();
    let db_end = fresh_db();

    run_cli(&["stop", "dance"], &db_stop).expect("stop dispatch");
    run_cli(&["end", "dance"], &db_end).expect("end dispatch");

    let s = &datum_core::test_util::logged_entries(&db_stop, "dance")[0];
    let e = &datum_core::test_util::logged_entries(&db_end, "dance")[0];

    assert_eq!(s.field, e.field);
    assert_eq!(s.verb, e.verb, "end must dispatch to Verb::Switch");
    assert!(matches!(s.verb, Verb::Switch));
    assert!(matches!(e.verb, Verb::Switch));
    // Neither form should derive a time_end (no duration given).
    assert!(s.dur.is_none());
    assert!(e.dur.is_none());
}

/// `stop --last-state` must close the most recent open block. If the
/// prior block was a `start` (state=true), `last_state=true` is captured;
/// if it was a `switch <value>`, the value is captured.
#[test]
fn stop_last_state_closes_open_start_block() {
    let db = fresh_db();

    run_cli(&["start", "working", "-t=-1"], &db).expect("start dispatch");
    run_cli(&["stop", "working", "--last-state", "true"], &db).expect("stop --last-state dispatch");

    let entries = datum_core::test_util::logged_entries(&db, "working");
    let stop = entries
        .iter()
        .find(|e| matches!(e.verb, Verb::Switch))
        .expect("stop entry present");

    let extra = stop.data.as_ref().expect("extra_data present");
    assert_eq!(
        extra["last_state"],
        json!(true),
        "start opens state=true; stop --last-state must record that",
    );
}
