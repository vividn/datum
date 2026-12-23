//! The `setup` flags datum.day's field page writes its edits with, in place
//! of the whole spec's JSON (da_xf1obsvv): each sets one thing, clears it,
//! and leaves the rest.

use crate::common::run_cli;
use datum_core::test_util::fresh_db;
use serde_json::{json, Value};

/// `setup tea <flags>` in turn on one database, and the spec each leaves.
fn after(lines: &[&[&str]]) -> Vec<Value> {
    let db = fresh_db();
    run_cli(&["setup", "tea", "--kind", "moment"], &db).unwrap();
    run_cli(&["setup", "body", "--kind", "on/off"], &db).unwrap();
    lines
        .iter()
        .map(|flags| {
            run_cli(&[&["setup", "tea"], *flags].concat(), &db).unwrap_or_else(|e| panic!("{e}"));
            serde_json::to_value(db.load_spec("tea").unwrap().unwrap()).unwrap()
        })
        .collect()
}

#[test]
fn a_lane_is_placed_anchored_and_freed() {
    let s = after(&[
        &["--y", "0.2", "--height", "0.1", "--anchorable"],
        &["--y", "", "--height=", "--relative-to", "body"],
        &["--anchor-pos", "-0.5", "--anchor-size", "0.25"],
        &["--relative-to", "", "--not-anchorable"],
    ]);
    assert_eq!((&s[0]["y"], &s[0]["height"]), (&json!(0.2), &json!(0.1)));
    assert_eq!(s[0]["anchorable"], json!(true));
    assert_eq!((&s[1]["y"], &s[1]["height"]), (&Value::Null, &Value::Null));
    let anchor = |s: &Value| {
        json!([
            s["relative_to"],
            s["anchor_pos_ratio"],
            s["anchor_size_ratio"]
        ])
    };
    assert_eq!(anchor(&s[1]), json!(["body", 0.0, 1.0]));
    assert_eq!(anchor(&s[2]), json!(["body", -0.5, 0.25]));
    assert_eq!(anchor(&s[3]), json!([null, null, null]));
    assert!(s[3].get("anchorable").is_none());
}

#[test]
fn labels_words_description_and_an_icon_in_the_line() {
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1"/>"#;
    let s = after(&[
        &[
            "--labels",
            r"cups=over,a\,b=under",
            "--no-autoalias",
            "--icon",
            svg,
            "--description",
            "hot",
        ],
        &[
            "--labels",
            "",
            "--autoalias",
            "--icon",
            "",
            "--description",
            "",
        ],
    ]);
    assert_eq!(
        s[0]["labels"],
        json!([{"show": "cups", "at": "over"}, {"show": "a,b", "at": "under"}])
    );
    assert_eq!(s[0]["no_autoalias"], json!(true));
    assert_eq!(s[0]["icon"], json!(svg));
    assert_eq!(s[0]["description"], json!("hot"));
    for key in ["labels", "icon"] {
        assert!(s[1].get(key).is_none(), "{key}");
    }
    assert_eq!(s[1]["description"], Value::Null);
    assert_ne!(s[1]["no_autoalias"], json!(true));
}

#[test]
fn a_key_is_typed_respelled_reordered_and_untyped() {
    let s = after(&[
        &["-k", "cups", "-k", "temp=", "--key-type", "cups=number"],
        // A typed key's new spelling is what a log reads, not its old one.
        &["-k", "cups=2"],
        &["--key-order", "temp,cups"],
        &["--key-type", "cups="],
    ]);
    let sub = |s: &Value| s["subfields"]["cups"].clone();
    assert_eq!(
        sub(&s[0]),
        json!({"required": true, "value_type": "number", "in_slug": false, "default": null})
    );
    assert_eq!(
        sub(&s[1]),
        json!({"required": false, "value_type": "number", "in_slug": false, "default": 2})
    );
    assert_eq!(s[2]["data_keys"], json!(["temp=", "cups=2"]));
    assert_eq!(s[3]["data_keys"], json!(["temp=", "cups=2"]));
    assert_eq!(sub(&s[3]), Value::Null);
}

/// A key only a subfield declares keeps its declaration with its type gone.
#[test]
fn a_key_declared_by_its_subfield_alone_is_kept_untyped() {
    let s = after(&[
        &[
            "--from-json",
            r#"{"verb":"moment","subfields":{"cups":{"value_type":"number","default":3}}}"#,
        ],
        &["--key-type", "cups="],
    ]);
    assert_eq!(s[1]["data_keys"], json!(["cups=3"]));
    assert_eq!(s[1].get("subfields").and_then(|m| m.get("cups")), None);
}

#[test]
fn what_no_flag_can_mean_is_refused() {
    let db = fresh_db();
    run_cli(&["setup", "tea", "--kind", "moment", "-k", "cups"], &db).unwrap();
    for (flags, says) in [
        (["--key-type", "spoons=number"], "has no key 'spoons'"),
        (["--key-type", "cups=furlong"], "no type 'furlong'"),
        (["--labels", "cups"], "SHOW=AT"),
        (["--labels", "cups=sideways"], "no label position"),
        (["--anchor-pos", "0.5"], "anchor triple"),
    ] {
        let e = run_cli(&["setup", "tea", flags[0], flags[1]], &db).unwrap_err();
        assert!(format!("{e:#}").contains(says), "{flags:?}: {e:#}");
    }
}

/// What a page's Revert writes that no edit on it does (da_4v2q53wd).
#[test]
fn a_z_index_and_an_id_template_are_cleared_and_a_forgotten_state_archived() {
    let s = after(&[
        &["--z-index", "0.7", "--id-template", "%cups%"],
        &["--z-index", "", "--id-template", ""],
        &[
            "--states",
            "hot",
            "--add-state",
            "iced",
            "--archive-state",
            "iced",
        ],
    ]);
    assert_eq!(
        (&s[0]["z_index"], &s[0]["id_template"]),
        (&json!(0.7), &json!("%cups%"))
    );
    assert_eq!(
        (&s[1]["z_index"], &s[1]["id_template"]),
        (&Value::Null, &Value::Null)
    );
    assert_eq!(
        (&s[2]["allowed_states"], &s[2]["archived"]),
        (&json!(["hot"]), &json!(["iced"]))
    );
}
