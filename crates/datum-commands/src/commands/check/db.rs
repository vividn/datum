//! The `db` checker (da-gscd8): SQLite's `PRAGMA integrity_check` of the
//! file, every page, so a bad one in a table no command reads is found too
//! (da-6dv66), and every index against its table, which `quick_check` skips
//! (da-8gztv): a query reading through an index missing rows skips them, and
//! `--fix` rebuilds it. Nothing about the data in it: it grows with the file,
//! so a bare `datum check` runs it last. Each backup step, on a timer, runs
//! the cheaper `quick_check` first. The last result of either is kept in
//! `_meta` `check_db` for `datum db info`.

use datum_core::db::Db;
use datum_core::visible::visible;
use datum_parse::time::system_timestamp;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use super::{Domain, Issue, Severity};

/// One run of [`check_db`]: when, and what SQLite said was wrong, nothing
/// where it found the file whole.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Checked {
    #[serde(with = "datum_parse::time::rfc3339::serde_utc")]
    pub at: Timestamp,
    pub said: Vec<String>,
}

/// Runs `integrity_check` where `whole`, else `quick_check`, and keeps its
/// result in `_meta`, where this process may write. A result not kept (a
/// reader's, or a write the file refused) is said on stderr, since `datum db
/// info` then still shows the last one kept.
pub fn check_db(db: &Db, whole: bool) -> Checked {
    let pragma = if whole {
        "PRAGMA integrity_check"
    } else {
        "PRAGMA quick_check"
    };
    let checked = Checked {
        at: system_timestamp(),
        said: pragma_check(db, pragma),
    };
    let kept = match db.read_only() {
        true => Err("this process opens the database read-only".to_string()),
        false => serde_json::to_string(&checked)
            .map_err(|e| e.to_string())
            .and_then(|json| {
                let sql = "INSERT OR REPLACE INTO _meta (key, value) VALUES ('check_db', ?1)";
                (db.conn().execute(sql, [json]).map(drop)).map_err(|e| e.to_string())
            }),
    };
    if let Err(why) = kept {
        eprintln!(
            "check db: its result is not kept ({why}): `datum db info` shows the last one kept"
        );
    }
    checked
}

/// The last [`check_db`] this database kept, if any.
pub fn last_checked(db: &Db) -> anyhow::Result<Option<Checked>> {
    // One row whether the key is there or not, NULL where it is not: this
    // crate has no rusqlite of its own for `.optional()`.
    let json: Option<String> = (db.conn()).query_row(
        "SELECT (SELECT value FROM _meta WHERE key = 'check_db')",
        [],
        |r| r.get(0),
    )?;
    Ok(json.and_then(|j| serde_json::from_str(&j).ok()))
}

/// What SQLite's `pragma` says is wrong with the file: nothing where it
/// says `ok`. Its error, where it cannot finish, is one thing wrong.
fn pragma_check(db: &Db, pragma: &str) -> Vec<String> {
    let mut said = Vec::new();
    let read = (db.conn().prepare(pragma)).and_then(|mut stmt| {
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            said.push(row.get::<_, String>(0)?);
        }
        Ok(())
    });
    said.extend(read.err().map(|e| e.to_string()));
    if said == ["ok"] {
        said.clear();
    }
    said
}

/// The index a line of `integrity_check` says differs from its table, which
/// a `REINDEX` rebuilds. Its other lines naming an index (a non-unique entry,
/// a wrong root page or column count) stay `db_malformed`: a REINDEX of a
/// unique index holding duplicates fails, and the rest are no missing rows.
fn index_of(line: &str) -> Option<&str> {
    let tail = (line.strip_prefix("wrong # of entries in index ")).or_else(|| {
        line.strip_prefix("row ")?
            .split_once(" missing from index ")?
            .1
            .into()
    });
    tail.filter(|name| !name.is_empty())
}

/// The checker's findings: an error per index that differs from its table,
/// which `fix` rebuilds first, and one naming every other line SQLite said.
/// A rebuild that fails (a unique index whose table holds duplicates) is said
/// in that index's finding, and the run goes on.
pub(super) fn collect_db(db: &Db, fix: bool) -> Vec<Issue> {
    let mut said = check_db(db, true).said;
    let stale = |said: &[String]| {
        let mut names: Vec<String> = said
            .iter()
            .filter_map(|l| index_of(l))
            .map(String::from)
            .collect();
        names.sort();
        names.dedup();
        names
    };
    let mut failed = std::collections::BTreeMap::new();
    if fix && !stale(&said).is_empty() {
        for name in stale(&said) {
            let quoted = name.replace('"', "\"\"");
            match db.conn().execute_batch(&format!("REINDEX \"{quoted}\"")) {
                Ok(()) => eprintln!("check db: rebuilt index {} (REINDEX)", visible(&name)),
                Err(e) => drop(failed.insert(name, e.to_string())),
            }
        }
        said = check_db(db, true).said;
    }
    let issue = |category, message, count| Issue {
        domain: Domain::Db,
        severity: Severity::Error,
        category,
        message,
        count,
        example: None,
        entries: Vec::new(),
        rendered_block: String::new(),
    };
    let mut issues: Vec<Issue> = (stale(&said).iter())
        .map(|name| {
            let lines: Vec<&String> = said.iter().filter(|l| index_of(l) == Some(name)).collect();
            let why = failed.get(name);
            let name = visible(name);
            let remedy = match (fix, why) {
                (true, Some(e)) => format!("REINDEX {name} failed: {}", visible(e)),
                (true, None) => format!("REINDEX {name} did not repair it"),
                (false, _) => format!("`datum check db --fix` rebuilds it (REINDEX {name})"),
            };
            let message =
                format!(
                "SQLite's integrity_check finds index {name} differs from its table, so a query \
                 reading through it skips rows; {remedy}:\n    {}",
                (lines.iter().map(|l| visible(l))).collect::<Vec<_>>().join("\n    ")
            );
            issue("db_index", message, lines.len())
        })
        .collect();
    let rest: Vec<String> = (said.iter())
        .filter(|l| index_of(l).is_none())
        .map(|l| visible(l).into_owned())
        .collect();
    if !rest.is_empty() {
        let message = format!(
            "SQLite's integrity_check finds the file malformed:\n    {}",
            rest.join("\n    ")
        );
        issues.push(issue("db_malformed", message, 1));
    }
    issues
}

/// Runs `sql` with `index` out of the schema, so the index misses what it
/// changes: the plant of a `db_index` finding. Each schema change bumps
/// `schema_version`, so the connection reads the schema again.
#[cfg(test)]
pub(super) fn unindexed(db: &Db, index: &str, sql: &str) {
    let conn = db.conn();
    let bump = || {
        let v: i64 = conn
            .query_row("PRAGMA schema_version", [], |r| r.get(0))
            .unwrap();
        conn.execute_batch(&format!("PRAGMA schema_version = {}", v + 1))
            .unwrap();
    };
    let row: (i64, String, String) = (conn.query_row(
        "SELECT rootpage, tbl_name, sql FROM sqlite_schema WHERE name = ?1",
        [index],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    ))
    .unwrap();
    conn.execute_batch("PRAGMA writable_schema = ON").unwrap();
    conn.execute("DELETE FROM sqlite_schema WHERE name = ?1", [index])
        .unwrap();
    bump();
    conn.execute_batch(sql).unwrap();
    let put = "INSERT INTO sqlite_schema VALUES ('index', ?1, ?2, ?3, ?4)";
    conn.execute(put, (index, &row.1, row.0, &row.2)).unwrap();
    bump();
    conn.execute_batch("PRAGMA writable_schema = OFF").unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SQLite's read-only flag, which binds root too, unlike a file's mode:
    /// the check runs and its result is not kept.
    #[test]
    fn a_read_only_handle_keeps_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ro.db").to_string_lossy().into_owned();
        drop(Db::open(&path).unwrap());
        let reader = Db::open_read_only(&path).unwrap();
        assert!(reader.read_only());
        assert!(check_db(&reader, true).said.is_empty());
        assert!(last_checked(&reader).unwrap().is_none());
        drop(reader);
        let writer = Db::open(&path).unwrap();
        assert!(last_checked(&writer).unwrap().is_none());
        check_db(&writer, true);
        assert!(last_checked(&writer).unwrap().is_some());
    }

    /// An index missing a row passes `quick_check`, is named by `check db`,
    /// and `--fix` rebuilds it; the same file before is whole (da-8gztv).
    #[test]
    fn an_index_missing_rows_is_named_and_fix_rebuilds_it() {
        let db = Db::open_in_memory().unwrap();
        let e = datum_core::entry::Entry::new_legacy(
            "coffee",
            datum_core::entry::Verb::Point,
            None,
            None,
            Some(datum_core::time::DatumTime::now()),
            None,
            "test",
        );
        db.insert_entry(&e).unwrap();
        assert!(collect_db(&db, false).is_empty());
        let index = "entries_modify_time_ms";
        unindexed(
            &db,
            index,
            "UPDATE entries SET modify_time = '2001-01-01T00:00:00Z'",
        );
        assert!(
            check_db(&db, false).said.is_empty(),
            "quick_check sees none"
        );
        let found = collect_db(&db, false);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].category, "db_index");
        assert!(
            found[0].message.contains(&format!("REINDEX {index}")),
            "{}",
            found[0].message
        );
        assert!(collect_db(&db, true).is_empty());
        assert!(collect_db(&db, false).is_empty());
    }

    /// A unique index whose table now holds duplicates cannot be rebuilt:
    /// `--fix` says why in its finding and the run goes on (vremya's review).
    #[test]
    fn a_rebuild_that_fails_is_a_finding_not_an_error() {
        let db = Db::open_in_memory().unwrap();
        for _ in 0..2 {
            let e = datum_core::entry::Entry::new_legacy(
                "coffee",
                datum_core::entry::Verb::Point,
                None,
                None,
                Some(datum_core::time::DatumTime::now()),
                None,
                "test",
            );
            db.insert_entry(&e).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let sql = "CREATE UNIQUE INDEX once ON entries (modify_time)";
        db.conn().execute_batch(sql).unwrap();
        let dup = "UPDATE entries SET modify_time = (SELECT min(modify_time) FROM entries)";
        unindexed(&db, "once", dup);
        let found = collect_db(&db, true);
        let once: Vec<&Issue> = found
            .iter()
            .filter(|i| i.message.contains("index once"))
            .collect();
        assert_eq!(once.len(), 1, "{found:?}");
        assert!(
            once[0].message.contains("REINDEX once failed: "),
            "{}",
            once[0].message
        );
    }
}
