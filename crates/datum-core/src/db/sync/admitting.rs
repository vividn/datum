//! A join's admission held before it applies (da_baqj2fba): a redeemer is
//! sent the chain's records before the first round, and its admit applies
//! once the ops before it have arrived. Its chain shows it meanwhile
//! ([`Chain::served`]), and its own `describe` is kept in `_meta`
//! `sync_describe_waits`, written by the apply that admits it, so a rename as
//! the device list shows is not lost. It lives until then, or until the next
//! rename replaces it: a join whose history never comes keeps one small row.

use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};

use super::chain::Chain;
use crate::db::Db;
use crate::error::{DatumError, Result};

const KEPT: &str = "sync_describe_waits";

impl Db {
    /// Whether this copy's admission is held and not yet applied.
    pub fn sync_admission_waits(&self) -> Result<bool> {
        let me = self.sync_endpoint_id()?;
        Ok(Chain::load(&self.conn)?.member(&me).is_none()
            && Chain::served(&self.conn)?.member(&me).is_some())
    }

    /// Keep this copy's `describe` while its admission waits: whether it did.
    pub(super) fn sync_describe_keeps(
        &self,
        label: Option<&str>,
        kind: &str,
        user: Option<&str>,
        host: &str,
    ) -> Result<bool> {
        if !self.sync_admission_waits()? {
            return Ok(false);
        }
        let kept = json!({"label": label, "kind": kind, "user": user, "host": host});
        self.conn.execute(
            "INSERT OR REPLACE INTO _meta (key, value) VALUES (?1, ?2)",
            params![KEPT, kept.to_string()],
        )?;
        Ok(true)
    }

    /// Write the `describe` kept, once the admission has applied. A failure
    /// keeps it for the next apply, and fails no sync.
    pub(super) fn sync_describe_kept(&self) {
        if let Err(e) = self.describe_kept() {
            eprintln!("this copy's name is not written yet: {e}");
        }
    }

    fn describe_kept(&self) -> Result<()> {
        let kept: Option<String> = self
            .conn
            .query_row("SELECT value FROM _meta WHERE key = ?1", [KEPT], |r| {
                r.get(0)
            })
            .optional()?;
        let Some(kept) = kept else {
            return Ok(());
        };
        let forget = || {
            self.conn
                .execute("DELETE FROM _meta WHERE key = ?1", [KEPT])
        };
        let kept: Value = match serde_json::from_str(&kept) {
            Ok(v) => v,
            Err(e) => {
                forget()?;
                return Err(DatumError::Other(format!("{KEPT} unread, dropped: {e}")));
            }
        };
        if Chain::load(&self.conn)?
            .member(&self.sync_endpoint_id()?)
            .is_none()
        {
            return Ok(());
        }
        let s = |k: &str| kept[k].as_str();
        let (kind, host) = (s("kind").unwrap_or("cli"), s("host").unwrap_or(""));
        // Forgotten once written: a failure keeps it for the next apply.
        self.sync_describe_self(s("label"), kind, s("user"), host)?;
        forget()?;
        Ok(())
    }
}
