//! A device's admission by its account (da_6t1l0ltg, docs/sync-vault.md
//! §1.8): a device signed in by passkey admits itself, no member online.
//!
//! `admit {endpoint, label, via: "account", sig}` is the endpoint's own op,
//! so its consent, and `sig` an admin's signature over the record: the
//! account key the PRF output derives, a chain made signed in listing it
//! among its admins (vividn, 2026-12-17: «The passkey alone should be enough
//! to join the chain»). Its being an admin is the delegation, so an open
//! chain, which has none, admits no one so. The fold takes it only:
//!
//! - in a locked chain, signed by an admin at the record's place;
//! - for an endpoint the chain never listed: a revoked, purged or departed
//!   one comes back only by a member's invite;
//! - as a writer of any entry, unfiltered, which writes ops and no
//!   membership: it admits, revokes and seals no one (`Chain::acts`), so it
//!   admits no agent either. An agent holds no passkey, and its admission
//!   stays a member's (§4.1).
//!
//! The record names its chain and endpoint, so it is replayed into no other
//! chain, nor for another endpoint, and an endpoint revoked after it stays
//! out. Its writer dates it as it likes, so one dated before its key was
//! removed as an admin would fold as an admin's: the whole fold refuses an
//! account's admission signed by a key it has removed and not added again
//! ([`Chain::account_admit_voided`]). So rotating the account (a new
//! passkey added, the old one removed) cuts every device the old one
//! admitted, which a member's invite brings back.

use chrono::Utc;
use serde_json::json;

use super::REFUSES;
use super::{
    approved, ed25519_admin_key, hlc_time, label_problem, record_digest, sign_ed25519, Chain, Op,
    Role,
};
use crate::db::Db;
use crate::error::{DatumError, Result};

/// Said when a copy whose own account admission the chain refuses is asked
/// to write (da_6t1l0ltg): its passkey's key was removed as an admin.
pub(crate) const SIGN_IN_AGAIN: &str =
    "this copy's sign-in to its sync chain was revoked: its passkey is \
     no longer the chain's admin. Sign in again with your passkey (`DATUM_ACCOUNT`) at the next \
     `datum sync`, or have a member invite it";

/// An account's admission's `via`.
pub const ACCOUNT: &str = "account";

impl Chain {
    /// An `admit` whose `via` is the account. Judged before it is seen, as
    /// a claim is: another endpoint's copy of it, dated first, keeps its own
    /// endpoint out neither.
    /// Its endpoint's own admission refused is noted (`account_refused`),
    /// so that copy refuses its writes in words and signs in again.
    pub(super) fn admit_by_account(&mut self, op: &Op) -> std::result::Result<(), String> {
        if op.effect["endpoint"] != op.endpoint.as_str() {
            return Err("an account's admission is its endpoint's own op".into());
        }
        let done = self.account_admits(op);
        if done.is_ok() {
            self.account_refused.remove(&op.endpoint);
        } else {
            self.account_refused.insert(op.endpoint.clone());
        }
        done
    }

    fn account_admits(&mut self, op: &Op) -> std::result::Result<(), String> {
        let r = &op.effect;
        let endpoint = op.endpoint.as_str();
        if !self.exists() || r["chain"] != self.id.as_str() {
            return Err("an admission to another sync chain".into());
        }
        if let Some(w) = self.dissolved() {
            return Err(format!(
                "the sync chain was dissolved by a purge ({})",
                hlc_time(&w.hlc)
            ));
        }
        self.late_for(op)
            .map_err(|why| format!("its writer is {why}"))?;
        let label = r["label"].as_str().unwrap_or_default();
        if let Some(why) = label_problem(label) {
            return Err(why);
        }
        if self.is_open() {
            return Err("an account admits a device only in a chain with an admin".into());
        }
        // An agent's copy is admitted by its standing alone (§4.1).
        if self.claims.contains_key(endpoint) {
            return Err("an agent's copy: its standing admits it, never an account".into());
        }
        if self.member(endpoint).is_some() {
            return Err(
                "an endpoint the chain admitted before: it comes back by a member's invite".into(),
            );
        }
        approved(&self.admins, r, &record_digest(r))?;
        self.admit(endpoint, label, &op.hlc, ACCOUNT, Role::Writer, None, true)
    }

    /// Why the whole fold refuses `op`, an account's admission, if it does:
    /// signed by an admin key it removed and did not add again.
    pub(super) fn account_admit_voided(&self, op: &Op) -> Option<String> {
        let (r, d) = (&op.effect, record_digest(&op.effect));
        let removed = approved(&self.removed_admins, r, &d).is_ok();
        (removed && approved(&self.admins, r, &d).is_err())
            .then(|| "an account's admission signed by an admin key since removed".into())
    }
}

impl Db {
    /// Admit this copy to the chain it is joining by its account's sign-in
    /// (a pending join holding the account's pages, §1.8), or to which its
    /// own admission was refused, by the account key `sign`, where that key
    /// is one of the chain's admins: whether it did. Never an agent's copy:
    /// its device holds a standing. The pending join is over once it has.
    /// One the fold refuses writes nothing, and the exchange goes on waiting.
    pub fn sync_account_admit(&self, sign: &[u8; 32]) -> Result<bool> {
        let chain = self.sync_chain()?;
        let me = self.sync_endpoint_id()?;
        let join = self.sync_join_pending()?;
        let signing_in = join
            .as_ref()
            .is_some_and(|j| j.vault.is_some() && j.chain.as_deref() == Some(&chain.id));
        let agent = crate::db::sync::device_id().is_some_and(|d| chain.standings.contains_key(&d));
        let admin = ed25519_admin_key(sign);
        if !chain.exists()
            || !(signing_in || chain.account_refused.contains(&me))
            || agent
            || chain.member(&me).is_some()
            || !chain.admins.iter().any(|a| a.key == admin)
        {
            return Ok(false);
        }
        let label = join
            .and_then(|j| j.label)
            .filter(|l| label_problem(l).is_none());
        let mut record = json!({
            "type": "admit", "chain": chain.id, "endpoint": me,
            "label": label.as_deref().unwrap_or("signed in by passkey"),
            "via": ACCOUNT, "created": Utc::now().to_rfc3339(),
        });
        record["sig"] = sign_ed25519(&record, sign).into();
        match self.sync_chain_write(record, true) {
            Err(DatumError::Other(why)) if why.starts_with(REFUSES) => return Ok(false),
            done => done?,
        }
        self.sync_join_clear()?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};

    use super::super::{ed25519_admin_key, sign_ed25519, Chain, Op, Role, CHAIN_HID};

    /// The chain `ops` fold to with `rec` added, `by` at second `t`, signed
    /// by `admin` where given: why the fold refused it, if it did.
    fn add(
        ops: &mut Vec<Op>,
        by: &str,
        t: u32,
        mut rec: Value,
        admin: Option<&[u8; 32]>,
    ) -> Option<String> {
        rec["chain"] = "c1".into();
        if let Some(admin) = admin {
            rec["sig"] = sign_ed25519(&rec, admin).into();
        }
        let seq = ops.iter().filter(|o| o.endpoint == by).count() + 1;
        let op = json!({
            "endpoint": by, "seq": seq, "hlc": format!("2026-12-17T00:00:{t:02}.000Z/0000"),
            "hid": CHAIN_HID, "slug": CHAIN_HID, "kind": "chain", "effect": rec, "sig": "",
        });
        ops.push(Op::parse(&op.to_string()).unwrap());
        Chain::fold(ops.clone())
            .rejected
            .get(&(by.into(), seq as i64))
            .cloned()
    }

    fn admit(who: &str) -> Value {
        json!({"type": "admit", "endpoint": who, "label": "phone", "via": "account"})
    }

    /// da_6t1l0ltg: a device admits itself by the account key, an admin, as
    /// a writer that admits no one; never in an open chain, never by another
    /// key or for another endpoint, never an endpoint the chain listed
    /// before; and the account's rotation voids it, however it is dated.
    #[test]
    fn a_device_admits_itself_by_an_admin_account_key_as_a_writer_alone() {
        let (account, other, next) = ([7u8; 32], [8u8; 32], [9u8; 32]);
        let [a, b, c] = ["a1", "b2", "c3"].map(|h| h.repeat(32));
        let key = ed25519_admin_key(&account);
        let genesis = |admins: Value| json!({"type": "genesis", "admins": admins, "label": "a"});

        let mut open = Vec::new();
        add(&mut open, &a, 1, genesis(json!([])), None);
        let why = add(&mut open, &b, 2, admit(&b), Some(&account)).unwrap();
        assert!(why.contains("only in a chain with an admin"), "{why}");

        let mut ops = Vec::new();
        let admins = json!([{"key": key, "label": "account"}]);
        add(&mut ops, &a, 1, genesis(admins), Some(&account));
        let why = add(&mut ops, &b, 2, admit(&b), Some(&other)).unwrap();
        assert!(why.contains("not signed by an admin"), "{why}");
        // Another endpoint's copy of b's admission, dated first, is refused
        // and keeps b out neither.
        let why = add(&mut ops, &c, 3, admit(&b), Some(&account)).unwrap();
        assert!(why.contains("its endpoint's own op"), "{why}");
        assert_eq!(add(&mut ops, &b, 4, admit(&b), Some(&account)), None);
        let chain = Chain::fold(ops.clone());
        let m = chain.member(&b).unwrap();
        assert_eq!(
            (m.role(), m.via.as_str(), m.any_entry()),
            (Role::Writer, "account", true)
        );
        // It writes no membership: no invite, so no agent's admission.
        let invite = json!({"type": "invite", "invite_id": "i", "secret_hash": "h",
            "expires": "2099-01-01T00:00:00Z", "caps": {"role": "writer"}});
        assert!(add(&mut ops, &b, 5, invite, Some(&account)).is_some());

        // Revoked, it does not admit itself again.
        let revoke = json!({"type": "revoke", "endpoint": b});
        assert_eq!(add(&mut ops, &a, 6, revoke, Some(&account)), None);
        let mut again = admit(&b);
        again["created"] = "again".into();
        let why = add(&mut ops, &b, 7, again, Some(&account)).unwrap();
        assert!(why.contains("admitted before"), "{why}");

        // Rotated: a new key added, the old removed. c's admission by the
        // old one, dated before the removal, is voided, in every pass.
        let added = json!({"type": "add_admin", "key": ed25519_admin_key(&next), "label": "new"});
        assert_eq!(add(&mut ops, &a, 8, added, Some(&account)), None);
        assert_eq!(add(&mut ops, &c, 9, admit(&c), Some(&account)), None);
        let removed = json!({"type": "remove_admin", "key": key});
        assert_eq!(add(&mut ops, &a, 20, removed, Some(&next)), None);
        let chain = Chain::fold(ops.clone());
        assert!(chain.member(&c).is_none());
        // Noted, so c's copy refuses its writes in words.
        assert!(chain.account_refused.contains(&c));
        let mut late = admit(&c);
        late["created"] = "backdated".into();
        let why = add(&mut ops, &c, 10, late, Some(&account)).unwrap();
        assert!(why.contains("since removed"), "{why}");
        // The new key admits it.
        let mut fresh = admit(&c);
        fresh["created"] = "after".into();
        assert_eq!(add(&mut ops, &c, 21, fresh, Some(&next)), None);
        assert!(!Chain::fold(ops.clone()).account_refused.contains(&c));
    }

    /// The agent bound (vremya on #2644): an agent's copy, its endpoint
    /// claimed under a standing, is never admitted by an account, though an
    /// admin key signs it, whether its standing admitted it or not.
    #[test]
    fn an_agents_claimed_endpoint_is_never_admitted_by_an_account() {
        let account = [7u8; 32];
        let [a, x, y] = ["a1", "e5", "f6"].map(|h| h.repeat(32));
        let device = |d: u8| {
            crate::db::sync::hex(
                ed25519_dalek::SigningKey::from_bytes(&[d; 32])
                    .verifying_key()
                    .as_bytes(),
            )
        };
        let mut ops = Vec::new();
        let admins = json!([{"key": ed25519_admin_key(&account), "label": "account"}]);
        let genesis = json!({"type": "genesis", "admins": admins, "label": "a"});
        add(&mut ops, &a, 1, genesis, Some(&account));
        let standing = json!({"type": "standing", "device": device(21),
            "caps": {"role": "writer"}, "label": "agent"});
        assert_eq!(add(&mut ops, &a, 2, standing, Some(&account)), None);
        // x claims the standing, a session of the agent; y claims a device
        // with no standing, so no member, its claim held all the same.
        for (who, d, t) in [(&x, 21, 3), (&y, 22, 4)] {
            let (device_key, device_sig) = super::super::bind_device(&[d; 32], "c1", who);
            let claim = json!({"type": "claim", "endpoint": who,
                "device_key": device_key, "device_sig": device_sig});
            add(&mut ops, who, t, claim, None);
        }
        assert!(Chain::fold(ops.clone()).member(&x).is_some());
        assert!(Chain::fold(ops.clone()).member(&y).is_none());
        for (who, t) in [(&x, 5), (&y, 6)] {
            let why = add(&mut ops, who, t, admit(who), Some(&account)).unwrap();
            assert!(why.contains("an agent's copy"), "{why}");
        }
        let chain = Chain::fold(ops);
        assert!(chain.member(&y).is_none());
        assert!(chain.member(&x).unwrap().via.starts_with("session "));
    }
}
