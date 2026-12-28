//! The `vault_key` record and its fold rule (da-vj9iq): who writes one, to
//! whom, and which epoch a copy writes to.

use ed25519_dalek::SigningKey;
use serde_json::{json, Value};

use super::super::{bind_device, Chain, Op, CHAIN_HID};
use super::{key_id, ALL};
use crate::db::sync::hex;

/// The endpoint id, or device key, of the secret `[n; 32]`.
fn key(n: u8) -> String {
    hex(SigningKey::from_bytes(&[n; 32]).verifying_key().as_bytes())
}

/// A chain's records, each its writer's next op at its own second.
#[derive(Default)]
struct Log {
    ops: Vec<Op>,
}

impl Log {
    /// `rec` as `by`'s next op at second `t`, saying it saw `deps`: its
    /// `(endpoint, seq)`.
    fn at(&mut self, t: u32, by: &str, mut rec: Value, deps: Value) -> (String, i64) {
        rec["chain"] = "c1".into();
        let seq = self.ops.iter().filter(|o| o.endpoint == by).count() as i64 + 1;
        let op = json!({
            "endpoint": by, "seq": seq, "hlc": format!("2026-11-12T{:02}:{:02}:{:02}.000Z/0000", t / 3600, t / 60 % 60, t % 60),
            "hid": CHAIN_HID, "slug": CHAIN_HID, "kind": "chain", "effect": rec, "deps": deps, "sig": "",
        });
        self.ops.push(Op::parse(&op.to_string()).unwrap());
        (by.to_string(), seq)
    }

    fn add(&mut self, by: &str, rec: Value) -> (String, i64) {
        let t = self.ops.len() as u32 + 1;
        self.at(t, by, rec, json!({}))
    }

    fn chain(&self) -> Chain {
        Chain::fold(self.ops.clone())
    }

    /// How the fold refuses the op at `at`, if it does.
    fn refused(&self, at: &(String, i64)) -> Option<String> {
        self.chain().rejected.get(at).cloned()
    }

    /// `by` admits `who` by an invite of `caps`.
    fn admit(&mut self, by: &str, who: &str, caps: Value) {
        let id = format!("i{}", self.ops.len());
        let invite = json!({"type": "invite", "invite_id": id, "caps": caps,
            "secret_hash": super::super::secret_hash("s"), "expires": "2099-01-01T00:00:00Z"});
        self.add(by, invite);
        let admit =
            json!({"type": "admit", "endpoint": who, "label": "x", "via": id, "secret": "s"});
        self.add(by, admit);
    }

    /// `by` writes a standing admission for the device `[d; 32]` of `caps`,
    /// and admits by it the endpoint `who`, which claims it.
    fn agent(&mut self, by: &str, d: u8, who: &str, caps: Value) {
        let standing =
            json!({"type": "standing", "device": key(d), "caps": caps, "label": "agent"});
        self.add(by, standing);
        let (device_key, device_sig) = bind_device(&[d; 32], "c1", who);
        let claim = json!({"type": "claim", "endpoint": who, "device_key": device_key, "device_sig": device_sig});
        self.add(who, claim);
        let admit = json!({"type": "admit", "endpoint": who, "label": "agent", "via": "standing"});
        self.add(by, admit);
    }
}

/// A new epoch: its public key, its records' shared part.
fn epoch() -> [u8; 32] {
    let secret = SigningKey::from_bytes(&rand::random());
    secret.verifying_key().to_bytes()
}

/// A `vault_key` record of `public` to `to` in `audience`. The fold opens no
/// seal, so it seals nothing.
fn vk(public: &[u8; 32], audience: &str, to: &str) -> Value {
    json!({"type": "vault_key", "audience": audience, "epoch": key_id(public),
        "public": hex(public), "to": to, "eph": key(99), "sealed": "x"})
}

/// A chain `a` began, with `b` a member, `r` an unfiltered reader, `w` a
/// writer, an agent `x` of device 21 filtered to `coffee`, and an agent `y` of
/// device 22, granted any-entry scope, so a member by role.
fn base() -> (Log, [String; 6]) {
    let [a, b, r, w, x, y] = [1, 2, 3, 4, 5, 6].map(key);
    let mut log = Log::default();
    log.add(&a, json!({"type": "genesis", "admins": [], "label": "a"}));
    log.admit(&a, &b, json!({}));
    log.admit(&a, &r, json!({"role": "reader"}));
    log.admit(&a, &w, json!({"role": "writer"}));
    let coffee = json!({"role": "writer", "fields": ["coffee"], "of": 1});
    log.agent(&a, 21, &x, coffee);
    log.agent(&a, 22, &y, json!({}));
    assert!(
        log.chain().rejected.is_empty(),
        "{:?}",
        log.chain().rejected
    );
    (log, [a, b, r, w, x, y])
}

#[test]
fn a_vault_key_is_sealed_to_a_live_holder_of_its_audience_alone() {
    let (mut log, [a, b, r, _, x, _]) = base();
    let (dx, dy) = (key(21), key(22));
    let e = epoch();
    // `all`: a member, an unfiltered reader, an agent with no filter's device.
    for to in [&a, &b, &r, &dy] {
        let at = log.add(&a, vk(&e, ALL, to));
        assert_eq!(log.refused(&at), None, "{to}");
    }
    // An outsider, the filtered agent's device, and its endpoint not its device.
    for to in [key(50), dx.clone(), x.clone()] {
        let at = log.add(&a, vk(&e, ALL, &to));
        let why = log.refused(&at).unwrap_or_default();
        assert!(why.contains("holds no key of its audience"), "{to}: {why}");
    }
    // A filtered audience: the full members and its own device alone.
    let f = epoch();
    for (to, ok) in [(&a, true), (&dx, true), (&r, false), (&dy, false)] {
        let at = log.add(&a, vk(&f, &dx, to));
        assert_eq!(log.refused(&at).is_none(), ok, "{to}");
    }
    // A removed endpoint, and a revoked standing's device.
    log.add(&a, json!({"type": "revoke", "endpoint": b}));
    log.add(&a, json!({"type": "revoke_standing", "device": dy}));
    let g = epoch();
    for to in [&b, &dy] {
        let at = log.add(&a, vk(&g, ALL, to));
        assert!(log.refused(&at).is_some(), "{to}");
    }
    // An expired standing's device.
    let lapsed = json!({"type": "standing", "device": key(23), "caps": {}, "label": "old",
        "expires": "2026-11-12T00:00:20Z"});
    log.at(10, &a, lapsed, json!({}));
    let at = log.add(&a, vk(&g, ALL, &key(23)));
    assert!(log.refused(&at).is_some());
}

/// ístina: a filtered agent that could write one for `all` would choose the
/// epoch everyone encrypts to, and read everything.
#[test]
fn a_vault_key_is_written_by_a_full_member_alone() {
    let (mut log, [a, b, r, w, x, y]) = base();
    for by in [&r, &w, &x, &y] {
        for audience in [ALL.to_string(), key(21)] {
            let at = log.add(by, vk(&epoch(), &audience, &a));
            let why = log.refused(&at).unwrap_or_default();
            assert!(!why.is_empty(), "{by} wrote one for {audience}");
        }
    }
    // Agent `y` is a member by role, refused as an agent.
    let at = log.add(&y, vk(&epoch(), ALL, &a));
    assert!(log
        .refused(&at)
        .unwrap()
        .contains("no reader, writer or agent"));
    let at = log.add(&b, vk(&epoch(), ALL, &a));
    assert_eq!(log.refused(&at), None);
}

/// ístina: «after» a removal is causal. A member's epoch dated far ahead
/// sorts after a removal it never saw, and is not chosen after it.
#[test]
fn an_epoch_written_before_a_removal_is_not_chosen_after_it_whatever_its_hlc() {
    let (mut log, [a, b, r, ..]) = base();
    let far = epoch();
    for to in [&a, &b] {
        log.at(80_000, &b, vk(&far, ALL, to), json!({}));
    }
    assert_eq!(
        log.chain().vault_epoch(ALL, true).unwrap().epoch,
        key_id(&far)
    );
    // The reader goes: the far epoch, though not sealed to it, was written
    // before it went, and sorts after by its HLC.
    let gone = log.add(&a, json!({"type": "revoke", "endpoint": r}));
    assert!(log.chain().vault_epoch(ALL, true).is_none());
    // A member's epoch that saw the removal is chosen, though older by HLC.
    let next = epoch();
    let deps = json!({ (gone.0): gone.1 });
    for to in [&a, &b] {
        let t = log.ops.len() as u32 + 1;
        log.at(t, &a, vk(&next, ALL, to), deps.clone());
    }
    assert_eq!(
        log.chain().vault_epoch(ALL, true).unwrap().epoch,
        key_id(&next)
    );
    // Its writer removed, the far epoch is refused outright.
    log.add(&a, json!({"type": "revoke", "endpoint": b}));
    let chain = log.chain();
    assert!(chain.vault_keys.iter().all(|k| k.epoch != key_id(&far)));
    assert!(
        chain.vault_epoch(ALL, true).is_none(),
        "the next was sealed to b"
    );
}

/// da_gy8x7eg0: one agent's code expiring stops no other copy that is no
/// full member, which cannot make the next epoch: the expiry is soft until a
/// member is online (§4.2), who makes one, as a revoke makes every copy wait.
#[test]
fn an_expired_standing_stops_no_copy_but_a_members_from_writing_its_epoch() {
    let (mut log, [a, b, ..]) = base();
    let (dz, z) = (key(23), key(7));
    let lapsing = json!({"type": "standing", "device": dz, "caps": {}, "label": "old",
        "expires": "2026-11-12T01:00:00Z"});
    log.add(&a, lapsing);
    let (device_key, device_sig) = bind_device(&[23; 32], "c1", &z);
    let claim =
        json!({"type": "claim", "endpoint": z, "device_key": device_key, "device_sig": device_sig});
    log.add(&z, claim);
    log.add(
        &a,
        json!({"type": "admit", "endpoint": z, "label": "old", "via": "standing"}),
    );
    let e = epoch();
    for to in [&a, &b, &key(3), &key(22), &dz] {
        let at = log.add(&a, vk(&e, ALL, to));
        assert_eq!(log.refused(&at), None, "{to}");
    }
    // Past the expiry now: agent y still writes, a member makes the next.
    let chosen = |log: &Log, member| {
        log.chain()
            .vault_epoch(ALL, member)
            .map(|k| k.epoch.clone())
    };
    assert_eq!(chosen(&log, false), Some(key_id(&e)));
    assert_eq!(chosen(&log, true), None);
    log.add(&a, json!({"type": "revoke_standing", "device": dz}));
    assert_eq!(chosen(&log, false), None, "a revoke is a removal");
}

/// ístina: deps are their writer's claim. A member expecting its removal
/// signs an epoch saying it saw the remover's next seq, the removal itself,
/// and dates it before: the fold refuses it, so it is never chosen.
#[test]
fn a_vault_key_whose_deps_name_its_writers_removal_is_refused() {
    for claims in [false, true] {
        let (mut log, [a, b, ..]) = base();
        let next = log.ops.iter().filter(|o| o.endpoint == a).count() as i64 + 1;
        let deps = match claims {
            true => json!({ (a.clone()): next }),
            false => json!({}),
        };
        let e = epoch();
        let early = log.ops.len() as u32 + 1;
        let at = log.at(early, &b, vk(&e, ALL, &a), deps);
        let removal = log.at(
            early + 10,
            &a,
            json!({"type": "revoke", "endpoint": b}),
            json!({}),
        );
        assert_eq!(removal.1, next);
        let chain = log.chain();
        let why = chain.rejected.get(&at);
        assert_eq!(why.is_some(), claims, "{why:?}");
        if claims {
            assert!(why
                .unwrap()
                .contains("saw a record after which it was no full member"));
        }
        assert!(chain.vault_epoch(ALL, true).is_none());
    }
}

/// ístina: a holder whose key is small-order shares a secret with every
/// `eph` that anyone computes, so an epoch sealed to it is open to all. The
/// fold refuses it though it is a holder, and nothing seals to it.
#[test]
fn a_vault_key_sealed_to_a_small_order_key_is_refused() {
    let (mut log, [a, ..]) = base();
    // The identity point, a member as the fold judges one.
    let weak = format!("01{}", "00".repeat(31));
    log.admit(&a, &weak, json!({}));
    assert!(log.chain().vault_member(&weak));
    let at = log.add(&a, vk(&epoch(), ALL, &weak));
    let why = log.refused(&at).unwrap_or_default();
    assert!(why.contains("small-order"), "{why}");
    let sealed = super::super::seal_grant(&weak, &json!({}));
    assert!(sealed.unwrap_err().contains("small-order"));
    assert!(super::super::seal_grant(&key(2), &json!({})).is_ok());
}

/// A `role` record removes its member from the audiences it held before and
/// holds no longer (da-cw9hh): a full member made an unfiltered reader keeps
/// `all` and leaves every filtered one, a reader made a full member loses
/// nothing, and a reader given a filter leaves `all`.
#[test]
fn a_role_change_removes_only_the_audiences_it_takes_away() {
    let (mut log, [a, b, r, ..]) = base();
    let dx = key(21);
    let (all, own) = (epoch(), epoch());
    for to in [&a, &b, &r] {
        log.add(&a, vk(&all, ALL, to));
    }
    // A filtered audience's epoch not sealed to b: only the removal ends it.
    for to in [&a, &dx] {
        log.add(&a, vk(&own, &dx, to));
    }
    let chosen = |log: &Log, audience: &str| {
        log.chain()
            .vault_epoch(audience, true)
            .map(|k| k.epoch.clone())
    };
    assert_eq!(chosen(&log, ALL), Some(key_id(&all)));
    assert_eq!(chosen(&log, &dx), Some(key_id(&own)));
    log.add(&a, json!({"type": "role", "endpoint": b, "role": "reader"}));
    assert_eq!(chosen(&log, ALL), Some(key_id(&all)), "b reads all still");
    assert_eq!(
        chosen(&log, &dx),
        None,
        "b holds the filtered audience no more"
    );
    log.add(&a, json!({"type": "role", "endpoint": r, "role": "member"}));
    assert_eq!(
        chosen(&log, ALL),
        Some(key_id(&all)),
        "a promotion removes nothing"
    );
    let coffee =
        json!({"type": "role", "endpoint": b, "role": "reader", "fields": ["coffee"], "of": 1});
    log.add(&a, coffee);
    assert_eq!(chosen(&log, ALL), None, "b, filtered, holds all no more");
}

// ─── The names key (da-jwhg0) ──────────────────────────────────────────────

/// A `vault_names` record to `to`, committing to `k` and `st`, each a record
/// of its own. The fold opens no seal, so it seals nothing.
fn vn(to: &str, k: &str, st: &str) -> Value {
    json!({"type": "vault_names", "to": to, "eph": key(99), "sealed": "x",
        "key": k.repeat(64), "store": st.repeat(64), "created": rand::random::<u64>().to_string()})
}

#[test]
fn the_names_key_is_written_by_a_full_member_to_a_live_holder_alone() {
    let (mut log, [a, b, r, w, x, y]) = base();
    // No one but a full member sets the pin, nor seals the pin set.
    for by in [&r, &w, &x, &y] {
        let at = log.add(by, vn(&a, "1", "2"));
        assert!(log.refused(&at).is_some(), "{by} set the pin");
    }
    // Every holder of any audience: a member, a reader, a filtered agent's device.
    for to in [&a, &r, &key(21), &key(22)] {
        let at = log.add(&b, vn(to, "1", "2"));
        assert_eq!(log.refused(&at), None, "{to}");
    }
    // Agent `y` is a member by role, refused as an agent; the others too.
    for by in [&r, &w, &x, &y] {
        let at = log.add(by, vn(&b, "1", "2"));
        let why = log.refused(&at).unwrap_or_default();
        assert!(!why.is_empty(), "{by} sealed the pin set");
    }
    let at = log.add(&y, vn(&b, "1", "2"));
    let why = log.refused(&at).unwrap_or_default();
    assert!(why.contains("full member alone"), "{why}");
    // An outsider, and a member removed.
    log.add(&a, json!({"type": "revoke", "endpoint": w}));
    for to in [key(50), w.clone()] {
        let at = log.add(&a, vn(&to, "1", "2"));
        let why = log.refused(&at).unwrap_or_default();
        assert!(why.contains("no live holder"), "{to}: {why}");
    }
}

/// One key and one store for every holder: a record committing to another
/// key or another store than the first is refused.
#[test]
fn a_names_key_or_store_other_than_the_first_is_refused() {
    let (mut log, [a, b, r, ..]) = base();
    log.add(&a, vn(&a, "1", "2"));
    let other_key = log.add(&a, vn(&b, "3", "2"));
    assert!(log.refused(&other_key).unwrap().contains("names key other"));
    let other_store = log.add(&b, vn(&r, "1", "4"));
    assert!(log.refused(&other_store).unwrap().contains("store other"));
    let same = log.add(&b, vn(&b, "1", "2"));
    assert_eq!(log.refused(&same), None);
}

/// In a locked chain the first `vault_names`, which sets the pin, takes an
/// admin's signature; one sealing the pin set is a message (ístina, #2426).
#[test]
fn a_locked_chains_pin_takes_an_admin_and_its_seals_do_not() {
    let [a, b] = [1, 2].map(key);
    let signed = |mut r: Value| {
        r["chain"] = "c1".into();
        r["sig"] = super::super::sign_ed25519(&r, &[9; 32]).into();
        r
    };
    let mut log = Log::default();
    let admins = json!([{"key": super::super::ed25519_admin_key(&[9; 32]), "label": "k"}]);
    log.add(
        &a,
        signed(json!({"type": "genesis", "admins": admins, "label": "a"})),
    );
    let invite = json!({"type": "invite", "invite_id": "i", "caps": {},
        "secret_hash": super::super::secret_hash("s"), "expires": "2099-01-01T00:00:00Z"});
    log.add(&a, signed(invite));
    log.add(
        &a,
        json!({"type": "admit", "endpoint": b, "label": "x", "via": "i", "secret": "s"}),
    );
    assert!(
        log.chain().rejected.is_empty(),
        "{:?}",
        log.chain().rejected
    );
    let unsigned = log.add(&a, vn(&a, "1", "2"));
    assert!(log.refused(&unsigned).is_some(), "an unsigned pin");
    let pin = log.add(&a, signed(vn(&a, "1", "2")));
    assert_eq!(log.refused(&pin), None);
    let seal = log.add(&b, vn(&b, "1", "2"));
    assert_eq!(log.refused(&seal), None, "a seal of the pin set");
}

/// da_6t1l0ltg: an account key reads every `all` epoch through its doors
/// (docs/sync-vault.md §1.8), so its removal as an admin is a holder's
/// removal: a rotated passkey's doors open no epoch made after it.
#[test]
fn an_account_keys_removal_as_an_admin_replaces_the_all_epoch() {
    let [a, b] = [1, 2].map(key);
    let (old, new) = ([8; 32], [9; 32]);
    let signed = |secret: &[u8; 32], mut r: Value| {
        r["chain"] = "c1".into();
        r["sig"] = super::super::sign_ed25519(&r, secret).into();
        r
    };
    let admin = super::super::ed25519_admin_key;
    let mut log = Log::default();
    let admins = json!([{"key": admin(&old), "label": "old"}]);
    log.add(
        &a,
        signed(
            &old,
            json!({"type": "genesis", "admins": admins, "label": "a"}),
        ),
    );
    let invite = json!({"type": "invite", "invite_id": "i", "caps": {},
        "secret_hash": super::super::secret_hash("s"), "expires": "2099-01-01T00:00:00Z"});
    log.add(&a, signed(&old, invite));
    let admit = json!({"type": "admit", "endpoint": b, "label": "x", "via": "i", "secret": "s"});
    log.add(&a, admit);
    let e = epoch();
    for to in [&a, &b] {
        log.add(&a, vk(&e, ALL, to));
    }
    assert!(log.chain().vault_epoch(ALL, true).is_some());
    let added = json!({"type": "add_admin", "key": admin(&new), "label": "new"});
    log.add(&a, signed(&old, added));
    assert!(
        log.chain().vault_epoch(ALL, true).is_some(),
        "an admin added removes no one"
    );
    log.add(
        &a,
        signed(&new, json!({"type": "remove_admin", "key": admin(&old)})),
    );
    assert!(
        log.chain().rejected.is_empty(),
        "{:?}",
        log.chain().rejected
    );
    assert!(log.chain().vault_epoch(ALL, true).is_none());
}

// ─── The person's grant (da_7qwl86wl) ──────────────────────────────────────

/// A `vault_grant` record of the grant `id` to `to`, in the store `st`.
fn vg(to: &str, id: &str, st: &str) -> Value {
    json!({"type": "vault_grant", "store": st.repeat(64), "access": "write",
        "grant": id.repeat(32), "to": to, "eph": key(99), "sealed": "x",
        "created": rand::random::<u64>().to_string()})
}

/// A full member alone writes one, to a live holder and to a vault's store.
#[test]
fn a_grant_is_sealed_by_a_full_member_to_a_live_holder_alone() {
    let (mut log, [a, b, r, w, x, y]) = base();
    let early = log.add(&a, vg(&a, "1", "2"));
    assert!(log.refused(&early).unwrap().contains("none of the chain's"));
    log.add(&a, vn(&a, "1", "2"));
    for by in [&r, &w, &x, &y] {
        let at = log.add(by, vg(&a, "1", "2"));
        assert!(log.refused(&at).is_some(), "{by} sealed one");
    }
    for to in [&a, &b, &r, &w, &key(21)] {
        let at = log.add(&b, vg(to, "1", "2"));
        assert_eq!(log.refused(&at), None, "{to}");
    }
    let at = log.add(&a, vg(&key(50), "1", "2"));
    assert!(log.refused(&at).unwrap().contains("no live holder"));
    let mut other = vg(&key(22), "1", "2");
    other["access"] = "read".into();
    let at = log.add(&a, other);
    assert!(log.refused(&at).unwrap().contains("two ways"));
}

/// Another person's grant is sealed to the full members and to the devices an
/// invite for them admitted, whatever name a reader gives itself.
#[test]
fn a_persons_grant_is_sealed_to_no_device_but_theirs() {
    let (mut log, [a, b, r, w, ..]) = base();
    log.add(&a, vn(&a, "1", "2"));
    for (n, person) in [(60, "bob"), (61, "ann")] {
        log.admit(&a, &key(n), json!({"role": "reader", "person": person}));
    }
    log.add(
        &r,
        json!({"type": "describe", "endpoint": r, "label": "r", "user": "bob"}),
    );
    let mut to = |to: &str, person: &str| {
        let mut g = vg(to, "1", "2");
        (g["access"], g["person"]) = ("person".into(), person.into());
        let at = log.add(&a, g);
        log.refused(&at)
    };
    for theirs in [&a, &b, &key(60)] {
        assert_eq!(to(theirs, "bob"), None, "{theirs}");
    }
    for other in [&r, &w, &key(61)] {
        assert!(to(other, "bob").unwrap().contains("not theirs"), "{other}");
    }
    assert!(to(&b, "").unwrap().contains("names no person"));
}

/// ístina: an expelled member picks its own HLC. A grant it signs past its
/// cut, dated before its removal, is refused, however it was removed and in
/// whatever order the records come; one it signed up to the cut stands.
#[test]
fn an_expelled_members_backdated_grant_is_refused() {
    for kind in ["revoke", "erase", "purge"] {
        for late in [false, true] {
            let (mut log, [a, b, ..]) = base();
            log.add(&a, vn(&a, "1", "2"));
            let t = log.ops.len() as u32 + 1;
            // `b`'s one op is its first: the cut is before it, or at it.
            let cut = i64::from(!late);
            let removal = json!({"type": kind, "endpoint": b, "seq": cut});
            log.at(t + 10, &a, removal, json!({}));
            let at = log.at(t, &b, vg(&a, "1", "2"), json!({}));
            assert_eq!(log.refused(&at).is_some(), late, "{kind}, late: {late}");
            log.ops.reverse();
            assert_eq!(log.refused(&at).is_some(), late, "{kind}, reversed");
        }
    }
}

/// In a locked chain any full member replaces a dead grant, with no admin's
/// signature: the provider's own sign-in is the gate (docs/sync-vault.md §3.3).
#[test]
fn a_grant_is_replaced_in_a_locked_chain_by_any_full_member() {
    let signed = |mut r: Value| {
        r["chain"] = "c1".into();
        r["sig"] = super::super::sign_ed25519(&r, &[9; 32]).into();
        r
    };
    let a = key(1);
    let mut log = Log::default();
    let admins = json!([{"key": super::super::ed25519_admin_key(&[9; 32]), "label": "k"}]);
    log.add(
        &a,
        signed(json!({"type": "genesis", "admins": admins, "label": "a"})),
    );
    log.add(&a, signed(vn(&a, "1", "2")));
    for r in [vg(&a, "1", "2"), vg(&a, "3", "2")] {
        let at = log.add(&a, r);
        assert_eq!(log.refused(&at), None);
    }
}
