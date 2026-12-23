//! `datum db purge` integration tests (da-e16).
//!
//! Covers the verb's three confirmation paths: `--yes` (no prompt),
//! interactive (path match / mismatch), and non-TTY without `--yes`.

use crate::common;

use common::run_cli;
use datum_commands::args::DbPurgeArgs;
use datum_commands::commands::db::purge_with_io;
use datum_core::db::Db;
use datum_core::migrations::{read_schema_version, CURRENT_SCHEMA_VERSION};
use datum_core::test_util::{entry_builder, fresh_db};
use std::io::Cursor;

#[test]
fn db_purge_yes_wipes_data() {
    let db = fresh_db();
    entry_builder("mood")
        .verb(datum_core::entry::Verb::Switch)
        .state(serde_json::json!("happy"))
        .insert(&db);
    assert_eq!(db.count_entries().unwrap(), 1);

    run_cli(&["db", "purge", "--yes"], &db).expect("db purge --yes dispatch");
    assert_eq!(db.count_entries().unwrap(), 0);
    assert_eq!(
        read_schema_version(db.conn()).unwrap(),
        Some(CURRENT_SCHEMA_VERSION)
    );
}

#[test]
fn db_purge_short_yes_flag_wipes_data() {
    let db = fresh_db();
    entry_builder("mood")
        .verb(datum_core::entry::Verb::Switch)
        .state(serde_json::json!("blue"))
        .insert(&db);
    run_cli(&["db", "purge", "-y"], &db).expect("db purge -y dispatch");
    assert_eq!(db.count_entries().unwrap(), 0);
}

/// `db purge --yes` must recover a deliberately corrupt DB (no `_meta`,
/// half-shape `field_specs` without `kit_id`). Exercises the
/// `Db::open_unmigrated` path: the auto-migrate pipeline would error
/// before recovery code gets a chance to run, so the binary skips it for
/// this command.
#[test]
fn db_purge_yes_recovers_corrupt_db() {
    let db = Db::open_unmigrated(":memory:").unwrap();
    db.conn()
        .execute_batch(
            "CREATE TABLE field_specs (
                field      TEXT NOT NULL PRIMARY KEY,
                spec_json  TEXT NOT NULL
             );",
        )
        .unwrap();
    db.conn()
        .execute(
            "INSERT INTO field_specs (field, spec_json) VALUES (?1, ?2)",
            rusqlite::params![
                "doomed",
                r#"{"field":"doomed","verb":"occur","subfields":{}}"#,
            ],
        )
        .unwrap();

    run_cli(&["db", "purge", "--yes"], &db).expect("db purge --yes on corrupt DB");
    assert_eq!(
        read_schema_version(db.conn()).unwrap(),
        Some(CURRENT_SCHEMA_VERSION),
    );
    // The half-shape table is gone and the current shape is laid down:
    // specs are entries now (da-lc26c), so there is no `field_specs`.
    let field_specs: i64 = db
        .conn()
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE name = 'field_specs'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(field_specs, 0);
    run_cli(&["setup", "mood", "--verb", "switch"], &db).expect("a spec writes");
    assert!(db.load_spec("mood").unwrap().is_some());
}

/// Interactive: typing the database path proceeds with the purge. In-memory
/// DB's `pragma_database_list` reports an empty path, so a bare newline
/// (trims to "") matches.
#[test]
fn db_purge_interactive_path_match_proceeds() {
    let db = fresh_db();
    entry_builder("coffee")
        .state(serde_json::json!(2))
        .insert(&db);
    let mut stdin = Cursor::new(b"\n".to_vec());
    // In-memory DB → pragma path is "" → bare Enter (trims to "") matches.
    // The confirm token is supplied by `purge`'s wiring; tests pass it
    // directly via `purge_with_io` (da-5df1 added the parameter).
    purge_with_io(DbPurgeArgs::default(), &db, &mut stdin, true, "")
        .expect("matching path should proceed");
    assert_eq!(db.count_entries().unwrap(), 0);
}

#[test]
fn db_purge_interactive_path_mismatch_aborts() {
    let db = fresh_db();
    entry_builder("coffee")
        .state(serde_json::json!(2))
        .insert(&db);
    let mut stdin = Cursor::new(b"not-the-path\n".to_vec());
    let err = purge_with_io(DbPurgeArgs::default(), &db, &mut stdin, true, "")
        .expect_err("mismatched path must abort");
    assert!(
        err.to_string().to_lowercase().contains("did not match"),
        "expected 'did not match' message, got: {err}"
    );
    // Data must be intact — abort happens before the schema rebuild.
    assert_eq!(db.count_entries().unwrap(), 1);
}

#[test]
fn db_purge_non_tty_without_yes_aborts() {
    let db = fresh_db();
    entry_builder("coffee")
        .state(serde_json::json!(2))
        .insert(&db);
    let mut stdin = Cursor::new(Vec::<u8>::new());
    let err = purge_with_io(DbPurgeArgs::default(), &db, &mut stdin, false, "")
        .expect_err("non-tty without --yes must abort");
    assert!(
        err.is::<datum_commands::commands::question::Unanswered>(),
        "{err:?}"
    );
    assert_eq!(db.count_entries().unwrap(), 1);
}

/// The confirmation names what to type (da-3mc2r): a database named by its
/// path, that path, where it said «Type the database path» and no more.
#[cfg(unix)]
#[test]
fn a_path_resolved_purge_shows_the_path_it_asks_for() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("t.db");
    purged_by_typing(&dir, Some(&path), &path.display().to_string());
}

/// The default database, no `--db` and no `DATUM_DB`, is the one `--db
/// datum` names, and is confirmed by that name (da-3mc2r).
#[cfg(unix)]
#[test]
fn the_default_database_is_confirmed_by_its_name() {
    let dir = tempfile::tempdir().unwrap();
    purged_by_typing(&dir, None, "datum");
}

/// `db purge` on a terminal shows `token` to type, and typing it purges.
#[cfg(unix)]
fn purged_by_typing(dir: &tempfile::TempDir, db: Option<&std::path::Path>, token: &str) {
    use std::io::{Read, Write};
    use std::process::Stdio;

    let datum = |args: &[&str]| {
        let mut cmd = crate::common::datum();
        cmd.args(args)
            .env("DATUM_HOME", dir.path())
            .env("DATUM_CONFIG_HOME", dir.path())
            .env_remove("DATUM_DB")
            .env_remove("DATUM_NO_DEFAULT_ANSWER")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(db) = db {
            cmd.env("DATUM_DB", db);
        }
        cmd
    };
    assert!(datum(&["occur", "coffee"]).status().unwrap().success());

    let (mut master, slave) = crate::ambiguous_time::pty();
    let mut child = datum(&["db", "purge"]).stdin(slave).spawn().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let (mut heard, mut buf) = (String::new(), [0u8; 256]);
    while !heard.contains("to confirm") {
        let n = stderr.read(&mut buf).unwrap();
        assert!(n > 0, "never asked: {heard}");
        heard.push_str(&String::from_utf8_lossy(&buf[..n]));
    }
    master.write_all(format!("{token}\n").as_bytes()).unwrap();
    assert!(child.wait().unwrap().success(), "{heard}");
    assert!(
        heard.contains(&format!("Type '{token}' to confirm db purge:")),
        "{heard}"
    );
    let file = db.map_or_else(|| dir.path().join("datum.db"), |p| p.to_path_buf());
    let count: i64 = rusqlite::Connection::open(file)
        .unwrap()
        .query_row("SELECT COUNT(*) FROM entries", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 0, "typing what was shown purged it");
}

/// `datum db setup` is gone (da-a4ptr): `db migrate` applies what is
/// pending, so «setup» means the field command alone.
#[test]
fn db_setup_is_an_unknown_subcommand() {
    let db = fresh_db();
    entry_builder("coffee")
        .state(serde_json::json!(1))
        .insert(&db);
    let err = run_cli(&["db", "setup"], &db).expect_err("db setup is gone");
    let msg = err.to_string();
    assert!(
        msg.contains("unknown db subcommand: 'setup'"),
        "expected unknown-subcommand error, got: {msg}"
    );
    // Data is intact — the rejection happens at parse time.
    assert_eq!(db.count_entries().unwrap(), 1);
}

// ─── da-5df1: purge accepts the bare name when DB was name-resolved ─────────

/// When the user invokes with `--db <name>`, the confirmation prompt
/// accepts the bare name (no full path required). The wiring threads
/// the resolved-by-name token through `purge_with_io`'s `confirm`
/// parameter; here we drive that directly with `confirm = "vremya"`.
#[test]
fn db_purge_accepts_bare_name_confirmation_when_name_resolved() {
    let db = fresh_db();
    entry_builder("coffee")
        .state(serde_json::json!(2))
        .insert(&db);
    let mut stdin = Cursor::new(b"vremya\n".to_vec());
    purge_with_io(DbPurgeArgs::default(), &db, &mut stdin, true, "vremya")
        .expect("bare-name confirmation must proceed when it matches");
    assert_eq!(db.count_entries().unwrap(), 0);
}

/// Mismatched bare name still aborts — the prompt is "type this token";
/// anything else fails. The abort message echoes the expected token so
/// the user sees what they should have typed.
#[test]
fn db_purge_aborts_when_bare_name_mismatched() {
    let db = fresh_db();
    entry_builder("coffee")
        .state(serde_json::json!(2))
        .insert(&db);
    let mut stdin = Cursor::new(b"oops\n".to_vec());
    let err = purge_with_io(DbPurgeArgs::default(), &db, &mut stdin, true, "vremya")
        .expect_err("mismatched bare name must abort");
    let msg = err.to_string();
    assert!(
        msg.contains("vremya"),
        "abort message should echo the expected token, got: {msg}"
    );
    assert_eq!(db.count_entries().unwrap(), 1, "data must survive abort");
}

/// A purge that fails part way leaves the file as it was (da-dfmg8). One
/// corrupt page of `ops` is enough to fail it — DROP walks every page of a
/// table — and dropped one table at a time it had dropped `_meta` and
/// `entries` first, so the next open read the file as schema v7 and
/// refused it: «refusing to migrate schema v7→v59 … malformed», vividn's
/// datum.day on 2026-10-12.
#[test]
fn db_purge_that_fails_leaves_the_file_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("datum.db");
    let path = path.to_str().unwrap();
    {
        let db = Db::open(path).unwrap();
        for i in 0..200 {
            entry_builder("coffee")
                .state(serde_json::json!(i))
                .extra_data(serde_json::json!({ "note": "x".repeat(200) }))
                .insert(&db);
        }
        db.conn()
            .execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")
            .unwrap();
    }
    // A leaf of `ops`: the first child of its root, an interior page.
    let mut bytes = std::fs::read(path).unwrap();
    let page = u16::from_be_bytes([bytes[16], bytes[17]]) as usize;
    let root: usize = Db::open(path)
        .unwrap()
        .conn()
        .query_row(
            "SELECT rootpage FROM sqlite_master WHERE name = 'ops'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let at = (root - 1) * page;
    assert_eq!(bytes[at], 0x05, "ops's root is an interior page");
    let cell = u16::from_be_bytes([bytes[at + 12], bytes[at + 13]]) as usize;
    let child = (root - 1) * page + cell;
    let leaf = u32::from_be_bytes(bytes[child..child + 4].try_into().unwrap()) as usize;
    bytes[(leaf - 1) * page..(leaf - 1) * page + 8].fill(0xff);
    std::fs::write(path, bytes).unwrap();

    let db = Db::open(path).unwrap();
    let err = run_cli(&["db", "purge", "--yes"], &db).expect_err("a DROP meets the corrupt page");
    assert!(format!("{err:#}").contains("malformed"), "{err:#}");
    drop(db);

    let db = Db::open(path).expect("the file opens as it did before the purge");
    assert_eq!(
        read_schema_version(db.conn()).unwrap(),
        Some(CURRENT_SCHEMA_VERSION)
    );
    assert_eq!(db.count_entries().unwrap(), 200);
}

/// toml `db_path` names the database every command opens, a path or a name,
/// below `DATUM_DB` and `--db`, and `db info` says which layer did
/// (da_1975sr9j).
#[test]
fn toml_db_path_is_the_database_commands_open() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let toml = |body: &str| std::fs::write(dir.join("datumrc.toml"), body).unwrap();
    let run = |env_db: &str, args: &[&str]| {
        let out = crate::common::datum()
            .env("HOME", dir)
            .env("DATUM_HOME", dir.join("data"))
            .env("DATUM_CONFIG_HOME", dir)
            .env("DATUM_DB", env_db)
            .args(args)
            .output()
            .unwrap();
        let text = [out.stdout, out.stderr].concat();
        (out.status.success(), String::from_utf8(text).unwrap())
    };
    let info = |env_db: &str, args: &[&str], file: &str, source: &str| {
        let (ok, text) = run(env_db, args);
        assert!(ok, "{text}");
        assert!(text.lines().next().unwrap().ends_with(file), "{text}");
        assert!(text.contains(&format!("source:   {source}\n")), "{text}");
    };

    info("", &["db", "info"], "/data/datum.db", "default");
    // No HOME and no config directory: no toml, and still the default.
    let homeless = crate::common::datum()
        .env_remove("HOME")
        .env("DATUM_HOME", dir.join("data"))
        .args(["db", "info"])
        .output()
        .unwrap();
    assert!(homeless.status.success(), "{homeless:?}");
    toml("db_path = \"~/mine.db\"\n");
    info("", &["db", "info"], "~/mine.db", "toml");
    assert!(run("", &["moment", "coffee"]).0);
    assert!(dir.join("mine.db").exists());
    assert!(!dir.join("data/datum.db").exists());
    info("", &["db", "info"], "~/mine.db", "toml");
    info("work", &["db", "info"], "/data/work.db", "env");
    info("work", &["--db", "x", "db", "info"], "/data/x.db", "flag");

    // `~/` with no HOME is refused, never a directory named `~`.
    let homeless = crate::common::datum()
        .env_remove("HOME")
        .env("DATUM_HOME", dir.join("data"))
        .env("DATUM_CONFIG_HOME", dir)
        .current_dir(dir)
        .args(["moment", "coffee"])
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&homeless.stderr);
    assert!(
        !homeless.status.success() && said.contains("needs HOME"),
        "{said}"
    );
    assert!(!dir.join("~").exists());

    toml("db_path = \"play\"\n");
    info("", &["db", "info"], "/data/play.db", "toml");

    // One that does not parse may name a database: nothing is logged to another.
    toml("db_path = \n");
    let (ok, text) = run("", &["moment", "coffee"]);
    assert!(!ok && text.contains("Parsing config"), "{text}");
    assert!(!dir.join("data/datum.db").exists());
    // Said by a command that only locates the file, too.
    let (ok, text) = run("", &["db", "rename", "new"]);
    assert!(!ok && text.contains("Parsing config"), "{text}");
    assert!(run("work", &["moment", "coffee"]).0);
}
