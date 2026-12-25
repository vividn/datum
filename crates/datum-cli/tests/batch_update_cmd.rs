//! S3 parity tests for batch update/merge/rekey mutations.
//!
//! Mirrors the delete-side cases but exercises the update/merge/rekey
//! dispatch paths that share the unified `cmd_update` handler after S11.
//! Each case locks in one observable behavior of the batch path:
//!   * Compound slug lists mutate every matched row.
//!   * Wildcards expand through the batch resolver.
//!   * `--dry-run` leaves the DB untouched.
//!   * One entry that fails changes none (da_hs79znw9).
//!   * A batched rekey applies its template per-row.

use crate::common;

use common::run_cli;
use datum_core::test_util::{entry_builder, fresh_db};
use datum_core::{assert_count, entry::Verb};
use serde_json::json;

/// Compound ids applied to `update` mutate each row with the same payload.
#[test]
fn compound_update_applies_payload_to_each_row() {
    let db = fresh_db();
    let a = entry_builder("gym")
        .state(json!(1))
        .extra_data(json!({"reps": 10}))
        .insert(&db);
    let b = entry_builder("gym")
        .state(json!(2))
        .extra_data(json!({"reps": 10}))
        .insert(&db);
    let untouched = entry_builder("coffee").state(json!(1)).insert(&db);

    let compound = format!("{},{}", a.slug, b.slug);
    run_cli(&["update", &compound, "reps=20"], &db)
        .unwrap_or_else(|err| panic!("compound update must succeed: {err:#}"));

    for slug in [&a.slug, &b.slug] {
        let row = db.get_entry(slug).unwrap();
        assert_eq!(
            row.data.as_ref().unwrap()["reps"],
            json!(20),
            "reps must be bumped to 20 for {slug}",
        );
    }
    // Untouched row has its original payload.
    let sibling = db.get_entry(&untouched.slug).unwrap();
    assert!(sibling.data.is_none() || sibling.data.as_ref().unwrap().get("reps").is_none());
}

/// Wildcards expand through `merge`, and deep-merge semantics apply per-row.
#[test]
fn compound_merge_expands_wildcards_and_deep_merges() {
    let db = fresh_db();
    // Distinct slugs via different start times so wildcards can find both.
    let a = entry_builder("notes")
        .verb(Verb::Point)
        .extra_data(json!({"nested": {"a": 1}}))
        .insert(&db);
    let b = entry_builder("notes")
        .verb(Verb::Point)
        .extra_data(json!({"nested": {"b": 2}}))
        .state(json!("x"))
        .insert(&db);

    run_cli(&["merge", "notes:*", "tag=red"], &db)
        .unwrap_or_else(|err| panic!("wildcard merge must succeed: {err:#}"));

    for (slug, preserved) in [(&a.slug, "a"), (&b.slug, "b")] {
        let row = db.get_entry(slug).unwrap();
        let ex = row.data.as_ref().unwrap();
        assert_eq!(ex["tag"], json!("red"), "tag applied to {slug}");
        assert!(
            ex["nested"].get(preserved).is_some(),
            "deep-merge preserved `nested.{preserved}` on {slug}",
        );
    }
}

/// `--dry-run` on a batch update leaves the DB untouched.
#[test]
fn compound_update_dry_run_does_not_mutate() {
    let db = fresh_db();
    let a = entry_builder("gym")
        .state(json!(1))
        .extra_data(json!({"reps": 10}))
        .insert(&db);
    let b = entry_builder("gym")
        .state(json!(2))
        .extra_data(json!({"reps": 10}))
        .insert(&db);

    let compound = format!("{},{}", a.slug, b.slug);
    run_cli(&["update", &compound, "reps=20", "--dry-run"], &db)
        .unwrap_or_else(|err| panic!("dry-run must succeed: {err:#}"));

    for slug in [&a.slug, &b.slug] {
        let row = db.get_entry(slug).unwrap();
        assert_eq!(
            row.data.as_ref().unwrap()["reps"],
            json!(10),
            "reps must be unchanged on dry-run for {slug}",
        );
    }
}

/// da_hs79znw9: a tombstoned row, first or last, or an id naming nothing
/// refuses the whole update, with `--all-or-nothing` or without.
#[test]
fn compound_update_with_one_bad_id_changes_nothing() {
    let db = fresh_db();
    let gym = |n: i32| {
        entry_builder("gym")
            .state(json!(n))
            .extra_data(json!({"reps": 10}))
            .insert(&db)
    };
    let (live, dead) = (gym(1), gym(2));
    db.soft_delete_entry(&dead.slug).unwrap();

    for (ids, says) in [
        (format!("{},{}", dead.slug, live.slug), "tombstoned"),
        (format!("{},{}", live.slug, dead.slug), "tombstoned"),
        (format!("{},nosuchid", live.slug), "nosuchid"),
    ] {
        for flag in [
            None,
            Some("--atomic"),
            Some("--all-or-nothing"),
            Some("--dry-run"),
        ] {
            let mut line = vec!["update", &ids, "reps=99"];
            line.extend(flag);
            let msg = format!("{:#}", run_cli(&line, &db).unwrap_err());
            assert!(msg.to_lowercase().contains(says), "{line:?}: {msg}");
            assert!(msg.contains("nothing was changed"), "{line:?}: {msg}");
            let row = db.get_entry(&live.slug).unwrap();
            assert_eq!(row.data.unwrap()["reps"], json!(10), "{line:?}");
        }
    }
}

/// Compound rekey renames the same data key on every row in the batch.
/// Per da-4ud, rekey is a key-rename strategy (not a slug-template re-derive);
/// slug auto-reinterp picks up cascades when id_structure references the
/// renamed key, but a vanilla rekey on rows without an id_structure leaves
/// the slug alone and just rewrites the data column.
#[test]
fn compound_rekey_renames_data_key_per_entry() {
    let db = fresh_db();
    let a = entry_builder("gym")
        .state(json!(1))
        .extra_data(json!({"reps": 10, "set": 1}))
        .insert(&db);
    let b = entry_builder("gym")
        .state(json!(2))
        .extra_data(json!({"reps": 12, "set": 2}))
        .insert(&db);

    let compound = format!("{},{}", a.slug, b.slug);
    run_cli(&["rekey", &compound, "reps=repetitions"], &db)
        .unwrap_or_else(|err| panic!("compound rekey must succeed: {err:#}"));

    // Same row count — no new rows, no copies left behind.
    assert_count!(db, "gym", 2);

    for (slug, expected_reps) in [(&a.slug, 10), (&b.slug, 12)] {
        let row = db.get_entry(slug).unwrap();
        let data = row.data.as_ref().unwrap();
        assert_eq!(
            data["repetitions"],
            json!(expected_reps),
            "value preserved under new key for {slug}",
        );
        assert!(data.get("reps").is_none(), "old key removed for {slug}");
    }
}

/// Trailing empty segments are silently dropped — datum's `"abc,def,"`
/// continues to work without per-token bookkeeping at the call site.
#[test]
fn compound_update_tolerates_trailing_comma() {
    let db = fresh_db();
    let a = entry_builder("gym")
        .state(json!(1))
        .extra_data(json!({"reps": 10}))
        .insert(&db);
    let b = entry_builder("gym")
        .state(json!(2))
        .extra_data(json!({"reps": 10}))
        .insert(&db);

    let compound = format!("{},{},", a.slug, b.slug);
    run_cli(&["update", &compound, "reps=20"], &db)
        .unwrap_or_else(|err| panic!("trailing comma must not fail: {err:#}"));

    for slug in [&a.slug, &b.slug] {
        let row = db.get_entry(slug).unwrap();
        assert_eq!(row.data.as_ref().unwrap()["reps"], json!(20));
    }
}

// ─── da-rcoi: only_listed_keys enforcement on update/merge/rekey ──────────────

/// `datum update` against an only_listed_keys entry must reject a payload that
/// introduces an undeclared key, leaving the existing row unchanged.
#[test]
fn only_listed_keys_blocks_update_introducing_undeclared_key() {
    let db = fresh_db();

    let row = entry_builder("mood")
        .state(json!("happy"))
        .extra_data(json!({"intensity": 7}))
        .insert(&db);

    let mut spec =
        datum_core::field_spec::FieldSpec::new("mood", datum_core::action::Action::Switch);
    let mut subfields = std::collections::BTreeMap::new();
    subfields.insert(
        "intensity".to_string(),
        datum_core::field_spec::SubfieldSpec {
            required: false,
            value_type: datum_core::field_spec::SubfieldType::Number,
            in_slug: false,
            default: None,
        },
    );
    spec.subfields = subfields;
    spec.only_listed_keys = true;
    db.save_field_spec(&spec).unwrap();

    let err = run_cli(&["update", row.slug.as_str(), "weather=sunny"], &db)
        .expect_err("update introducing undeclared key under only_listed_keys must fail");
    let msg = err.to_string();
    assert!(
        msg.contains("only_listed_keys"),
        "error names the setting: {msg}"
    );
    assert!(msg.contains("'weather'"), "error names the bad key: {msg}");

    let fresh = db.get_entry(&row.slug).unwrap();
    let data = fresh.data.as_ref().expect("extra_data preserved");
    assert_eq!(data["intensity"], json!(7), "existing field untouched");
    assert!(data.get("weather").is_none(), "rejected key never landed");
}

/// `datum rekey` to a name not declared in the only_listed_keys spec must also fail,
/// since rekey can otherwise smuggle in unowned keys past the log gate.
#[test]
fn only_listed_keys_blocks_rekey_into_undeclared_name() {
    let db = fresh_db();

    let row = entry_builder("mood")
        .state(json!("happy"))
        .extra_data(json!({"intensity": 7}))
        .insert(&db);

    let mut spec =
        datum_core::field_spec::FieldSpec::new("mood", datum_core::action::Action::Switch);
    let mut subfields = std::collections::BTreeMap::new();
    subfields.insert(
        "intensity".to_string(),
        datum_core::field_spec::SubfieldSpec {
            required: false,
            value_type: datum_core::field_spec::SubfieldType::Number,
            in_slug: false,
            default: None,
        },
    );
    spec.subfields = subfields;
    spec.only_listed_keys = true;
    db.save_field_spec(&spec).unwrap();

    let err = run_cli(&["rekey", row.slug.as_str(), "intensity=vibe"], &db)
        .expect_err("rekey to undeclared name under only_listed_keys must fail");
    let msg = err.to_string();
    assert!(
        msg.contains("only_listed_keys"),
        "error names the setting: {msg}"
    );
    assert!(
        msg.contains("'vibe'"),
        "error names the new (bad) key: {msg}"
    );

    let fresh = db.get_entry(&row.slug).unwrap();
    let data = fresh.data.as_ref().expect("extra_data preserved");
    assert_eq!(data["intensity"], json!(7));
    assert!(data.get("vibe").is_none());
}

/// da_hs79znw9: a row the spec refuses changes no other, and leaves `_LAST`
/// and the undo stack at the command before.
#[test]
fn an_update_refused_on_a_later_entry_changes_no_earlier_one() {
    let db = fresh_db();
    let last = || {
        let last = datum_core::last_docs::get_last_docs(&db).unwrap().unwrap();
        last.hids[0].to_string()
    };
    run_cli(
        &["setup", "coffee", "--kind", "moment", "--only-listed-keys"],
        &db,
    )
    .unwrap();
    run_cli(&["occur", "tea"], &db).unwrap();
    let tea = last();
    run_cli(&["occur", "coffee"], &db).unwrap();
    let coffee = last();

    let batch = format!("{tea},{coffee}");
    let err = run_cli(&["update", &batch, "weather=sunny"], &db).unwrap_err();
    let msg = format!("{err:#}");
    for says in ["nothing was changed", "coffee:", "'weather'"] {
        assert!(msg.contains(says), "{says}: {msg}");
    }
    assert!(db.get_entry(&tea).unwrap().data.is_none());

    run_cli(&["undo"], &db).unwrap();
    assert!(db.get_entry(&coffee).is_err(), "undo takes back the log");
}

/// da_hs79znw9: an update re-derives the slug, so two entries of one field
/// brought to one time collide as a retime's do.
#[test]
fn an_update_of_two_entries_to_one_time_changes_neither() {
    let db = fresh_db();
    for time in ["10:00", "11:00"] {
        run_cli(&["occur", "coffee", "-y", "-t", time], &db).unwrap();
    }
    let rows = datum_core::test_util::logged_entries(&db, "coffee");
    let ids = format!("{},{}", rows[0].hid, rows[1].hid);
    let err = run_cli(&["update", &ids, "at=2026-01-02T09:55:00Z"], &db).unwrap_err();
    let msg = format!("{err:#}");
    assert!(msg.contains("nothing was changed"), "{msg}");
    assert!(msg.contains("already taken"), "{msg}");
    for row in &rows {
        assert_eq!(db.get_entry(&row.hid).unwrap().at, row.at);
    }
}
