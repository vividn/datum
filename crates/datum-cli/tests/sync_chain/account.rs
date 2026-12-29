//! A passkey's account (da-nf1p4): `DATUM_ACCOUNT` holds its PRF output just
//! after datum.day asked the passkey, and what a device keeps of it (`{"key",
//! "seal"}`) otherwise. A chain started so has the account key among its
//! admins, which signs its acts only with the PRF output in hand (da-k04lr);
//! and a device signed in to it admits itself with an invite that key signed.

use datum_parse::time::now_timestamp;

use super::*;

/// The PRF output whose account key `chain.rs`'s derivation test names.
const PRF: &str = "0707070707070707070707070707070707070707070707070707070707070707";
const KEY: &str = "ed25519:f71518e0672bdcd79e5cb2e5a1143eaaa5699998a08f28b2fa10716998e761ef";

fn signed_in(c: &Copy, args: &[&str]) -> String {
    signed_in_as(PRF, c, args)
}

/// Signed in as `datum sync login` leaves a device (da-k04lr): the
/// account's key and seal key in the data directory, no PRF output.
fn keep(c: &Copy) {
    let kept = json(&signed_in(c, &["sync", "account"]))["kept"].clone();
    let home = c.tmp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("account"), kept.as_str().unwrap()).unwrap();
}

fn signed_in_as(prf: &str, c: &Copy, args: &[&str]) -> String {
    let out = c
        .cmd(args)
        .env("DATUM_ACCOUNT", prf)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "`datum {}`: {err}", args.join(" "));
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn a_chain_made_signed_in_is_the_accounts_and_its_devices_admit_themselves() {
    let (a, b) = (Copy::new(), Copy::new());
    assert_eq!(json(&signed_in(&a, &["sync", "account"]))["key"], KEY);
    signed_in(&a, &["sync", "new-invite"]);
    let list = json(&a.ok(&["sync", "chain", "list", "--json"]));
    let admins: Vec<_> = list["admins"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| &a["key"])
        .collect();
    assert_eq!(admins, [KEY]);
    // Locked by it: signed in, an invite is signed; signed out, it asks an admin.
    signed_in(&a, &["sync", "new-invite"]);
    assert!(a
        .fails(&["sync", "new-invite"], "")
        .contains("Approve an invite as a member, in sync chain"));

    // b, in no chain, signs in and redeems its own invite with a, which never invited it.
    let chain = list["chain"].as_str().unwrap();
    let own = json(&signed_in(&b, &["sync", "account", "--invite", chain]));
    let secret = own["secret"].as_str().unwrap();
    // Its secret names b (da-3bkpl): another copy bringing it first admits no one.
    let d = Copy::new();
    let taker = ["sync", "handshake", &d.id(), "--label", "d", "--addr", "{}"];
    let why = a.fails(
        &[&taker[..], &["--invite", secret, "--chain", ""]].concat(),
        "",
    );
    assert!(why.contains("the invite admits another endpoint"), "{why}");
    let hello = ["sync", "handshake", &b.id(), "--label", "b", "--addr", "{}"];
    a.ok(&[&hello[..], &["--invite", secret, "--chain", ""]].concat());
    let list = json(&a.ok(&["sync", "chain", "list", "--json"]));
    let joined = list["members"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["label"] == "b");
    assert_eq!(
        joined.unwrap()["via"],
        format!("invite {}", own["id"].as_str().unwrap())
    );

    // Signed in to another account, the invite it brings admits no one.
    let c = Copy::new();
    let other = json(&signed_in_as(
        &"08".repeat(32),
        &c,
        &["sync", "account", "--invite", chain],
    ));
    let hello = ["sync", "handshake", &c.id(), "--label", "c", "--addr", "{}"];
    let secret = other["secret"].as_str().unwrap();
    let why = a.fails(
        &[&hello[..], &["--invite", secret, "--chain", ""]].concat(),
        "",
    );
    assert!(why.contains("the invite c brought"), "{why}");
    assert!(c.fails(&["sync", "account"], "").contains("not signed in"));
    // Set but broken, it is refused, never read as signed out.
    let broken = c
        .cmd(&["sync", "new-invite"])
        .env("DATUM_ACCOUNT", "0707")
        .output()
        .unwrap();
    assert!(!broken.status.success());
    assert!(String::from_utf8_lossy(&broken.stderr).contains("DATUM_ACCOUNT is not an account"));
}

/// The account record (da-rnxp4): a device signed in publishes the
/// account's chains it is in, sealed under the account's key; another of
/// the account's devices reads which to join, into what database, through
/// which member; a third device publishing keeps what the record held; and
/// another account reads nothing of it.
#[test]
fn the_account_record_says_which_chains_a_new_device_joins_and_through_whom() {
    let (a, b) = (Copy::new(), Copy::new());
    // Signed in, with no chain of the account's: nothing to publish.
    assert!(json(&signed_in(&a, &["sync", "account", "--record"]))["body"].is_null());
    signed_in(&a, &["sync", "new-invite"]);
    let chain = json(&a.ok(&["sync", "chain", "list", "--json"]))["chain"].clone();
    let relay = "http://127.0.0.1:3340/";
    let record = ["sync", "account", "--record", "--relay", relay];
    let made = json(&signed_in(&a, &record));
    let name = made["name"].as_str().unwrap();
    assert_eq!(name.len(), 52, "pkarr's z-base-32 of the key");
    let body = made["body"].as_str().unwrap();

    // b reads it: the chain, the database a names it by, and a, by the relay.
    let read = json(&signed_in(&b, &["sync", "account", "--read", body]));
    let joins = read["joins"].as_array().unwrap();
    assert_eq!(joins.len(), 1, "{read}");
    assert_eq!(joins[0]["chain"], chain);
    assert_eq!(joins[0]["db"], "data");
    // Every chain it lists, held here or not, so a sign-in says what it found (da-0u543).
    assert_eq!(
        read["listed"],
        serde_json::json!([{"chain": chain, "db": "data", "here": null, "vault": null, "pages": [made["pages"][0]["name"]]}])
    );
    let member = json(joins[0]["members"][0].as_str().unwrap());
    assert_eq!(
        member,
        serde_json::json!({"id": a.id(), "addrs": [{"Relay": relay}]})
    );
    // a holds it: nothing to join.
    let held = json(&signed_in(&a, &["sync", "account", "--read", body]));
    assert_eq!(held["joins"], serde_json::json!([]));
    assert_eq!(
        held["listed"],
        serde_json::json!([{"chain": chain, "db": "data", "here": "data", "vault": null, "pages": [made["pages"][0]["name"]]}])
    );

    // b, in no chain yet, publishes what the record held.
    let kept = json(&signed_in(
        &b,
        &["sync", "account", "--record", "--with", body],
    ));
    let again = json(&signed_in(
        &b,
        &["sync", "account", "--read", kept["body"].as_str().unwrap()],
    ));
    assert_eq!(again["joins"][0]["chain"], chain);

    // Another account's devices read nothing of it.
    let why = b.fails(&["sync", "account", "--read", body], "");
    assert!(why.contains("not signed in"), "{why}");
    let other = b
        .cmd(&["sync", "account", "--read", body])
        .env("DATUM_ACCOUNT", "08".repeat(32))
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&other.stderr).contains("not this account's record"));
}

/// `args` signed in, `stdin` on its stdin: datum.day hands a backup so.
fn signed_in_with(c: &Copy, args: &[&str], stdin: &str) -> String {
    let mut child = c.cmd(args).env("DATUM_ACCOUNT", PRF).spawn().unwrap();
    let mut pipe = child.stdin.take().unwrap();
    pipe.write_all(stdin.as_bytes()).unwrap();
    drop(pipe);
    let out = child.wait_with_output().unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "`datum {}`: {err}", args.join(" "));
    String::from_utf8(out.stdout).unwrap()
}

/// The account's chain is the account's to restore and purge (da-t1492):
/// with its PRF output in hand, a hard restore of every copy names no order
/// for a passkey to approve and runs with the backup on stdin, as datum.day
/// hands it, and a purge of every copy runs with no approval code. Signed
/// out, or signed in with what a device keeps (da-k04lr), the dry run names
/// the order an admin must approve.
#[test]
fn the_account_signs_the_restore_and_the_purge_of_its_chain() {
    let a = Copy::new();
    signed_in(&a, &["sync", "new-invite"]);
    a.ok(&["occur", "tea"]);
    let bytes = a.ok(&["db", "backup", "-"]);
    a.ok(&["occur", "poison"]);
    let piped = ["db", "restore", "-", "--hard", "--chain"];
    let dry = [&piped[..], &["--dry-run", "--json"]].concat();
    assert!(json(&a.ok_in(&dry, &bytes))["approve"].is_string());
    keep(&a);
    assert!(json(&a.ok_in(&dry, &bytes))["approve"].is_string());
    assert!(json(&signed_in_with(&a, &dry, &bytes))["approve"].is_null());
    signed_in_with(&a, &[&piped[..], &["--yes"]].concat(), &bytes);
    let count = |f: &str| a.ok(&["count", f]).trim().to_string();
    assert_eq!([count("tea"), count("poison")], ["1", "0"]);

    signed_in(&a, &["db", "purge", "--chain", "--yes"]);
    assert_eq!(count("tea"), "0");
}

/// What `datum sync login` keeps (da-mzqs4), `account` in the data
/// directory, signs the install in with no `DATUM_ACCOUNT`: `sync status`
/// names the account. A PRF output kept there, from before da-k04lr, is
/// rewritten as it is read to what signs nothing, so nothing on disk derives
/// the account key: sealing a login, an approval or an invite asks the
/// passkey. The page's `--seal` of a login link is to the device key and
/// nonce the link names. `sync logout` forgets it.
#[test]
fn a_kept_account_signs_in_until_logout_forgets_it() {
    let (a, b) = (Copy::new(), Copy::new());
    a.ok(&["moment", "tea"]);
    b.ok(&["moment", "tea"]);
    let status = |c: &Copy| json(&c.ok(&["sync", "status", "--json"]))["this"].clone();
    assert_eq!(status(&a)["account"], serde_json::Value::Null);
    let home = a.tmp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    // One that does not read is no account, and `status` says why.
    std::fs::write(home.join("account"), "0707").unwrap();
    assert_eq!(status(&a)["account"], serde_json::Value::Null);
    assert!(a
        .ok(&["sync", "status"])
        .contains("⚠ signed in to no account:"));
    std::fs::write(home.join("account"), PRF).unwrap();
    assert_eq!(status(&a)["account"], KEY);
    assert!(a
        .ok(&["sync", "status"])
        .contains(&format!("signed in to account {KEY}")));
    assert_eq!(json(&a.ok(&["sync", "account"]))["key"], KEY);
    let kept = std::fs::read_to_string(home.join("account")).unwrap();
    assert!(!kept.contains(PRF), "{kept}");
    assert_eq!(json(&kept)["key"], KEY);
    let link = "https://datum.day/sync/approve#e30";
    for asks in [
        &["sync", "account", "--approve", link][..],
        &["sync", "account", "--invite", "x"],
        &["sync", "account", "--seal", link],
    ] {
        let why = a.fails(asks, "");
        assert!(why.contains("this needs your passkey"), "{why}");
    }

    let device = status(&b)["device"].as_str().unwrap().to_string();
    let login = serde_json::json!({"addr": {"id": device, "addrs": []}, "nonce": "n1"});
    let link = format!(
        "https://datum.day/sync/login#{}",
        data_encoding::BASE32_NOPAD.encode(login.to_string().as_bytes())
    );
    let sealed = json(&signed_in(&a, &["sync", "account", "--seal", &link]));
    assert_eq!(sealed["to"], device.as_str());
    let message = json(sealed["message"].as_str().unwrap());
    assert!(
        message["eph"].is_string() && message["sealed"].is_string(),
        "{message}"
    );
    let nope = [
        "sync",
        "account",
        "--seal",
        "https://datum.day/sync/login#nope",
    ];
    let why = a.cmd(&nope).env("DATUM_ACCOUNT", PRF).output().unwrap();
    assert!(String::from_utf8_lossy(&why.stderr).contains("not a datum login link"));

    let out = a.ok(&["sync", "logout"]);
    assert!(out.contains("signed out"), "{out}");
    assert!(out.contains("each admin act asks your passkey"), "{out}");
    assert!(!home.join("account").exists());
    assert_eq!(status(&a)["account"], serde_json::Value::Null);
    assert!(a.fails(&["sync", "account"], "").contains("not signed in"));
    assert!(a.ok(&["sync", "logout"]).contains("not signed in"));
}

/// An admin act asks the passkey each time (da-k04lr, vividn, 2026-11-12:
/// «Passkey per admin act»): a device signed in keeps no key that signs for
/// the account, so its admin act stops at an approve link, naming what and
/// which chain, and is refused with no approval. The account's approval
/// signs it, picked from a code that carries a passkey admin's too, as
/// datum.day's does; an act that is no admin's asks nothing. Started signed
/// in this way, a chain's genesis and first invite are one approval.
#[test]
fn an_admin_act_asks_the_passkey_and_the_device_signs_nothing() {
    let a = Copy::new();
    keep(&a);
    // No chain yet: the genesis and the invite, at once, for the account.
    let asked = a.fails(&["sync", "new-invite"], "");
    assert!(
        asked.contains("Approve these 2, at once: a new sync chain")
            && asked.contains("the passkey of the account signed in here"),
        "{asked}"
    );
    assert!(asked.contains("no approval code"), "{asked}");
    assert!(a
        .fails(&["sync", "chain", "list"], "")
        .contains("in no sync chain"));
    let link = |text: &str| {
        let at = text.find("https://datum.day/sync/approve#").unwrap();
        text[at..].split_whitespace().next().unwrap().to_string()
    };
    let approve = |l: &str| {
        let code = json(&signed_in(&a, &["sync", "account", "--approve", l]))["code"].clone();
        // A passkey admin's WebAuthn code beside it, as datum.day sends both.
        format!("{}.AAAA", code.as_str().unwrap())
    };
    let first = link(&asked);
    a.ok_in(&["sync", "approve", &first], &approve(&first));
    let list = json(&a.ok(&["sync", "chain", "list", "--json"]));
    assert_eq!(list["admins"][0]["key"], KEY, "{list}");

    // In the account's chain, an invite asks again, every time.
    let asked = a.fails(&["sync", "new-invite"], "");
    assert!(
        asked.contains("Approve an invite as a member, in sync chain")
            && asked.contains("no approval code"),
        "{asked}"
    );
    let again = link(&asked);
    let wrong = a.fails(&["sync", "approve", &again], "AAAA");
    assert!(wrong.contains("not signed by an admin"), "{wrong}");
    a.ok_in(&["sync", "approve", &again], &approve(&again));

    // What is no admin's act asks nothing.
    a.ok(&["moment", "tea"]);
    a.ok(&["sync", "chain", "rename", "kitchen"]);

    // An expel asks as well, and, signed, says what the device took with it.
    let b = Copy::new();
    let made = signed_in(&a, &["sync", "new-invite"]);
    let secret = json(made.lines().next().unwrap())["secret"].clone();
    let hello = ["sync", "handshake", &b.id(), "--label", "b", "--addr", "{}"];
    a.ok(&[
        &hello[..],
        &["--invite", secret.as_str().unwrap(), "--chain", ""],
    ]
    .concat());
    let expel = ["sync", "chain", "expel", "b"];
    let asked = a.fails(&expel, "");
    assert!(asked.contains("Approve a revoke, in sync chain"), "{asked}");
    let said = signed_in(&a, &expel);
    assert!(said.contains("it held no key that signs for it"), "{said}");
}

/// One passkey signs in and is the admin (da-wsx4k): datum.day's kept form
/// names the passkey it signed in with, which a chain started signed in lists
/// as an admin beside the account key, so its WebAuthn code alone approves;
/// and a passkey naming an account adds both to a locked chain in one
/// approval, as datum.day moves a chain to a new passkey. Neither signs: the
/// kept form holds no PRF output, and the act stops at its approve link.
#[test]
fn the_sign_in_passkey_is_an_admin_of_the_chains_it_starts() {
    let a = Copy::new();
    let mut kept = json(
        json(&signed_in(&a, &["sync", "account"]))["kept"]
            .as_str()
            .unwrap(),
    );
    kept["passkey"] = json(&passkey_json());
    let out = a
        .cmd(&["sync", "new-invite"])
        .env("DATUM_ACCOUNT", kept.to_string())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    let at = err
        .find("https://datum.day/sync/approve#")
        .expect("an approve link");
    let link = err[at..].split_whitespace().next().unwrap();
    // A batch's challenge (`chain::batch`): the digest of its records' digests.
    let texts: Vec<String> = serde_json::from_slice(
        &BASE64URL_NOPAD
            .decode(link.rsplit('#').next().unwrap().as_bytes())
            .unwrap(),
    )
    .unwrap();
    let digests: Vec<String> = texts
        .iter()
        .map(|t| data_encoding::HEXLOWER.encode(&Sha256::digest(t.as_bytes())))
        .collect();
    let challenge = Sha256::digest(serde_json::to_string(&digests).unwrap().as_bytes());
    a.ok_in(&["sync", "approve", link], &approval_code(&challenge));
    let list = json(&a.ok(&["sync", "chain", "list", "--json"]));
    let keys: Vec<_> = list["admins"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys.len(), 2, "{list}");
    assert_eq!(keys[0], KEY);
    assert!(keys[1].starts_with("es256:"), "{list}");
    assert_eq!(list["admins"][1]["label"], "phone");

    // A chain the account locks alone takes a new passkey and its account in one approval.
    let b = Copy::new();
    signed_in(&b, &["sync", "new-invite"]);
    let other = json(&signed_in_as(&"08".repeat(32), &b, &["sync", "account"]))["key"].clone();
    let mut both = json(&passkey_json());
    both["account"] = other.clone();
    let asked = b.fails(&["sync", "admin", "add", &both.to_string()], "");
    assert!(asked.contains("Approve these 2, at once"), "{asked}");
    signed_in(&b, &["sync", "admin", "add", &both.to_string()]);
    let list = json(&b.ok(&["sync", "chain", "list", "--json"]));
    let keys: Vec<_> = list["admins"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["key"].clone())
        .collect();
    assert_eq!(keys.len(), 3, "{list}");
    assert_eq!((&keys[0], &keys[1]), (&KEY.into(), &other));
    assert!(keys[2].as_str().unwrap().starts_with("es256:"), "{list}");

    // An open chain takes its first admin alone.
    let c = Copy::new();
    c.ok(&["sync", "new-invite"]);
    let why = c.fails(&["sync", "admin", "add", &both.to_string()], "");
    assert!(
        why.contains("an open chain takes its first admin alone"),
        "{why}"
    );
}

#[test]
fn an_open_chain_takes_the_account_key_alone_as_its_admin() {
    // datum.day's «Use login key as admin» where it never saw the passkey's public key (da-3y39q).
    let a = Copy::new();
    a.ok(&["sync", "new-invite"]);
    let account = format!(r#"{{"account":"{KEY}"}}"#);
    signed_in(&a, &["sync", "admin", "add", &account]);
    let list = json(&a.ok(&["sync", "chain", "list", "--json"]));
    let admins: Vec<_> = list["admins"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| (a["key"].as_str().unwrap(), a["label"].as_str().unwrap()))
        .collect();
    assert_eq!(admins, [(KEY, "account")]);
    // Beside a passkey, an open chain refuses it, naming the form alone.
    let b = Copy::new();
    b.ok(&["sync", "new-invite"]);
    let both = format!(r#"{{"account":"{KEY}","alg":-7,"publicKey":"x"}}"#);
    let why = b.fails(&["sync", "admin", "add", &both], "");
    assert!(why.contains("takes its first admin alone"), "{why}");
    assert!(why.contains(r#"{"account":…} alone"#), "{why}");
    // Locked by it: signed in, an invite is signed; signed out, it asks an admin.
    signed_in(&a, &["sync", "new-invite"]);
    assert!(a
        .fails(&["sync", "new-invite"], "")
        .contains("Approve an invite as a member, in sync chain"));
    // Something that is no account key is refused.
    let why = a.fails(&["sync", "admin", "add", r#"{"account":"ed25519:00"}"#], "");
    assert!(why.contains("not an account key"), "{why}");
}

/// The chain's admins, by key.
fn admin_keys(c: &Copy) -> Vec<String> {
    let list = json(&c.ok(&["sync", "chain", "list", "--json"]));
    let admins = list["admins"].as_array().unwrap().iter();
    admins
        .map(|a| a["key"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn an_account_key_alone_is_proven_by_the_account_signed_in_or_locks_an_open_chain_only_when_told() {
    // ístina on #2261 (da-dlguk): a key's format is no proof anyone here holds it.
    let account = format!(r#"{{"account":"{KEY}"}}"#);
    let add = ["sync", "admin", "add", account.as_str()];
    // DATUM_ACCOUNT another account's: refused by name, the chain unchanged.
    let a = Copy::new();
    a.ok(&["sync", "new-invite"]);
    let other = a
        .cmd(&add)
        .env("DATUM_ACCOUNT", "08".repeat(32))
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let why = String::from_utf8_lossy(&other.stderr);
    assert!(!other.status.success());
    assert!(why.contains("is not the account signed in here"), "{why}");
    assert!(admin_keys(&a).is_empty());
    // Signed in to no account and no terminal to ask on: refused, naming the flag.
    let why = a.fails(&add, "y\n");
    assert!(why.contains("--allow-unproven"), "{why}");
    assert!(admin_keys(&a).is_empty());
    // Told, it locks the chain under that key.
    a.ok(&[&add[..], &["--allow-unproven"]].concat());
    assert_eq!(admin_keys(&a), [KEY]);
    // `datum sync login`'s kept account proves it too.
    let b = Copy::new();
    b.ok(&["sync", "new-invite"]);
    keep(&b);
    b.ok(&add);
    assert_eq!(admin_keys(&b), [KEY]);
    // A locked chain: an admin's signature stands behind it, as before.
    let c = Copy::new();
    c.ok(&["sync", "new-invite"]);
    let admin = c.key("admin.key");
    c.ok(&["sync", "admin", "add", &admin]);
    c.ok(&[&add[..], &["--admin-key", admin.as_str()]].concat());
    assert_eq!(admin_keys(&c).len(), 2);
    // Signed in as that admin, another account's key is a co-admin, as with no account (vremya on #2269).
    let other = json(&signed_in_as(&"08".repeat(32), &c, &["sync", "account"]))["key"].clone();
    let co = serde_json::json!({ "account": other }).to_string();
    signed_in(&c, &["sync", "admin", "add", &co]);
    assert_eq!(admin_keys(&c).len(), 3);
    assert!(admin_keys(&c).contains(&other.as_str().unwrap().to_string()));
}

/// The account's chain list renewed on the relay (da-j4e60), as the sync
/// daemon does daily: with the PRF output, signed again past the record the
/// relay held six days ago, listing the account's chain here and the one
/// that record listed besides. Signed in as `sync login` leaves a device,
/// nothing is put: it says when the list lapses and that the passkey renews
/// it, as `sync status` does; with no list on the relay, `status` says so.
#[test]
fn the_prf_renews_the_chain_list_and_a_device_without_it_says_when_it_lapses() {
    use crate::common::pkarr;
    use datum_core::db::{account, chain::account_keys};
    let relay = pkarr::Relay::start();
    let a = Copy::new();
    signed_in(&a, &["sync", "new-invite"]);
    let ours = json(&a.ok(&["sync", "chain", "list", "--json"]))["chain"].clone();
    let name = json(&signed_in(&a, &["sync", "account"]))["name"]
        .as_str()
        .unwrap()
        .to_string();
    let run = |args: &[&str], prf: Option<&str>| {
        let mut c = a.cmd(args);
        c.env("DATUM_SYNC_PKARR", &relay.url).stdin(Stdio::null());
        if let Some(prf) = prf {
            c.env("DATUM_ACCOUNT", prf);
        }
        let out = c.output().unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "`datum {}`: {err}", args.join(" "));
        String::from_utf8(out.stdout).unwrap()
    };

    // Signed in as `sync login` leaves it, with no list on the relay.
    keep(&a);
    let status = run(&["sync", "status"], None);
    assert!(status.contains("the relay holds no chain list"), "{status}");
    assert!(status.contains("Renew with passkey"), "{status}");

    // A record another device signed six days ago, of another chain.
    let keys = account_keys(&[7; 32]);
    let other = account::Listed {
        chain: "01kbother".into(),
        db: "other".into(),
        members: vec!["09".repeat(32)],
        vault: None,
        pages: 0,
    };
    let six_days_ago = now_timestamp().as_microsecond() as u64 - 6 * 86_400_000_000;
    let r = account::Record {
        relay: None,
        chains: vec![other],
    };
    let old = account::publish(&r, &keys.sign, &keys.seal, six_days_ago).unwrap();
    let old = data_encoding::HEXLOWER.decode(old.as_bytes()).unwrap();
    relay.put(&name, old.clone());

    // Without the PRF output it reads the relay and puts nothing.
    let said = json(&run(&["sync", "account", "--renew"], None))["renew"].clone();
    let said = said.as_str().unwrap();
    assert!(said.contains("lapses "), "{said}");
    assert!(said.contains("only your passkey renews it"), "{said}");
    assert_eq!(relay.held(&name), Some(old.clone()));
    assert!(relay.asked().iter().all(|r| r.starts_with("GET")));
    let status = run(&["sync", "status"], None);
    assert!(
        status.contains("chain list on the relay lapses "),
        "{status}"
    );

    // With it: signed again, newer, and both chains listed.
    let said = json(&run(&["sync", "account", "--renew"], Some(PRF)))["renew"].clone();
    assert!(said.as_str().unwrap().contains("re-signed"), "{said}");
    let new = relay.held(&name).unwrap();
    assert!(pkarr::seq(&new) > pkarr::seq(&old) + 5 * 86_400_000_000);
    let read = account::open(
        &data_encoding::HEXLOWER.encode(&new),
        &account::public(&keys.sign),
        &keys.seal,
    )
    .unwrap();
    let listed: Vec<_> = read.chains.iter().map(|c| c.chain.as_str()).collect();
    assert_eq!(listed, [ours.as_str().unwrap(), "01kbother"]);
    let status = run(&["sync", "status"], Some(PRF));
    assert!(status.contains("re-signs it daily"), "{status}");

    // A list that does not open here is never written over: its chains
    // would be dropped from the union.
    relay.put(&name, Vec::new());
    let out = a
        .cmd(&["sync", "account", "--renew"])
        .env("DATUM_SYNC_PKARR", &relay.url)
        .env("DATUM_ACCOUNT", PRF)
        .output()
        .unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("does not open here"), "{err}");
    assert_eq!(relay.held(&name), Some(Vec::new()));
}

/// datum's own relay and n0's (da-7rvvleun): a renewal puts the chain list
/// on each, so it lapses a year on; with either unreachable it still goes to
/// the other and is read from it; and of two lists, the newer is read,
/// whichever relay holds it.
#[test]
fn the_chain_list_goes_to_both_relays_and_either_one_serves() {
    use crate::common::pkarr;
    use datum_core::db::{account, chain::account_keys};
    let (ours, n0) = (pkarr::Relay::start(), pkarr::Relay::start());
    // The discard port, where nothing listens.
    let down = "http://127.0.0.1:9/pkarr";
    let a = Copy::new();
    signed_in(&a, &["sync", "new-invite"]);
    let name = json(&signed_in(&a, &["sync", "account"]))["name"]
        .as_str()
        .unwrap()
        .to_string();
    let renew = |ours: &str, n0: &str| {
        let out = a
            .cmd(&["sync", "account", "--renew"])
            // The date it prints is the reader's, and is taken from a UTC one below.
            .env("TZ", "UTC")
            .env("DATUM_SYNC_PKARR", format!("{ours}#365,{n0}"))
            .env("DATUM_ACCOUNT", PRF)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{ours}, {n0}: {err}");
        let said = json(&String::from_utf8(out.stdout).unwrap())["renew"].clone();
        let at = said.as_str().unwrap().split("lapses ").nth(1).unwrap()[..10].to_string();
        let at: jiff::civil::Date = at.parse().unwrap();
        (at - jiff::tz::Offset::UTC.to_datetime(now_timestamp()).date()).get_days()
    };
    let keys = account_keys(&[7; 32]);
    // A list of `chain` signed at `at`, as another device of the account's.
    let list = |chain: &str, at: u64| {
        let r = account::Record {
            relay: None,
            chains: vec![account::Listed {
                chain: chain.into(),
                db: "other".into(),
                members: vec!["09".repeat(32)],
                vault: None,
                pages: 0,
            }],
        };
        let hex = account::publish(&r, &keys.sign, &keys.seal, at).unwrap();
        data_encoding::HEXLOWER.decode(hex.as_bytes()).unwrap()
    };
    let lists = |body: Vec<u8>| -> Vec<String> {
        let hex = data_encoding::HEXLOWER.encode(&body);
        let r = account::open(&hex, &account::public(&keys.sign), &keys.seal).unwrap();
        r.chains.into_iter().map(|c| c.chain).collect()
    };
    let now = now_timestamp().as_microsecond() as u64;

    // Both up: each holds it, and it lapses a year on, ours's horizon.
    assert!(renew(&ours.url, &n0.url) >= 364);
    assert!(ours.held(&name).is_some());
    assert_eq!(ours.held(&name), n0.held(&name));

    // Ours down: n0's list is read, and the renewal goes to n0's alone,
    // lapsing a week on.
    n0.put(&name, list("01kbfromn0", now - 1));
    assert!(renew(down, &n0.url) <= 7);
    assert!(lists(n0.held(&name).unwrap()).contains(&"01kbfromn0".into()));
    assert!(!lists(ours.held(&name).unwrap()).contains(&"01kbfromn0".into()));

    // n0's down: ours's list is read, and the renewal goes to ours.
    ours.put(&name, list("01kbfromours", now - 1));
    assert!(renew(&ours.url, down) >= 364);
    assert!(lists(ours.held(&name).unwrap()).contains(&"01kbfromours".into()));

    // Both up, n0's holding the newer list: it is the one read.
    let at = pkarr::seq(&ours.held(&name).unwrap()) + 1;
    ours.put(&name, list("01kbolder", at - 2));
    n0.put(&name, list("01kbnewer", at));
    renew(&ours.url, &n0.url);
    let read = lists(ours.held(&name).unwrap());
    assert!(read.contains(&"01kbnewer".into()), "{read:?}");
    assert!(!read.contains(&"01kbolder".into()), "{read:?}");
}

/// A chain's devices on the account's pages, and its vault on its record
/// (da_buol0ko5): a device signed in with no member online reads both at the
/// sign-in, keeps them on its pending join, and says them, with what reaches
/// the vault from here, or that it waits where there is none.
#[test]
fn a_device_signed_in_lists_the_chains_devices_and_vault_with_no_member_online() {
    let (a, b) = (Copy::new(), Copy::new());
    signed_in(&a, &["sync", "new-invite"]);
    a.ok(&["sync", "chain", "rename", "the laptop"]);
    let agent = [
        "sync", "chain", "agent", "--level", "write", "--label", "bot",
    ];
    signed_in(&a, &agent);
    let chain = json(&a.ok(&["sync", "chain", "list", "--json"]))["chain"].clone();
    let about = serde_json::json!({"chain": chain, "from": "your account"}).to_string();
    b.ok(&["sync", "pending-join", "--hold", "t", "--about", &about]);

    // What b reads of a's record and pages, signed in, a offline.
    let read_at_sign_in = || {
        let made = json(&signed_in(&a, &["sync", "account", "--record"]));
        let pages = made["pages"].as_array().unwrap().clone();
        let body = made["body"].as_str().unwrap();
        let read = json(&signed_in(&b, &["sync", "account", "--read", body]));
        let listed = read["listed"][0].clone();
        let names: Vec<_> = pages.iter().map(|p| p["name"].clone()).collect();
        assert_eq!(listed["pages"], serde_json::json!(names), "{read}");
        let bodies: Vec<_> = pages.iter().map(|p| p["body"].clone()).collect();
        let given = serde_json::json!({"chain": chain, "vault": listed["vault"], "pages": bodies});
        signed_in(&b, &["sync", "account", "--devices", &given.to_string()]);
        let status = json(&b.ok(&["sync", "status", "--json"]));
        let said = b.ok(&["sync", "status"]);
        (
            listed["vault"].clone(),
            status["pending_join"].clone(),
            said,
        )
    };

    // No vault: every device, labeled, and the wait.
    let (vault, join, said) = read_at_sign_in();
    assert!(vault.is_null(), "{vault}");
    let devices: Vec<(&str, &str)> = join["devices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| (d["label"].as_str().unwrap(), d["kind"].as_str().unwrap()))
        .collect();
    assert_eq!(devices, [("the laptop", "member"), ("bot", "agent")]);
    assert!(said.contains("waiting for its first sync"), "{said}");
    assert!(!said.contains("waiting for a device to admit"), "{said}");
    assert!(said.contains("the laptop, bot (agent)"), "{said}");
    assert!(!said.contains("sync vault"), "{said}");

    // A vault in a's Dropbox: this device is told to connect its own grant.
    let grant = r#"{"store":"dropbox","client_id":"k","refresh_token":"R","account_id":"dbid:a","scope":"s"}"#;
    a.ok_in(&["sync", "vault", "keep"], grant);
    let (vault, join, said) = read_at_sign_in();
    assert_eq!(vault, "dropbox");
    assert_eq!(join["vault"], "dropbox");
    assert_eq!(join["devices"].as_array().unwrap().len(), 2);
    assert!(said.contains("datum sync vault connect dropbox"), "{said}");

    // Only the PRF output opens the pages: what a device keeps does not.
    keep(&b);
    let given = serde_json::json!({"chain": chain, "pages": []}).to_string();
    let why = b.fails(&["sync", "account", "--devices", &given], "");
    assert!(why.contains("needs your passkey"), "{why}");
}

/// A copy's commands reach no real pkarr relay unless a test names one
/// (da_pvx4o1wo).
#[test]
fn a_fresh_copy_names_a_loopback_pkarr_relay() {
    let c = Copy::new().cmd(&["sync"]);
    let relay = c.get_envs().find(|(k, _)| *k == "DATUM_SYNC_PKARR");
    let relay = relay.and_then(|(_, v)| v?.to_str()).unwrap_or_default();
    assert!(relay.starts_with("http://127.0.0.1:"), "{relay:?}");
}

/// The account door (da_ir81dq4s, docs/sync-vault.md §1.8): a device signed in
/// by passkey, holding only a pending join, reads the vault's bundles with the
/// member that pushed them offline, and admits itself by the account key
/// (da_6t1l0ltg): its entry reaches the member, whose fold takes it.
#[test]
fn a_device_signed_in_reads_the_vault_through_the_account_door_and_admits_itself() {
    let (a, b, lost) = (Copy::new(), Copy::new(), Copy::new());
    let admits = |by: &Copy, who: &Copy, label: &str| {
        let invite = json(&signed_in(by, &["sync", "new-invite"]));
        let hello = ["sync", "handshake", &who.id(), "--label", label];
        let with = [
            "--addr",
            "{}",
            "--invite",
            invite["secret"].as_str().unwrap(),
        ];
        by.ok(&[&hello[..], &with, &["--chain", ""]].concat());
    };
    admits(&a, &lost, "lost");
    a.ok(&["occur", "coffee", "-y"]);
    let dir = tempfile::tempdir().unwrap();
    let grant = serde_json::json!({"store": "local", "path": dir.path()}).to_string();
    a.ok_in(&["sync", "vault", "keep"], &grant);
    signed_in(&a, &["sync", "vault", "pin"]);
    let pushed = a.cmd(&["sync"]).output().unwrap();
    let said = String::from_utf8_lossy(&pushed.stdout);
    assert!(
        said.contains("bundle(s) put") && !said.contains(" 0 bundle(s) put"),
        "{said}"
    );
    // `a` serves no session from here on, only pushing to the vault: `b`
    // holds its pending join and the pages.
    let chain = json(&a.ok(&["sync", "chain", "list", "--json"]))["chain"].clone();
    let about = serde_json::json!({"chain": chain, "from": "your account"}).to_string();
    b.ok(&["sync", "pending-join", "--hold", "t", "--about", &about]);
    let made = json(&signed_in(&a, &["sync", "account", "--record"]));
    let bodies: Vec<_> = (made["pages"].as_array().unwrap().iter())
        .map(|p| p["body"].clone())
        .collect();
    let given = serde_json::json!({"chain": chain, "vault": "local", "pages": bodies});
    signed_in(&b, &["sync", "account", "--devices", &given.to_string()]);
    b.ok_in(&["sync", "vault", "keep"], &grant);
    assert!(files(dir.path())
        .iter()
        .any(|p| p.starts_with(dir.path().join("doors"))));

    // Without the passkey it waits, and reads nothing.
    let sync = |prf: Option<&str>| {
        let mut c = b.cmd(&["sync"]);
        c.env("DATUM_SYNC_DIAL_TIMEOUT_S", "1");
        if let Some(prf) = prf {
            c.env("DATUM_ACCOUNT", prf);
        }
        String::from_utf8_lossy(&c.output().unwrap().stdout).into_owned()
    };
    let said = sync(None);
    assert!(said.contains("your passkey"), "{said}");
    assert!(!b.has("coffee"));

    // With it, the door opens: a's coffee, and b admits itself, a full member.
    let said = sync(Some(PRF));
    assert!(!said.contains("a member to admit this copy"), "{said}");
    assert!(b.has("coffee"), "{said}");
    // Another account's passkey opens nothing.
    let other = Copy::new();
    other.ok(&["sync", "pending-join", "--hold", "t", "--about", &about]);
    other.ok_in(&["sync", "vault", "keep"], &grant);
    let mut c = other.cmd(&["sync"]);
    c.env("DATUM_SYNC_DIAL_TIMEOUT_S", "1")
        .env("DATUM_ACCOUNT", "08".repeat(32));
    drop(c.output().unwrap());
    assert!(!other.has("coffee"));
    // The admission came before the data (da_yxjrlgek): b's own first op was
    // held before any entry's.
    let first = |of: &str| -> i64 {
        b.query(&format!("SELECT MIN(rowid) FROM ops WHERE {of}"))
            .parse()
            .unwrap()
    };
    let own = first(&format!("endpoint = '{}'", b.id()));
    assert!(own < first("hid != '~chain'"), "{own}");

    // A copy whose join holds the pages but no vault of the account's
    // sign-in (as a code's restore holds none) reads, and admits nothing:
    // it writes nothing, saying so.
    let stray = Copy::new();
    stray.ok(&["sync", "pending-join", "--hold", "t", "--about", &about]);
    let pages = serde_json::json!({"chain": chain, "pages": bodies});
    signed_in(
        &stray,
        &["sync", "account", "--devices", &pages.to_string()],
    );
    stray.ok_in(&["sync", "vault", "keep"], &grant);
    let mut c = stray.cmd(&["sync"]);
    c.env("DATUM_SYNC_DIAL_TIMEOUT_S", "1")
        .env("DATUM_ACCOUNT", PRF);
    drop(c.output().unwrap());
    assert!(stray.has("coffee"));
    let why = stray.fails(&["occur", "tea", "-y"], "");
    assert!(why.contains("not admitted"), "{why}");
    // Nor once its pending join is gone with no admit: it still holds a
    // chain no member admitted it to (da_tqiuofrz). The words name the ways
    // out, and leaving the chain is one.
    stray.ok(&["sync", "pending-join", "--clear"]);
    let why = stray.fails(&["occur", "tea", "-y"], "");
    assert!(why.contains("not admitted"), "{why}");
    assert!(
        why.contains("sync login") && why.contains("chain leave --force"),
        "{why}"
    );
    stray.ok(&["sync", "chain", "leave", "--force"]);
    stray.ok(&["occur", "tea", "-y"]);
    assert!(stray.has("tea") && stray.has("coffee"));

    // A full member at once, no other device having been online: it invites
    // and admits d, and expels `lost`, which a admitted.
    let d = Copy::new();
    admits(&b, &d, "d");
    signed_in(&b, &["sync", "chain", "expel", &lost.id()]);

    // b writes, and a, back, holds it: its fold takes b's admission.
    b.ok(&["occur", "tea", "-y"]);
    let said = sync(Some(PRF));
    assert!(said.contains("bundle(s) put"), "{said}");
    drop(a.cmd(&["sync"]).output().unwrap());
    assert!(a.has("tea"));
    let list = json(&a.ok(&["sync", "chain", "list", "--json"]));
    let me = b.id();
    let m = (list["members"].as_array().unwrap().iter()).find(|m| m["endpoint"] == me.as_str());
    let m = m.unwrap_or_else(|| panic!("{list}"));
    assert_eq!(
        (&m["via"], &m["role"]),
        (&"account".into(), &"member".into()),
        "a full member on a's copy too: {m}"
    );
    // a's push sealed b the names key: its next entry reaches b, no passkey.
    a.ok(&["occur", "juice", "-y"]);
    drop(a.cmd(&["sync"]).output().unwrap());
    let said = sync(None);
    assert!(b.has("juice"), "{said}");

    // The account rotated: a new passkey's key added, the old removed. a's
    // fold voids b's admission, and the vault's next key is sealed past b,
    // whose old passkey opens nothing new; the new passkey admits it again.
    let prf2 = "09".repeat(32);
    let key2 = json(&signed_in_as(&prf2, &a, &["sync", "account"]))["key"].clone();
    let add = serde_json::json!({ "account": key2 }).to_string();
    signed_in(&a, &["sync", "admin", "add", &add]);
    // Removing the old key undoes b's expel of `lost`: refused, naming it, until a
    // expels it too.
    let out = (a.cmd(&["sync", "admin", "remove", KEY]))
        .env("DATUM_ACCOUNT", &prf2)
        .output()
        .unwrap();
    let why = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && why.contains("would bring back lost (expelled 20"),
        "{why}"
    );
    signed_in(&a, &["sync", "chain", "expel", &lost.id()]);
    // It names what it drops first: b, and d, which b invited.
    let said = signed_in_as(&prf2, &a, &["sync", "admin", "remove", KEY]);
    let (drops, done) = said.split_once('\n').unwrap();
    let label = m["label"].as_str().unwrap();
    for who in [label, "d"] {
        assert!(drops.contains(&format!("{who} (admitted 20")), "{said}");
    }
    assert!(
        !drops.contains("lost") && done.contains("removed"),
        "{said}"
    );
    let members = |c: &Copy| json(&c.ok(&["sync", "chain", "list", "--json"]))["members"].clone();
    let left = members(&a).to_string();
    assert!(!left.contains(&me) && !left.contains(&d.id()), "{left}");
    a.ok(&["occur", "milk", "-y"]);
    drop(a.cmd(&["sync"]).output().unwrap());
    let said = sync(Some(PRF));
    assert!(!b.has("milk"), "{said}");
    let said = sync(Some(&prf2));
    assert!(b.has("milk"), "{said}");
    b.ok(&["occur", "cocoa", "-y"]);
    let said = said + &sync(Some(&prf2));
    drop(a.cmd(&["sync"]).output().unwrap());
    assert!(a.has("cocoa"), "{said}");
}

/// Every file under `dir`, by path.
fn files(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut all: Vec<_> = (std::fs::read_dir(dir).unwrap().flatten())
        .flat_map(|e| match e.path() {
            p if p.is_dir() => files(&p),
            p => vec![p],
        })
        .collect();
    all.sort();
    all
}

/// A join of the account's chain that a member refused, or whose invite expired, holds nothing: signing in
/// again joins the chain afresh, into the database that join was in (da_xn25dqg6).
#[test]
fn a_refused_or_expired_account_join_is_joined_again_at_the_next_sign_in() {
    let (a, b) = (Copy::new(), Copy::new());
    signed_in(&a, &["sync", "new-invite"]);
    let chain = json(&a.ok(&["sync", "chain", "list", "--json"]))["chain"].clone();
    let made = json(&signed_in(&a, &["sync", "account", "--record"]));
    let body = made["body"].as_str().unwrap();
    let joins = || json(&signed_in(&b, &["sync", "account", "--read", body]));
    let db = joins()["joins"][0]["db"].clone();
    // The join is in the database the record names, which b writes in while it waits, as a passkey's
    // device may (da_6t1l0ltg): it is still the join's.
    let db = db.as_str().unwrap();
    b.ok(&["--db", db, "occur", "tea", "-y", "-t", "10:00"]);
    let pending = |about: serde_json::Value| {
        b.ok(&[
            "--db",
            db,
            "sync",
            "pending-join",
            "--hold",
            "t",
            "--about",
            &about.to_string(),
        ])
    };
    // Waiting, it is held: nothing to join.
    pending(serde_json::json!({"chain": chain}));
    assert_eq!(joins()["joins"], serde_json::json!([]));
    assert_eq!(joins()["listed"][0]["here"], db);
    // Refused by a member: joined again, in the same database.
    b.ok(&[
        "--db",
        db,
        "sync",
        "pending-join",
        "--refused",
        "invite expired",
    ]);
    let read = joins();
    assert_eq!(read["joins"][0]["chain"], chain, "{read}");
    assert_eq!(read["joins"][0]["db"], db, "{read}");
    assert!(read["listed"][0]["here"].is_null(), "{read}");
    // Its invite expired, no member having said so: the same.
    pending(serde_json::json!({"chain": chain, "expires": 1}));
    assert_eq!(joins()["joins"][0]["db"], db);
}

/// da_q2f4gdiq (vividn, 2026-12-17: «You sign, you get the list of devices
/// from the relay, and then you're in»): the chain's maker offline, two
/// devices each sign in by passkey alone, read the device list from the
/// relay and the vault, and admit themselves; each then signs the account's
/// pages again, so the second lists the first, and a renewal by one that has
/// not heard of the other drops it not. The maker, back, folds both.
#[test]
fn passkey_devices_join_with_the_maker_offline_and_list_each_other() {
    use crate::common::pkarr;
    use datum_core::db::{account, chain::account_keys};
    let relay = pkarr::Relay::start();
    let (a, b, c) = (Copy::new(), Copy::new(), Copy::new());
    let run = |who: &Copy, args: &[&str], prf: Option<&str>| {
        let mut cmd = who.cmd(args);
        cmd.env("DATUM_SYNC_PKARR", &relay.url)
            .env("DATUM_SYNC_DIAL_TIMEOUT_S", "1")
            .stdin(Stdio::null());
        if let Some(prf) = prf {
            cmd.env("DATUM_ACCOUNT", prf);
        }
        let out = cmd.output().unwrap();
        let said = String::from_utf8_lossy(&out.stdout).into_owned();
        said + &String::from_utf8_lossy(&out.stderr)
    };
    signed_in(&a, &["sync", "new-invite"]);
    a.ok(&["occur", "coffee", "-y"]);
    let dir = tempfile::tempdir().unwrap();
    let grant = serde_json::json!({"store": "local", "path": dir.path()}).to_string();
    a.ok_in(&["sync", "vault", "keep"], &grant);
    signed_in(&a, &["sync", "vault", "pin"]);
    run(&a, &["sync"], None);
    let said = run(&a, &["sync", "account", "--renew"], Some(PRF));
    assert!(said.contains("re-signed"), "{said}");
    let chain = json(&a.ok(&["sync", "chain", "list", "--json"]))["chain"].clone();
    let name = json(&signed_in(&a, &["sync", "account"]))["name"]
        .as_str()
        .unwrap()
        .to_string();
    let hexed = |b: Vec<u8>| data_encoding::HEXLOWER.encode(&b);

    // The devices the relay's pages list, as a sign-in reads them.
    let keys = account_keys(&[7; 32]);
    let on_relay = || -> Vec<String> {
        let body = hexed(relay.held(&name).unwrap());
        let r = account::open(&body, &account::public(&keys.sign), &keys.seal).unwrap();
        let c = r.chains.iter().find(|c| c.chain == chain).unwrap();
        (0..c.pages)
            .flat_map(|n| {
                let key = account::public(&account::page_key(&[7; 32], &c.chain, n));
                let page = hexed(relay.held(&account::z32(&key)).unwrap());
                account::open_page(&page, &[7; 32], &keys.seal, &c.chain, n).unwrap()
            })
            .map(|d| d.id)
            .collect()
    };
    assert_eq!(on_relay(), [a.id()]);

    // A sign-in as datum.day's and `sync login`'s: the record and pages
    // from the relay, kept on the pending join; then the vault's grant.
    let sign_in = |who: &Copy| {
        let about = serde_json::json!({"chain": chain, "from": "your account"}).to_string();
        who.ok(&["sync", "pending-join", "--hold", "t", "--about", &about]);
        let body = hexed(relay.held(&name).unwrap());
        let read = json(&signed_in(who, &["sync", "account", "--read", &body]));
        let listed = &read["listed"][0];
        let pages: Vec<_> = (listed["pages"].as_array().unwrap().iter())
            .map(|n| hexed(relay.held(n.as_str().unwrap()).unwrap()))
            .collect();
        let given = serde_json::json!({"chain": chain, "vault": listed["vault"], "pages": pages});
        signed_in(who, &["sync", "account", "--devices", &given.to_string()]);
        who.ok_in(&["sync", "vault", "keep"], &grant);
        let join = json(&who.ok(&["sync", "status", "--json"]))["pending_join"].clone();
        (join["devices"].as_array().unwrap().iter())
            .map(|d| d["id"].as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    };

    // b signs in, admits itself through the vault, and is on the pages.
    assert_eq!(sign_in(&b), [a.id()]);
    let said = run(&b, &["sync"], Some(PRF));
    assert!(b.has("coffee"), "{said}");
    assert!(said.contains("re-signed"), "{said}");
    assert_eq!(on_relay(), [a.id(), b.id()]);
    b.ok(&["occur", "tea", "-y"]);
    let said = run(&b, &["sync"], Some(PRF));
    assert!(said.contains("bundle(s) put"), "{said}");

    // c signs in and lists b: the case on live (C's list empty).
    assert_eq!(sign_in(&c), [a.id(), b.id()]);
    let said = run(&c, &["sync"], Some(PRF));
    assert!(c.has("tea") && c.has("coffee"), "{said}");
    assert_eq!(on_relay(), [a.id(), b.id(), c.id()]);
    c.ok(&["occur", "juice", "-y"]);
    run(&c, &["sync"], Some(PRF));

    // b renews, its fold not holding c yet: c stays listed.
    assert!(!b.has("juice"));
    let said = run(&b, &["sync", "account", "--renew"], Some(PRF));
    assert!(said.contains("re-signed"), "{said}");
    assert_eq!(on_relay(), [a.id(), b.id(), c.id()]);

    // A page no relay answers for leaves the list as the relay holds it,
    // never signed short of the devices it could not read (vremya, #2663).
    let page0 = account::page_key(&[7; 32], chain.as_str().unwrap(), 0);
    let page0 = account::z32(&account::public(&page0));
    relay.fail(&page0, true);
    let said = run(&b, &["sync", "account", "--renew"], Some(PRF));
    assert!(said.contains("left as it is"), "{said}");
    relay.fail(&page0, false);
    assert_eq!(on_relay(), [a.id(), b.id(), c.id()]);

    // a, back, folds both admissions and holds both entries.
    let said = run(&a, &["sync"], None);
    assert!(a.has("tea") && a.has("juice"), "{said}");
    let list = json(&a.ok(&["sync", "chain", "list", "--json"]));
    for who in [&b, &c] {
        let me = who.id();
        let m = (list["members"].as_array().unwrap().iter())
            .find(|m| m["endpoint"] == me.as_str())
            .unwrap_or_else(|| panic!("{list}"));
        assert_eq!(
            (&m["via"], &m["role"]),
            (&"account".into(), &"member".into()),
            "{m}"
        );
    }
    let said = a.ok(&["sync", "check"]);
    assert!(said.contains("0 errors"), "{said}");
    run(&a, &["sync", "account", "--renew"], Some(PRF));
    assert_eq!(on_relay(), [a.id(), b.id(), c.id()]);
}
