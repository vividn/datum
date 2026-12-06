//! `datum kit install` carries what a kit says, or refuses it by name
//! (da-uokdb, from da-g1bbi's catalog).

use crate::common;

use common::run_cli;
use datum_core::db::Db;
use datum_core::field_spec::Render;
use datum_core::kit_color::resolve_color;
use datum_core::test_util::{fresh_db, logged_entries};
use serde_json::json;

/// Write `toml` as a kit file and install it with `extra` flags.
fn install(db: &Db, toml: &str, extra: &[&str]) -> anyhow::Result<()> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("k.toml");
    std::fs::write(&path, toml).unwrap();
    let path = path.to_string_lossy().to_string();
    run_cli(&[&["kit", "install", &path][..], extra].concat(), db)
}

/// `hidden = true` installs a hidden spec — the `render = false` that
/// `setup` stores — and export writes it back.
#[test]
fn hidden_installs_a_hidden_spec() {
    let db = fresh_db();
    let kit =
        "[kit]\nname = \"k\"\n\n[[field]]\nname = \"mood\"\nverb = \"switch\"\nhidden = true\n";
    install(&db, kit, &[]).unwrap();
    let p = db.load_spec("mood").unwrap().unwrap().presentation;
    assert_eq!(p.render, Some(Render::All(false)));
    assert!(!p.renders_on("dayview"), "hidden = true hides the field");

    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out.toml");
    run_cli(&["kit", "export", "k", &out.to_string_lossy()], &db).unwrap();
    let exported = std::fs::read_to_string(&out).unwrap();
    assert!(exported.contains("render = false"), "{exported}");
}

/// A state's colour word resolves as the field's does — to a hue, seeded by
/// its own name — and one that does not resolve refuses the kit, by name.
#[test]
fn state_colours_resolve_like_the_fields() {
    let db = fresh_db();
    let kit = "[kit]\nname = \"k\"\n\n[[field]]\nname = \"mood\"\nverb = \"switch\"\ncolor = \"yellow\"\nstates.a = { color = \"yellow\" }\nstates.b = { color = \"#ABCDEF\" }\n";
    install(&db, kit, &[]).unwrap();
    let spec = db.load_spec("mood").unwrap().unwrap();
    let hue = |name| resolve_color(Some("yellow"), name).unwrap();
    assert_eq!(spec.color, hue("mood"));
    assert_eq!(spec.state_colors.get("a").cloned(), hue("a"));
    assert_eq!(spec.state_colors["b"], "#abcdef");

    let db = fresh_db();
    let bad = kit.replace("#ABCDEF", "aubergine");
    let err = format!("{:#}", install(&db, &bad, &[]).unwrap_err());
    assert!(
        err.contains("'mood' state 'b'") && err.contains("aubergine"),
        "{err}"
    );
    assert!(db.load_spec("mood").unwrap().is_none(), "nothing installed");
}

/// IGNORED and TRACKED are statuses, not states a kit can declare (da-af1u7):
/// a declared state derives a one-word alias, so a bare `IGNORED` ignored the
/// field. `false` is declarable, a never-false field's `end` (da-eqb30).
#[test]
fn a_kit_refuses_a_status_as_a_state() {
    let kit = |states: &str| {
        format!("[kit]\nname = \"statusprobe\"\n\n[[field]]\nname = \"mood\"\nverb = \"switch\"\nstates = {{ good = {{}}, {states} }}\n")
    };
    for (status, does) in [
        ("IGNORED", "datum ignore mood"),
        ("TRACKED", "datum track mood"),
    ] {
        let db = fresh_db();
        let toml = kit(&format!("{status} = {{}}"));
        for extra in [&[][..], &["--dry-run"]] {
            let err = format!("{:#}", install(&db, &toml, extra).unwrap_err());
            assert!(
                err.contains("kit 'statusprobe' field 'mood'")
                    && err.contains(&format!("'{status}' is a status, not a state"))
                    && err.contains(does),
                "{extra:?}: {err}"
            );
        }
        assert!(db.load_spec("mood").unwrap().is_none(), "no row written");
    }

    let db = fresh_db();
    install(&db, &kit("false = {}"), &[]).unwrap();
    let spec = db.load_spec("mood").unwrap().unwrap();
    assert_eq!(spec.allowed_states.unwrap(), ["good", "false"]);
}

/// `--force` over a hand-set spec remembers it, and uninstalling the kit
/// writes it back rather than leaving the field with none.
#[test]
fn uninstall_after_force_gives_back_the_hand_set_spec() {
    let db = fresh_db();
    run_cli(
        &["setup", "mood", "--verb", "switch", "--color", "#123456"],
        &db,
    )
    .unwrap();
    let hand_set = serde_json::to_value(db.load_spec("mood").unwrap().unwrap()).unwrap();
    let kit = "[kit]\nname = \"k\"\n\n[[field]]\nname = \"mood\"\nverb = \"switch\"\ncolor = \"#abcdef\"\n";
    install(&db, kit, &["--force"]).unwrap();
    let forced = db.load_spec("mood").unwrap().unwrap();
    assert_eq!(forced.color.as_deref(), Some("#abcdef"));

    run_cli(&["kit", "uninstall", "k"], &db).unwrap();
    let back = db
        .load_spec("mood")
        .unwrap()
        .expect("the hand-set spec is back");
    assert_eq!(serde_json::to_value(back).unwrap(), hand_set);
    assert!(db.list_kits().unwrap().is_empty());
}

/// A key the format does not read refuses the kit — at install and at
/// `--dry-run` — naming it and its table; the kits in `kits/` still install.
#[test]
fn an_unknown_key_refuses_the_kit_by_name() {
    let kit =
        "[kit]\nname = \"k\"\n\n[[field]]\nname = \"water\"\nverb = \"occur\"\nunti = \"ml\"\n";
    for extra in [&[][..], &["--dry-run"]] {
        let db = fresh_db();
        let err = format!("{:#}", install(&db, kit, extra).unwrap_err());
        assert!(err.contains("[[field]] water: unknown key «unti»"), "{err}");
        assert!(
            db.load_spec("water").unwrap().is_none(),
            "nothing installed"
        );
    }
    let db = fresh_db();
    let meta = "[kit]\nname = \"k\"\nvresion = \"1\"\n";
    let err = format!("{:#}", install(&db, meta, &[]).unwrap_err());
    assert!(err.contains("[kit]: unknown key «vresion»"), "{err}");
    let state = kit.replace("unti = \"ml\"", "states.a = { colr = \"red\" }");
    let err = format!("{:#}", install(&db, &state, &[]).unwrap_err());
    assert!(
        err.contains("[[field]] water: unknown key «states.a.colr»"),
        "{err}"
    );
    // Keys the format once parsed and dropped: nothing draws them, so they
    // refuse like any other (da-uokdb).
    for (key, named) in [
        ("kind = \"block\"", "«kind»"),
        ("state_pos = 0.1", "«state_pos»"),
        ("state_size = 0.5", "«state_size»"),
        ("states.a = { pos = 0.2 }", "«states.a.pos»"),
        ("states.a = { size = 0.3 }", "«states.a.size»"),
    ] {
        let err = format!(
            "{:#}",
            install(&db, &kit.replace("unti = \"ml\"", key), &[]).unwrap_err()
        );
        assert!(
            err.contains(&format!("[[field]] water: unknown key {named}")),
            "{err}"
        );
    }

    for shipped in ["sample", "chores"] {
        let path = format!("{}/../../kits/{shipped}.toml", env!("CARGO_MANIFEST_DIR"));
        run_cli(&["kit", "install", &path, "--yes"], &fresh_db()).unwrap();
    }
}

/// Kit `a` forced over kit `b`, which was forced over a hand-set spec: the
/// hand-set spec comes back whichever kit is uninstalled first, and neither
/// kit outlives its own uninstall.
#[test]
fn a_kit_forced_over_a_kit_unwinds_in_either_order() {
    let kit = |name: &str, color: &str| {
        format!("[kit]\nname = \"{name}\"\n\n[[field]]\nname = \"mood\"\nverb = \"switch\"\ncolor = \"{color}\"\n")
    };
    for order in [["a", "b"], ["b", "a"]] {
        let db = fresh_db();
        run_cli(
            &["setup", "mood", "--verb", "switch", "--color", "#123456"],
            &db,
        )
        .unwrap();
        let hand_set = serde_json::to_value(db.load_spec("mood").unwrap().unwrap()).unwrap();
        install(&db, &kit("b", "#bbbbbb"), &["--force"]).unwrap();
        install(&db, &kit("a", "#aaaaaa"), &["--force"]).unwrap();

        run_cli(&["kit", "uninstall", order[0]], &db).unwrap();
        let color = db.load_spec("mood").unwrap().unwrap().color;
        let left = if order[0] == "a" {
            "#bbbbbb"
        } else {
            "#aaaaaa"
        };
        assert_eq!(color.as_deref(), Some(left), "{order:?}");
        run_cli(&["kit", "uninstall", order[1]], &db).unwrap();
        let back = db.load_spec("mood").unwrap().unwrap();
        assert_eq!(serde_json::to_value(back).unwrap(), hand_set, "{order:?}");
        assert!(db.list_kits().unwrap().is_empty(), "{order:?}");
    }
}

const ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><circle cx="5" cy="5" r="4"/></svg>"#;

/// A `[[field]]` that says everything `setup` can (da-dtmlv), states
/// written out of alphabetical order.
pub(crate) fn whole_field_kit() -> String {
    format!(
        r##"[kit]
name = "k"

[[field]]
name = "mood"
verb = "switch"
description = "how the day feels"
id_template = "%field%:%state%"
only_listed_keys = true
only_listed_states = true
remainder = "extra_data"
no_autoalias = true
color = "#123456"
symbol = "●"
icon = '{ICON}'
symbol_scale = 2.5
symbol_aspect = 0.5
labels = [{{ show = "level", at = "over" }}, {{ show = "why", at = "under" }}]
anchorable = true
tags = ["feel"]
subfields.why = {{ value_type = "string" }}
subfields.level = {{ value_type = "number", required = true }}
glyph_by = {{ key = "why", map = {{ work = "w" }} }}
conflict = "merge"
key_conflict.why = "replace"
states.tired = {{ color = "#868e96", symbol = "z", description = "worn out" }}
states.calm = {{}}
states.sleepy = {{ color = "#000000", archived = true }}
states.gone = {{ archived = true }}
"##
    )
}

fn spec_json(db: &Db, field: &str) -> serde_json::Value {
    serde_json::to_value(db.load_spec(field).unwrap().unwrap()).unwrap()
}

/// A kit field installs the spec `setup` stores for the same keys, and
/// its states keep the order the kit wrote them in.
#[test]
fn a_kit_field_installs_what_spec_set_stores() {
    let db = fresh_db();
    install(&db, &whole_field_kit(), &[]).unwrap();

    let by_hand = fresh_db();
    let json = serde_json::json!({
        "field": "mood",
        "verb": "switch",
        "description": "how the day feels",
        "id_template": "%field%:%state%",
        "only_listed_keys": true,
        "only_listed_states": true,
        "remainder": "extra_data",
        "no_autoalias": true,
        "color": "#123456",
        "symbol": "●",
        "icon": ICON,
        "symbol_scale": 2.5,
        "symbol_aspect": 0.5,
        // The old keys, which `setup` reads as the kit's two labels.
        "key_above": "level",
        "key_below": "why",
        "anchorable": true,
        "tags": ["feel"],
        "subfields": {
            "why": {"value_type": "string"},
            "level": {"value_type": "number", "required": true},
        },
        "symbol_by": {"key": "why", "map": {"work": "w"}},
        "allowed_states": ["tired", "calm"],
        "archived": ["sleepy", "gone"],
        "conflict": "merge",
        "key_conflict": {"why": "replace"},
        "state_colors": {"tired": "#868e96", "sleepy": "#000000"},
        "state_symbols": {"tired": "z"},
        "state_descriptions": {"tired": "worn out"},
    });
    run_cli(
        &["setup", "mood", "--from-json", &json.to_string()],
        &by_hand,
    )
    .unwrap();

    let installed = spec_json(&db, "mood");
    assert_eq!(installed, spec_json(&by_hand, "mood"));
    assert_eq!(
        installed["allowed_states"],
        serde_json::json!(["tired", "calm"])
    );
    assert!(installed.get("derived_aliases").is_none(), "{installed}");
    assert_eq!(installed["anchorable"], true);
}

/// da-cepjy: a kit that names `key_above` / `key_below`, as kits did before
/// `labels`, installs them as two labels, over and under.
#[test]
fn a_kits_old_label_keys_install_as_labels() {
    let db = fresh_db();
    let kit = "[kit]\nname = \"k\"\n\n[[field]]\nname = \"weight\"\nverb = \"occur\"\nkey_above = \"kg\"\nkey_below = \"note\"\n";
    install(&db, kit, &[]).unwrap();
    assert_eq!(
        spec_json(&db, "weight")["labels"],
        serde_json::json!([{"show": "kg", "at": "over"}, {"show": "note", "at": "under"}])
    );
}

/// The sample kit's mood keeps the order a day goes in, not the alphabet.
#[test]
fn states_keep_the_order_the_kit_wrote() {
    let db = fresh_db();
    install(&db, include_str!("../../../kits/sample.toml"), &[]).unwrap();
    let mood = db.load_spec("mood").unwrap().unwrap();
    assert_eq!(
        mood.allowed_states.unwrap(),
        ["focused", "happy", "calm", "tired"]
    );
    assert!(db
        .load_spec("water")
        .unwrap()
        .unwrap()
        .subfields
        .contains_key("amount"));
}

/// `kit export` gives back every key, states in their order, and what it
/// gives back installs the same spec again.
#[test]
fn kit_export_round_trips_the_whole_field() {
    let export = |db: &Db| {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out.toml");
        run_cli(&["kit", "export", "k", &out.to_string_lossy()], db).unwrap();
        std::fs::read_to_string(&out).unwrap()
    };
    let db = fresh_db();
    install(&db, &whole_field_kit(), &[]).unwrap();
    let first = export(&db);
    for key in [
        "description",
        "id_template",
        "only_listed_keys = true",
        "only_listed_states = true",
        "remainder = \"extra_data\"",
        "no_autoalias = true",
        "icon",
        "symbol_by",
        "symbol_scale = 2.5",
        "symbol_aspect = 0.5",
        "show = \"level\"",
        "at = \"under\"",
        "anchorable = true",
        "subfields",
        "worn out",
        "conflict = \"merge\"",
        "why = \"replace\"",
        "archived = true",
    ] {
        assert!(first.contains(key), "{key} missing from:\n{first}");
    }
    assert!(first.find("tired") < first.find("calm"), "{first}");
    assert!(first.find("calm") < first.find("sleepy"), "{first}");
    assert!(first.find("sleepy") < first.find("gone"), "{first}");

    let again = fresh_db();
    install(&again, &first, &[]).unwrap();
    assert_eq!(spec_json(&again, "mood"), spec_json(&db, "mood"));
    assert_eq!(export(&again), first);
}

/// da-wlme2: a kit's `conflict` takes the words `setup --conflict` does:
/// `rekey` is a line's alone, refused for the field and for one key.
#[test]
fn a_kit_refuses_rekey_as_a_fields_conflict() {
    for line in ["conflict = \"rekey\"", "key_conflict.why = \"rekey\""] {
        let kit =
            format!("[kit]\nname = \"k\"\n\n[[field]]\nname = \"tea\"\nverb = \"occur\"\n{line}\n");
        let db = fresh_db();
        let err = format!("{:#}", install(&db, &kit, &[]).unwrap_err());
        assert!(err.contains("rekey is a line's alone"), "{err}");
        assert!(db.load_spec("tea").unwrap().is_none(), "nothing installed");
    }
}

/// da-d608p: a kit's `string_remainder` and `comment_remainder` log as
/// `track -SR` and `track -C` do, export carries them back, and the pairs
/// `track` refuses a kit refuses, installing nothing.
#[test]
fn a_kit_routes_leftover_words_as_track_does() {
    let kit = "[kit]\nname = \"k\"\n\n[[field]]\nname = \"book\"\nverb = \"add\"\nid_keys = [\"id\"]\nremainder = \"title\"\nstring_remainder = true\n\n[[field]]\nname = \"tea\"\nverb = \"occur\"\ncomment_remainder = true\n";
    let db = fresh_db();
    install(&db, kit, &[]).unwrap();
    run_cli(&["add", "book", "dune", "the", "spice"], &db).unwrap();
    run_cli(&["tea", "green", "leaf"], &db).unwrap();
    let data = |f| logged_entries(&db, f)[0].data.clone().unwrap();
    assert_eq!(data("book"), json!({"id": "dune", "title": "the spice"}));
    assert_eq!(data("tea"), json!({"comment": ["green leaf"]}));

    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out.toml");
    run_cli(&["kit", "export", "k", &out.to_string_lossy()], &db).unwrap();
    let exported = std::fs::read_to_string(&out).unwrap();
    let again = fresh_db();
    install(&again, &exported, &[]).unwrap();
    for f in ["book", "tea"] {
        assert_eq!(spec_json(&again, f), spec_json(&db, f), "{exported}");
    }
    assert!(spec_json(&again, "book")["string_remainder"] == true);
    assert!(spec_json(&again, "tea")["comment_remainder"] == true);
    assert!(!exported.contains("anchorable"), "{exported}");

    for (bad, word) in [
        (
            kit.replace("remainder = \"title\"\n", ""),
            "give remainder too",
        ),
        (
            kit.replace(
                "comment_remainder",
                "remainder = \"kind\"\ncomment_remainder",
            ),
            "give one",
        ),
    ] {
        let db = fresh_db();
        let err = format!("{:#}", install(&db, &bad, &[]).unwrap_err());
        assert!(err.contains(word), "{err}");
        assert!(db.load_spec("book").unwrap().is_none(), "nothing installed");
    }
}

/// An icon `setup` refuses, a kit refuses with the same words, and a
/// glyph that is not one character too; nothing is installed.
#[test]
fn a_kit_refuses_the_icon_and_glyph_spec_set_refuses() {
    let no_viewbox = ICON.replace(r#" viewBox="0 0 10 10""#, "");
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("i.svg");
    std::fs::write(&file, &no_viewbox).unwrap();
    let db = fresh_db();
    let by_hand = run_cli(
        &[
            "setup",
            "mood",
            "--verb",
            "switch",
            "--icon",
            &file.to_string_lossy(),
        ],
        &db,
    )
    .unwrap_err()
    .to_string();
    let kit = whole_field_kit().replace(ICON, &no_viewbox);
    let err = format!("{:#}", install(&db, &kit, &[]).unwrap_err());
    assert!(err.contains("'mood'") && err.contains(&by_hand), "{err}");
    assert!(db.load_spec("mood").unwrap().is_none(), "nothing installed");

    let kit = whole_field_kit().replace(r#"symbol = "z""#, r#"symbol = "zz""#);
    let err = format!("{:#}", install(&db, &kit, &[]).unwrap_err());
    assert!(
        err.contains("state 'tired' symbol expects one printable character, got 'zz'"),
        "{err}"
    );
    assert!(db.load_spec("mood").unwrap().is_none(), "nothing installed");

    // A glyph_by map value names the value it draws for (da-am7cq).
    let kit = whole_field_kit().replace(r#"work = "w""#, r#"work = "ww""#);
    let err = format!("{:#}", install(&db, &kit, &[]).unwrap_err());
    assert!(
        err.contains("symbol_by value 'work' symbol expects one printable character, got 'ww'"),
        "{err}"
    );
    assert!(db.load_spec("mood").unwrap().is_none(), "nothing installed");

    // A size factor spec refuses, a kit refuses too (da-gah1q).
    let kit = whole_field_kit().replace("symbol_aspect = 0.5", "symbol_aspect = 0");
    let err = format!("{:#}", install(&db, &kit, &[]).unwrap_err());
    assert!(
        err.contains("'mood'") && err.contains("symbol_aspect must be a number above 0, got 0"),
        "{err}"
    );
    assert!(db.load_spec("mood").unwrap().is_none(), "nothing installed");
}

/// A factor of 1 is what an unset one draws: a kit stores it unset, as
/// `setup` does (da-gah1q).
#[test]
fn a_kit_factor_of_one_is_stored_unset() {
    let db = fresh_db();
    let kit = whole_field_kit().replace("symbol_scale = 2.5", "symbol_scale = 1");
    install(&db, &kit, &[]).unwrap();
    let spec = db.load_spec("mood").unwrap().unwrap();
    assert_eq!(spec.presentation.symbol_scale, None);
    assert_eq!(spec.presentation.symbol_aspect, Some(0.5));
}

/// `kit show` of a kit nobody installed refuses by name (da-4mu1a).
#[test]
fn kit_show_refuses_an_unknown_kit_by_name() {
    let db = fresh_db();
    let err = format!("{:#}", run_cli(&["kit", "show", "nope"], &db).unwrap_err());
    assert!(err.contains("no installed kit named 'nope'"), "{err}");
}

/// A field, an alias and a view that are fine, and a command whose colour
/// rule the rule language refuses — vremya's meds kit (da-45amw).
const HALF_GOOD: &str = r#"[kit]
name = "meds"

[[field]]
name = "dose"
verb = "occur"

[[alias]]
name = "ibu"
expands_to = "occur dose drug=ibuprofen mg=400"

[[view]]
name = "doses"
sql = "SELECT json_extract(data, '$.drug') AS drug FROM entries WHERE field = 'dose'"

[[command]]
name = "meds"
view = "doses"

[[command.color_rules]]
when = "drug = 'ibuprofen' AND mg > 1200"
color = "red"
"#;

/// Nothing of the kit is in the database: no kit, spec, alias or view.
fn nothing_of_meds(db: &Db) {
    assert!(db.list_kits().unwrap().is_empty(), "no kit is listed");
    assert!(db.load_spec("dose").unwrap().is_none(), "no spec");
    assert!(db.lookup_alias("ibu").unwrap().is_none(), "no alias");
    assert!(db.get_view("doses").unwrap().is_none(), "no view");
}

/// A kit that fails to install writes nothing, and `--dry-run` fails on
/// what the install fails on, rather than reporting what it would install
/// (da-45amw). A bad view is refused the same way, and so is a `unique`
/// index, named with the reason (da-9lo90).
#[test]
fn a_kit_that_fails_installs_nothing_and_a_dry_run_says_so() {
    let good = HALF_GOOD.replace("drug = 'ibuprofen' AND mg > 1200", "drug = 'ibuprofen'");
    let bad_view = good.replace("sql = \"SELECT", "sql = \"PRAGMA");
    let unique = format!(
        "{good}\n[[index]]\nname = \"one_dose\"\non = \"entries\"\nexpression = \"field\"\nunique = true\n"
    );
    let unique_why = "kit index 'one_dose': `unique = true` is not allowed: copies that write \
                      offline can each hold a row the other's index forbids";
    for (kit, why) in [
        (HALF_GOOD, "bad color rule"),
        (&bad_view, "single SELECT"),
        (&unique, unique_why),
    ] {
        for extra in [&["--yes"][..], &["--yes", "--dry-run"]] {
            let db = fresh_db();
            let err = format!("{:#}", install(&db, kit, extra).unwrap_err());
            assert!(err.contains(why), "{extra:?}: {err}");
            nothing_of_meds(&db);
        }
    }
}

/// An index that will not build (an expression naming no column) fails the install before any
/// spec is written, as it undoes its own definitions (da-45amw).
#[test]
fn an_index_that_will_not_build_leaves_no_spec() {
    let db = fresh_db();
    let kit = "[kit]\nname = \"meds\"\n\n[[field]]\nname = \"dose\"\nverb = \"occur\"\ncolor = \"#abcdef\"\n\n[[index]]\nname = \"one_dose\"\non = \"entries\"\nexpression = \"no_such_column\"\n";
    let err = format!("{:#}", install(&db, kit, &["--yes"]).unwrap_err());
    assert!(err.contains("no_such_column"), "{err}");
    assert!(db.load_spec("dose").unwrap().is_none(), "no spec");
    assert!(db.list_kits().unwrap().is_empty(), "no kit is listed");
}

/// da-eqb30: a kit written with `strict` installs as `only_listed_keys`, as
/// a stored spec saying `strict` reads.
#[test]
fn a_kits_strict_installs_as_only_listed_keys() {
    let db = fresh_db();
    install(
        &db,
        "[kit]\nname = \"k\"\n\n[[field]]\nname = \"tea\"\nverb = \"occur\"\nstrict = true\n",
        &[],
    )
    .unwrap();
    assert!(db.load_spec("tea").unwrap().unwrap().only_listed_keys);
}

/// A `[[field]]` name keeps the rule `setup` keeps (da-o6a0d): one `setup`
/// refuses is refused by the kit, naming the rule, the file and the field,
/// and nothing is installed; an inner space is a name like any other.
#[test]
fn a_kit_refuses_a_field_name_setup_refuses() {
    for name in ["i=j", " lead", "-dash"] {
        let db = fresh_db();
        let kit =
            format!("[kit]\nname = \"k\"\n\n[[field]]\nname = \"{name}\"\nverb = \"occur\"\n");
        let err = format!("{:#}", install(&db, &kit, &[]).unwrap_err());
        assert!(err.contains(datum_parse::field_name::RULE), "{err}");
        assert!(
            err.contains("k.toml") && err.contains(&format!("'{name}'")),
            "{err}"
        );
        assert!(db.load_spec(name).unwrap().is_none(), "{name:?}");
        assert!(db.load_specs_by_kit("k").unwrap().is_empty(), "{name:?}");
    }
    let db = fresh_db();
    let kit = "[kit]\nname = \"k\"\n\n[[field]]\nname = \"my coffee\"\nverb = \"occur\"\n";
    install(&db, kit, &[]).unwrap();
    assert!(db.load_spec("my coffee").unwrap().is_some());
}

/// A kit command named after a built-in or its short name is refused at
/// install, and a kit's alias of the name never runs in the built-in's
/// place: `datum stats` read and never logged `y` (da-00llj). The person's
/// own alias does, above the commands (da-zhlz0).
#[test]
fn a_built_in_name_is_no_kit_command_and_no_alias_runs_in_its_place() {
    for name in ["stats", "rt", "kit"] {
        let db = fresh_db();
        let kit = format!(
            "[kit]\nname = \"k\"\n\n[[command]]\nname = \"{name}\"\nexpands_to = \"occur y\"\n"
        );
        let err = format!("{:#}", install(&db, &kit, &[]).unwrap_err());
        assert!(err.contains(&format!("'{name}' is a built-in")), "{err}");
        assert!(db.load_commands_by_kit("k").unwrap().is_empty(), "{name}");
    }
    let db = fresh_db();
    let kit = "[kit]\nname = \"k\"\n\n[[alias]]\nname = \"stats\"\nexpands_to = \"occur y\"\n";
    install(&db, kit, &[]).unwrap();
    run_cli(&["stats"], &db).unwrap();
    assert!(logged_entries(&db, "y").is_empty());
    run_cli(&["alias", "set", "stats", "occur y", "--yes"], &db).unwrap();
    run_cli(&["stats"], &db).unwrap();
    assert_eq!(logged_entries(&db, "y").len(), 1);
}

/// A kit command named like a field's word is refused at install, the
/// kit's field or one already here, dry run or not: the word is expanded
/// first, so typing the command logged to the field (da-9leah).
#[test]
fn a_kit_command_named_like_a_field_is_refused() {
    let command = "[[command]]\nname = \"word\"\nexpands_to = \"tail word\"\n";
    let own =
        format!("[kit]\nname = \"k\"\n\n[[field]]\nname = \"word\"\nverb = \"occur\"\n\n{command}");
    let here = format!("[kit]\nname = \"k\"\n\n{command}");
    for (kit, logged) in [(own, false), (here, true)] {
        let db = fresh_db();
        if logged {
            run_cli(&["occur", "word"], &db).unwrap();
        }
        for extra in [&[][..], &["--dry-run"]] {
            let err = format!("{:#}", install(&db, &kit, extra).unwrap_err());
            assert!(
                err.contains("kit command 'word': typing 'word' logs to the field 'word'"),
                "{err}"
            );
        }
        assert!(db.load_commands_by_kit("k").unwrap().is_empty());
        assert_eq!(db.load_spec("word").unwrap().is_some(), logged);

        // An alias row of the name takes the word before the field does:
        // the command is that alias's clash, skipped as one (da-jp6ji).
        run_cli(&["alias", "set", "word", "tail word"], &db).unwrap();
        install(&db, &kit, &[]).unwrap();
        assert!(db.load_commands_by_kit("k").unwrap().is_empty());
    }
}

/// A `[[widget]]` is stored in the kit's own `kit:<name>` entry, so it goes
/// with the kit, and export writes it back as it was declared (da-gh37k). A
/// row action whose placeholder is no column refuses the kit before any
/// write, dry run or not.
#[test]
fn a_kit_widget_installs_into_its_kit_and_round_trips() {
    let widget = "[[widget]]\nname = \"due\"\ntitle = \"Due now\"\ncommand = \"tail -n 5\"\nrow_action = \"occur {field} -k \\\"note={iti days}\\\"\"\n";
    let kit = format!("[kit]\nname = \"k\"\n\n{widget}");
    let db = fresh_db();
    for extra in [&[][..], &["--dry-run"]] {
        let err = format!("{:#}", install(&db, &kit, extra).unwrap_err());
        assert!(
            err.contains("kit widget 'due': row_action's «{iti days}» is not a column name"),
            "{err}"
        );
    }
    assert!(
        db.load_kit_meta("k").unwrap().is_none(),
        "nothing installed"
    );

    let kit = kit.replace("{iti days}", "{iti_days}");
    install(&db, &kit, &[]).unwrap();
    let widgets = db.load_kit_widgets("k").unwrap();
    assert_eq!(widgets.len(), 1);
    assert_eq!(
        widgets[0].row_action.as_deref(),
        Some("occur {field} -k \"note={iti_days}\"")
    );
    assert!(
        db.load_kit_meta("k").unwrap().is_some(),
        "a kit of widgets alone owns its row"
    );

    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out.toml");
    run_cli(&["kit", "export", "k", &out.to_string_lossy()], &db).unwrap();
    let exported =
        datum_core::kit::KitToml::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!(exported.widgets, widgets);

    run_cli(&["kit", "uninstall", "k"], &db).unwrap();
    assert!(
        db.load_kit_widgets("k").unwrap().is_empty(),
        "uninstalled with its kit"
    );
}

/// A widget is kept by name, as each of the kit's other rows is: a
/// reinstall without --force adds a widget of a new name and keeps an
/// installed one as it was; --force writes the kit's (da-gh37k).
#[test]
fn a_reinstall_adds_a_new_widget_and_keeps_an_installed_one() {
    let w = |name: &str, command: &str| {
        format!("\n[[widget]]\nname = \"{name}\"\ncommand = \"{command}\"\n")
    };
    let kit = |widgets: &str| format!("[kit]\nname = \"k\"\n{widgets}");
    let commands = |db: &Db| -> Vec<(String, String)> {
        db.load_kit_widgets("k")
            .unwrap()
            .into_iter()
            .map(|w| (w.name, w.command))
            .collect()
    };
    let db = fresh_db();
    install(&db, &kit(&w("a", "now")), &[]).unwrap();
    install(&db, &kit(&(w("a", "tail") + &w("b", "tail"))), &[]).unwrap();
    assert_eq!(
        commands(&db),
        [("a".into(), "now".into()), ("b".into(), "tail".into())]
    );
    install(&db, &kit(&w("a", "tail")), &["--force"]).unwrap();
    assert_eq!(commands(&db), [("a".into(), "tail".into())]);
}

/// A widget's command runs on every change, so it may only read: a reading
/// command, or a kit command that runs a view, never `--watch`; and a tap
/// may only log. Each is refused by name, before any write (da-gh37k).
#[test]
fn a_kit_widget_reads_and_its_tap_only_logs() {
    let kit = |command: &str, action: &str| {
        format!(
            "[kit]\nname = \"k\"\n\n[[view]]\nname = \"v\"\nsql = \"SELECT 1 AS n\"\n\n[[command]]\nname = \"list\"\nview = \"v\"\n\n[[widget]]\nname = \"w\"\ncommand = \"{command}\"\nrow_action = \"{action}\"\n"
        )
    };
    for (command, action, refused) in [
        ("occur x", "occur {n}", "command «occur x» may write"),
        (
            "newchore x 3",
            "occur {n}",
            "command «newchore x 3» may write",
        ),
        ("list --watch", "occur {n}", "--watch never returns"),
        ("tail -w", "occur {n}", "-w never returns"),
        (
            "list",
            "delete {n}",
            "row_action «delete {n}» runs `delete`; a tap may only log",
        ),
        ("list", "update {n} x=1", "runs `update`"),
    ] {
        let db = fresh_db();
        let err = format!(
            "{:#}",
            install(&db, &kit(command, action), &[]).unwrap_err()
        );
        assert!(err.contains(refused), "{command} / {action}: {err}");
        assert!(
            db.load_kit_meta("k").unwrap().is_none(),
            "nothing installed"
        );
    }
    // Control: the kit's own view command, a reading one, and each logging verb.
    for (command, action) in [
        ("list", "occur {n}"),
        ("tail -n 5", "switch mood {n}"),
        ("list --all", "end {n}"),
    ] {
        let db = fresh_db();
        install(&db, &kit(command, action), &[]).unwrap();
        assert_eq!(
            db.load_kit_widgets("k").unwrap().len(),
            1,
            "{command} / {action}"
        );
    }
}

/// A tap fills a placeholder from the row's `--json`, which carries only
/// the columns a kit command shows: one outside its `columns` is refused,
/// dry run too, naming both, rather than logged empty on every tap
/// (da-ia7ka).
#[test]
fn a_widget_placeholder_outside_its_commands_columns_is_refused() {
    let kit = |columns: &str| {
        format!(
            "[kit]\nname = \"k\"\n\n[[view]]\nname = \"v\"\nsql = \"SELECT 'x' AS word, 'h' AS hid\"\n\n[[command]]\nname = \"vocab\"\nview = \"v\"\ncolumns = [{columns}]\n\n[[widget]]\nname = \"w\"\ncommand = \"vocab\"\nrow_action = \"occur review of={{hid}}\"\n"
        )
    };
    let db = fresh_db();
    for extra in [&[][..], &["--dry-run"]] {
        let err = format!("{:#}", install(&db, &kit("\"word\""), extra).unwrap_err());
        assert!(
            err.contains("kit widget 'w': row_action's «{hid}» is not a column vocab shows (word)"),
            "{err}"
        );
    }
    assert!(
        db.load_kit_meta("k").unwrap().is_none(),
        "nothing installed"
    );

    install(&db, &kit("\"word\", \"hid\""), &[]).unwrap();
    assert_eq!(db.load_kit_widgets("k").unwrap().len(), 1);
}

/// A widget's command naming a kit command is that command: one that
/// expands may write, and is refused, whether the same kit declares it or
/// one installed before. A built-in's name is the built-in (da-00llj), so
/// `stats` stays the read it is (da-gh37k).
#[test]
fn a_widget_naming_a_kit_command_that_expands_is_refused() {
    let expands = "[[command]]\nname = \"mine\"\nexpands_to = \"occur y\"\n";
    let widget = |command: &str| format!("[[widget]]\nname = \"w\"\ncommand = \"{command}\"\n");
    let db = fresh_db();
    let kit = format!("[kit]\nname = \"k\"\n\n{expands}\n{}", widget("mine"));
    let err = format!("{:#}", install(&db, &kit, &[]).unwrap_err());
    assert!(err.contains("command «mine» may write"), "{err}");

    let db = fresh_db();
    install(&db, &format!("[kit]\nname = \"first\"\n\n{expands}"), &[]).unwrap();
    let kit = format!("[kit]\nname = \"k\"\n\n{}", widget("mine"));
    let err = format!("{:#}", install(&db, &kit, &[]).unwrap_err());
    assert!(err.contains("command «mine» may write"), "{err}");

    // Control: `stats` is the built-in read, beside that kit command too.
    install(
        &db,
        &format!("[kit]\nname = \"k\"\n\n{}", widget("stats")),
        &[],
    )
    .unwrap();
}

/// A kit's parameters (da-netk8): `%kit:prefix%` in an id template, an
/// alias and a view is filled in at install with `--set`'s value, else the
/// last install's, else the default, and one with neither is refused by name.
#[test]
fn a_kits_parameters_fill_its_text() {
    let kit = |default: &str| {
        format!(
            "[kit]\nname = \"tracker\"\n\n[kit.params]\nprefix = {{ {default}description = \"the id prefix\" }}\n\n\
             [[field]]\nname = \"issue\"\nverb = \"occur\"\nid_template = \"%kit:prefix%-%hid:5%\"\n\n\
             [[alias]]\nname = \"mine\"\nexpands_to = \"occur issue in=%kit:prefix%\"\n\n\
             [[view]]\nname = \"issues\"\nsql = \"SELECT '%kit:prefix%' AS prefix\"\n"
        )
    };
    let filled = |db: &Db| {
        let spec = db.load_spec("issue").unwrap().unwrap();
        let alias = db.load_aliases_by_kit("tracker").unwrap();
        let alias = alias.iter().find(|a| a.name == "mine").unwrap();
        let view = &db.load_views_by_kit("tracker").unwrap()[0];
        let values = db.load_kit_params("tracker").unwrap();
        (
            spec.id_template.unwrap(),
            alias.expands_to.clone(),
            view.sql.clone(),
            values["prefix"].clone(),
        )
    };
    let cn = (
        "cn-%hid:5%".to_string(),
        "occur issue in=cn".to_string(),
        "SELECT 'cn' AS prefix".to_string(),
        "cn".to_string(),
    );

    // `--set`, then a reinstall without it keeps the value (`--force`
    // writes every row again, from the value kept).
    let db = fresh_db();
    install(&db, &kit("default = \"da\", "), &["--set", "prefix=cn"]).unwrap();
    assert_eq!(filled(&db), cn);
    install(&db, &kit("default = \"da\", "), &["--force"]).unwrap();
    assert_eq!(filled(&db), cn, "a reinstall keeps the first value");

    // Without `--set`, the default.
    let db = fresh_db();
    install(&db, &kit("default = \"da\", "), &[]).unwrap();
    assert_eq!(filled(&db).0, "da-%hid:5%");
    assert_eq!(filled(&db).3, "da");

    // With no default, `--set` is needed; refused by name, nothing written.
    let db = fresh_db();
    for extra in [&[][..], &["--dry-run"]] {
        let err = format!("{:#}", install(&db, &kit(""), extra).unwrap_err());
        assert!(
            err.contains("parameter 'prefix'") && err.contains("--set prefix="),
            "{err}"
        );
    }
    assert!(
        db.load_spec("issue").unwrap().is_none(),
        "nothing installed"
    );
    install(&db, &kit(""), &["--set=prefix=cn"]).unwrap();
    assert_eq!(filled(&db), cn);

    // A `--set` the kit does not declare, and a placeholder naming none.
    let db = fresh_db();
    let err = format!(
        "{:#}",
        install(&db, &kit(""), &["--set", "prefix=cn", "--set", "prefx=cn"]).unwrap_err()
    );
    assert!(err.contains("no parameter 'prefx'"), "{err}");
    let typo = kit("").replace("in=%kit:prefix%", "in=%kit:prefx%");
    let err = format!(
        "{:#}",
        install(&db, &typo, &["--set", "prefix=cn"]).unwrap_err()
    );
    assert!(err.contains("«%kit:prefx%»"), "{err}");
    assert!(
        db.load_spec("issue").unwrap().is_none(),
        "nothing installed"
    );

    // A value is not read again for placeholders.
    let db = fresh_db();
    install(&db, &kit(""), &["--set", "prefix=%kit:prefix%"]).unwrap();
    assert_eq!(filled(&db).3, "%kit:prefix%");

    // What `kit install`, `kit list` and `kit show` print of them, on the
    // real binary: a list with no kit taking any has no column for them.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("k.toml");
    std::fs::write(&path, kit("")).unwrap();
    let path = path.to_string_lossy().to_string();
    let datum = |args: &[&str]| {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_datum"))
            .env("DATUM_DB", dir.path().join("data.db"))
            .env("DATUM_HOME", dir.path().join("home"))
            .env("DATUM_CONFIG_HOME", dir.path().join("config"))
            .env("NO_COLOR", "1")
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };
    let other = dir.path().join("other.toml");
    std::fs::write(
        &other,
        "[kit]\nname = \"other\"\n\n[[field]]\nname = \"tea\"\nverb = \"occur\"\n",
    )
    .unwrap();
    datum(&["kit", "install", &other.to_string_lossy()]);
    assert!(!datum(&["kit", "list"]).contains("params"));
    let installed = datum(&["kit", "install", &path, "--set", "prefix=cn"]);
    assert!(installed.contains("Parameters: prefix=cn\n"), "{installed}");
    let listed = datum(&["kit", "list"]);
    let rows: Vec<&str> = listed.lines().collect();
    assert!(rows[0].ends_with("layouts  params"), "{listed}");
    assert!(
        rows.iter()
            .any(|r| r.starts_with("tracker ") && r.ends_with("  prefix=cn")),
        "{listed}"
    );
    assert!(
        rows.iter()
            .any(|r| r.starts_with("other ") && r.ends_with('0')),
        "{listed}"
    );
    let shown = datum(&["kit", "show", "tracker"]);
    assert!(
        shown.contains("parameters (1):\n  prefix = \"cn\" — the id prefix\n"),
        "{shown}"
    );
    let again = datum(&["kit", "install", &path, "--set", "prefix=xx", "--force"]);
    assert!(
        again.contains("Parameters: prefix=xx (was cn)\n"),
        "{again}"
    );
}
