//! Inline `--alias <NAME>` flag (da-5sp).
//!
//! The alias-naming flag lets a user save the command they just typed into
//! the alias table after a successful run, so future invocations of `datum
//! <name> ...` expand to the same canonical form.

use crate::common;

use common::run_cli;
use datum_core::test_util::fresh_db;

/// `datum start sleep -c "naptime" --alias bedtime` succeeds, the entry
/// lands, and the alias is recorded as `start sleep -c naptime` — without
/// the alias-naming flag. A subsequent invocation of the alias name
/// expands back through the pre-pass and lands a real entry.
#[test]
fn alias_flag_records_canonical_form_and_round_trips() {
    let db = fresh_db();

    run_cli(
        &["start", "sleep", "-c", "naptime", "--alias", "bedtime"],
        &db,
    )
    .expect("start with --alias");

    let alias = db
        .lookup_alias("bedtime")
        .expect("DB read")
        .expect("alias 'bedtime' should be recorded");
    assert_eq!(alias.expands_to, "start sleep -c naptime");

    // Round-trip: the pre-pass picks up the saved alias on a fresh
    // invocation and routes `bedtime` → `start sleep -c naptime`.
    run_cli(&["bedtime"], &db).expect("alias dispatch");

    let entries = datum_core::test_util::logged_entries(&db, "sleep");
    // Two entries: the original `start sleep -c naptime --alias bedtime`
    // and the alias-expanded `bedtime` re-run.
    assert_eq!(entries.len(), 2);
}

/// Re-using the same alias name without `--alias-overwrite` is an error with
/// nothing written, and a dry run says so too (da-cxmeb).
#[test]
fn alias_flag_collides_without_overwrite() {
    let db = fresh_db();

    run_cli(&["occur", "coffee", "--alias", "cof"], &db).expect("first save");

    for dry in [&[][..], &["--dry-run"]] {
        let argv = [&["occur", "tea", "--alias", "cof"], dry].concat();
        let err = run_cli(&argv, &db).expect_err("collision without --alias-overwrite must fail");
        let msg = format!("{err:#}");
        assert!(
            msg.contains("already exists") && msg.contains("--alias-overwrite"),
            "unexpected error message: {msg}"
        );
        assert_eq!(datum_core::test_util::logged_entries(&db, "tea").len(), 0);
    }

    // The original alias body is still in place — overwrite did not happen.
    let alias = db
        .lookup_alias("cof")
        .unwrap()
        .expect("alias still present");
    assert_eq!(alias.expands_to, "occur coffee");
}

/// `--alias-overwrite` permits replacing an existing alias body.
#[test]
fn alias_flag_overwrite_replaces_existing() {
    let db = fresh_db();

    run_cli(&["occur", "coffee", "--alias", "cof"], &db).expect("first save");
    run_cli(
        &["occur", "tea", "--alias", "cof", "--alias-overwrite"],
        &db,
    )
    .expect("overwrite");

    let alias = db
        .lookup_alias("cof")
        .unwrap()
        .expect("alias still present");
    assert_eq!(alias.expands_to, "occur tea");
}

/// Naming the alias after a built-in subcommand (e.g. `tail`) saves the
/// alias but the rest of the system continues to treat the verb as a
/// built-in (the alias-resolution pre-pass stops at known subcommands), so
/// the alias is silently shadowed rather than firing.
#[test]
fn alias_flag_shadow_collision_with_builtin_still_saves() {
    let db = fresh_db();

    run_cli(&["occur", "coffee", "--alias", "tail"], &db)
        .expect("collision with built-in is allowed (with warning)");

    let alias = db
        .lookup_alias("tail")
        .unwrap()
        .expect("alias 'tail' must be saved");
    assert_eq!(alias.expands_to, "occur coffee");
}

/// da-wmzd4: a side's `--alias` waits for the line's write. A line that fails
/// saves none, and a name already taken is refused with nothing written.
#[test]
fn alias_flag_on_a_line_of_several_waits_for_its_write() {
    let db = fresh_db();
    let alias = |name: &str| db.lookup_alias(name).unwrap().map(|a| a.expands_to);
    let entries = |field: &str| datum_core::test_util::logged_entries(&db, field).len();

    // `-L` is refused on a line of several, as the second side runs.
    let line = [
        "note", "h", "hi", "--alias", "yy", ",", "switch", "g", "x", "-L", "y",
    ];
    run_cli(&line, &db).expect_err("the second side fails");
    assert_eq!((alias("yy"), entries("h")), (None, 0));

    run_cli(&["occur", "coffee", "--alias", "cof"], &db).expect("first save");
    let line = ["occur", "a", ",", "occur", "b", "--alias", "cof"];
    let err = run_cli(&line, &db).expect_err("the name is taken");
    assert!(format!("{err:#}").contains("already exists"), "{err:#}");
    assert_eq!(alias("cof").unwrap(), "occur coffee");
    assert_eq!((entries("a"), entries("b")), (0, 0));

    let line = [
        "occur",
        "a",
        ",",
        "occur",
        "b",
        "--alias",
        "cof",
        "--dry-run",
    ];
    let err = run_cli(&line, &db).expect_err("a dry run says the name is taken");
    assert!(format!("{err:#}").contains("already exists"), "{err:#}");

    run_cli(&["occur", "c,d", "--dry-run", "--alias", "cd"], &db).expect("dry run");
    assert_eq!(alias("cd"), None);

    // One name on two sides is one alias of the one line.
    let line = [
        "occur", "a", "--alias", "ab", ",", "occur", "b", "--alias", "ab",
    ];
    run_cli(&line, &db).expect("saved once");
    assert_eq!(alias("ab").unwrap(), "occur a , occur b");
    assert_eq!((entries("a"), entries("b")), (1, 1));
}

/// da-55uxm: a dry run saves no alias.
#[test]
fn alias_flag_with_dry_run_saves_nothing() {
    let db = fresh_db();
    run_cli(&["occur", "a", "--alias", "one", "--dry-run"], &db).expect("dry run");
    assert!(db.lookup_alias("one").unwrap().is_none());
}
