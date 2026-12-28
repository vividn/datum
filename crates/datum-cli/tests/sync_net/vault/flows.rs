//! What a device, an agent and a store do when the vault's holders change:
//! the table in docs/sync-vault.md §3.5, a test a row, each on every store it
//! applies to. An expel makes no call to a store and asks no Allow; a
//! disconnect for every device alone ends the grant.

use datum_sync::vault::{dropbox, onedrive, s3, VaultError, VaultStore};

use super::*;

/// The store's fake a flow runs on.
enum On {
    Dropbox(Fake),
    OneDrive(graph::Fake),
    S3(s3::fake::Server),
}

/// `$flow` on each of `$store`, as `$flow::on_dropbox` and so on.
macro_rules! on {
    ($flow:ident: $($name:ident $store:expr),+) => {
        mod $flow {
            use super::*;
            $(#[test] fn $name() { super::$flow(&$store); })+
        }
    };
}

fn on_onedrive() -> On {
    On::OneDrive(graph::Fake::start())
}

fn dropbox_fake() -> On {
    On::Dropbox(Fake::start())
}

fn s3_fake() -> On {
    let f = s3::fake::Server::start();
    f.versioned();
    On::S3(f)
}

impl On {
    /// `c`, reaching this store, a peer that is down given up after 1 s.
    fn reach(&self, c: &mut Copy) {
        let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
        match self {
            On::Dropbox(f) => {
                let url = leak(f.hosts().api);
                c.env.push(("DATUM_DROPBOX_API", url));
                c.env.push(("DATUM_DROPBOX_CONTENT", url));
            }
            On::OneDrive(f) => {
                c.env.push(("DATUM_ONEDRIVE_LOGIN", leak(f.login())));
                c.env.push(("DATUM_ONEDRIVE_GRAPH", leak(f.graph())));
                c.env.push(("DATUM_ONEDRIVE_CLIENT_ID", graph::APP));
            }
            On::S3(_) => {}
        }
        c.env.push(("DATUM_SYNC_DIAL_TIMEOUT_S", "1"));
    }

    /// The person connects `c`: the one Allow, or its S3 key.
    fn connect(&self, c: &Copy) {
        match self {
            On::Dropbox(f) => allows(c, f),
            On::OneDrive(_) => drop(c.ok(&["sync", "vault", "connect", "onedrive"])),
            On::S3(f) => {
                let key = f.grant("").to_json().to_string();
                let out = c.run_in(&["sync", "vault", "keep"], &key);
                assert!(out.status.success());
            }
        }
    }

    /// The person was asked `n` times in all, and no grant was ended.
    fn asked(&self, n: usize) {
        match self {
            On::Dropbox(f) => assert_eq!((f.allows(), f.alive()), (n, n)),
            On::OneDrive(f) => assert_eq!(f.sign_ins(), n),
            On::S3(_) => {}
        }
    }

    /// What the person does at the provider's own page once datum says so.
    fn removes_datum(&self) {
        match self {
            On::Dropbox(f) => f.disconnect(),
            On::OneDrive(f) => f.disconnect(),
            On::S3(_) => unreachable!(),
        }
    }

    /// The store in the hands of whoever holds `c`'s device.
    fn hand(&self, c: &Copy) -> Box<dyn VaultStore> {
        let g = grant(c);
        match self {
            On::Dropbox(f) => {
                let g = dropbox::Grant::from_json(&g).unwrap();
                Box::new(dropbox::DropboxStore::new(g, f.hosts()))
            }
            On::OneDrive(f) => {
                let hosts = onedrive::Hosts {
                    login: f.login(),
                    graph: f.graph(),
                };
                let g = onedrive::Grant::from_json(&g).unwrap();
                Box::new(onedrive::OneDriveStore::new(g, hosts))
            }
            On::S3(_) => Box::new(s3::S3Store::new(s3::Grant::from_json(&g).unwrap())),
        }
    }
}

/// The grant `c` keeps.
fn grant(c: &Copy) -> serde_json::Value {
    serde_json::from_str(&c.ok(&["sync", "vault", "grant"])).unwrap()
}

/// Whether `a` and `b` use one grant.
fn share(a: &Copy, b: &Copy) -> bool {
    grant(a)["grant"].is_string() && grant(a)["grant"] == grant(b)["grant"]
}

/// Every name the store holds.
fn names(store: &dyn VaultStore) -> Vec<String> {
    let (mut all, mut cursor) = (Vec::new(), None);
    loop {
        let (page, next) = store.list(cursor.as_deref()).unwrap();
        all.extend(page);
        if next.is_none() {
            return all;
        }
        cursor = next;
    }
}

fn empties(store: &dyn VaultStore) {
    for n in names(store) {
        store.delete(&n).unwrap();
    }
}

/// A person's devices and agents, all through one vault: members `a` and
/// `b`, `x`, the device they will lose, and `w`, an agent's sandbox.
struct Person {
    a: Copy,
    b: Copy,
    x: Copy,
    w: Copy,
    /// `w`'s code.
    code: String,
}

/// Connected on `a` alone, but for S3, whose key each device is given. `a`
/// logged coffee, `b` tea and `w` rain, and the vault holds them.
fn person(on: &On) -> Person {
    let (mut a, mut b) = paired();
    let mut x = Copy::new();
    let (mut inviting, ticket) = a.invite(&[]);
    x.ok(&["sync", "chain", "join", &ticket]);
    assert!(inviting.finish().0);
    for c in [&mut a, &mut b, &mut x] {
        on.reach(c);
    }
    on.connect(&a);
    for c in [&b, &x] {
        meet(&a, c);
        if let On::S3(_) = on {
            on.connect(c);
        }
    }
    let code = {
        // The code names where `a` answers.
        let _a_runs = a.serve(&["sync", "run"]);
        code_of(&a, &["--write", "--label", "bot"])
    };
    a.ok(&["occur", "coffee", "-y"]);
    exchanges(&a);
    let w = restores(on, &code);
    reaches(&b, &a, "tea");
    reaches(&w, &a, "rain");
    Person { a, b, x, w, code }
}

/// A fresh sandbox restored from `code`, through the vault alone.
fn restores(on: &On, code: &str) -> Copy {
    let mut w = Copy::new();
    on.reach(&mut w);
    w.ok(&["sync", "restore", code]);
    w
}

/// `a` expels `who`, and the vault says so.
fn expels(a: &Copy, who: &str) {
    a.ok(&["sync", "chain", "expel", who, "--yes"]);
    vault_sync(a);
}

/// Each of `copies` writes, by the vault alone, what the next reads.
fn go_on(copies: &[&Copy], tag: &str) {
    for (i, c) in copies.iter().enumerate() {
        reaches(c, copies[(i + 1) % copies.len()], &format!("{tag}{i}"));
    }
}

/// A device, and an agent's code in a fresh sandbox, join connected, with
/// no step of their own: one Allow in all.
fn joins(on: &On) {
    let p = person(on);
    assert!(p.w.has("coffee") && p.b.has("tea"));
    for c in [&p.b, &p.x, &p.w] {
        assert!(matches!(on, On::S3(_)) || share(&p.a, c));
    }
    go_on(&[&p.a, &p.b, &p.x, &p.w], "on");
    on.asked(1);
}
on!(joins: dropbox dropbox_fake(), onedrive on_onedrive(), s3 s3_fake());

/// An expelled device reads nothing pushed after, though its grant still
/// opens the folder, and everyone else syncs on: no Allow, no call.
fn expelled(on: &On) {
    let p = person(on);
    expels(&p.a, &p.x.id());
    go_on(&[&p.a, &p.b, &p.w], "after");
    vault_sync(&p.x);
    assert!(!names(&*on.hand(&p.x)).is_empty(), "its grant works on");
    for i in 0..3 {
        assert!(!p.x.has(&format!("after{i}")), "it read after{i}");
    }
    on.asked(1);
}
on!(expelled: dropbox dropbox_fake(), onedrive on_onedrive(), s3 s3_fake());

/// The expelled device empties the folder: the holders push all of it
/// again, and a fresh sandbox restores everything from an older code.
fn expelled_deletes(on: &On) {
    let p = person(on);
    vault_sync(&p.b);
    expels(&p.a, &p.x.id());
    empties(&*on.hand(&p.x));
    // `b` has not heard of the expel, which went with the rest: `a` first.
    exchanges(&p.a);
    vault_sync(&p.b);
    let fresh = restores(on, &p.code);
    for field in ["coffee", "tea", "rain"] {
        assert!(fresh.has(field), "{field} is lost");
    }
    go_on(&[&p.a, &p.b, &p.w, &fresh], "after");
    on.asked(1);
}
on!(expelled_deletes: dropbox dropbox_fake(), onedrive on_onedrive(), s3 s3_fake());

/// The expelled device goes on writing, overwrites every bundle and fills
/// the folder: nothing of it is taken, and no copy fails. What it overwrote
/// comes back once the folder is emptied (§3.5).
fn expelled_overwrites(on: &On) {
    let p = person(on);
    vault_sync(&p.b);
    expels(&p.a, &p.x.id());
    p.x.ok(&["occur", "spam", "-y"]);
    vault_sync(&p.x);
    let store = on.hand(&p.x);
    let held = names(&*store);
    let (junk, folder) = (b"{}\njunk", held[0].rsplit_once('/').unwrap().0);
    for n in held.iter().filter(|n| n.ends_with(".dmb")) {
        store.delete(n).unwrap();
        store.put_new(n, junk).unwrap();
    }
    for i in 0..20 {
        store.put_new(&format!("{folder}/{i}.dmb"), junk).unwrap();
        store.put_new(&format!("junk/{i}.json"), junk).unwrap();
    }
    for c in [&p.a, &p.b, &p.w] {
        let said = vault_sync(c);
        assert!(!said.contains("failed"), "{said}");
        assert!(!c.has("spam"), "the expelled device's entry was taken");
    }
    empties(&*on.hand(&p.a));
    exchanges(&p.a);
    go_on(&[&p.a, &p.b, &p.w], "after");
    let fresh = restores(on, &p.code);
    for field in ["coffee", "tea", "rain", "after0", "after1", "after2"] {
        assert!(fresh.has(field), "{field} is lost");
    }
    on.asked(1);
}
on!(expelled_overwrites: dropbox dropbox_fake(), onedrive on_onedrive(), s3 s3_fake());

/// An agent expelled, a code run out, a device that leaves and one wiped
/// cost no Allow and no call, and the rest sync on.
fn others_go(on: &On) {
    let p = person(on);
    code_of(&p.a, &["--write", "--label", "brief", "--expires", "1s"]);
    code_of(&p.a, &["--write", "--label", "gone"]);
    std::thread::sleep(std::time::Duration::from_secs(2));
    vault_sync(&p.a);
    let revoked =
        "SELECT COUNT(*) FROM ops WHERE json_extract(body, '$.effect.type') = 'revoke_standing'";
    assert_eq!(p.a.query(revoked), "1", "the code that ran out");
    expels(&p.a, "gone");
    p.x.ok(&["sync", "chain", "leave", "--force"]);
    go_on(&[&p.a, &p.b, &p.w], "left");
    let b = p.b.id();
    let said = p.a.ok(&[
        "sync",
        "chain",
        "expel",
        &b,
        "--wipe",
        "--yes",
        "--keep-vault",
    ]);
    assert!(!said.contains("The vault stays connected"), "{said}");
    vault_sync(&p.a);
    go_on(&[&p.a, &p.w], "wiped");
    on.asked(1);
}
on!(others_go: dropbox dropbox_fake(), onedrive on_onedrive(), s3 s3_fake());

/// `c`'s grant has ended: it says so, and what to do, and takes the new one
/// from one session with `a`.
fn says_why_then_returns(a: &Copy, c: &Copy) {
    let said = vault_sync(c);
    assert!(said.contains("the vault's grant has ended"), "{said}");
    assert!(said.contains("open while this copy syncs once"), "{said}");
    meet(a, c);
    assert!(share(a, c));
}

/// A stolen device: expelled, and the vault disconnected with it, which ends
/// its token; then one connect on one device, and one session with a device
/// that has the new grant brings each other back. Never the stolen one.
fn stolen(on: &On) {
    let p = person(on);
    let x = p.x.id();
    let said =
        p.a.ok(&["sync", "chain", "expel", &x, "--disconnect-vault"]);
    disconnected(on, &p.a, &said);
    let lost = on.hand(&p.x).list(None);
    assert!(matches!(lost, Err(VaultError::Revoked)), "{lost:?}");
    back_by_p2p(on, &p.a, &[&p.b, &p.w]);
    p.a.ok(&["occur", "snow", "-y"]);
    exchanges(&p.a);
    vault_sync(&p.x);
    assert!(!share(&p.a, &p.x) && !p.x.has("snow"), "nothing for it");
}
on!(stolen: dropbox dropbox_fake(), onedrive on_onedrive());

/// An agent's code that leaked: expelled, then the vault disconnected.
fn leaked(on: &On) {
    let p = person(on);
    let said = p.a.ok(&["sync", "chain", "expel", "bot", "--yes"]);
    assert!(said.contains("disconnect --everywhere"), "{said}");
    on.asked(1);
    let said = p.a.ok(&["sync", "vault", "disconnect", "--everywhere"]);
    disconnected(on, &p.a, &said);
    let lost = on.hand(&p.w).list(None);
    assert!(matches!(lost, Err(VaultError::Revoked)), "{lost:?}");
    back_by_p2p(on, &p.a, &[&p.b, &p.x]);
}
on!(leaked: dropbox dropbox_fake(), onedrive on_onedrive());

/// `said`, a disconnect's for every device on `a`: every token ended at
/// Dropbox, or the page the person ends them on.
fn disconnected(on: &On, a: &Copy, said: &str) {
    match on {
        On::Dropbox(f) => assert_eq!(f.alive(), 0, "{said}"),
        _ => {
            assert!(said.contains("account.live.com/consent/Manage"), "{said}");
            on.removes_datum();
        }
    }
    assert!(grant(a).is_null());
}

/// `a` connects once; each of `rest` comes back from one session with the
/// one before it, and they sync on.
fn back_by_p2p(on: &On, a: &Copy, rest: &[&Copy]) {
    on.connect(a);
    a.ok(&["occur", "walk", "-y"]);
    exchanges(a);
    let mut from = a;
    for c in rest {
        says_why_then_returns(from, c);
        from = c;
    }
    assert!(from.has("walk"));
    go_on(&[&[a], rest].concat(), "after");
}

/// The bundle that carries the expel, and its new keys: what the expelled
/// deletes or changes to hide it. Its store, and their names.
fn of_the_expel(on: &On, p: &Person) -> (Box<dyn VaultStore>, Vec<String>) {
    for c in [&p.b, &p.w, &p.x] {
        vault_sync(c);
    }
    let store = on.hand(&p.x);
    let before = names(&*store);
    expels(&p.a, &p.x.id());
    let mut new = names(&*store);
    new.retain(|n| !before.contains(n));
    assert!(new.iter().any(|n| n.contains("/keys/")), "{new:?}");
    (store, new)
}

/// `c`, which has not heard of an expel hidden from it, writes nothing to
/// the vault and says why.
fn refuses_to_write(c: &Copy, field: &str) {
    c.ok(&["occur", field, "-y"]);
    let said = vault_sync(c);
    assert!(said.contains("0 bundle(s) put"), "{said}");
    assert!(
        said.contains("its folder names and this copy has not"),
        "{said}"
    );
}

/// The expelled hides its expel by deleting it: who has not heard writes
/// nothing, until the expeller's next exchange puts it back.
fn expel_hidden(on: &On) {
    let p = person(on);
    let (store, new) = of_the_expel(on, &p);
    new.iter().for_each(|n| store.delete(n).unwrap());
    refuses_to_write(&p.b, "walk");
    refuses_to_write(&p.w, "wind");
    exchanges(&p.a);
    go_on(&[&p.b, &p.w, &p.a], "after");
    assert!(p.a.has("walk") && p.a.has("wind"), "nothing was lost");
    vault_sync(&p.x);
    assert!(!p.x.has("walk") && !p.x.has("after0"));
    on.asked(1);
}
on!(expel_hidden: dropbox dropbox_fake(), s3 s3_fake());

/// It overwrites them instead: the same, until a session brings the expel.
fn expel_overwritten(on: &On) {
    let p = person(on);
    let (store, new) = of_the_expel(on, &p);
    for n in &new {
        store.delete(n).unwrap();
        store.put_new(n, b"{}\njunk").unwrap();
    }
    refuses_to_write(&p.b, "walk");
    meet(&p.a, &p.b);
    reaches(&p.b, &p.a, "after");
    assert!(p.a.has("walk"));
    vault_sync(&p.x);
    assert!(!p.x.has("walk") && !p.x.has("after"));
    on.asked(1);
}
on!(expel_overwritten: dropbox dropbox_fake(), onedrive on_onedrive(), s3 s3_fake());

/// A name planted and deleted, which no record ever answers for, stops every
/// write; disconnecting the vault and connecting it once ends that too.
#[test]
fn a_planted_name_is_cleared_by_a_connect() {
    let on = dropbox_fake();
    let p = person(&on);
    plants(&*on.hand(&p.x), 1);
    refuses_to_write(&p.a, "tea");
    refuses_to_write(&p.b, "walk");
    p.a.ok(&["sync", "vault", "disconnect", "--everywhere"]);
    back_by_p2p(&on, &p.a, &[&p.b, &p.w]);
}

/// A connect clears its own vault alone: what is hidden in the chain's other
/// one, whose key it does not end, still stops the writes there.
#[test]
fn a_connect_clears_no_other_vault() {
    let on = s3_fake();
    let mut p = person(&on);
    plants(&*on.hand(&p.x), 1);
    refuses_to_write(&p.a, "tea");
    let other = dropbox_fake();
    other.reach(&mut p.a);
    other.connect(&p.a);
    let said = vault_sync(&p.a);
    assert!(
        said.contains("its folder names and this copy has not"),
        "{said}"
    );
}

/// `n` names planted under `keys/` and deleted.
fn plants(store: &dyn VaultStore, n: usize) {
    let held = names(store);
    let key = held.iter().find(|n| n.contains("/keys/")).unwrap();
    let folder = key.rsplit_once('/').unwrap().0;
    for i in 0..n {
        let planted = format!("{folder}/{i:064x}.json");
        store.put_new(&planted, b"{}").unwrap();
        store.delete(&planted).unwrap();
    }
}

/// More of them than a grant names: a connect clears none and says so, until
/// the person empties the folder at the provider.
#[test]
fn many_planted_names_are_cleared_at_the_provider() {
    let on = dropbox_fake();
    let On::Dropbox(f) = &on else { unreachable!() };
    let p = person(&on);
    plants(&*on.hand(&p.x), 51);
    refuses_to_write(&p.a, "tea");
    refuses_to_write(&p.b, "walk");
    p.a.ok(&["sync", "vault", "disconnect", "--everywhere"]);
    on.connect(&p.a);
    let said = vault_sync(&p.a);
    assert!(said.contains("0 bundle(s) put"), "{said}");
    assert!(said.contains("empty its keys folder"), "{said}");
    p.a.ok(&["sync", "vault", "disconnect", "--everywhere"]);
    f.forget_deleted();
    back_by_p2p(&on, &p.a, &[&p.b, &p.w]);
}

/// A writer lowered to reader: its token writes on, which the role change
/// says, until the vault is disconnected; the next grant is not its to have.
#[test]
fn a_lowered_writer_keeps_its_token_until_a_disconnect() {
    let on = dropbox_fake();
    let p = person(&on);
    let said = p.a.ok(&["sync", "chain", "role", &p.x.id(), "reader"]);
    assert!(said.contains("disconnect --everywhere"), "{said}");
    exchanges(&p.a);
    vault_sync(&p.x);
    on.hand(&p.x).put_new("c/planted", b"x").unwrap();
    p.a.ok(&["sync", "vault", "disconnect", "--everywhere"]);
    let lost = on.hand(&p.x).list(None);
    assert!(matches!(lost, Err(VaultError::Revoked)), "{lost:?}");
    back_by_p2p(&on, &p.a, &[&p.b, &p.w]);
    meet(&p.a, &p.x);
    assert!(!share(&p.a, &p.x), "the write grant is not a reader's");
}

/// The expelled made a grant its expeller never saw, and hands it to a
/// member that has not heard: that one keeps it until it hears, then no copy
/// has it, and the grant of a member goes on.
fn late_grant(on: &On) {
    let p = person(on);
    on.removes_datum();
    on.connect(&p.x);
    p.a.ok(&["sync", "chain", "expel", &p.x.id(), "--unjoin", "--yes"]);
    meet(&p.x, &p.b);
    assert!(share(&p.x, &p.b), "not heard yet");
    meet(&p.a, &p.b);
    meet(&p.b, &p.a);
    for c in [&p.a, &p.b] {
        vault_sync(c);
        assert!(!share(&p.x, c));
    }
    on.connect(&p.a);
    meet(&p.a, &p.b);
    assert!(share(&p.a, &p.b));
    go_on(&[&p.a, &p.b], "after");
}
on!(late_grant: dropbox dropbox_fake(), onedrive on_onedrive());

/// The provider ended the grant, as when the person removes datum from their
/// account for a stolen device: each copy says why it waits, one connect on
/// one device makes a new grant, and one session with a device that has it
/// brings each other back, an agent long offline too. Never the expelled.
fn provider_ends(on: &On) {
    let p = person(on);
    expels(&p.a, &p.x.id());
    on.removes_datum();
    let said = vault_sync(&p.a);
    assert!(said.contains("the vault's grant has ended"), "{said}");
    back_by_p2p(on, &p.a, &[&p.b, &p.w]);
    vault_sync(&p.x);
    let lost = on.hand(&p.x).list(None);
    assert!(matches!(lost, Err(VaultError::Revoked)), "{lost:?}");
}
on!(provider_ends: dropbox dropbox_fake(), onedrive on_onedrive());

/// Readers hold a read-only grant of their own, one Allow for all of
/// them: expelling one asks nothing and ends nothing, and a connect after a
/// disconnect gives the ones left a new one, read-only again.
#[test]
fn readers_stay_read_only() {
    let fake = Fake::start();
    let (a, _b) = one_allow(&fake);
    let agent = ["sync", "chain", "agent", "--level", "full"];
    let eye = [&agent[..], &["--label", "eye"]].concat();
    let (code, scope) = {
        // The code names where `a` answers.
        let _a_runs = a.serve(&["sync", "run"]);
        allowed(&a, &fake, &eye)
    };
    assert!(!scope.contains("write"), "{scope}");
    code_of(&a, &["--label", "gone"]);
    exchanges(&a);
    let w = restored_alone(&fake, &code);
    expels(&a, "gone");
    assert_eq!((fake.allows(), fake.alive()), (2, 2));
    let reads_only = |field: &str| {
        a.ok(&["occur", field, "-y"]);
        exchanges(&a);
        let said = vault_sync(&w);
        assert!(w.has(field), "{said}");
        let g = dropbox::Grant::from_json(&grant(&w)).unwrap();
        let store = dropbox::DropboxStore::new(g, fake.hosts());
        assert!(store.list(None).is_ok());
        assert!(store.put_new(field, b"x").is_err(), "it wrote");
    };
    reads_only("tea");
    // A member's own copy on the install the reader's code was restored on
    // has the member's grant, not the agent's.
    let (mut inviting, ticket) = a.invite(&[]);
    w.ok(&["--db", "mine", "sync", "chain", "join", &ticket]);
    assert!(inviting.finish().0);
    exchanges(&a);
    {
        let _a_runs = a.serve(&["sync", "run"]);
        let given = || {
            w.run(&["--db", "mine", "sync"]);
            let g = w.ok(&["--db", "mine", "sync", "vault", "grant"]);
            let g: serde_json::Value = serde_json::from_str(&g).unwrap();
            g["grant"] == grant(&a)["grant"]
        };
        eventually("the member's grant", given);
    }
    a.ok(&["sync", "vault", "disconnect", "--everywhere"]);
    assert_eq!(fake.alive(), 0, "both ended");
    let scopes = clicks(
        &a,
        &fake,
        &[
            "sync",
            "vault",
            "connect",
            "dropbox",
            "--app-key",
            "fake-app",
        ],
    )
    .1;
    let scopes: Vec<&str> = scopes.lines().collect();
    assert_eq!(scopes.len(), 2, "{scopes:?}");
    assert!(scopes[0].contains("write") && !scopes[1].contains("write"));
    meet(&a, &w);
    reads_only("walk");
    assert_eq!((fake.allows(), fake.alive()), (4, 2));
}

/// A device expelled while other holders exchange.
fn expel_during_an_exchange(on: &On) {
    let p = person(on);
    p.b.ok(&["occur", "walk", "-y"]);
    p.w.ok(&["occur", "wind", "-y"]);
    let x = p.x.id();
    std::thread::scope(|s| {
        s.spawn(|| vault_sync(&p.b));
        s.spawn(|| vault_sync(&p.w));
        expels(&p.a, &x);
    });
    go_on(&[&p.a, &p.b, &p.w], "after");
    vault_sync(&p.a);
    assert!(p.a.has("walk") && p.a.has("wind"), "nothing was lost");
    vault_sync(&p.x);
    assert!(!p.x.has("after0"));
    on.asked(1);
}
on!(expel_during_an_exchange: dropbox dropbox_fake(), onedrive on_onedrive(), s3 s3_fake());

/// Two members, neither having heard the other, expel a holder each.
fn two_expel_at_once(on: &On) {
    let p = person(on);
    code_of(&p.a, &["--write", "--label", "gone"]);
    exchanges(&p.a);
    vault_sync(&p.b);
    p.a.ok(&["sync", "chain", "expel", &p.x.id(), "--yes"]);
    p.b.ok(&["sync", "chain", "expel", "gone", "--yes"]);
    for c in [&p.a, &p.b, &p.a] {
        vault_sync(c);
    }
    go_on(&[&p.a, &p.b, &p.w], "after");
    vault_sync(&p.x);
    assert!(!p.x.has("after0") && !p.x.has("after1"));
    on.asked(1);
}
on!(two_expel_at_once: dropbox dropbox_fake(), onedrive on_onedrive(), s3 s3_fake());

/// An S3 key ends at its provider alone, and datum says which.
#[test]
fn s3_says_to_delete_the_key() {
    let p = person(&s3_fake());
    let expel = p.a.ok(&["sync", "chain", "expel", &p.x.id(), "--yes"]);
    let end = p.a.ok(&["sync", "vault", "disconnect", "--everywhere"]);
    for said in [expel, end] {
        assert!(
            said.contains("ends at its provider alone: delete"),
            "{said}"
        );
    }
}

/// A device of @bob's in `a`'s chain, by an invite for them that asks one Allow
/// (on S3, a key that only reads) where `asks`, else nothing.
fn bobs(on: &On, a: &Copy, asks: bool) -> Copy {
    let mut bob = Copy::new();
    on.reach(&mut bob);
    let mut inviting = a.serve(&["sync", "chain", "invite", "--for", "@bob"]);
    let mut typed = inviting.child.stdin.take().unwrap();
    match on {
        On::Dropbox(f) if asks => {
            let (code, scope) = clicked(f, &inviting.lines_until("/oauth2/authorize?"));
            assert!(!scope.contains("write"), "{scope}");
            writeln!(typed, "{code}").unwrap();
        }
        On::S3(f) if asks => writeln!(typed, "{}", f.read_key().join("\n")).unwrap(),
        _ => {}
    }
    drop(typed);
    if matches!(on, On::S3(_)) && asks {
        let said = inviting.lines_until("datum can't check the key's policy");
        assert!(
            said.contains("did not try the vault's `keys/` folder"),
            "{said}"
        );
    }
    let line = inviting.lines_until("datum sync chain join ");
    let ticket = line.trim().rsplit(' ').next().unwrap().trim_matches('\'');
    bob.ok(&["sync", "chain", "join", ticket]);
    assert!(inviting.finish().0);
    exchanges(a);
    meet(a, &bob);
    bob
}

/// Another person's devices read through a grant of their own, one Allow for
/// them all; unshared, it ends alone, and none of yours connects again.
fn another_person(on: &On) {
    let p = person(on);
    let (phone, laptop) = (bobs(on, &p.a, true), bobs(on, &p.a, false));
    on.asked(2);
    let theirs = |c: &Copy| match on {
        On::S3(f) => grant(c)["access_key_id"] == f.read_key()[0],
        _ => share(c, &phone) && !share(c, &p.a),
    };
    assert!(theirs(&phone) && theirs(&laptop));
    assert!([&p.a, &p.b, &p.x, &p.w].iter().all(|c| !theirs(c)));
    let reads = |c: &Copy, field: &str| {
        p.a.ok(&["occur", field, "-y"]);
        exchanges(&p.a);
        vault_sync(c);
        c.has(field)
    };
    assert!(reads(&phone, "snow") && reads(&laptop, "hail"));
    let writes = on.hand(&phone).put_new("c/planted", b"x").is_ok();
    assert_eq!(writes, matches!(on, On::OneDrive(_)));

    let expel = |c: &Copy| p.a.ok(&["sync", "chain", "expel", &c.id()]);
    expel(&phone);
    assert!(reads(&laptop, "sun") && !reads(&phone, "fog"));
    let said = expel(&laptop);
    match on {
        On::Dropbox(f) => assert_eq!((f.allows(), f.alive()), (2, 1), "{said}"),
        On::S3(f) => {
            let key = format!(
                "{}, works until you delete it at the provider",
                f.read_key()[0]
            );
            assert!(said.contains(&key), "{said}");
            assert!(!said.contains("AKIDFAKE"), "{said}");
            f.end_read_key();
        }
        On::OneDrive(_) => assert!(said.contains("disconnect --everywhere"), "{said}"),
    }
    let ended = on.hand(&laptop).list(None).is_err();
    assert_eq!(ended, !matches!(on, On::OneDrive(_)));
    assert!(!reads(&laptop, "wind"));
    go_on(&[&p.a, &p.b, &p.x, &p.w], "after");
}
on!(another_person: dropbox dropbox_fake(), onedrive on_onedrive(), s3 s3_fake());

/// An S3 key said to be read-only is tried where the vault writes: one that
/// puts, or deletes, in any one folder there is sealed to no one. A marker a
/// crash left stops no copy, and is gone after.
#[test]
fn a_key_that_writes_is_not_shared() {
    let on = s3_fake();
    let On::S3(f) = &on else { unreachable!() };
    let p = person(&on);
    // A bundle of `a`'s own, whose key it is that puts each marker.
    let before = f.keys();
    p.a.ok(&["occur", "own", "-y"]);
    exchanges(&p.a);
    let new = |k: &String| k.ends_with(".dmb") && !before.contains(k);
    let bundle = f.keys().into_iter().find(new).unwrap();
    let parts: Vec<&str> = bundle.split('/').collect();
    let (chain, audience) = (parts[0], parts[1]);
    let scopes = [
        String::new(),
        "doors/".into(),
        format!("{chain}/snap/"),
        format!("{chain}/{audience}/"),
    ];
    for left in [
        &scopes[0],
        &scopes[1],
        &scopes[2],
        &format!("{}/", parts[..3].join("/")),
    ] {
        f.hold_raw(&format!("{left}read-only-check"), b"datum");
    }
    let everyone = [&p.a, &p.b, &p.x, &p.w];
    go_on(&everyone, "left");

    let sealed =
        "SELECT COUNT(*) FROM ops WHERE json_extract(body, '$.effect.type') = 'vault_grant'";
    let refused = |id: &str, why: &str| {
        let typed = format!("{id}\n{}\n", f.read_key()[1]);
        let said =
            p.a.fails(&["sync", "chain", "invite", "--for", "bob"], &typed);
        assert!(said.contains(why), "{id}: {said}");
        assert_eq!(p.a.query(sealed), "0", "{id}");
    };
    for scope in &scopes {
        f.writing_under(scope);
        for id in f.writing_keys() {
            refused(id, "can write");
        }
    }
    let own = f.grant("").to_json();
    refused(
        own["access_key_id"].as_str().unwrap(),
        "this device's own key",
    );

    bobs(&on, &p.a, true);
    assert!(f.keys().iter().all(|k| !k.contains("read-only-check")));
    go_on(&everyone, "after");
}

/// OneDrive ends no one grant alone: unshared and disconnected with it, their
/// token is dead, and one connect on one device brings yours back.
#[test]
fn another_person_on_onedrive_is_cut_by_a_disconnect() {
    let on = on_onedrive();
    let p = person(&on);
    let bob = bobs(&on, &p.a, true);
    let said =
        p.a.ok(&["sync", "chain", "expel", &bob.id(), "--disconnect-vault"]);
    disconnected(&on, &p.a, &said);
    assert!(on.hand(&bob).list(None).is_err());
    back_by_p2p(&on, &p.a, &[&p.b, &p.x, &p.w]);
}

/// Shared again after an unshare, a person is Allowed anew; and their grant is
/// ended by name with their devices still in the chain.
#[test]
fn a_person_shared_again_has_a_new_grant() {
    let on = dropbox_fake();
    let On::Dropbox(f) = &on else { unreachable!() };
    let p = person(&on);
    let bob = bobs(&on, &p.a, true);
    p.a.ok(&["sync", "chain", "expel", &bob.id()]);
    let bob = bobs(&on, &p.a, true);
    assert_eq!((f.allows(), f.alive()), (3, 2));
    assert!(on.hand(&bob).list(None).is_ok());
    p.a.ok(&["sync", "vault", "disconnect", "@bob"]);
    assert!(on.hand(&bob).list(None).is_err());
    go_on(&[&p.a, &p.b, &p.x, &p.w], "after");
}

/// Their device raised to writer takes the shared grant through the vault, by
/// their own, which goes on until it is expelled: then theirs ends, and datum
/// says to disconnect for the one it shared.
#[test]
fn a_person_raised_to_writer_keeps_their_grant_until_expelled() {
    let on = dropbox_fake();
    let On::Dropbox(f) = &on else { unreachable!() };
    let p = person(&on);
    let bob = bobs(&on, &p.a, true);
    let theirs = on.hand(&bob);
    let said = p.a.ok(&["sync", "chain", "role", &bob.id(), "writer"]);
    assert!(said.contains("@bob's own one goes on"), "{said}");
    exchanges(&p.a);
    vault_sync(&bob);
    assert!(share(&p.a, &bob), "the shared grant, with no session");
    reaches(&bob, &p.a, "walk");
    assert!(theirs.list(None).is_ok());
    let said = p.a.ok(&["sync", "chain", "expel", &bob.id()]);
    assert!(said.contains("disconnect --everywhere"), "{said}");
    assert!(matches!(theirs.list(None), Err(VaultError::Revoked)));
    assert_eq!((f.allows(), f.alive()), (2, 1));
    go_on(&[&p.a, &p.b, &p.x, &p.w], "after");
}
