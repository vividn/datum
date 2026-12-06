//! `datum sync vault …` (da-ogywr): the sync vault's store as this copy
//! connected it (docs/sync-vault.md §3). Its grant is kept in the database
//! (`Db::vault_store`), on this device alone: the chain carries it sealed
//! only once a later bead builds that (§3.4). Nothing here prints a secret
//! but the hidden `forget`, which hands datum.day the grant to revoke.

use std::io::Read;

use anyhow::{ensure, Result};
use datum_core::db::Db;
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
            ensure!(
                grant["store"] == "dropbox"
                    && ["client_id", "refresh_token"]
                        .iter()
                        .all(|k| grant[k].as_str().is_some_and(|s| !s.is_empty())),
                "not a store's grant: {{\"store\": \"dropbox\", \"client_id\", \"refresh_token\", …}}"
            );
            grant["connected"] = chrono::Utc::now().to_rfc3339().into();
            db.vault_store_keep(&grant)?;
            println!("{}", shown(Some(&grant)));
        }
        SyncVaultAct::Forget => println!("{}", db.vault_store_forget()?.unwrap_or(Value::Null)),
        #[cfg(feature = "net")]
        SyncVaultAct::Connect(crate::args::VaultConnect::Dropbox { app_key }) => {
            dropbox::connect(db, app_key)?
        }
        #[cfg(feature = "net")]
        SyncVaultAct::Disconnect => dropbox::disconnect(db)?,
        #[cfg(not(feature = "net"))]
        SyncVaultAct::Connect(_) | SyncVaultAct::Disconnect => {
            anyhow::bail!("the vault's store is reached over the network, which this build has not: datum.day connects it from Sync")
        }
    }
    Ok(())
}

/// The store kept, as `--json` says it: never its secret.
fn shown(kept: Option<&Value>) -> Value {
    match kept {
        None => json!({"store": null}),
        Some(k) => json!({
            "store": k["store"], "account_id": k["account_id"],
            "scope": k["scope"], "connected": k["connected"],
        }),
    }
}

fn said(kept: Option<&Value>) -> String {
    let Some(k) = kept else {
        return "no vault connected: `datum sync vault connect dropbox` connects Dropbox's app folder".into();
    };
    let mut words = match k["store"].as_str() {
        Some("dropbox") => "the vault: Dropbox's app folder".to_string(),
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
        // The grant it replaces ends, so none is left alive and unkept.
        if let Some(old) = before.as_ref().and_then(Grant::from_json) {
            if old.refresh_token != grant.refresh_token {
                match DropboxStore::new(old, hosts).revoke() {
                    Ok(()) => println!("the grant it replaces is ended at Dropbox"),
                    Err(e) => eprintln!(
                        "⚠ the grant it replaces could not be ended ({e}): Disconnect in Dropbox's Connected apps ends every grant"
                    ),
                }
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
