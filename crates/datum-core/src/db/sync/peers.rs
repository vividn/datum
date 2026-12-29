//! Where this copy last saw the members of its chain (da-rugg8), and the
//! handshake a sync session opens with. Every sync is between members of a
//! chain (da-6177s): `sync_peers` is an address book, and grants nothing.
//! Here rather than
//! in the transport so that every build runs them — the native one's iroh
//! session, and datum.day's, whose transport is in the page and reaches these
//! through the CLI (`datum sync handshake`, da-6kpj5).

use jiff::SignedDuration;
use rusqlite::{params, OptionalExtension};
use serde_json::Value;

use super::chain::{self, Chain};
use super::endpoint;
use crate::db::Db;
use crate::error::{DatumError, Refusal, Result};
use crate::time::{system_timestamp, TimestampExt};

mod presence;

/// A copy of this database that dialing it, or dialing from it, found.
#[derive(Debug, Clone)]
pub struct Peer {
    pub id: String,
    pub label: String,
    /// Where it was last seen, or where a member said it is (the transport's
    /// address, as JSON); empty for a member only `sync record-session` has
    /// named.
    pub addrs: String,
    pub added_at: String,
    pub last_seen: Option<String>,
    /// Synced with: an unrevoked member of this copy's chain.
    pub synced: bool,
}

/// Also the reason a copy signing with this one's own key is refused.
pub const COPY: &str =
    "this peer is a copy of this database (same endpoint key); run `datum sync chain rekey` on one of them";

fn now() -> String {
    system_timestamp().to_rfc3339_secs()
}

/// A new invite secret, and when an invite made now for `expires` ends.
pub fn invite_secret(expires: std::time::Duration) -> (String, String) {
    let expires_at = system_timestamp()
        .plus(expires.try_into().unwrap_or(SignedDuration::MAX))
        .to_rfc3339_secs();
    let secret = rand::random::<[u8; 32]>()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    (secret, expires_at)
}

/// The address a peer told, and what `held` knew of its relay where it named
/// none: a `datum sync` tells it before its relay has answered, which says
/// nothing of the relay, and a browser reaches the peer by no other way
/// (da-d750q). Either not an address, what it told as it is.
fn keeping_relay(told: &str, held: &str) -> String {
    let is_relay = |t: &Value| t.get("Relay").is_some();
    let Ok(mut addr) = serde_json::from_str::<Value>(told) else {
        return told.into();
    };
    let held = serde_json::from_str::<Value>(held).unwrap_or_default();
    let kept = held["addrs"].as_array().into_iter().flatten();
    let kept: Vec<Value> = kept.filter(|t| is_relay(t)).cloned().collect();
    match addr.get_mut("addrs").and_then(Value::as_array_mut) {
        Some(addrs) if !kept.is_empty() && !addrs.iter().any(is_relay) => addrs.extend(kept),
        _ => return told.into(),
    }
    addr.to_string()
}

/// A `sync_peers` row of a copy met by a session, a dial or an address passed
/// on, not only by a vault bundle's word of its version (da_jcu6tib7).
pub(super) const MET: &str = "COALESCE(last_seen, last_error, NULLIF(addrs, '')) IS NOT NULL";

impl Db {
    /// Every peer this copy has recorded, oldest first.
    pub fn sync_peers(&self) -> Result<Vec<Peer>> {
        let mut stmt = self.conn.prepare(
            "SELECT endpoint_id, label, addrs, added_at, last_seen FROM sync_peers ORDER BY added_at",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(Peer {
                    id: r.get(0)?,
                    label: r.get(1)?,
                    addrs: r.get(2)?,
                    added_at: r.get(3)?,
                    last_seen: r.get(4)?,
                    synced: false,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter()
            .map(|p| {
                Ok(Peer {
                    synced: self.sync_is_peer(&p.id)?,
                    ..p
                })
            })
            .collect()
    }

    /// The copies this one syncs with ([`Db::sync_is_peer`]) and those it
    /// carries an order to delete their copy to (da-n0uj1.6), which a dial
    /// to them carries: where it last saw them is what a ticket lists, a
    /// handshake passes on and `sync run` dials (`sync pipe known`).
    pub fn sync_known_peers(&self) -> Result<Vec<Peer>> {
        let wiping = self.sync_wiping()?;
        Ok(self
            .sync_peers()?
            .into_iter()
            .filter(|p| p.synced || wiping.contains(&p.id))
            .collect())
    }

    /// A copy this one syncs with: an unrevoked member of its chain as it
    /// serves it ([`Chain::served`]), or, in none yet, a copy it is joining
    /// one through ([`Db::sync_joining`]).
    pub fn sync_is_peer(&self, id: &str) -> Result<bool> {
        let chain = Chain::served(&self.conn)?;
        if !chain.exists() {
            return Ok(self.sync_joining()?.iter().any(|p| p.id == id));
        }
        Ok(chain.member(id).is_some_and(|m| m.revoked.is_none()))
    }

    /// The copies this one is joining a sync chain through (da-idw54): in
    /// no chain, those that admitted its invite (da-38eye) or that it met in
    /// a handshake whose ops it holds. A first sync carries the inviter's
    /// history before its chain records — what it held got its ops before
    /// its chain began — so a join cut short (a reload, a lost connection)
    /// leaves the copy holding part of it, or nothing at all, and in no
    /// chain yet; these are where it resumes. A copy that left a chain
    /// holds none of its ops, and starting it cleared every mark, so none
    /// of its old peers is one.
    pub fn sync_joining(&self) -> Result<Vec<Peer>> {
        if self.sync_chain()?.exists() {
            return Ok(Vec::new());
        }
        let mut stmt = self.conn.prepare(
            "SELECT endpoint_id, label, addrs, added_at, last_seen FROM sync_peers p
             WHERE redeemed_at IS NOT NULL
                OR EXISTS (SELECT 1 FROM ops WHERE endpoint = p.endpoint_id)
             ORDER BY added_at",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(Peer {
                id: r.get(0)?,
                label: r.get(1)?,
                addrs: r.get(2)?,
                added_at: r.get(3)?,
                last_seen: r.get(4)?,
                synced: true,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Record `id` as a peer, or refresh its label, address and last seen.
    fn sync_record_peer(&self, id: &str, label: &str, addrs: &str) -> Result<()> {
        let held: Option<String> = self
            .conn
            .query_row(
                "SELECT addrs FROM sync_peers WHERE endpoint_id = ?1",
                [id],
                |r| r.get(0),
            )
            .optional()?;
        let addrs = keeping_relay(addrs, held.as_deref().unwrap_or(""));
        self.conn.execute(
            "INSERT INTO sync_peers (endpoint_id, label, addrs, added_at, last_seen)
             VALUES (?1, ?2, ?3, ?4, ?4)
             ON CONFLICT (endpoint_id) DO UPDATE SET
               label = excluded.label, addrs = excluded.addrs, last_seen = excluded.last_seen",
            params![id, label, addrs, now()],
        )?;
        Ok(())
    }

    /// What a dialer labelled `label`, endpoint `id`, is told when `shown`,
    /// this copy's chain with the dialer's records, does not hold it: words
    /// that read on both ends, and what would fix it. One it holds as
    /// removed is told so (da-esct2): no sync of this copy with another
    /// admits it.
    fn not_a_member(&self, label: &str, id: &str, shown: &Chain) -> Result<String> {
        let chain = self.sync_chain()?;
        let no = "not a member of this sync chain";
        let Some(me) = chain.member(&self.sync_endpoint_id()?) else {
            return Ok(no.into());
        };
        let me = &me.label;
        let gone = shown.member(id).and_then(|m| m.revoked.as_deref());
        Ok(match gone {
            Some(at) => format!(
                "{no} as {me} holds it: {label} was removed from it ({}); a new code or \
                 invite brings it back",
                chain::hlc_time(at)
            ),
            None => format!(
                "{no} as {me} holds it: if {label} has joined, sync {me} with the copy that invited it"
            ),
        })
    }

    /// The members' addresses a peer passed on in its handshake (da-fly3f):
    /// `addrs` is a JSON list of them, each naming its `id`. Two copies one
    /// inviter admitted have never dialed each other, and this is how each
    /// learns where the other is. Kept for a member this copy has not itself
    /// seen, or whose last dial did not reach it; an address a handshake gave
    /// stands while it reaches.
    pub fn sync_introduce(&self, addrs: &str) -> Result<()> {
        let addrs: Vec<serde_json::Value> = serde_json::from_str(addrs)
            .map_err(|e| DatumError::Other(format!("not a list of addresses: {e}")))?;
        // The chain is read before the lock (da-8i7f0): as shown, so a copy
        // that joined across a sync floor keeps where its members are (da-52vdj).
        self.compute_then_write_with(
            |_| self.sync_chain_served(),
            |tx, chain| {
                let mine = endpoint(tx)?.id;
                for a in addrs {
                    let member = a["id"].as_str().and_then(|id| chain.member(id));
                    let Some(m) = member.filter(|m| m.endpoint != mine) else {
                        continue;
                    };
                    // A handshake's address stands while it reaches the member: one
                    // never seen takes the newest passed on, one seen takes it while it
                    // has none or its last dial reached nothing there (it moved relay).
                    tx.execute(
                        "INSERT INTO sync_peers (endpoint_id, label, addrs, added_at)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (endpoint_id) DO UPDATE SET addrs = excluded.addrs
                 WHERE last_seen IS NULL OR addrs = '' OR last_error_offline = 1",
                        params![m.endpoint, m.label, a.to_string(), now()],
                    )?;
                }
                Ok(())
            },
        )
    }

    /// A session's handshake, as it bears on this copy: `id` introduced
    /// itself as `label` at `addrs`. Dialed (it answered this copy's dial):
    /// recorded, and marked as where this copy redeemed `invite`, when it
    /// did. Served (it dialed this copy): admitted — a member, or the
    /// redeemer of `invite` — and recorded; anyone else is refused, and the
    /// error says why. An invite presented is redeemed or refused, even by a
    /// member: one use. A redeemer says which `chain` it is in (empty: none);
    /// one in another chain is refused, as is one that does not say, since a
    /// copy belongs to one chain (da-mepav). It says how many entries it
    /// `holds` too, which a reader invite refuses (da-tti3w). Whether `id` is
    /// new to this copy comes back. A paused copy refuses every session
    /// (da-wlbyx).
    ///
    /// A member admitted since this copy last synced is no member as this
    /// copy holds the chain, and is refused as [`Refusal::NotMember`]. Asked
    /// again with `records`, the dialer's own chain records as op lines, it
    /// is admitted when they make it one (da-2u95o: [`Chain::load_with`]).
    /// Nothing of a member's is kept: the session brings every op this copy
    /// lacks, those among them. A reader brings none but its own, so its
    /// records are kept (da-91wab): folded as any received, past what this
    /// copy lacks of its inviter's.
    #[allow(clippy::too_many_arguments)]
    pub fn sync_handshake(
        &self,
        id: &str,
        label: &str,
        addrs: &str,
        invite: Option<&str>,
        chain: Option<&str>,
        holds: u64,
        records: Option<&str>,
        dialed: bool,
    ) -> Result<bool> {
        super::pause::refuse_paused(&self.conn)?;
        super::debug::refuse(&self.conn)?;
        let refuse = |why: String| Err(DatumError::Other(why));
        if let Some(why) = chain::label_problem(label) {
            return refuse(why);
        }
        if id == self.sync_endpoint_id()? {
            return refuse(COPY.into());
        }
        // Past its code's expiry, no session of it syncs with this copy, the
        // revoke written or not: one waits for a pull past the expiry, which
        // may not come (§4.2, da_lxjorzhv).
        if let Some(e) = self.sync_chain()?.lapsed(id) {
            return refuse(format!(
                "{label}'s agent code expired ({e}); {}",
                chain::NEW_CODE
            ));
        }
        let known = self.sync_is_peer(id)?;
        if !dialed {
            match invite {
                Some(secret) => match chain {
                    None => {
                        return refuse(format!(
                        "{label} does not say which sync chain it is in: update its datum to join"
                    ))
                    }
                    Some(c) if !c.is_empty() && c != self.sync_chain()?.id => {
                        return refuse(format!(
                            "{label} is in another sync chain ({c}); a copy belongs to one chain"
                        ))
                    }
                    Some(_) => self.sync_admit(id, label, secret, holds)?,
                },
                None if known => {}
                None => {
                    let (shown, read) = Chain::load_with(&self.conn, records.unwrap_or(""))?;
                    // Kept, as a reader's (da-91wab) and a member's
                    // (da-52vdj): a member that joined across a floor holds
                    // its admission only waiting, which no session relays,
                    // so this copy learns of it here, before any entry op.
                    match shown.member(id).filter(|m| m.revoked.is_none()) {
                        Some(_) if !read.is_empty() => {
                            self.sync_apply(&read)?;
                        }
                        Some(_) => {}
                        None => {
                            return Err(DatumError::Refused(
                                Refusal::NotMember,
                                self.not_a_member(label, id, &shown)?,
                            ));
                        }
                    }
                }
            }
        }
        // Asked who it is where it writes: a session's file purged since the
        // look above keeps no row of its peer (da-otz0d).
        self.write_with(|tx| {
            endpoint(tx)?;
            self.sync_record_peer(id, label, addrs)?;
            if dialed && invite.is_some() {
                tx.execute(
                    "UPDATE sync_peers SET redeemed_at = ?2 WHERE endpoint_id = ?1",
                    params![id, now()],
                )?;
                // Admitted: its pending join is over (da-4qpwf).
                tx.execute("DELETE FROM _meta WHERE key = 'sync_join'", [])?;
            }
            Ok::<_, DatumError>(())
        })?;
        Ok(!known)
    }
}

#[cfg(test)]
mod tests {
    use super::super::Op;
    use super::*;
    use serde_json::{json, Value};
    use std::collections::BTreeMap;

    fn id(db: &Db) -> String {
        db.sync_endpoint_id().unwrap()
    }

    fn genesis(db: &Db, label: &str) {
        let record = json!({"type": "genesis", "chain": "c1", "admins": [], "label": label});
        db.sync_chain_write(record, true).unwrap();
    }

    /// `member` admits `copy` by a new invite granting `caps`, and sends it
    /// all it holds.
    fn admit(member: &Db, copy: &Db, label: &str, caps: Value) {
        let invite = json!({
            "type": "invite", "chain": "c1", "invite_id": label, "caps": caps,
            "secret_hash": chain::secret_hash(label), "expires": "2099-01-01T00:00:00Z",
        });
        member.sync_chain_write(invite, true).unwrap();
        let hello = member.sync_handshake(
            &id(copy),
            label,
            "{}",
            Some(label),
            Some(""),
            0,
            None,
            false,
        );
        assert!(hello.unwrap());
        send(member, copy);
    }

    /// An admission a later-heard record takes back (vremya on #2943): `b`,
    /// a reader since before it admitted `x`, never admitted it, so `x`, in
    /// no membership, no revoke, keeps no entry applied.
    #[test]
    fn an_entry_goes_with_the_admission_of_its_writer() {
        let log = |db: &Db, field: &str| {
            let point = crate::entry::Verb::Point;
            let e = crate::entry::Entry::new(field, point, None, None, None, None, "t");
            db.insert_entry(&e).unwrap();
        };
        let lines = |db: &Db| db.sync_ops_since(&BTreeMap::new(), false, None).unwrap();
        let [a, b, x, d, whole] = [(); 5].map(|()| Db::open_in_memory().unwrap());
        genesis(&a, "a");
        admit(&a, &b, "b", json!({}));
        let first = lines(&a);
        // `b` has not heard it is a reader when it admits `x`.
        log(&a, "water");
        let role = json!({"type": "role", "chain": "c1", "endpoint": id(&b), "role": "reader"});
        a.sync_chain_write(role, true).unwrap();
        admit(&b, &x, "x", json!({}));
        log(&x, "tea");
        let holds = |db: &Db, field: &str| {
            let sql = "SELECT 1 FROM entries WHERE field = ?1";
            db.conn.prepare(sql).unwrap().exists([field]).unwrap()
        };
        d.sync_apply(&lines(&x).join("\n")).unwrap();
        assert!(holds(&d, "tea"), "{:?}", d.sync_chain().unwrap().members);

        // The role record alone, `a`'s water before it missing: folded ahead.
        let rest: Vec<String> = (lines(&a).into_iter())
            .filter(|l| !first.contains(l))
            .collect();
        let (records, water): (Vec<_>, Vec<_>) =
            (rest.into_iter()).partition(|l| Op::parse(l).unwrap().is_chain());
        let s = d.sync_apply(&records.join("\n")).unwrap();
        assert_eq!(s.held, records.len(), "a gap before it: {s:?}");
        assert!(d.sync_chain().unwrap().member(&id(&x)).is_none());
        assert!(!holds(&d, "tea"), "its writer was never admitted");

        // As a copy that heard it all at once.
        d.sync_apply(&water.join("\n")).unwrap();
        whole
            .sync_apply(&[lines(&a), lines(&x)].concat().join("\n"))
            .unwrap();
        assert!(holds(&d, "water") && !holds(&whole, "tea"));
        let hash = |db: &Db| db.sync_state_hash(None).unwrap();
        assert_eq!(hash(&d), hash(&whole));
    }

    /// A catch-up from two members that brings `x`'s
    /// entries from `b` before its admission from `a` (vremya on #2943):
    /// they wait, no vector claiming them, and apply once it folds.
    #[test]
    fn a_chunk_of_entries_before_their_writers_admission_waits_for_it() {
        let [a, b, x, d] = [(); 4].map(|()| Db::open_in_memory().unwrap());
        genesis(&a, "a");
        admit(&a, &b, "b", json!({}));
        admit(&a, &d, "d", json!({}));
        admit(&a, &x, "x", json!({}));
        for field in ["tea", "coffee", "water"] {
            let point = crate::entry::Verb::Point;
            let e = crate::entry::Entry::new(field, point, None, None, None, None, "t");
            x.insert_entry(&e).unwrap();
        }
        send(&x, &a);
        send(&x, &b);
        let me = id(&x);
        // What `d` lacks as `db` sends it, `x`'s own ops or the rest.
        let part = |db: &Db, own: bool| -> Vec<String> {
            let lacks = db.sync_ops_since(&d.sync_vector().unwrap(), false, None);
            (lacks.unwrap().into_iter())
                .filter(|l| (Op::parse(l).unwrap().endpoint == me) == own)
                .collect()
        };
        let (first, second) = (part(&a, false), part(&b, true));
        assert!(!second.is_empty());

        let s = d.sync_apply(&second.join("\n")).unwrap();
        assert_eq!((s.applied, s.held), (0, second.len()), "{s:?}");
        assert!(s.refused.is_empty(), "{s:?}");
        assert!(!d.sync_vector().unwrap().contains_key(&me));
        let s = d.sync_apply(&first.join("\n")).unwrap();
        assert_eq!((s.held, s.refused.len()), (0, 0), "{s:?}");
        assert_eq!(d.sync_vector().unwrap(), a.sync_vector().unwrap());
        let hash = |db: &Db| db.sync_state_hash(None).unwrap();
        assert_eq!(hash(&d), hash(&a));
    }

    /// As above, `x`'s first op an edit of an entry `d` holds, which names that
    /// entry's ops and not `x`'s admission: refused as a stranger's while no
    /// admission is here, the vector saying only what is, and applied as the
    /// admission folds, nothing left refused or warned of.
    #[test]
    fn an_edit_before_its_writers_admission_applies_once_it_folds() {
        let [a, x, d] = [(); 3].map(|()| Db::open_in_memory().unwrap());
        genesis(&a, "a");
        let point = crate::entry::Verb::Point;
        let e = crate::entry::Entry::new("tea", point, None, None, None, None, "t");
        a.insert_entry(&e).unwrap();
        admit(&a, &d, "d", json!({}));
        admit(&a, &x, "x", json!({}));
        x.soft_delete_entry(e.hid.as_str()).unwrap();
        send(&x, &a);
        let me = id(&x);
        let lacks = a.sync_ops_since(&d.sync_vector().unwrap(), false, None);
        let (theirs, records): (Vec<_>, Vec<_>) =
            (lacks.unwrap().into_iter()).partition(|l| Op::parse(l).unwrap().endpoint == me);
        let hash = |db: &Db| db.sync_state_hash(None).unwrap();

        let before = hash(&d);
        let s = d.sync_apply(&theirs.join("\n")).unwrap();
        assert!(!theirs.is_empty());
        assert_eq!((s.applied, s.refused.len()), (0, theirs.len()), "{s:?}");
        assert_eq!(hash(&d), before, "no entry moved");
        d.sync_apply(&records.join("\n")).unwrap();
        let count = |sql: &str| -> i64 { d.conn.query_row(sql, [], |r| r.get(0)).unwrap() };
        assert_eq!(count("SELECT COUNT(*) FROM ops WHERE applied != 1"), 0);
        assert_eq!(
            count("SELECT COUNT(*) FROM sync_notices WHERE kind = 'refused'"),
            0
        );
        assert_eq!(d.sync_vector().unwrap(), a.sync_vector().unwrap());
        assert!(hash(&d) == hash(&a) && hash(&d) != before);
    }

    /// A chain `c1` on `a` holding a standing admission for `device`, by
    /// `standing`'s fields beside it, and how `a`'s door takes `copy`'s claim.
    fn standing(a: &Db, device: &[u8; 32], with: Value) -> String {
        let key = chain::bind_device(device, "", "").0;
        let mut standing =
            json!({"type": "standing", "chain": "c1", "device": key, "caps": {}, "label": "agent"});
        standing
            .as_object_mut()
            .unwrap()
            .extend(with.as_object().unwrap().clone());
        a.sync_chain_write(standing, true).unwrap();
        key
    }

    fn knock(member: &Db, copy: &Db, invite: Option<&str>, records: Option<&str>) -> Result<bool> {
        member.sync_handshake(
            &id(copy),
            "agent",
            "{}",
            invite,
            Some(""),
            0,
            records,
            false,
        )
    }

    /// A copy is admitted by its device's standing admission (da-zkwiu,
    /// da-tkbtu), its own claim in an invite's place: a session (§4.2), and
    /// two sessions retire neither. Removed, it is admitted again by neither
    /// route: the fold leaves it out, and a record of an endpoint held as
    /// revoked is never read (vremya's, on #2030).
    #[test]
    fn a_removed_session_is_admitted_again_by_no_route() {
        let [a, b, x, y] = [(); 4].map(|()| Db::open_in_memory().unwrap());
        genesis(&a, "a");
        admit(&a, &b, "b", json!({}));
        let device = [7u8; 32];
        standing(&a, &device, json!({}));
        let own = |proof: &str| proof.strip_prefix(chain::STANDING).unwrap().to_string();
        let proof = x.sync_standing_claim(&device, "c1").unwrap();
        knock(&a, &x, Some(&proof), None).unwrap();
        let proof = y.sync_standing_claim(&device, "c1").unwrap();
        knock(&a, &y, Some(&proof), None).unwrap();
        let revoke = json!({"type": "revoke", "chain": "c1", "endpoint": id(&x), "seq": 1});
        a.sync_chain_write(revoke, true).unwrap();
        send(&a, &b);
        let held = b.sync_chain().unwrap();
        assert!(
            held.member(&id(&y)).unwrap().revoked.is_none(),
            "x retired no one"
        );
        assert!(held.member(&id(&x)).unwrap().revoked.is_some());

        let again = x.sync_standing_claim(&device, "c1").unwrap();
        let refused = knock(&b, &x, Some(&again), None).unwrap_err().to_string();
        assert!(refused.contains("was removed from it"), "{refused}");
        let (shown, read) = Chain::load_with(&b.conn, &own(&again)).unwrap();
        assert_eq!(read, "", "a revoked endpoint's records are never read");
        assert!(shown.member(&id(&x)).unwrap().revoked.is_some());
        assert!(knock(&b, &x, None, Some(&own(&again))).is_err());
        assert!(b
            .sync_chain()
            .unwrap()
            .member(&id(&x))
            .unwrap()
            .revoked
            .is_some());
    }

    /// A member in a chain with a vault that no pull of its has reached past
    /// a code's expiry writes no revoke (da_lxjorzhv), and its door still
    /// ends the code: a session admitted before the expiry, dialing after it,
    /// is refused, so none of its later ops lands here (vremya, on #2638).
    #[test]
    fn a_session_past_its_expiry_is_refused_with_no_pull_and_no_revoke() {
        let [a, x] = [(); 2].map(|()| Db::open_in_memory().unwrap());
        genesis(&a, "a");
        a.vault_new_epoch(chain::ALL).unwrap();
        let device = [8u8; 32];
        let soon = system_timestamp() + SignedDuration::from_millis(300);
        standing(&a, &device, json!({"expires": soon.to_rfc3339()}));
        let proof = x.sync_standing_claim(&device, "c1").unwrap();
        knock(&a, &x, Some(&proof), None).unwrap();
        assert!(
            knock(&a, &x, None, None).is_ok(),
            "a session before the expiry"
        );
        std::thread::sleep(std::time::Duration::from_millis(400));
        a.sync_end_expired_standings().unwrap();
        let revokes = "SELECT COUNT(*) FROM ops WHERE body LIKE '%revoke_standing%'";
        let revokes: i64 = a.conn.query_row(revokes, [], |r| r.get(0)).unwrap();
        assert_eq!(revokes, 0, "no pull past the expiry");
        let refused = knock(&a, &x, None, None).unwrap_err().to_string();
        assert!(
            refused.contains("agent code expired") && refused.ends_with(chain::NEW_CODE),
            "{refused}"
        );
    }

    /// A claim dated past how far a received op may run ahead of the
    /// member's clock is refused at the door, which holds nothing of it
    /// (da-mmcbl): applied, it would be held, and the admit after it refused.
    #[test]
    fn a_claim_dated_far_ahead_is_refused_and_not_held() {
        let [a, x, y] = [(); 3].map(|()| Db::open_in_memory().unwrap());
        genesis(&a, "a");
        let device = [7u8; 32];
        standing(&a, &device, json!({}));
        crate::db::sync::SKEW.with(|s| s.set(3_600_000));
        let proof = x.sync_standing_claim(&device, "c1").unwrap();
        crate::db::sync::SKEW.with(|s| s.set(0));
        let refused = knock(&a, &x, Some(&proof), None).unwrap_err().to_string();
        assert!(
            refused.contains("dated ahead of this copy's clock"),
            "{refused}"
        );
        let held: i64 = a
            .conn
            .query_row(
                "SELECT COUNT(*) FROM ops WHERE endpoint = ?1",
                [id(&x)],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(held, 0, "nothing of the dial is held");
        // x's clock passed its own fast op, so a copy on time is another.
        let proof = y.sync_standing_claim(&device, "c1").unwrap();
        assert!(
            knock(&a, &y, Some(&proof), None).unwrap(),
            "a copy on time is admitted"
        );
    }

    /// A revoke and an expiry converge (vremya's, on #2030): a member that
    /// has not heard of the revoke admits a copy, and once the revoke reaches
    /// it, every copy folds the copy's claim after it and refuses it; past
    /// `expires` by the member's clock, its door admits no new session,
    /// whenever the claim says it was made, and writes no revoke before the
    /// exchanges (da_lxjorzhv).
    #[test]
    fn a_standing_admit_after_its_revoke_or_expiry_admits_no_one() {
        let [a, b, x, y] = [(); 4].map(|()| Db::open_in_memory().unwrap());
        genesis(&a, "a");
        admit(&a, &b, "b", json!({}));
        let device = [7u8; 32];
        let key = standing(&a, &device, json!({}));
        send(&a, &b);
        let revoke = json!({"type": "revoke_standing", "chain": "c1", "device": key});
        a.sync_chain_write(revoke, true).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        let proof = y.sync_standing_claim(&device, "c1").unwrap();
        knock(&b, &y, Some(&proof), None).unwrap();
        assert!(
            b.sync_chain().unwrap().member(&id(&y)).is_some(),
            "b had not heard"
        );
        send(&a, &b);
        send(&b, &a);
        for c in [&a, &b] {
            assert!(c.sync_chain().unwrap().member(&id(&y)).is_none(), "undone");
        }
        let refused = knock(
            &a,
            &x,
            Some(&x.sync_standing_claim(&device, "c1").unwrap()),
            None,
        );
        let refused = refused.unwrap_err().to_string();
        // One line, saying why and the fix (da-esct2).
        let fix = format!("; {}", chain::NEW_CODE);
        assert!(
            refused.contains("standing admission was revoked")
                && refused.ends_with(&fix)
                && !refused.contains('\n'),
            "{refused}"
        );

        let device = [8u8; 32];
        let soon = system_timestamp() + SignedDuration::from_millis(300);
        standing(&a, &device, json!({"expires": soon.to_rfc3339()}));
        let proof = x.sync_standing_claim(&device, "c1").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(400));
        // Dated before the expiry, it would stand (§4.2), but the door is past it.
        let refused = knock(&a, &x, Some(&proof), None).unwrap_err().to_string();
        assert!(
            refused.contains("standing admission expired") && refused.ends_with(&fix),
            "{refused}"
        );
        let claim = y.sync_standing_claim(&device, "c1").unwrap();
        let refused = knock(&a, &y, Some(&claim), None).unwrap_err().to_string();
        assert!(refused.contains("standing admission expired"), "{refused}");
    }

    /// A device signed in to the chain's account admits itself (da-nf1p4):
    /// the invite its account key signed rides in its secret, and a member
    /// lacking it writes it, then admits, once. One a key no admin holds
    /// signed admits no one.
    #[test]
    fn an_invite_its_account_signed_admits_the_device_that_brings_it() {
        let [a, b, c] = [(); 3].map(|()| Db::open_in_memory().unwrap());
        let account = chain::account_keys(&[7; 32]);
        let key = chain::ed25519_admin_key(&account.sign);
        let mut g = json!({"type": "genesis", "chain": "c1", "label": "a",
                           "admins": [{"key": key, "label": "account"}]});
        g["sig"] = chain::sign_ed25519(&g, &account.sign).into();
        a.sync_chain_write(g, true).unwrap();
        let carried = |secret: &str, by: &[u8; 32]| {
            let mut r = json!({
                "type": "invite", "chain": "c1", "invite_id": secret, "caps": {},
                "secret_hash": chain::secret_hash(secret), "expires": "2099-01-01T00:00:00Z",
            });
            r["sig"] = chain::sign_ed25519(&r, by).into();
            chain::carry_invite(secret, &r)
        };
        let hello = |db: &Db, label: &str, secret: &str| {
            a.sync_handshake(&id(db), label, "{}", Some(secret), Some(""), 0, None, false)
        };
        let ops = || a.sync_chain_records().unwrap().len();
        let held = ops();
        let why = hello(&c, "c", &carried("s2", &[9; 32]))
            .unwrap_err()
            .to_string();
        assert!(why.contains("the invite c brought"), "{why}");
        // Refused, the record it wrote is rolled back: nothing to sync.
        assert_eq!(ops(), held);
        assert!(a.sync_chain().unwrap().member(&id(&c)).is_none());
        let own = carried("s1", &account.sign);
        assert!(hello(&b, "b", &own).unwrap());
        assert!(a.sync_chain().unwrap().member(&id(&b)).is_some());
        let again = hello(&b, "b", &own).unwrap_err().to_string();
        assert!(again.contains("invite already used"), "{again}");
        send(&a, &b);
        assert!(b.sync_chain().unwrap().member(&id(&b)).is_some());
    }

    /// The account record lists full members alone (da-omsdk): a device
    /// joining through it sends its full member's secret to each listed
    /// member in turn, and a reader or a writer, which admits no one, would
    /// hold it and could redeem it first.
    #[test]
    fn the_account_record_lists_no_reader_or_writer() {
        let [a, b, r, w] = [(); 4].map(|()| Db::open_in_memory().unwrap());
        let account = chain::account_keys(&[7; 32]);
        let key = chain::ed25519_admin_key(&account.sign);
        let mut g = json!({"type": "genesis", "chain": "c1", "label": "a",
                           "admins": [{"key": key, "label": "account"}]});
        g["sig"] = chain::sign_ed25519(&g, &account.sign).into();
        a.sync_chain_write(g, true).unwrap();
        let join = |db: &Db, label: &str, caps: Value| {
            let mut i = json!({
                "type": "invite", "chain": "c1", "invite_id": label, "caps": caps,
                "secret_hash": chain::secret_hash(label), "expires": "2099-01-01T00:00:00Z",
            });
            i["sig"] = chain::sign_ed25519(&i, &account.sign).into();
            let secret = chain::carry_invite(label, &i);
            let hello = a.sync_handshake(
                &id(db),
                label,
                "{}",
                Some(&secret),
                Some(""),
                0,
                None,
                false,
            );
            assert!(hello.unwrap());
        };
        join(&b, "b", json!({}));
        join(&r, "r", json!({"role": "reader"}));
        join(&w, "w", json!({"role": "writer"}));
        let listed = a.sync_account_listed(&key, "datum").unwrap().unwrap();
        assert_eq!(listed.members, [id(&a), id(&b)]);
    }

    /// F20 (da-3bkpl): a joiner sends its account's invite to every member
    /// it dials, a reader too where a record lists one. The invite names the
    /// joiner, so the reader, redeeming it first from a fresh endpoint, is
    /// refused and writes nothing, and the joiner is admitted after it.
    #[test]
    fn an_account_join_invite_admits_the_joiner_alone() {
        let [a, r, x, j] = [(); 4].map(|()| Db::open_in_memory().unwrap());
        let account = chain::account_keys(&[7; 32]);
        let key = chain::ed25519_admin_key(&account.sign);
        let mut g = json!({"type": "genesis", "chain": "c1", "label": "a",
                           "admins": [{"key": key, "label": "account"}]});
        g["sig"] = chain::sign_ed25519(&g, &account.sign).into();
        a.sync_chain_write(g, true).unwrap();
        let carried = |secret: &str, caps: Value, redeemer: &Db| {
            let mut i = json!({
                "type": "invite", "chain": "c1", "invite_id": secret, "caps": caps,
                "secret_hash": chain::secret_hash(secret), "expires": "2099-01-01T00:00:00Z",
                "redeemer": id(redeemer),
            });
            i["sig"] = chain::sign_ed25519(&i, &account.sign).into();
            chain::carry_invite(secret, &i)
        };
        let hello = |db: &Db, secret: &str| {
            a.sync_handshake(&id(db), "", "{}", Some(secret), Some(""), 0, None, false)
        };
        assert!(hello(&r, &carried("r", json!({"role": "reader"}), &r)).unwrap());
        let joins = carried("j", json!({}), &j);
        let ops = || a.sync_chain_records().unwrap().len();
        let held = ops();
        // The reader holds the joiner's secret: from its own endpoint or a
        // fresh one, it admits neither.
        for taker in [&r, &x] {
            let why = hello(taker, &joins).unwrap_err().to_string();
            assert!(why.contains("the invite admits another endpoint"), "{why}");
        }
        assert_eq!(ops(), held);
        assert!(a.sync_chain().unwrap().member(&id(&x)).is_none());
        assert!(hello(&j, &joins).unwrap());
        let chain = a.sync_chain().unwrap();
        assert_eq!(chain.member(&id(&j)).unwrap().role(), chain::Role::Member);
        assert_eq!(chain.member(&id(&r)).unwrap().role(), chain::Role::Reader);
    }

    /// A session's file purged under it takes no peer row (da-otz0d): each of
    /// the three that write one asks who the copy is, and no key is minted.
    #[test]
    fn a_sessions_purged_file_takes_no_peer_row() {
        let db = Db::open_in_memory().unwrap();
        db.sync_session_as(Some(&id(&db)));
        db.force_recreate_schema().unwrap();
        let peer = "ab".repeat(32);
        let hello = db.sync_handshake(&peer, "b", "{}", None, None, 0, None, true);
        let ended = db.sync_record_session(&peer, None, Some(true), None, false);
        let met = db.sync_introduce(&json!([{ "id": peer }]).to_string());
        db.sync_session_as(None);
        for refused in [hello.map(drop), ended, met] {
            let why = refused.unwrap_err().to_string();
            assert!(why.contains("endpoint key changed"), "{why}");
        }
        let rows = "SELECT (SELECT COUNT(*) FROM sync_peers) + (SELECT COUNT(*) FROM sync_local)";
        let rows: i64 = db.conn.query_row(rows, [], |r| r.get(0)).unwrap();
        assert_eq!(rows, 0);
    }

    /// A member's word of when it reached the chain (da_hovcm9gb) is kept
    /// only as its own key signed it for this chain, the newest one, and only
    /// while it is a live member; a copy keeps no word of itself.
    #[test]
    fn a_members_presence_is_its_own_newest_word_while_it_is_one() {
        let [a, b] = [(); 2].map(|()| Db::open_in_memory().unwrap());
        genesis(&a, "a");
        admit(&a, &b, "b", json!({}));
        let word = b.sync_presence().unwrap().remove(0);
        let at = |w: &str| {
            serde_json::from_str::<Value>(w).unwrap()["at"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        let forged = word.replace(&at(&word), "2026-01-01T00:00:00Z");
        let mine = a.sync_presence().unwrap();
        a.sync_keep_presence(&json!([forged, mine[0]]).to_string())
            .unwrap();
        assert!(
            a.sync_reached().unwrap().is_empty(),
            "a forged word, or a's own"
        );
        a.sync_keep_presence(&json!([word]).to_string()).unwrap();
        assert_eq!(a.sync_reached().unwrap().get(&id(&b)), Some(&at(&word)));
        // What a passes on is its own fresh word and b's, as b signed it.
        assert_eq!(a.sync_presence().unwrap()[1], word);

        let held: String = a
            .conn
            .query_row(
                "SELECT value FROM _meta WHERE key = 'sync_presence'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let older = held.replace(&at(&word), "2000-01-01T00:00:00Z");
        a.conn
            .execute(
                "UPDATE _meta SET value = ?1 WHERE key = 'sync_presence'",
                [&older],
            )
            .unwrap();
        a.sync_keep_presence(&json!([word]).to_string()).unwrap();
        assert_eq!(
            a.sync_reached().unwrap().get(&id(&b)),
            Some(&at(&word)),
            "the newer wins"
        );

        let revoke = json!({"type": "revoke", "chain": "c1", "endpoint": id(&b)});
        a.sync_chain_write(revoke, true).unwrap();
        assert!(
            a.sync_reached().unwrap().is_empty(),
            "an expelled member's word"
        );
        assert_eq!(a.sync_presence().unwrap().len(), 1);
    }

    /// A member's address a third copy passes on (da_0qytjlc9) stands in for the
    /// one a handshake gave once a dial there reached nothing: a browser that
    /// moved relay is found again. Its newest op is when it was last heard of,
    /// through any copy.
    #[test]
    fn a_member_heard_of_since_is_dialed_where_it_is() {
        let [a, b] = [(); 2].map(|()| Db::open_in_memory().unwrap());
        genesis(&a, "a");
        admit(&a, &b, "b", json!({}));
        let addr = || {
            let sql = "SELECT addrs FROM sync_peers WHERE endpoint_id = ?1";
            a.conn
                .query_row(sql, [id(&b)], |r| r.get::<_, String>(0))
                .unwrap()
        };
        let moved = json!([{ "id": id(&b), "addrs": ["moved"] }]).to_string();
        let held = addr();
        a.sync_introduce(&moved).unwrap();
        assert_eq!(
            addr(),
            held,
            "a handshake's address stands while it reaches"
        );
        a.sync_record_session(&id(&b), None, None, Some("could not reach b"), true)
            .unwrap();
        a.sync_introduce(&moved).unwrap();
        assert!(addr().contains("moved"), "{}", addr());

        let status = |db: &Db| {
            db.sync_status()
                .unwrap()
                .into_iter()
                .find(|p| p.endpoint == id(&b))
                .unwrap()
        };
        assert_eq!(status(&a).last_heard, None);
        a.conn
            .execute(
                "INSERT INTO ops (endpoint, seq, hlc, hid, slug, kind, applied, body)
                 VALUES (?1, 1, '2099-01-01T00:00:00.000Z/0000', 'h', 's', 'create', 1, '{}')",
                [id(&b)],
            )
            .unwrap();
        let heard = Some("2099-01-01T00:00:00.000Z");
        assert_eq!(status(&a).last_heard.as_deref(), heard);
        // A chain record it signs later, a rename say, is no entry.
        let newest = || {
            a.conn
                .query_row(crate::db::sync::status::NEWEST_OP, [id(&b)], |r| {
                    r.get::<_, String>(0)
                })
                .unwrap()
        };
        a.conn
            .execute(
                "INSERT INTO ops (endpoint, seq, hlc, hid, slug, kind, applied, body)
                 VALUES (?1, 2, '2099-02-01T00:00:00.000Z/0000', '~chain', '', 'describe', 1, '{}')",
                [id(&b)],
            )
            .unwrap();
        assert_eq!(newest(), "2099-01-01T00:00:00.000Z/0000");
    }

    /// A floor's warning is read with its time (da_lgraujlz): a member read
    /// below the floor at a handshake is apart until a later read says it
    /// updated, a vault bundle's included, or an entry op it signed after the
    /// read is applied here. A bundle written before the read lowers nothing,
    /// and a chain record or a held op says nothing of its version.
    #[test]
    fn a_floors_warning_clears_once_a_later_read_or_op_says_it_updated() {
        use crate::migrations::{CURRENT_SCHEMA_VERSION, SYNC_FLOOR};
        let [a, b] = [(); 2].map(|()| Db::open_in_memory().unwrap());
        genesis(&a, "a");
        admit(&a, &b, "b", json!({}));
        let apart = || a.sync_floors_apart().unwrap().contains_key(&id(&b));
        let old = SYNC_FLOOR - 1;
        let now = CURRENT_SCHEMA_VERSION;
        let bundle = |schema, at| {
            a.sync_record_version(&id(&b), "v", schema, Some(schema), Some(at))
                .unwrap();
        };
        a.sync_record_version(&id(&b), "v", old, Some(old), None)
            .unwrap();
        assert!(apart());
        bundle(now, "2000-01-01T00:00:00.000Z");
        assert!(apart(), "a bundle written before the handshake");
        bundle(now, "2099-01-01T00:00:00.000Z");
        assert!(!apart(), "a bundle written since says it updated");
        bundle(old, "2098-01-01T00:00:00.000Z");
        assert!(!apart(), "an older bundle lowers nothing");

        a.sync_record_version(&id(&b), "v", old, Some(old), None)
            .unwrap();
        assert!(apart());
        let op = |seq: i64, hid: &str, applied: i64| {
            a.conn
                .execute(
                    "INSERT INTO ops (endpoint, seq, hlc, hid, slug, kind, applied, body)
                     VALUES (?1, ?2, '2099-01-01T00:00:00.000Z/0000', ?3, 's', 'create', ?4, '{}')",
                    params![id(&b), seq, hid, applied],
                )
                .unwrap();
        };
        op(1, "~chain", 1);
        op(2, "h", 0);
        assert!(apart(), "a chain record or a held op");
        op(3, "h", 1);
        assert!(!apart(), "an entry op it signed since, applied here");
    }

    /// A peer that is down fails alike each time it is dialed, and the
    /// second failure writes nothing (da-u1ul1): no row changes and no
    /// statement writes. Another error, a vector or a success writes.
    #[test]
    fn a_failure_the_row_already_says_writes_nothing() {
        let [a, b] = [(); 2].map(|()| Db::open_in_memory().unwrap());
        genesis(&a, "a");
        admit(&a, &b, "b", json!({}));
        let row = || {
            let sql = "SELECT json_array(last_seen, last_vector, last_error, last_error_at)
                       FROM sync_peers WHERE endpoint_id = ?1";
            a.conn
                .query_row(sql, [id(&b)], |r| r.get::<_, String>(0))
                .unwrap()
        };
        let fail = |why: &str, vector: Option<&BTreeMap<String, i64>>| {
            let changes = a.conn.total_changes();
            a.sync_record_session(&id(&b), vector, None, Some(why), true)
                .unwrap();
            a.conn.total_changes() - changes
        };
        assert_eq!(fail("could not reach b: timed out", None), 1);
        let failed = row();
        std::thread::sleep(std::time::Duration::from_millis(1100));
        assert_eq!(fail("could not reach b: timed out", None), 0);
        assert_eq!(row(), failed);
        let vector = BTreeMap::from([(id(&a), 3)]);
        assert_eq!(fail("could not reach b: timed out", Some(&vector)), 1);
        assert_eq!(fail("could not reach b: timed out", Some(&vector)), 0);
        assert_eq!(fail("could not reach b: refused", None), 1);
        a.sync_record_session(&id(&b), None, None, None, false)
            .unwrap();
        assert_eq!(fail("could not reach b: refused", None), 1);
        // The same words, reached this time: a change of phase is written.
        let changes = a.conn.total_changes();
        a.sync_record_session(
            &id(&b),
            None,
            None,
            Some("could not reach b: refused"),
            false,
        )
        .unwrap();
        assert_eq!(a.conn.total_changes() - changes, 1);
    }

    /// A handshake is seeing a member, not syncing with it (da-cthk5): a
    /// session cut short after one leaves `last_synced` as it was, and only
    /// one that ends well moves it.
    #[test]
    fn a_handshake_alone_is_no_sync() {
        let [a, b] = [(); 2].map(|()| Db::open_in_memory().unwrap());
        genesis(&a, "a");
        admit(&a, &b, "b", json!({}));
        let times = || {
            let p = a
                .sync_status()
                .unwrap()
                .into_iter()
                .find(|p| p.endpoint == id(&b));
            p.map(|p| (p.last_seen.is_some(), p.last_synced))
        };
        assert_eq!(times(), Some((true, None)));
        a.sync_record_session(&id(&b), None, None, Some("connection lost"), false)
            .unwrap();
        assert_eq!(times(), Some((true, None)));
        a.sync_record_session(&id(&b), None, None, None, false)
            .unwrap();
        assert!(times().unwrap().1.is_some());
    }

    /// `from` sends `to` what it lacks, as a session does.
    fn send(from: &Db, to: &Db) {
        let ops = from.sync_ops_since(&to.sync_vector().unwrap(), false, Some(&id(to)));
        to.sync_apply(&ops.unwrap().join("\n")).unwrap();
    }

    fn log(db: &Db, field: &str) {
        let verb = crate::entry::Verb::Point;
        let e = crate::entry::Entry::new(field, verb, None, None, None, None, "t");
        db.insert_entry(&e).unwrap();
    }

    fn fields(db: &Db) -> String {
        let sql =
            "SELECT COALESCE(GROUP_CONCAT(field), '') FROM (SELECT field FROM entries ORDER BY 1)";
        db.conn.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    /// An order that a copy delete itself (da-n0uj1.6) is carried by each
    /// member that writes, and carried out only by the copy it names, once
    /// that copy's own fold takes it: another copy's order deletes nothing,
    /// nor does one rewritten to name it, which no longer carries its
    /// writer's signature. The copy that obeys holds nothing and is in no
    /// chain; recorded, the order is carried by no member any more.
    #[test]
    fn a_wipe_order_is_carried_out_only_by_the_copy_it_names() {
        let [a, b, c] = [(); 3].map(|()| Db::open_in_memory().unwrap());
        genesis(&a, "a");
        admit(&a, &b, "b", json!({}));
        admit(&a, &c, "c", json!({}));
        log(&a, "tea");
        send(&a, &b);
        // Obeying, b takes a new key.
        let bid = id(&b);
        let erase = json!({"type": "erase", "chain": "c1", "endpoint": bid});
        a.sync_chain_write(erase, true).unwrap();
        send(&a, &c);
        assert_eq!(c.sync_wiping().unwrap(), std::slice::from_ref(&bid));
        assert_eq!(a.sync_wipe_order(&id(&c)).unwrap(), None);
        let order = a.sync_wipe_order(&bid).unwrap().unwrap();
        assert_eq!(c.sync_wipe_obey(&order).unwrap(), None);
        let forged: Vec<String> = order.iter().map(|l| l.replace(&bid, &id(&c))).collect();
        assert_eq!(c.sync_wipe_obey(&forged).unwrap(), None);
        assert_eq!(
            (fields(&c), c.sync_chain().unwrap().exists()),
            ("tea".into(), true)
        );
        let said = b.sync_wipe_obey(&order).unwrap().unwrap();
        assert!(said.contains("deleted its copy"), "{said}");
        assert_eq!(
            (fields(&b), b.sync_chain().unwrap().exists()),
            ("".into(), false)
        );
        a.sync_wipe_obeyed(&bid).unwrap();
        send(&a, &c);
        assert!(a.sync_wiping().unwrap().is_empty());
        assert!(c.sync_wiping().unwrap().is_empty());
    }

    /// A member admitted since this copy last synced is admitted by its own
    /// chain records, and by nothing less (da-2u95o): not without them, not
    /// by another's, nor by another's rewritten to name it, not once the
    /// records shown revoke it, and not by a genesis of its own
    /// for this chain, though it is the earlier. What admits it is kept
    /// (da-52vdj), so it is a member from then on. One a member admitted is
    /// admitted in turn, until this copy holds that member as revoked: then
    /// only the revoked one's clock says which came first.
    #[test]
    fn a_member_not_heard_of_is_admitted_by_its_chain_records_alone() {
        let [a, b, c, d, x, y] = [(); 6].map(|()| Db::open_in_memory().unwrap());
        genesis(&x, "x");
        std::thread::sleep(std::time::Duration::from_millis(2));
        genesis(&a, "a");
        admit(&a, &b, "b", json!({}));
        admit(&a, &d, "d", json!({}));
        admit(&a, &c, "c", json!({}));
        let records = |of: &Db| of.sync_chain_records().unwrap().join("\n");
        let hello_at = |at: &Db, who: &Db, shown: Option<String>| {
            at.sync_handshake(&id(who), "l", "{}", None, None, 0, shown.as_deref(), false)
        };
        let hello = |who: &Db, shown: Option<String>| hello_at(&b, who, shown);
        let refused_at =
            |at: &Db, what: &str, who: &Db, shown: Option<String>| match hello_at(at, who, shown) {
                Err(DatumError::Refused(Refusal::NotMember, why)) => why,
                other => panic!("{what}: {other:?}"),
            };
        let refused =
            |what: &str, who: &Db, shown: Option<String>| refused_at(&b, what, who, shown);
        assert_eq!(
            refused("showing nothing", &c, None),
            "not a member of this sync chain as b holds it: if l has joined, sync b with the \
             copy that invited it"
        );
        refused("records without its admission", &c, Some(records(&b)));
        refused("another's records", &x, Some(records(&c)));
        let rewritten = records(&c).replace(&id(&c), &id(&x));
        refused("another's records naming it", &x, Some(rewritten));
        refused("a genesis of its own", &x, Some(records(&x)));
        let held = records(&b);
        assert!(b.sync_chain().unwrap().member(&id(&c)).is_none());
        assert!(hello(&c, Some(records(&c))).unwrap());
        // Kept, as a reader's are (da-52vdj): a member admitted across a sync
        // floor holds its admission only waiting, which no session relays.
        assert_ne!(records(&b), held);
        assert!(b.sync_chain().unwrap().member(&id(&c)).is_some());

        admit(&c, &y, "y", json!({}));
        assert!(hello(&y, Some(records(&y))).unwrap());
        // `d` has heard of neither.
        let revoke = json!({"type": "revoke", "chain": "c1", "endpoint": id(&c)});
        a.sync_chain_write(revoke, true).unwrap();
        refused_at(&d, "revoked by the records shown", &c, Some(records(&a)));
        d.sync_apply(&records(&a)).unwrap();
        let by = "admitted by one this copy holds as revoked";
        refused_at(&d, by, &y, Some(records(&y)));
    }

    /// A reader not heard of is admitted by its chain records too, and they
    /// are kept (da-91wab): it brings no op of its inviter's, and this copy
    /// folds them past the entry of the inviter's it lacks (da_yxjrlgek). The
    /// reader is a peer from then on, is sent what its filter passes and
    /// verified over it, and `sync status` lists it. A plain reader holds
    /// the inviter's entry, which this copy lacks until the inviter's ops
    /// reach it: then the two agree.
    #[test]
    fn a_reader_not_heard_of_is_kept_by_its_chain_records_and_served_by_them() {
        let filtered = json!({"role": "reader", "fields": ["tea"], "of": 3});
        for caps in [json!({"role": "reader"}), filtered] {
            let plain = caps["fields"].is_null();
            let [a, b, r] = [(); 3].map(|()| Db::open_in_memory().unwrap());
            genesis(&a, "a");
            admit(&a, &b, "b", json!({}));
            log(&a, "coffee");
            admit(&a, &r, "r", caps);
            log(&b, "tea");
            log(&b, "juice");
            let records = |of: &Db| of.sync_chain_records().unwrap().join("\n");
            let hello = |shown: Option<String>| {
                b.sync_handshake(&id(&r), "r", "{}", None, None, 0, shown.as_deref(), false)
            };
            assert!(hello(None).is_err() && hello(Some(records(&b))).is_err());
            assert!(hello(Some(records(&r))).unwrap());
            assert!(b.sync_chain().unwrap().member(&id(&r)).is_some());
            assert!(!hello(None).unwrap(), "known by the records kept");

            // What passes its filter and no more, before the reader could drop it.
            let since = r.sync_vector().unwrap();
            let sent = b.sync_ops_since(&since, false, Some(&id(&r))).unwrap();
            assert_eq!(sent.iter().any(|l| l.contains("juice")), plain);
            send(&b, &r);
            assert_eq!(fields(&r), if plain { "coffee,juice,tea" } else { "tea" });
            let hash = |of: &Db, with: &Db| of.sync_state_hash(Some(&id(with))).unwrap();
            assert_eq!(hash(&b, &r) == hash(&r, &b), !plain);
            let listed = |of: &Db| {
                let all = of.sync_status().unwrap();
                let r = all.into_iter().find(|p| p.endpoint == id(&r));
                r.map(|p| {
                    (
                        p.role == chain::Role::Reader,
                        p.filter.map(|f| f.describe()),
                    )
                })
            };
            let filter = (!plain).then(|| "filtered: 1 of 3 fields".to_string());
            assert_eq!(listed(&b), Some((true, filter.clone())));

            send(&a, &b);
            assert!(b.sync_chain().unwrap().member(&id(&r)).is_some());
            assert_eq!(
                (listed(&b), listed(&a)),
                (Some((true, filter.clone())), Some((true, filter)))
            );
            assert_eq!(hash(&b, &r), hash(&r, &b));
        }
    }

    /// An edit names its entry's ops alone, so it may come before the record
    /// that admits the endpoint it saw, and is judged then: an any-entry
    /// writer's, with no create to read a field from, is refused until the
    /// create comes, and the copy ends as one that got them in order
    /// (da_3rhgjr9b).
    #[test]
    fn an_edit_before_the_admission_of_the_endpoint_it_saw_ends_the_same() {
        let [a, b, c, x] = [(); 4].map(|()| Db::open_in_memory().unwrap());
        genesis(&a, "a");
        admit(&a, &b, "b", json!({}));
        let device = [7u8; 32];
        let caps = json!({"role": "writer", "any_entry": true, "fields": ["coffee"], "of": 1});
        standing(&a, &device, json!({ "caps": caps }));
        let proof = x.sync_standing_claim(&device, "c1").unwrap();
        knock(&a, &x, Some(&proof), None).unwrap();
        send(&a, &x);
        send(&a, &b);
        // b hears of the agent x, and not of c.
        admit(&a, &c, "c", json!({}));
        log(&c, "coffee");
        send(&c, &a);
        send(&a, &x);
        let sql = "SELECT slug FROM entries WHERE field = 'coffee'";
        let slug: String = x.conn.query_row(sql, [], |r| r.get(0)).unwrap();
        let mut e = x.get_entry(&slug).unwrap();
        e.state = Some(json!(2));
        x.save_existing_entry(&e).unwrap();
        send(&x, &a);
        assert_eq!(a.get_entry(&slug).unwrap().state, Some(json!(2)));

        let since = b.sync_vector().unwrap();
        let mut lines = a.sync_ops_since(&since, false, None).unwrap();
        // x's edit first, a line at a time, then the records, then c's.
        let by = |l: &str| serde_json::from_str::<Value>(l).unwrap()["endpoint"].clone();
        lines.sort_by_key(|l| (by(l) != id(&x), by(l) == id(&c)));
        let first = b.sync_apply(&lines[0]).unwrap();
        assert_eq!((first.held, first.refused.len()), (0, 1), "{first:?}");
        for l in &lines[1..] {
            b.sync_apply(l).unwrap();
        }
        assert_eq!(b.get_entry(&slug).unwrap().state, Some(json!(2)));
        let hash = |db: &Db| db.sync_state_hash(None).unwrap();
        assert_eq!(hash(&a), hash(&b));
    }
}
