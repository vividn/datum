//! `datum alias list --json` (da-x6yj): every alias in the namespace as
//! `{ name, expansion, source, fields }`, the fields it relates to
//! (da_xd6shjmp). The datum.day aliases widget reads it.
//!
//! Through the real binary, because what is asserted is stdout.

use std::path::Path;
use std::process::Output;

use serde_json::{json, Value};

fn datum(db: &Path, args: &[&str]) -> Output {
    crate::common::datum()
        .env("DATUM_DB", db)
        .env("DATUM_HOME", db.parent().unwrap())
        .env("DATUM_CONFIG_HOME", db.parent().unwrap())
        .env("NO_COLOR", "1")
        .args(args)
        .output()
        .expect("spawn datum")
}

fn ok(db: &Path, args: &[&str]) -> String {
    let out = datum(db, args);
    assert!(
        out.status.success(),
        "datum {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn alias_list_json_has_user_and_derived() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("t.db");
    ok(&db, &["setup", "coffee", "--verb", "occur"]);
    ok(&db, &["alias", "set", "cof", "occur coffee cups=1"]);

    let listed: Value = serde_json::from_str(&ok(&db, &["alias", "list", "--json"])).unwrap();
    assert_eq!(
        listed,
        json!([
            { "name": "cof", "expansion": "occur coffee cups=1", "source": "user",
              "fields": ["coffee"] },
            { "name": "coffee", "expansion": "moment coffee", "source": "derived",
              "fields": ["coffee"] },
        ])
    );

    // The text form is unchanged.
    assert_eq!(
        ok(&db, &["alias", "list"]),
        "  cof → datum occur coffee cups=1\n  coffee → datum moment coffee\n"
    );
}

#[test]
fn alias_list_json_on_an_empty_db_is_an_empty_array() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("t.db");
    // A read creates no database (da-ov6x5): `db migrate` makes it.
    ok(&db, &["db", "migrate"]);
    assert_eq!(ok(&db, &["alias", "list", "--json"]).trim(), "[]");
}

#[test]
fn alias_list_refuses_what_it_does_not_take() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("t.db");
    for extra in ["--bogus", "coffee"] {
        let out = datum(&db, &["alias", "list", extra]);
        assert!(!out.status.success(), "`alias list {extra}` must fail");
    }
}

/// A kit's alias names its kit, and an alias's description is printed:
/// by `alias list`, `alias show` and `--json` (da-wxan9). The person's own
/// alias, with neither, keeps its one line.
#[test]
fn alias_list_and_show_name_the_kit_and_the_description() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("t.db");
    let kit = tmp.path().join("lang.toml");
    std::fs::write(
        &kit,
        "[kit]\nname = \"lang\"\n\n[[alias]]\nname = \"vbp\"\n\
         expands_to = \"note word pos=verb\"\ndescription = \"a verb and its gloss\"\n",
    )
    .unwrap();
    ok(&db, &["kit", "install", "--yes", kit.to_str().unwrap()]);
    ok(&db, &["alias", "set", "cof", "occur coffee"]);

    assert_eq!(
        ok(&db, &["alias", "list"]),
        "  cof → datum occur coffee\n\
         \x20 vbp → datum note word pos=verb  (kit lang)\n\
         \x20     a verb and its gloss\n"
    );
    assert_eq!(
        ok(&db, &["alias", "show", "vbp"]),
        "vbp → datum note word pos=verb  (kit lang)\n    a verb and its gloss\n"
    );
    let listed: Value = serde_json::from_str(&ok(&db, &["alias", "list", "--json"])).unwrap();
    assert_eq!(
        listed,
        json!([
            { "name": "cof", "expansion": "occur coffee", "source": "user",
              "fields": ["coffee"] },
            { "name": "vbp", "expansion": "note word pos=verb", "source": "user",
              "fields": ["word"], "kit": "lang", "description": "a verb and its gloss" },
        ])
    );
}

/// Each alias's fields are read as the line would be, never by its text
/// (da_xd6shjmp): `--field` finds one that logs the field, names it among
/// others or runs a command over it, and none that says its name as a value.
#[test]
fn alias_list_field_finds_every_alias_that_relates_to_it() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("t.db");
    ok(&db, &["setup", "coffee", "--kind", "moment"]);
    ok(&db, &["setup", "mood", "--kind", "change"]);
    // Name, expansion, its fields, and whether there may be others.
    let aliases: &[(&str, &str, &[&str], bool)] = &[
        (
            "among",
            "cof , change mood calm",
            &["coffee", "mood"],
            false,
        ),
        ("array", "moment coffee,tea", &["coffee", "tea"], false),
        ("cof", "moment coffee cups=1", &["coffee"], false),
        ("entry", "retime coffee:_ -t 10:00", &["coffee"], false),
        ("keyed", "moment cups=1 field=coffee", &["coffee"], false),
        ("looks", "tail cof -n 3", &["coffee"], false),
        ("nothing", "stats", &[], false),
        ("open", "moment $1", &[], true),
        ("partly", "moment coffee , moment $1", &["coffee"], true),
        ("query", "view \"select 'coffee'\"", &[], true),
        ("sums", "stats mood:calm", &["mood"], false),
        ("text", "remark tea \"coffee\"", &["tea"], false),
        ("value", "change mood coffee", &["mood"], false),
    ];
    for (name, expansion, ..) in aliases {
        ok(&db, &["alias", "set", name, expansion]);
    }
    let list = |args: &[&str]| -> Vec<Value> {
        let argv = [&["alias", "list", "--json"], args].concat();
        serde_json::from_str(&ok(&db, &argv)).unwrap()
    };

    let all = list(&[]);
    for (name, _, fields, others) in aliases {
        let a = all.iter().find(|a| a["name"] == *name).unwrap();
        assert_eq!(a["fields"], json!(fields), "{name}");
        assert_eq!(a["unresolved"].is_string(), *others, "{name}: {a}");
    }

    let of_coffee = list(&["--field", "coffee"]);
    let names: Vec<_> = (of_coffee.iter())
        .map(|a| a["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        ["among", "array", "cof", "entry", "keyed", "looks", "open", "partly", "query", "coffee"]
    );
    // What may relate to it says why in the text form, and only there.
    let text = ok(&db, &["alias", "list", "--field=coffee"]);
    assert_eq!(text.matches("field unknown: ").count(), 2, "{text}");

    for bad in [&["--field"][..], &["--names", "--field", "coffee"]] {
        let argv = [&["alias", "list"], bad].concat();
        assert!(!datum(&db, &argv).status.success(), "{argv:?}");
    }
}
