//! A spec's symbol keys renamed (da-yc5vi): `glyph`, `state_glyphs`,
//! `glyph_by`, `glyph_scale` and `glyph_aspect` are `symbol` and the rest
//! ([`GLYPH_KEYS`]). The v72→v73 migration marks a file holding specs from
//! before (`_meta` `symbol_keys`); the open that can write then renames them
//! here.
//!
//! A spec's stored alias list dropped (da-oklbf): no spec stores
//! `derived_aliases`, the words a line's first word reads being the spec's
//! field and states, live. The v83→v84 migration marks a file holding specs
//! from before (`_meta` `derived_aliases`), and the same pass drops them. A
//! list under `no_autoalias` was the person's own words (da-cap5m): each
//! becomes the person's alias, where no alias has its name.

use std::time::Duration;

use serde_json::Value;

use super::row_mapper::row_to_entry;
use super::spec::{SPEC_DISPLACED_KEY, SPEC_FIELD};
use super::{busy, Db, WriteBatch};
use crate::entry::Entry;
use crate::error::{DatumError, Result};
use crate::field_spec::{Alias, GLYPH_KEYS};

impl Db {
    /// Each live spec holding an old key takes the new one, as an edit in
    /// place signed as an op, so every copy upgrading signs the same values
    /// and the fold reads no conflict between them. A row the save refuses
    /// keeps its old keys, which read as the new. With the lock another's,
    /// the marker stays and the next open goes on from what is left.
    pub(crate) fn rename_symbol_keys(&self) -> Result<()> {
        let marked = self
            .conn
            .prepare_cached("SELECT 1 FROM _meta WHERE key IN ('symbol_keys', 'derived_aliases')")?
            .exists([])?;
        if !marked || !self.can_write(Duration::from_millis(100))? {
            return Ok(());
        }
        let specs = self.read(|view| {
            let mut stmt = view.conn().prepare(
                "SELECT * FROM entries WHERE field = ?1 AND deleted_at IS NULL AND data IS NOT NULL",
            )?;
            let rows = stmt.query_map([SPEC_FIELD], row_to_entry)?;
            Ok::<_, DatumError>(rows.collect::<rusqlite::Result<Vec<Entry>>>()?)
        })?;
        for mut e in specs {
            let words = e.data.as_ref().map(own_words).unwrap_or_default();
            if !e.data.as_mut().is_some_and(rename) {
                continue;
            }
            for alias in words {
                if self.stored_alias(&alias.name)?.is_some() {
                    continue;
                }
                match self.save_alias(&alias) {
                    Err(err) if busy(&err) => return Ok(()),
                    _ => {}
                }
            }
            match self.save_existing_entry(&e) {
                Err(err) if busy(&err) => return Ok(()),
                _ => {}
            }
        }
        let mut done = WriteBatch::default();
        done.push(
            "DELETE FROM _meta WHERE key IN ('symbol_keys', 'derived_aliases')",
            vec![],
        );
        self.write(&done).map(drop)
    }
}

/// The person's own words in a spec's stored list: each under
/// `no_autoalias`, which a `setup` there kept as written (da-cap5m), a plain
/// name and an expansion; a list datum made is the spec's words, read live.
fn own_words(spec: &Value) -> Vec<Alias> {
    if spec.get("no_autoalias") != Some(&Value::Bool(true)) {
        return Vec::new();
    }
    let list = spec.get(DERIVED_ALIASES).and_then(Value::as_array);
    let text = |d: &Value, k: &str| d.get(k).and_then(Value::as_str).map(str::to_string);
    (list.into_iter().flatten())
        .filter_map(|d| {
            let (name, expands_to) = (text(d, "state")?, text(d, "expands_to")?);
            let plain = datum_parse::alias::is_plain_alias_name(&name) && !expands_to.is_empty();
            plain.then_some(Alias {
                name,
                expands_to,
                description: None,
            })
        })
        .collect()
}

/// The key a spec stored its alias list under, before da-oklbf.
const DERIVED_ALIASES: &str = "derived_aliases";

/// `spec` with each old key under its new name and no alias list, the spec
/// it displaced too; whether anything moved. A key both name keeps the new
/// one's value, and a state the new `state_symbols` lacks takes the old
/// map's, as [`crate::field_spec::PresentationSpec`] reads it.
fn rename(spec: &mut Value) -> bool {
    let Some(obj) = spec.as_object_mut() else {
        return false;
    };
    let mut moved = obj.get_mut(SPEC_DISPLACED_KEY).is_some_and(rename);
    moved |= obj.remove(DERIVED_ALIASES).is_some();
    for (old, new) in GLYPH_KEYS {
        let Some(v) = obj.remove(old) else { continue };
        moved = true;
        match (obj.get_mut(new), v) {
            (Some(Value::Object(kept)), Value::Object(was)) if new == "state_symbols" => {
                for (state, symbol) in was {
                    kept.entry(state).or_insert(symbol);
                }
            }
            (Some(_), _) => {}
            (None, v) => {
                obj.insert(new.into(), v);
            }
        }
    }
    moved
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::spec::new_spec_entry;
    use super::*;

    /// A spec stored with the old keys, a displaced one inside it too, takes
    /// the new names as the marked file opens, as one signed edit; a spec
    /// holding none is not written; the mark goes.
    #[test]
    fn a_marked_open_renames_the_stored_specs() {
        let db = Db::open_in_memory().unwrap();
        let old = json!({"field": "coffee", "verb": "occur", "glyph": "☕",
            "state_glyphs": {"big": "B"}, "glyph_by": {"key": "size", "map": {"s": "•"}},
            "glyph_scale": 2.0, "glyph_aspect": 0.5,
            "displaced": {"field": "coffee", "verb": "occur", "glyph": "●"}});
        db.insert_entry(&new_spec_entry("coffee", old, "d"))
            .unwrap();
        let both = json!({"field": "mate", "verb": "switch",
            "state_symbols": {"hot": "H"}, "state_glyphs": {"hot": "h", "cold": "c"}});
        db.insert_entry(&new_spec_entry("mate", both, "d")).unwrap();
        let new = json!({"field": "tea", "verb": "occur", "symbol": "○"});
        db.insert_entry(&new_spec_entry("tea", new.clone(), "d"))
            .unwrap();
        db.conn()
            .execute_batch("INSERT INTO _meta (key, value) VALUES ('symbol_keys', 'glyph')")
            .unwrap();

        db.rename_symbol_keys().unwrap();

        let coffee = db.spec_entry("coffee").unwrap().unwrap();
        assert_eq!(
            coffee.data.unwrap(),
            json!({"field": "coffee", "verb": "occur", "symbol": "☕",
                "state_symbols": {"big": "B"}, "symbol_by": {"key": "size", "map": {"s": "•"}},
                "symbol_scale": 2.0, "symbol_aspect": 0.5,
                "displaced": {"field": "coffee", "verb": "occur", "symbol": "●"}})
        );
        assert_eq!(
            db.spec_entry("mate").unwrap().unwrap().data.unwrap(),
            json!({"field": "mate", "verb": "switch", "state_symbols": {"hot": "H", "cold": "c"}})
        );
        let versions = |hid: &str| crate::history::latest_version(db.conn(), hid).unwrap();
        assert_eq!(
            versions(&coffee.hid),
            Some(2),
            "create + the rename's pre-image"
        );
        let tea = db.spec_entry("tea").unwrap().unwrap();
        assert_eq!(tea.data.unwrap(), new);
        assert_eq!(
            versions(&tea.hid),
            Some(1),
            "nothing to rename, nothing written"
        );
        let marked: i64 = db
            .conn()
            .query_row(
                "SELECT COUNT(*) FROM _meta WHERE key = 'symbol_keys'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(marked, 0);
    }

    /// da-oklbf: a file from before keeps no stored alias list. The open
    /// drops each, the displaced spec's too, as one signed edit; a list a
    /// person wrote under `no_autoalias` becomes their aliases, one an alias
    /// already names staying as it is; the mark goes.
    #[test]
    fn a_marked_open_drops_the_stored_alias_lists() {
        let db = Db::open_in_memory().unwrap();
        let made = json!({"field": "mood", "verb": "switch", "allowed_states": ["happy"],
            "derived_aliases": [{"state": "mood", "expands_to": "switch mood"},
                                {"state": "moode", "expands_to": "end mood"},
                                {"state": "happy", "expands_to": "switch mood happy"}],
            "displaced": {"field": "mood", "verb": "switch",
                "derived_aliases": [{"state": "mood", "expands_to": "switch mood"}]}});
        db.insert_entry(&new_spec_entry("mood", made, "d")).unwrap();
        let mine = json!({"field": "sleep", "verb": "start", "no_autoalias": true,
            "derived_aliases": [{"state": "zz", "expands_to": "start sleep"},
                                {"state": "wake", "expands_to": "end sleep"}]});
        db.insert_entry(&new_spec_entry("sleep", mine, "d"))
            .unwrap();
        db.save_alias(&Alias {
            name: "wake".into(),
            expands_to: "moment wake".into(),
            description: None,
        })
        .unwrap();
        db.conn()
            .execute_batch("INSERT INTO _meta (key, value) VALUES ('derived_aliases', 'stored')")
            .unwrap();

        db.rename_symbol_keys().unwrap();

        let mood = db.spec_entry("mood").unwrap().unwrap();
        assert_eq!(
            mood.data.unwrap(),
            json!({"field": "mood", "verb": "switch", "allowed_states": ["happy"],
                "displaced": {"field": "mood", "verb": "switch"}})
        );
        assert_eq!(
            crate::history::latest_version(db.conn(), &mood.hid).unwrap(),
            Some(2)
        );
        let sleep = db.spec_entry("sleep").unwrap().unwrap();
        assert!(sleep.data.unwrap().get("derived_aliases").is_none());
        let to = |name: &str| db.stored_alias(name).unwrap().map(|s| s.alias.expands_to);
        assert_eq!(to("zz").as_deref(), Some("start sleep"));
        assert_eq!(to("wake").as_deref(), Some("moment wake"));
        assert_eq!(to("moode"), None, "a made list is no one's words");
        let marked: i64 = db
            .conn()
            .query_row(
                "SELECT COUNT(*) FROM _meta WHERE key = 'derived_aliases'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(marked, 0);
    }
}
