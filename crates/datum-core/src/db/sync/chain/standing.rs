//! The standing admission (da-zkwiu): a device's code, which admits each
//! fresh copy of it by its device key, a session (docs/sync-vault.md §4.2).
//!
//! `standing {device, caps, label, expires?}` is an admin act as a revoke
//! is, until `expires` or a `revoke_standing`; a later one for the same
//! device replaces it. A copy joins by it in one record (da-tkbtu):
//!
//! - `claim {endpoint, device_key, device_sig}`, the endpoint's own op, so
//!   its consent: the device's key signs for the endpoint ([`bind_device`]),
//!   which the device's key does for any endpoint id it is shown, and the
//!   endpoint's own signature says it agreed. Another's copy of it is
//!   refused, and refused before it is seen, so a copy backdated before it
//!   keeps it out neither. It admits its endpoint as a session, with no
//!   member online: sessions retire none of each other. A copy made afresh
//!   needs a new endpoint (two copies with one key would number their ops
//!   from one seq), and is still one device.
//! - `revoke_standing {device, sessions: {endpoint: seq}}` names the
//!   sessions it lets stand and to which seq, so no claim dated before it
//!   escapes it; one with no `sessions` is from before them.
//! - `admit {endpoint, label, via: "standing"}`, a live member's, from
//!   before sessions: it vouches for a session, and admits none a claim did not.
//!
//! A standing admission makes its device an agent, and an agent is never
//! an admin (`Chain.agents`, `Chain::agent_refuses`): one offered for a person's
//! own device would inherit that rule.
//!
//! An agent that writes is a writer, in every chain (da-10145): it changes
//! only the entries it created. Only its standing grants it more, any-entry
//! scope (`caps.any_entry`, or a `member` role, which carries it): it changes
//! any entry its fields take, and its filter stays. The standing's writer
//! grants it, a member and no agent; it ends when that writer or the agent
//! leaves or is expelled, and no re-admission brings it back.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use rusqlite::params;
use serde_json::{json, Value};

use super::{bind_device, bound_device, expired, hlc_time, role_of};
use super::{check_signature, Chain, Filter, Member, Role};
use crate::db::sync::Op;
use crate::db::sync::{clock_ahead, format_hlc, now_ms, unhex};
use crate::db::Db;
use crate::error::{DatumError, Result};
use crate::time::system_now;

/// What a dialer carries where an invite's secret goes to be admitted by
/// its device's standing admission (da-zkwiu): then, a line each, every op
/// it has signed up to its own claim ([`Db::sync_standing_claim`]).
pub const STANDING: &str = "standing:";

/// The fix said where an agent's code is refused as revoked or expired, or
/// is no code (da-esct2): only its person makes another.
pub const NEW_CODE: &str = "its person makes a new one in datum.day's Sync, Integrate with AI";

/// Why another endpoint's copy of a claim is refused (da-tkbtu).
const NOT_OWN: &str = "a standing claim is its endpoint's own op";

/// A reader writes nothing, so a redeemer holding entries of its own may
/// not join as one: its fold would hide them (da-tti3w).
pub(super) fn reader_holds(role: Role, label: &str, holds: u64) -> Result<()> {
    if role != Role::Reader || holds == 0 {
        return Ok(());
    }
    let entries = if holds == 1 { "entry" } else { "entries" };
    Err(DatumError::Other(format!(
        "{label} holds {holds} {entries} of its own; a reader writes nothing, so joining \
         as one would hide them. Join from a fresh database (`--db`), or ask for a \
         member invite"
    )))
}

/// An agent's role: a member only with any-entry scope, unfiltered; any other
/// that writes, a writer (da-10145).
pub(super) fn agent_role(role: Role, any_entry: bool) -> Role {
    match role {
        Role::Member if !any_entry => Role::Writer,
        r => r,
    }
}

/// A `standing` record (da-zkwiu): what its device's endpoints are
/// admitted as, until when, and since when it admits none.
#[derive(Debug, Clone)]
pub struct Standing {
    pub label: String,
    pub role: Role,
    pub filter: Option<Filter>,
    /// The endpoint that granted it any-entry scope (da-10145), while the
    /// grant stands.
    pub any_entry: Option<String>,
    pub expires: Option<String>,
    pub hlc: String,
    pub revoked: Option<String>,
    /// Each session the revokes naming sessions all name, and the seq it
    /// stands to (§4.2); none while no such revoke is held.
    pub sessions: Option<BTreeMap<String, i64>>,
    /// A revoke naming no sessions is held, from before them: no claim
    /// admits a session after it, whatever else is held.
    pub(super) whole: bool,
    /// It has admitted an endpoint: a notice of a new device is told once
    /// per standing record (da-w27bp).
    pub(super) admitted: bool,
}

/// The Ed25519 key of an admin key, a key file's or a passkey's: an agent's
/// device key signs as either (da-ebxg5).
fn ed25519_of(key: &str) -> Option<[u8; 32]> {
    match super::AdminKey::parse(key).ok()? {
        super::AdminKey::Ed25519(k) | super::AdminKey::PasskeyEd25519(k) => Some(k.to_bytes()),
        super::AdminKey::Es256(_) => None,
    }
}

impl Chain {
    /// The standing admission that admitted `endpoint`, if it is an agent's
    /// copy (da-ebxg5).
    pub fn agent(&self, endpoint: &str) -> Option<&Standing> {
        self.standings.get(self.agents.get(endpoint)?)
    }

    /// When the standing `endpoint` is a session of expired, if it has by this
    /// copy's clock.
    pub fn lapsed(&self, endpoint: &str) -> Option<&str> {
        let e = self.agent(endpoint)?.expires.as_deref()?;
        expired(&format_hlc(now_ms(), 0), e).then_some(e)
    }

    /// Every endpoint `device`'s standing admitted, its sessions (§4.2).
    pub fn sessions<'a>(&'a self, device: &'a str) -> impl Iterator<Item = &'a super::Member> {
        let of = move |m: &&super::Member| {
            self.agents.get(&m.endpoint).map(String::as_str) == Some(device)
        };
        self.members.iter().filter(of)
    }

    /// Why `op`, a record of `kind` not about its writer alone, is refused as
    /// an agent's (da-ebxg5). An agent is never an admin (vividn, 2026-11-13:
    /// «the agent tokens should never be able to get admin rights»): no admin
    /// is its key (a standing's device key, or the endpoint of a copy one
    /// admitted), its copy adds none, and with no admin it writes no act one
    /// would sign but a `message`, so it invites no sidekick to add one.
    /// Its copy is one for good, whatever it describes or is admitted by since.
    pub(super) fn agent_refuses(
        &self,
        op: &Op,
        kind: &str,
        message: bool,
    ) -> std::result::Result<(), String> {
        let key = ed25519_of(op.effect["key"].as_str().unwrap_or_default());
        let mut agents = self.standings.keys().chain(self.agents.keys());
        if kind == "add_admin" && key.is_some_and(|k| agents.any(|a| unhex::<32>(a) == Some(k))) {
            return Err("an agent's key, and an agent is never an admin".into());
        }
        if self.agents.contains_key(&op.endpoint)
            && (kind == "add_admin" || self.is_open() && !message)
        {
            return Err(
                "an agent's copy, and an agent is never an admin: it adds none, and in a \
                        chain with no admin writes no act an admin would sign"
                    .into(),
            );
        }
        Ok(())
    }

    /// A `standing` record: its device's endpoints are admitted from here on.
    pub(super) fn take_standing(&mut self, op: &Op) -> std::result::Result<(), String> {
        let r = &op.effect;
        let s = |k: &str| r[k].as_str().unwrap_or_default().to_string();
        let device = s("device");
        if unhex::<32>(&device).is_none() {
            return Err("a standing admission names a device key".into());
        }
        // An agent is never an admin (da-ebxg5).
        if self
            .admins
            .iter()
            .any(|a| ed25519_of(&a.key) == unhex::<32>(&device))
        {
            return Err("an admin's key: an agent is never an admin".into());
        }
        let role = role_of(&r["caps"]["role"])?;
        let filter = Filter::parse(&r["caps"], role)?;
        let any_entry = match (role, &r["caps"]["any_entry"]) {
            (Role::Member, Value::Null | Value::Bool(true)) => true,
            (Role::Writer, Value::Bool(true)) => true,
            (_, Value::Null | Value::Bool(false)) => false,
            _ => return Err("any-entry scope is a writer's, true or false".into()),
        };
        // Its own person grants it, never an agent (da-10145); a writer or
        // reader writes no standing at all (`Chain::acts`).
        if any_entry && self.agents.contains_key(&op.endpoint) {
            return Err("an agent's copy grants no agent any-entry scope".into());
        }
        let expires = match r.get("expires").filter(|e| !e.is_null()) {
            None => None,
            Some(e) => match e.as_str().map(DateTime::parse_from_rfc3339) {
                Some(Ok(_)) => e.as_str().map(Into::into),
                _ => return Err("a standing admission expires at an RFC 3339 time".into()),
            },
        };
        let label = s("label");
        let hlc = op.hlc.clone();
        let st = Standing {
            label,
            role,
            filter,
            any_entry: any_entry.then(|| op.endpoint.clone()),
            expires,
            hlc,
            revoked: None,
            sessions: None,
            whole: false,
            admitted: false,
        };
        self.standings.insert(device, st);
        Ok(())
    }

    /// Whether `op`, a `revoke_standing` naming sessions, is dated past its
    /// standing's expiry: any full member writes it then (§4.2).
    pub(super) fn ends_expired(&self, op: &Op) -> bool {
        let st = self
            .standings
            .get(op.effect["device"].as_str().unwrap_or_default());
        let past = st
            .and_then(|s| s.expires.as_deref())
            .is_some_and(|e| expired(&op.hlc, e));
        // A full member's alone: an agent's falls to the admin's rule.
        past && op.effect["sessions"].is_object() && self.vault_member(&op.endpoint)
    }

    /// A `revoke_standing` record: its device's standing admission admits
    /// no one from here on. One naming `sessions {endpoint: seq}` (§4.2) cuts
    /// every session of the device: a named one past its seq, any other
    /// whole. Of several, a session counts only where every one names it, to
    /// the lowest seq any gives, whatever their order. One naming none, from
    /// before sessions, cuts whole only the sessions no member's admit
    /// vouched for before it, retires each vouched one another's vouch
    /// superseded where that vouch was dated (the old rule, da_z6h7cw1d),
    /// and no claim after it admits, whichever of the two kinds is dated first.
    pub(super) fn revoke_standing(&mut self, op: &Op) -> std::result::Result<(), String> {
        let device = op.effect["device"].as_str().unwrap_or_default();
        let st = (self.standings.get_mut(device)).ok_or("no standing admission for that device")?;
        let named = match op.effect.get("sessions").filter(|s| !s.is_null()) {
            None if st.whole => return Err("its standing admission is revoked already".into()),
            None => {
                st.whole = true;
                None
            }
            Some(v) => {
                let named = v
                    .as_object()
                    .ok_or("a revoke's sessions are {endpoint: seq}")?;
                let named = named.iter().map(|(e, n)| Some((e.clone(), n.as_i64()?)));
                let named: Option<BTreeMap<String, i64>> = named.collect();
                Some(named.ok_or("a session's head is a count of its ops")?)
            }
        };
        let at = st.revoked.get_or_insert_with(|| op.hlc.clone()).clone();
        if let Some(named) = &named {
            let cuts = match st.sessions.take() {
                None => named.clone(),
                Some(held) => (held.into_iter())
                    .filter_map(|(e, n)| Some((e.clone(), n.min(*named.get(&e)?))))
                    .collect(),
            };
            st.sessions = Some(cuts);
        }
        let cuts = st.sessions.clone();
        let agents = &self.agents;
        let sessions = (self.members.iter_mut())
            .filter(|m| agents.get(&m.endpoint).map(String::as_str) == Some(device));
        for m in sessions {
            match (&cuts, &named) {
                (Some(c), Some(_)) => m.cut_to(&at, c.get(&m.endpoint).copied().unwrap_or(0)),
                (_, None) if m.via.starts_with("session ") => m.cut_to(&at, 0),
                (_, None) => {
                    if let Some(h) = m.superseded.clone() {
                        m.revoke(&h, None);
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// A `claim` (da-tkbtu): its endpoint's own op, which a standing admit
    /// of it then needs. A later one replaces it: a dial again.
    pub(super) fn take_claim(&mut self, op: &Op) -> std::result::Result<(), String> {
        let r = &op.effect;
        let endpoint = r["endpoint"].as_str().unwrap_or_default();
        if op.endpoint != endpoint {
            return Err(NOT_OWN.into());
        }
        if !self.exists() || r["chain"] != self.id.as_str() {
            return Err("a claim of another sync chain".into());
        }
        let device = bound_device(r).ok_or("not signed for by its device's key")?;
        self.claims.insert(endpoint.into(), device.clone());
        self.session(op, &device)
    }

    /// A claim's endpoint is a session of its device's agent (docs/sync-vault.md
    /// §4.2): admitted by the standing, with its role, filter and any-entry
    /// grant, and no member's admit. Sessions retire no one. A member already
    /// is left as it is. A claim dated past the standing's expiry admits no
    /// one; past a revoke, one that names no sessions admits no one, and
    /// those that do admit only the sessions every one of them names, each
    /// to its lowest head.
    fn session(&mut self, op: &Op, device: &str) -> std::result::Result<(), String> {
        if self.member(&op.endpoint).is_some() {
            return Ok(());
        }
        let st = (self.standings.get(device)).ok_or("no standing admission for its device")?;
        if let Some(e) = st.expires.as_deref().filter(|e| expired(&op.hlc, e)) {
            return Err(format!("its device's standing admission expired ({e})"));
        }
        let cut = match (&st.revoked, &st.sessions) {
            (Some(at), Some(named)) if !st.whole => match named.get(&op.endpoint) {
                Some(seq) => Some((at.clone(), *seq)),
                None => {
                    return Err(format!(
                        "its device's standing admission was revoked ({}), naming no such session",
                        hlc_time(at)
                    ))
                }
            },
            (Some(at), _) => {
                return Err(format!(
                    "its device's standing admission was revoked ({})",
                    hlc_time(at)
                ))
            }
            (None, _) => None,
        };
        let (role, filter, any) = (st.role, st.filter.clone(), st.any_entry.is_some());
        let label = st.label.clone();
        let via = format!("session {}", &device[..8]);
        self.agents.insert(op.endpoint.clone(), device.into());
        self.admit(&op.endpoint, &label, &op.hlc, &via, role, filter, any)?;
        let st = self.standings.get_mut(device).expect("judged above");
        let returned = std::mem::replace(&mut st.admitted, true);
        let m = (self.members.iter_mut().find(|m| m.endpoint == op.endpoint)).expect("admitted");
        (m.device, m.claimed, m.returned) = (Some(device.into()), true, returned);
        if let Some((at, seq)) = cut {
            m.cut_to(&at, seq);
        }
        Ok(())
    }

    /// An admit by its device's standing admission (da-zkwiu), a live
    /// member's, from before sessions: of an endpoint whose own claim the
    /// chain holds (da-tkbtu), at the member's clock. Of a session already
    /// admitted, it vouches for it, which a revoke naming no sessions reads,
    /// and marks the device's other vouched sessions superseded, which only
    /// such a revoke reads; it retires no one (§4.2).
    pub(super) fn admit_standing(&mut self, op: &Op) -> std::result::Result<(), String> {
        let r = &op.effect;
        let endpoint = r["endpoint"].as_str().unwrap_or_default();
        let device = self.claims.get(endpoint).cloned();
        let device = device.ok_or("no standing claim of its own by that endpoint")?;
        let via = format!("standing {}", &device[..8]);
        // Once: a retired or revoked endpoint, its key an old copy's, comes
        // back by an invite. A live one's again changes nothing but who vouched.
        if let Some(m) = self.members.iter().find(|m| m.endpoint == endpoint) {
            if m.revoked.is_some() || m.device.as_deref() != Some(device.as_str()) {
                return Err(format!(
                    "{endpoint} is in the chain already: a standing admission admits an \
                     endpoint once, and one retired comes back by an invite"
                ));
            }
            // The old rule retired the device's other copies here: only those a
            // member vouched for, since this op predates the floor and its sessions.
            for m in self.members.iter_mut() {
                if m.endpoint == endpoint {
                    m.via = via.clone();
                } else if m.via.starts_with("standing ")
                    && self.agents.get(&m.endpoint) == Some(&device)
                {
                    m.superseded.get_or_insert_with(|| op.hlc.clone());
                }
            }
            return Ok(());
        }
        let st = self
            .standings
            .get(&device)
            .ok_or("no standing admission for its device")?;
        if let Some(at) = &st.revoked {
            let at = hlc_time(at);
            return Err(format!(
                "its device's standing admission was revoked ({at})"
            ));
        }
        if let Some(e) = st.expires.as_deref().filter(|e| expired(&op.hlc, e)) {
            return Err(format!("its device's standing admission expired ({e})"));
        }
        let (role, filter, any) = (st.role, st.filter.clone(), st.any_entry.is_some());
        let label = r["label"].as_str().unwrap_or_default();
        self.agents.insert(endpoint.into(), device.clone());
        self.admit(endpoint, label, &op.hlc, &via, role, filter, any)?;
        // Its first admit is news; one after it, the device again (da-w27bp).
        let st = self.standings.get_mut(&device).expect("judged above");
        let returned = std::mem::replace(&mut st.admitted, true);
        let m = (self.members.iter_mut().find(|m| m.endpoint == endpoint)).expect("admitted");
        (m.device, m.claimed, m.returned) = (Some(device), true, returned);
        Ok(())
    }

    /// The role and filter `endpoint` takes when `role` and `filter` are
    /// asked for it: an agent's copy no higher than its standing's role,
    /// a member only by its grant, and no wider than its standing's filter
    /// (da-10145, ístina on #2249). Anyone else's, as asked.
    pub(super) fn agent_bound(
        &self,
        endpoint: &str,
        role: Role,
        filter: Option<Filter>,
        any_entry: bool,
    ) -> (Role, Option<Filter>) {
        let Some(st) = self.agent(endpoint) else {
            return (role, filter);
        };
        let rank = |r: Role| match r {
            Role::Reader => 0,
            Role::Writer => 1,
            Role::Member => 2,
        };
        let role = agent_role(role, any_entry);
        let ceiling = agent_role(st.role, any_entry);
        let role = if rank(role) > rank(ceiling) {
            ceiling
        } else {
            role
        };
        let filter = match (filter, &st.filter) {
            _ if role == Role::Member => None,
            (Some(f), Some(s)) if f.within(s) => Some(f),
            (Some(f), None) => Some(f),
            _ => st.filter.clone(),
        };
        (role, filter)
    }

    /// `endpoint` is out of the chain at `hlc` (left, expelled, unjoined or
    /// told to wipe): each any-entry grant it gave, or its device was given,
    /// ends there, for the live copies holding it and every copy the
    /// standing admits after (da-10145).
    pub(super) fn end_grants(&mut self, endpoint: &str, hlc: &str) {
        let own = self.agents.get(endpoint);
        let ended: Vec<String> = (self.standings.iter())
            .filter(|(d, s)| s.any_entry.as_deref() == Some(endpoint) || own == Some(*d))
            .filter(|(_, s)| s.any_entry.is_some())
            .map(|(d, _)| d.clone())
            .collect();
        for d in &ended {
            self.standings.get_mut(d).expect("listed above").any_entry = None;
        }
        for m in self.members.iter_mut() {
            let held = self
                .agents
                .get(&m.endpoint)
                .is_some_and(|d| ended.contains(d));
            let Some(last) = m.roles.last().filter(|s| held && s.any_entry) else {
                continue;
            };
            let step = super::Step {
                hlc: hlc.into(),
                seq: None,
                role: agent_role(last.role, false),
                filter: last.filter.clone(),
                any_entry: false,
            };
            m.roles.push(step);
        }
    }
}

impl Db {
    /// This copy's own claim to `chain` by the device whose secret is
    /// `device` (da-tkbtu), signed as its next op, with the proof a dial
    /// carries: [`STANDING`] and every op this copy has signed up to it,
    /// entries too, since a member applies an endpoint's ops in seq order
    /// and one missing would hold the claim behind it. A dial again signs
    /// another.
    pub fn sync_standing_claim(&self, device: &[u8; 32], chain: &str) -> Result<String> {
        let me = self.sync_endpoint_id()?;
        let (key, sig) = bind_device(device, chain, &me);
        let record = json!({
            "type": "claim", "chain": chain, "endpoint": me,
            "device_key": key, "device_sig": sig, "created": system_now().to_rfc3339(),
        });
        self.sync_chain_write(record, true)?;
        let lines = self
            .conn
            .prepare("SELECT body FROM ops WHERE endpoint = ?1 ORDER BY seq")?
            .query_map(params![me], |r| r.get(0))?
            .collect::<rusqlite::Result<Vec<String>>>()?;
        Ok(format!("{STANDING}{}", lines.join("\n")))
    }

    /// As a live full member, end each standing past its expiry (§4.2): a
    /// `revoke_standing` naming every session of its device this copy holds,
    /// each to its head here or the vault's, whichever is higher. Unsigned,
    /// the fold takes it only dated past the expiry. What the code wrote
    /// between the expiry and this stands. In a chain with a vault, only
    /// once this copy's pull began past the expiry (`vault_last` `pulled`):
    /// the fold keeps the lowest head any revoke names, so one written before
    /// that pull would cut what the sessions pushed before the expiry
    /// (da_lxjorzhv). The caller writes it after its exchanges, never before.
    pub fn sync_end_expired_standings(&self) -> Result<()> {
        let chain = self.sync_chain()?;
        if !chain.vault_member(&self.sync_endpoint_id()?) {
            return Ok(());
        }
        let now = format_hlc(now_ms(), 0);
        let pulled = match chain.vault_keys.is_empty() {
            true => Some(now.clone()),
            false => (self.vault_noted()?)
                .and_then(|v| v["pulled"].as_str()?.parse::<DateTime<Utc>>().ok())
                .map(|t| format_hlc(t.timestamp_millis(), 0)),
        };
        let Some(pulled) = pulled else {
            return Ok(());
        };
        let (mut heads, vault) = (self.sync_vector()?, self.vault_vector()?);
        for (e, n) in vault {
            let h = heads.entry(e).or_insert(0);
            *h = (*h).max(n);
        }
        for (device, st) in &chain.standings {
            if st.revoked.is_some() || !st.expires.as_deref().is_some_and(|e| expired(&pulled, e)) {
                continue;
            }
            let sessions: serde_json::Map<String, Value> = (chain.sessions(device))
                .map(|m| {
                    (
                        m.endpoint.clone(),
                        heads.get(&m.endpoint).copied().unwrap_or(0).into(),
                    )
                })
                .collect();
            let record = json!({"type": "revoke_standing", "chain": chain.id, "device": device,
                "sessions": sessions, "created": system_now().to_rfc3339()});
            self.sync_chain_write(record, true)?;
        }
        Ok(())
    }

    /// Admit `endpoint` by the standing admission its own claim in `proof`
    /// names (da-zkwiu, da-tkbtu), `proof` a [`Db::sync_standing_claim`]'s
    /// after its prefix: the claim alone admits it as a session (§4.2), so
    /// judge it at this copy's clock against the chain it holds, then apply
    /// its lines, or say why the chain refuses it, holding nothing of the
    /// dial (da-mmcbl): a claim kept would travel on with the chain.
    pub fn sync_admit_standing(
        &self,
        endpoint: &str,
        label: &str,
        proof: &str,
        holds: u64,
    ) -> Result<()> {
        let refuse = |why: String| Err(DatumError::Other(why));
        let last = proof.lines().last().unwrap_or_default();
        let op = Op::parse(last)?;
        let r = &op.effect;
        if op.endpoint != endpoint || r["type"] != "claim" {
            return refuse(format!("{label} carries no standing claim of its own"));
        }
        if let Err(why) = check_signature(last, &op) {
            return refuse(format!("{label}'s standing claim: {why}"));
        }
        let device_key = r["device_key"].as_str().unwrap_or_default();
        let chain = self.sync_chain()?;
        // A dial again of a session its claim admitted: it is in, and nothing is written.
        let live =
            |m: &super::Member| m.revoked.is_none() && m.device.as_deref() == Some(device_key);
        if chain.member(endpoint).is_some_and(live) {
            return Ok(());
        }
        let st = chain.standings.get(device_key).ok_or_else(|| {
            DatumError::Other("no standing admission for this device in the sync chain".into())
        })?;
        reader_holds(st.role, label, holds)?;
        let now = format_hlc(now_ms(), 0);
        let lapsed = st.expires.as_deref().filter(|e| expired(&now, e));
        // Past the expiry no new session is admitted, its claim dated as it likes;
        // the revoke waits for the exchanges (da_lxjorzhv).
        let why = match self.sync_standing_judged(&op)? {
            Some(why) => why,
            None if let Some(e) = lapsed => {
                format!("its device's standing admission expired ({e})")
            }
            None => return self.sync_apply(proof).map(|_| ()),
        };
        let fix = match st.revoked.is_some() || lapsed.is_some() {
            true => format!("; {NEW_CODE}"),
            false => String::new(),
        };
        refuse(format!("the sync chain refuses it: {why}{fix}"))
    }

    /// How the chain this copy holds would refuse `claim`, or leave its
    /// endpoint out, once it applied. A claim dated past
    /// [`MAX_CLOCK_AHEAD`](crate::db::sync::MAX_CLOCK_AHEAD) would be held,
    /// not applied, so it is refused.
    fn sync_standing_judged(&self, claim: &Op) -> Result<Option<String>> {
        if clock_ahead(&claim.hlc, now_ms()).is_some() {
            let at = hlc_time(&claim.hlc);
            return Ok(Some(format!(
                "its claim is dated ahead of this copy's clock ({at})"
            )));
        }
        let key = |o: &Op| (o.endpoint.clone(), o.seq);
        let mut ops = Chain::records(&self.conn, "applied = 1")?;
        ops.retain(|o| key(o) != key(claim));
        ops.push(claim.clone());
        let chain = Chain::fold(ops);
        if let Some(why) = chain.rejected.get(&key(claim)) {
            return Ok(Some(why.clone()));
        }
        Ok(match chain.member(&claim.endpoint) {
            Some(Member {
                revoked: Some(at), ..
            }) => Some(format!(
                "{} was removed from it ({})",
                claim.endpoint,
                hlc_time(at)
            )),
            Some(_) => None,
            None => Some("its claim admits no one".into()),
        })
    }
}

#[cfg(test)]
mod tests {

    use super::super::{ed25519_admin_key, secret_hash, sign_ed25519, CHAIN_HID};
    use super::*;
    use crate::db::sync::hex;
    use data_encoding::BASE64URL_NOPAD;
    use ed25519_dalek::SigningKey;

    /// `refused` is a refusal that says `why`.
    fn refuses(refused: Option<String>, why: &str) {
        assert!(
            refused.as_deref().is_some_and(|r| r.contains(why)),
            "{refused:?}"
        );
    }

    /// The endpoint id of the secret `[n; 32]`.
    fn endpoint(n: u8) -> String {
        hex(SigningKey::from_bytes(&[n; 32]).verifying_key().as_bytes())
    }

    /// The claim of `endpoint(n)` by `device` in chain `c1`, which its own
    /// op must carry.
    fn claim(device: &[u8; 32], n: u8) -> Value {
        let (key, sig) = bind_device(device, "c1", &endpoint(n));
        json!({"type": "claim", "endpoint": endpoint(n), "device_key": key, "device_sig": sig})
    }

    /// A member's standing admit of `endpoint(n)`.
    fn admit(n: u8) -> Value {
        json!({"type": "admit", "endpoint": endpoint(n), "label": "agent", "via": "standing"})
    }

    /// `rec` as the next of `ops`, `by`'s at `hlc` or the next second; and how
    /// the fold refuses it, if it does. The fold reads no op signature.
    fn add_at(ops: &mut Vec<Op>, by: &str, mut rec: Value, hlc: Option<&str>) -> Option<String> {
        let t = ops.len() + 1;
        rec["chain"] = "c1".into();
        let hlc = hlc.map_or_else(|| format!("2026-11-12T00:00:{t:02}.000Z/0000"), Into::into);
        let op = json!({
            "endpoint": by, "seq": t, "hlc": hlc,
            "hid": CHAIN_HID, "slug": CHAIN_HID, "kind": "chain", "effect": rec, "sig": "",
        });
        ops.push(Op::parse(&op.to_string()).unwrap());
        Chain::fold(ops.clone())
            .rejected
            .get(&(by.into(), t as i64))
            .cloned()
    }

    fn add(ops: &mut Vec<Op>, by: &str, rec: Value) -> Option<String> {
        add_at(ops, by, rec, None)
    }

    fn at(ops: &[Op], e: &str) -> super::super::Member {
        Chain::fold(ops.to_vec()).member(e).unwrap().clone()
    }

    /// A chain `c1` whose admin `a`, `[9; 32]`'s key when `locked`, holds a
    /// standing admission for `device`.
    fn chain(ops: &mut Vec<Op>, device: &[u8; 32], locked: bool) -> impl Fn(Value) -> Value {
        let signed = move |mut rec: Value| {
            rec["chain"] = "c1".into();
            if locked {
                rec["sig"] = sign_ed25519(&rec, &[9u8; 32]).into();
            }
            rec
        };
        let admins = match locked {
            true => json!([{"key": ed25519_admin_key(&[9u8; 32]), "label": "k"}]),
            false => json!([]),
        };
        let genesis = json!({"type": "genesis", "admins": admins, "label": "a"});
        assert_eq!(add(ops, &endpoint(1), signed(genesis)), None);
        let key = bind_device(device, "", "").0;
        let standing = json!({"type": "standing", "device": key, "caps": {}, "label": "agent"});
        assert_eq!(add(ops, &endpoint(1), signed(standing)), None);
        signed
    }

    /// A claim admits its endpoint as a session of its device's agent, with
    /// no member's admit (docs/sync-vault.md §4.2): sessions retire none of
    /// each other, a member's claim leaves it a member, and another's copy
    /// of a claim is refused. A revoke naming no sessions, from before them,
    /// cuts whole each session no member's admit vouched for before it.
    #[test]
    fn a_claim_admits_its_session_and_sessions_retire_none() {
        let [a, e1, e2] = [1, 2, 3].map(endpoint);
        let device = [7u8; 32];
        let key = bind_device(&device, "", "").0;
        let ops = &mut Vec::new();
        let _ = chain(ops, &device, false);
        let mut early = admit(2);
        early["created"] = "before its claim".into();
        refuses(add(ops, &a, early), "no standing claim of its own");
        assert_eq!(add(ops, &e1, claim(&device, 2)), None);
        assert_eq!(add(ops, &a, admit(2)), None, "an admit vouches");
        refuses(add(ops, &a, claim(&device, 3)), "its endpoint's own op");
        assert_eq!(add(ops, &a, claim(&device, 1)), None, "a claims itself");
        assert_eq!(add(ops, &e2, claim(&device, 3)), None);
        let chain = Chain::fold(ops.clone());
        let at = |e: &str| chain.member(e).unwrap();
        for e in [&e1, &e2] {
            assert!(at(e).revoked.is_none(), "no session retires another");
            assert_eq!(at(e).device.as_deref(), Some(key.as_str()));
            assert!(chain.agent(e).is_some());
        }
        assert_eq!(at(&e2).label, "agent");
        assert!(chain.agent(&a).is_none() && at(&a).role() == Role::Member);
        let shown = |c: &Chain| format!("{:?} {:?}", c.members, c.standings);
        let mut reversed = ops.clone();
        reversed.reverse();
        assert_eq!(shown(&Chain::fold(reversed)), shown(&chain));
        add(ops, &a, json!({"type": "revoke_standing", "device": key}));
        refuses(
            add(ops, &endpoint(4), claim(&device, 4)),
            "standing admission was revoked",
        );
        let chain = Chain::fold(ops.clone());
        let now = "2026-11-12T00:00:01.000Z/0000";
        assert!(chain.allows(&e1, now, 1).is_ok(), "vouched for");
        assert!(chain.allows(&e2, now, 1).is_err(), "cut whole");
    }

    /// A chain from before the floor (da_z6h7cw1d): code K restored as A, then
    /// as B, each vouched for by a member's admit, then B expelled the old way
    /// (`revoke {B}` and a `revoke_standing` naming no sessions). The re-fold
    /// retires A where B's admit did under the old rule: its ops before it
    /// stand, and none after it, whatever its seq.
    #[test]
    fn an_old_expel_retires_the_copy_an_old_admit_superseded() {
        let [a, ea, eb] = [1, 2, 3].map(endpoint);
        let device = [7u8; 32];
        let key = bind_device(&device, "", "").0;
        let ops = &mut Vec::new();
        let _ = chain(ops, &device, false);
        assert_eq!(add(ops, &ea, claim(&device, 2)), None);
        assert_eq!(add(ops, &a, admit(2)), None);
        assert_eq!(add(ops, &eb, claim(&device, 3)), None);
        let vouched = format!("2026-11-12T00:00:{:02}.000Z/0000", ops.len() + 1);
        assert_eq!(add(ops, &a, admit(3)), None);
        let live = Chain::fold(ops.clone());
        assert!(
            live.allows(&ea, "2099-01-01T00:00:00.000Z/0000", 9).is_ok(),
            "a live code's"
        );
        let revoke = json!({"type": "revoke", "endpoint": eb, "seq": 1});
        assert_eq!(add(ops, &a, revoke), None);
        assert_eq!(
            add(ops, &a, json!({"type": "revoke_standing", "device": key})),
            None
        );
        let c = Chain::fold(ops.clone());
        assert!(c.allows(&ea, "2026-11-12T00:00:04.000Z/0000", 1).is_ok());
        assert!(c.allows(&ea, &vouched, 2).is_err(), "retired at B's admit");
        assert!(c.allows(&ea, "2099-01-01T00:00:00.000Z/0000", 2).is_err());
        assert!(c.allows(&eb, "2099-01-01T00:00:00.000Z/0000", 1).is_ok());
        assert!(c.allows(&eb, "2099-01-01T00:00:00.000Z/0000", 2).is_err());
    }

    /// Each `revoke_standing` naming sessions (§4.2) cuts a session it names
    /// past its head and one it does not name whole; of two from different
    /// pulls, a session counts only where both name it, to the lower head,
    /// in either order, a session that described itself too. A claim after
    /// them counts only where every one names it.
    #[test]
    fn several_revokes_cut_each_session_to_the_most_restrictive() {
        let a = endpoint(1);
        let [s1, s2, s3] = [2, 3, 4].map(endpoint);
        let device = [7u8; 32];
        let key = bind_device(&device, "", "").0;
        let base = &mut Vec::new();
        let _ = chain(base, &device, false);
        for n in [2, 3] {
            assert_eq!(add(base, &endpoint(n), claim(&device, n)), None);
        }
        // Its own describe binds a session again, and it stays a session.
        let (_, sig) = bind_device(&device, "c1", &s1);
        let describe = json!({"type": "describe", "endpoint": s1, "label": "s1",
            "device_key": key, "device_sig": sig});
        assert_eq!(add(base, &s1, describe), None);
        let revoke =
            |named: Value| json!({"type": "revoke_standing", "device": key, "sessions": named});
        let first = revoke(json!({s1.clone(): 5, s2.clone(): 9, s3.clone(): 4}));
        let second = revoke(json!({s1.clone(): 7, s3.clone(): 6}));
        let fold = |order: [&Value; 2]| {
            let ops = &mut base.clone();
            for r in order {
                assert_eq!(add(ops, &a, r.clone()), None);
            }
            refuses(
                add(ops, &endpoint(5), claim(&device, 5)),
                "naming no such session",
            );
            assert_eq!(add(ops, &s3, claim(&device, 4)), None);
            let c = Chain::fold(ops.clone());
            let now = "2099-01-01T00:00:00.000Z/0000";
            [(&s1, 5), (&s1, 6), (&s2, 1), (&s3, 4), (&s3, 5)]
                .map(|(e, seq)| c.allows(e, now, seq).is_ok())
        };
        let cut = [true, false, false, true, false];
        assert_eq!(fold([&first, &second]), cut);
        assert_eq!(fold([&first, &second]), fold([&second, &first]));
        // One from before sessions with one naming them, either first: the
        // unvouched sessions cut whole, and no claim after admits.
        let whole = json!({"type": "revoke_standing", "device": key});
        let mixed = |order: [&Value; 2]| {
            let ops = &mut base.clone();
            for r in order {
                assert_eq!(add(ops, &a, r.clone()), None);
            }
            refuses(add(ops, &s3, claim(&device, 4)), "was revoked");
            let c = Chain::fold(ops.clone());
            let now = "2099-01-01T00:00:00.000Z/0000";
            [(&s1, 1), (&s2, 1)].map(|(e, seq)| c.allows(e, now, seq).is_ok())
        };
        assert_eq!(mixed([&whole, &first]), [false, false]);
        assert_eq!(mixed([&first, &whole]), [false, false]);
        let mut bad = revoke(json!({s1.clone(): "five"}));
        bad["created"] = "bad".into();
        refuses(add(&mut base.clone(), &a, bad), "a count of its ops");
    }

    /// A standing record's first admit is news, and each after it its device
    /// coming back (da-w27bp); a standing record issued again, or another
    /// device's, is news once more.
    #[test]
    fn a_standing_records_first_admit_alone_is_news() {
        let a = endpoint(1);
        let device = [7u8; 32];
        let key = bind_device(&device, "", "").0;
        let ops = &mut Vec::new();
        let _ = chain(ops, &device, false);
        for n in [2, 3, 4] {
            add(ops, &endpoint(n), claim(&device, n));
            assert_eq!(add(ops, &a, admit(n)), None);
        }
        let returned = |ops: &[Op], n: u8| at(ops, &endpoint(n)).returned;
        assert_eq!([2, 3, 4].map(|n| returned(ops, n)), [false, true, true]);

        let again = json!({"type": "standing", "device": key, "caps": {}, "label": "again"});
        assert_eq!(add(ops, &a, again), None);
        let other = [8u8; 32];
        let standing = json!({"type": "standing", "device": bind_device(&other, "", "").0,
            "caps": {}, "label": "bot"});
        assert_eq!(add(ops, &a, standing), None);
        for (d, n) in [(&device, 5), (&device, 6), (&other, 7), (&other, 8)] {
            add(ops, &endpoint(n), claim(d, n));
            assert_eq!(add(ops, &a, admit(n)), None);
        }
        let news = [5, 6, 7, 8].map(|n| returned(ops, n));
        assert_eq!(news, [false, true, false, true]);
    }

    /// A device claims no endpoint for itself: its endpoint x writing v's
    /// claim is refused, so no admit of v by standing follows and x cannot
    /// retire v (da-tkbtu, ístina's F16). And an invite's re-admission
    /// clears the device tag a standing admit set, though not its own
    /// describe's.
    #[test]
    fn a_device_claims_no_endpoint_that_did_not_claim_itself() {
        let [a, x, v, w] = [1, 2, 3, 4].map(endpoint);
        let device = [7u8; 32];
        let key = bind_device(&device, "", "").0;
        let ops = &mut Vec::new();
        let _ = chain(ops, &device, false);
        add(ops, &x, claim(&device, 2));
        assert_eq!(add(ops, &a, admit(2)), None);
        refuses(add(ops, &x, claim(&device, 3)), "its endpoint's own op");
        refuses(add(ops, &x, admit(3)), "no standing claim of its own");
        let invite = |id: &str| {
            json!({"type": "invite", "invite_id": id, "secret_hash": crate::db::sync::sha256_hex(id),
                "expires": "2099-01-01T00:00:00Z", "caps": {}})
        };
        let redeem = |e: &str, id: &str| json!({"type": "admit", "endpoint": e, "label": "v", "via": id, "secret": id});
        add(ops, &a, invite("i"));
        assert_eq!(add(ops, &a, redeem(&v, "i")), None);
        assert_eq!(at(ops, &v).device, None);

        // w is admitted by standing; an invite re-admits it, and the tag goes.
        add(ops, &w, claim(&device, 4));
        assert_eq!(add(ops, &a, admit(4)), None);
        assert_eq!(at(ops, &w).device, Some(key.clone()));
        add(ops, &a, invite("j"));
        assert_eq!(add(ops, &a, redeem(&w, "j")), None);
        assert_eq!(at(ops, &w).device, None);
        add(ops, &endpoint(5), claim(&device, 5));
        assert_eq!(add(ops, &a, admit(5)), None);
        assert!(at(ops, &w).revoked.is_none(), "w is no longer the device's");

        // w's own describe binds it, and an invite's re-admission keeps that.
        let (_, sig) = bind_device(&device, "c1", &w);
        let describe = json!({"type": "describe", "endpoint": w, "label": "w",
            "device_key": key, "device_sig": sig});
        add(ops, &w, describe);
        add(ops, &a, invite("k"));
        assert_eq!(add(ops, &a, redeem(&w, "k")), None);
        assert_eq!(at(ops, &w).device, Some(key));
    }

    /// No copy of a claim or an admit undoes an admission (vremya's probe on
    /// #2030): in a locked chain a member writing a session's claim or admit
    /// again, or a copy of a claim backdated before the original, revokes no
    /// one, as its direct revoke is refused; nor does an admit bring back an
    /// endpoint an admin revoked.
    #[test]
    fn a_claim_or_an_admit_written_again_is_refused() {
        let [_, x, v, w] = [1, 2, 3, 4].map(endpoint);
        let a = endpoint(1);
        let device = [7u8; 32];
        let ops = &mut Vec::new();
        let signed = chain(ops, &device, true);
        add(ops, &x, claim(&device, 2));
        assert_eq!(add(ops, &a, admit(2)), None, "x is admitted");
        let invite = json!({"type": "invite", "invite_id": "iv", "secret_hash": secret_hash("s"),
            "expires": "2099-01-01T00:00:00Z", "caps": {}});
        assert_eq!(add(ops, &a, signed(invite)), None);
        let redeem =
            json!({"type": "admit", "via": "iv", "secret": "s", "endpoint": v, "label": "v"});
        assert_eq!(add(ops, &a, redeem), None, "v joins by invite");
        let original = ops.len() + 1;
        assert_eq!(add(ops, &w, claim(&device, 4)), None);
        assert_eq!(add(ops, &a, admit(4)), None, "w is admitted");
        let revoke = json!({"type": "revoke", "endpoint": w});
        assert!(add(ops, &v, revoke).is_some(), "an unsigned revoke");
        let mut replay = claim(&device, 2);
        replay["created"] = "again".into();
        refuses(add(ops, &v, replay), "its endpoint's own op");
        // Backdated before w's own claim, v's copy of it would be the first seen.
        let backdated = claim(&device, 4);
        let before = format!("2026-11-12T00:00:{:02}.500Z/0000", original - 1);
        refuses(
            add_at(ops, &v, backdated, Some(&before)),
            "its endpoint's own op",
        );
        add(ops, &x, claim(&device, 2));
        assert!(at(ops, &w).revoked.is_none(), "w stays");
        assert!(at(ops, &x).revoked.is_none(), "x stays");

        let revoke = json!({"type": "revoke", "endpoint": w, "created": "the admin's"});
        assert_eq!(add(ops, &a, signed(revoke)), None, "an admin revokes w");
        let mut again = admit(4);
        again["created"] = "again".into();
        refuses(add(ops, &a, again), "in the chain already");
        assert!(at(ops, &w).revoked.is_some(), "w stays revoked");
    }

    /// A session dates its own claim (§4.2): one dated before a revoke
    /// naming no sessions is cut whole, as no member's admit vouched for it,
    /// and the vouched one before it stands. One dated before the standing's
    /// expiry is admitted, the softer expiry vividn chose, until a member's
    /// revoke; one dated after it admits no one.
    #[test]
    fn a_claim_dated_before_its_standings_end_counts_as_the_end_says() {
        let a = endpoint(1);
        let device = [7u8; 32];
        let key = bind_device(&device, "", "").0;
        let ops = &mut Vec::new();
        let _ = chain(ops, &device, false);
        add(ops, &endpoint(2), claim(&device, 2));
        assert_eq!(add(ops, &a, admit(2)), None);
        add(ops, &a, json!({"type": "revoke_standing", "device": key}));
        let dated = Some("2026-11-12T00:00:03.500Z/0000");
        assert_eq!(add_at(ops, &endpoint(6), claim(&device, 6), dated), None);
        refuses(add(ops, &a, admit(6)), "in the chain already");
        let now = "2026-11-12T00:00:59.000Z/0000";
        let c = Chain::fold(ops.clone());
        assert!(c.allows(&endpoint(6), now, 1).is_err(), "cut whole");
        assert!(c.allows(&endpoint(2), now, 1).is_ok(), "x stands");

        let device = [8u8; 32];
        let key = bind_device(&device, "", "").0;
        let standing = json!({"type": "standing", "device": key, "caps": {}, "label": "agent2",
            "expires": "2026-11-12T00:00:09Z"});
        add(ops, &a, standing);
        let dated = Some("2026-11-12T00:00:08.500Z/0000");
        assert_eq!(add_at(ops, &endpoint(9), claim(&device, 9), dated), None);
        refuses(
            add(ops, &endpoint(10), claim(&device, 10)),
            "standing admission expired",
        );
        let c = Chain::fold(ops.clone());
        assert!(
            c.allows(&endpoint(9), now, 1).is_ok(),
            "until a member revokes"
        );
        // Unsigned past the expiry, a full member's ends it; an agent's,
        // its own session's or another device's, is refused.
        let ends = json!({"type": "revoke_standing", "device": key,
            "sessions": {endpoint(9): 0}});
        for agent in [9, 2] {
            assert!(add(&mut ops.clone(), &endpoint(agent), ends.clone()).is_some());
        }
        assert_eq!(add(ops, &a, ends), None);
        let c = Chain::fold(ops.clone());
        assert!(
            c.allows(&endpoint(9), now, 1).is_err(),
            "a member revoked it"
        );
    }

    /// An agent is never an admin (da-ebxg5; vividn, 2026-11-13): a
    /// member-level agent made in a locked chain, the chain then unlocked,
    /// adds no admin, nor invites a sidekick to, and its describe does not
    /// shed it; while locked, an admin's own `add_admin` it relays is
    /// refused too.
    #[test]
    fn an_agent_adds_no_admin_locked_or_unlocked() {
        let [a, agent, sidekick] = [1, 2, 3].map(endpoint);
        let device = [7u8; 32];
        let ops = &mut Vec::new();
        let signed = chain(ops, &device, true);
        add(ops, &agent, claim(&device, 2));
        assert_eq!(add(ops, &a, admit(2)), None);
        assert_eq!(at(ops, &agent).role_at("9999", i64::MAX), Role::Member);
        let own = |n: u8| {
            let mut r = json!({"type": "add_admin", "key": ed25519_admin_key(&[n; 32]),
                "label": "mine", "chain": "c1"});
            r["sig"] = sign_ed25519(&r, &[n; 32]).into();
            r
        };
        refuses(
            add(ops, &agent, signed(own(5))),
            "an agent is never an admin",
        );
        let unlock = json!({"type": "remove_admin", "key": ed25519_admin_key(&[9u8; 32]),
            "unlock": true});
        assert_eq!(add(ops, &a, signed(unlock)), None);
        assert!(Chain::fold(ops.clone()).is_open());

        refuses(add(ops, &agent, own(6)), "an agent's copy");
        let describe = json!({"type": "describe", "endpoint": agent, "label": "plain"});
        assert_eq!(add(ops, &agent, describe), None);
        refuses(add(ops, &agent, own(4)), "an agent's copy");
        let invite = json!({"type": "invite", "invite_id": "iv", "secret_hash": secret_hash("s"),
            "expires": "2099-01-01T00:00:00Z", "caps": {}});
        refuses(add(ops, &agent, invite), "an agent's copy");
        let role = json!({"type": "role", "endpoint": a, "role": "reader"});
        refuses(add(ops, &agent, role), "an agent's copy");
        let admitted = json!({"type": "admit", "via": "iv", "secret": "s",
            "endpoint": sidekick, "label": "s"});
        assert!(
            add(ops, &agent, admitted).is_some(),
            "no invite to admit by"
        );
        let chain = Chain::fold(ops.clone());
        assert!(chain.admins.is_empty());
        assert!(chain.member(&sidekick).is_none());
        assert!(chain.agent(&agent).is_some());
        assert!(chain.agent(&a).is_none());
        assert_eq!(add(ops, &a, own(1)), None, "a person's copy locks it");
    }

    /// No `add_admin` names an agent's key, its device's (as a key file's
    /// or a passkey's) or its copy's endpoint's, even signed by an admin;
    /// nor does a standing name an admin's key (da-ebxg5).
    #[test]
    fn no_admin_is_an_agents_key() {
        let a = endpoint(1);
        let device = [7u8; 32];
        let ops = &mut Vec::new();
        let signed = chain(ops, &device, true);
        add(ops, &endpoint(2), claim(&device, 2));
        assert_eq!(add(ops, &a, admit(2)), None);
        let raw = |n: [u8; 32]| *SigningKey::from_bytes(&n).verifying_key().as_bytes();
        let passkey = format!("eddsa:{}", BASE64URL_NOPAD.encode(&raw(device)));
        let keys = [
            ed25519_admin_key(&device),
            passkey,
            ed25519_admin_key(&[2u8; 32]),
        ];
        for key in keys {
            let r = json!({"type": "add_admin", "key": key, "label": "agent"});
            refuses(add(ops, &a, signed(r)), "an agent's key");
        }
        assert_eq!(Chain::fold(ops.clone()).admins.len(), 1);
        let other = json!({"type": "standing", "device": hex(&raw([9u8; 32])), "caps": {},
            "label": "admin"});
        refuses(add(ops, &a, signed(other)), "an admin's key");
    }

    /// `n`'s copy of a new device `[n; 32]`, admitted by a standing of `caps`
    /// that `by` writes; the device key.
    fn agent_of(ops: &mut Vec<Op>, by: &str, n: u8, caps: Value, sign: &dyn Fn(Value) -> Value) {
        let device = [n; 32];
        let key = bind_device(&device, "", "").0;
        let standing = json!({"type": "standing", "device": key, "caps": caps, "label": "bot"});
        assert_eq!(add(ops, by, sign(standing)), None);
        assert_eq!(add(ops, &endpoint(n), claim(&device, n)), None);
        assert_eq!(add(ops, by, admit(n)), None);
    }

    /// `e`'s role and whether it changes any entry, as of now.
    fn scope(ops: &[Op], e: &str) -> (Role, bool) {
        let m = at(ops, e);
        let step = m.step_at("9999", i64::MAX).unwrap();
        (step.role, step.any_entry)
    }

    /// An agent that writes is a writer in every chain, open or locked,
    /// changing only its own entries; only its standing grants it any
    /// entry, as `any_entry` or a member's role, and a filtered grant stays
    /// filtered. No `role` record nor invite makes an agent a member or
    /// gives it scope, and a granted agent adds no admin (da-10145).
    #[test]
    fn an_agent_is_a_writer_unless_its_standing_grants_any_entry() {
        for locked in [false, true] {
            let a = endpoint(1);
            let ops = &mut Vec::new();
            let sign = chain(ops, &[7u8; 32], locked);
            let tea = json!({"role": "writer", "any_entry": true, "fields": ["tea"], "of": 2});
            agent_of(ops, &a, 2, json!({"role": "writer"}), &sign);
            agent_of(ops, &a, 3, json!({"role": "member"}), &sign);
            agent_of(ops, &a, 4, tea, &sign);
            let [own, any, filtered] = [2, 3, 4].map(endpoint);
            assert_eq!(scope(ops, &own), (Role::Writer, false), "locked: {locked}");
            assert_eq!(scope(ops, &any), (Role::Member, true));
            assert_eq!(scope(ops, &filtered), (Role::Writer, true));
            assert!(
                at(ops, &filtered).filter.is_some(),
                "the grant lifts no filter"
            );

            let reader = json!({"role": "reader", "any_entry": true});
            let device = bind_device(&[8u8; 32], "", "").0;
            let standing = json!({"type": "standing", "device": device, "caps": reader});
            refuses(
                add(ops, &a, sign(standing)),
                "any-entry scope is a writer's",
            );

            let role = json!({"type": "role", "endpoint": own, "role": "member"});
            assert_eq!(add(ops, &a, sign(role)), None);
            assert_eq!(scope(ops, &own), (Role::Writer, false), "no role grants it");
            let role = json!({"type": "role", "endpoint": filtered, "role": "writer",
                "fields": ["tea"], "of": 2, "created": "again"});
            assert_eq!(add(ops, &a, sign(role)), None);
            assert_eq!(scope(ops, &filtered), (Role::Writer, true), "nor takes it");

            // An agent grants no agent scope, though an admin signs it.
            let key = bind_device(&[5u8; 32], "", "").0;
            let granted = json!({"type": "standing", "device": key, "caps": {}, "label": "x"});
            assert!(add(ops, &any, sign(granted)).is_some());
            assert!(!Chain::fold(ops.clone()).standings.contains_key(&key));

            for (n, agent) in [(5, &any), (6, &filtered)] {
                let r = json!({"type": "add_admin", "key": ed25519_admin_key(&[n; 32]),
                    "label": "mine"});
                assert!(add(ops, agent, sign(r)).is_some(), "never an admin");
            }
            assert_eq!(Chain::fold(ops.clone()).admins.len(), usize::from(locked));
        }
    }

    /// An agent's grant ends when the person who granted it leaves or is
    /// expelled, or the agent does, from then on; no copy the standing
    /// admits after has it, nor does an invite re-admitting the agent bring
    /// it back (da-10145).
    #[test]
    fn an_agents_grant_ends_when_its_person_or_the_agent_leaves() {
        let [a, b] = [1, 9].map(endpoint);
        let ops = &mut Vec::new();
        let sign = chain(ops, &[7u8; 32], false);
        let invite = |id: &str| {
            json!({"type": "invite", "invite_id": id, "secret_hash": secret_hash(id),
                "expires": "2099-01-01T00:00:00Z", "caps": {}})
        };
        let redeem = |e: &str, id: &str| json!({"type": "admit", "endpoint": e, "label": "x", "via": id, "secret": id});
        add(ops, &a, invite("b"));
        assert_eq!(add(ops, &a, redeem(&b, "b")), None);
        let any = json!({"role": "writer", "any_entry": true});
        agent_of(ops, &b, 2, any.clone(), &sign);
        agent_of(ops, &a, 3, any, &sign);
        let [by_b, by_a] = [2, 3].map(endpoint);
        assert_eq!(scope(ops, &by_b), (Role::Writer, true));
        let granted = at(ops, &by_b)
            .step_at("9999", i64::MAX)
            .unwrap()
            .hlc
            .clone();

        // b leaves: its grant ends, by_a's stands.
        let leave = json!({"type": "leave", "endpoint": b});
        assert_eq!(add(ops, &b, leave), None);
        let left = at(ops, &b).left.unwrap();
        assert_eq!(scope(ops, &by_b), (Role::Writer, false));
        let m = at(ops, &by_b);
        assert!(
            m.step_at(&granted, 0).unwrap().any_entry,
            "its ops before stand"
        );
        assert!(!m.step_at(&left, 0).unwrap().any_entry);
        assert_eq!(scope(ops, &by_a), (Role::Writer, true));
        // A fresh copy of b's device: no grant.
        add(ops, &endpoint(4), claim(&[2u8; 32], 4));
        let mut again = admit(4);
        again["created"] = "by b".into();
        assert!(add(ops, &b, again).is_some(), "b has left");
        assert_eq!(add(ops, &a, admit(4)), None);
        assert_eq!(scope(ops, &endpoint(4)), (Role::Writer, false));

        // by_a leaves, and an invite brings it back: as a writer of its own.
        let leave = json!({"type": "leave", "endpoint": by_a});
        assert_eq!(add(ops, &by_a, leave), None);
        add(ops, &a, invite("back"));
        assert_eq!(add(ops, &a, redeem(&by_a, "back")), None);
        assert_eq!(scope(ops, &by_a), (Role::Writer, false));
        add(ops, &endpoint(5), claim(&[3u8; 32], 5));
        assert_eq!(add(ops, &a, admit(5)), None);
        assert_eq!(scope(ops, &endpoint(5)), (Role::Writer, false));
    }

    /// No `role` record raises an agent past its standing, nor widens its
    /// filter (ístina on #2249): a filtered granted writer named a member
    /// stays a writer of its fields, open or locked; a reader named a writer
    /// stays a reader; a narrower filter is taken.
    #[test]
    fn a_role_raises_no_agent_past_its_standing() {
        for locked in [false, true] {
            let a = endpoint(1);
            let ops = &mut Vec::new();
            let sign = chain(ops, &[7u8; 32], locked);
            let tea =
                json!({"role": "writer", "any_entry": true, "fields": ["tea", "mood"], "of": 2});
            agent_of(ops, &a, 4, tea, &sign);
            agent_of(ops, &a, 5, json!({"role": "reader"}), &sign);
            let [filtered, reader] = [4, 5].map(endpoint);
            let fields = |ops: &[Op]| at(ops, &filtered).filter.and_then(|f| f.fields);
            let role = json!({"type": "role", "endpoint": filtered, "role": "member"});
            assert_eq!(add(ops, &a, sign(role)), None);
            assert_eq!(
                scope(ops, &filtered),
                (Role::Writer, true),
                "locked: {locked}"
            );
            assert_eq!(
                fields(ops).map(|f| f.len()),
                Some(2),
                "its standing's filter"
            );
            let wide = json!({"type": "role", "endpoint": filtered, "role": "writer"});
            assert_eq!(add(ops, &a, sign(wide)), None);
            assert_eq!(fields(ops).map(|f| f.len()), Some(2), "no wider");
            let narrow = json!({"type": "role", "endpoint": filtered, "role": "writer",
                "fields": ["tea"], "of": 2});
            assert_eq!(add(ops, &a, sign(narrow)), None);
            assert_eq!(fields(ops).map(|f| f.len()), Some(1), "narrowed");
            let role = json!({"type": "role", "endpoint": reader, "role": "writer"});
            assert_eq!(add(ops, &a, sign(role)), None);
            assert_eq!(scope(ops, &reader).0, Role::Reader);
        }
    }

    /// A member taken below member ends the grants it gave, from then on
    /// (ístina on #2249): its any-entry agent is a writer of its own entries.
    #[test]
    fn a_granters_demotion_ends_its_grant() {
        for demoted in ["reader", "writer"] {
            let [a, b] = [1, 9].map(endpoint);
            let ops = &mut Vec::new();
            let sign = chain(ops, &[7u8; 32], false);
            let invite = json!({"type": "invite", "invite_id": "b", "secret_hash": secret_hash("b"),
                "expires": "2099-01-01T00:00:00Z", "caps": {}});
            add(ops, &a, invite);
            let redeem =
                json!({"type": "admit", "endpoint": b, "label": "x", "via": "b", "secret": "b"});
            assert_eq!(add(ops, &a, redeem), None);
            agent_of(
                ops,
                &b,
                2,
                json!({"role": "writer", "any_entry": true}),
                &sign,
            );
            let by_b = endpoint(2);
            assert_eq!(scope(ops, &by_b), (Role::Writer, true));
            // A demotion the fold refuses ends nothing.
            let bad = json!({"type": "role", "endpoint": b, "role": demoted, "seq": "x"});
            assert!(add(ops, &a, sign(bad)).is_some());
            assert_eq!(
                scope(ops, &by_b),
                (Role::Writer, true),
                "refused: {demoted}"
            );
            let role = json!({"type": "role", "endpoint": b, "role": demoted});
            assert_eq!(add(ops, &a, sign(role)), None);
            assert_eq!(
                scope(ops, &by_b),
                (Role::Writer, false),
                "demoted: {demoted}"
            );
            let back = json!({"type": "role", "endpoint": b, "role": "member"});
            assert_eq!(add(ops, &a, sign(back)), None);
            assert_eq!(scope(ops, &by_b), (Role::Writer, false), "no revival");
        }
    }
}
