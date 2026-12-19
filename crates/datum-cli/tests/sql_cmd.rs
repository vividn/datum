//! `datum sql` (da_i4hv6ky9): ad-hoc SQL through the views' read-only guards,
//! in every view format, refusing any write with the db's rows untouched.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};

use tempfile::TempDir;

use crate::common;

fn sql(db: &Path, args: &[&str], stdin: &str) -> Output {
    let mut child = common::datum()
        .arg("--db")
        .arg(db)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn ok(db: &Path, args: &[&str]) -> String {
    let out = sql(db, args, "");
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// A db holding two coffees and a mood.
fn db() -> (TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("sql.db");
    for line in [
        &["moment", "coffee", "-y", "-t", "8:00"][..],
        &["moment", "coffee", "-y", "-t", "9:00"],
        &["switch", "mood", "calm", "-y", "-t", "10:00"],
    ] {
        ok(&db, line);
    }
    (tmp, db)
}

/// Every row of `entries` and `ops`, each column as SQLite prints it.
fn rows(db: &Path) -> Vec<String> {
    let conn = rusqlite::Connection::open(db).unwrap();
    let mut all = Vec::new();
    for table in ["entries", "ops"] {
        let mut stmt = conn
            .prepare(&format!("SELECT * FROM {table} ORDER BY rowid"))
            .unwrap();
        let n = stmt.column_count();
        let mut q = stmt.query([]).unwrap();
        while let Some(row) = q.next().unwrap() {
            let cells: Vec<String> = (0..n)
                .map(|i| format!("{:?}", row.get_ref(i).unwrap()))
                .collect();
            all.push(format!("{table}: {}", cells.join("|")));
        }
    }
    all
}

const COUNT: &str =
    "SELECT field, count(*) AS n FROM entries WHERE field IN ('coffee', 'mood') GROUP BY field ORDER BY field";

#[test]
fn a_select_renders_in_each_format() {
    let (_tmp, db) = db();
    assert_eq!(
        ok(&db, &["sql", COUNT, "--format", "tsv"]),
        "field\tn\ncoffee\t2\nmood\t1\n"
    );
    assert_eq!(
        ok(&db, &["sql", COUNT, "--format", "csv"]),
        "field,n\ncoffee,2\nmood,1\n"
    );
    let json: serde_json::Value =
        serde_json::from_str(&ok(&db, &["sql", COUNT, "--format", "json"])).unwrap();
    assert_eq!(
        json,
        serde_json::json!([{"field": "coffee", "n": 2}, {"field": "mood", "n": 1}])
    );
    let pretty = ok(&db, &["sql", COUNT, "--format", "pretty"]);
    let lines: Vec<Vec<&str>> = pretty
        .lines()
        .map(|l| l.split_whitespace().collect())
        .filter(|w: &Vec<&str>| !w.is_empty())
        .collect();
    assert!(lines.contains(&vec!["coffee", "2"]), "{pretty}");
    assert!(lines.contains(&vec!["mood", "1"]), "{pretty}");
}

#[test]
fn with_select_runs_and_dash_reads_stdin() {
    let (_tmp, db) = db();
    assert_eq!(
        ok(
            &db,
            &[
                "sql",
                "WITH c AS (SELECT * FROM entries WHERE field = 'coffee') SELECT count(*) AS n FROM c",
                "-f",
                "tsv"
            ]
        ),
        "n\n2\n"
    );
    let out = sql(&db, &["sql", "-", "-f", "tsv"], COUNT);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "field\tn\ncoffee\t2\nmood\t1\n"
    );
}

#[test]
fn an_empty_query_says_so() {
    let (_tmp, db) = db();
    for (args, stdin) in [(&["sql", "-"][..], ""), (&["sql", "  "], "")] {
        let out = sql(&db, args, stdin);
        assert!(!out.status.success(), "{args:?}: ran");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains("the SQL is empty"), "{args:?}: {err}");
    }
}

#[test]
fn every_write_is_refused_and_changes_nothing() {
    let (_tmp, db) = db();
    let before = rows(&db);
    assert!(before.iter().any(|r| r.starts_with("ops: ")), "no ops");
    for write in [
        "INSERT INTO entries (hid) VALUES ('x')",
        "UPDATE entries SET state = '\"wired\"'",
        "DELETE FROM entries",
        "DROP TABLE entries",
        "PRAGMA query_only = 0; DELETE FROM entries",
        "SELECT 1; DELETE FROM entries",
        "ATTACH ':memory:' AS other",
        "WITH x AS (SELECT hid FROM entries) DELETE FROM entries WHERE hid IN x",
        "WITH x AS (SELECT 1) UPDATE ops SET rowid = rowid",
    ] {
        let out = sql(&db, &["sql", write], "");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{write}: ran");
        assert!(err.contains("refused by "), "{write}: {err}");
        assert!(err.contains("datum's own commands"), "{write}: {err}");
        assert_eq!(rows(&db), before, "{write} changed the db");
    }
}
