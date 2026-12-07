//! The sync vault's names key and the store it is in (docs/sync-vault.md
//! §1.6, §3.3, da-jwhg0), carried by the chain so a device joins the vault by
//! connecting a grant of its own, with nothing pasted.
//!
//! **The record.** `vault_names {v, to, eph, sealed, key, store}` seals to one
//! holder `to`, as a `vault_key` is sealed, `{"names_key", "store", "salt"}`:
//! the key `N(x)` hides the folder's names under, the store's identity
//! (Dropbox's account id; an S3 store's endpoint, bucket and prefix; a
//! directory's path) and a salt. In the clear, `key` commits to the names key
//! (SHA-256 of a tag and the key, 256 random bits, so no salt) and `store` to
//! the store, SHA-256 of a tag, the salt and its identity: a member who is no
//! holder of the account sees neither the account nor the bucket, and every
//! holder still refuses a store that differs. The salt, since account ids and
//! bucket names are guessable (ístina, 12-07: «commit to it, seal the value»).
//!
//! One record per holder: each live full member, and each reader, writer and
//! agent holding any audience's epoch (`vault_key.rs`). The fold refuses one
//! as a `vault_key`'s: written by anyone but a live full member, sealed to no
//! live holder at its place, or whose writer says it saw its own removal; and
//! one whose `key` or `store` is not the first's, so the chain has one names
//! key and one store (a move, §5, is not built). A holder that opens a key or
//! a store its record's commitments do not name refuses that record
//! ([`Db::vault_names_key`]): one writer cannot hand two holders two keys. The
//! names key never rotates: a name in the folder encodes nothing a filtered
//! reader may not learn, which is what lets it be sealed to every holder.
//!
//! **The pin.** The first record sets the vault's pin, its two commitments:
//! in a locked chain an admin signs it, as other acts are signed, and a later
//! one, sealing the pin set to another holder, is a message (ístina, on
//! #2426). A copy remembers the pin it first opened (`_meta` `vault_pin`,
//! local) and refuses, loudly, a chain whose pin differs later: a full
//! member's record dated before the first folds before it, so the fold alone
//! would move the pin. Forgetting the store forgets it.

use std::collections::{BTreeMap, BTreeSet};

use ed25519_dalek::{SigningKey, VerifyingKey};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::SEAL_V;
use super::{device_secret, endpoint, hex, open_under, seal_under, unhex, unread_seal, Chain, Op};
use crate::db::sync::{canonical_json, format_hlc, now_ms};
use crate::db::Db;
use crate::error::{DatumError, Result};

/// The label the names key is sealed under.
const SEALED: &[u8] = b"datum vault names\n";

/// The commitment to a names key, hex.
pub fn names_commit(key: &[u8; 32]) -> String {
    let d = Sha256::new()
        .chain_update(b"datum vault names key\n")
        .chain_update(key)
        .finalize();
    hex(&d)
}

/// The commitment to a store's identity under `salt`, hex.
pub fn store_commit(salt: &[u8; 32], store: &Value) -> String {
    let d = Sha256::new()
        .chain_update(b"datum vault store\n")
        .chain_update(salt)
        .chain_update(canonical_json(store).as_bytes())
        .finalize();
    hex(&d)
}

/// A `vault_names` record the fold took.
#[derive(Debug, Clone)]
pub struct VaultNames {
    pub to: String,
    eph: String,
    sealed: String,
    /// The commitments to the names key and to the store, hex.
    pub key: String,
    pub store: String,
    pub(super) by: String,
    pub(super) seq: i64,
    pub(super) deps: BTreeMap<String, i64>,
}

/// The names key and store a record sealed to this copy opens to.
#[derive(Debug, Clone, PartialEq)]
pub struct Names {
    pub key: [u8; 32],
    /// The store's identity, as the copy that connected it named it.
    pub store: Value,
    salt: [u8; 32],
}

/// What this copy holds of its chain's names key.
#[derive(Debug, Clone, PartialEq)]
pub enum NamesHeld {
    /// The chain has no record: no full member has connected a vault.
    None,
    /// Records, none sealed to this copy yet: its commitment to the key.
    Sealed(String),
    Opened(Names),
}

impl Chain {
    /// Every key holding any audience now, to which the names key is sealed.
    pub fn vault_names_holders(&self) -> Vec<String> {
        let now = format_hlc(now_ms(), 0);
        let keys = self.members.iter().map(|m| &m.endpoint);
        let keys: BTreeSet<&String> = keys.chain(self.standings.keys()).collect();
        let held = keys.into_iter().filter(|k| self.held(k, &now).is_some());
        held.cloned().collect()
    }

    /// The chain's commitments to its names key and its store, from its
    /// first record: none before any.
    pub fn vault_names_commit(&self) -> Option<(&str, &str)> {
        let first = self.vault_names.first()?;
        Some((&first.key, &first.store))
    }

    /// A `vault_names` record.
    pub(super) fn take_vault_names(&mut self, op: &Op) -> std::result::Result<(), String> {
        let r = &op.effect;
        let s = |k: &str| r[k].as_str().unwrap_or_default().to_string();
        if let Some(why) = unread_seal(r, "vault names key") {
            return Err(why);
        }
        if !self.vault_member(&op.endpoint) {
            return Err(
                "the vault's names key is written by a full member alone: no reader, writer or agent"
                    .into(),
            );
        }
        let (to, key, store) = (s("to"), s("key"), s("store"));
        let strong = |k: &[u8; 32]| VerifyingKey::from_bytes(k).is_ok_and(|k| !k.is_weak());
        if !unhex::<32>(&to).is_some_and(|k| strong(&k)) {
            return Err("the vault's names key sealed to a small-order key, or to no key".into());
        }
        if unhex::<32>(&s("eph")).is_none() || s("sealed").is_empty() {
            return Err("the vault's names key names an ephemeral key and what it seals".into());
        }
        if unhex::<32>(&key).is_none() || unhex::<32>(&store).is_none() {
            return Err("the vault's names key commits to its key and its store".into());
        }
        if let Some((k, st)) = self.vault_names_commit() {
            if k != key {
                return Err("a names key other than the chain's vault's".into());
            }
            if st != store {
                return Err("a store other than the one the chain's vault is pinned to".into());
            }
        }
        if self.vault_names.iter().any(|n| n.to == to) {
            return Err("the vault's names key sealed to that holder already".into());
        }
        if self.held(&to, &op.hlc).is_none() {
            let short = &to[..to.len().min(10)];
            return Err(format!(
                "the vault's names key sealed to {short}, which holds no key of the vault: it is no live holder"
            ));
        }
        self.vault_names.push(VaultNames {
            to,
            eph: s("eph"),
            sealed: s("sealed"),
            key,
            store,
            by: op.endpoint.clone(),
            seq: op.seq,
            deps: op.deps.clone(),
        });
        Ok(())
    }
}

impl VaultNames {
    /// Its writer says it had seen `endpoint`'s op `seq`.
    pub(super) fn saw(&self, endpoint: &str, seq: i64) -> bool {
        self.by == endpoint && self.seq > seq || self.deps.get(endpoint).is_some_and(|s| *s >= seq)
    }

    /// What it opens to under `secret`, if it opens and matches its
    /// commitments: Err where it opens to a key or store they do not name.
    fn open(&self, secret: &SigningKey) -> std::result::Result<Option<Names>, String> {
        let Some(opened) = open_under(SEALED, secret, &self.eph, &self.sealed) else {
            return Ok(None);
        };
        let v: Value = serde_json::from_slice(&opened).unwrap_or_default();
        let key = unhex::<32>(v["names_key"].as_str().unwrap_or_default());
        let salt = unhex::<32>(v["salt"].as_str().unwrap_or_default());
        let (Some(key), Some(salt)) = (key, salt) else {
            return Err("the vault's names key sealed to this copy does not read".into());
        };
        if names_commit(&key) != self.key {
            return Err("the vault's names key sealed to this copy is not the one its record commits to: refused".into());
        }
        let store = v["store"].clone();
        if store_commit(&salt, &store) != self.store {
            return Err("the vault's store sealed to this copy is not the one its record commits to: refused".into());
        }
        Ok(Some(Names { key, store, salt }))
    }
}

/// Where a copy remembers the pin it first opened: local, never synced.
const PIN: &str = "vault_pin";

/// A chain whose pin is not the one this copy first opened.
const MOVED: &str = "the sync vault's pin moved: this chain now names another names key or store than the one this copy first opened. \
     A full member wrote a record dated before the first, or two connected first at once. Refused: \
     if the move is wanted, `datum sync vault disconnect` and connect again";

/// A `vault_names` record sealing `names` to `to`, unsigned. No `created`:
/// the fold reads none, and the op's HLC dates it (da-hftu5).
fn vault_names_record(chain: &str, names: &Names, to: &str) -> Result<Value> {
    let payload =
        json!({"names_key": hex(&names.key), "store": names.store, "salt": hex(&names.salt)});
    let (eph, sealed) =
        seal_under(SEALED, to, payload.to_string().as_bytes()).map_err(DatumError::Other)?;
    Ok(json!({
        "type": "vault_names", "v": SEAL_V, "chain": chain, "to": to, "eph": eph,
        "sealed": sealed, "key": names_commit(&names.key),
        "store": store_commit(&names.salt, &names.store),
    }))
}

impl Db {
    /// What this copy holds of its chain's names key: the records the fold
    /// took sealed to its endpoint or its install's device. A record that
    /// opens to what its commitments do not name is refused, and an error
    /// where no other opens.
    pub fn vault_names_key(&self) -> Result<NamesHeld> {
        let chain = self.sync_chain()?;
        let Some((commit, store)) = chain.vault_names_commit() else {
            return Ok(NamesHeld::None);
        };
        if self.meta_value(PIN)?.is_some() {
            self.vault_pin_held((commit, store))?;
        }
        let ep = endpoint(&self.conn)?;
        let device = device_secret().map(|d| SigningKey::from_bytes(&d));
        let mut refused = None;
        for n in &chain.vault_names {
            let key = match n.to == ep.id {
                true => Some(&ep.key),
                false => (device.as_ref()).filter(|d| hex(d.verifying_key().as_bytes()) == n.to),
            };
            match key.map(|k| n.open(k)) {
                Some(Ok(Some(names))) => {
                    self.vault_pin_held((commit, store))?;
                    return Ok(NamesHeld::Opened(names));
                }
                Some(Err(why)) => refused = Some(why),
                _ => {}
            }
        }
        match refused {
            Some(why) => Err(DatumError::Other(why)),
            None => Ok(NamesHeld::Sealed(commit.to_string())),
        }
    }

    /// The records setting the chain's pin, the names key `key` for the vault
    /// in `store`, with a fresh salt, one to each holder, unsigned: an open
    /// chain's to write as they are ([`Db::vault_names_write`]), a locked
    /// chain's for an admin to sign first.
    pub fn vault_names_records(&self, key: &[u8; 32], store: &Value) -> Result<Vec<Value>> {
        let names = Names {
            key: *key,
            store: store.clone(),
            salt: rand::random(),
        };
        let chain = self.sync_chain()?;
        (chain.vault_names_holders().iter())
            .map(|to| vault_names_record(&chain.id, &names, to))
            .collect()
    }

    /// [`Db::vault_names_records`], written: an open chain's pin.
    pub fn vault_names_write(&self, key: &[u8; 32], store: &Value) -> Result<()> {
        for r in self.vault_names_records(key, store)? {
            self.sync_chain_write(r, true)?;
        }
        Ok(())
    }

    /// Writes a chain record: `names`, the key and store this copy opened,
    /// sealed to the holder `to`, unsigned. A message, since the pin is set
    /// already; [`Db::vault_names_seal_new_holders`] alone calls it.
    fn vault_names_seal(&self, chain: &str, names: &Names, to: &str) -> Result<()> {
        self.sync_chain_write(vault_names_record(chain, names, to)?, true)
    }

    /// Refuses a pin other than the one this copy remembers, and remembers
    /// `pin` where it remembers none.
    fn vault_pin_held(&self, pin: (&str, &str)) -> Result<()> {
        let now = json!({"key": pin.0, "store": pin.1});
        match self.meta_value(PIN)? {
            None => self.meta_put(PIN, &now),
            Some(held) if held == now => Ok(()),
            Some(_) => Err(DatumError::Other(MOVED.into())),
        }
    }

    /// Seal the names key this copy, a live full member, opens to every
    /// holder it is not sealed to yet: a member admitted, an agent's standing.
    /// How many records.
    pub fn vault_names_seal_new_holders(&self) -> Result<usize> {
        let chain = self.sync_chain()?;
        if !chain.vault_member(&self.sync_endpoint_id()?) {
            return Ok(0);
        }
        let NamesHeld::Opened(names) = self.vault_names_key()? else {
            return Ok(0);
        };
        let sealed: BTreeSet<&str> = chain.vault_names.iter().map(|n| n.to.as_str()).collect();
        let mut n = 0;
        for to in chain.vault_names_holders() {
            if !sealed.contains(to.as_str()) {
                self.vault_names_seal(&chain.id, &names, &to)?;
                n += 1;
            }
        }
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A record sealing `payload` to `secret`'s key, committing to `key` and
    /// to `store` under `salt`.
    fn sealed(secret: &SigningKey, payload: Value, key: &[u8; 32], salt: &[u8; 32]) -> VaultNames {
        let to = hex(secret.verifying_key().as_bytes());
        let (eph, sealed) = seal_under(SEALED, &to, payload.to_string().as_bytes()).unwrap();
        VaultNames {
            to,
            eph,
            sealed,
            key: names_commit(key),
            store: store_commit(salt, &json!({"store": "local", "path": "/v"})),
            by: String::new(),
            seq: 1,
            deps: BTreeMap::new(),
        }
    }

    /// A holder refuses a seal whose key or store is not the one its record
    /// commits to: one writer cannot hand two holders two keys.
    #[test]
    fn a_holder_refuses_a_key_or_store_its_record_does_not_commit_to() {
        let secret = SigningKey::from_bytes(&[5; 32]);
        let (k, salt) = ([1; 32], [2; 32]);
        let payload = |key: &[u8; 32], path: &str| json!({"names_key": hex(key), "salt": hex(&salt), "store": {"store": "local", "path": path}});
        let ok = sealed(&secret, payload(&k, "/v"), &k, &salt);
        assert_eq!(ok.open(&secret).unwrap().unwrap().key, k);
        let other_key = sealed(&secret, payload(&[3; 32], "/v"), &k, &salt);
        assert!(other_key.open(&secret).unwrap_err().contains("names key"));
        let other_store = sealed(&secret, payload(&k, "/w"), &k, &salt);
        assert!(other_store.open(&secret).unwrap_err().contains("store"));
        // Sealed to another key, it opens to nothing for this one.
        assert_eq!(ok.open(&SigningKey::from_bytes(&[6; 32])).unwrap(), None);
    }
}
