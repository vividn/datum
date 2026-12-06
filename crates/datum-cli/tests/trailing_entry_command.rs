//! A trailing command after a word (da-rv0t0, vividn, 2026-12-02): past the
//! word's slots, `.` skipping one and `...` all; an entry command acts on the
//! last entry the word selects, and `update` reads its bare words by the
//! field's own layout: «`outside update inside 4` takes the last
//! environment:outside entry and updates it to be state=inside dur=4».

use std::path::{Path, PathBuf};
use std::process::Command;

use datum_core::db::Db;
use datum_core::entry::Entry;
use serde_json::json;

fn datum(db: &Path, args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_datum"))
        .env("DATUM_DB", db)
        .env("DATUM_HOME", db.parent().unwrap())
        .env("DATUM_CONFIG_HOME", db.parent().unwrap())
        .env("NO_COLOR", "1")
        .args(args)
        .output()
        .expect("spawn datum");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn ok(db: &Path, args: &[&str]) -> String {
    let (ok, out, err) = datum(db, args);
    assert!(ok, "datum {args:?} failed: {err}");
    out
}

fn entry(db: &Path, hid: &str) -> Entry {
    Db::open(db.to_str().unwrap())
        .unwrap()
        .get_entry_including_deleted(hid)
        .unwrap()
}

/// The hid of the entry `args` logs, read from `get` of the last entry.
fn logged(db: &Path, args: &[&str]) -> String {
    ok(db, args);
    ok(db, &["get", "_::hid"]).trim().to_string()
}

/// `environment`, a change field with the states outside and inside: outside
/// at 8:00 and 12:00, inside at 9:00 and 13:00, yesterday. Returns the hids.
fn environment(dir: &Path) -> (PathBuf, Vec<String>) {
    let db = dir.join("t.db");
    ok(
        &db,
        &[
            "setup",
            "environment",
            "--kind",
            "change",
            "--states",
            "outside,inside",
        ],
    );
    let hids = [
        ("outside", "8"),
        ("inside", "9"),
        ("outside", "12"),
        ("inside", "13"),
    ]
    .iter()
    .map(|(state, at)| logged(&db, &["environment", state, "-y", "-t", at]))
    .collect();
    (db, hids)
}

#[test]
fn a_dot_and_three_dots_skip_to_a_trailing_command() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("t.db");
    ok(&db, &["setup", "mood", "--kind", "change"]);
    ok(&db, &["mood", "happy", "-y", "-t", "9"]);
    ok(&db, &["mood", "sad", "-y", "-t", "10"]);
    let tail = ok(&db, &["tail", "mood"]);
    assert!(tail.contains("sad"), "{tail}");
    assert_eq!(ok(&db, &["mood", ".", "tail"]), tail);
    assert_eq!(ok(&db, &["mood", "...", "tail"]), tail);

    // With no skip, the state slot takes the word.
    let hid = logged(&db, &["mood", "tail", "-y", "-t", "11"]);
    assert_eq!(entry(&db, &hid).state, Some(json!("tail")));
}

#[test]
fn update_after_a_state_takes_its_last_entry_by_the_fields_layout() {
    let dir = tempfile::tempdir().unwrap();
    let (db, hids) = environment(dir.path());
    let out = ok(&db, &["outside", "update", "inside", "4"]);
    assert!(out.contains(&hids[2][..5]), "names the entry: {out}");
    let updated = entry(&db, &hids[2]);
    assert_eq!(updated.state, Some(json!("inside")));
    assert_eq!(updated.duration_seconds(), Some(4 * 60));
    // The newest environment entry, inside, and the earlier outside stand.
    for i in [0, 1, 3] {
        assert_eq!(entry(&db, &hids[i]).duration_seconds(), None, "{i}");
    }
    assert_eq!(entry(&db, &hids[0]).state, Some(json!("outside")));

    // A word past the layout's slots is refused, as a log refuses it.
    let (ok_, _, err) = datum(&db, &["update", &hids[0], "inside", "4", "9"]);
    assert!(!ok_, "a third word has no slot");
    assert!(err.contains('9'), "{err}");
    assert_eq!(entry(&db, &hids[0]).state, Some(json!("outside")));

    // A `.` skips the state's slot and leaves the state as it was.
    ok(&db, &["update", &hids[0], ".", "7"]);
    let skipped = entry(&db, &hids[0]);
    assert_eq!(skipped.state, Some(json!("outside")));
    assert_eq!(skipped.duration_seconds(), Some(7 * 60));
}

#[test]
fn entry_commands_after_a_word_take_its_last_entry() {
    let dir = tempfile::tempdir().unwrap();
    let (db, hids) = environment(dir.path());
    // `get` of the state's last entry, not the field's every entry.
    let got = ok(&db, &["outside", "get"]);
    assert!(got.contains(&hids[2][..5]), "{got}");
    for other in [&hids[0], &hids[1], &hids[3]] {
        assert!(!got.contains(&other[..5]), "{got}");
    }
    let got = ok(&db, &["environment", ".", "get"]);
    assert!(
        got.contains(&hids[3][..5]) && !got.contains(&hids[2][..5]),
        "{got}"
    );

    let why = ok(&db, &["outside", "why"]);
    assert!(why.contains(&hids[2]), "{why}");
}

#[test]
fn a_moments_word_then_del_deletes_its_last_entry_and_names_it() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("t.db");
    ok(&db, &["setup", "coffee", "--kind", "moment"]);
    let first = logged(&db, &["coffee", "-y", "-t", "7"]);
    let last = logged(&db, &["coffee", "-y", "-t", "8"]);
    let out = ok(&db, &["coffee", "del"]);
    assert!(out.contains(&last[..5]), "names it: {out}");
    assert!(entry(&db, &last).deleted_at.is_some());
    assert!(entry(&db, &first).deleted_at.is_none());
}

#[test]
fn an_on_fields_bare_word_on_update_is_its_duration() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("t.db");
    ok(&db, &["setup", "work", "--kind", "on"]);
    let hid = logged(&db, &["work", "-y", "-t", "9"]);
    ok(&db, &["update", &hid, "45"]);
    let e = entry(&db, &hid);
    assert_eq!(e.duration_seconds(), Some(45 * 60));
    assert_eq!(e.state, Some(json!(true)));
}
