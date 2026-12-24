//! A pending join (da-4qpwf): the invite a copy was handed, kept until a
//! member admits it. `chain join` stores it and returns at once (vividn,
//! 2026-11-10: «It should just add the keys and be done. And then start
//! syncing once both devices are online»); `sync run`, the daemon, a bare
//! `sync` and datum.day's sync leader redeem it once a member answers.
//! One per database, the newer replacing the older, in `_meta` `sync_join`:
//! local, never synced. The handshake that records the member which admitted
//! it removes it ([`Db::sync_handshake`]), so the native and the page's
//! store both end it alike.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::error::Result;
use crate::time::{system_timestamp, TimestampExt};

/// What a pending join holds: the ticket, as handed, and what it says of
/// itself, for `sync status` to say without decoding it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PendingJoin {
    pub ticket: String,
    /// The label it joins as (`--label`), else the one assembled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    /// The inviting device's label, as the ticket names it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chain: Option<String>,
    /// When the invite expires, unix seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires: Option<u64>,
    /// The role it joins as, and a reader's or writer's fields, as the
    /// ticket says: what this copy's writes are judged by until the chain's
    /// own record of it takes over (da-8jd6s).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fields: Option<Vec<String>>,
    /// When it was stored, RFC 3339.
    #[serde(default)]
    pub since: String,
    /// A member's refusal that no retry changes (used, expired): the words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
    /// A redeem of it gave way once it had reached a member, which may have
    /// admitted it: «invite already used» then dials plainly (da-6ziyj).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gave_way: bool,
    /// The chain's devices as the account's pages list them, and its vault's
    /// store, read as a passkey signed in (da_buol0ko5): what this copy shows
    /// of the chain until a member admits it and the chain's records say.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub devices: Vec<crate::db::sync::account::Device>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vault: Option<String>,
}

/// The pending join on `conn`, if any.
pub(super) fn pending(conn: &Connection) -> Result<Option<PendingJoin>> {
    let held: Option<String> = conn
        .prepare_cached("SELECT value FROM _meta WHERE key = 'sync_join'")?
        .query_row([], |r| r.get(0))
        .optional()?;
    Ok(held.and_then(|v| serde_json::from_str(&v).ok()))
}

impl Db {
    /// The pending join, if any.
    pub fn sync_join_pending(&self) -> Result<Option<PendingJoin>> {
        pending(&self.conn)
    }

    /// Store `join` as the pending join, replacing any.
    pub fn sync_join_hold(&self, join: &PendingJoin) -> Result<()> {
        let mut join = join.clone();
        if join.since.is_empty() {
            join.since = system_timestamp().to_rfc3339();
        }
        self.conn.execute(
            "INSERT OR REPLACE INTO _meta (key, value) VALUES ('sync_join', ?1)",
            params![serde_json::to_string(&join)?],
        )?;
        Ok(())
    }

    /// Record that a member refused the pending join for good: retries end.
    pub fn sync_join_refused(&self, why: &str) -> Result<()> {
        if let Some(mut join) = self.sync_join_pending()? {
            join.refused = Some(why.into());
            self.sync_join_hold(&join)?;
        }
        Ok(())
    }

    /// Mark the pending join given way on once it had reached a member.
    pub fn sync_join_gave_way(&self) -> Result<()> {
        if let Some(mut join) = self.sync_join_pending()? {
            join.gave_way = true;
            self.sync_join_hold(&join)?;
        }
        Ok(())
    }

    /// The pending join is over: admitted, or given up.
    pub fn sync_join_clear(&self) -> Result<()> {
        self.conn
            .execute("DELETE FROM _meta WHERE key = 'sync_join'", [])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pending_join_is_held_replaced_refused_and_cleared() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(db.sync_join_pending().unwrap(), None);
        let first = PendingJoin {
            ticket: "a".into(),
            ..Default::default()
        };
        db.sync_join_hold(&first).unwrap();
        db.sync_join_hold(&PendingJoin {
            ticket: "b".into(),
            from: Some("laptop".into()),
            ..Default::default()
        })
        .unwrap();
        let held = db.sync_join_pending().unwrap().unwrap();
        assert_eq!(
            (held.ticket.as_str(), held.from.as_deref()),
            ("b", Some("laptop"))
        );
        assert!(!held.since.is_empty());
        db.sync_join_gave_way().unwrap();
        assert!(db.sync_join_pending().unwrap().unwrap().gave_way);
        db.sync_join_refused("invite used").unwrap();
        let held = db.sync_join_pending().unwrap().unwrap();
        assert_eq!(held.refused.as_deref(), Some("invite used"));
        db.sync_join_clear().unwrap();
        assert_eq!(db.sync_join_pending().unwrap(), None);
    }
}
