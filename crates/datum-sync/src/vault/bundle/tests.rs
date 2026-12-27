//! Bundles through a [`LocalStore`] (da-l5xn9).

use std::cell::RefCell;
use std::collections::BTreeMap;

use datum_core::db::chain::{self, ALL};
use datum_core::entry::{Entry, Verb};
use datum_core::migrations::said_version;
use datum_core::test_util::freeze_system_time;

use jiff::SignedDuration;

use super::super::channel::Names;
use super::super::{LocalStore, VaultStore};
use super::*;

const NAMES: [u8; 32] = [7; 32];

fn vault<S: VaultStore>(store: &S) -> Vault<'_, S> {
    Vault {
        store,
        names: NAMES,
        chain: "c1".into(),
        limits: LIMITS,
        doors: Default::default(),
    }
}

fn store() -> (tempfile::TempDir, LocalStore) {
    let dir = tempfile::tempdir().unwrap();
    let store = LocalStore::new(dir.path().join("vault")).unwrap().paged(1);
    (dir, store)
}

fn db() -> Db {
    Db::open_in_memory().unwrap()
}

fn id(db: &Db) -> String {
    db.sync_endpoint_id().unwrap()
}

fn log(db: &Db, field: &str) {
    let e = Entry::new(field, Verb::Point, None, None, None, None, "t");
    db.insert_entry(&e).unwrap();
}

fn has(db: &Db, field: &str) -> bool {
    let sql = "SELECT COUNT(*) FROM entries WHERE field = ?1";
    db.conn()
        .query_row(sql, [field], |r| r.get::<_, i64>(0))
        .unwrap()
        > 0
}

fn all(store: &LocalStore) -> Vec<String> {
    super::super::contract::all(store)
}

/// A chain `c1` that `a` began and admitted `b` to.
fn chained() -> (Db, Db) {
    let [a, b] = members();
    (a, b)
}

/// `N` copies, the first of which began chain `c1` and admitted the rest as
/// full members, each holding its records.
fn members<const N: usize>() -> [Db; N] {
    let copies: [Db; N] = std::array::from_fn(|_| db());
    let genesis = json!({"type": "genesis", "chain": "c1", "admins": [], "label": "a"});
    copies[0].sync_chain_write(genesis, true).unwrap();
    for (i, c) in copies.iter().enumerate().skip(1) {
        admit(&copies[0], c, &format!("m{i}"), json!({}));
    }
    for c in &copies[1..] {
        records(&copies[0], c);
    }
    copies
}

/// `by` admits `who` by an invite of `caps` of its own.
fn admit(by: &Db, who: &Db, name: &str, caps: Value) {
    let invite = json!({
        "type": "invite", "chain": "c1", "invite_id": name, "caps": caps,
        "secret_hash": chain::secret_hash(name), "expires": "2099-01-01T00:00:00Z",
    });
    by.sync_chain_write(invite, true).unwrap();
    by.sync_admit(&id(who), name, name, 0).unwrap();
}

/// The epoch `db` writes `all`'s bundles to, as `put` takes it: its id and
/// public key.
fn epoch(db: &Db) -> (String, String) {
    let k = db
        .sync_chain()
        .unwrap()
        .vault_epoch(ALL, true)
        .cloned()
        .unwrap();
    (k.epoch, k.public)
}

/// `a` pushes, so the vault holds its keys, and then no bundle.
fn keyed(v: &Vault<'_, LocalStore>, a: &Db) {
    let put = v.push(a).unwrap().put;
    for name in &put {
        v.store.delete(name).unwrap();
    }
    a.vault_forget(&put).unwrap();
}

#[test]
fn two_copies_sync_through_a_local_store_alone() {
    let (_dir, store) = store();
    let v = vault(&store);
    let (a, b) = chained();
    log(&a, "coffee");
    v.pull(&a).unwrap();
    assert!(!v.push(&a).unwrap().put.is_empty());
    v.pull(&b).unwrap();
    assert!(has(&b, "coffee"));
    log(&b, "tea");
    v.pull(&b).unwrap();
    v.push(&b).unwrap();
    let pulled = v.pull(&a).unwrap();
    assert!(pulled.applied.summary.refused.is_empty(), "{pulled:?}");
    assert!(has(&a, "tea"));
    assert_eq!(
        a.sync_state_hash(None).unwrap(),
        b.sync_state_hash(None).unwrap()
    );
    // Nothing new: a pull and push move nothing.
    assert_eq!(v.pull(&a).unwrap().opened, 0);
    assert!(v.push(&a).unwrap().put.is_empty());
}

#[test]
fn a_covers_line_claiming_every_seq_covers_only_the_ops_that_verify() {
    let (_dir, store) = store();
    let v = vault(&store);
    let (a, c) = chained();
    keyed(&v, &a);
    for f in ["coffee", "tea", "mood"] {
        log(&a, f);
    }
    let mut lines = a.vault_ops(&BTreeMap::new(), 100).unwrap();
    // The last op altered under its signature.
    let mut forged: Value = serde_json::from_str(lines.last().unwrap()).unwrap();
    let last = forged["seq"].as_i64().unwrap();
    forged["slug"] = "forged".into();
    *lines.last_mut().unwrap() = forged.to_string();
    let hint = json!({
        "covers": {id(&a): [1, 1_000_000]}, "chain": "c1", "audience": "all", "by": id(&a),
        "schema": said_version().0, "floor": said_version().1,
    });
    let text = [vec![hint.to_string()], lines].concat().join("\n");
    let (e, public) = epoch(&a);
    v.put(&id(&a), ALL, (&e, &public), &text).unwrap();
    v.pull(&c).unwrap();
    assert_eq!(
        c.vault_vector().unwrap(),
        BTreeMap::from([(id(&a), last - 1)])
    );
    // So the op that did not verify is pushed again, by its writer.
    v.pull(&a).unwrap();
    assert!(!v.push(&a).unwrap().put.is_empty());
    assert_eq!(a.vault_vector().unwrap()[&id(&a)], last);
}

/// `from`'s chain records, sent to `to` as a session would.
fn records(from: &Db, to: &Db) {
    let ops = from.sync_ops_since(&BTreeMap::new(), false, None).unwrap();
    to.sync_apply(&ops.join("\n")).unwrap();
}

/// A purge order of `db`'s chain, `c1`.
fn wipe(db: &Db) {
    let order = json!({
        "type": "wipe", "scope": "data", "chain": "c1", "created": "2026-01-01T00:00:00Z",
    });
    db.sync_chain_write(order, true).unwrap();
}

/// A bundle under `by`'s name holding `lines` after a hint claiming nothing,
/// sealed to the epoch `to` writes to.
fn put_as(v: &Vault<'_, LocalStore>, by: &Db, to: &Db, lines: Vec<String>) {
    // As a bundle says what it runs (da_t3jtoxki): this build, so no floor holds it.
    let (schema, floor) = said_version();
    let hint = json!({"covers": {}, "chain": "c1", "audience": "all", "by": id(by),
        "schema": schema, "floor": floor});
    let text = [vec![hint.to_string()], lines].concat().join("\n");
    let (e, public) = epoch(to);
    v.put(&id(by), ALL, (&e, &public), &text).unwrap();
}

/// `from`'s op lines of endpoint `e` whose seq `keep` takes, as a session
/// sends them.
fn lines_of(from: &Db, e: &str, keep: impl Fn(i64) -> bool) -> Vec<String> {
    let lines = from.vault_ops(&BTreeMap::new(), 100).unwrap();
    let of = |l: &String| {
        let op: Value = serde_json::from_str(l).unwrap();
        op["endpoint"] == e && op["seq"].as_i64().is_some_and(&keep)
    };
    lines.into_iter().filter(of).collect()
}

#[test]
fn a_word_is_believed_only_signed_by_its_writer_a_live_full_member() {
    let (_dir, store) = store();
    let v = vault(&store);
    let [a, b, c] = members();
    keyed(&v, &a);
    let ops = a.vault_ops(&BTreeMap::new(), 100).unwrap();
    let head = ops.len() as i64;
    // a's next three ops, which the order a writes below takes and c never
    // holds: with no order, a word believed whole would stub them.
    for f in ["coffee", "tea", "mood"] {
        log(&a, f);
    }
    std::thread::sleep(std::time::Duration::from_millis(5));
    let purged = json!({"purged": {id(&a): [[head + 1, head + 3]]}}).to_string();
    // Bare, signed by another, and signed with a bad signature: dropped.
    let mut bad: Value = serde_json::from_str(&a.vault_sign_word(&purged).unwrap()).unwrap();
    bad["word"]["purged"][id(&a)] = json!([[head + 1, head + 60]]);
    let others = b.vault_sign_word(&purged).unwrap();
    put_as(
        &v,
        &a,
        &a,
        [ops, vec![purged.clone(), others, bad.to_string()]].concat(),
    );
    let pulled = v.pull(&c).unwrap();
    assert_eq!(pulled.applied.dropped.len(), 3, "{pulled:?}");
    assert_eq!(c.vault_vector().unwrap()[&id(&a)], head);
    assert_eq!(v.pull(&c).unwrap().opened, 0, "refused for good");
    // Signed by its writer, a member, with no wipe order on the chain: the
    // apply fills nothing, so it covers nothing, and waits on the chain.
    put_as(&v, &a, &a, vec![a.vault_sign_word(&purged).unwrap()]);
    let pulled = v.pull(&c).unwrap();
    assert_eq!(pulled.opened, 1, "{pulled:?}");
    assert!(pulled.applied.dropped.is_empty(), "{pulled:?}");
    assert_eq!(c.vault_vector().unwrap()[&id(&a)], head);
    assert_eq!(v.pull(&c).unwrap().opened, 0, "nothing it waits on moved");
    // The order comes, alone, past the gap it explains: in the round after
    // it lands, the word fills its seqs as stubs, and covers them.
    wipe(&a);
    put_as(&v, &a, &a, lines_of(&a, &id(&a), |s| s > head + 3));
    assert_eq!(v.pull(&c).unwrap().opened, 2);
    assert_eq!(c.vault_vector().unwrap()[&id(&a)], head + 4);
    assert_eq!(v.pull(&c).unwrap().opened, 0, "judged, it is read no more");
}

/// ístina (da-f7fib): a word whose writer is no member is read again only
/// once a chain record lands, which no one outside the membership can make,
/// so a key of one's own buys no copy's bandwidth at every pull.
#[test]
fn a_non_members_word_is_read_again_only_once_the_chain_moves() {
    let (_dir, store) = store();
    let v = vault(&store);
    let [a, _, c] = members();
    let d = db();
    v.push(&a).unwrap();
    v.pull(&c).unwrap();
    records(&a, &d);
    let purged = json!({"purged": {id(&d): [[1, 5]]}}).to_string();
    put_as(&v, &d, &a, vec![d.vault_sign_word(&purged).unwrap()]);
    let pulled = v.pull(&c).unwrap();
    assert_eq!(pulled.opened, 1, "{pulled:?}");
    assert!(
        pulled.applied.dropped[0].contains("no live full member"),
        "{pulled:?}"
    );
    assert_eq!(v.pull(&c).unwrap().opened, 0, "the chain has not moved");
    // A record lands, an invite naming no one: the word is read once more.
    let invite = json!({
        "type": "invite", "chain": "c1", "invite_id": "e", "caps": {},
        "secret_hash": chain::secret_hash("t"), "expires": "2099-01-01T00:00:00Z",
    });
    a.sync_chain_write(invite, true).unwrap();
    v.push(&a).unwrap();
    let pulled = v.pull(&c).unwrap();
    assert_eq!(pulled.opened, 2, "{pulled:?}");
    assert!(
        pulled.applied.dropped[0].contains("no live full member"),
        "{pulled:?}"
    );
    assert_eq!(v.pull(&c).unwrap().opened, 0);
}

/// ístina (da-f7fib): a writer relays nothing, and serves its own purge
/// stubs as a `purged` word, which is believed of itself: a copy that knows
/// the writer by the vault alone moves past the seqs the order took.
#[test]
fn a_writers_word_of_its_own_purged_seqs_is_believed() {
    let (_dir, store) = store();
    let v = vault(&store);
    let [a, c] = members();
    let w = db();
    admit(&a, &w, "w", json!({"role": "writer"}));
    records(&a, &w);
    for f in ["coffee", "tea", "mood"] {
        log(&w, f);
    }
    let took = w.sync_vector().unwrap()[&id(&w)];
    std::thread::sleep(std::time::Duration::from_millis(5));
    wipe(&a);
    // Its key made, the writer holds it with the wipe order.
    v.push(&a).unwrap();
    records(&a, &w);
    log(&w, "walk");
    let put = v.push(&w).unwrap();
    assert!(!put.put.is_empty(), "{put:?}");
    let pulled = v.pull(&c).unwrap();
    assert!(pulled.applied.dropped.is_empty(), "{pulled:?}");
    assert!(c.vault_vector().unwrap()[&id(&w)] > took, "{pulled:?}");
    assert!(has(&c, "walk") && !has(&c, "coffee"));
    assert_eq!(
        v.pull(&c).unwrap().opened,
        0,
        "believed, it is read no more"
    );
    // Of another's ops, or of its own beside another's record: the
    // full-member rule, so dropped.
    let record = a.vault_ops(&BTreeMap::new(), 100).unwrap()[0].clone();
    let words = [
        json!({"purged": {id(&a): [[1, 1]]}}),
        json!({"purged": {id(&w): [[1, 1]]}, "dormant": [record]}),
        json!({"purged": {}}),
    ];
    let signed = words.iter().map(|x| w.vault_sign_word(&x.to_string()));
    put_as(&v, &w, &a, signed.collect::<Result<_, _>>().unwrap());
    let pulled = v.pull(&c).unwrap();
    assert_eq!(pulled.applied.dropped.len(), 3, "{pulled:?}");
}

/// ístina (da-f7fib, C): a `purged` run past a gap waits on what this copy
/// holds of its endpoint, and is read again once that grows, by a session
/// too, with no chain record landing.
#[test]
fn a_purged_run_past_a_gap_is_read_again_once_the_copy_holds_more() {
    let (_dir, store) = store();
    let v = vault(&store);
    let (a, b) = chained();
    let c = db();
    admit(&a, &c, "c", json!({}));
    keyed(&v, &a);
    for f in ["coffee", "tea", "mood"] {
        log(&b, f);
    }
    let head = b.sync_vector().unwrap()[&id(&b)];
    // Three more the order takes, and one made after it.
    for f in ["walk", "run", "swim"] {
        log(&b, f);
    }
    std::thread::sleep(std::time::Duration::from_millis(5));
    wipe(&a);
    records(&a, &c);
    std::thread::sleep(std::time::Duration::from_millis(5));
    log(&b, "nap");
    let ops = lines_of(&b, &id(&b), |s| s <= head || s > head + 3);
    // The run reaches past nap: the fill stops at what c holds, never at
    // what the word claims (da-u98ad).
    let purged = json!({"purged": {id(&b): [[head + 1, head + 50]]}}).to_string();
    put_as(&v, &b, &a, vec![b.vault_sign_word(&purged).unwrap()]);
    assert_eq!(v.pull(&c).unwrap().opened, 1);
    assert_eq!(c.vault_vector().unwrap().get(&id(&b)), None);
    assert_eq!(v.pull(&c).unwrap().opened, 0, "nothing it waits on moved");
    // b's ops but the purged run's, by a session: the next pull reads the
    // word again, which fills the run, and the op past it applies.
    c.sync_apply(&ops.join("\n")).unwrap();
    let pulled = v.pull(&c).unwrap();
    assert_eq!(pulled.opened, 1, "{pulled:?}");
    assert_eq!(c.sync_vector().unwrap()[&id(&b)], head + 4, "filled");
    assert!(has(&c, "nap") && !has(&c, "walk"));
    assert_eq!(v.pull(&c).unwrap().opened, 0);
}

/// vremya's case: a word read before its writer's admission is held is
/// believed once a later pull brings the admission.
#[test]
fn a_word_read_before_its_writer_is_admitted_is_believed_once_it_is() {
    let (_dir, store) = store();
    let v = vault(&store);
    let (a, b) = chained();
    // `c`, admitted, holds nothing of the chain: it reads by `keys/` alone.
    let c = db();
    admit(&a, &c, "c", json!({}));
    keyed(&v, &a);
    let from = b.sync_vector().unwrap().get(&id(&b)).copied().unwrap_or(0);
    for f in ["coffee", "tea", "mood", "walk", "run"] {
        log(&b, f);
    }
    std::thread::sleep(std::time::Duration::from_millis(5));
    let (first, last) = (from + 1, from + 5);
    let purged = json!({"purged": {id(&b): [[first, last]]}}).to_string();
    put_as(&v, &b, &a, vec![b.vault_sign_word(&purged).unwrap()]);
    let pulled = v.pull(&c).unwrap();
    assert!(
        pulled.applied.dropped[0].contains("no live full member"),
        "{pulled:?}"
    );
    assert_eq!(c.vault_vector().unwrap().get(&id(&b)), None);
    // The chain, with b's admission and a wipe order, comes in a later bundle.
    wipe(&a);
    a.vault_forget(&a.vault_seen().unwrap().into_keys().collect::<Vec<_>>())
        .unwrap();
    v.push(&a).unwrap();
    let pulled = v.pull(&c).unwrap();
    assert!(pulled.applied.dropped.is_empty(), "{pulled:?}");
    // Believed, it fills no seq past what c holds of b: once c holds an op
    // past the run, made after the order, it fills the run.
    assert_eq!(c.vault_vector().unwrap().get(&id(&b)), None);
    std::thread::sleep(std::time::Duration::from_millis(5));
    log(&b, "nap");
    put_as(&v, &b, &a, lines_of(&b, &id(&b), |s| s > last));
    v.pull(&c).unwrap();
    assert_eq!(c.vault_vector().unwrap()[&id(&b)], last + 1);
    assert!(has(&c, "nap") && !has(&c, "coffee"));
    // Believed and filled, it is read no more.
    assert_eq!(v.pull(&c).unwrap().opened, 0);
}

#[test]
fn a_bundle_deleted_with_nothing_covering_it_is_pushed_again() {
    let (_dir, store) = store();
    let v = vault(&store);
    let (a, c) = chained();
    log(&a, "coffee");
    let put = v.push(&a).unwrap().put;
    let before = a.vault_vector().unwrap();
    assert!(!before.is_empty());
    for name in &put {
        store.delete(name).unwrap();
    }
    v.pull(&a).unwrap();
    assert!(a.vault_vector().unwrap().is_empty(), "its covers dropped");
    assert!(!v.push(&a).unwrap().put.is_empty());
    assert_eq!(a.vault_vector().unwrap(), before);
    v.pull(&c).unwrap();
    assert!(has(&c, "coffee"));
}

/// Copies that met only through the vault, no dial and no handshake (da_jcu6tib7):
/// a bundle's schema and floor are recorded for its writer, for one whose
/// admission waits across the floor too, but never for this copy itself.
#[test]
fn a_writer_met_only_through_the_vault_has_its_version_and_floor_recorded() {
    let (_dir, store) = store();
    let v = vault(&store);
    let (a, b) = chained();
    v.push(&a).unwrap();
    assert!(b.sync_peers().unwrap().is_empty());
    v.pull(&b).unwrap();
    // Its admission comes after an entry op `b` lacks, so there it waits.
    log(&a, "coffee");
    let c = db();
    admit(&a, &c, "c", json!({}));
    log(&b, "tea");
    let (e, public) = epoch(&a);
    for by in [&a, &b, &c] {
        let hint = json!({"covers": {}, "chain": "c1", "audience": "all", "by": id(by),
            "schema": 999, "floor": 999, "datum": "999.0.0"});
        let ops = a.vault_ops(&BTreeMap::new(), 100).unwrap();
        let text = [vec![hint.to_string()], ops].concat().join("\n");
        v.put(&id(by), ALL, (&e, &public), &text).unwrap();
    }
    let pulled = v.pull(&b).unwrap();
    assert!(!has(&b, "coffee"), "{pulled:?}");
    assert!(b.sync_chain().unwrap().member(&id(&c)).is_none());
    let said = ("999.0.0".to_string(), 999);
    assert_eq!(
        b.sync_versions().unwrap(),
        BTreeMap::from([(id(&a), said.clone()), (id(&c), said)]),
        "{pulled:?}"
    );
    let apart = b.sync_floors_apart().unwrap();
    assert!(apart[&id(&a)].this_updates && apart[&id(&c)].this_updates);
    assert_eq!(apart[&id(&a)].floor, 999);
    assert!(!b.sync_upgrade_warnings().unwrap().is_empty());
    // Rows of its bundles' word alone: no session failed to take this copy's
    // ops, and there is no copy to refetch the chain from.
    let _later = freeze_system_time("2098-01-01T00:00:00Z");
    assert_eq!(b.sync_unsent().unwrap(), None);
    let refused = b.sync_rejoin_sources().unwrap_err().to_string();
    assert!(refused.contains("knows of no member"), "{refused}");
}

/// A bundle whose header says a `v` this datum does not read, a newer
/// datum's (da-mc16v), is not opened and not refused for good: it waits,
/// and the next build to pull reads it again.
#[test]
fn a_bundle_of_an_unknown_version_waits_for_another_build() {
    let (_dir, store) = store();
    let v = vault(&store);
    let (a, b) = chained();
    log(&a, "coffee");
    let put = v.push(&a).unwrap().put;
    let name = &put[0];
    let bytes = store.get(name).unwrap();
    let nl = bytes.iter().position(|b| *b == b'\n').unwrap();
    let mut header: Value = serde_json::from_slice(&bytes[..nl]).unwrap();
    assert_eq!(header["v"], 1);
    // A newer number, or anything else neither absent nor the integer 1 (da-injca).
    for newer in [json!(2), json!("2"), json!(2.0), json!("1")] {
        header["v"] = newer.clone();
        let other = [header.to_string().as_bytes(), &bytes[nl..]].concat();
        store.delete(name).unwrap();
        store.put_new(name, &other).unwrap();
        b.vault_forget(std::slice::from_ref(name)).unwrap();
        let pulled = v.pull(&b).unwrap();
        assert!(!has(&b, "coffee"), "{newer} was opened as v1");
        assert!(pulled.waits.contains(&Wait::Build), "{newer}: {pulled:?}");
        let said = format!("version {newer}");
        assert!(
            pulled
                .refused
                .iter()
                .any(|r| r.contains(&said) && r.contains("update datum")),
            "{newer}: {pulled:?}"
        );
        assert!(
            v.wants(&b).unwrap().is_empty(),
            "this build does not read {newer} again"
        );
    }
    // No `v` is no newer datum's: it waits for none, and the header that every
    // datum writes `v: 1` in refuses it as today.
    header.as_object_mut().unwrap().remove("v");
    let other = [header.to_string().as_bytes(), &bytes[nl..]].concat();
    store.delete(name).unwrap();
    store.put_new(name, &other).unwrap();
    b.vault_forget(std::slice::from_ref(name)).unwrap();
    let pulled = v.pull(&b).unwrap();
    assert!(!has(&b, "coffee"));
    assert!(
        !pulled.refused.iter().any(|r| r.contains("update datum")),
        "{pulled:?}"
    );
    assert!(!pulled.waits.contains(&Wait::Build), "{pulled:?}");
    assert!(
        pulled.refused.iter().any(|r| r.contains("header's v")),
        "{pulled:?}"
    );
    b.vault_forget(std::slice::from_ref(name)).unwrap();
    // Kept by another build; this one reads it (its bytes as this datum writes them).
    b.conn()
        .execute("UPDATE vault_seen SET waits = '{\"build\": \"0.0.1\"}'", [])
        .unwrap();
    store.delete(name).unwrap();
    store.put_new(name, &bytes).unwrap();
    assert_eq!(v.wants(&b).unwrap(), vec![name.clone()]);
    v.pull(&b).unwrap();
    assert!(has(&b, "coffee"));
}

#[test]
fn a_bundle_put_under_a_path_sorting_first_is_found_by_the_next_pull() {
    let (_dir, store) = store();
    let v = vault(&store);
    let [mut a, mut b, c] = members();
    if v.n(&id(&b)) > v.n(&id(&a)) {
        std::mem::swap(&mut a, &mut b);
    }
    log(&a, "coffee");
    v.push(&a).unwrap();
    v.pull(&c).unwrap();
    assert!(has(&c, "coffee"));
    let seen = c.vault_seen().unwrap();
    log(&b, "tea");
    v.pull(&b).unwrap();
    let put = v.push(&b).unwrap().put;
    assert!(
        put.iter().all(|n| seen.keys().all(|s| n < s)),
        "{put:?} {seen:?}"
    );
    v.pull(&c).unwrap();
    assert!(has(&c, "tea"));
}

/// A store whose name `gone` is deleted once its listing's first page is read.
struct Torn<'a> {
    store: &'a LocalStore,
    gone: RefCell<Option<String>>,
}

impl VaultStore for Torn<'_> {
    fn list(&self, cursor: Option<&str>) -> Result<(Vec<String>, Option<String>), VaultError> {
        let page = self.store.list(cursor)?;
        if let Some(name) = self.gone.borrow_mut().take() {
            self.store.delete(&name)?;
        }
        Ok(page)
    }
    fn get(&self, name: &str) -> Result<Vec<u8>, VaultError> {
        self.store.get(name)
    }
    fn put_new(&self, name: &str, bytes: &[u8]) -> Result<(), VaultError> {
        self.store.put_new(name, bytes)
    }
    fn delete(&self, name: &str) -> Result<(), VaultError> {
        self.store.delete(name)
    }
    fn revoke(&self) -> Result<(), VaultError> {
        self.store.revoke()
    }
}

/// A store whose `get` of the name `fails` fails as a network would.
struct Failing<'a> {
    store: &'a LocalStore,
    fails: String,
}

impl VaultStore for Failing<'_> {
    fn list(&self, cursor: Option<&str>) -> Result<(Vec<String>, Option<String>), VaultError> {
        self.store.list(cursor)
    }
    fn get(&self, name: &str) -> Result<Vec<u8>, VaultError> {
        match name == self.fails {
            true => Err(VaultError::Io(std::io::Error::other("429"))),
            false => self.store.get(name),
        }
    }
    fn put_new(&self, name: &str, bytes: &[u8]) -> Result<(), VaultError> {
        self.store.put_new(name, bytes)
    }
    fn delete(&self, name: &str) -> Result<(), VaultError> {
        self.store.delete(name)
    }
    fn revoke(&self) -> Result<(), VaultError> {
        self.store.revoke()
    }
}

/// An exchange whose pull fails a get partway applies the bundles got
/// before it and still pushes its own writes; the next pull reads the rest.
#[test]
fn an_exchange_failing_a_get_applies_what_it_got_and_still_pushes() {
    let (_dir, store) = store();
    let v = vault(&store);
    let [a, c] = members();
    log(&a, "coffee");
    v.push(&a).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(2));
    log(&a, "tea");
    let second = v.push(&a).unwrap().put;
    assert_eq!(second.len(), 1);
    log(&c, "mine");
    let failing = Failing {
        store: &store,
        fails: second[0].clone(),
    };
    let e = channel::exchange(&c, &failing, NAMES).unwrap_err();
    assert!(e.to_string().contains("429"), "{e}");
    assert!(has(&c, "coffee") && !has(&c, "tea"));
    v.pull(&a).unwrap();
    assert!(has(&a, "mine"), "c's own writes reached the vault");
    channel::exchange(&c, &store, NAMES).unwrap();
    assert!(has(&c, "tea"));
}

#[test]
fn a_bundle_another_covers_deleted_mid_listing_costs_its_pull_no_cover() {
    let (_dir, store) = store();
    let v = vault(&store);
    let [a, c, d] = members();
    log(&a, "coffee");
    let first = v.push(&a).unwrap().put;
    // A second bundle of the same ops, as compaction's snapshot would be.
    a.vault_forget(&first).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(2));
    let second = v.push(&a).unwrap().put;
    assert_eq!((first.len(), second.len()), (1, 1));
    assert!(first[0] < second[0]);
    v.pull(&c).unwrap();
    let vector = c.vault_vector().unwrap();
    assert!(!vector.is_empty());
    let bytes = store.get(&first[0]).unwrap();
    // `c` opened the first before; `d` lists it, and finds it gone.
    for copy in [&c, &d] {
        store.put_new(&first[0], &bytes).ok();
        let torn = Torn {
            store: &store,
            gone: RefCell::new(Some(first[0].clone())),
        };
        vault(&torn).pull(copy).unwrap();
        assert_eq!(copy.vault_vector().unwrap(), vector);
        assert!(has(copy, "coffee"));
    }
}

#[test]
fn a_gap_waits_until_the_bundle_that_fills_it_is_pulled() {
    let (_dir, store) = store();
    let v = vault(&store);
    let (a, c) = chained();
    log(&a, "coffee");
    let first = v.push(&a).unwrap().put;
    log(&a, "tea");
    v.push(&a).unwrap();
    let bytes = store.get(&first[0]).unwrap();
    store.delete(&first[0]).unwrap();
    let pulled = v.pull(&c).unwrap();
    assert!(pulled.applied.summary.held > 0, "{pulled:?}");
    assert!(!has(&c, "tea"));
    store.put_new(&first[0], &bytes).unwrap();
    let pulled = v.pull(&c).unwrap();
    assert_eq!(pulled.applied.summary.held, 0, "{pulled:?}");
    assert!(has(&c, "coffee") && has(&c, "tea"));
}

#[test]
fn a_push_cuts_its_bundles_at_the_round_and_the_plaintext() {
    let (_dir, store) = store();
    let (a, c) = chained();
    for f in ["a", "b", "c", "d", "e", "f"] {
        log(&a, f);
    }
    // Its key's records first: they are lines of the bundles too.
    vault(&store).push(&a).unwrap();
    let held = a.vault_ops(&BTreeMap::new(), 100).unwrap();
    let longest = held.iter().map(String::len).max().unwrap();
    for limits in [
        Limits { round: 2, ..LIMITS },
        Limits {
            plain: 2 * longest + 600,
            ..LIMITS
        },
    ] {
        let (round, plain) = (limits.round, limits.plain);
        let v = Vault {
            limits,
            ..vault(&store)
        };
        a.vault_forget(&a.vault_seen().unwrap().into_keys().collect::<Vec<_>>())
            .unwrap();
        let put = v.push(&a).unwrap().put;
        assert!(put.len() > 1, "{put:?}");
        let secrets = a.vault_secrets(&[]).unwrap();
        for name in &put {
            let o = v.open(
                name,
                &store.get(name).unwrap(),
                &secrets,
                &mut BTreeMap::new(),
            );
            let o = o.unwrap().unwrap();
            assert!(o.lines.len() <= round);
            assert!(o.lines.iter().map(|l| l.len() + 1).sum::<usize>() <= plain);
        }
    }
    vault(&store).pull(&c).unwrap();
    assert!(["a", "b", "c", "d", "e", "f"].iter().all(|f| has(&c, f)));
}

#[test]
fn the_size_caps_refuse_in_words() {
    let (_dir, store) = store();
    let [a, c, d] = members();
    log(&a, "coffee");
    let first = vault(&store).push(&a).unwrap().put;
    log(&a, "tea");
    vault(&store).push(&a).unwrap();
    let size = store.get(&first[0]).unwrap().len();

    let smallest = all(&store)
        .iter()
        .filter(|n| n.ends_with(".dmb"))
        .map(|n| store.get(n).unwrap().len())
        .min();
    let small = Vault {
        limits: Limits {
            bundle: smallest.unwrap() - 1,
            ..LIMITS
        },
        ..vault(&store)
    };
    let pulled = small.pull(&c).unwrap();
    assert_eq!(pulled.opened, 0);
    assert!(pulled.refused[0].contains("over the") && pulled.refused[0].contains("not read"));
    assert!(!has(&c, "coffee"));

    let short = Vault {
        limits: Limits {
            pull: size,
            ..LIMITS
        },
        ..vault(&store)
    };
    let pulled = short.pull(&d).unwrap();
    assert_eq!(pulled.opened, 1, "{pulled:?}");
    assert!(
        pulled.refused[0].contains("1 more wait for the next"),
        "{pulled:?}"
    );
    let pulled = short.pull(&d).unwrap();
    assert_eq!((pulled.opened, pulled.refused.len()), (1, 0), "{pulled:?}");
    assert!(has(&d, "tea"));
}

/// ístina: a store whose listing never ends stops the pull, in words.
#[test]
fn a_listing_that_never_ends_stops_the_pull() {
    struct Endless;
    impl VaultStore for Endless {
        fn list(&self, _: Option<&str>) -> Result<(Vec<String>, Option<String>), VaultError> {
            Ok((vec!["x".into()], Some("x".into())))
        }
        fn get(&self, n: &str) -> Result<Vec<u8>, VaultError> {
            Err(VaultError::NotFound(n.into()))
        }
        fn put_new(&self, _: &str, _: &[u8]) -> Result<(), VaultError> {
            Ok(())
        }
        fn delete(&self, n: &str) -> Result<(), VaultError> {
            Err(VaultError::NotFound(n.into()))
        }
        fn revoke(&self) -> Result<(), VaultError> {
            Ok(())
        }
    }
    let e = vault(&Endless).pull(&db()).unwrap_err();
    assert!(e.to_string().contains("ran past"), "{e}");
}

// ─── Keys (da-vj9iq) ──────────────────────────────────────────────────────

/// The device key of the secret `[d; 32]`.
fn device(d: u8) -> String {
    chain::bind_device(&[d; 32], "", "").0
}

fn d21() -> Option<String> {
    Some("15".repeat(32))
}
fn d22() -> Option<String> {
    Some("16".repeat(32))
}
fn no_device() -> Option<String> {
    None
}

/// Run `f` as the install whose device secret `source` says.
fn on<T>(source: fn() -> Option<String>, f: impl FnOnce() -> T) -> T {
    datum_core::db::set_device_source(source);
    let out = f();
    datum_core::db::set_device_source(no_device);
    out
}

/// `by` writes a standing admission of `caps` for the device `[d; 32]`, and
/// admits by it `who`, a fresh copy of that device's agent.
fn agent(by: &Db, who: &Db, d: u8, caps: Value) {
    let standing = json!({
        "type": "standing", "chain": "c1", "device": device(d), "caps": caps, "label": "agent",
    });
    by.sync_chain_write(standing, true).unwrap();
    let proof = who.sync_standing_claim(&[d; 32], "c1").unwrap();
    let proof = proof.strip_prefix(chain::STANDING).unwrap();
    by.sync_admit_standing(&id(who), "agent", proof, 0).unwrap();
}

fn coffee() -> Value {
    json!({"role": "writer", "fields": ["coffee"], "of": 2})
}

/// The epoch a bundle's header names.
fn header_epoch(store: &LocalStore, name: &str) -> String {
    let bytes = store.get(name).unwrap();
    let nl = bytes.iter().position(|b| *b == b'\n').unwrap();
    let h: Value = serde_json::from_slice(&bytes[..nl]).unwrap();
    h["epoch"].as_str().unwrap().to_string()
}

/// A filtered agent's key opens its own audience, never `all`: a chain-wide
/// key would hand an agent limited to `coffee` the whole of the data.
#[test]
fn a_filtered_agents_key_opens_its_own_audience_alone() {
    let (_dir, store) = store();
    let v = vault(&store);
    let [a] = members();
    let x = db();
    agent(&a, &x, 21, coffee());
    log(&a, "coffee");
    log(&a, "tea");
    let put = v.push(&a).unwrap().put;
    let (all, own) = (v.folder(ALL), v.folder(&device(21)));
    assert!(put.iter().any(|n| n.starts_with(&all)) && put.iter().any(|n| n.starts_with(&own)));
    let pulled = on(d21, || v.pull(&x)).unwrap();
    assert!(pulled.refused.is_empty(), "{pulled:?}");
    assert!(has(&x, "coffee") && !has(&x, "tea"));
    let secrets = on(d21, || x.vault_secrets(&[])).unwrap();
    assert!(!secrets.is_empty());
    assert!(
        secrets.values().all(|s| s.audience == device(21)),
        "{secrets:?}"
    );
    for name in put.iter().filter(|n| n.starts_with(&all)) {
        let opened = v
            .open(
                name,
                &store.get(name).unwrap(),
                &secrets,
                &mut BTreeMap::new(),
            )
            .unwrap();
        assert!(opened.is_err(), "{name} opened for the agent");
    }
}

/// Anyone may encrypt to an audience: agent Y, writing in `coffee`, puts its
/// entry in filtered agent X's audience, as a member's session would send X
/// that entry, without holding X's key.
#[test]
fn an_agent_writes_into_another_agents_audience_without_reading_it() {
    let (_dir, store) = store();
    let v = vault(&store);
    let [a] = members();
    let (x, y) = (db(), db());
    agent(&a, &x, 21, coffee());
    agent(&a, &y, 22, coffee());
    v.push(&a).unwrap();
    // Y holds nothing of the chain but what its own audience brings.
    on(d22, || v.pull(&y)).unwrap();
    log(&y, "coffee");
    let pushed = on(d22, || v.push(&y)).unwrap();
    assert!(pushed.said.is_empty(), "{pushed:?}");
    let into_x: Vec<_> = (pushed.put.iter())
        .filter(|n| n.starts_with(&v.folder(&device(21))))
        .collect();
    assert!(!into_x.is_empty(), "{pushed:?}");
    let ys = on(d22, || y.vault_secrets(&[])).unwrap();
    assert!(ys.values().all(|s| s.audience == device(22)), "{ys:?}");
    for name in into_x {
        assert!(v
            .open(name, &store.get(name).unwrap(), &ys, &mut BTreeMap::new())
            .unwrap()
            .is_err());
    }
    assert!(!has(&x, "coffee"));
    on(d21, || v.pull(&x)).unwrap();
    assert!(has(&x, "coffee"), "Y's entry reached X");
}

/// The folder is writable by any holder of its token: a key planted there,
/// sealed to every member, decrypts and is never written to (§6.1), and one
/// unsigned or wrongly signed, dated far ahead, stops no push and is named.
#[test]
fn a_key_planted_in_the_folder_is_never_written_to_nor_stops_a_push() {
    let (_dir, store) = store();
    let v = vault(&store);
    let (a, b) = chained();
    v.push(&a).unwrap();
    let (held, _) = epoch(&a);
    // An outsider's chain of the same id, listing the members, seals a
    // newer epoch to each, signed by the outsider.
    let o = db();
    let genesis = json!({"type": "genesis", "chain": "c1", "admins": [], "label": "o"});
    o.sync_chain_write(genesis, true).unwrap();
    admit(&o, &a, "pa", json!({}));
    admit(&o, &b, "pb", json!({}));
    o.vault_new_epoch(ALL).unwrap();
    let planted = o.vault_key_lines().unwrap();
    let mut far: Value = serde_json::from_str(&planted[0].1).unwrap();
    far["hlc"] = "2099-01-01T00:00:00.000Z/0000".into();
    let mut unsigned = far.clone();
    unsigned.as_object_mut().unwrap().remove("sig");
    let lines = planted.iter().map(|(d, l)| (d.clone(), l.clone())).chain([
        ("f".repeat(64), far.to_string()),
        ("e".repeat(64), unsigned.to_string()),
    ]);
    for (digest, line) in lines {
        store
            .put_new(&format!("{}{digest}.json", v.keys()), line.as_bytes())
            .unwrap();
    }
    log(&a, "coffee");
    let pushed = v.push(&a).unwrap();
    assert!(!pushed.put.is_empty(), "{pushed:?}");
    let unverified = pushed
        .said
        .iter()
        .filter(|s| s.contains("an unverified key record"));
    assert_eq!(unverified.count(), planted.len() + 2, "{pushed:?}");
    for name in &pushed.put {
        assert_eq!(header_epoch(&store, name), held);
    }
    v.pull(&b).unwrap();
    assert!(has(&b, "coffee"));
}

/// A copy that only meets the vault learns of a removal from the bundle that
/// carries it: a newer key in `keys/`, signed by a member, than any its fold
/// holds is one it has not heard of, and it pushes nothing until it has.
#[test]
fn a_newer_key_in_the_folder_than_the_fold_holds_stops_the_push() {
    let (_dir, store) = store();
    let v = vault(&store);
    let (a, b) = chained();
    v.push(&a).unwrap();
    v.pull(&b).unwrap();
    b.vault_new_epoch(ALL).unwrap();
    let (newer, _) = epoch(&b);
    v.push(&b).unwrap();
    log(&a, "tea");
    let pushed = v.push(&a).unwrap();
    assert!(pushed.put.is_empty(), "{pushed:?}");
    assert!(
        pushed.said[0].contains("the folder holds a newer key"),
        "{pushed:?}"
    );
    v.pull(&a).unwrap();
    let pushed = v.push(&a).unwrap();
    assert!(!pushed.put.is_empty(), "{pushed:?}");
    assert!(pushed.put.iter().all(|n| header_epoch(&store, n) == newer));
}

/// A bundle sealed to an epoch whose key this copy does not hold yet is not
/// seen for good: a later pull, once the key's record is here, opens it.
#[test]
fn a_bundle_whose_key_has_not_come_is_read_once_it_has() {
    let (_dir, store) = store();
    let v = vault(&store);
    let (a, b) = chained();
    log(&a, "coffee");
    let first = v.push(&a).unwrap().put;
    // `c`, admitted since, is sealed a newer epoch alone, whose records
    // reach the folder before `a` seals it the older.
    let c = db();
    admit(&a, &c, "c", json!({}));
    a.vault_new_epoch(ALL).unwrap();
    for (digest, line) in a.vault_key_lines().unwrap() {
        store
            .put_new(&format!("{}{digest}.json", v.keys()), line.as_bytes())
            .ok();
    }
    let pulled = v.pull(&c).unwrap();
    assert!(
        pulled.refused[0].contains("does not hold yet"),
        "{pulled:?}"
    );
    assert!(!has(&c, "coffee"));
    let seen = c.vault_seen().unwrap();
    assert!(seen[&first[0]].is_empty(), "kept, covering nothing");
    assert_eq!(v.pull(&c).unwrap().opened, 0, "nothing it waits on moved");
    // `a` seals the older epoch to `c`, a record of its next ops: the pull
    // that brings it reads the bundle again, and opens it.
    v.push(&a).unwrap();
    let pulled = v.pull(&c).unwrap();
    assert!(pulled.refused.is_empty(), "{pulled:?}");
    assert!(has(&c, "coffee"));
    assert!(!c.vault_seen().unwrap()[&first[0]].is_empty());
    assert_eq!(v.pull(&c).unwrap().opened, 0);
    v.pull(&b).unwrap();
    assert!(has(&b, "coffee"));
}

/// vremya: a member's key record in `keys/` dated past the clock bound, which
/// no copy would apply yet, pauses no push. Dated now, the same record does.
#[test]
fn a_key_in_the_folder_dated_past_the_clock_pauses_nothing() {
    use ed25519_dalek::{Signer, SigningKey};
    use sha2::{Digest, Sha256};
    for (hlc, pauses) in [("2099-01-01T00:00:00.000Z/0000", false), ("", true)] {
        let (_dir, store) = store();
        let v = vault(&store);
        let [a] = members();
        // A member whose secret the test holds.
        let secret = SigningKey::from_bytes(&[9; 32]);
        let m = data_encoding::HEXLOWER.encode(secret.verifying_key().as_bytes());
        let invite = json!({
            "type": "invite", "chain": "c1", "invite_id": "m", "caps": {},
            "secret_hash": chain::secret_hash("m"), "expires": "2099-01-01T00:00:00Z",
        });
        a.sync_chain_write(invite, true).unwrap();
        a.sync_admit(&m, "m", "m", 0).unwrap();
        v.push(&a).unwrap();
        // One of `a`'s records, as `m`'s, later than any `a` holds.
        let (_, line) = a.vault_key_lines().unwrap().remove(0);
        let mut op: Value = serde_json::from_str(&line).unwrap();
        let now = system_timestamp() + SignedDuration::from_secs(1);
        let at = now.strftime("%Y-%m-%dT%H:%M:%S%.3fZ/0000").to_string();
        let hlc = if hlc.is_empty() { at } else { hlc.to_string() };
        (op["endpoint"], op["seq"], op["hlc"]) = (m.clone().into(), 1.into(), hlc.into());
        op.as_object_mut().unwrap().remove("sig");
        let digest = Sha256::digest(datum_core::db::canonical_json(&op).as_bytes());
        op["sig"] = data_encoding::HEXLOWER
            .encode(&secret.sign(&digest).to_bytes())
            .into();
        let name = format!("{}{}.json", v.keys(), "d".repeat(64));
        store.put_new(&name, op.to_string().as_bytes()).unwrap();
        log(&a, "tea");
        let pushed = v.push(&a).unwrap();
        assert_eq!(pushed.put.is_empty(), pauses, "{pushed:?}");
        let said = |s: &str| pushed.said.iter().any(|x| x.contains(s));
        assert_eq!(said("the folder holds a newer key"), pauses, "{pushed:?}");
        assert_eq!(said("dated past this copy's clock"), !pauses, "{pushed:?}");
    }
}

// ─── The channel's fixes (da-zi3ix) ───────────────────────────────────────

/// ístina: a copy writing into an audience it cannot read keeps its own
/// bundles there as it puts them, so a filtered writer pushing twice into
/// `all` puts its history once, and a pull, which reads nothing there,
/// forgets none of them while the listing holds them.
#[test]
fn a_filtered_writer_puts_its_history_into_all_once() {
    let (_dir, store) = store();
    let v = vault(&store);
    let [a] = members();
    let x = db();
    agent(&a, &x, 21, coffee());
    v.push(&a).unwrap();
    on(d21, || v.pull(&x)).unwrap();
    log(&x, "coffee");
    let into_all = |put: &[String]| put.iter().filter(|n| n.starts_with(&v.folder(ALL))).count();
    let first = on(d21, || v.push(&x)).unwrap();
    assert_eq!(into_all(&first.put), 1, "{first:?}");
    let pulled = on(d21, || v.pull(&x)).unwrap();
    assert_eq!(pulled.opened, 0, "{pulled:?}");
    let again = on(d21, || v.push(&x)).unwrap();
    assert!(again.put.is_empty(), "{again:?}");
    // A deletion still shows: the bundle gone, it is sent again.
    for name in first.put.iter().filter(|n| n.starts_with(&v.folder(ALL))) {
        store.delete(name).unwrap();
    }
    on(d21, || v.pull(&x)).unwrap();
    let resent = on(d21, || v.push(&x)).unwrap();
    assert_eq!(into_all(&resent.put), 1, "{resent:?}");
    v.pull(&a).unwrap();
    assert!(has(&a, "coffee"));
}

/// A filtered audience's push moves past the ops its filter leaves out, so
/// an entry that stops passing reaches a vault-only reader as a removal, and
/// a push with nothing new puts nothing (da_ksqyy7de).
#[test]
fn an_entry_leaving_a_filtered_audience_is_removed_from_its_reader() {
    let (_dir, store) = store();
    let v = vault(&store);
    let [a] = members();
    let x = db();
    agent(&a, &x, 21, coffee());
    log(&a, "tea");
    log(&a, "coffee");
    v.push(&a).unwrap();
    on(d21, || v.pull(&x)).unwrap();
    assert!(has(&x, "coffee") && !has(&x, "tea"));
    let own = v.folder(&device(21));
    let into_x = |put: &[String]| put.iter().filter(|n| n.starts_with(&own)).count();
    assert_eq!(
        into_x(&v.push(&a).unwrap().put),
        0,
        "nothing new, nothing put"
    );
    let sql = "SELECT hid FROM entries WHERE field = 'coffee'";
    let hid: String = a.conn().query_row(sql, [], |r| r.get(0)).unwrap();
    let mut e = a.get_entry(&hid).unwrap();
    e.field = "tea".into();
    a.save_existing_entry(&e).unwrap();
    assert_eq!(into_x(&v.push(&a).unwrap().put), 1);
    on(d21, || v.pull(&x)).unwrap();
    assert!(!has(&x, "coffee"), "the entry that left the filter is gone");
}

/// ístina: the apply judges each op by its signer, not by the channel. A
/// filtered writer's op outside its fields, carried into `all` by the
/// vault, is refused as from that writer's session.
#[test]
fn a_filtered_writers_op_outside_its_filter_is_refused_from_the_vault() {
    use ed25519_dalek::{Signer, SigningKey};
    use sha2::{Digest, Sha256};
    let (_dir, store) = store();
    let v = vault(&store);
    let [a] = members();
    let x = db();
    agent(&a, &x, 21, coffee());
    v.push(&a).unwrap();
    on(d21, || v.pull(&x)).unwrap();
    log(&x, "coffee");
    // Its coffee op made a tea op, signed again with its key: what a copy
    // of the writer with no check as typed would sign.
    let mine = x.sync_ops_since(&BTreeMap::new(), false, None).unwrap();
    let line = mine.iter().rev().find(|l| l.contains("coffee")).unwrap();
    let tea = line.replace("coffee", "tea");
    let mut op: Value = serde_json::from_str(&tea).unwrap();
    op.as_object_mut().unwrap().remove("sig");
    let digest = Sha256::digest(datum_core::db::canonical_json(&op).as_bytes());
    let key = SigningKey::from_bytes(&x.sync_endpoint_secret().unwrap());
    op["sig"] = data_encoding::HEXLOWER
        .encode(&key.sign(&digest).to_bytes())
        .into();
    put_as(&v, &x, &a, vec![op.to_string()]);
    let pulled = v.pull(&a).unwrap();
    assert!(!has(&a, "tea"), "{pulled:?}");
    let refused = &pulled.applied.summary.refused;
    let outside = |r: &String| r.contains("a writer of «coffee»") && r.contains("«tea»");
    assert!(refused.iter().any(outside), "{pulled:?}");
}

/// A newer key in `keys/` whose chain record never comes (never written,
/// or a crash between the file and the record) pauses a push for LAPSE
/// pushes, and then no longer, saying so.
#[test]
fn a_key_records_pause_lapses_when_its_chain_record_never_comes() {
    let (_dir, store) = store();
    let v = vault(&store);
    let (a, b) = chained();
    v.push(&a).unwrap();
    v.pull(&b).unwrap();
    b.vault_new_epoch(ALL).unwrap();
    // The record's file alone: no bundle of `b`'s ever carries it.
    for (digest, line) in b.vault_key_lines().unwrap() {
        store
            .put_new(&format!("{}{digest}.json", v.keys()), line.as_bytes())
            .ok();
    }
    log(&a, "tea");
    for _ in 0..LAPSE {
        let pushed = v.push(&a).unwrap();
        assert!(pushed.put.is_empty(), "{pushed:?}");
        assert!(
            pushed.said[0].contains("the folder holds a newer key"),
            "{pushed:?}"
        );
    }
    let pushed = v.push(&a).unwrap();
    assert!(!pushed.put.is_empty(), "{pushed:?}");
    assert!(
        pushed
            .said
            .iter()
            .any(|s| s.contains(&format!("in {LAPSE} pushes"))),
        "{pushed:?}"
    );
}

// ─── datum.day's side (da-zi3ix) ──────────────────────────────────────────

use super::super::channel::{self, Given};

/// The page's store: the listing it read and the blobs it got.
fn given(store: &LocalStore, got: &BTreeMap<String, String>) -> Given {
    Given::read(&json!({"listing": all(store), "got": got})).unwrap()
}

/// datum.day's leader, its HTTP a `LocalStore`: `push --stdout`'s bundles
/// put as named, then `apply` asked until it wants nothing, each name it
/// wants got for it. The same bundles a native exchange makes and opens.
#[test]
fn the_pages_push_and_apply_move_what_a_native_exchange_does() {
    use data_encoding::BASE64;
    let (_dir, store) = store();
    let (a, b) = chained();
    log(&a, "coffee");
    let pushed = channel::push_given(
        &a,
        &given(&store, &BTreeMap::new()),
        (NAMES, BTreeMap::new()),
    )
    .unwrap();
    let put = pushed["put"].as_array().unwrap();
    assert!(!put.is_empty(), "{pushed}");
    for p in put {
        let bytes = BASE64
            .decode(p["bytes"].as_str().unwrap().as_bytes())
            .unwrap();
        store.put_new(p["name"].as_str().unwrap(), &bytes).unwrap();
    }
    let mut got = BTreeMap::new();
    let mut asked = 0;
    let answer = loop {
        let answer =
            channel::apply_given(&b, &given(&store, &got), (NAMES, BTreeMap::new())).unwrap();
        let want = answer["want"].as_array().unwrap();
        if want.is_empty() {
            break answer;
        }
        for n in want.iter().map(|n| n.as_str().unwrap()) {
            got.insert(n.to_string(), BASE64.encode(&store.get(n).unwrap()));
        }
        asked += 1;
        assert!(asked < 4, "{answer}");
    };
    assert!(answer["opened"].as_u64() > Some(0), "{answer}");
    assert!(has(&b, "coffee"));
    // And what the page put, a native pull reads as any.
    let c = db();
    admit(&a, &c, "c", json!({}));
    vault(&store).pull(&a).unwrap();
    vault(&store).push(&a).unwrap();
    vault(&store).pull(&c).unwrap();
    assert!(has(&c, "coffee"));
}

/// A bundle kept to be read again that is deleted from the store before it
/// is read is wanted no more: the page's pull goes on without it, as a
/// native pull forgets a name gone from the listing (canary-kimi-k3, #2391).
#[test]
fn the_page_wants_no_bundle_gone_from_the_listing() {
    use data_encoding::BASE64;
    let (_dir, store) = store();
    let v = vault(&store);
    let [a, _, c] = members();
    let d = db();
    v.push(&a).unwrap();
    v.pull(&c).unwrap();
    records(&a, &d);
    let before = all(&store);
    let purged = json!({"purged": {id(&d): [[1, 5]]}}).to_string();
    put_as(&v, &d, &a, vec![d.vault_sign_word(&purged).unwrap()]);
    let word = all(&store)
        .into_iter()
        .find(|n| !before.contains(n))
        .unwrap();
    assert_eq!(v.pull(&c).unwrap().opened, 1);
    // The chain moves, by a session, so the word is to be read again: and it
    // is deleted before the next exchange.
    let invite = json!({
        "type": "invite", "chain": "c1", "invite_id": "e", "caps": {},
        "secret_hash": chain::secret_hash("t"), "expires": "2099-01-01T00:00:00Z",
    });
    a.sync_chain_write(invite, true).unwrap();
    records(&a, &c);
    store.delete(&word).unwrap();
    let mut got = BTreeMap::new();
    for asked in 0.. {
        let answer =
            channel::apply_given(&c, &given(&store, &got), (NAMES, BTreeMap::new())).unwrap();
        let want = answer["want"].as_array().unwrap();
        assert!(!want.iter().any(|n| n == &json!(word)), "{answer}");
        if want.is_empty() {
            assert_eq!(answer["opened"], 0, "{answer}");
            break;
        }
        for n in want.iter().map(|n| n.as_str().unwrap()) {
            got.insert(n.to_string(), BASE64.encode(&store.get(n).unwrap()));
        }
        assert!(asked < 4, "{answer}");
    }
    assert!(!c.vault_names().unwrap().contains(&word));
}

/// A grant's names key that does not read is refused, never replaced by a
/// fresh one (vremya, #2391); a full member's grant with none makes the
/// chain's (da-jwhg0).
#[test]
fn a_names_key_that_does_not_read_is_refused_not_replaced() {
    let [a] = members();
    let key = "ab".repeat(32);
    for bad in [
        format!("{}z", &key[..63]),
        key[..62].to_string(),
        "7".into(),
    ] {
        let mut kept = json!({"store": "local", "path": "/x", "names_key": bad});
        let before = kept.clone();
        assert!(channel::names_key(&a, &mut kept).is_err(), "{bad}");
        assert_eq!(kept, before, "{bad}");
    }
    let mut kept = json!({"store": "local", "path": "/x"});
    let Names::Key(made) = channel::names_key(&a, &mut kept).unwrap() else {
        panic!("a full member makes the chain's names key");
    };
    assert_eq!(kept["names_key"], data_encoding::HEXLOWER.encode(&made));
    let pasted = json!({"store": "local", "path": "/x", "names_key": key.to_uppercase()});
    let e = channel::check_chains_key(&a, &pasted)
        .unwrap_err()
        .to_string();
    assert!(e.contains("not the one this chain's vault uses"), "{e}");
}

// ─── The chain's names key and its store's pin (da-jwhg0) ─────────────────

/// `copy` connects `kept`, a grant of its own carrying no names key: the
/// names key it reaches the folder by, which it keeps.
fn joins(copy: &Db, kept: &Value) -> [u8; 32] {
    let mut kept = kept.clone();
    match channel::names_key(copy, &mut kept).unwrap() {
        Names::Key(k) => k,
        Names::Waits(w) => panic!("waits for {w}"),
    }
}

/// Two members of one chain, each connecting a grant of its own to `store`,
/// `kept` and `kept_b`, nothing pasted: `b` reaches the folder by the key
/// `a`'s connect made and reads what `a` put. Then a grant to `other` on `b`
/// adds a second vault, its own key (da_o0iyrnwl), and on a writer, which
/// adds none, is refused in words naming `named` and `other_named`.
fn a_pair_meets<S: VaultStore>(
    store: &S,
    kept: Value,
    kept_b: Value,
    other: Value,
    words: [&str; 2],
) {
    let [a, b] = members();
    let w = db();
    admit(&a, &w, "w", json!({"role": "writer"}));
    let k = joins(&a, &kept);
    records(&a, &b);
    records(&a, &w);
    assert_eq!(joins(&b, &kept_b), k, "b takes the chain's key");
    assert_eq!(joins(&w, &kept_b), k, "so does the writer");
    log(&a, "coffee");
    channel::exchange(&a, store, k).unwrap();
    channel::exchange(&b, store, k).unwrap();
    assert!(has(&b, "coffee"), "b reads what a put");
    assert_ne!(joins(&b, &other), k, "a second vault, its own key");
    let first = a
        .sync_chain()
        .unwrap()
        .vault_names_commit()
        .unwrap()
        .0
        .to_string();
    assert_eq!(
        first,
        chain::names_commit(&k),
        "the pin is the first's still"
    );
    let e = channel::names_key(&w, &mut other.clone())
        .unwrap_err()
        .to_string();
    for w in words {
        assert!(e.contains(w), "{w}: {e}");
    }
}

#[test]
fn a_member_joins_a_local_vault_by_connecting_its_own_grant() {
    let (dir, store) = store();
    let path = dir.path().join("vault");
    let kept = json!({"store": "local", "path": path});
    let other = json!({"store": "local", "path": "/elsewhere"});
    let words = [path.to_str().unwrap(), "/elsewhere"];
    a_pair_meets(&store, kept.clone(), kept, other, words);
}

#[test]
fn a_member_joins_a_dropbox_vault_by_connecting_its_own_grant() {
    let fake = super::super::dropbox::fake::Fake::start();
    let (ga, gb) = (fake.grant(), fake.grant());
    assert_ne!(ga.refresh_token, gb.refresh_token, "a grant each");
    let store = super::super::DropboxStore::new(ga.clone(), fake.hosts());
    let mut other = gb.to_json();
    other["account_id"] = "dbid:another".into();
    let words = [
        "the Dropbox account dbid:another",
        "the Dropbox account dbid:fake-account",
    ];
    a_pair_meets(&store, ga.to_json(), gb.to_json(), other, words);
}

#[test]
fn a_member_joins_an_s3_vault_by_connecting_its_own_grant() {
    let bucket = super::super::s3::fake::Server::start();
    let store = super::super::S3Store::new(bucket.grant("v"));
    let other = bucket.grant("w").to_json();
    let words = ["under w", "under v"];
    a_pair_meets(
        &store,
        bucket.grant("v").to_json(),
        bucket.grant("v").to_json(),
        other,
        words,
    );
}

/// Only a full member makes the names key: a reader, a writer and an agent
/// wait for one, and a member the key is not sealed to yet waits for its
/// seal, which the next connect of a member holding it writes.
#[test]
fn a_copy_that_is_no_full_member_waits_for_one_to_connect() {
    let kept = json!({"store": "local", "path": "/x"});
    let [a, b] = members();
    let (r, w, x) = (db(), db(), db());
    admit(&a, &r, "r", json!({"role": "reader"}));
    admit(&a, &w, "w", json!({"role": "writer"}));
    agent(&a, &x, 21, coffee());
    for c in [&r, &w, &x] {
        records(&a, c);
        let waits = on(d21, || channel::names_key(c, &mut kept.clone())).unwrap();
        assert_eq!(waits, Names::Waits("a full member to connect the vault"));
    }
    let k = joins(&a, &kept);
    for c in [&r, &w, &x] {
        records(&a, c);
        assert_eq!(on(d21, || joins(c, &kept)), k);
    }
    // Admitted after: it waits for its seal, which a's next connect writes.
    let late = db();
    admit(&a, &late, "late", json!({}));
    records(&a, &late);
    let waits = channel::names_key(&late, &mut kept.clone()).unwrap();
    assert_eq!(
        waits,
        Names::Waits("a member to seal it the vault's names key")
    );
    joins(&a, &kept);
    records(&a, &late);
    assert_eq!(joins(&late, &kept), k);
    let _ = b;
}

/// The pin does not move once a copy opened it (ístina, on #2426): a full
/// member's record dated before the first, folded after it, moves the fold's
/// pin, and the copy that opened the first refuses it, loudly, until its
/// person forgets the store and connects again.
#[test]
fn a_pin_dated_before_the_first_and_folded_after_it_is_refused() {
    let kept = json!({"store": "local", "path": "/x"});
    let [a, b] = members();
    // `b` writes first, `a` not holding it: `a`'s opens and is remembered.
    let kb = joins(&b, &kept);
    std::thread::sleep(std::time::Duration::from_millis(5));
    let ka = joins(&a, &kept);
    assert_ne!(ka, kb);
    records(&b, &a);
    let e = channel::names_key(&a, &mut kept.clone())
        .unwrap_err()
        .to_string();
    assert!(e.contains("pin moved"), "{e}");
    // `b`'s own stands; a deliberate reconnect on `a` takes it.
    records(&a, &b);
    assert_eq!(joins(&b, &kept), kb);
    a.vault_store_forget().unwrap();
    assert_eq!(joins(&a, &kept), kb);
}

/// `copy` connects `kept` as `sync vault keep` does: its names key, then the
/// grant kept for the daemon's exchanges.
fn connects(copy: &Db, kept: &Value) -> [u8; 32] {
    let mut kept = kept.clone();
    let Names::Key(k) = channel::names_key(copy, &mut kept).unwrap() else {
        panic!("waits");
    };
    copy.vault_store_keep(&kept).unwrap();
    k
}

/// Two full members connecting first at once, nothing synced between, each
/// set a pin and remember it. Once they sync, the one whose record folds
/// second is refused by its next exchange, in words that name the case and
/// the way out; its disconnect and connect take the first's pin, and it
/// reads the first's bundles (da-ac3s4).
#[test]
fn of_two_first_connects_at_once_the_second_is_refused_until_it_connects_again() {
    let dir = tempfile::tempdir().unwrap();
    let kept = json!({"store": "local", "path": dir.path().join("vault")});
    let [a, b] = members();
    let (ka, kb) = (connects(&a, &kept), connects(&b, &kept));
    assert_ne!(ka, kb, "each set a pin of its own");
    records(&a, &b);
    records(&b, &a);
    let commit = |c: &Db| {
        c.sync_chain()
            .unwrap()
            .vault_names_commit()
            .unwrap()
            .0
            .to_string()
    };
    assert_eq!(commit(&a), commit(&b), "one fold, on both");
    let (first, second, k) = match commit(&a) == chain::names_commit(&ka) {
        true => (&a, &b, ka),
        false => (&b, &a, kb),
    };
    assert_eq!(commit(first), chain::names_commit(&k));
    log(first, "coffee");
    channel::exchange_kept(first, None).unwrap();
    let e = channel::exchange_kept(second, None)
        .unwrap_err()
        .to_string();
    for w in [
        "pin moved",
        "two connected first at once",
        "`datum sync vault disconnect` and connect again",
    ] {
        assert!(e.contains(w), "{w}: {e}");
    }
    assert!(!has(second, "coffee"), "refused, it read nothing");
    second.vault_store_forget().unwrap();
    assert_eq!(connects(second, &kept), k, "it holds the first's pin");
    channel::exchange_kept(second, None).unwrap();
    assert!(has(second, "coffee"), "it reads the first's bundles");
}

/// The admin key `[9; 32]`'s signature on `r`.
fn by_admin(mut r: Value) -> Value {
    r["sig"] = chain::sign_ed25519(&r, &[9; 32]).into();
    r
}

/// `by` admits `who` in a locked chain, by an invite the admin signed.
fn admit_locked(by: &Db, who: &Db, name: &str) {
    let invite = json!({
        "type": "invite", "chain": "c1", "invite_id": name, "caps": {},
        "secret_hash": chain::secret_hash(name), "expires": "2099-01-01T00:00:00Z",
    });
    by.sync_chain_write(by_admin(invite), true).unwrap();
    by.sync_admit(&id(who), name, name, 0).unwrap();
}

/// In a locked chain setting the pin is an admin's act; a record sealing the
/// pin set to a holder admitted later is a message (ístina, on #2426).
#[test]
fn a_locked_chains_vault_pin_takes_an_admins_signature() {
    let kept = json!({"store": "local", "path": "/x"});
    let (a, b, c) = (db(), db(), db());
    let admins = json!([{"key": chain::ed25519_admin_key(&[9; 32]), "label": "k"}]);
    let genesis = json!({"type": "genesis", "chain": "c1", "admins": admins, "label": "a"});
    a.sync_chain_write(by_admin(genesis), true).unwrap();
    admit_locked(&a, &b, "m1");
    assert!(!a.sync_chain().unwrap().is_open());
    let waits = channel::names_key(&a, &mut kept.clone()).unwrap();
    assert_eq!(waits, Names::Waits(channel::APPROVAL));
    // Unsigned, the fold takes none of them.
    let mut k = kept.clone();
    for r in channel::pin_records(&a, &mut k).unwrap().unwrap() {
        let _ = a.sync_chain_write(r, true);
    }
    assert!(a.sync_chain().unwrap().vault_names_commit().is_none());
    // Signed, it does, and `b` joins.
    for r in channel::pin_records(&a, &mut k).unwrap().unwrap() {
        a.sync_chain_write(by_admin(r), true).unwrap();
    }
    let key = joins(&a, &kept);
    records(&a, &b);
    assert_eq!(joins(&b, &kept), key);
    // `c`, admitted after, is sealed the pin by `a`'s next connect, unsigned.
    admit_locked(&a, &c, "m2");
    joins(&a, &kept);
    records(&a, &c);
    assert_eq!(joins(&c, &kept), key);
}

/// A copy whose chain holds key records of a vault, connecting a folder
/// holding none of them, is told: an empty folder, or another vault.
#[test]
fn a_folder_holding_none_of_the_chains_keys_is_said_to_be_foreign() {
    let (_dir, full) = store();
    let [a, b] = members();
    let kept = json!({"store": "local", "path": "/x"});
    let k = joins(&a, &kept);
    log(&a, "coffee");
    channel::exchange(&a, &full, k).unwrap();
    assert_eq!(channel::folder_check(&a, &full, k).unwrap(), None);
    records(&a, &b);
    let (_empty_dir, empty) = store();
    let why = channel::folder_check(&b, &empty, k).unwrap().unwrap();
    assert!(why.contains("is empty"), "{why}");
    empty.put_new("elsewhere/x.dmb", b"x").unwrap();
    let why = channel::folder_check(&b, &empty, k).unwrap().unwrap();
    assert!(why.contains("holds none of this chain's"), "{why}");
}

/// An exchange says what it waits on: a copy no member has admitted, and a
/// writer whose own audience has no key yet.
#[test]
fn an_exchange_says_what_it_waits_on() {
    let (_dir, store) = store();
    let [a] = members();
    let x = db();
    agent(&a, &x, 21, coffee());
    records(&a, &x);
    let outsider = db();
    records(&a, &outsider);
    let waits = channel::exchange(&outsider, &store, NAMES)
        .unwrap()
        .unwrap()
        .waits;
    assert_eq!(waits, ["a member to admit this copy"]);
    let waits = on(d21, || channel::exchange(&x, &store, NAMES))
        .unwrap()
        .unwrap()
        .waits;
    assert_eq!(waits, ["a member to seal it a key"]);
    let noted = x.vault_noted().unwrap().unwrap();
    assert_eq!(noted["waits"], json!(["a member to seal it a key"]));
    assert!(noted["pulled"].is_string() && noted["pushed"].is_string());
    channel::exchange(&a, &store, NAMES).unwrap();
    let waits = on(d21, || channel::exchange(&x, &store, NAMES))
        .unwrap()
        .unwrap()
        .waits;
    assert!(waits.is_empty(), "{waits:?}");
}

/// A member that has not pulled what a session pushed before its code's
/// expiry writes no revoke from what it holds (da_lxjorzhv): the fold keeps
/// the lowest head any revoke names, so one written before the pull cut the
/// session's pushed entries on every copy. Written by the exchange's push,
/// after its pull, the entries stand everywhere.
#[test]
fn an_expiry_revoke_waits_for_a_pull_and_cuts_nothing_pushed_before_it() {
    // The setup must push «coffee» before the expiry, or a member's exchange
    // past it rightly cuts the session first: a loaded runner gets a longer
    // window rather than a red (da_37klncor). A longer window is the same
    // scenario, a push before the expiry and a revoke after it, asserted the
    // same; only the clock gets room. The cap keeps a runner that never fits
    // the setup in a window red, not waiting forever.
    let mut window = 1;
    while !expiry_revoke_after_push(SignedDuration::from_secs(window)) {
        window *= 2;
        assert!(window <= 32, "the setup never ran inside its window");
    }
}

/// The scenario above with the standing expiring `window` from its start,
/// false, having asserted nothing, where the push of «coffee» ended past it.
fn expiry_revoke_after_push(window: SignedDuration) -> bool {
    let (_dir, store) = store();
    let v = vault(&store);
    let [a, b] = members();
    let x = db();
    // Each member says its grant works at its first exchange (da_oi2rlnh0):
    // said before the window opens, so it costs nothing inside it.
    for m in [&a, &b] {
        channel::exchange(m, &store, NAMES).unwrap();
    }
    let expires = system_timestamp() + window;
    let standing = json!({
        "type": "standing", "chain": "c1", "device": device(21), "caps": coffee(),
        "label": "agent", "expires": expires.to_rfc3339(),
    });
    a.sync_chain_write(standing, true).unwrap();
    let proof = x.sync_standing_claim(&[21; 32], "c1").unwrap();
    let proof = proof.strip_prefix(chain::STANDING).unwrap();
    a.sync_admit_standing(&id(&x), "agent", proof, 0).unwrap();
    channel::exchange(&a, &store, NAMES).unwrap();
    channel::exchange(&b, &store, NAMES).unwrap();
    on(d21, || v.pull(&x)).unwrap();
    log(&x, "coffee");
    on(d21, || v.push(&x)).unwrap();
    let Ok(left) = std::time::Duration::try_from(expires.duration_since(system_timestamp())) else {
        return false;
    };
    std::thread::sleep(left);
    std::thread::sleep(std::time::Duration::from_millis(50));

    b.sync_end_expired_standings().unwrap();
    channel::exchange(&b, &store, NAMES).unwrap();
    channel::exchange(&a, &store, NAMES).unwrap();
    let revokes =
        "SELECT COUNT(*) FROM ops WHERE json_extract(body, '$.effect.type') = 'revoke_standing'";
    let count = |db: &Db| {
        db.conn()
            .query_row(revokes, [], |r| r.get::<_, i64>(0))
            .unwrap()
    };
    assert_eq!((count(&a), count(&b)), (1, 1));
    assert!(has(&a, "coffee") && has(&b, "coffee"));
    true
}

/// A copy says in its own `describe` whether it holds a working grant, so
/// every member's device list shows it (da_oi2rlnh0): once when an exchange
/// first reaches the store, again only when the grant ends or is forgotten,
/// never at each exchange.
#[test]
fn a_copy_says_its_vault_grant_works_only_when_that_changes() {
    datum_core::db::set_client_source(|| Some("a-client".into()));
    let dir = tempfile::tempdir().unwrap();
    let kept = json!({"store": "local", "path": dir.path().join("vault")});
    let [a, b] = members();
    let said = |of: &Db, by: &Db| {
        let me = of.sync_endpoint_id().unwrap();
        by.sync_chain().unwrap().member(&me).unwrap().vault.clone()
    };
    let describes = |c: &Db| -> i64 {
        let sql = "SELECT COUNT(*) FROM ops WHERE json_extract(body, '$.effect.type') = 'describe'";
        c.conn().query_row(sql, [], |r| r.get(0)).unwrap()
    };
    assert_eq!(said(&a, &a), None, "nothing said yet");
    let names = connects(&a, &kept);
    channel::waiting(&a, "a pin").unwrap();
    assert_eq!(
        said(&a, &a),
        None,
        "an exchange that only waits reached no store"
    );
    channel::exchange_kept(&a, None).unwrap();
    let works = said(&a, &a).unwrap();
    assert_eq!(
        (works["store"].as_str(), works["works"].as_bool()),
        (Some("local"), Some(true))
    );
    let n = describes(&a);
    channel::exchange_kept(&a, None).unwrap();
    assert_eq!(
        describes(&a),
        n,
        "an exchange that changes nothing writes nothing"
    );
    records(&a, &b);
    assert_eq!(
        said(&a, &b).unwrap()["works"],
        true,
        "another member reads it"
    );
    assert_eq!(said(&b, &b), None, "a copy that said nothing is unknown");
    // Its grant ended at the store: said once.
    let store = LocalStore::new(dir.path().join("vault")).unwrap();
    store.revoke().unwrap();
    assert!(channel::exchange(&a, &store, names).is_err());
    assert_eq!(said(&a, &a).unwrap()["works"], false);
    let n = describes(&a);
    let _ = channel::exchange(&a, &store, names);
    assert_eq!(describes(&a), n, "a second failure writes nothing");
    a.vault_store_forget().unwrap();
    assert_eq!(said(&a, &a), Some(Value::Null), "forgotten: no grant here");
}

/// A bundle's name says when it was written (da_lgraujlz), which orders what
/// its writer said it runs against a handshake's read.
#[test]
fn a_bundles_name_says_when_it_was_written() {
    let _at = freeze_system_time("2001-02-03T04:05:06.789Z");
    assert_eq!(ulid_ms(&ulid()), system_timestamp().timestamp_millis());
    assert_eq!(ulid_ms("01ARYZ6S41TSV4RRFFQ69G5FAV"), 1_469_918_176_385);
    assert_eq!(ulid_ms("not a ulid"), 0);
}

/// More than one vault (da_o0iyrnwl): a full member's grant to a second store
/// adds a vault, its own names key, kept beside the first and replacing
/// nothing. The first's pin, key and folder are as they were, so a copy
/// keeping the first alone exchanges as before; and a build before, which
/// takes a record only with the pin's key and store, refuses the second's,
/// whose commitments are neither, and goes on with the first.
#[test]
fn a_second_vault_leaves_the_first_as_it_was() {
    let (one, two) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let first = json!({"store": "local", "path": one.path()});
    let second = json!({"store": "local", "path": two.path()});
    let [a, b] = members();
    let pin = |c: &Db| {
        let chain = c.sync_chain().unwrap();
        let (k, s) = chain.vault_names_commit().unwrap();
        (k.to_string(), s.to_string())
    };
    let key = connects(&a, &first);
    let pinned = pin(&a);
    assert_ne!(connects(&a, &second), key, "each vault its own names key");
    assert_eq!(pin(&a), pinned, "the pin is the first's still");
    let chain = a.sync_chain().unwrap();
    let vaults = chain.vault_names_vaults();
    assert_eq!(vaults.len(), 2);
    assert!(vaults[1].0 != pinned.0 && vaults[1].1 != pinned.1);
    assert_eq!(a.vault_stores().unwrap().len(), 2, "none replaced");
    log(&a, "coffee");
    channel::exchange_kept(&a, None).unwrap();
    for dir in [&one, &two] {
        let bundles = all(&LocalStore::new(dir.path()).unwrap());
        assert!(bundles.iter().any(|n| n.ends_with(".dmb")), "{bundles:?}");
    }
    records(&a, &b);
    assert_eq!(connects(&b, &first), key, "the first's key, as before");
    channel::exchange_kept(&b, None).unwrap();
    assert!(has(&b, "coffee"));
    assert_eq!(b.vault_stores().unwrap().len(), 1);
}

/// The account doors a push puts (docs/sync-vault.md §1.8, da_vlcmexjd): one
/// for each `all` epoch, none for a filtered audience's; refused through a
/// grant to another store; and none for a removed admin key's later epochs.
#[test]
fn account_doors_open_all_epochs_alone_in_their_own_store_to_admins_not_removed() {
    let (dir, store) = store();
    let kept = json!({"store": "local", "path": dir.path().join("vault")});
    let (old, new) = ([9; 32], [8; 32]);
    let admin = |k: &[u8; 32]| json!({"key": chain::ed25519_admin_key(k), "label": "k"});
    let a = db();
    let genesis = json!({"type": "genesis", "chain": "c1", "admins": [admin(&old)], "label": "a"});
    a.sync_chain_write(by_admin(genesis), true).unwrap();
    for r in channel::pin_records(&a, &mut kept.clone())
        .unwrap()
        .unwrap()
    {
        a.sync_chain_write(by_admin(r), true).unwrap();
    }
    let standing = json!({
        "type": "standing", "chain": "c1", "device": device(21), "caps": coffee(), "label": "agent",
    });
    a.sync_chain_write(by_admin(standing), true).unwrap();
    let push = |field: &str| {
        log(&a, field);
        channel::exchange(&a, &store, joins(&a, &kept)).unwrap();
        epoch(&a).0
    };
    // The epochs `key`'s doors in the folder open to.
    let opened = |key: &[u8; 32]| -> Vec<String> {
        let doors = channel::account_door(&a, &store, &kept, key).unwrap();
        doors.unwrap().1.into_keys().collect()
    };
    let put = |key: &[u8; 32]| {
        let at = chain::account_doors(&chain::ed25519_admin_key(key));
        all(&store).iter().filter(|n| n.starts_with(&at)).count()
    };

    let first = push("coffee");
    let secrets = a.vault_secrets(&[]).unwrap();
    assert!(secrets.values().any(|s| s.audience == device(21)));
    assert_eq!((opened(&old), put(&old)), (vec![first.clone()], 1));

    let other = json!({"store": "local", "path": "/elsewhere"});
    let e = channel::account_door(&a, &store, &other, &old)
        .err()
        .unwrap();
    assert!(e.to_string().contains("this grant is refused"), "{e}");

    let mut add = admin(&new);
    add["type"] = "add_admin".into();
    add["chain"] = "c1".into();
    a.sync_chain_write(by_admin(add), true).unwrap();
    let mut remove = json!({
        "type": "remove_admin", "chain": "c1", "key": chain::ed25519_admin_key(&old),
    });
    remove["sig"] = chain::sign_ed25519(&remove, &new).into();
    a.sync_chain_write(remove, true).unwrap();
    let second = push("tea");
    assert_ne!(first, second);
    assert_eq!((opened(&old), put(&old)), (vec![first], 1));
    assert!(opened(&new).contains(&second));
}
