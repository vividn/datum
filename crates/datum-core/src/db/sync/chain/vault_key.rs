//! The sync vault's keys (docs/sync-vault.md §2.1-§2.3, da-vj9iq).
//!
//! **Audiences and epochs.** A bundle is sealed to an AUDIENCE: `all`, read
//! by every full member, unfiltered reader and unfiltered writer and every
//! agent whose standing names neither fields nor a window; or a filtered
//! reader's, writer's or agent's own, named by its device key (an agent's
//! standing `device`) or, for a person's filtered reader, its endpoint, read
//! by it and the full members. An audience's key is an EPOCH: an Ed25519
//! key pair, its public half in the clear, its id [`key_id`].
//!
//! **The record.** `vault_key {v, audience, epoch, public, to, eph, sealed}`
//! seals an epoch's secret to one holder `to`, as a grant is sealed
//! ([`super::seal_grant`]) under a label of its own; one record per holder
//! per epoch. It is a member's message, unsigned by an admin even in a
//! locked chain. The fold refuses one:
//!
//! - written by anyone but a live full member: a reader, a writer, an agent
//!   (ístina: a filtered agent writing one for `all` would choose the epoch
//!   everyone encrypts to, and read everything);
//! - sealed to anyone but a live holder of its audience at its place in the
//!   fold: a removed endpoint, an expired or revoked standing's device, a key
//!   the chain never admitted, or for a filtered audience anyone but the
//!   full members and its own;
//! - whose writer SAYS it saw a record after which the writer was no full
//!   member: its deps cover a record later in fold order than itself, at
//!   which its writer was out ([`Chain::judged`] refuses it in the next
//!   pass). Deps are a claim (the module doc of `chain.rs`): a member
//!   expecting its removal can name the remover's next seq and wait to be
//!   «after» it, and is refused so.
//!
//! **Which epoch** ([`Chain::vault_epoch`]): the audience's newest by its
//! first record's `(hlc, endpoint)` whose every record saw every removal of
//! one of the audience's holders that this copy holds, by its deps, never by
//! HLC (ístina: a removed member's far-future epoch sorts after its removal),
//! and whose every holder holds it still (a standing's expiry is no record).

use std::collections::{BTreeMap, BTreeSet};

use ed25519_dalek::{SigningKey, VerifyingKey};
use rusqlite::params;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::{
    check_signature, device_secret, endpoint, expired, hex, open_under, record_digest, seal_under,
    unhex, unread_seal, Chain, Filter, Op, Role, CHAIN_HID, SEAL_V,
};
use crate::db::sync::{format_hlc, now_ms};
use crate::db::Db;
use crate::error::{DatumError, Result};
use crate::time::{system_timestamp, TimestampExt};

/// The audience of every full member and every unfiltered holder.
pub const ALL: &str = "all";

/// The label a vault key's secret is sealed under.
const SEALED: &[u8] = b"datum vault key\n";

/// An epoch's id: the first 16 bytes, as hex, of SHA-256 of a domain tag and
/// its public key. A bundle's header names it.
pub fn key_id(public: &[u8; 32]) -> String {
    let d = Sha256::new()
        .chain_update(b"datum vault key id\n")
        .chain_update(public)
        .finalize();
    hex(&d[..16])
}

/// A `vault_key` record the fold took.
#[derive(Debug, Clone)]
pub struct VaultKey {
    pub audience: String,
    pub epoch: String,
    /// The epoch's public key, hex.
    pub public: String,
    pub to: String,
    pub eph: String,
    pub sealed: String,
    /// Its HLC, and the endpoint that wrote it.
    pub hlc: String,
    pub by: String,
    seq: i64,
    deps: BTreeMap<String, i64>,
}

impl VaultKey {
    /// Its writer says it had seen `endpoint`'s op `seq`.
    fn saw(&self, endpoint: &str, seq: i64) -> bool {
        self.by == endpoint && self.seq > seq || self.deps.get(endpoint).is_some_and(|s| *s >= seq)
    }

    /// Where it sorts in the fold.
    pub fn place(&self) -> (&str, &str) {
        (&self.hlc, &self.by)
    }
}

/// What a holder holds: every audience, a full member's, or one.
#[derive(Debug, Clone)]
pub(super) enum Held {
    Every,
    One(String),
}

impl Held {
    fn holds(&self, audience: &str) -> bool {
        match self {
            Held::Every => true,
            Held::One(a) => a == audience,
        }
    }
}

/// A holder's removal: the record that removed it, what it held before, and
/// what it holds still after a `role` record (da-cw9hh).
#[derive(Debug, Clone)]
pub(super) struct Removal {
    at: (String, i64),
    held: Held,
    kept: Option<Held>,
}

impl Removal {
    /// Whether it removed a holder of `audience`.
    fn of(&self, audience: &str) -> bool {
        self.held.holds(audience) && !self.kept.as_ref().is_some_and(|k| k.holds(audience))
    }
}

/// A filter that passes every field at every time: the audience `all`'s.
fn all_of(f: Option<&Filter>) -> bool {
    f.is_none_or(|f| f.fields.is_none() && f.window.is_none())
}

fn now() -> String {
    format_hlc(now_ms(), 0)
}

impl Chain {
    /// A live full member: no reader, writer or agent, which alone writes a
    /// vault key and holds every audience.
    pub fn vault_member(&self, endpoint: &str) -> bool {
        !self.agents.contains_key(endpoint)
            && self.member(endpoint).is_some_and(|m| {
                m.revoked.is_none() && m.purged.is_none() && m.role() == Role::Member
            })
    }

    /// The audience `key` holds at `hlc` as a holder that is no full member:
    /// a person's endpoint or a standing's device; none for no live holder.
    fn audience_of(&self, key: &str, hlc: &str) -> Option<String> {
        let own = |f: Option<&Filter>| match all_of(f) {
            true => ALL.to_string(),
            false => key.to_string(),
        };
        if let Some(m) = self.member(key).filter(|_| !self.agents.contains_key(key)) {
            let out = m.revoked.is_some() || m.purged.is_some();
            return (!out).then(|| own(m.filter.as_ref().filter(|_| !m.role().relays())));
        }
        let st = self.standings.get(key)?;
        let lapsed = st.expires.as_deref().is_some_and(|e| expired(hlc, e));
        (st.revoked.is_none() && !lapsed).then(|| own(st.filter.as_ref()))
    }

    /// Whether `to` holds `audience` at `hlc`.
    fn holder(&self, audience: &str, to: &str, hlc: &str) -> bool {
        self.vault_member(to) || self.audience_of(to, hlc).as_deref() == Some(audience)
    }

    /// Every key that holds `audience` now: the full members' endpoints, and
    /// its own holders'.
    pub fn vault_holders(&self, audience: &str) -> Vec<String> {
        let now = now();
        let keys = self.members.iter().map(|m| &m.endpoint);
        let keys: BTreeSet<&String> = keys.chain(self.standings.keys()).collect();
        let held = keys.into_iter().filter(|k| self.holder(audience, k, &now));
        held.cloned().collect()
    }

    /// Every audience now: `all`, and each filtered holder's own.
    pub fn vault_audiences(&self) -> Vec<String> {
        let now = now();
        let keys = self.members.iter().map(|m| &m.endpoint);
        let keys = keys.chain(self.standings.keys());
        let own = keys.filter_map(|k| self.audience_of(k, &now));
        let all: BTreeSet<String> = own.chain([ALL.to_string()]).collect();
        all.into_iter().collect()
    }

    /// What a filtered audience is sent: its holder's filter; none for `all`
    /// or a key that is no holder's.
    pub fn vault_filter(&self, audience: &str) -> Option<&Filter> {
        match self.member(audience) {
            Some(_) if !self.agents.contains_key(audience) => self.filter(audience),
            _ => self.standings.get(audience)?.filter.as_ref(),
        }
    }

    /// The epoch a copy writes `audience`'s bundles to, as its first record:
    /// the newest whose every record saw every removal of a holder of the
    /// audience, and whose every holder holds it still. None: a full member
    /// makes one ([`Db::vault_new_epoch`]), any other copy waits.
    ///
    /// A copy that is no full `member` reads a standing's expiry at each
    /// record's own time: it cannot make the next epoch, and an expiry is
    /// soft until a member is online (§4.2 of docs/sync-vault.md), so one
    /// holder's lapsed code stops no other copy (da_gy8x7eg0).
    pub fn vault_epoch(&self, audience: &str, member: bool) -> Option<&VaultKey> {
        let now = now();
        let removals: Vec<&Removal> = (self.removals.iter()).filter(|r| r.of(audience)).collect();
        let mut epochs: BTreeMap<&str, Vec<&VaultKey>> = BTreeMap::new();
        for k in self.vault_keys.iter().filter(|k| k.audience == audience) {
            epochs.entry(&k.epoch).or_default().push(k);
        }
        let fits = |k: &&VaultKey| {
            removals.iter().all(|r| k.saw(&r.at.0, r.at.1))
                && self.holder(audience, &k.to, if member { &now } else { &k.hlc })
        };
        let fit = epochs.into_values().filter(|ks| ks.iter().all(fits));
        fit.map(|ks| ks[0]).max_by(|a, b| a.place().cmp(&b.place()))
    }

    /// A `vault_key` record (§2.2).
    pub(super) fn take_vault_key(&mut self, op: &Op) -> std::result::Result<(), String> {
        let r = &op.effect;
        let s = |k: &str| r[k].as_str().unwrap_or_default().to_string();
        if let Some(why) = unread_seal(r, "vault key") {
            return Err(why);
        }
        if !self.vault_member(&op.endpoint) {
            return Err(
                "a vault key is written by a full member alone: no reader, writer or agent".into(),
            );
        }
        let (audience, epoch, to) = (s("audience"), s("epoch"), s("to"));
        if audience != ALL && unhex::<32>(&audience).is_none() {
            return Err("a vault key's audience is all or a holder's key".into());
        }
        let public = unhex::<32>(&s("public"))
            .filter(|p| VerifyingKey::from_bytes(p).is_ok_and(|k| !k.is_weak()))
            .ok_or("a vault key's public half is no key")?;
        if epoch != key_id(&public) {
            return Err("a vault key's epoch is not its public key's id".into());
        }
        // A small-order key's shared secret anyone computes (ístina).
        let strong = |k: &[u8; 32]| VerifyingKey::from_bytes(k).is_ok_and(|k| !k.is_weak());
        if !unhex::<32>(&to).is_some_and(|k| strong(&k)) {
            return Err("a vault key sealed to a small-order key, or to no key".into());
        }
        if unhex::<32>(&s("eph")).is_none() || s("sealed").is_empty() {
            return Err("a vault key names an ephemeral key and what it seals".into());
        }
        let same = self.vault_keys.iter().filter(|k| k.epoch == epoch);
        for k in same {
            if k.audience != audience {
                return Err("an epoch of another audience".into());
            }
            if k.to == to {
                return Err("an epoch sealed to that holder already".into());
            }
        }
        if !self.holder(&audience, &to, &op.hlc) {
            let short = &to[..to.len().min(10)];
            return Err(format!(
                "sealed to {short}, which holds no key of its audience: it is no live holder, or holds another audience's"
            ));
        }
        self.vault_keys.push(VaultKey {
            audience,
            epoch,
            public: hex(&public),
            to,
            eph: s("eph"),
            sealed: s("sealed"),
            hlc: op.hlc.clone(),
            by: op.endpoint.clone(),
            seq: op.seq,
            deps: op.deps.clone(),
        });
        Ok(())
    }

    /// What `key` holds at `hlc`, if it holds anything.
    pub(super) fn held(&self, key: &str, hlc: &str) -> Option<Held> {
        match self.vault_member(key) {
            true => Some(Held::Every),
            false => self.audience_of(key, hlc).map(Held::One),
        }
    }

    /// The holder `op` would remove, if it removes one.
    fn subject(op: &Op) -> Option<&str> {
        let r = &op.effect;
        match r["type"].as_str()? {
            "leave" => Some(op.endpoint.as_str()),
            "revoke" | "purge" | "erase" | "role" => r["endpoint"].as_str(),
            // A standing again replaces the one before.
            "revoke_standing" | "standing" => r["device"].as_str(),
            _ => None,
        }
    }

    /// What the holder `op` would remove held, if it removes one. Read
    /// before it folds, so what the holder held then.
    pub(super) fn removes(&self, op: &Op) -> Option<Held> {
        // An Ed25519 admin key, an account's, held every `all` epoch through
        // its doors (docs/sync-vault.md §1.8): removed, it holds no new one.
        let r = &op.effect;
        if r["type"] == "remove_admin"
            && r["key"].as_str().is_some_and(|k| k.starts_with("ed25519:"))
        {
            return Some(Held::One(ALL.into()));
        }
        self.held(Self::subject(op)?, &op.hlc)
    }

    /// Note `op`, taken, as a removal of what [`Chain::removes`] read. A
    /// `role` record removes its member from the audiences it held before
    /// and holds no longer, read after it folds: a full member made an
    /// unfiltered reader keeps `all`, a reader made a full member loses
    /// nothing (da-cw9hh).
    pub(super) fn removed(&mut self, op: &Op, removes: Option<Held>) {
        let Some(held) = removes else { return };
        let kept = match op.effect["type"] == "role" {
            true => Self::subject(op).and_then(|k| self.held(k, &op.hlc)),
            false => None,
        };
        let at = (op.endpoint.clone(), op.seq);
        self.removals.push(Removal { at, held, kept });
    }

    /// Every vault key taken whose writer says it saw `op`, folded after it,
    /// must have been a full member still here.
    pub(super) fn vault_key_saw(&mut self, op: &Op) {
        let late: Vec<(String, i64)> = (self.vault_keys.iter())
            .filter(|k| k.saw(&op.endpoint, op.seq) && !self.vault_member(&k.by))
            .map(|k| (k.by.clone(), k.seq))
            .collect();
        let names = (self.vault_names.iter())
            .filter(|n| n.saw(&op.endpoint, op.seq) && !self.vault_member(&n.by))
            .map(|n| (n.by.clone(), n.seq));
        let late: Vec<(String, i64)> = late.into_iter().chain(names.collect::<Vec<_>>()).collect();
        for k in late {
            self.deps_late.entry(k).or_insert_with(|| {
                "its writer says it saw a record after which it was no full member".into()
            });
        }
    }
}

/// An epoch's secret this copy opens.
#[derive(Debug, Clone)]
pub struct VaultSecret {
    pub audience: String,
    pub secret: [u8; 32],
    /// The fold took a record of it, so a copy may write to it; one opened
    /// from the folder alone decrypts and nothing more (§2.2).
    pub accepted: bool,
}

/// A `keys/` file's record (§2.3), once its signature is its endpoint's.
#[derive(Debug, Clone)]
pub struct SignedKey {
    pub endpoint: String,
    pub seq: i64,
    pub hlc: String,
    pub audience: String,
    pub epoch: String,
}

impl SignedKey {
    pub fn place(&self) -> (&str, &str) {
        (&self.hlc, &self.endpoint)
    }

    /// Dated past the clock bound a received op is held for: a newer key
    /// no copy has heard of yet, so no reason to pause a push (vremya).
    pub fn ahead(&self) -> bool {
        crate::db::sync::clock_ahead(&self.hlc, crate::db::sync::now_ms()).is_some()
    }
}

/// `line`, a `keys/` file, as the `vault_key` record of `chain` it is, when
/// its endpoint signed it: else none, an unverified record.
pub fn vault_key_signed(line: &str, chain: &str) -> Option<SignedKey> {
    let op = Op::parse(line.trim()).ok()?;
    let r = &op.effect;
    let ok = op.is_chain() && r["type"] == "vault_key" && r["chain"] == chain;
    (ok && check_signature(line.trim(), &op).is_ok()).then(|| SignedKey {
        audience: r["audience"].as_str().unwrap_or_default().into(),
        epoch: r["epoch"].as_str().unwrap_or_default().into(),
        endpoint: op.endpoint,
        seq: op.seq,
        hlc: op.hlc,
    })
}

/// The secret a `vault_key` record `r` seals to `secret`'s key, when it opens
/// and is the secret of its `public` and `epoch`.
fn open(r: &Value, secret: &SigningKey) -> Option<[u8; 32]> {
    let s = |k: &str| r[k].as_str().unwrap_or_default();
    let opened = open_under(SEALED, secret, s("eph"), s("sealed"))?;
    let opened: [u8; 32] = opened.try_into().ok()?;
    let public = SigningKey::from_bytes(&opened).verifying_key().to_bytes();
    (hex(&public) == s("public") && key_id(&public) == s("epoch")).then_some(opened)
}

impl Db {
    /// A new epoch of `audience` (§2.3), this copy a live full member: a
    /// fresh key pair, its secret sealed to each holder in a record of its
    /// own, written before any bundle uses it. Its id.
    pub fn vault_new_epoch(&self, audience: &str) -> Result<String> {
        let secret = SigningKey::from_bytes(&rand::random());
        let chain = self.sync_chain()?;
        for to in chain.vault_holders(audience) {
            self.vault_seal(&chain.id, audience, &secret, &to)?;
        }
        Ok(key_id(secret.verifying_key().as_bytes()))
    }

    fn vault_seal(&self, chain: &str, audience: &str, secret: &SigningKey, to: &str) -> Result<()> {
        let public = secret.verifying_key().to_bytes();
        let (eph, sealed) =
            seal_under(SEALED, to, &secret.to_bytes()).map_err(DatumError::Other)?;
        let record = json!({
            "type": "vault_key", "v": SEAL_V, "chain": chain, "audience": audience,
            "epoch": key_id(&public), "public": hex(&public),
            "to": to, "eph": eph, "sealed": sealed, "created": system_timestamp().to_rfc3339(),
        });
        self.sync_chain_write(record, true)
    }

    /// Seal each epoch the fold took that this copy, a live full member,
    /// holds to every holder of its audience it is not sealed to yet: a new
    /// holder reads what the folder holds under it (§2.3). How many records.
    pub fn vault_seal_new_holders(&self) -> Result<usize> {
        let chain = self.sync_chain()?;
        if !chain.vault_member(&self.sync_endpoint_id()?) {
            return Ok(0);
        }
        let mut n = 0;
        for (epoch, s) in self.vault_secrets(&[])? {
            let sealed: BTreeSet<&str> = (chain.vault_keys.iter())
                .filter(|k| k.epoch == epoch)
                .map(|k| k.to.as_str())
                .collect();
            let secret = SigningKey::from_bytes(&s.secret);
            for to in chain.vault_holders(&s.audience) {
                if !sealed.contains(to.as_str()) {
                    self.vault_seal(&chain.id, &s.audience, &secret, &to)?;
                    n += 1;
                }
            }
        }
        Ok(n)
    }

    /// The epochs' secrets this copy opens, by id: the records the fold took
    /// sealed to its endpoint or its install's device, then any of `lines`,
    /// `keys/` files, which decrypt and nothing more.
    pub fn vault_secrets(&self, lines: &[String]) -> Result<BTreeMap<String, VaultSecret>> {
        let chain = self.sync_chain()?;
        let ep = endpoint(&self.conn)?;
        let device = device_secret().map(|d| SigningKey::from_bytes(&d));
        let mine = |to: &str| match to == ep.id {
            true => Some(&ep.key),
            false => device
                .as_ref()
                .filter(|d| hex(d.verifying_key().as_bytes()) == to),
        };
        let taken = chain.vault_keys.iter().map(|k| {
            let r = json!({"audience": k.audience, "epoch": k.epoch, "public": k.public,
                "to": k.to, "eph": k.eph, "sealed": k.sealed});
            (r, true)
        });
        let folder = lines.iter().filter_map(|l| Op::parse(l.trim()).ok());
        // A copy holding no chain yet reads its key here alone (§2.2).
        let ours = |op: &Op| !chain.exists() || op.effect["chain"] == chain.id.as_str();
        let folder = folder.filter(|op| op.is_chain() && ours(op));
        let folder = folder.filter(|op| op.effect["type"] == "vault_key");
        let mut out = BTreeMap::new();
        for (r, accepted) in taken.chain(folder.map(|op| (op.effect, false))) {
            let epoch = r["epoch"].as_str().unwrap_or_default().to_string();
            if out.contains_key(&epoch) {
                continue;
            }
            let Some(key) = mine(r["to"].as_str().unwrap_or_default()) else {
                continue;
            };
            if let Some(secret) = open(&r, key) {
                let audience = r["audience"].as_str().unwrap_or_default().into();
                let s = VaultSecret {
                    audience,
                    secret,
                    accepted,
                };
                out.insert(epoch, s);
            }
        }
        Ok(out)
    }

    /// Each `vault_key` record the fold took, as its digest, hex, and its
    /// signed op line: what a copy keeps in the folder's `keys/` (§2.2).
    pub fn vault_key_lines(&self) -> Result<Vec<(String, String)>> {
        let chain = self.sync_chain()?;
        let sql = "SELECT body FROM ops WHERE hid = ?1 AND applied = 1";
        let mut stmt = self.conn.prepare(sql)?;
        let bodies = stmt.query_map(params![CHAIN_HID], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for body in bodies {
            let op = Op::parse(&body?)?;
            if op.effect["type"] == "vault_key" && chain.holds(&op.effect) {
                out.push((hex(&record_digest(&op.effect)), op.body));
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests;
