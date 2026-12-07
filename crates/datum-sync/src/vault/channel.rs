//! The sync vault joins Easy Sync (docs/sync-vault.md §1.6, da-zi3ix): a side
//! channel shaped like a peer, not a session. No handshake and no verify: a
//! pull applies what the folder holds through the apply a session's ops go
//! through (`Db::sync_apply`, under the same `<db>.applying` gate), which
//! judges each op by its own signer, never by the channel; a push sends what
//! the folder lacks, as far as the last pull read it. The vault moves ops
//! between copies and changes no fold rule, so the next p2p session between
//! two members verifies as today.
//!
//! Natively bare `datum sync`, `sync run` and the daemon call [`exchange_kept`]
//! after the p2p sessions, over the store this copy kept (`Db::vault_store`):
//! Dropbox's and S3's by `curl`, or a directory ([`super::LocalStore`],
//! `{"store": "local", "path"}`). Each exchange relists the folder: a change
//! feed between ticks (Dropbox's `list_folder/longpoll`) would go in
//! `sync_vault::beside`'s wait, and is not built.
//!
//! datum.day's leader does the HTTP and hands the CLI what it got ([`Given`]):
//! [`apply_given`] answers the names it still wants, or pulls; [`push_given`]
//! answers the bundles to put. So the format is this crate's alone.
//!
//! The names key, `N(x)`'s, rides in the kept grant as `names_key`, made with
//! the first exchange where the grant has none. Two copies meet in the folder
//! only holding the same one: until the chain carries the grant (§3.4), it is
//! carried by hand (`sync vault keep`).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use anyhow::{anyhow, bail, Result};
use data_encoding::{BASE64, HEXLOWER};
use datum_core::db::Db;
use serde_json::{json, Value};

use super::bundle::{Pulled, Pushed, Vault, Wait, LIMITS};
use super::{VaultError, VaultStore};

/// What one exchange did.
#[derive(Debug, Default)]
pub struct Exchanged {
    pulled: Pulled,
    pushed: Pushed,
    /// What it waits on, in words: a key, a member's admit.
    pub waits: Vec<String>,
}

impl Exchanged {
    /// Whether it opened or put any bundle.
    pub fn moved(&self) -> bool {
        self.pulled.opened > 0 || !self.pushed.put.is_empty()
    }

    /// One line: what it read and wrote, and what it waits on.
    pub fn line(&self) -> String {
        let s = &self.pulled.applied.summary;
        let mut line = format!(
            "the vault: {} bundle(s) read, {} change(s) applied; {} bundle(s) put",
            self.pulled.opened,
            s.applied,
            self.pushed.put.len()
        );
        if !self.waits.is_empty() {
            line.push_str(&format!("; waits for {}", self.waits.join(", ")));
        }
        line
    }

    /// Every word a pull or push said, one a line.
    pub fn said(&self) -> impl Iterator<Item = &String> {
        let p = &self.pulled;
        (p.refused.iter())
            .chain(&p.applied.dropped)
            .chain(&p.applied.summary.refused)
            .chain(&self.pushed.said)
    }
}

/// The names key a grant carries, if it carries one: 64 hex characters,
/// either case. Anything else is refused, never replaced: two copies meet in
/// the folder only by holding the same key, so a mangled one would read
/// nothing of the others and say nothing (vremya, #2391).
pub fn grant_names_key(grant: &Value) -> Result<Option<[u8; 32]>> {
    let held = match &grant["names_key"] {
        Value::Null => return Ok(None),
        Value::String(s) => s.to_ascii_lowercase(),
        other => bail!("the vault's names_key is {other}, not 64 hex characters"),
    };
    if let Some((i, c)) = held.char_indices().find(|(_, c)| !c.is_ascii_hexdigit()) {
        bail!(
            "the vault's names_key holds «{c}» at character {}: it is 64 hex characters",
            i + 1
        );
    }
    let key = HEXLOWER
        .decode(held.as_bytes())
        .ok()
        .and_then(|k| k.try_into().ok());
    key.map(Some).ok_or_else(|| {
        anyhow!(
            "the vault's names_key is {} hex characters: it is 64 (32 bytes)",
            held.len()
        )
    })
}

/// A grant's names key, refused unless it reads, and kept lowercase.
pub fn check_names_key(grant: &mut Value) -> Result<()> {
    if let Some(key) = grant_names_key(grant)? {
        grant["names_key"] = HEXLOWER.encode(&key).into();
    }
    Ok(())
}

/// The names key `kept` carries, or a new one, kept in it where it carries
/// none.
pub fn names_key(db: &Db, kept: &mut Value) -> Result<[u8; 32]> {
    if let Some(key) = grant_names_key(kept)? {
        return Ok(key);
    }
    let key: [u8; 32] = rand::random();
    kept["names_key"] = HEXLOWER.encode(&key).into();
    db.vault_store_keep(kept)?;
    Ok(key)
}

/// The chain's folder in `store`, as this copy reads it, if it is in one.
fn vault<'a, S: VaultStore + ?Sized>(
    db: &Db,
    store: &'a S,
    names: [u8; 32],
) -> Result<Option<Vault<'a, S>>> {
    let chain = db.sync_chain()?;
    if !chain.exists() {
        return Ok(None);
    }
    Ok(Some(Vault {
        store,
        names,
        chain: chain.id,
        limits: LIMITS,
    }))
}

/// Pull, then push, through `store`, and keep what it did for `sync status`.
pub fn exchange<S: VaultStore + ?Sized>(
    db: &Db,
    store: &S,
    names: [u8; 32],
) -> Result<Option<Exchanged>> {
    let Some(v) = vault(db, store, names)? else {
        return Ok(None);
    };
    let done = (|| {
        let pulled = v.pull(db)?;
        let pushed = v.push(db)?;
        Ok(Exchanged {
            waits: waits(db, &pulled, &pushed)?,
            pulled,
            pushed,
        })
    })();
    note(db, done.as_ref().ok(), done.as_ref().err(), true, true)?;
    done.map(Some)
}

/// What an exchange waits on: a key not here yet, a member's admit.
fn waits(db: &Db, pulled: &Pulled, pushed: &Pushed) -> Result<Vec<String>> {
    let chain = db.sync_chain()?;
    let me = db.sync_endpoint_id()?;
    let live = chain
        .member(&me)
        .is_some_and(|m| m.revoked.is_none() && m.purged.is_none() && m.left.is_none());
    let mut waits = Vec::new();
    if !live {
        waits.push("a member to admit this copy".to_string());
    }
    for w in pulled.waits.union(&pushed.waits) {
        waits.push(
            match w {
                Wait::Key => "a member to seal it a key",
                Wait::NewerKey => "a newer key's record to reach its chain",
                Wait::Build => "an upgrade of datum, to read a newer bundle",
            }
            .to_string(),
        );
    }
    Ok(waits)
}

/// Keep what an exchange did, or why it failed, keeping when it last
/// pulled and pushed.
fn note(
    db: &Db,
    done: Option<&Exchanged>,
    failed: Option<&anyhow::Error>,
    pulled: bool,
    pushed: bool,
) -> Result<()> {
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let mut v = db.vault_noted()?.unwrap_or_else(|| json!({}));
    match (done, failed) {
        (Some(x), _) => {
            if pulled {
                v["pulled"] = now.clone().into();
            }
            if pushed {
                v["pushed"] = now.into();
            }
            v["waits"] = json!(x.waits);
            v["error"] = Value::Null;
        }
        (None, Some(e)) => v["error"] = format!("{e:#}").into(),
        (None, None) => return Ok(()),
    }
    Ok(db.vault_note(&v)?)
}

/// The lock a session's apply takes, so a pull's apply takes its turn. None
/// where a session's takes none either: a database in memory, or a filesystem
/// with no locks; and none on datum.day, whose CLI runs one process at a time.
#[cfg(feature = "net")]
pub(crate) fn gate(db: &Db) -> Option<std::fs::File> {
    let path = crate::net::apply_gate(db)?;
    let f = std::fs::File::options()
        .create(true)
        .append(true)
        .open(path)
        .ok()?;
    f.lock().ok().map(|()| f)
}

#[cfg(not(feature = "net"))]
pub(crate) fn gate(_: &Db) -> Option<()> {
    None
}

/// The store `kept` names: Dropbox's app folder, an S3 bucket or a directory.
#[cfg(feature = "net")]
pub fn store_of(kept: &Value) -> Result<Box<dyn VaultStore>> {
    use super::{dropbox, s3, DropboxStore, LocalStore, S3Store};
    Ok(match kept["store"].as_str() {
        Some("dropbox") => {
            let grant = dropbox::Grant::from_json(kept)
                .ok_or_else(|| anyhow!("the Dropbox grant kept is unreadable"))?;
            Box::new(DropboxStore::new(grant, dropbox::Hosts::from_env()?))
        }
        Some("s3") => Box::new(S3Store::new(
            s3::Grant::from_json(kept).map_err(anyhow::Error::msg)?,
        )),
        Some("local") => {
            let path = kept["path"]
                .as_str()
                .ok_or_else(|| anyhow!("a local vault names no path"))?;
            Box::new(LocalStore::new(path)?)
        }
        other => anyhow::bail!(
            "the vault kept is {}, which this datum does not reach",
            other.unwrap_or("no store")
        ),
    })
}

/// [`exchange`] through the store this copy kept: none where it keeps none,
/// is in no chain, or is paused.
#[cfg(feature = "net")]
pub fn exchange_kept(db: &Db) -> Result<Option<Exchanged>> {
    let Some(mut kept) = db.vault_store()? else {
        return Ok(None);
    };
    if db.sync_paused()?.is_some() || !db.sync_chain()?.exists() {
        return Ok(None);
    }
    let names = names_key(db, &mut kept)?;
    let store = store_of(&kept);
    match store {
        Ok(store) => exchange(db, &*store, names),
        Err(e) => {
            note(db, None, Some(&e), false, false)?;
            Err(e)
        }
    }
}

/// A store as datum.day hands it over: the listing it read, the blobs it
/// got, and, as the CLI asks, the names it wants and the blobs to put.
pub struct Given {
    listing: Vec<String>,
    got: BTreeMap<String, Vec<u8>>,
    wanted: RefCell<BTreeSet<String>>,
    put: RefCell<Vec<(String, Vec<u8>)>>,
}

impl Given {
    /// From `{"listing": [names], "got": {name: base64}}`.
    pub fn read(v: &Value) -> Result<Given> {
        let listing = (v["listing"].as_array().into_iter().flatten())
            .map(|n| {
                n.as_str()
                    .map(String::from)
                    .ok_or_else(|| anyhow!("a name in the listing is no string"))
            })
            .collect::<Result<_>>()?;
        let mut got = BTreeMap::new();
        for (name, b) in v["got"].as_object().into_iter().flatten() {
            let b = b.as_str().ok_or_else(|| anyhow!("{name}: no base64"))?;
            got.insert(
                name.clone(),
                BASE64
                    .decode(b.as_bytes())
                    .map_err(|e| anyhow!("{name}: {e}"))?,
            );
        }
        Ok(Given {
            listing,
            got,
            wanted: RefCell::default(),
            put: RefCell::default(),
        })
    }
}

impl VaultStore for Given {
    fn list(&self, _: Option<&str>) -> Result<(Vec<String>, Option<String>), VaultError> {
        Ok((self.listing.clone(), None))
    }

    fn get(&self, name: &str) -> Result<Vec<u8>, VaultError> {
        match self.got.get(name) {
            Some(b) => Ok(b.clone()),
            None => {
                self.wanted.borrow_mut().insert(name.to_string());
                Err(VaultError::NotFound(name.to_string()))
            }
        }
    }

    fn put_new(&self, name: &str, bytes: &[u8]) -> Result<(), VaultError> {
        let put = self.put.borrow().iter().any(|(n, _)| n == name);
        if put || self.listing.iter().any(|n| n == name) {
            return Err(VaultError::Exists(name.to_string()));
        }
        self.put
            .borrow_mut()
            .push((name.to_string(), bytes.to_vec()));
        Ok(())
    }

    fn delete(&self, name: &str) -> Result<(), VaultError> {
        Err(VaultError::BadName(
            name.to_string(),
            "the page deletes nothing yet",
        ))
    }

    fn revoke(&self) -> Result<(), VaultError> {
        Err(VaultError::Revoked)
    }
}

/// datum.day's pull: `{"want": [names]}` while it lacks a blob the pull
/// reads, else the pull, and the names a later round of it wanted.
pub fn apply_given(db: &Db, given: &Given, names: [u8; 32]) -> Result<Value> {
    let Some(v) = vault(db, given, names)? else {
        return Ok(json!({"want": []}));
    };
    let mut want: BTreeSet<String> = (v.wants(db)?.into_iter())
        .filter(|n| !given.got.contains_key(n))
        .collect();
    want.extend(given.wanted.take());
    if !want.is_empty() {
        return Ok(json!({"want": want}));
    }
    let pulled = v.pull(db);
    let x = pulled.map(|pulled| Exchanged {
        pulled,
        ..Default::default()
    });
    note(db, x.as_ref().ok(), x.as_ref().err(), true, false)?;
    let x = x?;
    let said: Vec<&String> = x.said().collect();
    Ok(json!({
        "want": given.wanted.take(), "opened": x.pulled.opened,
        "applied": x.pulled.applied.summary.applied, "said": said,
    }))
}

/// datum.day's push: `{"put": [{"name", "bytes": base64}], "said"}`, each to
/// be put as named. Kept as put: one the page fails to put is gone from the
/// next listing, so the next pull forgets it and the next push sends it again.
pub fn push_given(db: &Db, given: &Given, names: [u8; 32]) -> Result<Value> {
    let Some(v) = vault(db, given, names)? else {
        return Ok(json!({"put": [], "said": []}));
    };
    let pushed = v.push(db);
    let x = pushed.and_then(|pushed| {
        let none = Pulled::default();
        Ok(Exchanged {
            waits: waits(db, &none, &pushed)?,
            pulled: none,
            pushed,
        })
    });
    note(db, x.as_ref().ok(), x.as_ref().err(), false, true)?;
    let x = x?;
    let put: Vec<Value> = (given.put.take().into_iter())
        .map(|(name, b)| json!({"name": name, "bytes": BASE64.encode(&b)}))
        .collect();
    Ok(json!({"put": put, "said": x.pushed.said, "waits": x.waits}))
}
