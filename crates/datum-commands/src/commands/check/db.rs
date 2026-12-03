//! The `db` checker (da-gscd8): SQLite's `PRAGMA quick_check` of the file,
//! every page, so a bad one in a table no command reads is found too
//! (da-6dv66). Nothing about the data in it: it grows with the file, so a
//! bare `datum check` runs it last, each backup step runs it first, and its
//! last result is kept in `_meta` `check_db` for `datum db info`.

use chrono::{DateTime, Utc};
use datum_core::db::Db;
use datum_core::visible::visible;
use serde::{Deserialize, Serialize};

use super::{Domain, Issue, Severity};

/// One run of [`check_db`]: when, and what SQLite said was wrong, nothing
/// where it found the file whole.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Checked {
    pub at: DateTime<Utc>,
    pub said: Vec<String>,
}

/// Runs `quick_check` and keeps its result in `_meta`, where this process
/// may write. A result not kept (a reader's, or a write the file refused) is
/// said on stderr, since `datum db info` then still shows the last one kept.
pub fn check_db(db: &Db) -> Checked {
    let checked = Checked {
        at: Utc::now(),
        said: quick_check(db),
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

/// What SQLite's `PRAGMA quick_check` says is wrong with the file: nothing
/// where it says `ok`. Its error, where it cannot finish, is one thing wrong.
fn quick_check(db: &Db) -> Vec<String> {
    let mut said = Vec::new();
    let read = (db.conn().prepare("PRAGMA quick_check")).and_then(|mut stmt| {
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

/// The checker's findings: one error naming every line SQLite said.
pub(super) fn collect_db(db: &Db) -> Vec<Issue> {
    let said = check_db(db).said;
    if said.is_empty() {
        return Vec::new();
    }
    vec![Issue {
        domain: Domain::Db,
        severity: Severity::Error,
        category: "db_malformed",
        message: format!(
            "SQLite's quick_check finds the file malformed:\n    {}",
            (said.iter().map(|l| visible(l)))
                .collect::<Vec<_>>()
                .join("\n    ")
        ),
        count: 1,
        example: None,
        entries: Vec::new(),
        rendered_block: String::new(),
    }]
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
        assert!(check_db(&reader).said.is_empty());
        assert!(last_checked(&reader).unwrap().is_none());
        drop(reader);
        let writer = Db::open(&path).unwrap();
        assert!(last_checked(&writer).unwrap().is_none());
        check_db(&writer);
        assert!(last_checked(&writer).unwrap().is_some());
    }
}
