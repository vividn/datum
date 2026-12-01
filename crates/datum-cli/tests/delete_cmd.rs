//! Parity tests for `datum delete` (P7 / da-0gjw).
//!
//! Ports the 6 cases from `deleteCmd.test.ts` in the original datum project,
//! adapted to daydumb's design. Each Rust test maps 1-to-1 to a TS case;
//! headers identify the source item.
//!
//! Divergences from datum (locked in per-test, not silently papered over):
//!   * datum resolved targets via quickId prefix matching (`"a44q"` → humanId
//!     `a44quickId`); daydumb's `delete` takes an **exact** id or slug. Cases
//!     #1 and #2 port the "resolve by prefix" semantics as exact id/slug
//!     lookups — the observable analogs.
//!   * datum spied on internal `quickId` / `deleteDoc` calls (case #4).
//!     daydumb has no equivalent wrapper; the portable invariant is that the
//!     `del` alias (A2) dispatches to the same handler as `delete`, so case
//!     #4 doubles as the acceptance criterion `del_alias_dispatches_to_delete`.
//!   * datum's compound quickId (`"abc,def,ghi,"` → 3 deletes) is now
//!     supported (S3): case #6 asserts the compound form tombstones all
//!     three targeted rows in a single invocation, with the trailing empty
//!     segment silently dropped.
//!
//! Daydumb-specific invariants asserted alongside the ports (required by
//! the bead scope):
//!   * soft-delete sets `deleted_at`, the row is excluded from list queries
//!     but still reachable via `get_entry_including_deleted` (A4 tombstone).

use crate::common;

use common::run_cli;
use datum_core::test_util::{advance_time, entry_builder, fresh_db, set_time};
use datum_core::{assert_count, entry::Verb};
use datum_test_util::TmpDb;
use serde_json::json;
use std::path::PathBuf;
use std::process::Command;

/// TS #1: "deletes a document based on first few letters of humanId"
///
/// Datum: seeded `_id=hello, meta.humanId=a44quickId`, then `deleteCmd("a44q")`
/// resolved via quickId prefix → deleted `hello`. Daydumb has no quickId prefix
/// matching in the delete path (`get_entry` is exact on `id OR slug`), so the
/// portable analog is an exact-id lookup. The core invariants being locked in
/// (tombstone, list-exclusion, ghost reachable) transfer directly.
#[test]
fn delete_by_exact_id_tombstones_entry() {
    let db = fresh_db();
    let entry = entry_builder("coffee").state(json!(1)).insert(&db);

    run_cli(&["delete", &entry.slug], &db).expect("delete");

    // Live read paths hide the tombstoned row.
    assert_count!(db, "coffee", 0);
    assert!(
        matches!(
            db.get_entry(&entry.slug),
            Err(datum_core::error::DatumError::NotFound(_)),
        ),
        "live get_entry must return NotFound after tombstone",
    );

    // But the row still exists with `deleted_at` set — soft-delete, not hard.
    let ghost = db
        .get_entry_including_deleted(&entry.slug)
        .expect("tombstoned row still reachable via including_deleted");
    assert!(
        ghost.deleted_at.is_some(),
        "deleted_at must be populated on the tombstone",
    );
    assert_eq!(ghost.slug, entry.slug);
}

/// TS #2: "deletes a document based on first few letters of _id"
///
/// Datum: id prefix `the_qu` resolved to `the_quick_brown_fox`. Daydumb's
/// exact-match alternative is the slug (`field:<templated>` / `field:<time>`)
/// — the second observable handle for an entry alongside its ULID. The case
/// exercises the slug path end-to-end and asserts tombstone semantics.
#[test]
fn delete_by_slug_tombstones_entry() {
    let db = fresh_db();

    // `--id fixed` pins a deterministic slug body so we can reference it
    // without depending on wall-clock time. This exercises the template
    // interpolation path from A1, which the slug-lookup case relies on.
    // da-ivld: id_structure is body-only; `<field>:` prefix is implicit.
    run_cli(&["occur", "event", "--id", "fixed"], &db).expect("seed event");
    let seeded = &datum_core::test_util::logged_entries(&db, "event")[0];
    let slug = seeded.slug.clone();
    assert_eq!(slug, "event:fixed", "slug interpolation must resolve");

    run_cli(&["delete", &slug], &db).expect("delete by slug");

    assert_count!(db, "event", 0);
    assert!(
        matches!(
            db.get_entry(&slug),
            Err(datum_core::error::DatumError::NotFound(_)),
        ),
        "live get_entry by slug must return NotFound",
    );
    let ghost = db.get_entry_including_deleted(&slug).unwrap();
    assert!(ghost.deleted_at.is_some(), "tombstone must be set");
}

/// da-95ez: a tombstoned entry no longer holds its slug, so re-`occur`-ing at
/// the same slug after a delete succeeds instead of failing with
/// `Duplicate entry: Entry already exists with slug …`. This is the exact flow
/// that bit the backfill (delete-then-recreate at the same minute). The
/// tombstoned row is revived in place — one row per slug, sync-safe.
#[test]
fn reoccur_at_same_slug_after_delete_succeeds() {
    let db = fresh_db();

    // `--id pin` forces a fixed slug so both occurs target `coffee:pin`.
    run_cli(&["occur", "coffee", "--id", "pin"], &db).expect("first occur");
    run_cli(&["delete", "coffee:pin"], &db).expect("delete the entry");

    // Re-`occur` at the very same slug — previously rejected by the slug
    // UNIQUE that the tombstone still held.
    run_cli(&["occur", "coffee", "--id", "pin"], &db)
        .unwrap_or_else(|err| panic!("re-occur at freed slug must succeed: {err:#}"));

    // Exactly one live entry holds the slug, and it is not a tombstone.
    assert_count!(db, "coffee", 1);
    let live = db
        .get_entry("coffee:pin")
        .expect("live entry at reused slug");
    assert!(
        live.deleted_at.is_none(),
        "the reused slug must resolve to a live row, not the ghost",
    );
}

/// TS #3: "only deletes the one document"
///
/// Seed two rows, delete one by id, verify the other survives. Distinct
/// `value`s avoid content_hash collision (daydumb dedups on content_hash
/// under the default Ignore strategy, which would otherwise turn the second
/// insert into `Err(Duplicate)` if the rows were fixture-identical).
#[test]
fn delete_targets_one_row_among_many() {
    let db = fresh_db();
    let doomed = entry_builder("coffee").state(json!(1)).insert(&db);
    let keeper = entry_builder("coffee").state(json!(2)).insert(&db);

    run_cli(&["delete", &doomed.slug], &db).expect("delete doomed");

    // Only the targeted row is tombstoned; the sibling survives intact.
    assert_count!(db, "coffee", 1);
    let surviving = &datum_core::test_util::logged_entries(&db, "coffee")[0];
    assert_eq!(surviving.slug, keeper.slug, "non-targeted row must survive");
    assert!(
        db.get_entry(&keeper.slug).is_ok(),
        "keeper remains directly fetchable",
    );
    assert!(
        matches!(
            db.get_entry(&doomed.slug),
            Err(datum_core::error::DatumError::NotFound(_)),
        ),
        "doomed row hidden from live reads",
    );
}

/// TS #4: "calls quickId and deleteDoc" → adapted to
/// `del_alias_dispatches_to_delete` (bead acceptance criterion).
///
/// Datum asserted the internal wiring (`quickId` + `deleteDoc` called per
/// invocation). Daydumb has no direct analog — the portable invariant is
/// that `del` (the visible alias declared in `args.rs`) and `delete` route
/// to the same handler and produce the same end state. Asserts two rows
/// tombstoned, one via each spelling, with identical observable outcomes.
#[test]
fn del_alias_dispatches_to_delete_handler() {
    let db = fresh_db();
    // Distinct values so content_hash differs (see case #3 rationale).
    let via_delete = entry_builder("mood")
        .verb(Verb::Switch)
        .state(json!("via-delete"))
        .insert(&db);
    let via_del = entry_builder("mood")
        .verb(Verb::Switch)
        .state(json!("via-del"))
        .insert(&db);

    run_cli(&["delete", &via_delete.slug], &db).expect("canonical delete");
    run_cli(&["del", &via_del.slug], &db).expect("del alias");

    // Both rows are tombstoned — same handler, same effect.
    assert_count!(db, "mood", 0);
    for id in [&via_delete.slug, &via_del.slug] {
        let ghost = db.get_entry_including_deleted(id).unwrap();
        assert!(
            ghost.deleted_at.is_some(),
            "both `delete` and `del` must produce tombstones (missing on {id})",
        );
    }
}

/// TS #5: "outputs a DELETED message when show is standard"
///
/// Datum asserted `console.log` contained "DELETE". Daydumb routes the same
/// action tag through `show_delete` → `show_action` (`Outcome::Delete.name()`
/// = "DELETE"). The in-process harness doesn't capture stdout, so this case
/// follows `output_parity.rs` and shells out to the compiled binary with
/// `NO_COLOR=1` for portable assertions.
///
/// Also locks in `--show none` silencing — proof the "DELETE" string above
/// comes from the output pipeline, not a stray `println!`.
#[test]
fn delete_emits_delete_tag_on_standard_show() {
    let db = tmp_db_path();

    // Pinned slug so the subsequent delete can reference it deterministically.
    // da-ivld: id_structure is body-only; `<field>:` prefix is implicit.
    run_binary(&db, &["occur", "coffee", "--id", "pin"]);
    let (stdout, _) = run_binary(&db, &["delete", "coffee:pin"]);
    assert!(
        stdout.contains("DELETE"),
        "expected DELETE action tag on standard show, got: {stdout:?}",
    );

    // Second seed + delete with `--show none`: no tag, no noise.
    run_binary(&db, &["occur", "coffee", "--id", "pin2"]);
    let (silent, _) = run_binary(&db, &["delete", "coffee:pin2", "--show", "none"]);
    assert_eq!(
        silent, "",
        "--show none must silence the DELETE tag, got: {silent:?}",
    );
}

/// TS #6: "can delete multiple documents using a compound quickid" (S3).
///
/// Datum accepted `"abc,def,ghi,"` and split on commas to issue N deletes.
/// Under S3 daydumb matches that surface: a comma-separated list of
/// ids/slugs/wildcards tombstones every resolved entry in one invocation.
/// Trailing empty segments (from the trailing comma) are silently dropped.
#[test]
fn compound_ids_batch_delete_in_one_invocation() {
    let db = fresh_db();
    let e1 = entry_builder("coffee").state(json!(1)).insert(&db);
    let e2 = entry_builder("coffee").state(json!(2)).insert(&db);
    let e3 = entry_builder("coffee").state(json!(3)).insert(&db);

    let compound = format!("{},{},{},", e1.slug, e2.slug, e3.slug);
    run_cli(&["delete", &compound], &db)
        .unwrap_or_else(|err| panic!("compound delete must succeed: {err:#}"));

    assert_count!(db, "coffee", 0);
    for e in [&e1, &e2, &e3] {
        assert!(
            db.get_entry_including_deleted(&e.slug)
                .unwrap()
                .deleted_at
                .is_some(),
            "each row must carry a tombstone after compound delete",
        );
    }
}

// ─── S3: batch mutation cases ────────────────────────────────────────────────

/// Wildcard tokens expand to every live match in the batch path.
#[test]
fn compound_delete_expands_wildcards() {
    let db = fresh_db();
    let a = entry_builder("mood").state(json!("a")).insert(&db);
    let b = entry_builder("mood").state(json!("b")).insert(&db);
    let c = entry_builder("mood").state(json!("c")).insert(&db);
    let untouched = entry_builder("coffee").state(json!(1)).insert(&db);

    // `mood:*` hits all three mood rows, `coffee:*` not listed → preserved.
    run_cli(&["delete", "mood:*"], &db)
        .unwrap_or_else(|err| panic!("wildcard delete must succeed: {err:#}"));

    assert_count!(db, "mood", 0);
    assert_count!(db, "coffee", 1);
    for e in [&a, &b, &c] {
        assert!(
            db.get_entry_including_deleted(&e.slug)
                .unwrap()
                .deleted_at
                .is_some(),
            "mood row {} must be tombstoned after wildcard delete",
            e.slug,
        );
    }
    assert!(
        db.get_entry(&untouched.slug).is_ok(),
        "non-matching row survives"
    );
}

/// A wildcard skips the meta entries — specs, aliases, kits' commands —
/// unless it names their field, so `del 'c*'` aimed at coffee leaves a
/// kit's `command:hydration` alone (da-wh6t9). An exact slug still reaches one.
#[test]
fn a_wildcard_skips_meta_entries_unless_it_names_their_field() {
    use datum_core::ids::resolve_quickid_all;
    let db = fresh_db();
    let dir = tempfile::tempdir().unwrap();
    let kit = dir.path().join("water.toml");
    std::fs::write(
        &kit,
        "[kit]\nname = \"water\"\n\n[[field]]\nname = \"fluid\"\nverb = \"occur\"\n\n\
         [[view]]\nname = \"hydration\"\nsql = \"SELECT 1 AS n\"\n\n\
         [[command]]\nname = \"hydration\"\nview = \"hydration\"\n",
    )
    .unwrap();
    run_cli(&["kit", "install", "--yes", &kit.to_string_lossy()], &db).unwrap();
    run_cli(&["occur", "coffee"], &db).unwrap();
    let slugs = |pattern: &str| -> Vec<String> {
        let found = resolve_quickid_all(&db, pattern).unwrap();
        found.into_iter().map(|e| e.slug.to_string()).collect()
    };

    let coffee = slugs("coffee:*");
    assert_eq!(coffee.len(), 1);
    assert_eq!(slugs("c*"), coffee);
    assert_eq!(slugs("*"), coffee);
    assert_eq!(slugs("command:*"), ["command:hydration"]);
    assert_eq!(slugs("spec:fluid"), ["spec:fluid"]);

    run_cli(&["delete", "c*"], &db).unwrap();
    assert_count!(db, "coffee", 0);
    assert_eq!(
        slugs("command:*"),
        ["command:hydration"],
        "the kit's command survives"
    );
}

/// A comma-separated list mixing an exact slug, a hid prefix, and a wildcard
/// all resolve through the same pipeline.
///
/// Five entries are inserted with explicit, monotonically-stepped timestamps
/// via the deterministic test clock (da-5ss). The original
/// [`entry_builder`] default times depended on `DatumTime::now()` plus a
/// per-process millisecond nudge, which could let two slugs collide when
/// the suite ran under heavy load (root cause of da-bex). Freezing the
/// clock per-entry makes slug values reproducible and the test
/// non-flaky by construction.
#[test]
fn compound_delete_mixes_hid_slug_and_wildcard() {
    let db = fresh_db();
    let _g = set_time("2026-01-15T12:00:00Z");
    let by_slug = entry_builder("mood").state(json!("s")).insert(&db);
    advance_time("1m");
    let by_hid = entry_builder("mood").state(json!("h")).insert(&db);
    advance_time("1m");
    let in_wild = entry_builder("book").state(json!("the-hobbit")).insert(&db);
    advance_time("1m");
    let in_wild2 = entry_builder("book").state(json!("the-iliad")).insert(&db);
    advance_time("1m");
    let outside = entry_builder("coffee").state(json!(1)).insert(&db);

    let mixed = format!("{},{},book:*", by_slug.slug, by_hid.hid);
    run_cli(&["delete", &mixed], &db)
        .unwrap_or_else(|err| panic!("mixed delete must succeed: {err:#}"));

    // Four deleted, one untouched.
    for e in [&by_slug, &by_hid, &in_wild, &in_wild2] {
        assert!(
            db.get_entry_including_deleted(&e.slug)
                .unwrap()
                .deleted_at
                .is_some(),
            "row {} must be tombstoned",
            e.slug,
        );
    }
    assert!(
        db.get_entry(&outside.slug).is_ok(),
        "coffee row untouched by the mixed batch",
    );
}

/// Duplicates across tokens (same slug reached twice) collapse to a single
/// delete — the second attempt should not double-fault the batch.
#[test]
fn compound_delete_collapses_duplicates() {
    let db = fresh_db();
    let e = entry_builder("mood").state(json!(1)).insert(&db);

    // Reference the same row twice: once by slug, once by hid prefix.
    let hid5: String = e.hid.chars().take(5).collect();
    let dup = format!("{},{}", e.slug, hid5);

    run_cli(&["delete", &dup], &db)
        .unwrap_or_else(|err| panic!("duplicate-collapsed delete must succeed: {err:#}"));

    assert!(
        db.get_entry_including_deleted(&e.slug)
            .unwrap()
            .deleted_at
            .is_some(),
        "row must be tombstoned after duplicated batch",
    );
}

/// Default (best effort) continues on per-token failure: the valid token
/// still tombstones its entry, and the overall invocation exits non-zero.
#[test]
fn compound_delete_continues_past_bad_token_by_default() {
    let db = fresh_db();
    let keep = entry_builder("coffee").state(json!(1)).insert(&db);
    let doomed = entry_builder("coffee").state(json!(2)).insert(&db);

    let compound = format!("{},definitely-not-a-real-id", doomed.slug);
    let err = run_cli(&["delete", &compound], &db)
        .expect_err("batch with a bad token must report a non-zero error");
    let msg = format!("{err:#}");
    assert!(
        msg.contains("definitely-not-a-real-id"),
        "error must mention the unresolved token, got: {msg}",
    );

    // The good token still tombstoned its entry.
    assert!(
        db.get_entry_including_deleted(&doomed.slug)
            .unwrap()
            .deleted_at
            .is_some(),
        "valid id in the batch must still be tombstoned",
    );
    // The unrelated row was untouched.
    assert!(db.get_entry(&keep.slug).is_ok(), "sibling row untouched");
}

/// `--all-or-nothing` aborts the batch on the first resolution error before touching
/// anything — no partial mutation.
#[test]
fn all_or_nothing_compound_delete_aborts_without_mutating() {
    let db = fresh_db();
    let a = entry_builder("coffee").state(json!(1)).insert(&db);
    let b = entry_builder("coffee").state(json!(2)).insert(&db);

    let compound = format!("not-a-real-id,{},{}", a.slug, b.slug);
    let err = run_cli(&["delete", &compound, "--all-or-nothing"], &db)
        .expect_err("all-or-nothing must surface the resolution error");
    let msg = format!("{err:#}");
    assert!(
        msg.contains("not-a-real-id"),
        "all-or-nothing error must name the bad token, got: {msg}",
    );

    // Neither row was tombstoned — all-or-nothing aborted before the mutation loop.
    assert_count!(db, "coffee", 2);
}

/// `--dry-run` reports what would be deleted without mutating the DB.
#[test]
fn compound_delete_dry_run_does_not_mutate() {
    let db = fresh_db();
    let a = entry_builder("mood").state(json!(1)).insert(&db);
    let b = entry_builder("mood").state(json!(2)).insert(&db);

    run_cli(&["delete", "mood:*", "--dry-run"], &db)
        .unwrap_or_else(|err| panic!("dry-run must succeed: {err:#}"));

    // Both rows still live.
    assert_count!(db, "mood", 2);
    for e in [&a, &b] {
        let row = db.get_entry(&e.slug).unwrap();
        assert!(row.deleted_at.is_none(), "dry-run must not tombstone");
    }
}

// ─── Binary harness (scoped to stdout-capture cases) ──────────────────────────

fn tmp_db_path() -> TmpDb {
    TmpDb::new("datum-delete-parity")
}

fn run_binary(db: &PathBuf, args: &[&str]) -> (String, String) {
    let bin = env!("CARGO_BIN_EXE_datum");
    let out = Command::new(bin)
        .env("DATUM_DB", db)
        .env("NO_COLOR", "1")
        .args(args)
        .output()
        .expect("run datum");
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(
        out.status.success(),
        "datum {args:?} failed: stderr={stderr}",
    );
    (stdout, stderr)
}

/// `_1` is the row `tail` lists last (da-2vgj1): a note written after a walk
/// logged an hour back is listed at its create time, after the walk, and
/// `del _1` removes the note, not the walk.
#[test]
fn del_one_removes_the_note_tail_lists_last() {
    let db = tmp_db_path();
    run_binary(&db, &["occur", "walk", "-t", "-60"]);
    run_binary(&db, &["note", "journal", "hello"]);
    let (listed, _) = run_binary(&db, &["tail"]);
    let last = listed.lines().last().unwrap_or_default();
    assert!(
        last.starts_with("_1") && last.contains("journal"),
        "{listed}"
    );
    run_binary(&db, &["del", "_1"]);
    let (after, _) = run_binary(&db, &["tail"]);
    assert!(
        after.contains("walk") && !after.contains("journal"),
        "{after}"
    );
}

/// `--all-or-nothing` that fails on a later row after deleting an earlier one still
/// stamps `_LAST` at what it deleted, so a bare `undo` restores that row
/// rather than acting on the command before (da-5leng). Resolution drops
/// tombstones and duplicates, so the mid-batch failure is a trigger on coffee.
#[test]
fn all_or_nothing_delete_failing_mid_batch_stamps_last_at_what_it_deleted() {
    let db = fresh_db();
    let last = |db: &datum_core::db::Db| {
        datum_core::last_docs::get_last_docs(db)
            .unwrap()
            .unwrap()
            .hids[0]
            .to_string()
    };
    run_cli(&["occur", "tea"], &db).unwrap();
    let tea = last(&db);
    run_cli(&["occur", "coffee"], &db).unwrap();
    let coffee = last(&db);

    db.conn()
        .execute_batch(&format!(
            "CREATE TRIGGER fail_coffee BEFORE UPDATE OF deleted_at ON entries
             WHEN NEW.hid = '{coffee}' BEGIN SELECT RAISE(ABORT, 'boom'); END;"
        ))
        .unwrap();
    let batch = format!("{tea},{coffee}");
    run_cli(&["delete", &batch, "--all-or-nothing"], &db).expect_err("coffee's delete must fail");
    db.conn().execute_batch("DROP TRIGGER fail_coffee").unwrap();
    assert!(db
        .get_entry_including_deleted(&tea)
        .unwrap()
        .deleted_at
        .is_some());

    run_cli(&["undo"], &db).unwrap();
    assert!(
        db.get_entry_including_deleted(&tea)
            .unwrap()
            .deleted_at
            .is_none(),
        "undo must restore tea",
    );
    assert!(
        db.get_entry_including_deleted(&coffee)
            .unwrap()
            .deleted_at
            .is_none(),
        "undo must not delete coffee, the command before",
    );
}

/// A spec drop that fails after an entry's delete failed returns the entry's
/// failure, the first, and only prints its own (da-oncsy): `dropped?` returned
/// the spec's error and the entry's was never said. Tea's delete lands and
/// leaves its bare spec orphaned; a trigger fails coffee's delete and the spec's.
#[test]
fn a_failed_spec_drop_does_not_hide_the_entry_failure() {
    let db = fresh_db();
    let last = |db: &datum_core::db::Db| {
        datum_core::last_docs::get_last_docs(db)
            .unwrap()
            .unwrap()
            .hids[0]
            .to_string()
    };
    run_cli(&["occur", "tea"], &db).unwrap();
    let tea = last(&db);
    run_cli(&["occur", "coffee"], &db).unwrap();
    let coffee = last(&db);

    db.conn()
        .execute_batch(
            "CREATE TRIGGER fail_all_but_tea BEFORE UPDATE OF deleted_at ON entries
             WHEN OLD.field <> 'tea' BEGIN SELECT RAISE(ABORT, 'boom'); END;",
        )
        .unwrap();
    let err = run_cli(&["delete", &format!("{tea},{coffee}")], &db)
        .expect_err("coffee's delete must fail");
    db.conn()
        .execute_batch("DROP TRIGGER fail_all_but_tea")
        .unwrap();
    assert!(err.to_string().contains("coffee"), "{err:#}");
    assert!(
        db.get_entry_including_deleted(&tea)
            .unwrap()
            .deleted_at
            .is_some(),
        "tea's delete lands",
    );
}

/// A second word after the one target is refused, not dropped (da-6eefa).
/// On datum.day a tapped row's hid sits in the pill, so `del nope9` runs as
/// `del <hid> nope9` — it used to delete the row, exit 0 and say nothing of
/// `nope9`. The same parse served `undo`, `redo`, `history`, `db info`, `count`
/// and `ids`.
#[test]
fn an_extra_word_is_refused_by_name_and_nothing_is_deleted() {
    let path = tmp_db_path();
    let db = datum_core::db::Db::open(path.to_str().unwrap()).unwrap();
    let entry = entry_builder("coffee").state(json!(1)).insert(&db);
    let (hid, file) = (&entry.hid.to_string(), path.to_str().unwrap());
    for args in [
        ["del", hid, "nope9"].as_slice(),
        &["revert", hid, "nope9"],
        &["history", hid, "nope9"],
        &["db", "info", file, "nope9"],
        &["count", "coffee", "nope9"],
        &["ids", "coffee", "nope9"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_datum"))
            .env("DATUM_DB", &path)
            .env("NO_COLOR", "1")
            .args(args)
            .output()
            .expect("run datum");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{args:?} must fail");
        assert!(
            stderr.contains("'nope9'"),
            "{args:?} must name the word: {stderr}"
        );
    }
    assert!(
        db.get_entry(&entry.hid).is_ok(),
        "the entry must still be live"
    );
}

/// The live rows' fields, sorted, every field included.
fn live_fields(db: &datum_core::db::Db) -> Vec<String> {
    let mut fields: Vec<String> = db
        .list_entries(&datum_core::db::ListParams {
            include_meta: true,
            ..Default::default()
        })
        .unwrap()
        .into_iter()
        .map(|e| e.field)
        .collect();
    fields.sort();
    fields
}

/// `delete --all --keep-meta` deletes the data entries and spares what
/// `tail --show-meta` adds — specs, aliases, flags — and one bare `undo`
/// brings the data back (da-97gth). `--dry-run` writes nothing.
#[test]
fn delete_all_keep_meta_spares_the_setup_and_undo_restores_the_data() {
    let db = fresh_db();
    run_cli(&["setup", "coffee", "--verb", "occur"], &db).unwrap();
    run_cli(&["occur", "coffee"], &db).unwrap();
    run_cli(&["switch", "mood", "happy"], &db).unwrap();
    run_cli(&["alias", "set", "c", "occur coffee"], &db).unwrap();
    run_cli(&["flag", "_"], &db).unwrap();
    let before = live_fields(&db);
    let meta: Vec<String> = before
        .iter()
        .filter(|f| !["coffee", "mood"].contains(&f.as_str()))
        .cloned()
        .collect();
    assert!(
        meta.contains(&"spec".to_string()) && meta.contains(&"alias".to_string()),
        "{before:?}"
    );

    run_cli(&["delete", "--all", "--dry-run"], &db).unwrap();
    assert_eq!(live_fields(&db), before, "--dry-run writes nothing");

    run_cli(&["delete", "--all", "--keep-meta"], &db).unwrap();
    assert_eq!(live_fields(&db), meta);

    run_cli(&["undo"], &db).unwrap();
    assert_eq!(live_fields(&db), before);

    run_cli(&["delete", "--all"], &db).unwrap();
    assert!(live_fields(&db).is_empty());
    run_cli(&["undo"], &db).unwrap();
    assert_eq!(live_fields(&db), before);
}

/// `--all` names its own targets, and `--keep-meta` only qualifies it.
#[test]
fn delete_all_takes_no_id_and_keep_meta_needs_all() {
    let db = fresh_db();
    run_cli(&["occur", "coffee"], &db).unwrap();
    for line in [
        &["delete", "--all", "coffee:_"][..],
        &["delete", "--keep-meta"][..],
    ] {
        assert!(run_cli(line, &db).is_err(), "{line:?}");
    }
    assert_count!(db, "coffee", 1);
}
