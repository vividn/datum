//! A line's first word resolves by level (da-zhlz0): the person's own
//! alias, a built-in command, a kit's alias, a field, a state. `\word`
//! reads past every alias of its name, and inside an alias its own name
//! does too. `docs/aliases.md` says the order.

use crate::common;

use common::run_cli;
use datum_core::db::Db;
use datum_core::kit::AliasEntry;
use datum_core::test_util::{alias_builder, fresh_db, logged_entries};

/// How many entries `field` holds.
fn count(db: &Db, field: &str) -> usize {
    logged_entries(db, field).len()
}

fn setup(db: &Db, line: &[&str]) {
    let mut argv = vec!["setup"];
    argv.extend(line);
    run_cli(&argv, db).expect("setup");
}

fn kit_alias(db: &Db, name: &str, expands_to: &str) {
    let entry = AliasEntry {
        name: name.into(),
        expands_to: expands_to.into(),
        description: None,
    };
    db.install_kit_aliases("k", &[entry], false).unwrap();
}

/// The person's own alias is the first level: it shadows a field of its
/// name, and a command of its name once `alias set` is told yes; without
/// the mark the command runs (vividn, 2026-12-03).
#[test]
fn a_users_alias_shadows_a_field_and_a_command() {
    let db = fresh_db();
    setup(&db, &["coffee", "--kind", "moment"]);
    alias_builder("coffee", "moment tea").save(&db);
    run_cli(&["coffee", "-y", "-t", "9:00"], &db).unwrap();
    assert_eq!((count(&db, "tea"), count(&db, "coffee")), (1, 0));

    alias_builder("stats", "moment juice").save(&db);
    run_cli(&["stats", "-y", "-t", "9:00"], &db).unwrap();
    assert_eq!(count(&db, "juice"), 0);
    run_cli(&["alias", "set", "stats", "moment juice", "--yes"], &db).unwrap();
    run_cli(&["stats", "-y", "-t", "9:00"], &db).unwrap();
    assert_eq!(count(&db, "juice"), 1);
}

/// `\moment` reaches the built-in past the person's alias `moment`, and
/// `\coffee` the field past the alias `coffee`.
#[test]
fn a_backslash_reaches_past_the_users_alias() {
    let db = fresh_db();
    run_cli(&["alias", "set", "moment", "occur tea", "--yes"], &db).unwrap();
    run_cli(&["\\moment", "coffee", "-y", "-t", "9:00"], &db).unwrap();
    assert_eq!((count(&db, "coffee"), count(&db, "tea")), (1, 0));

    alias_builder("coffee", "occur tea").save(&db);
    run_cli(&["\\coffee", "-y", "-t", "10:00"], &db).unwrap();
    assert_eq!((count(&db, "coffee"), count(&db, "tea")), (2, 0));
}

/// Inside an alias its own name is the field: `coffee` → `coffee ,
/// caffeine 100` logs both, once each.
#[test]
fn an_alias_of_its_own_name_logs_the_field() {
    let db = fresh_db();
    setup(&db, &["coffee", "--kind", "moment"]);
    setup(&db, &["caffeine", "--kind", "moment", "-k", "mg"]);
    alias_builder("coffee", "coffee , caffeine 100").save(&db);
    run_cli(&["coffee", "-y", "-t", "9:00"], &db).unwrap();
    assert_eq!((count(&db, "coffee"), count(&db, "caffeine")), (1, 1));
    let caffeine = &logged_entries(&db, "caffeine")[0];
    assert_eq!(caffeine.data.as_ref().unwrap()["mg"], 100);
}

/// A kit's alias is below the commands: one named `del` does not run, and
/// `del` deletes.
#[test]
fn a_kit_alias_named_del_does_not_run() {
    let db = fresh_db();
    run_cli(&["moment", "coffee", "-y", "-t", "9:00"], &db).unwrap();
    kit_alias(&db, "del", "moment tea");
    run_cli(&["del", "coffee"], &db).unwrap();
    assert_eq!((count(&db, "coffee"), count(&db, "tea")), (0, 0));
}

/// A kit's alias is above a field of its name. (The person's own is above
/// both, but one name is one alias row, so that is the first test's
/// user-shadows-a-field.)
#[test]
fn a_kit_alias_shadows_a_field() {
    let db = fresh_db();
    setup(&db, &["coffee", "--kind", "moment"]);
    kit_alias(&db, "coffee", "moment tea");
    run_cli(&["coffee", "-y", "-t", "9:00"], &db).unwrap();
    assert_eq!((count(&db, "tea"), count(&db, "coffee")), (1, 0));
}

/// A field is above a state of its name, whichever was set up first.
#[test]
fn a_field_shadows_a_state() {
    for field_first in [true, false] {
        let db = fresh_db();
        let mood = ["mood", "--kind", "change", "--states", "happy,sad"];
        let happy = ["happy", "--kind", "moment"];
        let (a, b): (&[&str], &[&str]) = match field_first {
            true => (&happy, &mood),
            false => (&mood, &happy),
        };
        setup(&db, a);
        setup(&db, b);
        run_cli(&["happy", "-y", "-t", "9:00"], &db).unwrap();
        assert_eq!(
            (count(&db, "happy"), count(&db, "mood")),
            (1, 0),
            "field set up first: {field_first}"
        );
        // A state no field is named after still switches its field.
        run_cli(&["sad", "-y", "-t", "10:00"], &db).unwrap();
        assert_eq!(count(&db, "mood"), 1);
    }
}

/// An alias of one of a command's names takes that word alone (vividn's
/// review of #2308): with `occur` → `moment occur`, `occur` logs the field
/// occur, and `moment` is still the command.
#[test]
fn an_alias_of_one_synonym_leaves_the_other_the_command() {
    let db = fresh_db();
    run_cli(&["alias", "set", "occur", "moment occur", "--yes"], &db).unwrap();
    run_cli(&["occur", "-y", "-t", "9:00"], &db).unwrap();
    run_cli(&["moment", "coffee", "-y", "-t", "10:00"], &db).unwrap();
    assert!(run_cli(&["moment", "-y", "-t", "11:00"], &db).is_err());
    assert_eq!((count(&db, "occur"), count(&db, "coffee")), (1, 1));
}

/// A field's word logs with its kind's command, which no alias of the
/// person's takes (vividn, 2026-12-03: «the default verb should always
/// expand correctly»): with an alias on the command's name, new or old, the
/// bare field still logs it, and the alias still runs.
#[test]
fn a_fields_word_is_its_command_whatever_alias_has_its_name() {
    for (kind, old) in [
        ("moment", "occur"),
        ("on", "start"),
        ("change", "switch"),
        ("record", "add"),
    ] {
        for aliased in [kind, old] {
            let db = fresh_db();
            setup(&db, &["f", "--kind", kind]);
            run_cli(&["alias", "set", aliased, "\\\\moment mine", "--yes"], &db).unwrap();
            run_cli(&["f", "-y", "-t", "9:00"], &db).unwrap();
            run_cli(&[aliased, "-y", "-t", "10:00"], &db).unwrap();
            let counts = (count(&db, "f"), count(&db, "mine"));
            assert_eq!(counts, (1, 1), "a {kind} field, an alias `{aliased}`");
        }
    }
}
