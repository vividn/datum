//! The sync vault joined to Easy Sync (da-zi3ix, docs/sync-vault.md §1.6):
//! copies that are never online together sync through a directory both
//! keep as their vault, by `sync run` and bare `datum sync` alone.

use std::path::Path;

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
    // `a` is down, so the session fails, and the vault brings it all.
    let out = b.run(&["sync"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("the vault: 1 bundle(s) read"));
    assert!(b.has("coffee"));
    let _a_runs = a.serve(&["sync", "run"]);
    // A run applying as it starts refuses a session as busy, to be tried again.
    let verified = || String::from_utf8_lossy(&b.run(&["sync"]).stdout).contains("verify ok");
    eventually("a session that verifies", verified);
    assert_eq!(a.hash(), b.hash());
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
/// key pasted (da-jwhg0): the chain carries `a`'s, and a grant to another
/// directory is refused in words naming both.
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
    let refused = own(&b, elsewhere.path());
    let said = String::from_utf8_lossy(&refused.stderr);
    assert!(!refused.status.success());
    for path in [dir.path(), elsewhere.path()] {
        assert!(said.contains(path.to_str().unwrap()), "{said}");
    }
}
