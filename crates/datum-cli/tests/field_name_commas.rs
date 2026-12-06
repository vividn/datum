//! A field name refuses a `,` — the CLI splits `undo a,b` and `moment a,b`
//! on it (`field_arrays.rs`), so such a field could never be named in a list
//! — and still allows whitespace (da-6p3du, vividn: «Allow white space,
//! disallow commas»).

use crate::common;

use common::run_cli;
use datum_core::test_util::{fresh_db, logged_entries};

fn refusal(args: &[&str], db: &datum_core::db::Db) -> String {
    format!("{:#}", run_cli(args, db).unwrap_err())
}

#[test]
fn a_direct_name_with_a_comma_is_refused() {
    let db = fresh_db();
    let err = refusal(&["note", "a,b"], &db);
    assert!(err.contains("takes one field, not `a,b`"), "{err}");
    assert!(logged_entries(&db, "a,b").is_empty());
}

#[test]
fn a_template_value_with_a_comma_is_refused() {
    let db = fresh_db();
    let err = refusal(&["occur", "tag__%t%", "t=a,b"], &db);
    assert!(err.contains("cannot contain ','"), "{err}");
    assert!(logged_entries(&db, "tag__a,b").is_empty());
}

#[test]
fn an_alias_expanding_to_a_comma_is_refused() {
    let db = fresh_db();
    run_cli(&["alias", "set", "ab", "note a,b"], &db).unwrap();
    let err = refusal(&["ab"], &db);
    assert!(err.contains("takes one field, not `a,b`"), "{err}");
}

/// An update re-derives a template field, so it is a name being chosen too;
/// the entry stays where it was.
#[test]
fn an_update_rederiving_a_comma_is_refused() {
    let db = fresh_db();
    run_cli(&["occur", "tag__%t%", "t=x"], &db).unwrap();
    let slug = logged_entries(&db, "tag__x")[0].slug.to_string();
    let err = refusal(&["update", &slug, "t=a,b"], &db);
    assert!(err.contains("cannot contain ','"), "{err}");
    assert_eq!(logged_entries(&db, "tag__x").len(), 1);
}

/// `update field=` moves a plain entry to a field — a name being chosen.
#[test]
fn an_update_moving_to_a_comma_field_is_refused() {
    let db = fresh_db();
    run_cli(&["occur", "gym"], &db).unwrap();
    let slug = logged_entries(&db, "gym")[0].slug.to_string();
    let err = refusal(&["update", &slug, "field=a,b"], &db);
    assert!(err.contains("cannot contain ','"), "{err}");
    assert_eq!(logged_entries(&db, "gym").len(), 1);
}

/// A row already stored in a comma field is not moved by an update, so the
/// update goes through.
#[test]
fn an_existing_comma_entry_stays_updatable() {
    let db = fresh_db();
    let row = datum_core::test_util::EntryBuilder::new("a,b").build();
    db.insert_entry(&row).unwrap();
    run_cli(&["update", row.slug.as_str(), "x=1"], &db).unwrap();
    assert_eq!(logged_entries(&db, "a,b").len(), 1);
}

/// Declaring a field chooses its name too: `setup` and a kit's `[[field]]`
/// each refuse one no log could then reach (`track x,y` is a list,
/// `track_and_ignore_take_a_list`).
#[test]
fn declaring_a_comma_field_is_refused() {
    let db = fresh_db();
    let kit = "[kit]\nname = \"k\"\n\n[[field]]\nname = \"k,l\"\nverb = \"occur\"\n";
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("k.toml");
    std::fs::write(&path, kit).unwrap();
    let path = path.to_string_lossy().to_string();
    for (args, field) in [
        (vec!["setup", "p,q", "--states", "on"], "p,q"),
        (vec!["kit", "install", &path], "k,l"),
    ] {
        let err = refusal(&args, &db);
        // `setup`'s parser says the whole rule (`datum_parse::field_name`).
        let said = err.contains("cannot contain ','") || err.contains("no equals, commas");
        assert!(said, "{args:?}: {err}");
        assert!(db.load_spec(field).unwrap().is_none(), "{args:?}");
    }
}

/// A spec a comma field already has stays readable and deletable: the
/// check is for a name being chosen, not one already stored, and
/// `setup F --delete` is the way out (`datum_parse::field_name`).
#[test]
fn an_existing_comma_spec_stays_reachable() {
    let db = fresh_db();
    let mut row = datum_core::test_util::EntryBuilder::new("spec")
        .no_time()
        .extra_data(serde_json::json!({"field": "a,b", "verb": "switch"}))
        .build();
    row.slug = datum_core::ids::Slug("spec:a,b".into());
    db.insert_entry(&row).unwrap();
    run_cli(&["setup", "a,b"], &db).unwrap();
    run_cli(&["setup", "a,b", "--delete"], &db).unwrap();
    assert!(db.load_spec("a,b").unwrap().is_none());
}

#[test]
fn whitespace_is_allowed() {
    let db = fresh_db();
    run_cli(&["occur", "a b"], &db).unwrap();
    assert_eq!(logged_entries(&db, "a b").len(), 1);
}

#[test]
fn the_colon_refusal_is_unchanged() {
    let db = fresh_db();
    let err = refusal(&["occur", "x:y"], &db);
    assert!(err.contains("field name cannot contain ':'"), "{err}");
}

/// A spaced field's word is reached by its name as one quoted token —
/// `datum "tea time"`, `datum "tea time" end` — and logs to the field, not to
/// `tea` (da-7h73h).
#[test]
fn a_spaced_fields_word_logs_to_it() {
    let db = fresh_db();
    run_cli(&["setup", "tea time", "--verb", "start"], &db).unwrap();
    run_cli(&["tea time", "-q"], &db).unwrap();
    run_cli(&["tea time", "end"], &db).unwrap();
    assert_eq!(logged_entries(&db, "tea time").len(), 2);
    assert!(logged_entries(&db, "tea").is_empty());
}

/// `track a,b` and `ignore a,b` are one write a field, in order, and never
/// a field named `a,b` (da-klzka).
#[test]
fn track_and_ignore_take_a_list() {
    let db = fresh_db();
    run_cli(&["track", "a,b", "--verb", "occur"], &db).unwrap();
    for f in ["a", "b"] {
        assert!(db.load_spec(f).unwrap().is_some(), "{f}");
    }
    run_cli(&["ignore", "a,b,c"], &db).unwrap();
    let ignored: Vec<String> = db
        .get_tracked_fields(chrono::Utc::now())
        .unwrap()
        .into_iter()
        .filter(|f| f.ignored)
        .map(|f| f.field)
        .collect();
    assert_eq!(ignored.len(), 3, "{ignored:?}");
    for f in ["a", "b", "c"] {
        assert!(ignored.iter().any(|i| i == f), "{f}: {ignored:?}");
    }
    assert!(logged_entries(&db, "a,b,c").is_empty());
    assert!(logged_entries(&db, "a,b").is_empty());
}

/// A name refused alone refuses the list before any of it is written.
#[test]
fn a_list_with_a_refused_name_writes_nothing() {
    let db = fresh_db();
    for args in [
        &["track", "p,x:y", "--verb", "occur"][..],
        &["track", "p,q"],
        &["track", "p,,q", "--verb", "occur"],
        &["ignore", "p,x:y"],
        &["ignore", "p,"],
        &["track", "p,alias", "--kind", "moment"],
        &["ignore", "p,alias"],
    ] {
        refusal(args, &db);
        for f in ["p", "q"] {
            assert!(logged_entries(&db, f).is_empty(), "{args:?}: {f}");
            assert!(db.load_spec(f).unwrap().is_none(), "{args:?}: {f}");
        }
    }
    // A reserved name with a spec of its own still takes no row.
    run_cli(&["setup", "view", "--kind", "moment"], &db).unwrap();
    refusal(&["track", "p,view"], &db);
    assert!(logged_entries(&db, "p").is_empty());
    // A FINISHED field takes no row either.
    run_cli(&["setup", "old", "--kind", "moment"], &db).unwrap();
    run_cli(&["finish", "old"], &db).unwrap();
    refusal(&["ignore", "p,old"], &db);
    assert!(logged_entries(&db, "p").is_empty());
    // Nor does `finish` write the names before a reserved one (da-bidys).
    run_cli(&["moment", "p"], &db).unwrap();
    refusal(&["finish", "p,view"], &db);
    assert_eq!(logged_entries(&db, "p").len(), 1);
    // An `ignore` with changes declares a spec, so it asks a later name
    // what `setup` would (da-qo5ae).
    let hid = logged_entries(&db, "p")[0].hid.to_string();
    for args in [
        &["ignore", "p,newone", "--color", "red"][..],
        &["ignore", &format!("p,{hid}"), "--kind", "moment"],
    ] {
        refusal(args, &db);
        assert_eq!(logged_entries(&db, "p").len(), 1, "{args:?}");
    }
    // A later name holding an entry at the very instant refuses the list.
    run_cli(&["moment", "b", "-y", "-t", "10:00"], &db).unwrap();
    for command in ["ignore", "finish"] {
        refusal(&[command, "p,b", "-y", "-t", "10:00"], &db);
        assert_eq!(logged_entries(&db, "p").len(), 1, "{command}");
    }
    // A later name whose own spec refuses the change (da-axcwu).
    run_cli(
        &["setup", "by", "--kind", "moment", "--symbol-by", "k"],
        &db,
    )
    .unwrap();
    run_cli(&["setup", "unby", "--kind", "moment"], &db).unwrap();
    let had = db.load_spec("by").unwrap().map(|s| serde_json::json!(s));
    for command in ["ignore", "track"] {
        refusal(&[command, "by,unby", "--symbol-map", "v=x"], &db);
        assert!(logged_entries(&db, "by").is_empty(), "{command}");
        let has = db.load_spec("by").unwrap().map(|s| serde_json::json!(s));
        assert_eq!(has, had, "{command}");
    }
    // A later template tying a stored one, or one listed before it
    // (da-035b0).
    run_cli(&["setup", "x__%a%", "--kind", "moment"], &db).unwrap();
    for (list, first) in [("unby,%a%__y", "unby"), ("m__%a%,%a%__n", "m__%a%")] {
        for command in ["ignore", "track"] {
            refusal(&[command, list, "--kind", "moment"], &db);
            assert!(logged_entries(&db, first).is_empty(), "{command} {list}");
        }
        assert!(db.load_spec("m__%a%").unwrap().is_none(), "{list}");
    }
    // A name listed twice is written once.
    run_cli(&["finish", "p,p"], &db).unwrap();
    assert_eq!(logged_entries(&db, "p").len(), 2);
}

/// A field or a state named like a flag is refused where it is chosen, since
/// a line reads `--note` or `-y` as a flag wherever it is typed (da-yol0a).
/// A dash inside a name and a negative number are names.
#[test]
fn a_name_read_as_a_flag_is_refused_where_it_is_chosen() {
    let db = fresh_db();
    run_cli(&["occur", "gym"], &db).unwrap();
    let slug = logged_entries(&db, "gym")[0].slug.to_string();
    let err = refusal(&["update", &slug, "field=--note"], &db);
    assert!(err.contains("a field named like a flag"), "{err}");
    assert!(logged_entries(&db, "--note").is_empty());

    run_cli(&["setup", "mood", "--kind", "change"], &db).unwrap();
    let err = refusal(&["setup", "mood", "--add-state=-y"], &db);
    assert!(err.contains("a state named like a flag"), "{err}");
    let err = refusal(&["setup", "mood", "--states=happy,--x"], &db);
    assert!(err.contains("a state named like a flag"), "{err}");
    assert!(refusal(&["-y"], &db).contains("-y"));
    assert!(logged_entries(&db, "mood").is_empty());

    run_cli(
        &["setup", "score", "--kind", "change", "--states=-1,0,1"],
        &db,
    )
    .unwrap();
    run_cli(&["-1"], &db).unwrap();
    assert_eq!(logged_entries(&db, "score")[0].state, Some((-1).into()));
    run_cli(&["occur", "a-b", "-y"], &db).unwrap();
    run_cli(&["a-b", "-y", "-t", "9:00"], &db).unwrap();
    assert_eq!(logged_entries(&db, "a-b").len(), 2);
}
