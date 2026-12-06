//! `datum sync vault …` (da-ogywr, da-yvq9g): the sync vault's store as
//! this copy connected it, Dropbox's app folder or an S3-compatible bucket
//! (docs/sync-vault.md §3). Its grant is kept in the database
//! (`Db::vault_store`), on this device alone: the chain carries it sealed
//! only once a later bead builds that (§3.4). Nothing here prints a secret
//! but the hidden `forget` and `grant`, which hand datum.day the grant to
//! revoke and to reach the store with.
//!
//! The vault joins Easy Sync here (da-zi3ix, §1.6): [`beside`] runs its
//! exchange beside `sync run` and the daemon, bare `datum sync` runs one, and
//! the hidden `apply` and `push --stdout` are datum.day's, whose leader does
//! the HTTP ([`datum_sync::vault::channel`]). `sync status` says the last.

use std::io::Read;

use anyhow::{anyhow, ensure, Result};
use datum_core::db::Db;
use datum_sync::vault::channel;
use serde_json::{json, Value};

use crate::args::{ShowFlag, SyncVaultAct};

pub(super) fn run(db: &Db, act: SyncVaultAct) -> Result<()> {
    match act {
        SyncVaultAct::Status { show } => {
            let kept = db.vault_store()?;
            match show == ShowFlag::Json {
                true => println!("{}", shown(kept.as_ref())),
                false => println!("{}", said(kept.as_ref())),
            }
        }
        SyncVaultAct::Keep => {
            let mut text = String::new();
            std::io::stdin().read_to_string(&mut text)?;
            let mut grant: Value = serde_json::from_str(text.trim())?;
            let has = |keys: &[&str]| {
                (keys.iter()).all(|k| grant[k].as_str().is_some_and(|s| !s.is_empty()))
            };
            // A directory two copies share is a store too: the tests' (da-zi3ix).
            // An S3 grant as another copy keeps it, so two copies can share a
            // bucket until the chain carries grants (§3.4; vremya, #2391).
            let s3 = [
                "endpoint",
                "region",
                "bucket",
                "access_key_id",
                "secret_access_key",
            ];
            ensure!(
                (grant["store"] == "dropbox" && has(&["client_id", "refresh_token"]))
                    || (grant["store"] == "s3" && has(&s3) && grant["prefix"].is_string())
                    || (grant["store"] == "local" && has(&["path"])),
                "not a store's grant: {{\"store\": \"dropbox\", \"client_id\", \"refresh_token\", …}}"
            );
            // A names key carried by hand is the folder's: refused unless it
            // reads, never replaced, and kept lowercase (vremya, #2391).
            channel::check_names_key(&mut grant)?;
            grant["connected"] = chrono::Utc::now().to_rfc3339().into();
            db.vault_store_keep(&grant)?;
            println!("{}", shown(Some(&grant)));
        }
        SyncVaultAct::Forget => println!("{}", db.vault_store_forget()?.unwrap_or(Value::Null)),
        SyncVaultAct::Grant => {
            let mut kept = db.vault_store()?;
            if let Some(k) = kept.as_mut() {
                channel::names_key(db, k)?;
            }
            println!("{}", kept.unwrap_or(Value::Null))
        }
        SyncVaultAct::Apply | SyncVaultAct::Push => {
            let mut kept = db
                .vault_store()?
                .ok_or_else(|| anyhow!("no vault connected"))?;
            let names = channel::names_key(db, &mut kept)?;
            let mut text = String::new();
            std::io::stdin().read_to_string(&mut text)?;
            let given = channel::Given::read(&serde_json::from_str(&text)?)?;
            let out = match act {
                SyncVaultAct::Apply => channel::apply_given(db, &given, names)?,
                _ => channel::push_given(db, &given, names)?,
            };
            println!("{out}");
        }
        #[cfg(feature = "net")]
        SyncVaultAct::Connect(crate::args::VaultConnect::Dropbox { app_key }) => {
            dropbox::connect(db, app_key)?
        }
        #[cfg(feature = "net")]
        SyncVaultAct::Connect(crate::args::VaultConnect::S3 {
            endpoint,
            bucket,
            region,
            prefix,
            access_key_id,
        }) => s3::connect(db, &endpoint, &bucket, region, prefix, access_key_id)?,
        #[cfg(feature = "net")]
        SyncVaultAct::Disconnect => match db.vault_store()? {
            Some(kept) if kept["store"] == "s3" => s3::disconnect(db, &kept)?,
            _ => dropbox::disconnect(db)?,
        },
        #[cfg(not(feature = "net"))]
        SyncVaultAct::Connect(_) | SyncVaultAct::Disconnect => {
            anyhow::bail!("the vault's store is reached over the network, which this build has not: datum.day connects it from Sync")
        }
    }
    Ok(())
}

/// The vault's last exchange as `sync status --json` carries it: when it
/// last pulled and pushed, what it waits on, why it failed. Null with no
/// store kept and no exchange.
pub(super) fn status_json(db: &Db) -> Result<Value> {
    let kept = db.vault_store()?;
    let noted = db.vault_noted()?;
    if kept.is_none() && noted.is_none() {
        return Ok(Value::Null);
    }
    let mut v = noted.unwrap_or_else(|| json!({}));
    v["store"] = kept.map_or(Value::Null, |k| k["store"].clone());
    if v["store"].is_null() {
        v["waits"] = json!(["the account holder's Allow (`datum sync vault connect`)"]);
    }
    Ok(v)
}

/// `sync status`'s line for the vault, if there is one to say.
pub(super) fn status_line(db: &Db) -> Result<Option<String>> {
    let v = status_json(db)?;
    if v.is_null() {
        return Ok(None);
    }
    let at = |k: &str| match v[k].as_str() {
        Some(t) => datum_core::time::on_readers_clock(t, "%Y-%m-%d %H:%M"),
        None => "never".into(),
    };
    let mut line = format!(
        "vault: last pulled {}, pushed {}",
        at("pulled"),
        at("pushed")
    );
    let waits: Vec<&str> = (v["waits"].as_array().into_iter().flatten())
        .filter_map(Value::as_str)
        .collect();
    if !waits.is_empty() {
        line.push_str(&format!("; waits for {}", waits.join(", ")));
    }
    if let Some(e) = v["error"].as_str() {
        line.push_str(&format!("; its last exchange failed: {e}"));
    }
    Ok(Some(line))
}

/// Bare `datum sync`'s exchange, after its sessions: its line, if it ran.
#[cfg(feature = "net")]
pub(super) fn now(db: &Db) -> Result<Option<String>> {
    Ok(channel::exchange_kept(db)?.map(|x| x.line()))
}

/// How often [`beside`] pulls when nothing was written here.
#[cfg(feature = "net")]
fn every() -> std::time::Duration {
    let ms = std::env::var("DATUM_SYNC_VAULT_EVERY_MS")
        .ok()
        .and_then(|v| v.parse().ok());
    std::time::Duration::from_millis(ms.unwrap_or(60_000))
}

/// `run` with the vault exchanged beside it, on a thread of its own with a
/// handle of its own on `path`: at once, then each [`every`], and within
/// half a second of a change to this copy's vector, a write to push. Not
/// while a `join` or `invite` holds the database. It ends with `run`.
#[cfg(feature = "net")]
pub(super) fn beside<T>(path: Option<std::path::PathBuf>, run: impl FnOnce() -> T) -> T {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};
    let Some(path) = path else { return run() };
    let stop = std::sync::Arc::new(AtomicBool::new(false));
    let stopped = stop.clone();
    let thread = std::thread::spawn(move || {
        datum_core::db::set_client_source(|| crate::config::client_id().ok());
        datum_core::db::set_device_source(|| crate::config::device_key().ok());
        let Ok(db) = Db::open(&path.to_string_lossy()) else {
            return;
        };
        let mut last: Option<(Instant, std::collections::BTreeMap<String, i64>)> = None;
        while !stopped.load(Ordering::SeqCst) {
            let vector = db.sync_vector().unwrap_or_default();
            let due = last
                .as_ref()
                .is_none_or(|(at, v)| at.elapsed() >= every() || *v != vector);
            if due && !super::sync_daemon::in_first_sync(&path) {
                match channel::exchange_kept(&db) {
                    Ok(Some(x)) if x.moved() => println!("{} {}", stamp(), x.line()),
                    Ok(_) => {}
                    Err(e) => eprintln!("{} the vault: {e:#}", stamp()),
                }
                last = Some((Instant::now(), db.sync_vector().unwrap_or_default()));
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    });
    let out = run();
    stop.store(true, Ordering::SeqCst);
    let _ = thread.join();
    out
}

#[cfg(feature = "net")]
fn stamp() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

/// The store kept, as `--json` says it: never its secret.
fn shown(kept: Option<&Value>) -> Value {
    match kept {
        None => json!({"store": null}),
        Some(k) if k["store"] == "s3" => json!({
            "store": "s3", "endpoint": k["endpoint"], "region": k["region"],
            "bucket": k["bucket"], "prefix": k["prefix"],
            "access_key_id": k["access_key_id"], "connected": k["connected"],
        }),
        Some(k) => json!({
            "store": k["store"], "account_id": k["account_id"],
            "scope": k["scope"], "connected": k["connected"],
        }),
    }
}

fn said(kept: Option<&Value>) -> String {
    let Some(k) = kept else {
        return "no vault connected: `datum sync vault connect dropbox` connects Dropbox's app folder, `connect s3` a bucket".into();
    };
    let s = |key: &str| k[key].as_str().unwrap_or_default();
    let mut words = match k["store"].as_str() {
        Some("dropbox") => "the vault: Dropbox's app folder".to_string(),
        Some("s3") => {
            let under = match s("prefix") {
                "" => String::new(),
                p => format!(", under {p}"),
            };
            format!(
                "the vault: S3 bucket {} at {}{under}, key {}",
                s("bucket"),
                s("endpoint"),
                s("access_key_id")
            )
        }
        other => format!("the vault: {}", other.unwrap_or("a store")),
    };
    if let Some(a) = k["account_id"].as_str().filter(|a| !a.is_empty()) {
        words.push_str(&format!(", account {a}"));
    }
    if let Some(at) = k["connected"].as_str() {
        words.push_str(&format!(
            ", connected {}",
            datum_core::time::on_readers_clock(at, "%Y-%m-%d %H:%M")
        ));
    }
    words + ". Its grant is kept in this database on this device alone"
}

#[cfg(feature = "net")]
mod dropbox {
    use std::io::{BufRead, IsTerminal};

    use anyhow::{bail, Context, Result};
    use datum_core::db::Db;
    use datum_sync::vault::dropbox::{self, DropboxStore, Grant, Hosts, Pkce};
    use datum_sync::vault::{VaultError, VaultStore};
    use serde_json::Value;

    /// Where the app key comes from when `--app-key` does not say: it is
    /// configuration, the app's own (docs/sync-vault.md §3.1), never code's.
    const APP_KEY: &str = "DATUM_DROPBOX_APP_KEY";

    /// The Allow screen by paste (§3.2): its link, the code Dropbox shows,
    /// exchanged by PKCE for an offline grant; the folder listed once to see
    /// the grant reaches it, then kept. A grant kept before is revoked.
    pub(super) fn connect(db: &Db, app_key: Option<String>) -> Result<()> {
        let Some(client_id) = app_key
            .or_else(|| std::env::var(APP_KEY).ok())
            .filter(|k| !k.trim().is_empty())
        else {
            bail!("no Dropbox app key: --app-key <KEY>, or {APP_KEY} (the key on the app's page at dropbox.com/developers/apps)");
        };
        let client_id = client_id.trim().to_owned();
        let pkce = Pkce::new();
        let link = dropbox::authorize_url(&client_id, &pkce.challenge, None);
        let stdin = std::io::stdin();
        let terminal = stdin.is_terminal();
        println!("Open this link, sign in to the Dropbox that keeps the vault, and click Allow:\n\n  {link}\n");
        if terminal {
            super::super::sync::open_browser(&link);
        }
        eprint!("Then paste the code Dropbox shows: ");
        let mut code = String::new();
        stdin.lock().read_line(&mut code)?;
        let code = code.trim();
        if code.is_empty() {
            bail!("no code: nothing connected");
        }
        let hosts = Hosts::from_env()?;
        let grant = dropbox::exchange(&hosts, &client_id, code, &pkce.verifier, None)?;
        let store = DropboxStore::new(grant.clone(), hosts.clone());
        store
            .list(None)
            .context("Dropbox gave a grant, and refused it the app folder")?;
        let before = db.vault_store()?;
        let mut kept = grant.to_json();
        kept["connected"] = chrono::Utc::now().to_rfc3339().into();
        db.vault_store_keep(&kept)?;
        println!(
            "connected: Dropbox's app folder, account {}. Its grant is kept in this database on this device alone",
            grant.account_id
        );
        println!("{SHARED}");
        end_replaced(before.as_ref(), &kept)
    }

    /// How another copy reaches the same folder until the chain carries the
    /// grant (§3.4): a copy that connects on its own makes a names key of its
    /// own, and reads nothing the others put.
    pub(super) const SHARED: &str = "Another copy of this database reads this vault only with this grant and its names key: \
         `datum sync vault grant` here, its output to `datum sync vault keep` there, never connecting there itself";

    /// Ends the grant `before` that `now` replaces, so none is left alive and
    /// unkept: a Dropbox grant at Dropbox; an S3 key, which nothing here can
    /// end, is said to be deleted at its provider.
    pub(super) fn end_replaced(before: Option<&Value>, now: &Value) -> Result<()> {
        let Some(old) = before else { return Ok(()) };
        if old["store"] == "s3" {
            if old["access_key_id"] != now["access_key_id"] || now["store"] != "s3" {
                println!(
                    "the S3 key it replaces, {}, goes on working at the provider until it is rotated there: delete it",
                    old["access_key_id"].as_str().unwrap_or_default()
                );
            }
            return Ok(());
        }
        let Some(old) = Grant::from_json(old) else {
            return Ok(());
        };
        if now["refresh_token"].as_str() != Some(old.refresh_token.as_str()) {
            match DropboxStore::new(old, Hosts::from_env()?).revoke() {
                Ok(()) => println!("the grant it replaces is ended at Dropbox"),
                Err(e) => eprintln!(
                    "⚠ the grant it replaces could not be ended ({e}): Disconnect in Dropbox's Connected apps ends every grant"
                ),
            }
        }
        Ok(())
    }

    /// End the grant at Dropbox, then forget it; kept if Dropbox could not
    /// be told, so a try again can.
    pub(super) fn disconnect(db: &Db) -> Result<()> {
        let Some(kept) = db.vault_store()? else {
            println!("no vault connected");
            return Ok(());
        };
        let Some(grant) = Grant::from_json(&kept) else {
            bail!(
                "the vault kept is {}, which this datum does not reach",
                kept["store"]
            );
        };
        match DropboxStore::new(grant, Hosts::from_env()?).revoke() {
            Ok(()) | Err(VaultError::Revoked) => {
                db.vault_store_forget()?;
                println!("disconnected: the grant is ended at Dropbox and forgotten here. The vault's files stay in the app folder");
                Ok(())
            }
            Err(e) => Err(anyhow::Error::from(e)
                .context("Dropbox was not told, so the grant is kept: try again")),
        }
    }
}

#[cfg(feature = "net")]
pub(crate) mod s3 {
    use std::io::{BufRead, IsTerminal, Write};

    use anyhow::{bail, Context, Result};
    use datum_core::db::Db;
    use datum_sync::vault::s3::{Grant, S3Store};
    use datum_sync::vault::VaultStore;
    use serde_json::Value;

    /// The bucket's grant (docs/sync-vault.md §3.7): checked by a listing,
    /// then kept. A grant kept before is ended, or said to be.
    pub(super) fn connect(
        db: &Db,
        endpoint: &str,
        bucket: &str,
        region: Option<String>,
        prefix: Option<String>,
        access_key_id: Option<String>,
    ) -> Result<()> {
        let id = access_key_id
            .or_else(|| std::env::var("AWS_ACCESS_KEY_ID").ok())
            .context("sync vault connect s3 needs --access-key-id (or AWS_ACCESS_KEY_ID)")?;
        let region = region.unwrap_or_else(|| region_of(endpoint));
        let grant = Grant::new(
            endpoint,
            &region,
            bucket,
            prefix.as_deref().unwrap_or(""),
            &id,
            &secret()?,
        )
        .map_err(anyhow::Error::msg)?;
        let mut kept = grant.to_json();
        kept["connected"] = chrono::Utc::now().to_rfc3339().into();
        let before = keep(db, &kept, &S3Store::new(grant)).with_context(|| {
            format!("could not list {bucket} with the key {id}, so it is not kept")
        })?;
        println!("connected: {}", super::said(Some(&kept)));
        println!("The key ends only when it is rotated at the provider");
        println!("{}", super::dropbox::SHARED);
        super::dropbox::end_replaced(before.as_ref(), &kept)
    }

    /// Keeps `kept` once `store`, the store it reaches, lists: a key that
    /// cannot list the vault is not kept. The store it replaces, if any.
    pub(super) fn keep(db: &Db, kept: &Value, store: &impl VaultStore) -> Result<Option<Value>> {
        store.list(None)?;
        let before = db.vault_store()?;
        db.vault_store_keep(kept)?;
        Ok(before)
    }

    /// Forgets the key: nothing here can end it at the provider (§3.7).
    pub(super) fn disconnect(db: &Db, kept: &Value) -> Result<()> {
        if let Ok(grant) = Grant::from_json(kept) {
            S3Store::new(grant).revoke()?;
        }
        db.vault_store_forget()?;
        println!(
            "disconnected: the key {} is forgotten here. It goes on working at the provider until it is rotated there: delete it (R2: its API token; AWS: the IAM user's access key). The vault's files stay in the bucket",
            kept["access_key_id"].as_str().unwrap_or_default()
        );
        Ok(())
    }

    /// AWS's region from its endpoint (`https://s3.eu-central-1.amazonaws.com`;
    /// its global `s3.amazonaws.com` is `us-east-1`), else `auto`, R2's.
    pub(crate) fn region_of(endpoint: &str) -> String {
        let host = endpoint.split("://").nth(1).unwrap_or(endpoint);
        let host = host.trim_end_matches('/');
        if host == "s3.amazonaws.com" {
            return "us-east-1".into();
        }
        host.strip_prefix("s3.")
            .and_then(|h| h.strip_suffix(".amazonaws.com"))
            .filter(|r| !r.is_empty() && !r.contains('.'))
            .unwrap_or("auto")
            .to_owned()
    }

    /// The secret access key: `AWS_SECRET_ACCESS_KEY`, else a line of
    /// stdin, asked for on a terminal with its echo off. Never an argument,
    /// which any user of the machine can read.
    pub(crate) fn secret() -> Result<String> {
        if let Ok(s) = std::env::var("AWS_SECRET_ACCESS_KEY") {
            return Ok(s);
        }
        let mut line = String::new();
        let read = match std::io::stdin().is_terminal() {
            true => {
                let hidden = Hidden::new();
                match hidden.0 {
                    true => eprint!("Secret access key (not shown): "),
                    false => eprint!(
                        "Secret access key (shown as typed: echo could not be turned off): "
                    ),
                }
                let _ = std::io::stderr().flush();
                std::io::stdin().lock().read_line(&mut line)
            }
            false => std::io::stdin().lock().read_line(&mut line),
        };
        read.context("reading the secret access key")?;
        let line = line.trim();
        if line.is_empty() {
            bail!("no secret access key: set AWS_SECRET_ACCESS_KEY, or give it on stdin");
        }
        Ok(line.to_owned())
    }

    /// A terminal's echo off for as long as it lives, by `stty`; `.0` says
    /// whether it went off. Its drop turns it on again, on an error or a
    /// panic too (a signal that kills the process outright leaves it off:
    /// `stty sane`).
    struct Hidden(bool);

    impl Hidden {
        fn new() -> Hidden {
            Hidden(stty("-echo"))
        }
    }

    impl Drop for Hidden {
        fn drop(&mut self) {
            if self.0 {
                stty("echo");
                eprintln!();
            }
        }
    }

    fn stty(arg: &str) -> bool {
        std::process::Command::new("stty")
            .arg(arg)
            .stdin(std::process::Stdio::inherit())
            .status()
            .is_ok_and(|s| s.success())
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use datum_sync::vault::LocalStore;

        #[test]
        fn an_aws_endpoint_names_its_region_and_any_other_is_auto() {
            assert_eq!(
                region_of("https://s3.eu-central-1.amazonaws.com"),
                "eu-central-1"
            );
            assert_eq!(region_of("https://acc.r2.cloudflarestorage.com"), "auto");
            assert_eq!(region_of("https://s3.amazonaws.com"), "us-east-1");
        }

        #[test]
        fn a_key_is_kept_once_it_lists_shown_without_its_secret_and_forgotten() {
            let db = Db::open_in_memory().unwrap();
            let dir = tempfile::tempdir().unwrap();
            let grant = Grant::new(
                "https://acc.r2.cloudflarestorage.com",
                "auto",
                "b",
                "v",
                "id",
                "s3cret",
            )
            .unwrap();
            let reached = LocalStore::new(dir.path()).unwrap();
            reached.revoke().unwrap();
            assert!(keep(&db, &grant.to_json(), &reached).is_err());
            assert_eq!(db.vault_store().unwrap(), None, "a key refused is not kept");

            let reached = LocalStore::new(dir.path()).unwrap();
            keep(&db, &grant.to_json(), &reached).unwrap();
            let kept = db.vault_store().unwrap().unwrap();
            assert_eq!(Grant::from_json(&kept).unwrap(), grant);
            let shown = super::super::shown(Some(&kept));
            assert_eq!(shown["bucket"], "b");
            assert_eq!(shown["access_key_id"], "id");
            assert!(!shown.to_string().contains("s3cret"), "{shown}");
            assert!(!super::super::said(Some(&kept)).contains("s3cret"));

            disconnect(&db, &kept).unwrap();
            assert_eq!(db.vault_store().unwrap(), None);
        }
    }
}
