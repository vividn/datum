//! The sync vault's store as this copy connected it (da-ogywr): its grant,
//! `{"store": "dropbox", …}`, kept in `_meta` `vault_store`, local and
//! never synced, so the device that connected keeps it alone. Its journey
//! through the chain, sealed, is a later bead's (docs/sync-vault.md §3.4).

use rusqlite::OptionalExtension;
use serde_json::Value;

use crate::db::Db;
use crate::error::Result;

const KEY: &str = "vault_store";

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

    /// Forget this copy's store: what it was, if any.
    pub fn vault_store_forget(&self) -> Result<Option<Value>> {
        let held = self.vault_store()?;
        self.conn
            .execute("DELETE FROM _meta WHERE key = ?1", [KEY])?;
        Ok(held)
    }
}
