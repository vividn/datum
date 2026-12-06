//! The first word's last level (da-lr0nh): the start of an entry's hid,
//! three characters or more, or a `,` list of them, is `get` on those
//! entries, or the command the next word names (`d4g,t22,abc del`). A
//! field's word wins over it, a start of two entries' hids is refused
//! naming both, and a new hid starts as no field does.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::common;
use datum_core::db::Db;
use datum_core::ids::Hid;
use datum_core::test_util::{entry_builder, fresh_db, logged_entries};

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

/// A database holding one entry a hid, on `field`, each at its own hour.
fn planted(dir: &Path, hids: &[(&str, &str)]) -> PathBuf {
    let path = dir.join("t.db");
    let db = Db::open(path.to_str().unwrap()).unwrap();
    for (i, (hid, field)) in hids.iter().enumerate() {
        let mut e = entry_builder(*field)
            .time_start_utc(format!("2024-01-01T{:02}:00:00Z", i + 1).parse().unwrap())
            .build();
        e.hid = Hid(hid.to_string());
        db.insert_entry(&e).unwrap();
    }
    path
}

/// Whether the entry `hid` is deleted.
fn deleted(db: &Path, hid: &str) -> bool {
    let db = Db::open(db.to_str().unwrap()).unwrap();
    db.get_entry_including_deleted(hid)
        .unwrap()
        .deleted_at
        .is_some()
}

#[test]
fn a_hids_start_runs_get_and_a_command_after_it_runs_that() {
    let dir = tempfile::tempdir().unwrap();
    let db = planted(
        dir.path(),
        &[("abc000000000", "coffee"), ("xyz000000000", "coffee")],
    );
    let (ok, out, err) = datum(&db, &["abc"]);
    assert!(ok, "{err}");
    assert!(out.starts_with("EXISTS abc00"), "{out}");
    assert!(!deleted(&db, "abc000000000"));

    // The echo names the entry, and undo puts it back.
    let (ok, out, err) = datum(&db, &["abc", "del"]);
    assert!(ok, "{err}");
    assert!(out.starts_with("DELETE abc00"), "{out}");
    assert!(deleted(&db, "abc000000000") && !deleted(&db, "xyz000000000"));
    assert!(datum(&db, &["undo"]).0);
    assert!(!deleted(&db, "abc000000000"));

    // A list takes each.
    let (ok, out, err) = datum(&db, &["abc,xyz", "del"]);
    assert!(ok, "{err}");
    assert!(out.contains("abc00") && out.contains("xyz00"), "{out}");
    assert!(deleted(&db, "abc000000000") && deleted(&db, "xyz000000000"));
}

#[test]
fn a_start_of_two_hids_is_refused_naming_both() {
    let dir = tempfile::tempdir().unwrap();
    let db = planted(
        dir.path(),
        &[("abc000000000", "coffee"), ("abc111111111", "tea")],
    );
    for line in [&["abc"][..], &["abc", "del"], &["abc0,abc", "del"]] {
        let (ok, out, err) = datum(&db, line);
        assert!(!ok, "{line:?}: {out}");
        assert!(
            err.contains("abc000000000 (coffee)") && err.contains("abc111111111 (tea)"),
            "{line:?}: {err}"
        );
    }
    assert!(!deleted(&db, "abc000000000") && !deleted(&db, "abc111111111"));
    // Two characters are no hid's start, and a list naming one that is no
    // entry's is refused whole.
    assert!(datum(&db, &["ab"]).2.contains("'ab' is no command"));
    let (ok, _, err) = datum(&db, &["abc0,zzz", "del"]);
    assert!(!ok && err.contains("'zzz'"), "{err}");
    assert!(!deleted(&db, "abc000000000"));
}

/// By level (vividn: «if tea is a field, then it doesn't matter if tea also
/// starts an hid»).
#[test]
fn a_fields_word_beats_a_hid_it_starts() {
    let dir = tempfile::tempdir().unwrap();
    let db = planted(dir.path(), &[("tea000000000", "coffee")]);
    assert!(datum(&db, &["setup", "tea", "--kind", "moment"]).0);
    let (ok, out, err) = datum(&db, &["tea"]);
    assert!(ok && out.starts_with("MOMENT"), "{out}{err}");
    let db = Db::open(db.to_str().unwrap()).unwrap();
    assert_eq!(logged_entries(&db, "tea").len(), 1);
    assert_eq!(logged_entries(&db, "coffee").len(), 1);
}

/// A word starting a field's name is no hid's start, so `coff del`, meant
/// for `coffee`, deletes no entry drawn before new hids kept clear of fields
/// (vremya's review): it is an unknown command, as it was.
#[test]
fn a_word_starting_a_fields_name_is_no_hid() {
    let dir = tempfile::tempdir().unwrap();
    let db = planted(
        dir.path(),
        &[("abc000000000", "coffee"), ("coff00000000", "tea")],
    );
    let (ok, out, err) = datum(&db, &["coff", "del"]);
    assert!(!ok && err.contains("'coff' is no command"), "{out}{err}");
    assert!(!deleted(&db, "coff00000000") && !deleted(&db, "abc000000000"));
    // In a list it is refused as starting a field's name, not as starting
    // no hid, though one may (da-1h170).
    let (ok, out, err) = datum(&db, &["abc,coff", "del"]);
    assert!(
        !ok && err.contains("'coff' starts a field's name"),
        "{out}{err}"
    );
    assert!(!deleted(&db, "coff00000000") && !deleted(&db, "abc000000000"));
}

/// Every field starting `0` takes a 36th of the hids a log draws: 360 logs
/// miss them all by chance one run in 25,000.
#[test]
fn a_new_hid_starts_as_no_field_does() {
    let db = fresh_db();
    let alphabet = "0123456789abcdefghijklmnopqrstuvwxyz";
    for a in alphabet.chars() {
        for b in alphabet.chars() {
            entry_builder(format!("0{a}{b}"))
                .time_start_utc("2024-01-01T08:00:00Z".parse().unwrap())
                .insert(&db);
        }
    }
    for i in 0..360 {
        let at = format!("{}:{:02}", 1 + i / 60, i % 60);
        common::run_cli(&["moment", "tea", "-y", "-t", &at], &db).unwrap();
    }
    let tea = logged_entries(&db, "tea");
    assert_eq!(tea.len(), 360);
    let clashing: Vec<_> = tea.iter().filter(|e| e.hid.0.starts_with('0')).collect();
    assert!(clashing.is_empty(), "{clashing:?}");
}
