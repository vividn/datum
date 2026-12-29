//! The sync vault's store as this copy connected it (da-ogywr): its grant,
//! `{"store": "dropbox", …}`, kept in `_meta` `vault_store`, itself local and
//! never synced: the chain seals the person's grant to each holder, and the
//! newest there takes this one's place (`chain/vault_grant.rs`, da_7qwl86wl).
//! A grant to each
//! further vault of its chain (da_o0iyrnwl) is kept beside it, in `vault_more`,
//! named by the vault's store, never by the device: one grant a vault.
//! Beside it, `vault_last`, what the last pull and push did, which `sync
//! status` says (da-zi3ix), and `vault_hidden`, the `keys/` names a push found
//! deleted or changed (docs/sync-vault.md §2.3). `vault_described`,
//! whether this copy holds a working grant as its own `describe` last said
//! it (da_oi2rlnh0), so every member's device list shows it: written again
//! only when that changes.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::OptionalExtension;
use serde_json::{json, Value};

use crate::db::Db;
use crate::error::Result;
use crate::time::{system_timestamp, TimestampExt};

const KEY: &str = "vault_store";
const MORE: &str = "vault_more";
/// The stores this copy disconnected: it takes no grant to them from the chain.
const LEFT: &str = "vault_left";
const LAST: &str = "vault_last";
const HIDDEN: &str = "vault_hidden";

/// The most `keys/` names a connect clears in one vault: they travel in each
/// sealed grant and agent code. Of more it clears none (§2.3).
pub const CLEARS: usize = 50;
const DESCRIBED: &str = "vault_described";
/// Per folder, the schema this copy's last bundle there said it runs.
const SAID: &str = "vault_said";

/// A describe's `vault` as every member prints it: `{store, works, at}`
/// within a label's rules and nothing else, or null, its device holding no
/// grant (da_oi2rlnh0).
pub(super) fn vault_said(v: &Value) -> Value {
    let piece = |k: &str| {
        v[k].as_str()
            .map(|p| super::chain::fit(p, super::chain::MAX_LABEL))
    };
    match v.is_object() {
        true => json!({"store": piece("store"), "works": v["works"] == true, "at": piece("at")}),
        false => Value::Null,
    }
}

/// The store a grant reaches, as the chain pins it (§3.3): Dropbox's
/// account, an S3 store's endpoint, bucket and prefix, a directory's path.
pub fn vault_identity(kept: &Value) -> Value {
    let s = |k: &str| kept[k].as_str().unwrap_or_default();
    match s("store") {
        "dropbox" | "onedrive" => json!({"store": s("store"), "account_id": s("account_id")}),
        "s3" => {
            json!({"store": "s3", "endpoint": s("endpoint"), "bucket": s("bucket"), "prefix": s("prefix")})
        }
        other => json!({"store": other, "path": s("path")}),
    }
}

impl Db {
    /// The first store this copy keeps, with its secret: never to be printed.
    pub fn vault_store(&self) -> Result<Option<Value>> {
        Ok(self.vault_stores()?.into_iter().next())
    }

    fn vault_first_kept(&self) -> Result<Option<Value>> {
        let held: Option<String> = self
            .conn
            .query_row("SELECT value FROM _meta WHERE key = ?1", [KEY], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(held.and_then(|v| serde_json::from_str(&v).ok()))
    }

    /// Every grant this copy keeps, one a vault: the first kept, then the
    /// others in the order they were connected. Each as the chain has it now:
    /// the person's grant, sealed to this copy (`chain/vault_grant.rs`).
    pub fn vault_stores(&self) -> Result<Vec<Value>> {
        let more = self.meta_value(MORE)?;
        let more = more.and_then(|m| m.as_array().cloned()).unwrap_or_default();
        let kept = self.vault_first_kept()?.into_iter().chain(more).collect();
        self.vault_grants_over(kept, &self.vault_left()?)
    }

    fn vault_left(&self) -> Result<Vec<Value>> {
        let left = self.meta_value(LEFT)?;
        Ok(left.and_then(|l| l.as_array().cloned()).unwrap_or_default())
    }

    /// Whether this copy takes a grant to `store` from its chain: not once it
    /// `leaves` it, until it keeps one again.
    pub fn vault_leave(&self, store: &Value, leaves: bool) -> Result<()> {
        let was = self.vault_left()?;
        let mut left = was.clone();
        left.retain(|s| s != store);
        left.extend(leaves.then(|| store.clone()));
        match left == was {
            true => Ok(()),
            false => self.meta_put(LEFT, &left.into()),
        }
    }

    fn vault_stores_put(&self, all: &[Value]) -> Result<()> {
        match all.split_first() {
            None => {
                self.conn
                    .execute("DELETE FROM _meta WHERE key IN (?1, ?2)", [KEY, MORE])?;
            }
            Some((first, more)) => {
                self.meta_put(KEY, first)?;
                match more.is_empty() {
                    true => drop(
                        self.conn
                            .execute("DELETE FROM _meta WHERE key = ?1", [MORE])?,
                    ),
                    false => self.meta_put(MORE, &Value::from(more.to_vec()))?,
                }
            }
        }
        Ok(())
    }

    /// Keep `v` as this copy's grant to its store, in place of one kept to
    /// the same store, else beside the others: a store is one vault.
    pub fn vault_store_keep(&self, v: &Value) -> Result<()> {
        let mut all = self.vault_stores()?;
        self.vault_leave(&vault_identity(v), false)?;
        match all
            .iter()
            .position(|k| vault_identity(k) == vault_identity(v))
        {
            Some(i) => all[i] = v.clone(),
            None => all.push(v.clone()),
        }
        self.vault_stores_put(&all)
    }

    /// Forget this copy's grants, and the vault pin it remembers (da-jwhg0):
    /// the first, if any.
    pub fn vault_store_forget(&self) -> Result<Option<Value>> {
        let all = self.vault_stores()?;
        for k in &all {
            self.vault_leave(&vault_identity(k), true)?;
        }
        let held = all.into_iter().next();
        self.vault_forget_all()?;
        Ok(held)
    }

    /// Every grant, the pin remembered, and the grant said to work, gone.
    fn vault_forget_all(&self) -> Result<()> {
        self.vault_stores_put(&[])?;
        self.conn
            .execute("DELETE FROM _meta WHERE key = 'vault_pin'", [])?;
        self.vault_works(None);
        Ok(())
    }

    /// Forget the grant kept to `v`'s store alone, the next taking the
    /// first's place; the last forgets as [`Db::vault_store_forget`] does.
    pub fn vault_store_forget_one(&self, v: &Value) -> Result<()> {
        let mut all = self.vault_stores()?;
        self.vault_leave(&vault_identity(v), true)?;
        all.retain(|k| vault_identity(k) != vault_identity(v));
        match all.is_empty() {
            true => self.vault_forget_all(),
            false => self.vault_stores_put(&all),
        }
    }

    /// Whether this copy holds a working grant, as its `describe` says it:
    /// `{store, works, at}`, or null.
    pub fn vault_described(&self) -> Result<Value> {
        Ok(self.meta_value(DESCRIBED)?.unwrap_or(Value::Null))
    }

    /// Say in this copy's own `describe` that its grant works or stopped
    /// working (`Some`), or that it holds none (`None`), where that is not
    /// what it said last: a transition, never each attempt (da_oi2rlnh0). A
    /// copy in no chain, or not admitted yet, says it with its first
    /// describe. A failure is said on stderr and fails nothing.
    pub fn vault_works(&self, works: Option<bool>) {
        if let Err(e) = self.vault_say(works) {
            eprintln!("this copy's vault grant is not said to its chain yet: {e}");
        }
    }

    fn vault_say(&self, works: Option<bool>) -> Result<()> {
        let was = self.vault_described()?;
        let store = self.vault_store()?.map(|k| k["store"].clone());
        let now = match (works, store) {
            (Some(works), Some(store)) => serde_json::json!({
                "store": store, "works": works,
                "at": system_timestamp().to_rfc3339_secs(),
            }),
            _ => Value::Null,
        };
        if was["store"] == now["store"] && was["works"] == now["works"] {
            return Ok(());
        }
        self.meta_put(DESCRIBED, &now)?;
        let chain = self.sync_chain()?;
        if !chain.exists() {
            return Ok(());
        }
        let Some(me) = (chain.member(&self.sync_endpoint_id()?))
            .filter(|m| m.revoked.is_none() && m.left.is_none() && m.purged.is_none())
        else {
            return Ok(());
        };
        let label = (!me.auto).then_some(me.label.as_str());
        let kind = match cfg!(target_family = "wasm") {
            true => "web",
            false => "cli",
        };
        let kind = me.kind.as_deref().unwrap_or(kind);
        let host = me.host.as_deref().unwrap_or("datum.day");
        self.sync_describe_self(label, kind, me.user.as_deref(), host)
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

    /// The schema this copy's last bundle in `folder` said it runs, if it
    /// put one since bundles kept it.
    pub fn vault_said_schema(&self, folder: &str) -> Result<Option<u32>> {
        let said = self.meta_value(SAID)?.unwrap_or_default();
        Ok(said[folder].as_u64().map(|n| n as u32))
    }

    /// Keep `schema` as what this copy's last bundle in `folder` said.
    pub fn vault_say_schema(&self, folder: &str, schema: u32) -> Result<()> {
        let mut said =
            (self.meta_value(SAID)?).unwrap_or_else(|| Value::Object(Default::default()));
        said[folder] = schema.into();
        self.meta_put(SAID, &said)
    }

    /// The `keys/` names a push found hidden in the vault whose names key
    /// `commit` is, which a connect names in its grant: none of more than
    /// [`CLEARS`].
    pub fn vault_hidden(&self, commit: &str) -> Result<Vec<String>> {
        let mut kept: BTreeMap<String, Vec<String>> = (self.meta_get(HIDDEN)?)
            .and_then(|v| serde_json::from_str(&v).ok())
            .unwrap_or_default();
        let few = kept.remove(commit).filter(|names| names.len() <= CLEARS);
        Ok(few.unwrap_or_default())
    }

    /// Notes what a push found hidden in the `keys/` of the vault whose names
    /// key `commit` is.
    pub fn vault_hide(&self, commit: &str, names: &BTreeSet<String>) -> Result<()> {
        let mut kept: Value = (self.meta_get(HIDDEN)?)
            .and_then(|v| serde_json::from_str(&v).ok())
            .unwrap_or_else(|| json!({}));
        let names: Vec<&String> = names.iter().take(CLEARS + 1).collect();
        if names.is_empty() && kept[commit].is_null() {
            return Ok(());
        }
        kept[commit] = json!(names);
        self.meta_set(HIDDEN, &kept.to_string())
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
