//! D5 + C4e acceptance tests — no double-start error; overlaps route to
//! the integrity-warnings queue; auto-resolver closes obvious cases; the
//! `now` overlap banner and the pending-warning header behave as
//! documented. The `datum integrity` CLI surface was removed in da-z46t;
//! the remaining DB-level tests cover the detection and (internal)
//! resolution paths that still back `datum check` — the sync-conflict
//! CLI (`datum conflicts`) is covered in `conflicts_cmd.rs`.

use crate::common;
use datum_parse::time::chrono_compat::timestamp;

use std::collections::HashMap;

use common::run_cli;
use datum_cli::output::{render_pending_integrity_warning, render_snapshot, strip_ansi};
use datum_core::db::{NowFieldActive, NowSnapshot, TrackedField, NOW_SCHEMA_ID};
use datum_core::integrity::{IntegrityKind, ListFilter, Resolution};
use datum_core::test_util::fresh_db;
use datum_parse::time::now_timestamp;
use serde_json::Value as JsonValue;

fn tracked(field: &str) -> TrackedField {
    TrackedField {
        field: field.to_string(),
        ignored: false,
        color: None,
    }
}

// ─── double-start ────────────────────────────────────────────────────────────

#[test]
fn double_start_does_not_error() {
    // Two `datum start` invocations for the same field back-to-back must
    // both succeed — D5's core guarantee: never refuse data entry.
    let db = fresh_db();
    run_cli(&["start", "workout"], &db).expect("first start dispatch");
    run_cli(&["start", "workout"], &db).expect("second start must not error");

    let entries = datum_core::test_util::logged_entries(&db, "workout");
    assert_eq!(entries.len(), 2, "both start entries must be present");
}

#[test]
fn double_start_creates_conflict_row() {
    // The second `start` on an already-open field lands, AND a
    // `double_open` conflict row is filed for later review.
    let db = fresh_db();
    // Space the starts by 1 minute so their content_hashes differ and
    // neither path trips dedup.
    run_cli(&["start", "workout", "-t=-1"], &db).expect("first start");
    run_cli(&["start", "workout"], &db).expect("second start");

    let conflicts = db
        .list_integrity_warnings(&ListFilter {
            kind: Some(IntegrityKind::DoubleOpen),
            pending: Some(true),
        })
        .unwrap();
    assert_eq!(
        conflicts.len(),
        1,
        "one double_open conflict filed; got {}",
        conflicts.len()
    );
    let c = &conflicts[0];
    assert_eq!(c.kind, IntegrityKind::DoubleOpen);
    assert!(
        c.remote_entry.is_some(),
        "double_open carries the older counterpart"
    );
    assert_eq!(c.local_entry.field, "workout");
}

#[test]
fn deleting_trigger_entry_suppresses_double_open_warning() {
    // da-sidz: after the entry that caused a double_open is soft-deleted,
    // the integrity problem no longer exists in the live dataset, so the
    // stored warning must stop surfacing. Previously `list` ignored
    // `deleted_at`, so `datum check` kept reporting the double-open forever.
    let db = fresh_db();
    run_cli(&["start", "workout", "-t=-1"], &db).expect("first start");
    run_cli(&["start", "workout"], &db).expect("second start (double-open)");

    let filter = ListFilter {
        kind: Some(IntegrityKind::DoubleOpen),
        pending: Some(true),
    };
    let conflicts = db.list_integrity_warnings(&filter).unwrap();
    assert_eq!(conflicts.len(), 1, "double_open filed before deletion");

    // Delete the trigger entry (the second start) via the CLI, mirroring
    // the bead repro.
    let trigger_slug = conflicts[0].entry_slug.clone();
    run_cli(&["del", &trigger_slug], &db).expect("delete trigger entry");

    let after = db.list_integrity_warnings(&filter).unwrap();
    assert!(
        after.is_empty(),
        "double_open warning must not surface once the trigger is soft-deleted; got {}",
        after.len()
    );
}

// ─── orphan end ──────────────────────────────────────────────────────────────

#[test]
fn orphan_end_does_not_error() {
    // A `stop` on a field that has never been started must still write
    // the stop entry.
    let db = fresh_db();
    run_cli(&["stop", "workout"], &db).expect("orphan stop must not error");
    let entries = datum_core::test_util::logged_entries(&db, "workout");
    assert_eq!(entries.len(), 1, "orphan stop entry lands");
    assert_eq!(entries[0].verb, datum_core::entry::Verb::Switch);
}

#[test]
fn orphan_end_creates_conflict_row() {
    // Orphan stop files an `orphan_end` conflict. `remote_entry` is None
    // because there's no counterpart to point at.
    let db = fresh_db();
    run_cli(&["stop", "workout"], &db).expect("orphan stop");

    let conflicts = db
        .list_integrity_warnings(&ListFilter {
            kind: Some(IntegrityKind::OrphanEnd),
            pending: Some(true),
        })
        .unwrap();
    assert_eq!(conflicts.len(), 1, "one orphan_end conflict filed");
    let c = &conflicts[0];
    assert!(
        c.remote_entry.is_none(),
        "orphan_end has no remote counterpart"
    );
}

// ─── auto-resolver ───────────────────────────────────────────────────────────

#[test]
fn auto_resolver_closes_older_open_after_delay() {
    // Two opens, then auto-resolver (with min_age=0 so the conflict is
    // immediately eligible). The older ongoing should get a dur covering
    // the gap up to the newer's at, and the conflict should be
    // marked auto_close_older.
    //
    // Under v3 verbs (da-nm5b): older was Switch state=true; after close
    // it becomes Block (state still true, dur set). Newer remains Switch
    // — under v3 a "still open" event is just a Switch with no dur, so
    // entry_shape = Point (the legacy `Ongoing` shape no longer exists).
    use datum_core::entry::{EntryShape, Verb};

    let db = fresh_db();
    run_cli(&["start", "workout", "-t=-5"], &db).expect("older start");
    run_cli(&["start", "workout"], &db).expect("newer start");

    // Sanity: one conflict pending.
    let pending = db
        .list_integrity_warnings(&ListFilter {
            kind: Some(IntegrityKind::DoubleOpen),
            pending: Some(true),
        })
        .unwrap();
    assert_eq!(pending.len(), 1, "pre-resolve: one pending conflict");

    // min_age_secs = 0 — conflict is eligible immediately.
    let applied = db.auto_resolve_integrity(now_timestamp(), 0).unwrap();
    assert_eq!(applied.len(), 1, "auto-resolver applied once");
    assert_eq!(applied[0].kind, IntegrityKind::DoubleOpen);

    // The older ongoing is now a block (has dur). da-zwct: closing it
    // moves its stored instant to the newer's — a block stores its END —
    // so at no longer separates the two. Tell them apart by
    // whether they carry a `dur`.
    let entries = datum_core::test_util::logged_entries(&db, "workout");
    let older = entries
        .iter()
        .find(|e| e.dur.is_some())
        .expect("the closed older block carries a dur")
        .clone();
    let newer = entries
        .iter()
        .find(|e| e.dur.is_none())
        .expect("the newer open row stays dur-less")
        .clone();
    assert_eq!(
        older.shape(),
        EntryShape::Block,
        "older open should be closed into a block; got shape={:?}",
        older.shape()
    );
    assert!(older.dur.is_some(), "older open must have dur");
    assert_eq!(older.verb, Verb::Block, "older's verb re-derives to Block");
    // dur is stored at second precision under v3 (parse_iso_duration
    // returns whole-second chrono spans), so the older block's rounded
    // span can leave its end off the sub-second newer.at by < 1s.
    // The contract being tested is that the older block ends "at the
    // newer's start moment" — verified by bounding the gap rather than
    // exact equality. da-zwct: the end IS the stored at.
    let older_end = older.at.as_ref().unwrap().utc();
    let newer_start = newer.at.as_ref().unwrap().utc();
    let delta_ms = (older_end - newer_start).num_milliseconds().abs();
    assert!(
        delta_ms < 1000,
        "older's computed end ({older_end}) must be within 1s of newer's start ({newer_start}); got {delta_ms}ms"
    );
    // Newer remains a Switch with no dur — under v3 that's entry_shape=Point.
    assert_eq!(newer.verb, Verb::Switch);
    assert!(
        newer.dur.is_none(),
        "newer must remain dur-less (still 'open')"
    );
    assert_eq!(newer.shape(), EntryShape::Point);

    // Pending set should be empty now.
    let pending = db
        .list_integrity_warnings(&ListFilter {
            kind: None,
            pending: Some(true),
        })
        .unwrap();
    assert!(
        pending.is_empty(),
        "pending queue drained after auto-resolve"
    );
}

#[test]
fn auto_resolver_skips_if_kept_both() {
    // A conflict that the user has explicitly resolved with `--keep both`
    // must NOT be re-touched by the auto-resolver.
    let db = fresh_db();
    run_cli(&["start", "workout", "-t=-5"], &db).expect("older start");
    run_cli(&["start", "workout"], &db).expect("newer start");

    let pending = db
        .list_integrity_warnings(&ListFilter {
            kind: Some(IntegrityKind::DoubleOpen),
            pending: Some(true),
        })
        .unwrap();
    assert_eq!(pending.len(), 1);
    let hid = pending[0].hid.clone();

    // User explicitly keeps both.
    db.resolve_integrity_warning(&hid, Resolution::KeepBoth)
        .unwrap();

    // Auto-resolver runs — should find nothing eligible (resolution is
    // no longer NULL).
    let applied = db.auto_resolve_integrity(now_timestamp(), 0).unwrap();
    assert!(applied.is_empty(), "resolved conflict must not be reopened");

    // And the older entry should STILL be ongoing (no end_time was
    // written by anyone).
    let entries = datum_core::test_util::logged_entries(&db, "workout");
    for e in &entries {
        assert!(
            e.dur.is_none(),
            "keep_both must not have closed either entry"
        );
    }
}

// ─── datum now overlap warning ───────────────────────────────────────────────

#[test]
fn now_view_shows_overlap_warning() {
    // Two live ongoing entries on the same field produce an overlap
    // warning line above the field's `now` row.
    let db = fresh_db();
    // The first `start` declares the field (da-c8mh); no `track` needed.
    run_cli(&["start", "workout", "-t=-5"], &db).expect("older start");
    run_cli(&["start", "workout"], &db).expect("newer start");

    // Pull the overlap counts the way cmd_now does, then build a
    // NowSnapshot directly — bypassing the (retired in da-adoi)
    // `render_now_view(tracked, latest_map, …)` legacy signature.
    let entry = db.latest_entry_for_now("workout", None).unwrap().unwrap();
    let since = entry.at.as_ref().map(|t| t.utc());
    let state = entry.state.clone().unwrap_or(JsonValue::Null);
    let snap = NowSnapshot {
        schema: NOW_SCHEMA_ID,
        now: now_timestamp(),
        active: vec![NowFieldActive {
            field: "workout".to_string(),
            state,
            since: since.map(timestamp),
            verb: entry.verb.to_string(),
            color: None,
            entry,
        }],
        tracked_false: Vec::new(),
        ignored: Vec::new(),
    };
    let mut overlap = HashMap::new();
    overlap.insert(
        "workout".to_string(),
        db.open_count_for_field("workout").unwrap(),
    );
    let _ = tracked; // unused helper now; kept for symmetry across the file.

    let out = render_snapshot(&snap, &HashMap::new(), &overlap, true, None);
    let plain = strip_ansi(&out);
    assert!(
        plain.contains("overlapping opens"),
        "expected overlap warning in now view:\n{plain}"
    );
    assert!(
        plain.contains("datum check"),
        "warning must point user to `datum check`:\n{plain}"
    );
}

// ─── C4e: list filtering (Db layer) ──────────────────────────────────────────
//
// These exercise `ListFilter` and `Db::resolve_integrity_warning` directly.
// They were once named after `datum conflicts` subcommands, which read as
// coverage of a CLI that did not exist for a month (da-ttsm). The command
// surface is tested in `conflicts_cmd.rs`, through the binary.

#[test]
fn list_filter_defaults_to_pending_rows() {
    // File two conflicts, resolve one. The default list (no `--all`) must
    // only return the still-pending row.
    let db = fresh_db();
    run_cli(&["start", "workout", "-t=-5"], &db).expect("older start");
    run_cli(&["start", "workout"], &db).expect("newer start");
    run_cli(&["start", "shower", "-t=-5"], &db).expect("shower older");
    run_cli(&["start", "shower"], &db).expect("shower newer");

    let all = db
        .list_integrity_warnings(&ListFilter {
            kind: None,
            pending: None,
        })
        .unwrap();
    assert_eq!(all.len(), 2, "two conflicts filed pre-resolution");

    // Resolve one explicitly so the other stays pending.
    let target = all
        .iter()
        .find(|c| c.local_entry.field == "workout")
        .expect("workout conflict")
        .clone();
    db.resolve_integrity_warning(&target.hid, Resolution::KeepBoth)
        .unwrap();

    let pending = db
        .list_integrity_warnings(&ListFilter {
            kind: None,
            pending: Some(true),
        })
        .unwrap();
    assert_eq!(pending.len(), 1, "default list should only show pending");
    assert_eq!(pending[0].local_entry.field, "shower");
}

#[test]
fn list_filter_without_pending_includes_resolved_rows() {
    // Same setup as above, but with `pending: None` (the `--all` form)
    // we should see both rows including the resolved one.
    let db = fresh_db();
    run_cli(&["start", "workout", "-t=-5"], &db).expect("older start");
    run_cli(&["start", "workout"], &db).expect("newer start");
    run_cli(&["start", "shower", "-t=-5"], &db).expect("shower older");
    run_cli(&["start", "shower"], &db).expect("shower newer");

    let all = db
        .list_integrity_warnings(&ListFilter {
            kind: None,
            pending: None,
        })
        .unwrap();
    let target = all[0].clone();
    db.resolve_integrity_warning(&target.hid, Resolution::KeepBoth)
        .unwrap();

    let after = db
        .list_integrity_warnings(&ListFilter {
            kind: None,
            pending: None,
        })
        .unwrap();
    assert_eq!(after.len(), 2, "--all list returns both rows");
    let resolved_count = after.iter().filter(|c| c.resolution.is_some()).count();
    let pending_count = after.iter().filter(|c| c.resolution.is_none()).count();
    assert_eq!(resolved_count, 1);
    assert_eq!(pending_count, 1);
}

// ─── C4e: now warning ────────────────────────────────────────────────────────

#[test]
fn now_view_shows_conflict_warning_when_pending() {
    // The header helper renders a warning line for non-zero counts and
    // a blank for zero; both forms must satisfy callers that always
    // print `render_pending_integrity_warning(n)`.
    assert_eq!(render_pending_integrity_warning(0), "");

    let one = render_pending_integrity_warning(1);
    assert!(one.contains("1 unresolved integrity warning"));
    assert!(
        !one.contains("1 unresolved integrity warnings"),
        "singular form for n=1, got: {one:?}"
    );
    assert!(one.contains("datum check"));

    let many = render_pending_integrity_warning(3);
    assert!(many.contains("3 unresolved integrity warnings"));
    assert!(many.contains("datum check"));
}

// ─── C4e: pending_integrity_count ─────────────────────────────────────────────

#[test]
fn pending_integrity_count_excludes_resolved() {
    // The `now` view calls `db.pending_integrity_count` to decide whether
    // to print the header. Make sure resolved rows don't count.
    let db = fresh_db();
    assert_eq!(db.pending_integrity_count().unwrap(), 0);

    run_cli(&["start", "workout", "-t=-5"], &db).expect("older");
    run_cli(&["start", "workout"], &db).expect("newer");
    assert_eq!(db.pending_integrity_count().unwrap(), 1);

    // Resolve it; count drops to 0.
    let pending = db
        .list_integrity_warnings(&ListFilter {
            kind: None,
            pending: Some(true),
        })
        .unwrap();
    db.resolve_integrity_warning(&pending[0].hid, Resolution::KeepBoth)
        .unwrap();
    assert_eq!(db.pending_integrity_count().unwrap(), 0);
}

#[test]
fn pending_integrity_count_excludes_soft_deleted_trigger() {
    // da-sidz: the `now`-view count must agree with `datum check` — a
    // double-open whose trigger entry was deleted no longer counts.
    let db = fresh_db();
    run_cli(&["start", "workout", "-t=-5"], &db).expect("older");
    run_cli(&["start", "workout"], &db).expect("newer (double-open)");
    assert_eq!(db.pending_integrity_count().unwrap(), 1);

    let pending = db
        .list_integrity_warnings(&ListFilter {
            kind: Some(IntegrityKind::DoubleOpen),
            pending: Some(true),
        })
        .unwrap();
    run_cli(&["del", &pending[0].entry_slug], &db).expect("delete trigger");
    assert_eq!(
        db.pending_integrity_count().unwrap(),
        0,
        "deleting the trigger entry must drop the pending count"
    );
}

// ─── stored findings outlive their fix (da_awwi17n3) ────────────────────────

/// The pending stored kinds `datum check` and every picture's red line
/// read (`integrity::pending`).
fn stored_kinds(db: &datum_core::db::Db) -> Vec<IntegrityKind> {
    let found = datum_core::integrity::pending(db.conn(), None).unwrap();
    found.stored.into_iter().map(|w| w.unwrap().kind).collect()
}

#[test]
fn orphan_end_clears_when_the_start_is_backfilled() {
    let db = fresh_db();
    run_cli(&["end", "f", "-y", "-t", "11:00"], &db).unwrap();
    assert_eq!(stored_kinds(&db), [IntegrityKind::OrphanEnd]);
    run_cli(&["start", "f", "-y", "-t", "10:00"], &db).unwrap();
    assert_eq!(stored_kinds(&db), []);
}

/// Two blocks on `f`, 10:00–11:00 then 10:30–11:30, the second filed as
/// overlapping the first; their hids, oldest first.
fn two_overlapping(db: &datum_core::db::Db) -> Vec<String> {
    run_cli(&["start", "f", "60m", "-y", "-t", "11:00"], db).unwrap();
    run_cli(&["start", "f", "60m", "-y", "-t", "11:30"], db).unwrap();
    assert_eq!(stored_kinds(db), [IntegrityKind::Overlap]);
    let mut es = datum_core::test_util::logged_entries(db, "f");
    es.sort_by_key(|e| e.at.as_ref().unwrap().utc());
    es.iter().map(|e| e.hid.to_string()).collect()
}

#[test]
fn overlap_clears_when_the_second_written_is_deleted() {
    let db = fresh_db();
    let hids = two_overlapping(&db);
    run_cli(&["del", &hids[1]], &db).unwrap();
    assert_eq!(stored_kinds(&db), []);
}

#[test]
fn overlap_clears_when_the_first_written_is_deleted() {
    let db = fresh_db();
    let hids = two_overlapping(&db);
    run_cli(&["del", &hids[0]], &db).unwrap();
    assert_eq!(stored_kinds(&db), []);
}

#[test]
fn overlap_clears_when_one_is_retimed_apart() {
    let db = fresh_db();
    let hids = two_overlapping(&db);
    run_cli(&["retime", &hids[0], "-y", "-t", "10:30"], &db).unwrap();
    assert_eq!(stored_kinds(&db), []);
}

#[test]
fn last_state_mismatch_clears_when_the_asserted_state_is_backfilled() {
    let db = fresh_db();
    run_cli(&["switch", "m", "a", "-y", "-t", "10:00"], &db).unwrap();
    run_cli(&["switch", "m", "c", "-y", "-t", "12:00", "-l", "b"], &db).unwrap();
    assert_eq!(stored_kinds(&db), [IntegrityKind::LastStateMismatch]);
    run_cli(&["switch", "m", "b", "-y", "-t", "11:00"], &db).unwrap();
    assert_eq!(stored_kinds(&db), []);
}
