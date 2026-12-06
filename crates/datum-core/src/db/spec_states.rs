//! A state's word, read live (da-oklbf): a line's first word that is no
//! alias, command or field may be a state some spec lists, which changes
//! that field to it. No spec stores the word: [`Db::state_word`] reads it
//! from the specs' `allowed_states`, by name through `spec_states`
//! (`spec_states.sql`), so it costs the same however many fields there are
//! (da-ulu8f).

use rusqlite::Connection;

use crate::action::Action;
use crate::error::Result;
use crate::field_spec::Alias;

use super::spec::SPEC_DOC_SQL;
use super::{Db, WriteBatch};

/// Every listed state by the `spec` row listing it, and the triggers
/// keeping it so (`spec_states.sql`).
pub(crate) const SPEC_STATES_SQL: &str = include_str!("spec_states.sql");

/// The rows a fill writes: each listed state by its `spec` row.
const FILL: &str = "SELECT s.value, e.rowid
                      FROM entries e,
                           json_each(CASE WHEN json_valid(e.data) THEN e.data END,
                                     '$.allowed_states') s
                     WHERE e.field = 'spec' AND s.type = 'text'";

/// Lay down `spec_states` and fill it from every `spec` row, as its
/// triggers would have: for a file whose rows were written without them.
pub(crate) fn fill_spec_states(conn: &Connection) -> Result<()> {
    conn.execute_batch(SPEC_STATES_SQL)?;
    conn.execute_batch(&format!(
        "DELETE FROM spec_states; INSERT OR IGNORE INTO spec_states {FILL};"
    ))?;
    Ok(())
}

/// Where `spec_states` is not what the specs say: `(state, spec rowid)` a
/// fill writes and the table lacks, and those it holds that a fill does
/// not write.
#[derive(Debug, Default, PartialEq)]
pub struct SpecStatesDrift {
    pub missing: Vec<(String, i64)>,
    pub stale: Vec<(String, i64)>,
}

impl SpecStatesDrift {
    pub fn is_empty(&self) -> bool {
        self.missing.is_empty() && self.stale.is_empty()
    }
}

impl Db {
    /// The fields whose states take `name` as a word, the one whose spec
    /// was written first (by its row, which an edit keeps) first: the one
    /// whose state the word is.
    pub fn state_fields(&self, name: &str) -> Result<Vec<String>> {
        // CROSS JOIN: from the name to its rows, never the other way round.
        let mut stmt = self.conn.prepare_cached(&format!(
            "SELECT data FROM spec_states CROSS JOIN entries
               ON entries.rowid = spec_states.spec
             WHERE spec_states.name = ?1 AND {SPEC_DOC_SQL}
             ORDER BY spec_states.spec"
        ))?;
        let rows = stmt.query_map([name], |row| row.get::<_, String>(0))?;
        let mut fields = Vec::new();
        for json in rows {
            let spec = self.parse_spec(&json?)?;
            if spec.word(name).is_some() {
                fields.push(spec.field);
            }
        }
        Ok(fields)
    }

    /// `name` as a state's word, `change <field> <name>`, if a spec lists
    /// it: the first written's, when several do.
    pub fn state_word(&self, name: &str) -> Result<Option<Alias>> {
        let Some(field) = self.state_fields(name)?.into_iter().next() else {
            return Ok(None);
        };
        let words = [Action::Switch.word(), field.clone(), name.to_string()];
        Ok(Some(Alias {
            name: name.to_string(),
            expands_to: datum_parse::alias::shell_join(&words),
            description: Some(format!("a state of {field}")),
        }))
    }

    /// Each state word more than one field's states take, with those
    /// fields, the one it changes first: what `datum check aliases` lists.
    pub fn state_word_collisions(&self) -> Result<Vec<(String, Vec<String>)>> {
        let names: Vec<String> = self
            .conn
            .prepare(
                "SELECT name FROM spec_states GROUP BY name HAVING COUNT(*) > 1 ORDER BY name",
            )?
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut found = Vec::new();
        for name in names {
            let fields = self.state_fields(&name)?;
            if fields.len() > 1 {
                found.push((name, fields));
            }
        }
        Ok(found)
    }

    /// `spec_states` against a fill, as `datum check aliases` reads it: a
    /// migration that rebuilt `entries` and did not fill it again shows here.
    pub fn spec_states_drift(&self) -> Result<SpecStatesDrift> {
        let rows = |sql: String| -> Result<Vec<(String, i64)>> {
            Ok(self
                .conn
                .prepare(&sql)?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?)
        };
        let held = "SELECT name, spec FROM spec_states";
        Ok(SpecStatesDrift {
            missing: rows(format!("{FILL} EXCEPT {held} ORDER BY 1, 2"))?,
            stale: rows(format!("{held} EXCEPT {FILL} ORDER BY 1, 2"))?,
        })
    }

    /// Write `spec_states` again from every `spec` row: `datum check
    /// aliases --fix`.
    pub fn refill_spec_states(&self) -> Result<()> {
        let mut batch = WriteBatch::default();
        batch.push("DELETE FROM spec_states", Vec::new());
        batch.push(
            format!("INSERT OR IGNORE INTO spec_states {FILL}"),
            Vec::new(),
        );
        self.write(&batch).map(drop)
    }
}

#[cfg(test)]
mod tests {
    use crate::action::Action;
    use crate::db::Db;
    use crate::field_spec::FieldSpec;

    fn spec(field: &str, verb: Action, states: &[&str]) -> FieldSpec {
        let mut spec = FieldSpec::new(field, verb);
        spec.allowed_states =
            (!states.is_empty()).then(|| states.iter().map(|s| s.to_string()).collect());
        spec
    }

    /// A state's word is read by name from the specs as they stand,
    /// through each write a spec takes; the first spec written wins one two
    /// list, and the index the triggers keep is the one a fill writes.
    #[test]
    fn a_state_word_is_read_live_from_the_specs() {
        let db = Db::open_in_memory().unwrap();
        let owner = |name| db.state_fields(name).unwrap().first().cloned();
        let agrees = |db: &Db| assert_eq!(db.spec_states_drift().unwrap(), Default::default());
        db.save_field_spec(&spec("mood", Action::Switch, &["happy", "sad"]))
            .unwrap();
        db.save_field_spec(&spec("feel", Action::Switch, &["sad", "calm"]))
            .unwrap();
        agrees(&db);
        assert_eq!(
            db.state_word("sad").unwrap().unwrap().expands_to,
            "change mood sad"
        );
        assert_eq!(
            db.state_word_collisions().unwrap(),
            [(
                "sad".to_string(),
                vec!["mood".to_string(), "feel".to_string()]
            )]
        );
        assert_eq!(db.state_word("mood").unwrap(), None, "a field is no state");

        db.delete_field_spec("mood").unwrap();
        agrees(&db);
        assert_eq!(owner("sad").as_deref(), Some("feel"));

        // Revived in place, so written first again.
        db.save_field_spec(&spec("mood", Action::Switch, &["sad"]))
            .unwrap();
        agrees(&db);
        assert_eq!(owner("sad").as_deref(), Some("mood"));

        // A field whose words are the person's says none of its states.
        let mut quiet = spec("mood", Action::Switch, &["sad"]);
        quiet.no_autoalias = true;
        db.save_field_spec(&quiet).unwrap();
        assert_eq!(owner("sad").as_deref(), Some("feel"));

        db.save_field_spec(&spec("feel", Action::Start, &[]))
            .unwrap();
        agrees(&db);
        assert_eq!(owner("calm"), None);
        assert_eq!(db.state_word("feele").unwrap(), None, "no <field>e");
    }
}
