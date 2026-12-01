//! da-6dv66, da-rryi4: `datum db info` asks SQLite of the file. A page no
//! command's table holds, spoiled, is found by `PRAGMA quick_check`, named,
//! and fails the command; the same file before the damage is whole. `datum
//! check` reads no page it has no reason to, so it no longer asks.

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

#[test]
fn info_names_a_malformed_page_outside_datums_tables() {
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

    let clean = datum(&db, &["db", "info"]);
    let said = String::from_utf8_lossy(&clean.stdout);
    assert!(clean.status.success(), "clean file: {said}");
    assert!(said.contains("file:     ✓"), "{said}");

    let mut file = std::fs::OpenOptions::new().write(true).open(&db).unwrap();
    file.seek(SeekFrom::Start((root - 1) * size)).unwrap();
    file.write_all(&vec![0xff; size as usize]).unwrap();
    drop(file);

    let spoiled = datum(&db, &["db"]);
    let said = String::from_utf8_lossy(&spoiled.stdout);
    assert!(!spoiled.status.success(), "{said}");
    assert!(said.contains("file:     ✗"), "{said}");
    assert!(said.contains("malformed"), "{said}");
    assert!(said.contains(&format!("page {root}")), "{said}");
    // The lines above it still print.
    assert!(said.contains("size:"), "{said}");

    // `datum check` reads datum's tables, not every page of the file.
    for args in [&["check"][..], &["check", "integrity"]] {
        let checked = datum(&db, args);
        let said = String::from_utf8_lossy(&checked.stdout);
        assert!(checked.status.success(), "{args:?}: {said}");
        assert!(!said.contains("quick_check"), "{args:?}: {said}");
    }
}
