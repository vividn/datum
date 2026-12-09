//! da-6dv66, da-rryi4, da-gscd8: `datum check db` asks SQLite of the file. A
//! page no command's table holds, spoiled, is found by `PRAGMA integrity_check`,
//! named, and fails it; the same file before the damage is whole. A bare
//! `datum check` runs every checker, `db` last, each saying as it starts that
//! it runs, on a terminal alone. `datum db info` shows `check db`'s last
//! result and when, and runs none of its own.

use std::io::{Seek, SeekFrom, Write};
use std::path::Path;
use std::process::{Command, Output};

fn datum(db: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_datum"))
        .env("DATUM_DB", db)
        .env("DATUM_HOME", db.parent().unwrap())
        .env("DATUM_CONFIG_HOME", db.parent().unwrap())
        .env("DATUM_SYNC_NO_DAEMON", "1")
        .env("NO_COLOR", "1")
        .args(args)
        .output()
        .expect("spawn datum")
}

fn said(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn check_db_names_a_malformed_page_outside_datums_tables() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("malformed.db");
    assert!(datum(&db, &["occur", "coffee", "-y"]).status.success());

    // A table of no datum's, its root page found and checkpointed into the file.
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.execute_batch(
        "CREATE TABLE filler (x); WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 \
         FROM n WHERE i < 40) INSERT INTO filler SELECT i FROM n; \
         PRAGMA wal_checkpoint(TRUNCATE);",
    )
    .unwrap();
    let sql = "SELECT rootpage FROM sqlite_schema WHERE name = 'filler'";
    let root: u64 = conn.query_row(sql, [], |r| r.get(0)).unwrap();
    let size: u64 = conn
        .query_row("PRAGMA page_size", [], |r| r.get(0))
        .unwrap();
    drop(conn);

    // Never checked, info says so, and runs nothing of its own.
    let info = datum(&db, &["db", "info"]);
    assert!(info.status.success(), "{}", said(&info));
    assert!(
        said(&info).contains("file:     not checked yet"),
        "{}",
        said(&info)
    );

    let clean = datum(&db, &["check", "db"]);
    assert!(clean.status.success(), "clean file: {}", said(&clean));
    let info = datum(&db, &["db", "info"]);
    assert!(info.status.success(), "{}", said(&info));
    assert!(
        said(&info).contains("file:     ✓ (check db, "),
        "{}",
        said(&info)
    );

    let mut file = std::fs::OpenOptions::new().write(true).open(&db).unwrap();
    file.seek(SeekFrom::Start((root - 1) * size)).unwrap();
    file.write_all(&vec![0xff; size as usize]).unwrap();
    drop(file);

    // `check integrity` reads datum's tables, not every page of the file.
    let checked = datum(&db, &["check", "integrity"]);
    assert!(checked.status.success(), "{}", said(&checked));
    assert!(
        !said(&checked).contains("quick_check"),
        "{}",
        said(&checked)
    );
    // Until `check db` runs again, info says what it found last.
    assert!(said(&datum(&db, &["db"])).contains("file:     ✓ (check db, "));

    for args in [&["check", "db"][..], &["check"]] {
        let spoiled = datum(&db, args);
        let text = said(&spoiled);
        assert!(!spoiled.status.success(), "{args:?}: {text}");
        assert!(text.contains("malformed"), "{args:?}: {text}");
        assert!(text.contains(&format!("page {root}")), "{args:?}: {text}");
    }

    let info = datum(&db, &["db"]);
    let text = said(&info);
    assert!(!info.status.success(), "{text}");
    assert!(text.contains("file:     ✗ (check db, "), "{text}");
    assert!(text.contains("malformed"), "{text}");
    assert!(text.contains(&format!("page {root}")), "{text}");
    // The lines above it still print.
    assert!(text.contains("size:"), "{text}");
}

/// Bare, every checker runs and `db` last (vividn, 2026-12-03: «let's have
/// bare check run db too. But let's put it last»); piped, it says nothing of
/// its progress, so a script reads the report alone.
#[test]
fn bare_check_runs_every_checker_db_last_and_a_pipe_hears_no_progress() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("whole.db");
    assert!(datum(&db, &["occur", "coffee", "-y"]).status.success());
    let out = datum(&db, &["check", "--json"]);
    assert!(out.status.success(), "{}", said(&out));
    assert_eq!(String::from_utf8_lossy(&out.stderr), "");
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let ran: Vec<&str> = (report["examined"]["checkers"].as_array().unwrap().iter())
        .map(|n| n.as_str().unwrap())
        .collect();
    assert_eq!(ran.last(), Some(&"db"), "{ran:?}");
    assert!(
        ran.contains(&"entries") && ran.contains(&"integrity"),
        "{ran:?}"
    );
    let piped = datum(&db, &["check"]);
    assert_eq!(String::from_utf8_lossy(&piped.stderr), "");
    assert!(!said(&piped).contains('\x1b'), "{}", said(&piped));
    // `--all` was this bead's first shape, never released.
    assert!(!datum(&db, &["check", "--all"]).status.success());
}

/// On a terminal, each checker says it runs as it starts, on one line of
/// stderr that the next overwrites, and once done leaves a line that stays,
/// `tz .......... ok`, in run order (da_ak6algwz); the in-place line is
/// cleared before the report prints; stdout is the report alone.
#[cfg(unix)]
#[test]
fn on_a_terminal_each_checker_says_it_runs_as_it_starts() {
    use std::io::Read;
    use std::os::fd::FromRawFd;
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("whole.db");
    assert!(datum(&db, &["occur", "coffee", "-y"]).status.success());
    let (mut master, mut slave) = (0, 0);
    // SAFETY: openpty writes two fresh descriptors, each owned once below.
    let opened = unsafe {
        libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null(),
        )
    };
    assert_eq!(opened, 0, "openpty");
    let (mut master, slave) = unsafe {
        (
            std::fs::File::from_raw_fd(master),
            std::fs::File::from_raw_fd(slave),
        )
    };
    let mut command = Command::new(env!("CARGO_BIN_EXE_datum"));
    command
        .env("DATUM_DB", &db)
        .env("DATUM_HOME", dir.path())
        .env("DATUM_CONFIG_HOME", dir.path())
        .env("DATUM_SYNC_NO_DAEMON", "1")
        .env("NO_COLOR", "1")
        .args(["check"])
        .stderr(slave);
    let reader = std::thread::spawn(move || {
        let mut seen = Vec::new();
        let mut buf = [0; 4096];
        while let Ok(n) = master.read(&mut buf) {
            if n == 0 {
                break;
            }
            seen.extend_from_slice(&buf[..n]);
        }
        String::from_utf8_lossy(&seen).into_owned()
    });
    let out = command.output().unwrap();
    drop(command);
    assert!(out.status.success(), "{}", said(&out));
    assert!(
        said(&out).contains("No consistency issues"),
        "{}",
        said(&out)
    );
    assert!(!said(&out).contains("datum check:"), "{}", said(&out));
    let shown = reader.join().unwrap();
    // The in-place lines, each written over by what follows it.
    let says: Vec<&str> = (shown.split("\r\x1b[2K"))
        .filter(|s| s.starts_with("datum check:"))
        .collect();
    assert_eq!(
        says.first(),
        Some(&"datum check: reading the entries…"),
        "{shown:?}"
    );
    assert_eq!(
        says.get(1),
        Some(&"datum check: checking entries…"),
        "{shown:?}"
    );
    assert_eq!(says.last(), Some(&"datum check: checking db…"), "{shown:?}");
    // The lines that stay: one per checker the report names, in its order.
    let ran = said(&out);
    let ran = ran
        .split("(checkers: ")
        .nth(1)
        .unwrap()
        .split(')')
        .next()
        .unwrap();
    let ran: Vec<&str> = ran.split(", ").collect();
    let stayed: Vec<&str> = (shown.split("\r\x1b[2K"))
        .filter_map(|s| s.strip_suffix(" ok\r\n"))
        .collect();
    let names: Vec<&str> = stayed
        .iter()
        .map(|s| s.split(' ').next().unwrap())
        .collect();
    assert_eq!(names, ran, "{shown:?}");
    assert!(stayed.contains(&"tz .........."), "{shown:?}");
    assert!(stayed.contains(&"integrity ..."), "{shown:?}");
    // Each checker it says it runs is one that left its line.
    for say in &says[1..] {
        let name = say.strip_prefix("datum check: checking ").unwrap();
        assert!(names.contains(&name.trim_end_matches('…')), "{name}");
    }
    assert!(
        shown.split("tip:").next().unwrap().ends_with("\r\x1b[2K"),
        "cleared before the report: {shown:?}"
    );
}

/// Named, only the checkers named leave a line, and what one found is
/// counted on it.
#[cfg(unix)]
#[test]
fn on_a_terminal_a_named_checker_alone_leaves_its_line() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("whole.db");
    assert!(datum(&db, &["occur", "coffee", "-y"]).status.success());
    let shown = on_a_terminal(&db, &["check", "tz", "slugs"]);
    let stayed: Vec<&str> = (shown.split("\r\x1b[2K"))
        .filter(|s| s.ends_with(" ok\r\n"))
        .collect();
    assert_eq!(
        stayed,
        ["slugs ....... ok\r\n", "tz .......... ok\r\n"],
        "{shown:?}"
    );
}

/// What `datum args` writes to a terminal's stderr.
#[cfg(unix)]
fn on_a_terminal(db: &std::path::Path, args: &[&str]) -> String {
    use std::io::Read;
    use std::os::fd::FromRawFd;
    let (mut master, mut slave) = (0, 0);
    // SAFETY: openpty writes two fresh descriptors, each owned once below.
    let opened = unsafe {
        libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null(),
        )
    };
    assert_eq!(opened, 0, "openpty");
    let (mut master, slave) = unsafe {
        (
            std::fs::File::from_raw_fd(master),
            std::fs::File::from_raw_fd(slave),
        )
    };
    let dir = db.parent().unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_datum"));
    command
        .env("DATUM_DB", db)
        .env("DATUM_HOME", dir)
        .env("DATUM_CONFIG_HOME", dir)
        .env("DATUM_SYNC_NO_DAEMON", "1")
        .env("NO_COLOR", "1")
        .args(args)
        .stderr(slave);
    let reader = std::thread::spawn(move || {
        let mut seen = Vec::new();
        let mut buf = [0; 4096];
        while let Ok(n) = master.read(&mut buf) {
            if n == 0 {
                break;
            }
            seen.extend_from_slice(&buf[..n]);
        }
        String::from_utf8_lossy(&seen).into_owned()
    });
    let out = command.output().unwrap();
    drop(command);
    assert!(out.status.success(), "{}", said(&out));
    reader.join().unwrap()
}

/// A process that opens the database read-only runs `check db` and says its
/// result is not kept, so `db info` showing an older one is never a surprise.
#[test]
fn a_readers_check_db_is_said_and_not_kept() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let sub = dir.path().join("ro");
    std::fs::create_dir(&sub).unwrap();
    let db = sub.join("ro.db");
    assert!(datum(&db, &["occur", "coffee", "-y"]).status.success());
    // SAFETY: reads this process's effective uid.
    if unsafe { libc::geteuid() } == 0 {
        // check/db.rs's `a_read_only_handle_keeps_nothing` holds it there.
        eprintln!("skipped: run as root, which writes through a 0444 file's mode");
        return;
    }
    let mode = |p: &Path, m: u32| std::fs::set_permissions(p, std::fs::Permissions::from_mode(m));
    mode(&db, 0o444).unwrap();
    mode(&sub, 0o555).unwrap();
    let checked = datum(&db, &["check", "db"]);
    mode(&sub, 0o755).unwrap();
    mode(&db, 0o644).unwrap();
    let info = datum(&db, &["db", "info"]);
    assert!(checked.status.success(), "{checked:?}");
    let err = String::from_utf8_lossy(&checked.stderr);
    assert!(
        err.contains("not kept") && err.contains("read-only"),
        "{err}"
    );
    assert!(
        said(&info).contains("file:     not checked yet"),
        "{}",
        said(&info)
    );
}

/// da-8gztv: an index missing a row passes `quick_check`. `check db` runs
/// `integrity_check`, names the index and how to rebuild it, and after
/// `--fix` the next `check db` is clean; the file before the damage is whole.
#[test]
fn check_db_names_an_index_missing_a_row_and_fix_rebuilds_it() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("index.db");
    assert!(datum(&db, &["occur", "coffee", "-y"]).status.success());
    assert!(datum(&db, &["check", "db"]).status.success());

    // The index out of the schema while a row changes, then back in.
    let index = "entries_modify_time_ms";
    let conn = rusqlite::Connection::open(&db).unwrap();
    let sql = "SELECT rootpage, tbl_name, sql FROM sqlite_schema WHERE name = ?1";
    let row: (i64, String, String) = conn
        .query_row(sql, [index], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap();
    let bump = || {
        let v: i64 = (conn.query_row("PRAGMA schema_version", [], |r| r.get(0))).unwrap();
        (conn.execute_batch(&format!("PRAGMA schema_version = {}", v + 1))).unwrap();
    };
    conn.execute_batch("PRAGMA writable_schema = ON").unwrap();
    (conn.execute("DELETE FROM sqlite_schema WHERE name = ?1", [index])).unwrap();
    bump();
    conn.execute_batch("UPDATE entries SET modify_time = '2001-01-01T00:00:00Z'")
        .unwrap();
    let put = "INSERT INTO sqlite_schema VALUES ('index', ?1, ?2, ?3, ?4)";
    conn.execute(put, (index, &row.1, row.0, &row.2)).unwrap();
    bump();
    conn.execute_batch("PRAGMA writable_schema = OFF").unwrap();
    let integrity: String = (conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))).unwrap();
    assert!(
        integrity.contains(&format!("missing from index {index}")),
        "{integrity}"
    );
    let quick: String = (conn.query_row("PRAGMA quick_check", [], |r| r.get(0))).unwrap();
    assert_eq!(quick, "ok");
    drop(conn);

    let found = datum(&db, &["check", "db"]);
    let text = said(&found);
    assert!(!found.status.success(), "{text}");
    assert!(text.contains("db_index"), "{text}");
    assert!(text.contains(&format!("REINDEX {index}")), "{text}");

    let fixed = datum(&db, &["check", "db", "--fix"]);
    assert!(fixed.status.success(), "{}", said(&fixed));
    let again = datum(&db, &["check", "db"]);
    assert!(again.status.success(), "{}", said(&again));
    assert!(said(&datum(&db, &["db"])).contains("file:     ✓ (check db, "));
}
