//! A backup keeps each entry's history and its deletions (da_iewtbe66):
//! restored into a fresh database, `datum history` shows the same versions,
//! and a deleted entry is there, deleted. `--current` is the live entries
//! alone, each one version, as a backup was before.

use std::path::Path;

use tempfile::TempDir;

fn run(home: &Path, db: &Path, args: &[&str]) -> String {
    let out = crate::common::datum()
        .env("DATUM_DB", db)
        .env("DATUM_HOME", home.join("home"))
        .env("DATUM_CONFIG_HOME", home.join("config"))
        .env("NO_COLOR", "1")
        .args(args)
        .output()
        .expect("spawn datum");
    assert!(
        out.status.success(),
        "`datum {}` failed: {}",
        args.join(" "),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// `history <id> --show json`, or `None` where no entry holds the id.
fn history(home: &Path, db: &Path, id: &str) -> Option<serde_json::Value> {
    let out = crate::common::datum()
        .env("DATUM_DB", db)
        .env("DATUM_HOME", home.join("home"))
        .env("DATUM_CONFIG_HOME", home.join("config"))
        .args(["history", id, "--show", "json"])
        .output()
        .expect("spawn datum");
    out.status
        .success()
        .then(|| serde_json::from_slice(&out.stdout).unwrap())
}

fn backed_up_and_restored(
    file: &str,
    flags: &[&str],
    restore: &[&str],
) -> [(Option<serde_json::Value>, Option<serde_json::Value>); 2] {
    let tmp = TempDir::new().unwrap();
    let (home, from, to) = (tmp.path(), tmp.path().join("a.db"), tmp.path().join("b.db"));
    let hid = |echo: String| {
        let v: serde_json::Value = serde_json::from_str(&echo).unwrap();
        v["docs"][0]["hid"].as_str().unwrap().to_string()
    };
    let coffee = hid(run(
        home,
        &from,
        &[
            "moment", "coffee", "-y", "-t", "9:00", "cups=1", "--show", "json",
        ],
    ));
    run(home, &from, &["update", &coffee, "cups=2"]);
    run(home, &from, &["update", &coffee, "cups=3"]);
    let tea = hid(run(
        home,
        &from,
        &["moment", "tea", "-y", "-t", "10:00", "--show", "json"],
    ));
    run(home, &from, &["delete", &tea]);

    let path = tmp.path().join(file);
    let path = path.to_str().unwrap();
    run(home, &from, &[&["backup", path][..], flags].concat());
    let said = run(
        home,
        &to,
        &[&["db", "restore", path, "--yes"][..], restore].concat(),
    );
    assert!(
        said.contains("history: ") || flags.contains(&"--current"),
        "{said}"
    );
    [&coffee, &tea].map(|id| (history(home, &from, id), history(home, &to, id)))
}

#[test]
fn a_backup_restores_every_version_and_deletion() {
    for file in ["x.tar.gz", "x.jsonl", "x.jsonl.gz"] {
        let [(coffee, coffee_back), (tea, tea_back)] = backed_up_and_restored(file, &[], &[]);
        assert_eq!(
            coffee.as_ref().unwrap().as_array().unwrap().len(),
            3,
            "{file}"
        );
        assert_eq!(coffee_back, coffee, "{file}: the same versions");
        assert!(tea.is_some(), "{file}: a deleted entry has a history");
        assert_eq!(tea_back, tea, "{file}: the deletion came back");
    }
}

#[test]
fn a_current_backup_restores_the_live_entries_alone() {
    let [(_, coffee_back), (_, tea_back)] = backed_up_and_restored("x.tar.gz", &["--current"], &[]);
    assert_eq!(
        coffee_back.unwrap().as_array().unwrap().len(),
        1,
        "one version"
    );
    assert_eq!(tea_back, None, "no deletion");
}

/// `--hard` brings the history too (da_y9kigxy2), as the default replace does.
#[test]
fn a_hard_restore_brings_every_version_and_deletion() {
    let [(coffee, coffee_back), (tea, tea_back)] =
        backed_up_and_restored("x.jsonl", &[], &["--hard"]);
    assert_eq!(coffee.as_ref().unwrap().as_array().unwrap().len(), 3);
    assert_eq!(coffee_back, coffee, "the same versions");
    assert_eq!(tea_back, tea, "the deletion came back");
}
