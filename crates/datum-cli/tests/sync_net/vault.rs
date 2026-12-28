//! The sync vault joined to Easy Sync (da-zi3ix, docs/sync-vault.md §1.6):
//! copies that are never online together sync through a directory both
//! keep as their vault, by `sync run` and bare `datum sync` alone.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;

use datum_sync::vault::dropbox::fake::Fake;

use super::*;

/// `copy` keeps `dir` as its vault, under the names key every copy here
/// shares, as the chain will carry it (§3.4).
fn keeps(copy: &Copy, dir: &Path) {
    let grant = serde_json::json!({
        "store": "local", "path": dir, "names_key": "07".repeat(32),
    });
    let out = copy.run_in(&["sync", "vault", "keep"], &grant.to_string());
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// `copy`'s `sync run` until it put a bundle, then stopped.
fn runs_once(copy: &Copy) {
    let _run = copy.serve(&["sync", "run"]);
    pushed(copy);
}

/// Wait for `copy` to have put a bundle.
fn pushed(copy: &Copy) {
    let put = || copy.query("SELECT COUNT(*) FROM vault_seen") != "0";
    eventually("a bundle put", put);
}

/// How many bundles `dir` holds, in every folder.
fn bundles(dir: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .map(|e| match e.path() {
            p if p.is_dir() => bundles(&p),
            p => usize::from(p.extension().is_some_and(|x| x == "dmb")),
        })
        .sum()
}

/// `a` and `b`, paired, each keeping one vault.
fn vaulted() -> (Copy, Copy, TempDir) {
    let (a, b) = paired();
    let dir = tempfile::tempdir().unwrap();
    keeps(&a, dir.path());
    keeps(&b, dir.path());
    (a, b, dir)
}

#[test]
fn copies_never_online_together_sync_through_the_vault_by_sync_run_alone() {
    let (a, b, dir) = vaulted();
    a.ok(&["occur", "coffee", "-y"]);
    b.ok(&["occur", "tea", "-y"]);
    runs_once(&a);
    // `a` is down: what `b` gets now came by the vault.
    let b_runs = b.serve(&["sync", "run"]);
    eventually("b holds a's coffee", || b.has("coffee"));
    // `b` puts its tea in the same exchange, after pulling: wait for it.
    eventually("b's bundle in the vault", || bundles(dir.path()) >= 2);
    drop(b_runs);
    let a_runs = a.serve(&["sync", "run"]);
    eventually("a holds b's tea", || a.has("tea"));
    // The exchange notes itself once its apply has committed: wait for that too.
    let line = || {
        let status = a.ok(&["sync", "status"]);
        let line = status.lines().find(|l| l.starts_with("vault: "));
        line.unwrap_or_else(|| panic!("{status}")).to_string()
    };
    let noted = |l: String| l.contains("last pulled 2") && l.contains("pushed 2");
    eventually("a's status names its exchange", || noted(line()));
    drop(a_runs);
    let json: serde_json::Value =
        serde_json::from_str(&a.ok(&["sync", "status", "--json"])).unwrap();
    assert_eq!(json["vault"]["store"], "local", "{json}");
    assert!(
        json["vault"]["pulled"].is_string() && json["vault"]["pushed"].is_string(),
        "{json}"
    );
}

/// The vault moves ops and changes no fold: the next p2p session between
/// the two verifies as any does.
#[test]
fn a_p2p_session_after_a_vault_exchange_verifies() {
    let (a, b, _dir) = vaulted();
    a.ok(&["occur", "coffee", "-y"]);
    runs_once(&a);
    // `a` is down, so no session syncs, and the vault brings it all: a sync,
    // so `a` offline is no failure (da_4b9wpna5).
    let out = b.run(&["sync"]);
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{said}");
    assert!(said.contains(": offline, "), "{said}");
    assert!(said.contains("the vault: 1 bundle(s) read"), "{said}");
    assert!(b.has("coffee"));
    let _a_runs = a.serve(&["sync", "run"]);
    // A run applying as it starts refuses a session as busy, to be tried again.
    let verified = || String::from_utf8_lossy(&b.run(&["sync"]).stdout).contains("verify ok");
    eventually("a session that verifies", verified);
    assert_eq!(a.hash(), b.hash());
}

/// A vault whose exchange fails syncs nothing: its only peer offline, bare
/// `datum sync` fails as it does with no vault (da_4b9wpna5).
#[test]
fn a_failed_vault_exchange_with_its_only_peer_offline_fails() {
    let (_a, b, dir) = vaulted();
    std::fs::remove_dir_all(dir.path()).unwrap();
    std::fs::write(dir.path(), "not a folder").unwrap();
    let out = b.run(&["sync"]);
    let said = String::from_utf8_lossy(&out.stdout);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "{said}{err}");
    assert!(said.contains(": offline, "), "{said}");
    assert!(said.contains("the vault: failed: "), "{said}{err}");
}

/// An agent writes while no member is online: its bare `datum sync` puts
/// its entry in the vault, and a member's next `sync run` applies it.
#[test]
fn an_agents_write_with_no_member_online_reaches_the_members_next_run() {
    let a = Copy::new();
    a.ok(&["occur", "coffee", "-y"]);
    let (inviting, _) = a.invite(&[]);
    drop(inviting);
    let dir = tempfile::tempdir().unwrap();
    keeps(&a, dir.path());
    let code = a.ok(&[
        "sync", "chain", "agent", "--level", "write", "--fields", "tea", "--label", "bot",
    ]);
    let code = code
        .lines()
        .find(|l| l.starts_with("datum-agent:"))
        .unwrap()
        .to_string();
    {
        let a_runs = a.serve(&["sync", "run"]);
        pushed(&a);
        let mut w = Copy::new();
        w.env.push(("DATUM_SYNC_DIAL_TIMEOUT_S", "2"));
        w.ok(&["sync", "restore", &code]);
        keeps(&w, dir.path());
        drop(a_runs);
        w.ok(&["occur", "tea", "-y"]);
        // No member is online: the sessions fail, and the vault takes it.
        let out = w.run(&["sync"]);
        let said = String::from_utf8_lossy(&out.stdout);
        assert!(
            said.contains("the vault: ") && !said.contains("0 bundle(s) put"),
            "{said}"
        );
        assert!(!a.has("tea"));
    }
    let _a_runs = a.serve(&["sync", "run"]);
    eventually("a holds the agent's tea", || a.has("tea"));
}

/// A device joins the chain's vault by keeping a grant of its own, no names
/// key pasted (da-jwhg0): the chain carries `a`'s. A grant to another
/// directory adds a second vault beside it, replacing nothing (da_o0iyrnwl).
#[test]
fn a_member_joins_the_vault_by_its_own_grant_with_nothing_pasted() {
    let (a, b) = paired();
    let dir = tempfile::tempdir().unwrap();
    let own = |copy: &Copy, path: &Path| {
        let grant = serde_json::json!({"store": "local", "path": path});
        copy.run_in(&["sync", "vault", "keep"], &grant.to_string())
    };
    assert!(own(&a, dir.path()).status.success());
    {
        let _a_runs = a.serve(&["sync", "run"]);
        let verified = || String::from_utf8_lossy(&b.run(&["sync"]).stdout).contains("verify ok");
        eventually("b holds a's chain records", verified);
    }
    let kept = own(&b, dir.path());
    assert!(
        kept.status.success(),
        "{}",
        String::from_utf8_lossy(&kept.stderr)
    );
    let key = |c: &Copy| {
        let g: serde_json::Value =
            serde_json::from_str(&c.ok(&["sync", "vault", "grant"])).unwrap();
        g["names_key"].as_str().unwrap().to_string()
    };
    assert_eq!(key(&a), key(&b));
    let before = bundles(dir.path());
    a.ok(&["occur", "coffee", "-y"]);
    {
        let _a_runs = a.serve(&["sync", "run"]);
        eventually("a's coffee in the vault", || bundles(dir.path()) > before);
    }
    // `a` is down: b's coffee comes by the vault.
    let out = b.run(&["sync"]);
    assert!(b.has("coffee"), "{}", String::from_utf8_lossy(&out.stdout));
    let elsewhere = tempfile::tempdir().unwrap();
    let added = own(&b, elsewhere.path());
    assert!(added.status.success());
    let status = b.ok(&["sync", "vault"]);
    for path in [dir.path(), elsewhere.path()] {
        assert!(status.contains(path.to_str().unwrap()), "{status}");
    }
    assert_eq!(key(&b), key(&a), "the first grant is still the first");
}

/// Two vaults (da_o0iyrnwl): a member's exchange pushes to both, and a
/// fresh copy holding a grant to each restores from the second while the
/// first is unreachable, then writes through it; the member reads it there.
#[test]
fn a_fresh_copy_restores_from_the_second_vault_when_the_first_is_unreachable() {
    let a = Copy::new();
    a.ok(&["occur", "tea", "-y", "-t", "8:00"]);
    drop(a.invite(&[]).0);
    let (one, two) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    keeps_own(&a, one.path());
    keeps_own(&a, two.path());
    let code = agent_code(&a, "tea");
    exchanges(&a);
    assert!(bundles(one.path()) > 0 && bundles(two.path()) > 0);
    // `a` is down from here on, and the first vault unreachable.
    let mut w = Copy::new();
    w.env.push(("DATUM_SYNC_DIAL_TIMEOUT_S", "1"));
    keeps_own(&w, one.path());
    keeps_own(&w, two.path());
    std::fs::remove_dir_all(one.path()).unwrap();
    std::fs::write(one.path(), "not a folder").unwrap();
    let out = w.ok(&["sync", "restore", &code]);
    assert!(out.contains("lost with this sandbox"), "{out}");
    assert_eq!(count(&w, "tea"), "1", "{out}");
    w.ok(&["occur", "tea", "-y", "-t", "9:00"]);
    let said = String::from_utf8_lossy(&w.run(&["sync"]).stdout).into_owned();
    assert!(!said.contains("0 bundle(s) put"), "{said}");
    assert!(
        said.contains("its exchange failed") || said.contains("the vault in "),
        "{said}"
    );
    a.run(&["sync"]);
    assert_eq!(count(&a, "tea"), "2");
}

/// `copy` keeps a grant of its own to `dir`, with no names key: the chain
/// carries it.
fn keeps_own(copy: &Copy, dir: &Path) -> String {
    let grant = serde_json::json!({"store": "local", "path": dir});
    let out = copy.run_in(&["sync", "vault", "keep"], &grant.to_string());
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// `copy`'s whole vault exchange, every audience, by a bare `datum sync`:
/// a `sync run` stopped at its first bundle may not have put the rest.
fn exchanges(copy: &Copy) {
    let said = vault_sync(copy);
    assert!(
        said.contains("the vault: ") && !said.contains("0 bundle(s) put"),
        "{said}"
    );
}

/// An agent's code, made on `a`.
fn agent_code(a: &Copy, fields: &str) -> String {
    let out = a.ok(&[
        "sync", "chain", "agent", "--level", "write", "--fields", fields, "--label", "bot",
    ]);
    let code = out.lines().find(|l| l.starts_with("datum-agent:"));
    code.unwrap().to_string()
}

/// A fresh copy restored from `code` while `a` serves: its one session.
fn restored(a: &Copy, code: &str) -> Copy {
    let a_runs = a.serve(&["sync", "run"]);
    let mut w = Copy::new();
    w.env.push(("DATUM_SYNC_DIAL_TIMEOUT_S", "2"));
    w.ok(&["sync", "restore", code]);
    drop(a_runs);
    w
}

/// The regression (da_3jzb5m1x): an agent restored before the vault was set
/// up, and never in a session since, gets the names key from the door its
/// member left in the folder, so its write reaches the member through the
/// vault with no session between them.
#[test]
fn an_agent_restored_before_the_vault_reaches_it_with_no_member_online() {
    let a = Copy::new();
    a.ok(&["occur", "coffee", "-y"]);
    drop(a.invite(&[]).0);
    let w = restored(&a, &agent_code(&a, "tea"));
    let dir = tempfile::tempdir().unwrap();
    keeps_own(&a, dir.path());
    exchanges(&a);
    // `a` is down from here on.
    keeps_own(&w, dir.path());
    w.ok(&["occur", "tea", "-y"]);
    let out = w.run(&["sync"]);
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        said.contains("the vault: ") && !said.contains("0 bundle(s) put"),
        "{said}"
    );
    assert!(!said.contains("full member to connect"), "{said}");
    assert!(!a.has("tea"));
    let _a_runs = a.serve(&["sync", "run"]);
    eventually("a holds the agent's tea", || a.has("tea"));
}

/// A code made after the vault: the restore's one session carries the
/// seals, and the agent writes through the vault with no member online
/// since. A restore itself still dials a member (§4.1).
#[test]
fn an_agent_coded_after_the_vault_writes_through_it_with_no_member_online() {
    let a = Copy::new();
    a.ok(&["occur", "coffee", "-y"]);
    drop(a.invite(&[]).0);
    let dir = tempfile::tempdir().unwrap();
    keeps_own(&a, dir.path());
    exchanges(&a);
    let w = restored(&a, &agent_code(&a, "tea"));
    let kept = keeps_own(&w, dir.path());
    // The chain carries the names key: nothing waits.
    assert!(kept.contains(r#""joined":"""#), "{kept}");
    w.ok(&["occur", "tea", "-y"]);
    let said = String::from_utf8_lossy(&w.run(&["sync"]).stdout).into_owned();
    assert!(!said.contains("0 bundle(s) put"), "{said}");
    let _a_runs = a.serve(&["sync", "run"]);
    eventually("a holds the agent's tea", || a.has("tea"));
}

/// A revoked standing (§1.7, §2.4): its door stays, opening to the names
/// key it held already, but no epoch made after the revoke is sealed to its
/// device, in the chain or in `keys/`.
#[test]
fn a_revoked_standing_finds_no_seal_of_a_later_epoch() {
    let a = Copy::new();
    drop(a.invite(&[]).0);
    drop(agent_code(&a, "tea"));
    let standing = "json_extract(body, '$.effect.type') = 'standing'";
    let device = a.query(&format!(
        "SELECT json_extract(body, '$.effect.device') FROM ops WHERE {standing}"
    ));
    assert_eq!(device.len(), 64, "{device}");
    let dir = tempfile::tempdir().unwrap();
    keeps_own(&a, dir.path());
    exchanges(&a);
    assert!(dir.path().join("doors").is_dir());
    let epochs = |to: &str| {
        a.query(&format!(
            "SELECT COUNT(DISTINCT json_extract(body, '$.effect.epoch')) FROM ops \
             WHERE json_extract(body, '$.effect.type') = 'vault_key'{to}"
        ))
    };
    let sealed_to = format!(" AND json_extract(body, '$.effect.to') = '{device}'");
    assert_eq!(epochs(&sealed_to), "1");
    a.ok(&["sync", "chain", "expel", "bot", "--yes"]);
    a.ok(&["occur", "coffee", "-y"]);
    a.ok(&["sync"]);
    // The expel made a new epoch at the next push, sealed to the member alone.
    assert_eq!(epochs(""), "2");
    assert_eq!(epochs(&sealed_to), "1");
    let folder = std::fs::read_dir(dir.path()).unwrap().flatten();
    let keys = folder.map(|e| e.path().join("keys")).find(|p| p.is_dir());
    let files = std::fs::read_dir(keys.unwrap()).unwrap().flatten();
    // Its audience is named by its device too: the seal is what counts.
    let to = format!("\"to\":\"{device}\"");
    let to_device = files
        .filter(|f| std::fs::read_to_string(f.path()).unwrap().contains(&to))
        .count();
    assert_eq!(to_device, 1);
}

/// What `copy`'s bare `datum sync` printed, both streams: its peers are down,
/// so the vault is all it syncs by. Their addresses are hidden from it, or it
/// waits a second on each.
fn vault_sync(copy: &Copy) -> String {
    let db = rusqlite::Connection::open(copy.db()).unwrap();
    db.busy_timeout(std::time::Duration::from_secs(30)).unwrap();
    db.execute_batch(
        "CREATE TEMP TABLE away AS SELECT endpoint_id, addrs FROM sync_peers;
         UPDATE sync_peers SET addrs = '[]';",
    )
    .unwrap();
    let out = copy.run(&["sync"]);
    db.execute_batch(
        "UPDATE sync_peers SET addrs = (SELECT a.addrs FROM away a
           WHERE a.endpoint_id = sync_peers.endpoint_id)
         WHERE addrs = '[]' AND endpoint_id IN (SELECT endpoint_id FROM away);",
    )
    .unwrap();
    let (o, e) = (out.stdout, out.stderr);
    format!(
        "{}{}",
        String::from_utf8_lossy(&o),
        String::from_utf8_lossy(&e)
    )
}

/// Two copies on either side of a sync floor share a vault (da_t3jtoxki):
/// as a session does (da-ryhmi), neither applies the other's entry ops,
/// membership crosses, the older is told to update, the newer that the
/// older must, and once the older updates both hold everything and verify.
#[test]
fn copies_across_a_sync_floor_hold_each_others_vault_ops_until_both_update() {
    // `a` connects the vault first, and `b` holds its pin before it connects.
    let (a, mut b) = paired();
    let dir = tempfile::tempdir().unwrap();
    keeps(&a, dir.path());
    vault_sync(&a);
    {
        let _a_runs = a.serve(&["sync", "run"]);
        let verified = || String::from_utf8_lossy(&b.run(&["sync"]).stdout).contains("verify ok");
        eventually("b holds a's chain records", verified);
    }
    keeps(&b, dir.path());
    vault_sync(&b);
    vault_sync(&a);
    b.env.extend(super::schema::OVER);
    a.ok(&["occur", "coffee", "-y"]);
    b.ok(&["occur", "tea", "-y"]);
    let a_said = vault_sync(&a);
    assert!(a_said.contains("1 bundle(s) put"), "{a_said}");
    // The newer copy reads the older's bundle and applies none of its entries.
    let b_said = vault_sync(&b);
    assert!(
        !b.has("coffee"),
        "the newer applied the older's entry: {b_said}"
    );
    assert!(
        b_said.contains("below this copy's sync floor 999: it must update datum"),
        "{b_said}"
    );
    assert!(
        b_said.contains("Only the chain's membership crossed"),
        "{b_said}"
    );
    // The older copy reads the newer's and is told to update, as a session tells it.
    let a_said = vault_sync(&a);
    assert!(
        !a.has("tea"),
        "the older applied the newer's entry: {a_said}"
    );
    assert!(
        a_said.contains("update datum to sync with") && a_said.contains("it needs schema 999"),
        "{a_said}"
    );
    assert!(
        a_said.contains("Only the chain's membership crossed"),
        "{a_said}"
    );
    // Each records what the other's bundle said it runs, as a handshake does,
    // so the older is asked to update (`follow`) and its grid says so.
    let apart = |c: &Copy, of: &Copy| super::schema::grid_cell(c, &of.id())["apart"].clone();
    assert_eq!(apart(&a, &b)["updates"], "this", "{a_said}");
    assert_eq!(apart(&a, &b)["floor"], 999);
    assert_eq!(apart(&b, &a)["updates"], "it");
    // Not read again by this build, and still waiting on its upgrade.
    let a_said = vault_sync(&a);
    assert!(a_said.contains("waits for an upgrade of datum"), "{a_said}");
    assert!(!a.has("tea"));
    // The newer waits on the older by name, its label in the chain.
    let grid: serde_json::Value = serde_json::from_str(&a.ok(&["sync", "grid", "--json"])).unwrap();
    let rows = grid["devices"].as_array().unwrap();
    let label = rows.iter().find(|r| r["this"] == true).unwrap()["label"].clone();
    let b_said = vault_sync(&b);
    let waits = format!("waits for {}", label.as_str().unwrap());
    assert!(
        b_said.contains(&waits) && b_said.contains("'s upgrade of datum"),
        "{b_said}"
    );
    // The older updates: its next pull reads the held bundle and applies it.
    let mut a = a;
    a.env.extend(super::schema::OVER);
    a.env.push(("DATUM_SYNC_TEST_BUILD", "999.0.0"));
    let a_said = vault_sync(&a);
    assert!(a.has("tea"), "{a_said}");
    assert!(!a_said.contains("schema 999"), "{a_said}");
    // With nothing to send, its upgrade still puts a bundle saying so
    // (da_6q8u78hp), and the newer reads the older's held bundle again.
    assert!(a_said.contains("1 bundle(s) put"), "{a_said}");
    let b_said = vault_sync(&b);
    assert!(b.has("coffee"), "{b_said}");
    assert!(!b_said.contains("upgrade of datum"), "{b_said}");
    // Said once: the next push with nothing to send puts nothing.
    let a_said = vault_sync(&a);
    assert!(a_said.contains("0 bundle(s) put"), "{a_said}");
    a.ok(&["occur", "walk", "-y"]);
    vault_sync(&a);
    let b_said = vault_sync(&b);
    assert!(b.has("walk"), "{b_said}");
    assert!(apart(&a, &b).is_null() && apart(&b, &a).is_null());
    assert_eq!(a.hash(), b.hash());
}

/// A fresh sandbox holding the code and the vault's grant, `dir`: it keeps
/// the grant, restores with no member online, logs `field` yesterday at
/// `at` and pushes.
fn session(code: &str, dir: &Path, field: &str, at: &str) -> Copy {
    let mut w = Copy::new();
    w.env.push(("DATUM_SYNC_DIAL_TIMEOUT_S", "1"));
    keeps_own(&w, dir);
    let out = w.ok(&["sync", "restore", code]);
    assert!(out.contains("lost with this sandbox"), "{out}");
    w.ok(&["occur", field, "-y", "-t", at]);
    let said = String::from_utf8_lossy(&w.run(&["sync"]).stdout).into_owned();
    assert!(!said.contains("0 bundle(s) put"), "{said}");
    w
}

/// The agent's path with no device online (docs/sync-vault.md §4.2,
/// da_9p5pq5yl): each restore is a session its claim admits through the
/// standing, so two fresh sandboxes in turn restore, log and push with no
/// member online, the second reading the first's entry; a device coming
/// online then holds both, each its session's, and one row for the agent.
#[test]
fn sessions_restore_log_and_push_with_no_member_online() {
    let a = Copy::new();
    a.ok(&["occur", "coffee", "-y"]);
    drop(a.invite(&[]).0);
    let dir = tempfile::tempdir().unwrap();
    keeps_own(&a, dir.path());
    let code = agent_code(&a, "tea");
    exchanges(&a);
    // `a` is down from here on.
    let one = session(&code, dir.path(), "tea", "9:00");
    let two = session(&code, dir.path(), "tea", "10:00");
    assert_eq!(
        count(&two, "tea"),
        "2",
        "the second session reads the first's"
    );
    let out = a.run(&["sync"]);
    assert_eq!(
        count(&a, "tea"),
        "2",
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    for w in [&one, &two] {
        let by = a.query(&format!(
            "SELECT COUNT(*) FROM ops WHERE endpoint = '{}' AND applied = 1 \
             AND hid IN (SELECT hid FROM entries WHERE field = 'tea')",
            w.id()
        ));
        assert_eq!(by, "1", "its tea is its session's");
    }
    let list: serde_json::Value =
        serde_json::from_str(&a.ok(&["sync", "chain", "list", "--json"])).unwrap();
    let bots = list["members"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["label"] == "bot");
    assert_eq!(bots.count(), 2, "{list}");
}

/// A revoked standing (§4.2): `expel` names each session the member holds,
/// to its head, so what a session wrote before it stands, and what it wrote
/// after, and a session restored after it, are applied nowhere. The revoke
/// is sealed under the epoch the expel made, which no session reads (§2.4):
/// the member's fold is what refuses them.
#[test]
fn a_session_after_its_standings_revoke_is_refused() {
    let a = Copy::new();
    drop(a.invite(&[]).0);
    let dir = tempfile::tempdir().unwrap();
    keeps_own(&a, dir.path());
    let code = agent_code(&a, "tea");
    exchanges(&a);
    let one = session(&code, dir.path(), "tea", "8:00");
    a.run(&["sync"]);
    assert_eq!(count(&a, "tea"), "1");
    let said = a.ok(&["sync", "chain", "expel", "bot", "--yes"]);
    assert!(said.contains("its 1 session(s) sync no more"), "{said}");
    exchanges(&a);
    one.ok(&["occur", "tea", "-y", "-t", "9:00"]);
    one.run(&["sync"]);
    let late = session(&code, dir.path(), "tea", "10:00");
    a.run(&["sync"]);
    assert_eq!(count(&a, "tea"), "1", "nothing past the revoke");
    let held = |w: &Copy| {
        a.query(&format!(
            "SELECT COUNT(*) FROM ops WHERE endpoint = '{}' AND applied = 1 AND hid != '~chain'",
            w.id()
        ))
    };
    // `one`'s spec and its 8:00 tea; the rest of its, and `late`'s, nowhere.
    assert_eq!((held(&one), held(&late)), ("2".into(), "0".into()));
}

fn count(copy: &Copy, field: &str) -> String {
    copy.query(&format!(
        "SELECT COUNT(*) FROM entries WHERE field = '{field}'"
    ))
}

/// A copy whose Dropbox is `fake`.
fn on_dropbox(fake: &Fake) -> Copy {
    let url: &'static str = Box::leak(fake.hosts().api.into_boxed_str());
    let mut c = Copy::new();
    c.env.push(("DATUM_DROPBOX_API", url));
    c.env.push(("DATUM_DROPBOX_CONTENT", url));
    c.env.push(("DATUM_SYNC_DIAL_TIMEOUT_S", "1"));
    c
}

/// `a`'s agent code for `args`, its person clicking Allow on the link it
/// shows: the code, and the scopes the link asked for.
fn allowed(a: &Copy, fake: &Fake, args: &[&str]) -> (String, String) {
    let (said, scope) = clicks(a, fake, args);
    let code = said.lines().find(|l| l.starts_with("datum-agent:"));
    (code.expect(&said).to_string(), scope)
}

/// `args` run on `a`, its person clicking Allow on each link it shows: what
/// it said, and the scopes each link asked for, one a line.
fn clicks(a: &Copy, fake: &Fake, args: &[&str]) -> (String, String) {
    let mut child = a.cmd(args).spawn().unwrap();
    let mut typed = child.stdin.take().unwrap();
    let (mut said, mut scopes) = (String::new(), Vec::new());
    for line in BufReader::new(child.stdout.take().unwrap()).lines() {
        let line = line.unwrap();
        if line.contains("/oauth2/authorize?") {
            let (code, scope) = clicked(fake, &line);
            writeln!(typed, "{code}").unwrap();
            scopes.push(scope);
        }
        said.push_str(&line);
        said.push('\n');
    }
    assert!(child.wait().unwrap().success(), "{said}");
    assert!(!scopes.is_empty(), "no Allow link: {said}");
    (said, scopes.join("\n"))
}

/// Allow clicked on `line`'s link: the code Dropbox shows, and the scopes the
/// link asked for.
fn clicked(fake: &Fake, line: &str) -> (String, String) {
    let q = |k: &str| {
        let v = line.split(&format!("{k}=")).nth(1).unwrap();
        let v = v.split('&').next().unwrap();
        v.trim().replace("%20", " ").replace('+', " ")
    };
    (
        fake.allow_for(&q("code_challenge"), &q("scope")),
        q("scope"),
    )
}

/// A fresh sandbox restored from `code` alone, no grant kept first.
fn restored_alone(fake: &Fake, code: &str) -> Copy {
    let w = on_dropbox(fake);
    let out = w.ok(&["sync", "restore", code]);
    assert!(out.contains("lost with this sandbox"), "{out}");
    w
}

/// `copy` keeps a fresh grant to `fake`'s Dropbox, as a person's Allow makes
/// one, and shares it: what `connect` does.
fn allows(copy: &Copy, fake: &Fake) {
    let grant = fake.grant().to_json().to_string();
    let out = copy.run_in(&["sync", "vault", "keep"], &grant);
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{said}");
}

/// An agent's code that `a` makes with no Allow asked.
fn code_of(a: &Copy, args: &[&str]) -> String {
    let base = ["sync", "chain", "agent", "--level", "full"];
    let out = a.ok(&[&base[..], args].concat());
    assert!(!out.contains("/oauth2/authorize?"), "{out}");
    let code = out.lines().find(|l| l.starts_with("datum-agent:"));
    code.expect(&out).to_string()
}

/// The code carries the person's Dropbox grant (docs/sync-vault.md §4.3
/// step 2), with no Allow of its own: it restores a fresh sandbox, no member
/// online, that reads the member's entries and pushes its own.
#[test]
fn a_fresh_agent_restores_from_its_code_alone_through_dropbox() {
    let fake = Fake::start();
    let a = on_dropbox(&fake);
    a.ok(&["occur", "coffee", "-y"]);
    drop(a.invite(&[]).0);
    allows(&a, &fake);
    let code = code_of(&a, &["--write", "--label", "bot"]);
    assert_eq!(fake.alive(), 1, "one grant, the person's");
    exchanges(&a);
    // `a` is down from here on.
    let w = restored_alone(&fake, &code);
    assert!(w.has("coffee"), "it reads the member's entries");
    w.ok(&["occur", "tea", "-y"]);
    exchanges(&w);
    a.run(&["sync"]);
    assert!(a.has("tea"), "the member holds the agent's write");
}

/// `a` and `b` paired over `fake`, `a` alone having allowed the vault, and
/// `b` holding the grant by one session with it.
fn one_allow(fake: &Fake) -> (Copy, Copy) {
    let (mut a, mut b) = paired();
    let env = on_dropbox(fake).env;
    a.env.extend(env.iter().copied());
    b.env.extend(env);
    allows(&a, fake);
    meet(&a, &b);
    (a, b)
}

/// One session of `b` with `a`, `a` serving it and nothing after.
fn meet(a: &Copy, b: &Copy) {
    let _a_runs = a.serve(&["sync", "run"]);
    let met = || String::from_utf8_lossy(&b.run(&["sync"]).stdout).contains("verify ok");
    eventually("a session with a", met);
}

/// What `copy` logged after it reaches `to`, by the vault alone.
fn reaches(copy: &Copy, to: &Copy, field: &str) {
    copy.ok(&["occur", field, "-y"]);
    let said = vault_sync(copy);
    assert!(!said.contains("0 bundle(s) put"), "{field}: {said}");
    let said = vault_sync(to);
    assert!(to.has(field), "{field}: {said}");
}

/// A connect where the chain's grant works takes it, and ends the one just
/// allowed: no device ends another's by connecting.
#[test]
fn a_connect_takes_the_persons_grant_and_keeps_no_other() {
    let fake = Fake::start();
    let (a, b) = one_allow(&fake);
    a.ok(&["sync", "chain", "role", &b.id(), "writer"]);
    meet(&a, &b);
    let connect = [
        "sync",
        "vault",
        "connect",
        "dropbox",
        "--app-key",
        "fake-app",
    ];
    for copy in [&a, &b] {
        let said = clicks(copy, &fake, &connect).0;
        assert!(said.contains("the grant its sync chain shares"), "{said}");
        assert_eq!(fake.alive(), 1, "the person's alone");
    }
    reaches(&b, &a, "walk");
}

/// A disconnect forgets the grant on one copy, which takes it from the chain
/// no more, and ends it for no other; a connect there brings it back.
#[test]
fn a_disconnect_ends_the_grant_for_no_other_copy() {
    let fake = Fake::start();
    let (a, b) = one_allow(&fake);
    let said = b.ok(&["sync", "vault", "disconnect"]);
    assert!(said.contains("other devices go on"), "{said}");
    assert!(b.ok(&["sync", "vault"]).contains("no vault connected"));
    assert_eq!(fake.alive(), 1);
    a.ok(&["occur", "tea", "-y"]);
    exchanges(&a);
    allows(&b, &fake);
    assert!(b.ok(&["sync", "vault"]).contains("Dropbox"));
}

/// The readers' grant asks Dropbox for read scopes alone: a reading agent restores
/// and reads, and the folder refuses it a put.
#[test]
fn a_reading_agents_grant_reads_and_cannot_put() {
    use datum_sync::vault::dropbox::{DropboxStore, Grant};
    use datum_sync::vault::VaultStore;
    let fake = Fake::start();
    let a = on_dropbox(&fake);
    a.ok(&["occur", "coffee", "-y"]);
    drop(a.invite(&[]).0);
    a.run_in(
        &["sync", "vault", "keep"],
        &fake.grant().to_json().to_string(),
    );
    let agent = [
        "sync", "chain", "agent", "--level", "full", "--label", "eye",
    ];
    let (code, scope) = allowed(&a, &fake, &agent);
    assert!(!scope.contains("write"), "{scope}");
    // Before the member's push the folder holds no door for it, which it
    // says, and the restore is no success: exit 13, «Not synced yet».
    let early = on_dropbox(&fake).run(&["sync", "restore", &code]);
    let said = String::from_utf8_lossy(&early.stdout);
    assert_eq!(early.status.code(), Some(13), "{said}");
    assert!(
        said.contains("a full member to push this agent's door"),
        "{said}"
    );
    assert!(said.contains("Not synced yet"), "{said}");
    exchanges(&a);
    let w = restored_alone(&fake, &code);
    assert!(w.has("coffee"));
    let grant: serde_json::Value =
        serde_json::from_str(&w.ok(&["sync", "vault", "grant"])).unwrap();
    let store = DropboxStore::new(Grant::from_json(&grant).unwrap(), fake.hosts());
    assert!(store.list(None).is_ok());
    assert!(
        store.put_new("x", b"x").is_err(),
        "a reader's grant puts nothing"
    );
}

#[path = "../../../datum-sync/src/vault/onedrive/fake.rs"]
mod graph;

/// OneDrive's app folder (da_zvr22xzz): a member connects by device code and
/// pushes, a fresh copy connects a grant of its own and restores from it, and
/// both grants refresh, with no sign-in, through 240 days of a sync every 80,
/// each refresh token living 90.
#[test]
fn a_onedrive_vault_connects_restores_and_outlives_its_first_refresh_token() {
    let fake = graph::Fake::start();
    let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    let env = [
        ("DATUM_ONEDRIVE_LOGIN", leak(fake.login())),
        ("DATUM_ONEDRIVE_GRAPH", leak(fake.graph())),
        ("DATUM_ONEDRIVE_CLIENT_ID", graph::APP),
    ];
    let mut a = Copy::new();
    a.env.extend(env);
    a.ok(&["occur", "tea", "-y", "-t", "8:00"]);
    drop(a.invite(&[]).0);
    let said = a.ok(&["sync", "vault", "connect", "onedrive"]);
    assert!(said.contains("microsoft.com/devicelogin"), "{said}");
    assert!(said.contains("Vault connected: OneDrive"), "{said}");
    let code = agent_code(&a, "tea");
    exchanges(&a);
    // `a` is down from here on.
    let mut w = Copy::new();
    w.env.extend(env);
    w.env.push(("DATUM_SYNC_DIAL_TIMEOUT_S", "1"));
    w.ok(&["sync", "vault", "connect", "onedrive"]);
    w.ok(&["sync", "restore", &code]);
    assert_eq!(count(&w, "tea"), "1");
    for at in ["9:00", "10:00", "11:00"] {
        fake.days_pass(80);
        a.ok(&["occur", "tea", "-y", "-t", at]);
        let blobs = fake.blobs();
        exchanges(&a);
        assert!(fake.blobs() > blobs, "a's grant put nothing at {at}");
        let said = String::from_utf8_lossy(&w.run(&["sync"]).stdout).into_owned();
        assert!(!said.contains("failed"), "{said}");
    }
    assert_eq!(count(&w, "tea"), "4");
}

/// A copy that only waits for its door still keeps the refresh token its wait
/// renewed (da_htl0gfxs): reaching for the door reads the folder, and a
/// refresh token it dropped would lapse 90 days after the sign-in.
#[test]
fn a_onedrive_copy_waiting_for_its_door_keeps_the_token_it_renewed() {
    let fake = graph::Fake::start();
    let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    let env = [
        ("DATUM_ONEDRIVE_LOGIN", leak(fake.login())),
        ("DATUM_ONEDRIVE_GRAPH", leak(fake.graph())),
        ("DATUM_ONEDRIVE_CLIENT_ID", graph::APP),
    ];
    let mut a = Copy::new();
    a.env.extend(env);
    drop(a.invite(&[]).0);
    a.ok(&["sync", "vault", "connect", "onedrive"]);
    let code = agent_code(&a, "tea");
    // `a` never pushes: `w`'s door never comes.
    let mut w = Copy::new();
    w.env.extend(env);
    w.env.push(("DATUM_SYNC_DIAL_TIMEOUT_S", "1"));
    w.ok(&["sync", "vault", "connect", "onedrive"]);
    assert_eq!(w.run(&["sync", "restore", &code]).status.code(), Some(13));
    let token = || {
        let grant: serde_json::Value =
            serde_json::from_str(&w.ok(&["sync", "vault", "grant"])).unwrap();
        grant["refresh_token"].as_str().unwrap().to_string()
    };
    let before = token();
    fake.days_pass(1);
    let refreshes = fake.refreshes();
    let said = String::from_utf8_lossy(&w.run(&["sync"]).stdout).into_owned();
    assert!(said.contains("waits for a full member"), "{said}");
    assert!(fake.refreshes() > refreshes, "the wait refreshed nothing");
    assert_ne!(token(), before, "the renewed token was dropped");
}

mod flows;
