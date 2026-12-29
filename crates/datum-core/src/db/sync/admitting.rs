//! A join's admission held for this clock (da_baqj2fba, da_yxjrlgek): a
//! redeemer is sent the chain's records before the first round and folds
//! them at once, but for one dated too far ahead, which applies once this
//! clock reaches it. Its chain shows it meanwhile ([`Chain::served`]), and
//! its own `describe` is kept in `_meta`
//! `sync_describe_waits`, written by the apply that admits it, so a rename as
//! the device list shows is not lost. It lives until then, or until the next
//! rename replaces it: a join whose history never comes keeps one small row.

use std::collections::BTreeSet;

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

use super::chain::{note, Chain};
use super::{clock_ahead, reconsider, relabel_conflicts, ApplySummary};
use crate::db::Db;
use crate::error::{DatumError, Result};

const KEPT: &str = "sync_describe_waits";

/// The `_meta` key naming the chain's records folded ahead ([`fold_ahead`]).
const RECORDS_AHEAD: &str = "sync_records_ahead";

/// A record the chain folds though an op before it is missing.
pub(super) const AHEAD: &str = "applied = 0 AND endpoint || '/' || seq IN
    (SELECT j.value FROM _meta m, json_each(m.value) j WHERE m.key = 'sync_records_ahead')";

/// Fold every record held into the chain, whatever it waits on but this
/// clock, past `MAX_CLOCK_AHEAD` (5 minutes) behind its writer's (da_yxjrlgek): the fold reads only the SET of records, so one before
/// its endpoint's history says who is a member before any data applies. It
/// stays `applied = 0` until that history is here, so no vector counts past
/// the gap. Kept by name, not read off the clock, and once folded folded for
/// good, though this clock is set back: a name goes only as its record
/// applies, which moves no chain. The chain.
pub(super) fn fold_ahead(conn: &Connection, now: i64, s: &mut ApplySummary) -> Result<Chain> {
    let was: Option<String> = conn
        .prepare_cached("SELECT value FROM _meta WHERE key = ?1")?
        .query_row([RECORDS_AHEAD], |r| r.get(0))
        .optional()?;
    let was: BTreeSet<String> = was.map_or(Ok(BTreeSet::new()), |w| serde_json::from_str(&w))?;
    let held: BTreeSet<String> = Chain::records(conn, "applied = 0")?
        .iter()
        .map(|op| (format!("{}/{}", op.endpoint, op.seq), op))
        .filter(|(name, op)| was.contains(name) || clock_ahead(&op.hlc, now).is_none())
        .map(|(name, _)| name)
        .collect();
    if held.is_empty() {
        conn.execute("DELETE FROM _meta WHERE key = ?1", [RECORDS_AHEAD])?;
    } else if held != was {
        conn.execute(
            "INSERT OR REPLACE INTO _meta (key, value) VALUES (?1, ?2)",
            params![RECORDS_AHEAD, json!(held).to_string()],
        )?;
    }
    let chain = Chain::load(conn)?;
    if !held.is_subset(&was) {
        reconsider(conn, &chain, s)?;
        note(conn, &chain, false)?;
        relabel_conflicts(conn)?;
    }
    Ok(chain)
}

impl Db {
    /// Whether this copy is in its chain with the history before its admission
    /// here too: not across a sync floor, where the records alone cross.
    pub fn sync_history_here(&self) -> Result<bool> {
        let me = self.sync_endpoint_id()?;
        Ok(Chain::load_settled(&self.conn)?.member(&me).is_some())
    }

    /// Whether this copy's admission is held and not yet folded.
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
