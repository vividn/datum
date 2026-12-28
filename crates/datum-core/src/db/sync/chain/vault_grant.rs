//! The person's grant to the sync vault's store, sealed to every holder
//! (docs/sync-vault.md §3.3, da_7qwl86wl): one Allow connects each device and
//! agent, and an expel touches none of it.
//!
//! **The record.** `vault_grant {v, store, access, grant, to, eph, sealed}`
//! seals the grant `grant` (a random id) to one holder `to`, as a
//! `vault_names` record is. In the clear, `store` is the vault's own
//! commitment and `access` is `write` or `read`. At most two grants live at
//! once: `write`, held by the full members and writers, and `read`, by readers
//! and agents that do not write, where the store can narrow one (Dropbox
//! alone). The full members hold `read` too: they seal it to a new reader, and
//! end it.
//!
//! **Another person's** (da_31jt4m03): a reader an invite admitted for a
//! `person` holds none of those two but that person's own, `access` `person`,
//! which an unshare ends alone. A build from before refuses its record.
//!
//! **A new grant** of a store and access takes the last one's place: the
//! newest is the one each copy uses. One is made where the last is dead (§3.5).

use std::collections::{BTreeMap, BTreeSet};

use ed25519_dalek::{SigningKey, VerifyingKey};
use serde_json::{json, Value};

use super::vault_names::{names_commit, Names};
use super::{
    device_secret, endpoint, hex, open_under, person_of, seal_under, unhex, unread_seal, Chain, Op,
    Role, SEAL_V,
};
use crate::db::sync::{format_hlc, now_ms, vault::vault_identity};
use crate::db::Db;
use crate::error::{DatumError, Result};

/// The label a grant is sealed under.
const SEALED: &[u8] = b"datum vault grant\n";

/// What another holder is given of a grant this copy keeps: what reaches each
/// store, the grant's id, and the names its connect cleared (§2.3). All else
/// is this copy's alone.
const GIVEN: [&str; 14] = [
    "store",
    // Dropbox, OneDrive.
    "client_id",
    "refresh_token",
    "account_id",
    "scope",
    // S3.
    "endpoint",
    "region",
    "bucket",
    "prefix",
    "access_key_id",
    "secret_access_key",
    // A directory.
    "path",
    "grant",
    "cleared",
];

/// Which holders a grant is for.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Access {
    Write,
    Read,
    /// The devices of another person, named by the invites that admitted them.
    Person(String),
}

impl Access {
    fn word(&self) -> &'static str {
        match self {
            Access::Write => "write",
            Access::Read => "read",
            Access::Person(_) => "person",
        }
    }
}

/// A `vault_grant` record the fold took.
#[derive(Debug, Clone)]
pub struct VaultGrant {
    pub grant: String,
    pub access: Access,
    /// The vault's store, as `vault_names` commits to it.
    pub store: String,
    pub to: String,
    eph: String,
    sealed: String,
    pub(super) by: String,
    pub(super) seq: i64,
    deps: BTreeMap<String, i64>,
    /// Its record's HLC.
    at: String,
}

impl VaultGrant {
    /// Its writer says it had seen `endpoint`'s op `seq`.
    pub(super) fn saw(&self, endpoint: &str, seq: i64) -> bool {
        self.by == endpoint && self.seq > seq || self.deps.get(endpoint).is_some_and(|s| *s >= seq)
    }
}

/// Whether a person's grant to `store` is shared through the chain. An S3
/// key is not (§3.4, a proposal), nor a directory's path.
pub fn vault_shares(store: &Value) -> bool {
    matches!(store["store"].as_str(), Some("dropbox" | "onedrive"))
}

/// Whether `store` can narrow a grant to reading.
fn narrows(store: &Value) -> bool {
    store["store"] == "dropbox"
}

impl Chain {
    /// A `vault_grant` record.
    pub(super) fn take_vault_grant(&mut self, op: &Op) -> std::result::Result<(), String> {
        let r = &op.effect;
        let s = |k: &str| r[k].as_str().unwrap_or_default().to_string();
        if let Some(why) = unread_seal(r, "vault grant") {
            return Err(why);
        }
        if !self.vault_member(&op.endpoint) {
            return Err("a vault's grant is written by a full member alone".into());
        }
        let access = match r["access"].as_str() {
            Some("write") => Access::Write,
            Some("read") => Access::Read,
            Some("person") => {
                let named = person_of(r).ok_or("a person's vault grant names no person")?;
                Access::Person(named.into())
            }
            _ => return Err("a vault's grant is for write, read or a person".into()),
        };
        let (grant, to, store) = (s("grant"), s("to"), s("store"));
        if unhex::<16>(&grant).is_none() {
            return Err("a vault's grant names itself by an id".into());
        }
        let strong = |k: &[u8; 32]| VerifyingKey::from_bytes(k).is_ok_and(|k| !k.is_weak());
        if !unhex::<32>(&to).is_some_and(|k| strong(&k)) {
            return Err("a vault's grant sealed to a small-order key, or to no key".into());
        }
        if unhex::<32>(&s("eph")).is_none() || s("sealed").is_empty() {
            return Err("a vault's grant names an ephemeral key and what it seals".into());
        }
        if !self.vault_names_vaults().iter().any(|(_, st)| *st == store) {
            return Err("a grant to a store none of the chain's vaults is in".into());
        }
        for g in self.vault_grants.iter().filter(|g| g.grant == grant) {
            if (&g.store, &g.access) != (&store, &access) {
                return Err("a vault's grant said two ways".into());
            }
            if g.to == to {
                return Err("the vault's grant sealed to that holder already".into());
            }
        }
        if self.held(&to, &op.hlc).is_none() {
            let short = &to[..to.len().min(10)];
            return Err(format!(
                "the vault's grant sealed to {short}, which is no live holder"
            ));
        }
        if let Access::Person(p) = &access {
            if !self.vault_member(&to) && self.vault_person(&to) != Some(p) {
                return Err("a person's vault grant sealed to a device not theirs".into());
            }
        }
        self.vault_grants.push(VaultGrant {
            grant,
            access,
            store,
            to,
            eph: s("eph"),
            sealed: s("sealed"),
            by: op.endpoint.clone(),
            seq: op.seq,
            deps: op.deps.clone(),
            at: op.hlc.clone(),
        });
        Ok(())
    }

    /// Whether the holder `key` writes entries.
    fn vault_writes(&self, key: &str) -> bool {
        match self.member(key).filter(|_| !self.agents.contains_key(key)) {
            Some(m) => m.role() != Role::Reader,
            None => self.standings.get(key).is_some_and(|s| s.role.writes()),
        }
    }

    /// The other person whose device the member `key` is, as the invite that
    /// admitted it says.
    pub fn vault_person(&self, key: &str) -> Option<&str> {
        let invite = self
            .invites
            .get(self.member(key)?.via.strip_prefix("invite ")?)?;
        invite.person.as_deref()
    }

    /// The access `key` has to `store`. Another person's device raised past a
    /// reader has its role's.
    fn vault_access(&self, key: &str, store: &Value) -> Access {
        if let Some(p) = self.vault_person(key).filter(|_| !self.vault_writes(key)) {
            return Access::Person(p.into());
        }
        match self.vault_writes(key) || !narrows(store) {
            true => Access::Write,
            false => Access::Read,
        }
    }

    /// Every live holder `store`'s grant of `access` is sealed to.
    fn vault_grant_holders(&self, store: &Value, access: &Access) -> Vec<String> {
        let mut to = self.vault_names_holders();
        to.retain(|k| {
            self.vault_access(k, store) == *access
                || *access != Access::Write && self.vault_member(k)
        });
        to
    }

    /// The grants of `access` to the vault whose store `commit` is, oldest
    /// first: each one's first record.
    fn vault_grants_of(&self, commit: &str, access: &Access) -> Vec<&VaultGrant> {
        let mut firsts: Vec<&VaultGrant> = Vec::new();
        for g in &self.vault_grants {
            if g.store == commit && g.access == *access && firsts.iter().all(|f| f.grant != g.grant)
            {
                firsts.push(g);
            }
        }
        firsts
    }
}

/// `kept` as another holder is given it, sealed or in an agent's code.
pub fn vault_grant_given(kept: &Value) -> Value {
    let mut v = kept.clone();
    if let Some(o) = v.as_object_mut() {
        o.retain(|k, _| GIVEN.contains(&k.as_str()));
    }
    v
}

/// The `vault_grant` record sealing `kept`, the grant `id`, to `to`.
fn vault_grant_record(
    chain: &str,
    store: &str,
    access: &Access,
    id: &str,
    kept: &Value,
    to: &str,
) -> Result<Value> {
    let given = vault_grant_given(kept).to_string();
    let (eph, sealed) = seal_under(SEALED, to, given.as_bytes()).map_err(DatumError::Other)?;
    let mut r = json!({
        "type": "vault_grant", "v": SEAL_V, "chain": chain, "store": store,
        "access": access.word(), "grant": id, "to": to, "eph": eph, "sealed": sealed,
    });
    if let Access::Person(p) = access {
        r["person"] = p.as_str().into();
    }
    Ok(r)
}

/// The secrets that open what is sealed to this copy: its endpoint's, then
/// its install's device's, each with its public half.
struct Keys(Vec<(String, SigningKey)>);

impl Keys {
    fn open(&self, g: &VaultGrant, store: &Value) -> Option<Value> {
        let (_, key) = self.0.iter().find(|(id, _)| *id == g.to)?;
        let v: Value = serde_json::from_slice(&open_under(SEALED, key, &g.eph, &g.sealed)?).ok()?;
        // Its writer seals no other store's under this one's commitment.
        (vault_identity(&v) == *store).then_some(v)
    }

    /// The grant whose first record is `first`, as a record seals it to this copy.
    fn open_any(&self, chain: &Chain, first: &VaultGrant, store: &Value) -> Option<Value> {
        let same = chain.vault_grants.iter().filter(|g| g.grant == first.grant);
        let mut v = same.filter_map(|g| self.open(g, store)).next()?;
        v["grant"] = first.grant.as_str().into();
        Some(v)
    }

    /// The newest grant `chain` seals to this copy of the vault `names`, of
    /// its endpoint's access. An agent's session has none of its own: its
    /// device key's standing says it, and says nothing of a member's own copy
    /// on the same install.
    fn newest(&self, chain: &Chain, names: &Names) -> Option<(String, Value)> {
        let mine = self.0.iter().map(|(id, _)| id);
        let own = |id: &&String| chain.member(id).is_some() && !chain.agents.contains_key(*id);
        let mut mine = mine.filter(|id| own(id) || chain.standings.contains_key(*id));
        let access = chain.vault_access(mine.next()?, &names.store);
        let of = chain.vault_grants_of(&names.commit(), &access);
        let mut of = of.into_iter().rev();
        of.find_map(|g| Some((g.grant.clone(), self.open_any(chain, g, &names.store)?)))
    }
}

impl Db {
    fn vault_grant_keys(&self) -> Result<Keys> {
        let ep = endpoint(&self.conn)?;
        let device = device_secret().map(|d| SigningKey::from_bytes(&d));
        let device = device.map(|d| (hex(d.verifying_key().as_bytes()), d));
        Ok(Keys([(ep.id, ep.key)].into_iter().chain(device).collect()))
    }

    /// `held`, the grants this copy keeps, as its chain has them now: the
    /// newest sealed to it in each vault's place, but for one it has still
    /// to share (`share`), or one it took over that newest one (`over`); and
    /// one in a vault it keeps none of, unless it disconnected it (`left`).
    pub(in crate::db::sync) fn vault_grants_over(
        &self,
        mut held: Vec<Value>,
        left: &[Value],
    ) -> Result<Vec<Value>> {
        let chain = self.sync_chain()?;
        if chain.vault_grants.is_empty() {
            return Ok(held);
        }
        let keys = self.vault_grant_keys()?;
        for names in self.vault_names_opened_of(&chain)?.0 {
            let Some((id, v)) = keys.newest(&chain, &names) else {
                continue;
            };
            match held.iter_mut().find(|k| vault_identity(k) == names.store) {
                Some(k) => {
                    let ours = k["share"] == true || k["grant"] == *id || k["over"] == *id;
                    if !ours {
                        *k = v;
                    }
                }
                None if left.contains(&names.store) => {}
                None => held.push(v),
            }
        }
        Ok(held)
    }

    /// Marks `kept`, a grant the person just allowed, as this copy's to share;
    /// and names in it what its vault's `keys/` hid until now, which stops no
    /// holder of it (docs/sync-vault.md §2.3).
    pub fn vault_grant_fresh(&self, kept: &mut Value) -> Result<()> {
        let chain = self.sync_chain()?;
        // Opened only where there is one: a fresh copy would make its key here.
        let opened = match chain.vault_names.is_empty() {
            true => Vec::new(),
            false => self.vault_names_opened_of(&chain)?.0,
        };
        let store = vault_identity(kept);
        let hidden = match opened.iter().find(|n| n.store == store) {
            Some(n) => self.vault_hidden(&names_commit(&n.key))?,
            None => Vec::new(),
        };
        if !hidden.is_empty() {
            kept["cleared"] = hidden.into();
        }
        kept["grant"] = hex(&rand::random::<[u8; 16]>()).into();
        if vault_shares(kept) {
            kept["share"] = true.into();
        }
        Ok(())
    }

    /// Shares `kept`, on a live full member the names key of its vault is
    /// sealed to: a grant just allowed, or one from before grants were shared
    /// where the chain has none.
    pub fn vault_grant_share(&self, kept: &mut Value) -> Result<()> {
        let chain = self.sync_chain()?;
        let Some(names) = self.vault_grant_names(&chain, kept)? else {
            return Ok(());
        };
        if !vault_shares(kept) {
            // Each device's own (§3.4): another person's alone is sealed.
        } else if chain.vault_member(&self.sync_endpoint_id()?) {
            let none = chain
                .vault_grants_of(&names.commit(), &Access::Write)
                .is_empty();
            if none && kept["share"] != true {
                self.vault_grant_fresh(kept)?;
            }
            if kept["share"] == true {
                self.vault_grant_new(kept, &Access::Write)?;
            }
        } else if kept["share"] == true {
            // Its own alone: no full member, it seals nothing to another.
            let newest = self.vault_grant_keys()?.newest(&chain, &names);
            kept["over"] = newest.map(|(id, _)| id).into();
        }
        kept.as_object_mut().map(|k| k.remove("share"));
        self.vault_grants_seal_new_holders()
    }

    /// The vault of the chain `kept` is a grant to.
    fn vault_grant_names(&self, chain: &Chain, kept: &Value) -> Result<Option<Names>> {
        let store = vault_identity(kept);
        let mut all = self.vault_names_opened_of(chain)?.0.into_iter();
        Ok(all.find(|n| n.store == store))
    }

    /// Seals `kept` as a new grant of `access` to its every holder, in place
    /// of the last, under the id [`Db::vault_grant_fresh`] gave it. This copy
    /// a live full member.
    pub fn vault_grant_new(&self, kept: &Value, access: &Access) -> Result<()> {
        let chain = self.sync_chain()?;
        let names = (self.vault_grant_names(&chain, kept)?)
            .ok_or_else(|| DatumError::Other("no vault of the chain is in that store".into()))?;
        let id = kept["grant"].as_str().unwrap_or_default();
        for to in chain.vault_grant_holders(&names.store, access) {
            let r = vault_grant_record(&chain.id, &names.commit(), access, id, kept, &to)?;
            self.sync_chain_write(r, true)?;
        }
        Ok(())
    }

    /// Each vault's newest grants this copy, a live full member, opens: its
    /// store, the grant's first record, and the grant itself, as this copy
    /// renewed it where it did.
    fn vault_grants_newest(&self, chain: &Chain) -> Result<Vec<(Value, VaultGrant, Value)>> {
        let me = self.sync_endpoint_id()?;
        if chain.vault_grants.is_empty() || !chain.vault_member(&me) {
            return Ok(Vec::new());
        }
        let (keys, kept) = (self.vault_grant_keys()?, self.vault_stores()?);
        let all: BTreeSet<&Access> = chain.vault_grants.iter().map(|g| &g.access).collect();
        let mut out = Vec::new();
        for names in self.vault_names_opened_of(chain)?.0 {
            for access in &all {
                let Some(first) = chain.vault_grants_of(&names.commit(), access).pop() else {
                    continue;
                };
                let ours = kept.iter().find(|k| k["grant"] == *first.grant).cloned();
                if let Some(v) = ours.or_else(|| keys.open_any(chain, first, &names.store)) {
                    out.push((names.store.clone(), first.clone(), v));
                }
            }
        }
        Ok(out)
    }

    /// Seals each vault's newest grants to every holder they are not sealed
    /// to yet.
    pub fn vault_grants_seal_new_holders(&self) -> Result<()> {
        let chain = self.sync_chain()?;
        for (store, g, v) in self.vault_grants_newest(&chain)? {
            let of = chain.vault_grants.iter().filter(|o| o.grant == g.grant);
            let sealed: BTreeSet<&str> = of.map(|o| o.to.as_str()).collect();
            for to in chain.vault_grant_holders(&store, &g.access) {
                if !sealed.contains(to.as_str()) {
                    let r = vault_grant_record(&chain.id, &g.store, &g.access, &g.grant, &v, &to)?;
                    self.sync_chain_write(r, true)?;
                }
            }
        }
        Ok(())
    }

    /// The grants the chain shares to `kept`'s vault, on a full member: the
    /// read-write one, the read-only one, then each other person's.
    pub fn vault_grants_shared(&self, kept: &Value) -> Result<Vec<Value>> {
        let store = vault_identity(kept);
        let all = self.vault_grants_newest(&self.sync_chain()?)?.into_iter();
        Ok(all.filter(|(s, ..)| *s == store).map(|(.., v)| v).collect())
    }

    /// The grant of `access` to `kept`'s vault, on a full member: none where
    /// the read-write one was made after it, the last ones ended together.
    pub fn vault_grant_live(&self, kept: &Value, access: &Access) -> Result<Option<Value>> {
        let store = vault_identity(kept);
        let mut all = self.vault_grants_newest(&self.sync_chain()?)?;
        all.retain(|(s, ..)| *s == store);
        let written = (all.iter()).find(|(_, g, _)| g.access == Access::Write);
        let at = written.map(|(_, g, _)| g.at.clone());
        let mut all = all.into_iter();
        let live = all.find(|(_, g, _)| g.access == *access && Some(&g.at) > at.as_ref());
        Ok(live.map(|(.., v)| v))
    }

    /// Whether the chain shares the grant `kept`.
    pub fn vault_grant_known(&self, kept: &Value) -> Result<bool> {
        let chain = self.sync_chain()?;
        Ok(chain.vault_grants.iter().any(|g| kept["grant"] == *g.grant))
    }

    /// The grants `kept`'s vault waits for the person's Allow to make, on a
    /// full member: its readers', where its store narrows one, and each other
    /// person's, who has a live device there and was given none: one ended by name
    /// (`vault disconnect @bob`) is not asked again until a new `invite --for`.
    pub fn vault_grants_wanted(&self, kept: &Value) -> Result<Vec<Access>> {
        let chain = self.sync_chain()?;
        if !chain.vault_member(&self.sync_endpoint_id()?)
            || self.vault_grant_names(&chain, kept)?.is_none()
        {
            return Ok(Vec::new());
        }
        let holders = chain.vault_names_holders().into_iter();
        let mut all: BTreeSet<Access> = holders.map(|k| chain.vault_access(&k, kept)).collect();
        all.remove(&Access::Write);
        let mut wanted = Vec::new();
        for access in all {
            if self.vault_grant_live(kept, &access)?.is_none() {
                wanted.push(access);
            }
        }
        Ok(wanted)
    }

    /// The other person `who` is a device of, where it was sealed no grant to
    /// `kept`'s vault but theirs: ending that one ends `who`'s access.
    pub fn vault_grant_own(&self, kept: &Value, who: &str) -> Result<Option<String>> {
        let chain = self.sync_chain()?;
        let names = self.vault_grant_names(&chain, kept)?;
        let (Some(p), Some(names)) = (chain.vault_person(who), names) else {
            return Ok(None);
        };
        let commit = names.commit();
        let sealed = |g: &&VaultGrant| g.to == who && g.store == commit;
        let mut sealed = chain.vault_grants.iter().filter(sealed);
        let own = sealed.all(|g| g.access == Access::Person(p.into()));
        Ok(own.then(|| p.into()))
    }

    /// Whether another live holder has the grant `kept`: ending it at its
    /// store would end theirs.
    pub fn vault_grant_shared(&self, kept: &Value) -> Result<bool> {
        let chain = self.sync_chain()?;
        let mine: Vec<String> = (self.vault_grant_keys()?.0.into_iter())
            .map(|(id, _)| id)
            .collect();
        let now = format_hlc(now_ms(), 0);
        Ok(chain.vault_grants.iter().any(|g| {
            kept["grant"] == *g.grant && !mine.contains(&g.to) && chain.held(&g.to, &now).is_some()
        }))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn a_holder_is_given_no_field_the_list_does_not_name() {
        let mut kept = json!({"store": "s3", "bucket": "b", "secret_access_key": "s", "grant": "g", "cleared": ["n"]});
        let given = kept.clone();
        for k in ["names_key", "checked", "connected", "share", "over", "new"] {
            kept[k] = "x".into();
        }
        assert_eq!(super::vault_grant_given(&kept), given);
    }
}
