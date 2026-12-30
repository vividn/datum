//! A kit reinstall says where the database's field differs from the kit's,
//! and that it kept yours (da-twvn0).
//!
//! The real binary, because what is asserted is what install PRINTS.

use tempfile::TempDir;

const KIT: &str = "[kit]\nname = \"habits\"\n\n[[field]]\nname = \"did\"\nverb = \"occur\"\nid_template = \"%at%_%habit%\"\n";

fn ok(dir: &TempDir, args: &[&str]) -> String {
    let out = crate::common::datum()
        .env("DATUM_DB", dir.path().join("k.db"))
        .env("DATUM_HOME", dir.path())
        .env("DATUM_CONFIG_HOME", dir.path().join("config"))
        .env("NO_COLOR", "1")
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "{args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap()
}

fn install(dir: &TempDir, kit: &str) -> String {
    let path = dir.path().join("kit.toml");
    std::fs::write(&path, kit).unwrap();
    ok(dir, &["kit", "install", &path.to_string_lossy()])
}

#[test]
fn a_reinstall_names_what_setup_changed_and_nothing_else() {
    let dir = TempDir::new().unwrap();
    install(&dir, KIT);
    let same = install(&dir, KIT);
    assert!(same.contains("  - did\n"), "{same}");
    assert!(!same.contains("differs"), "nothing edited: {same}");

    ok(
        &dir,
        &["setup", "did", "--id-template", "%at%_%habit%_edited"],
    );
    let edited = install(&dir, KIT);
    assert!(
        edited.contains(
            "  - did: your id_template differs from the kit's \
             (yours: \"%at%_%habit%_edited\", kit's: \"%at%_%habit%\"); \
             kept yours, --force takes the kit's\n"
        ),
        "{edited}"
    );
    assert_eq!(edited.matches("differs").count(), 1, "{edited}");
}

/// A changed state list is one difference: the words it gives are read from
/// it, never stored (da-oklbf), and are no second line.
#[test]
fn a_changed_state_list_is_one_difference() {
    let kit = "[kit]\nname = \"k\"\n\n[[field]]\nname = \"mood\"\nverb = \"switch\"\nstates.a = {}\nstates.b = {}\n";
    let dir = TempDir::new().unwrap();
    install(&dir, kit);
    ok(&dir, &["setup", "mood", "--states", "a,b,c"]);
    let edited = install(&dir, kit);
    assert!(
        edited.contains("  - mood: your allowed_states differs from the kit's (yours: [\"a\",\"b\",\"c\"], kit's: [\"a\",\"b\"])"),
        "{edited}"
    );
    assert_eq!(edited.matches("differs").count(), 1, "{edited}");
}

/// A skipped view, command or alias says so too where it differs from the
/// kit's, naming the keys, and nothing where it does not (da_w1gmow9v).
#[test]
fn a_skipped_view_command_or_alias_says_where_it_differs() {
    let kit = |columns: &str, to: &str| {
        format!(
            "[kit]\nname = \"clocks\"\n\n\
             [[view]]\nname = \"clocks_v\"\nsql = \"SELECT 1 AS entries\"\n\n\
             [[command]]\nname = \"clocks\"\nview = \"clocks_v\"\ncolumns = [\"{columns}\"]\n\n\
             [[alias]]\nname = \"cl\"\nexpands_to = \"{to}\"\n"
        )
    };
    let dir = TempDir::new().unwrap();
    install(&dir, &kit("entries", "moment clock"));
    let same = install(&dir, &kit("entries", "moment clock"));
    for name in ["clocks_v", "clocks", "cl"] {
        assert!(same.contains(&format!("  - {name}\n")), "{same}");
    }
    assert!(!same.contains("differs"), "nothing edited: {same}");

    let edited = install(&dir, &kit("n_entries", "moment clocks"));
    assert!(edited.contains("  - clocks_v\n"), "{edited}");
    for (name, key) in [("clocks", "columns"), ("cl", "expands_to")] {
        assert!(
            edited.contains(&format!(
                "  - {name}: differs from the kit's (its {key}); kept yours, --force takes the kit's\n"
            )),
            "{edited}"
        );
    }
}

/// The `[kit]` table a reinstall keeps is named where its version or
/// description differs from the file's, and nowhere else (da_w4qhyu23).
#[test]
fn a_kept_kit_table_says_where_it_differs() {
    let kit = |version: &str, description: &str| {
        KIT.replace(
            "name = \"habits\"\n",
            &format!(
                "name = \"habits\"\nversion = \"{version}\"\ndescription = \"{description}\"\n"
            ),
        )
    };
    let dir = TempDir::new().unwrap();
    for _ in 0..2 {
        let same = install(&dir, &kit("0.12", "old"));
        assert!(!same.contains("kit habits: kept"), "{same}");
    }
    for (version, description, kept) in [
        ("0.13", "old", "version 0.12 (the file's is 0.13)"),
        ("0.12", "new", "the stored description (the file's differs)"),
        (
            "0.13",
            "new",
            "version 0.12 (the file's is 0.13) and the stored description (the file's differs)",
        ),
    ] {
        let out = install(&dir, &kit(version, description));
        let line = format!("kit habits: kept {kept}; --force takes the file's\n");
        assert!(out.contains(&line), "{out}");
    }
    let path = dir.path().join("kit.toml");
    let forced = ok(
        &dir,
        &["kit", "install", &path.to_string_lossy(), "--force"],
    );
    assert!(!forced.contains("kit habits: kept"), "{forced}");
}
