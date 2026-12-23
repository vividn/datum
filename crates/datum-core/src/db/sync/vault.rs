//! The sync vault's store as this copy connected it (da-ogywr): its grant,
//! `{"store": "dropbox", …}`, kept in `_meta` `vault_store`, local and
//! never synced, so the device that connected keeps it alone. A grant to each
//! further vault of its chain (da_o0iyrnwl) is kept beside it, in `vault_more`,
//! named by the vault's store, never by the device: one grant a vault. Its journey
//! through the chain, sealed, is a later bead's (docs/sync-vault.md §3.4).
//! Beside it, `vault_last`, what the last pull and push did, which `sync
//! status` says (da-zi3ix), and `vault_lapse`, how many pushes a folder's key
//! record has paused while its chain record never came. `vault_described`,
//! whether this copy holds a working grant as its own `describe` last said
//! it (da_oi2rlnh0), so every member's device list shows it: written again
//! only when that changes. And `vault_agents`, each agent code's own grant
//! by its device key, kept by the copy that made the code so its expel ends
//! it (docs/sync-vault.md §4.3 step 2), until grants travel through the chain.

use rusqlite::OptionalExtension;
use serde_json::{json, Value};

use crate::db::Db;
use crate::error::Result;
use crate::time::system_now;

const KEY: &str = "vault_store";
const MORE: &str = "vault_more";
const LAST: &str = "vault_last";
const LAPSE: &str = "vault_lapse";
const AGENTS: &str = "vault_agents";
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
        let held: Option<String> = self
            .conn
            .query_row("SELECT value FROM _meta WHERE key = ?1", [KEY], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(held.and_then(|v| serde_json::from_str(&v).ok()))
    }

    /// Every grant this copy keeps, one a vault: the first kept, then the
    /// others in the order they were connected.
    pub fn vault_stores(&self) -> Result<Vec<Value>> {
        let more = self.meta_value(MORE)?;
        let more = more.and_then(|m| m.as_array().cloned()).unwrap_or_default();
        Ok(self.vault_store()?.into_iter().chain(more).collect())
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
        let held = self.vault_store()?;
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
                "at": system_now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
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
        let kind = me.kind.as_deref().unwrap_or("cli");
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

    /// Keep `grant`, the agent `device`'s own grant to the vault, for its expel.
    pub fn vault_agent_keep(&self, device: &str, grant: &Value) -> Result<()> {
        let mut all = self
            .meta_value(AGENTS)?
            .unwrap_or_else(|| Value::Object(Default::default()));
        all[device] = grant.clone();
        self.meta_put(AGENTS, &all)
    }

    /// The agent `device`'s grant kept here, forgotten as it is taken.
    pub fn vault_agent_take(&self, device: &str) -> Result<Option<Value>> {
        let Some(mut all) = self.meta_value(AGENTS)? else {
            return Ok(None);
        };
        let taken = all.as_object_mut().and_then(|m| m.remove(device));
        self.meta_put(AGENTS, &all)?;
        Ok(taken)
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
