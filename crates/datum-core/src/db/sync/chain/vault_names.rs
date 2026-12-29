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
//! One record per holder and vault: each live full member, and each reader,
//! writer and agent holding any audience's epoch (`vault_key.rs`). The fold
//! refuses one as a `vault_key`'s: written by anyone but a live full member,
//! sealed to no live holder at its place, or whose writer says it saw its own
//! removal.
//!
//! **More than one vault** (da_o0iyrnwl). Each distinct pair of commitments,
//! a names key and a store, is a vault of the chain, in the order the fold
//! took them: each its own names key, so no two folders share a name and what
//! a copy has read of one is never read as the other's. The fold refuses a
//! record whose key is a vault's and whose store is not, or the other way
//! about: one key a store and one store a key (a move, §5, is not built). A
//! record naming a new key and a new store adds a vault, an act as the first
//! is; a copy from before refuses it as a store other than its pin, and goes
//! on with the first alone. A holder that opens a key or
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
//!
//! **The door** (docs/sync-vault.md §1.7, da_3jzb5m1x). An agent finds the
//! folder only by the names key, which reaches it in the chain, so a seal
//! written after its last session never would. A full member's push puts,
//! for each live standing a record is sealed to, that record's signed op
//! line sealed again to the standing's device at [`door_name`], outside the
//! chain's folder; the agent opens it with its device key and reaches the
//! folder, whose bundles then bring the record itself.

use std::collections::{BTreeMap, BTreeSet};

use ed25519_dalek::{SigningKey, VerifyingKey};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::SEAL_V;
use super::{
    check_signature, device_secret, endpoint, hex, open_under, seal_under, unhex, unread_seal,
    Chain, Op, CHAIN_HID,
};
use crate::db::sync::{canonical_json, format_hlc, now_ms};
use crate::db::Db;
use crate::error::{DatumError, Result};

/// The label the names key is sealed under.
const SEALED: &[u8] = b"datum vault names\n";

/// The label a door is sealed under.
const DOOR: &[u8] = b"datum vault door\n";

/// Where the folder keeps the door of the device `device`, its public key,
/// hex: under `doors/`, the first 16 bytes, hex, of SHA-256 of a tag and the
/// key, so a name says no key to one who does not hold it already.
pub fn door_name(device: &str) -> String {
    let d = Sha256::new()
        .chain_update(b"datum vault door name\n")
        .chain_update(device.as_bytes())
        .finalize();
    format!("doors/{}.json", hex(&d[..16]))
}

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
    /// Records sealed to this copy, none of them in the store asked about:
    /// the stores the chain's vaults are in, as they opened (da_o0iyrnwl).
    Elsewhere(Vec<Value>),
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
    /// first record: none before any. Its pin.
    pub fn vault_names_commit(&self) -> Option<(&str, &str)> {
        let first = self.vault_names.first()?;
        Some((&first.key, &first.store))
    }

    /// Each vault's commitments, its names key's and its store's, in the
    /// order the fold took them: the first is the pin.
    pub fn vault_names_vaults(&self) -> Vec<(&str, &str)> {
        let mut vaults: Vec<(&str, &str)> = Vec::new();
        for n in &self.vault_names {
            if !vaults.contains(&(&n.key, &n.store)) {
                vaults.push((&n.key, &n.store));
            }
        }
        vaults
    }

    /// Whether `key` and `store` are one of the chain's vaults.
    pub fn vault_names_is_vault(&self, key: &str, store: &str) -> bool {
        (self.vault_names.iter()).any(|n| n.key == key && n.store == store)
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
        for (k, st) in self.vault_names_vaults() {
            if k != key && st == store {
                return Err(
                    "a names key other than the one the chain's vault in that store uses".into(),
                );
            }
            if k == key && st != store {
                return Err("a store other than the one the chain's vault is pinned to".into());
            }
        }
        if (self.vault_names.iter()).any(|n| n.to == to && n.store == store) {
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

impl Names {
    /// Its store's commitment, as its records name it.
    pub(super) fn commit(&self) -> String {
        store_commit(&self.salt, &self.store)
    }
}

impl VaultNames {
    /// Its writer says it had seen `endpoint`'s op `seq`.
    pub(super) fn saw(&self, endpoint: &str, seq: i64) -> bool {
        self.by == endpoint && self.seq > seq || self.deps.get(endpoint).is_some_and(|s| *s >= seq)
    }

    /// What it opens to under `secret`, if it opens and matches its
    /// commitments: Err where it opens to a key or store they do not name.
    pub(super) fn open(&self, secret: &SigningKey) -> std::result::Result<Option<Names>, String> {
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
    /// What this copy holds of the names key of its chain's vault in `store`,
    /// a store's identity: the records the fold took sealed to its endpoint
    /// or its install's device. A record that opens to what its commitments
    /// do not name is refused, and an error where no other opens.
    pub fn vault_names_key(&self, store: &Value) -> Result<NamesHeld> {
        let chain = self.sync_chain()?;
        let Some((commit, pinned)) = chain.vault_names_commit() else {
            return Ok(NamesHeld::None);
        };
        if self.meta_value(PIN)?.is_some() {
            self.vault_pin_held((commit, pinned))?;
        }
        let (opened, refused) = self.vault_names_opened_of(&chain)?;
        if let Some(n) = opened.iter().find(|n| n.store == *store) {
            self.vault_pin_held((commit, pinned))?;
            return Ok(NamesHeld::Opened(n.clone()));
        }
        // A record that would not open may be this store's: said, whatever
        // another vault opened to.
        match (opened.is_empty(), refused) {
            (_, Some(why)) => Err(DatumError::Other(why)),
            (false, None) => Ok(NamesHeld::Elsewhere(
                opened.into_iter().map(|n| n.store).collect(),
            )),
            (true, None) => Ok(NamesHeld::Sealed(commit.to_string())),
        }
    }

    /// Each vault's names key and store the records sealed to this copy open
    /// to, one a vault, in the chain's order; and why one was refused.
    pub(super) fn vault_names_opened_of(
        &self,
        chain: &Chain,
    ) -> Result<(Vec<Names>, Option<String>)> {
        let ep = endpoint(&self.conn)?;
        let device = device_secret().map(|d| SigningKey::from_bytes(&d));
        let (mut opened, mut refused) = (Vec::<Names>::new(), None);
        for n in &chain.vault_names {
            let key = match n.to == ep.id {
                true => Some(&ep.key),
                false => (device.as_ref()).filter(|d| hex(d.verifying_key().as_bytes()) == n.to),
            };
            match key.map(|k| n.open(k)) {
                Some(Ok(Some(names))) if !opened.iter().any(|o| o.key == names.key) => {
                    opened.push(names)
                }
                Some(Err(why)) => refused = Some(why),
                _ => {}
            }
        }
        Ok((opened, refused))
    }

    /// The records setting the pin of a vault of the chain, the names key
    /// `key` for the vault in `store`, with a fresh salt, one to each holder,
    /// unsigned: an open chain's to write as they are
    /// ([`Db::vault_names_write`]), a locked chain's for an admin to sign
    /// first. The chain's first vault, or one more (da_o0iyrnwl).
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

    /// Seal each vault's names key this copy, a live full member, opens to
    /// every holder it is not sealed to yet: a member admitted, an agent's
    /// standing. How many records.
    pub fn vault_names_seal_new_holders(&self) -> Result<usize> {
        let chain = self.sync_chain()?;
        if !chain.vault_member(&self.sync_endpoint_id()?) {
            return Ok(0);
        }
        let Some((commit, pinned)) = chain.vault_names_commit() else {
            return Ok(0);
        };
        let opened = self.vault_names_opened_of(&chain)?.0;
        if !opened.is_empty() {
            self.vault_pin_held((commit, pinned))?;
        }
        let mut n = 0;
        for names in opened {
            let store = names.commit();
            let sealed: BTreeSet<&str> = (chain.vault_names.iter())
                .filter(|r| r.store == store)
                .map(|r| r.to.as_str())
                .collect();
            for to in chain.vault_names_holders() {
                if !sealed.contains(to.as_str()) {
                    self.vault_names_seal(&chain.id, &names, &to)?;
                    n += 1;
                }
            }
        }
        Ok(n)
    }

    /// The doors this copy, a live full member, puts that `listed`, the
    /// folder of the vault whose names key `key` commits to, lacks: for each
    /// live holder but a full member a member admitted, a record of that vault
    /// the fold took is sealed to, its name and that record's signed op line sealed to it.
    pub fn vault_doors(
        &self,
        listed: &BTreeSet<String>,
        key: &str,
    ) -> Result<Vec<(String, Vec<u8>)>> {
        let chain = self.sync_chain()?;
        if !chain.vault_member(&self.sync_endpoint_id()?) {
            return Ok(Vec::new());
        }
        let now = format_hlc(now_ms(), 0);
        let sql = "SELECT body FROM ops WHERE hid = ?1 AND applied = 1";
        let mut stmt = self.conn.prepare(sql)?;
        let bodies = stmt.query_map(rusqlite::params![CHAIN_HID], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for body in bodies {
            let op = Op::parse(&body?)?;
            let to = op.effect["to"].as_str().unwrap_or_default();
            let door = door_name(to);
            // A standing's device (§1.7), a reader's or writer's endpoint, or
            // a device its account admitted (§1.8), which may meet no member.
            let by_account = chain.member(to).is_some_and(|m| m.via == super::ACCOUNT);
            let standing =
                (by_account || !chain.vault_member(to)) && chain.held(to, &now).is_some();
            let taken = chain
                .vault_names
                .iter()
                .any(|n| n.by == op.endpoint && n.seq == op.seq);
            let ours = op.effect["key"] == key;
            if op.effect["type"] != "vault_names"
                || !ours
                || !standing
                || !taken
                || listed.contains(&door)
            {
                continue;
            }
            let (eph, sealed) =
                seal_under(DOOR, to, op.body.as_bytes()).map_err(DatumError::Other)?;
            out.push((
                door,
                json!({"eph": eph, "sealed": sealed})
                    .to_string()
                    .into_bytes(),
            ));
        }
        Ok(out)
    }

    /// This copy's doors, each its name and the secret that opens it: its
    /// install's device's, an agent's (§1.7), then its endpoint's, a device
    /// its account admitted (§1.8).
    pub fn vault_door_keys(&self) -> Result<Vec<(String, [u8; 32])>> {
        let device = crate::db::sync::device_id().zip(device_secret());
        let me = (self.sync_endpoint_id()?, self.sync_endpoint_secret()?);
        Ok((device.into_iter().chain([me]))
            .map(|(id, secret)| (door_name(&id), secret))
            .collect())
    }

    /// What `door`, the file at a door of this copy's, opens to under
    /// `secret`: none where it does not open to it; an error where it opens
    /// to anything but a `vault_names` record of this chain sealed to it,
    /// signed by a live full member, committing to the chain's key and store
    /// if it has them and opening to them. Anyone holding the store's token
    /// can put a door, so nothing in it is believed that a member did not sign.
    pub fn vault_door_open(
        &self,
        door: &[u8],
        anchors: &[String],
        secret: &[u8; 32],
    ) -> Result<Option<Names>> {
        let device = SigningKey::from_bytes(secret);
        let v: Value = serde_json::from_slice(door).unwrap_or_default();
        let s = |k: &str| v[k].as_str().unwrap_or_default().to_string();
        let Some(line) = open_under(DOOR, &device, &s("eph"), &s("sealed")) else {
            return Ok(None);
        };
        let refused = |why: &str| {
            DatumError::Other(format!("the vault's door to this device is refused: {why}"))
        };
        let line = String::from_utf8(line).map_err(|_| refused("it is no op"))?;
        let op = Op::parse(&line).map_err(|_| refused("it is no op"))?;
        check_signature(&line, &op).map_err(|_| refused("its signature does not verify"))?;
        // Before its chain is held, a restore's first pull (§4.2): the
        // chain its join names, signed by an endpoint its code names. The
        // code is the restore's whole root of trust: its holder is the agent
        // already, and its ticket names the members that made it, so those
        // may vouch for the door. `anchors` comes from that ticket alone,
        // never from the store, the door, or anything a dial hears.
        let chain = self.sync_chain()?;
        let joining = (!chain.exists())
            .then(|| self.sync_join_pending())
            .transpose()?;
        let id = match &joining {
            Some(j) => j.as_ref().and_then(|j| j.chain.clone()).unwrap_or_default(),
            None => chain.id.clone(),
        };
        let r = &op.effect;
        let str_of = |k: &str| r[k].as_str().unwrap_or_default().to_string();
        if !op.is_chain()
            || r["type"] != "vault_names"
            || id.is_empty()
            || r["chain"] != id.as_str()
        {
            return Err(refused("it is no vault names record of this chain"));
        }
        let signer = match joining {
            Some(_) => anchors.contains(&op.endpoint),
            None => chain.vault_member(&op.endpoint),
        };
        if !signer {
            return Err(refused("its writer is no live full member"));
        }
        if str_of("to") != hex(device.verifying_key().as_bytes()) {
            return Err(refused("it is sealed to another device"));
        }
        let vaults = chain.vault_names_vaults();
        if !vaults.is_empty() && !chain.vault_names_is_vault(&str_of("key"), &str_of("store")) {
            return Err(refused(
                "it commits to another key or store than the chain's",
            ));
        }
        let n = VaultNames {
            to: str_of("to"),
            eph: str_of("eph"),
            sealed: str_of("sealed"),
            key: str_of("key"),
            store: str_of("store"),
            by: op.endpoint.clone(),
            seq: op.seq,
            deps: op.deps.clone(),
        };
        match n.open(&device) {
            Ok(Some(names)) => Ok(Some(names)),
            Ok(None) => Err(refused("its record does not open to this device")),
            Err(why) => Err(refused(&why)),
        }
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
