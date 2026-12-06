//! A first word no level resolves (da-1h170) says it is no command, field,
//! state or hid, offers the words near it, and `setup` to begin tracking it.

use std::path::Path;
use std::process::Command;

fn datum(db: &Path, args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_datum"))
        .env("DATUM_DB", db)
        .env("DATUM_HOME", db.parent().unwrap())
        .env("DATUM_CONFIG_HOME", db.parent().unwrap())
        .env("DATUM_SYNC_NO_DAEMON", "1")
        .env("NO_COLOR", "1")
        .args(args)
        .output()
        .expect("spawn datum");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn a_typo_is_offered_the_word_near_it_and_a_new_word_setup() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("t.db");
    for line in [
        &["setup", "coffee", "--kind", "moment"][..],
        &["setup", "mood", "--kind", "change", "--add-state", "happy"],
        &["alias", "set", "brew", "moment coffee"],
    ] {
        let (ok, err) = datum(&db, line);
        assert!(ok, "{line:?}: {err}");
    }
    // A field's, a state's, an alias's and a command's typo.
    for (typed, meant) in [
        ("cofee", "coffee"),
        ("hapy", "happy"),
        ("brwe", "brew"),
        ("tial", "tail"),
    ] {
        let (ok, err) = datum(&db, &[typed]);
        assert!(!ok, "{typed}");
        assert!(
            err.contains(&format!("'{typed}' is no command, field, state or hid"))
                && err.contains(&format!("Did you mean `{meant}`?"))
                && err.contains(&format!("`datum setup {typed}`")),
            "{typed}: {err}"
        );
    }
    let (ok, err) = datum(&db, &["juggling"]);
    assert!(!ok && err.contains("`datum setup juggling`"), "{err}");
    assert!(!err.contains("Did you mean"), "{err}");
}

/// A word that could be no field is offered no `setup`.
#[test]
fn a_word_no_field_can_be_named_is_offered_no_setup() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("t.db");
    let (ok, err) = datum(&db, &["a=b"]);
    assert!(!ok && err.contains("'a=b' is no command"), "{err}");
    assert!(!err.contains("setup"), "{err}");
}
