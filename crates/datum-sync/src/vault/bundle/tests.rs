//! Bundles through a [`LocalStore`] (da-l5xn9).

use std::cell::RefCell;
use std::collections::BTreeMap;

use datum_core::db::chain;
use datum_core::entry::{Entry, Verb};

use super::super::LocalStore;
use super::*;

const NAMES: [u8; 32] = [7; 32];

fn vault<S: VaultStore>(store: &S) -> Vault<'_, S, Clear> {
    Vault {
        store,
        cipher: &Clear,
        names: NAMES,
        chain: "c1".into(),
        limits: LIMITS,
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
    let (a, b) = (db(), db());
    let genesis = json!({"type": "genesis", "chain": "c1", "admins": [], "label": "a"});
    a.sync_chain_write(genesis, true).unwrap();
    let invite = json!({
        "type": "invite", "chain": "c1", "invite_id": "b", "caps": {},
        "secret_hash": chain::secret_hash("s"), "expires": "2099-01-01T00:00:00Z",
    });
    a.sync_chain_write(invite, true).unwrap();
    a.sync_admit(&id(&b), "b", "s", 0).unwrap();
    records(&a, &b);
    (a, b)
}

#[test]
fn two_copies_sync_through_a_local_store_alone() {
    let (_dir, store) = store();
    let v = vault(&store);
    let (a, b) = chained();
    log(&a, "coffee");
    v.pull(&a).unwrap();
    assert!(!v.push(&a).unwrap().is_empty());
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
    assert!(v.push(&a).unwrap().is_empty());
}

#[test]
fn a_covers_line_claiming_every_seq_covers_only_the_ops_that_verify() {
    let (_dir, store) = store();
    let v = vault(&store);
    let (a, c) = (db(), db());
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
    });
    let text = [vec![hint.to_string()], lines].concat().join("\n");
    v.put(&id(&a), &text).unwrap();
    v.pull(&c).unwrap();
    assert_eq!(
        c.vault_vector().unwrap(),
        BTreeMap::from([(id(&a), last - 1)])
    );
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

/// A bundle under `by`'s name holding `lines` after a hint claiming nothing.
fn put_as(v: &Vault<'_, LocalStore, Clear>, by: &Db, lines: Vec<String>) {
    let hint = json!({"covers": {}, "chain": "c1", "audience": "all", "by": id(by)});
    let text = [vec![hint.to_string()], lines].concat().join("\n");
    v.put(&id(by), &text).unwrap();
}

#[test]
fn a_word_is_believed_only_signed_by_its_writer_a_live_full_member() {
    let (_dir, store) = store();
    let v = vault(&store);
    let (a, b) = chained();
    let c = db();
    let ops = a.vault_ops(&BTreeMap::new(), 100).unwrap();
    let head = ops.len() as i64;
    // The seqs just past a's head: with no order, a word believed whole would
    // carry the vector to `head + 50`. The order a writes below takes `head + 1`.
    let purged = json!({"purged": {id(&a): [[head + 1, head + 50]]}}).to_string();
    // Bare, signed by another, and signed with a bad signature: dropped.
    let mut bad: Value = serde_json::from_str(&a.vault_sign_word(&purged).unwrap()).unwrap();
    bad["word"]["purged"][id(&a)] = json!([[head + 1, head + 60]]);
    let others = b.vault_sign_word(&purged).unwrap();
    put_as(
        &v,
        &a,
        [ops, vec![purged.clone(), others, bad.to_string()]].concat(),
    );
    let pulled = v.pull(&c).unwrap();
    assert_eq!(pulled.applied.dropped.len(), 3, "{pulled:?}");
    assert_eq!(c.vault_vector().unwrap()[&id(&a)], head);
    assert_eq!(v.pull(&c).unwrap().opened, 0, "refused for good");
    // Signed by its writer, a member, with no wipe order on the chain: the
    // apply fills nothing, so it covers nothing, and waits on the chain.
    put_as(&v, &a, vec![a.vault_sign_word(&purged).unwrap()]);
    let pulled = v.pull(&c).unwrap();
    assert_eq!(pulled.opened, 1, "{pulled:?}");
    assert!(pulled.applied.dropped.is_empty(), "{pulled:?}");
    assert_eq!(c.vault_vector().unwrap()[&id(&a)], head);
    assert_eq!(v.pull(&c).unwrap().opened, 0, "nothing it waits on moved");
    // The order comes: in the round after it lands, the word fills its seqs
    // as stubs, and covers them.
    wipe(&a);
    v.push(&a).unwrap();
    assert_eq!(v.pull(&c).unwrap().opened, 2);
    assert_eq!(c.vault_vector().unwrap()[&id(&a)], head + 50);
    assert_eq!(v.pull(&c).unwrap().opened, 0, "judged, it is read no more");
}

/// ístina (da-f7fib): a word whose writer is no member is read again only
/// once a chain record lands, which no one outside the membership can make,
/// so a key of one's own buys no copy's bandwidth at every pull.
#[test]
fn a_non_members_word_is_read_again_only_once_the_chain_moves() {
    let (_dir, store) = store();
    let v = vault(&store);
    let (a, _) = chained();
    let (c, d) = (db(), db());
    v.push(&a).unwrap();
    v.pull(&c).unwrap();
    records(&a, &d);
    let purged = json!({"purged": {id(&d): [[1, 5]]}}).to_string();
    put_as(&v, &d, vec![d.vault_sign_word(&purged).unwrap()]);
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
    let (a, w, c) = (db(), db(), db());
    let genesis = json!({"type": "genesis", "chain": "c1", "admins": [], "label": "a"});
    a.sync_chain_write(genesis, true).unwrap();
    let invite = json!({
        "type": "invite", "chain": "c1", "invite_id": "w", "caps": {"role": "writer"},
        "secret_hash": chain::secret_hash("s"), "expires": "2099-01-01T00:00:00Z",
    });
    a.sync_chain_write(invite, true).unwrap();
    a.sync_admit(&id(&w), "w", "s", 0).unwrap();
    records(&a, &w);
    for f in ["coffee", "tea", "mood"] {
        log(&w, f);
    }
    let took = w.sync_vector().unwrap()[&id(&w)];
    std::thread::sleep(std::time::Duration::from_millis(5));
    wipe(&a);
    records(&a, &w);
    log(&w, "walk");
    v.push(&a).unwrap();
    let put = v.push(&w).unwrap();
    assert!(!put.is_empty());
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
    put_as(&v, &w, signed.collect::<Result<_, _>>().unwrap());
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
    for f in ["coffee", "tea", "mood"] {
        log(&b, f);
    }
    let ops = b.vault_ops(&BTreeMap::new(), 100).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(5));
    wipe(&a);
    records(&a, &c);
    let head = b.sync_vector().unwrap()[&id(&b)];
    let purged = json!({"purged": {id(&b): [[head + 1, head + 3]]}}).to_string();
    put_as(&v, &b, vec![b.vault_sign_word(&purged).unwrap()]);
    assert_eq!(v.pull(&c).unwrap().opened, 1);
    assert_eq!(c.vault_vector().unwrap().get(&id(&b)), None);
    assert_eq!(v.pull(&c).unwrap().opened, 0, "nothing it waits on moved");
    // The gap filled by a session: the next pull reads the word again.
    c.sync_apply(&ops.join("\n")).unwrap();
    let pulled = v.pull(&c).unwrap();
    assert_eq!(pulled.opened, 1, "{pulled:?}");
    assert_eq!(c.sync_vector().unwrap()[&id(&b)], head + 3, "filled");
    assert_eq!(v.pull(&c).unwrap().opened, 0);
}

/// vremya's case: a word read before its writer's admission is held is
/// believed once a later pull brings the admission.
#[test]
fn a_word_read_before_its_writer_is_admitted_is_believed_once_it_is() {
    let (_dir, store) = store();
    let v = vault(&store);
    let (a, b) = chained();
    let c = db();
    let purged = json!({"purged": {id(&b): [[1, 5]]}}).to_string();
    put_as(&v, &b, vec![b.vault_sign_word(&purged).unwrap()]);
    let pulled = v.pull(&c).unwrap();
    assert!(
        pulled.applied.dropped[0].contains("no live full member"),
        "{pulled:?}"
    );
    assert_eq!(c.vault_vector().unwrap().get(&id(&b)), None);
    // The chain, with b's admission and a wipe order, comes in a later bundle.
    wipe(&a);
    v.push(&a).unwrap();
    let pulled = v.pull(&c).unwrap();
    assert!(pulled.applied.dropped.is_empty(), "{pulled:?}");
    assert_eq!(c.vault_vector().unwrap()[&id(&b)], 5);
    // Believed, it is read no more.
    assert_eq!(v.pull(&c).unwrap().opened, 0);
}

#[test]
fn a_bundle_deleted_with_nothing_covering_it_is_pushed_again() {
    let (_dir, store) = store();
    let v = vault(&store);
    let (a, c) = (db(), db());
    log(&a, "coffee");
    let put = v.push(&a).unwrap();
    let before = a.vault_vector().unwrap();
    assert!(!before.is_empty());
    for name in &put {
        store.delete(name).unwrap();
    }
    v.pull(&a).unwrap();
    assert!(a.vault_vector().unwrap().is_empty(), "its covers dropped");
    assert!(!v.push(&a).unwrap().is_empty());
    assert_eq!(a.vault_vector().unwrap(), before);
    v.pull(&c).unwrap();
    assert!(has(&c, "coffee"));
}

#[test]
fn a_bundle_put_under_a_path_sorting_first_is_found_by_the_next_pull() {
    let (_dir, store) = store();
    let v = vault(&store);
    let (mut a, mut b, c) = (db(), db(), db());
    if v.n(&id(&b)) > v.n(&id(&a)) {
        std::mem::swap(&mut a, &mut b);
    }
    log(&a, "coffee");
    v.push(&a).unwrap();
    v.pull(&c).unwrap();
    assert!(has(&c, "coffee"));
    let seen = c.vault_seen().unwrap();
    log(&b, "tea");
    let put = v.push(&b).unwrap();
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

#[test]
fn a_bundle_another_covers_deleted_mid_listing_costs_its_pull_no_cover() {
    let (_dir, store) = store();
    let v = vault(&store);
    let (a, c, d) = (db(), db(), db());
    log(&a, "coffee");
    let first = v.push(&a).unwrap();
    // A second bundle of the same ops, as compaction's snapshot would be.
    a.vault_forget(&first).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(2));
    let second = v.push(&a).unwrap();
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
    let (a, c) = (db(), db());
    log(&a, "coffee");
    let first = v.push(&a).unwrap();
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
    let (a, c) = (db(), db());
    for f in ["a", "b", "c", "d", "e", "f"] {
        log(&a, f);
    }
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
        let put = v.push(&a).unwrap();
        assert!(put.len() > 1, "{put:?}");
        for name in &put {
            let o = v.open(name, &store.get(name).unwrap()).unwrap();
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
    let (a, c) = (db(), db());
    log(&a, "coffee");
    let first = vault(&store).push(&a).unwrap();
    log(&a, "tea");
    vault(&store).push(&a).unwrap();
    let size = store.get(&first[0]).unwrap().len();

    let smallest = all(&store)
        .iter()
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

    let d = db();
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
