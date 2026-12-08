//! A field name names the one field it starts (da-tldkb): a read always, a
//! write only where it could not create the name anyway, and in an entry's
//! place a field wins over a hid.

use std::path::Path;
use std::process::Command;

use crate::common::run_cli;
use datum_core::db::Db;
use datum_core::entry::SHORT_HID_LEN;
use datum_core::test_util::fresh_db;

/// The shortest start of `hid` of three or four characters that a log keeps
/// as a field's name, if one is. A word read as a number or a literal is not
/// kept, as in v2: `occur 0e3` logs on `0.0`, `occur inf` on `Infinity`
/// (da-34e01). Never a start of `SHORT_HID_LEN` or more, which names the
/// entry as much as the field (da-p7tgp, da_42ehhfbt).
pub(crate) fn a_field_starting(hid: &str) -> Option<&str> {
    (3..SHORT_HID_LEN)
        .map(|n| &hid[..n])
        .find(|p| kept_as_a_name(p))
}

/// Runs `log`, which logs an entry and returns its hid, until that hid has a
/// start `a_field_starting` gives: `(hid, field)`. Each run is a new random
/// hid, so a test naming a field by a hid's start does not flake.
pub(crate) fn a_hid_with_a_field_starting(mut log: impl FnMut() -> String) -> (String, String) {
    for _ in 0..50 {
        let hid = log();
        if let Some(field) = a_field_starting(&hid) {
            let field = field.to_owned();
            return (hid, field);
        }
    }
    panic!("no hid logged had a start of 3 or 4 kept as a field's name")
}

/// Does a log keep `p` as a field's name?
fn kept_as_a_name(p: &str) -> bool {
    let kept = datum_parse::input::infer_type(p).map(|v| match v {
        serde_json::Value::String(s) => s,
        v => v.to_string(),
    });
    kept.as_deref() == Some(p)
}

/// The binary's stdout and stderr, and whether it succeeded.
fn datum(db: &Path, args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_datum"))
        .env("DATUM_DB", db)
        .env("DATUM_HOME", db.parent().unwrap())
        .env("DATUM_CONFIG_HOME", db.parent().unwrap())
        .env("NO_COLOR", "1")
        .env("DATUM_EDITOR", "true")
        .args(args)
        .output()
        .expect("spawn datum");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn seeded(dir: &Path) -> std::path::PathBuf {
    let db = dir.join("t.db");
    for line in [
        &["switch", "environment", "home"][..],
        &["switch", "envoy", "sent"],
        &["occur", "coffee"],
    ] {
        assert!(datum(&db, line).0, "{line:?}");
    }
    db
}

#[test]
fn a_read_takes_the_one_field_a_prefix_starts() {
    let dir = tempfile::tempdir().unwrap();
    let db = seeded(dir.path());
    let (ok, out, err) = datum(&db, &["tail", "envi"]);
    assert!(ok, "{err}");
    assert!(
        out.contains("environment") && !out.contains("envoy"),
        "{out}"
    );
    let (ok, out, err) = datum(&db, &["states", "envi"]);
    assert!(ok && out.contains("home"), "{out}{err}");
    let (ok, out, err) = datum(&db, &["get", "envi", "state=home"]);
    assert!(ok && out.contains("environment"), "{out}{err}");
}

#[test]
fn a_prefix_starting_several_fields_is_refused_naming_them() {
    let dir = tempfile::tempdir().unwrap();
    let db = seeded(dir.path());
    let (ok, out, err) = datum(&db, &["tail", "env"]);
    assert!(!ok, "{out}");
    assert!(
        err.contains("environment, envoy"),
        "names the candidates: {err}"
    );
}

#[test]
fn an_open_db_write_to_a_new_name_creates_it() {
    let db = fresh_db();
    run_cli(&["switch", "environment", "home"], &db).unwrap();
    run_cli(&["occur", "envi"], &db).unwrap();
    assert!(db.field_has_entries("envi").unwrap());
    assert_eq!(db.entries_for_field("environment", None).unwrap().len(), 1);
}

/// The tracker's case: `issue__%hid:8%` creates nothing unless asked, and
/// its kit's alias builds the name with `-F`.
fn strict_board(ids: &[&str]) -> Db {
    let db = fresh_db();
    run_cli(
        &[
            "setup",
            "issue__%hid:8%",
            "--verb",
            "switch",
            "--auto-setup",
            "false",
        ],
        &db,
    )
    .unwrap();
    for id in ids {
        run_cli(&["switch", &format!("issue__{id}"), "open", "--setup"], &db).unwrap();
    }
    run_cli(
        &["alias", "set", "idone", "switch issue -F issue_id done"],
        &db,
    )
    .unwrap();
    db
}

#[test]
fn a_write_where_creation_is_off_takes_the_one_field_it_starts() {
    let db = strict_board(&["k7f2a9b1", "a1b2c3d4", "a1b9c3d4"]);
    let state = |db: &Db| db.state_at("issue__k7f2a9b1", chrono::Utc::now()).unwrap();
    run_cli(&["switch", "issue__k7f", "done"], &db).unwrap();
    assert_eq!(state(&db), Some(serde_json::json!("done")));
    assert!(!db.field_exists("issue__k7f").unwrap());

    // The kit's alias: the name `-F` builds is the one read.
    run_cli(&["switch", "issue__k7f2a9b1", "open"], &db).unwrap();
    run_cli(&["idone", "k7f"], &db).unwrap();
    assert_eq!(state(&db), Some(serde_json::json!("done")));
    run_cli(&["idone", "a1b2c3d4"], &db).unwrap();
    assert!(!db.field_exists("issue__k7f2a9b1__k7f2a9b1").unwrap());

    // Under the closed head, a name starting no field is created by nothing.
    let err = run_cli(&["idone", "zz"], &db).unwrap_err();
    assert!(err.to_string().contains("--setup"), "{err}");
    assert!(!db.field_exists("issue__zz").unwrap());

    let err = run_cli(&["switch", "issue__a1b", "done"], &db).unwrap_err();
    assert!(
        err.to_string().contains("issue__a1b2c3d4, issue__a1b9c3d4"),
        "{err}"
    );
    assert!(!db.field_exists("issue__a1b").unwrap());

    // `--setup` asks for the name itself.
    run_cli(&["switch", "issue__k7f", "done", "--setup"], &db).unwrap();
    assert!(db.field_exists("issue__k7f").unwrap());
}

#[test]
fn a_name_outside_a_closed_head_is_created() {
    let db = strict_board(&["k7f2a9b1"]);
    run_cli(&["occur", "iss"], &db).unwrap();
    assert!(db.field_has_entries("iss").unwrap());
    assert_eq!(
        db.entries_for_field("issue__k7f2a9b1", None).unwrap().len(),
        1
    );
    run_cli(&["switch", "issue__a1b2c3d4", "open", "--setup"], &db).unwrap();
    run_cli(&["occur", "issue"], &db).unwrap();
    assert!(db.field_has_entries("issue").unwrap());
}

#[test]
fn in_an_entrys_place_a_field_wins_over_a_hid() {
    let dir = tempfile::tempdir().unwrap();
    let db = seeded(dir.path());
    let (_, hid, _) = datum(&db, &["get", "coffee::hid"]);
    let hid = hid.trim();
    let field = format!("{}x", &hid[..3]);
    assert!(datum(&db, &["occur", &field]).0);

    // The hid's first three characters start the field and the hid.
    let (ok, out, err) = datum(&db, &["get", &hid[..3]]);
    assert!(ok, "{err}");
    assert!(out.contains(&field) && !out.contains("coffee"), "{out}");
    let (ok, out, err) = datum(&db, &["get", &format!("{}::field", &hid[..3])]);
    assert!(ok, "{err}");
    assert_eq!(out.trim(), field);

    // A field with no entry to show, a spec alone, leaves the name to the
    // hid: here the only field it starts.
    let (_, other, _) = datum(&db, &["get", &format!("{field}::hid")]);
    assert!(datum(&db, &["delete", other.trim()]).0);
    assert!(datum(&db, &["setup", &field, "--verb", "occur"]).0);
    let (ok, out, err) = datum(&db, &["get", &hid[..3]]);
    assert!(ok, "{err}");
    assert!(out.contains("coffee"), "{out}");
    let (ok, out, err) = datum(&db, &["get", &format!("{}::field", &hid[..3])]);
    assert!(ok, "{err}");
    assert_eq!(out.trim(), "coffee");

    // No field may be named as a hid.
    for line in [
        &["occur", hid][..],
        &["setup", hid, "--verb", "occur"],
        &["rename", "coffee", hid],
    ] {
        let (ok, _, err) = datum(&db, line);
        assert!(!ok, "{line:?}");
        assert!(err.contains("hid"), "{line:?}: {err}");
    }
}

/// da-zai4h: a write names an entry as `get` does. `retime tea` read the
/// field `tea`'s one entry and a row whose hid starts `tea` as two matches,
/// a flake once in 36³ rows. da-sr76g: `retime` and `delete` take the
/// field's newest entry, as `edit` and `update` do.
#[test]
fn a_write_takes_the_field_over_a_hid_it_starts() {
    let dir = tempfile::tempdir().unwrap();
    let db = seeded(dir.path());
    // coffee's one live entry, logged again until its hid has a start.
    let mut hid = datum(&db, &["get", "coffee::hid"]).1.trim().to_owned();
    let (hid, field) = a_hid_with_a_field_starting(|| {
        if a_field_starting(&hid).is_none() {
            assert!(datum(&db, &["delete", &hid]).0);
            assert!(datum(&db, &["occur", "coffee"]).0);
            hid = datum(&db, &["get", "coffee::hid"]).1.trim().to_owned();
        }
        hid.clone()
    });
    let (hid, field) = (hid.as_str(), field.as_str());
    assert!(datum(&db, &["occur", field, "-y", "-t", "9:00"]).0);

    let (ok, out, err) = datum(&db, &["retime", field, "-y", "-t", "9:30"]);
    assert!(ok, "{err}");
    assert!(out.contains(field) && !out.contains("coffee"), "{out}");

    // Two entries of the field: the newest, and nothing else.
    assert!(datum(&db, &["occur", field, "-y", "-t", "11:00"]).0);
    // (hid, at, deleted) of the field's rows, newest first.
    let rows = || -> Vec<(String, Option<String>, bool)> {
        let conn = Db::open(db.to_str().unwrap()).unwrap();
        let sql = format!(
            "SELECT hid, CAST(at AS TEXT), deleted_at IS NOT NULL FROM entries \
             WHERE field = '{field}' ORDER BY at DESC"
        );
        let mut stmt = conn.conn().prepare(&sql).unwrap();
        let got = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        got
    };
    let before = rows();
    let (newest, older) = (&before[0], &before[1]);
    let (ok, out, err) = datum(&db, &["retime", field, "-y", "-t", "11:45"]);
    assert!(ok, "{err}");
    assert!(
        out.contains(&newest.0[..5]) && !out.contains("coffee"),
        "{out}"
    );
    let after = rows();
    assert_eq!(after[0].0, newest.0);
    assert_ne!(after[0].1, newest.1, "the newest moved");
    assert_eq!(&after[1], older, "the older did not");

    let (ok, out, err) = datum(&db, &["delete", field]);
    assert!(ok, "{err}");
    assert!(out.contains(&newest.0[..5]), "{out}");
    let after = rows();
    assert!(after.iter().any(|r| r.0 == newest.0 && r.2), "{after:?}");
    assert!(after.contains(older), "{after:?}");

    // A word that is no field, hid or slug is refused, and changes nothing.
    for cmd in ["retime", "delete"] {
        let (ok, _, err) = datum(&db, &[cmd, "zzzq"]);
        assert!(!ok && err.contains("not found"), "{cmd}: {err}");
    }
    assert_eq!(rows(), after);

    // A whole hid is its entry.
    let (ok, out, err) = datum(&db, &["retime", hid, "-y", "-t", "8:00"]);
    assert!(ok, "{err}");
    assert!(out.contains("coffee"), "{out}");
}

/// da-34e01: a hid whose first three characters a log reads as a number or
/// a literal (`0e3` logs on `0.0`) gives a test the first longer start a
/// log keeps, so a test naming a field by a hid's start does not flake.
#[test]
fn a_field_starting_a_hid_is_a_name_a_log_keeps() {
    let db = fresh_db();
    for (hid, field) in [
        ("0e3m68hotnz6", "0e3m"),
        ("1e2xabcdefgh", "1e2x"),
        ("infq0aaaaaaa", "infq"),
        ("nanq0aaaaaaa", "nanq"),
        ("123abcdefghi", "123"),
        ("coffee000000", "cof"),
    ] {
        assert_eq!(a_field_starting(hid), Some(field), "{hid}");
        run_cli(&["occur", field, "-y", "-t", "9:00"], &db).unwrap();
        assert!(db.field_has_entries(field).unwrap(), "{field}");
    }
    // No start under a short hid is kept: never a longer one, which
    // names the entry too (da_42ehhfbt: 0e8279g77eob gave 0e8279g).
    for hid in ["0e8279g77eob", "1e23abcdefgh"] {
        assert_eq!(a_field_starting(hid), None, "{hid}");
    }
}

/// da-p7tgp: datum prints an entry's short hid, and a field may be named
/// one, by accident or by a writer who saw it by sync, and who may choose a
/// hid of their own. A write naming it takes neither: it is refused naming
/// what it starts, and `get` shows both.
#[test]
fn a_field_named_a_short_hid_is_refused_naming_both() {
    let dir = tempfile::tempdir().unwrap();
    let db = seeded(dir.path());
    // (hid, live) of every row, by hid.
    let rows = || -> Vec<(String, bool)> {
        let conn = Db::open(db.to_str().unwrap()).unwrap();
        let mut stmt = conn
            .conn()
            .prepare("SELECT hid, deleted_at IS NULL FROM entries ORDER BY hid")
            .unwrap();
        let got = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        got
    };
    let refused = |line: &[&str], naming: &[&str]| {
        let before = rows();
        let (ok, out, err) = datum(&db, line);
        assert!(!ok, "{line:?}: {out}");
        assert!(naming.iter().all(|n| err.contains(n)), "{line:?}: {err}");
        assert_eq!(rows(), before, "{line:?}");
    };
    // Three tea entries whose short hids, and eight characters, a log keeps
    // as a name.
    let mut hids = Vec::new();
    for minute in 10..60 {
        let (ok, out, err) = datum(&db, &["occur", "tea", "-y", "-t", &format!("9:{minute}")]);
        assert!(ok, "{err}");
        let (_, hid, _) = datum(&db, &["get", "tea:_::hid"]);
        let hid = hid.trim().to_string();
        assert!(out.contains(&hid[..SHORT_HID_LEN]), "{out}");
        if kept_as_a_name(&hid[..SHORT_HID_LEN]) && kept_as_a_name(&hid[..8]) {
            hids.push(hid);
        }
        if hids.len() == 3 {
            break;
        }
    }
    let [hid, other, third] = &hids[..] else {
        panic!("{hids:?}")
    };
    let short = &hid[..SHORT_HID_LEN];
    assert!(datum(&db, &["occur", short, "-y", "-t", "8:00"]).0);
    let field = format!("field '{short}'");

    for line in [
        &["delete", short][..],
        &["retime", short, "-y", "-t", "7:00"],
        &["edit", short],
        &["revert", short],
        &["get", &format!("{short}::field")],
    ] {
        refused(line, &[hid, &field]);
    }
    let (ok, out, err) = datum(&db, &["get", short]);
    assert!(ok, "{err}");
    assert!(out.contains(short) && out.contains("tea"), "{out}");

    // A hid chosen to share the five characters, as another copy may make
    // one, is refused too, with the first.
    let chosen = format!("{short}zzzzzzz");
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.execute(
        "INSERT INTO entries (hid, slug, content_hash, field, state, verb, at,
                              create_time, modify_time, client_id)
         VALUES (?1, 'tea:chosen', 'h', 'tea', 'true', 'point', '2024-01-01T00:00:00Z',
                 '2024-01-01T00:00:00Z', '2024-01-01T00:00:00Z', 'dev')",
        [&chosen],
    )
    .unwrap();
    drop(conn);
    refused(&["delete", short], &["2 entries", &field]);
    let (ok, out, err) = datum(&db, &["get", short]);
    assert!(ok, "{err}");
    assert!(
        out.contains(&chosen[..SHORT_HID_LEN]) && out.contains("tea:chosen"),
        "{out}"
    );

    // So is a longer start of a hid.
    let longer = &other[..8];
    assert!(datum(&db, &["occur", longer, "-y", "-t", "8:00"]).0);
    refused(&["delete", longer], &[other, &format!("field '{longer}'")]);

    // And a deleted entry's.
    for gone in [hid, &chosen] {
        assert!(datum(&db, &["delete", gone]).0, "{gone}");
    }
    refused(&["edit", short], &["2 entries", &field]);
    refused(&["revert", short], &["2 entries", &field]);
    // A field whose every row is deleted is still named, and still refused.
    let (_, own, _) = datum(&db, &["get", &format!("{short}:_::hid")]);
    assert!(datum(&db, &["delete", own.trim()]).0);
    refused(&["revert", short], &["2 entries", &field]);

    // A short hid no field is named takes its entry.
    let (ok, out, err) = datum(&db, &["delete", &third[..SHORT_HID_LEN]]);
    assert!(ok, "{err}");
    assert!(out.contains("tea"), "{out}");
    assert!(rows().contains(&(third.clone(), false)));

    // A field's name that starts no hid takes the field's newest entry.
    let (ok, out, err) = datum(&db, &["delete", "envoy"]);
    assert!(ok, "{err}");
    assert!(out.contains("envoy"), "{out}");
}
