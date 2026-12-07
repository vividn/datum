//! The sync vault's store as this copy connected it (da-ogywr): its grant,
//! `{"store": "dropbox", …}`, kept in `_meta` `vault_store`, local and
//! never synced, so the device that connected keeps it alone. Its journey
//! through the chain, sealed, is a later bead's (docs/sync-vault.md §3.4).
//! Beside it, `vault_last`, what the last pull and push did, which `sync
//! status` says (da-zi3ix), and `vault_lapse`, how many pushes a folder's key
//! record has paused while its chain record never came.

use rusqlite::OptionalExtension;
use serde_json::Value;

use crate::db::Db;
use crate::error::Result;

const KEY: &str = "vault_store";
const LAST: &str = "vault_last";
const LAPSE: &str = "vault_lapse";

impl Db {
    /// The store this copy keeps, with its secret: never to be printed.
    pub fn vault_store(&self) -> Result<Option<Value>> {
        let held: Option<String> = self
            .conn
            .query_row("SELECT value FROM _meta WHERE key = ?1", [KEY], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(held.and_then(|v| serde_json::from_str(&v).ok()))
    }

    /// Keep `v` as this copy's store, in place of any before it.
    pub fn vault_store_keep(&self, v: &Value) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO _meta (key, value) VALUES (?1, ?2)",
            [KEY, &v.to_string()],
        )?;
        Ok(())
    }

    /// Forget this copy's store, and the vault pin it remembers (da-jwhg0):
    /// what the store was, if any.
    pub fn vault_store_forget(&self) -> Result<Option<Value>> {
        let held = self.vault_store()?;
        self.conn
            .execute("DELETE FROM _meta WHERE key IN (?1, 'vault_pin')", [KEY])?;
        Ok(held)
    }

    /// The JSON `_meta` holds at `key`, if any.
    pub(crate) fn meta_value(&self, key: &str) -> Result<Option<Value>> {
        Ok(self
            .meta_get(key)?
            .and_then(|v| serde_json::from_str(&v).ok()))
    }

    /// Keep `v` at `key` in `_meta`.
    pub(crate) fn meta_put(&self, key: &str, v: &Value) -> Result<()> {
        self.meta_set(key, &v.to_string())
    }

    /// Keep `v` as what the vault's last exchange did (`sync status`).
    pub fn vault_note(&self, v: &Value) -> Result<()> {
        self.meta_set(LAST, &v.to_string())
    }

    /// What the vault's last exchange did, if any ran.
    pub fn vault_noted(&self) -> Result<Option<Value>> {
        Ok(self
            .meta_get(LAST)?
            .and_then(|v| serde_json::from_str(&v).ok()))
    }

    /// One more push paused by each of `pausing`, a key record's names, and
    /// how many each has paused: any not pausing now is forgotten.
    pub fn vault_lapse(&self, pausing: &[String]) -> Result<Vec<u32>> {
        let kept: Value = (self.meta_get(LAPSE)?)
            .and_then(|v| serde_json::from_str(&v).ok())
            .unwrap_or_default();
        let counts: Vec<u32> = (pausing.iter())
            .map(|p| kept[p].as_u64().unwrap_or(0) as u32 + 1)
            .collect();
        let now: serde_json::Map<String, Value> = (pausing.iter().cloned())
            .zip(counts.iter().map(|&n| n.into()))
            .collect();
        self.meta_set(LAPSE, &Value::Object(now).to_string())?;
        Ok(counts)
    }

    fn meta_get(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM _meta WHERE key = ?1", [key], |r| {
                r.get(0)
            })
            .optional()?)
    }

    fn meta_set(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO _meta (key, value) VALUES (?1, ?2)",
            [key, value],
        )?;
        Ok(())
    }
}
