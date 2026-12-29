//! `datum sync vault …` (da-ogywr, da-yvq9g): the sync vault's store as
//! this copy connected it, Dropbox's or OneDrive's app folder or an S3-compatible bucket
//! (docs/sync-vault.md §3). Its grant is kept in the database
//! (`Db::vault_store`): the chain carries the vault's names key and pins its
//! store (`vault_names`, da-jwhg0), and seals the person's grant to every
//! holder (`vault_grant`, da_7qwl86wl), so one connect does for all of them.
//! Nothing here prints a secret
//! but the hidden `forget` and `grant`, which hand datum.day the grant to
//! revoke and to reach the store with.
//!
//! The vault joins Easy Sync here (da-zi3ix, §1.6): [`beside`] runs its
//! exchange beside `sync run` and the daemon, bare `datum sync` runs one, and
//! the hidden `apply` and `push --stdout` are datum.day's, whose leader does
//! the HTTP ([`datum_sync::vault::channel`]). `sync status` says the last.

use std::io::{IsTerminal, Read};

use anyhow::{anyhow, ensure, Context, Result};
use datum_core::db::chain::Access;
use datum_core::db::Db;
use datum_parse::time::{system_timestamp, TimestampExt};
use datum_sync::vault::channel;
use serde_json::{json, Value};

use super::question::{is_yes, Question};
use crate::args::{ShowFlag, SyncVaultAct};

/// Sets the vault's pin in a locked chain, where none is set and this copy is
/// a full member: the records `kept`'s store and names key make, signed by an
/// admin (`sign_all`: the key file `admin_key`, the account signed in, or a
/// passkey's approval) before they are written (ístina, on #2426). An open
/// chain's pin is set by [`channel::names_key`], unsigned.
pub(super) fn approve_pin(db: &Db, kept: &mut Value, admin_key: Option<&str>) -> Result<()> {
    if let Some(records) = channel::pin_records(db, kept)? {
        super::sync::sign_all(db, records, &db.sync_chain()?, admin_key)?;
    }
    Ok(())
}

pub(super) fn run(db: &Db, act: SyncVaultAct) -> Result<()> {
    match act {
        SyncVaultAct::Status { show } => {
            let all = db.vault_stores()?;
            match show == ShowFlag::Json {
                true => {
                    let mut v = shown(db, all.first())?;
                    // Each further vault (da_o0iyrnwl): what it waits on is
                    // the exchange's, said once, on the first.
                    if let Some(more) = all.get(1..).filter(|m| !m.is_empty()) {
                        let more = more.iter().map(|k| {
                            let mut k = shown(db, Some(k))?;
                            if let Some(o) = k.as_object_mut() {
                                o.remove("waits");
                                o.remove("approve");
                            }
                            Ok(k)
                        });
                        v["more"] = more.collect::<Result<Vec<_>>>()?.into();
                    }
                    println!("{v}")
                }
                false if all.is_empty() => println!("{}", said(None)),
                false => all.iter().for_each(|k| println!("{}", said(Some(k)))),
            }
        }
        SyncVaultAct::Keep { admin_key } => {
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
                (matches!(grant["store"].as_str(), Some("dropbox" | "onedrive"))
                    && has(&["client_id", "refresh_token"]))
                    || (grant["store"] == "s3" && has(&s3) && grant["prefix"].is_string())
                    || (grant["store"] == "local" && has(&["path"])),
                "not a store's grant: {{\"store\": \"dropbox\", \"client_id\", \"refresh_token\", …}}"
            );
            // A names key carried by hand is the folder's: refused unless it
            // reads, never replaced, and kept lowercase (vremya, #2391); and
            // refused unless it is the chain's, whose store it must be too
            // (da-jwhg0).
            channel::check_names_key(&mut grant)?;
            channel::check_chains_key(db, &grant)?;
            // datum.day's connect (da_v9x8za8k): an S3 grant in the one form
            // `connect s3` keeps, so its pin is the same store's.
            if grant["store"] == "s3" {
                let s3 = datum_sync::vault::s3_grant::Grant::from_json(&grant)
                    .map_err(anyhow::Error::msg)?;
                for (k, v) in s3.to_json().as_object().into_iter().flatten() {
                    grant[k] = v.clone();
                }
            }
            // `forget`'s words to the page, no part of a grant.
            for k in ["shared", "end"] {
                grant.as_object_mut().map(|g| g.remove(k));
            }
            let take = |g: &mut Value, k| g.as_object_mut().and_then(|g| g.remove(k));
            // The readers' Allow (docs/sync-vault.md §3.3), beside the grant
            // kept to the same account.
            // Or another person's (§3.5).
            let person = take(&mut grant, "person");
            let person = person.as_ref().and_then(Value::as_str);
            let access = match (
                take(&mut grant, "access").as_ref().and_then(Value::as_str),
                person,
            ) {
                (Some("read"), _) => Some(Access::Read),
                (Some("person"), Some(p)) => Some(Access::Person(p.into())),
                _ => None,
            };
            if let Some(access) = access {
                let kept = share_as(db, &mut grant, &access)?;
                println!("{}", shown(db, Some(&kept))?);
                return Ok(());
            }
            let dead = take(&mut grant, "dead").is_some_and(|d| d == true);
            // The person's, allowed just now: this copy's to share, where the
            // chain has none that works.
            if grant["grant"].is_null() {
                if let Some(kept) = shared(db, &grant)?.filter(|_| !dead) {
                    let mut out = shown(db, Some(&kept))?;
                    out["unused"] = true.into();
                    println!("{out}");
                    return Ok(());
                }
                db.vault_grant_fresh(&mut grant)?;
            }
            // Only a key file approves here: stdin was the grant.
            if admin_key.is_some() {
                approve_pin(db, &mut grant, admin_key.as_deref())?;
            }
            let names = channel::names_key(db, &mut grant)?;
            grant["connected"] = system_timestamp().to_rfc3339().into();
            db.vault_store_keep(&grant)?;
            channel::note_names(db, names)?;
            let mut out = shown(db, Some(&grant))?;
            out["joined"] = channel::joined(names).into();
            println!("{out}");
            #[cfg(feature = "net")]
            checked(db, &grant, names);
            #[cfg(not(feature = "net"))]
            let _ = names;
        }
        SyncVaultAct::Pin { admin_key } => {
            let all = db.vault_stores()?;
            ensure!(!all.is_empty(), "no vault connected");
            for mut kept in all {
                approve_pin(db, &mut kept, admin_key.as_deref())?;
                let names = channel::names_key(db, &mut kept)?;
                db.vault_store_keep(&kept)?;
                channel::note_names(db, names)?;
                println!("{}", channel::connected(&kept, names));
            }
        }
        // datum.day's Disconnect, of the one vault it shows: the first.
        SyncVaultAct::Forget { everywhere } => {
            let Some(kept) = db.vault_store()? else {
                println!("null");
                return Ok(());
            };
            let mut out = kept.clone();
            if everywhere {
                out["end"] = all_of(db, &kept)?.into();
            } else if db.vault_grant_shared(&kept)? {
                // Others hold it: the page forgets it, and ends nothing.
                out["shared"] = true.into();
            }
            db.vault_store_forget_one(&kept)?;
            println!("{out}")
        }
        // Writes nothing, to the chain or the grant: the names key is the
        // exchange's to resolve, `apply` and `push` (da-hftu5).
        SyncVaultAct::Grant => {
            println!("{}", db.vault_store()?.unwrap_or(Value::Null))
        }
        SyncVaultAct::Failed => {
            let mut why = String::new();
            std::io::stdin().read_to_string(&mut why)?;
            ensure!(
                !why.trim().is_empty(),
                "`sync vault failed` takes why on stdin"
            );
            channel::failed(db, why.trim())?;
        }
        SyncVaultAct::Apply | SyncVaultAct::Push => {
            let mut kept = db
                .vault_store()?
                .ok_or_else(|| anyhow!("no vault connected"))?;
            let mut text = String::new();
            std::io::stdin().read_to_string(&mut text)?;
            let given = channel::Given::read(&serde_json::from_str(&text)?)?;
            // The doors as natively (da_qq995hf3): a door the page has not
            // got yet is wanted, and the account's opens under the PRF output
            // the page holds for the tab's sign-in (`DATUM_ACCOUNT`).
            let sign = signs()?;
            let (names, doors) = match channel::reach(db, &mut kept, &given, sign.as_ref(), &[])? {
                Ok(reached) => reached,
                Err(w) => {
                    let (want, w) = (given.wanted(), channel::waiting(db, w)?.waits);
                    println!(
                        "{}",
                        json!({"want": want, "put": [], "said": [], "waits": w})
                    );
                    return Ok(());
                }
            };
            let mut out = match act {
                SyncVaultAct::Apply => {
                    channel::apply_given(db, &given, (names, doors), sign.as_ref())?
                }
                _ => channel::push_given(db, &given, (names, doors))?,
            };
            // The page's connect lists nothing: its first pull checks the
            // folder is the chain's vault (da-jwhg0).
            if kept["checked"].is_null()
                && matches!(act, SyncVaultAct::Apply)
                && out["want"] == json!([])
            {
                if let Some(why) = channel::folder_check(db, &given, names)? {
                    if let Some(said) = out["said"].as_array_mut() {
                        said.push(format!("⚠ {why}").into());
                    }
                }
                kept["checked"] = true.into();
            }
            db.vault_store_keep(&kept)?;
            println!("{out}");
        }
        #[cfg(feature = "net")]
        SyncVaultAct::Connect(crate::args::VaultConnect::Dropbox { app_key }) => {
            dropbox::connect(db, app_key)?
        }
        #[cfg(feature = "net")]
        SyncVaultAct::Connect(crate::args::VaultConnect::OneDrive { client_id }) => {
            onedrive::connect(db, client_id)?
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
        SyncVaultAct::Disconnect {
            store,
            everywhere: all,
        } => match store.as_deref().and_then(|s| s.strip_prefix('@')) {
            Some(person) => {
                let mut ended = false;
                for kept in db.vault_stores()? {
                    ended |= end_own(db, &kept, person)?;
                }
                ensure!(ended, "no vault grant of @{person}'s own is here to end");
            }
            None => match which(db, store.as_deref())? {
                None => println!("no vault connected"),
                Some(kept) if all => everywhere(db, &kept)?,
                Some(kept) if kept["store"] == "s3" => s3::disconnect(db, &kept)?,
                Some(kept) if kept["store"] == "dropbox" => dropbox::disconnect(db, &kept)?,
                Some(kept) if kept["store"] == "onedrive" => {
                    db.vault_store_forget_one(&kept)?;
                    println!("disconnected: the grant is forgotten here, and the vault's files stay in the app folder. Microsoft ends it once unused for 90 days, or at once when the app is removed from the account's apps (account.live.com/consent/Manage), every device's grant with it");
                }
                Some(kept) => {
                    db.vault_store_forget_one(&kept)?;
                    println!("disconnected: {} is forgotten here", handle(&kept));
                }
            },
        },
        #[cfg(not(feature = "net"))]
        SyncVaultAct::Connect(_) | SyncVaultAct::Disconnect { .. } => {
            anyhow::bail!("the vault's store is reached over the network, which this build has not: datum.day connects it from Sync")
        }
    }
    Ok(())
}

/// The grant an agent's code carries to the vault this copy keeps, if it
/// keeps one (docs/sync-vault.md §4.3 step 2): the person's, the read-only
/// one for an agent that does not write where the store narrows one, with
/// one Allow where there is none yet and `asks`; this copy's S3 key; a
/// directory's path.
pub(super) fn agent_grant(db: &Db, writes: bool, asks: bool) -> Result<Option<Value>> {
    let Some(mut kept) = db.vault_store()? else {
        return Ok(None);
    };
    // Shared first where no exchange has yet: the code names the grant.
    channel::names_key(db, &mut kept)?;
    db.vault_store_keep(&kept)?;
    if kept["store"] == "dropbox" && !writes {
        #[cfg(feature = "net")]
        if asks && db.vault_grant_live(&kept, &Access::Read)?.is_none() {
            dropbox::allow_shared(db, &kept, &Access::Read)?;
        }
        let _ = asks;
        return Ok(db.vault_grant_live(&kept, &Access::Read)?);
    }
    Ok(Some(kept))
}

/// Shares `grant`, just allowed for the holders of `access`, beside the grant
/// kept to the same account: that one.
fn share_as(db: &Db, grant: &mut Value, access: &Access) -> Result<Value> {
    let kept = same(db, grant)?
        .ok_or_else(|| anyhow!("that is another account than the vault's: refused"))?;
    db.vault_grant_fresh(grant)?;
    db.vault_grant_new(grant, access)?;
    Ok(kept)
}

/// Another person's own grant to each vault kept (docs/sync-vault.md §3.5),
/// asked before their invite is made where none of theirs works: it waits,
/// sealed to the full members, for their device to join.
#[cfg(feature = "net")]
pub(super) fn share_for(db: &Db, person: &str) -> Result<()> {
    if !db.sync_chain()?.vault_member(&db.sync_endpoint_id()?) {
        return Ok(());
    }
    let access = Access::Person(person.into());
    for mut kept in db.vault_stores()? {
        let names = channel::names_key(db, &mut kept)?;
        db.vault_store_keep(&kept)?;
        let live = db.vault_grant_live(&kept, &access)?;
        if matches!(names, channel::Names::Key(_)) && !live.is_some_and(|g| works(&g)) {
            ask(db, &kept, &access)?;
        }
    }
    Ok(())
}

/// Asks the person for the grant of `access` to `kept`'s vault: one Allow, or
/// a key they made at the provider.
#[cfg(feature = "net")]
fn ask(db: &Db, kept: &Value, access: &Access) -> Result<()> {
    match kept["store"].as_str() {
        Some("dropbox") => dropbox::allow_shared(db, kept, access),
        Some("onedrive") => onedrive::allow_shared(db, kept, access),
        Some("s3") => s3::allow_shared(db, kept, access),
        _ => Ok(()),
    }
}

/// Asks for each grant the vault `new` reaches waits for.
#[cfg(feature = "net")]
fn wanted(db: &Db, new: &Value) -> Result<()> {
    let Some(kept) = same(db, new)? else {
        return Ok(());
    };
    for access in db.vault_grants_wanted(&kept)? {
        ask(db, &kept, &access)?;
    }
    Ok(())
}

/// Ends `person`'s own grant to `kept`'s vault, which no other device uses, or
/// says how it is ended: false where there is none. datum.day shows each line
/// that opens with `@…'s own`.
fn end_own(db: &Db, kept: &Value, person: &str) -> Result<bool> {
    let Some(own) = db.vault_grant_live(kept, &Access::Person(person.into()))? else {
        return Ok(false);
    };
    match kept["store"].as_str() {
        #[cfg(feature = "net")]
        Some("dropbox") => {
            dropbox::end_all(&[own])?;
            println!("@{person}'s own grant to the vault is ended at Dropbox. Your devices go on with yours");
        }
        #[cfg(not(feature = "net"))]
        Some("dropbox") => println!(
            "@{person}'s own read-only grant to the vault goes on, and reads nothing new. To end it, in a terminal: \
             `datum sync vault disconnect @{person}`"
        ),
        Some("s3") => println!(
            "@{person}'s own S3 key, {}, works until you delete it at the provider: do that there, for the bucket {}. \
             Your devices go on with theirs",
            own["access_key_id"].as_str().unwrap_or_default(),
            kept["bucket"].as_str().unwrap_or_default()
        ),
        _ => println!(
            "@{person}'s own grant to the vault goes on: Microsoft ends no one grant alone. To end every device's: \
             `datum sync vault disconnect --everywhere`"
        ),
    }
    Ok(true)
}

/// After the expel of `member`: ends another person's own grant with the last
/// of their devices, whatever became of the vault's.
pub(super) fn end_own_after(db: &Db, member: &str) -> Result<()> {
    let chain = db.sync_chain()?;
    let Some(p) = chain.vault_person(member) else {
        return Ok(());
    };
    let left = chain.vault_names_holders();
    if left.iter().any(|k| chain.vault_person(k) == Some(p)) {
        return Ok(());
    }
    for kept in db.vault_stores()? {
        // The expel stands whatever the store says.
        if let Err(e) = end_own(db, &kept, p) {
            eprintln!("⚠ @{p}'s own grant to the vault goes on ({e:#}): `datum sync vault disconnect @{p}` ends it");
        }
    }
    Ok(())
}

/// Every grant the chain shares to `kept`'s vault, and `kept` itself: what a
/// disconnect for every device ends. A full member's alone, which holds them.
fn all_of(db: &Db, kept: &Value) -> Result<Vec<Value>> {
    ensure!(
        db.sync_chain()?.vault_member(&db.sync_endpoint_id()?),
        "the vault is disconnected for every device on a full member of its sync chain"
    );
    let mut all = db.vault_grants_shared(kept)?;
    if !(all.iter()).any(|g| g["refresh_token"] == kept["refresh_token"]) {
        all.push(kept.clone());
    }
    Ok(all)
}

/// Whether an expel of `who` disconnects the vault for every device too, asked
/// where neither `flag` nor `yes` says it (docs/sync-vault.md §3.5): `None`,
/// nothing to say of it, where `--keep-vault` did (`flag` false), or where this
/// copy keeps no vault whose access ends for everyone.
pub(super) fn asks_disconnect(
    db: &Db,
    who: &str,
    member: Option<&str>,
    yes: bool,
    flag: Option<bool>,
) -> Result<Option<bool>> {
    // Another person's own Dropbox grant is ended alone, after the expel.
    let shares = |k: &Value| match (k["store"].as_str(), member) {
        (Some("dropbox"), Some(m)) => Ok(db.vault_grant_own(k, m)?.is_none()),
        (store, _) => anyhow::Ok(matches!(store, Some("dropbox" | "onedrive"))),
    };
    if flag == Some(false) {
        return Ok(None);
    }
    if flag == Some(true) {
        ensure!(
            cfg!(feature = "net"),
            "datum.day disconnects the vault from Sync: expel without --disconnect-vault"
        );
        ensure!(
            !db.vault_stores()?.is_empty(),
            "no vault connected to disconnect: nothing done"
        );
        return Ok(Some(true));
    }
    let mut any = false;
    for k in db.vault_stores()? {
        any |= shares(&k)?;
    }
    if !any || !db.sync_chain()?.vault_member(&db.sync_endpoint_id()?) {
        return Ok(None);
    }
    if yes || cfg!(not(feature = "net")) {
        return Ok(Some(false));
    }
    let q = format!(
        "Also disconnect the vault, for every device? Yes, unless {who} is wiped or in your hands: \
         it reads nothing new either way, but it can delete and overwrite the vault's files until then. You connect \
         the vault once more afterwards"
    );
    // Off a terminal, nothing answered ends nothing.
    let default = std::io::stdin().is_terminal();
    let answer = Question::yes_no(q, "disconnect", Some(default)).ask()?;
    Ok(Some(is_yes(&answer)))
}

/// After the expel of `who`, the endpoint `member` where it is no agent:
/// disconnects every vault kept for every device, where `asked` says so, else
/// says how; and ends another person's own grant with their last device.
pub(super) fn after_expel(
    db: &Db,
    who: &str,
    member: Option<&str>,
    asked: Option<bool>,
) -> Result<()> {
    #[cfg(feature = "net")]
    if asked == Some(true) {
        for kept in db.vault_stores()? {
            everywhere(db, &kept)
                .with_context(|| format!("{who} is expelled, but the vault is not disconnected"))?;
        }
        return Ok(());
    }
    if asked.is_some() {
        println!(
            "The vault stays connected, and {who} can still delete its files, not read what is new. If it was lost \
             or stolen: `datum sync vault disconnect --everywhere`"
        );
    }
    for kept in db.vault_stores()?.iter().filter(|k| k["store"] == "s3") {
        let own = member.map(|m| db.vault_grant_own(kept, m)).transpose()?;
        if own.flatten().is_none() {
            println!("{}", s3_key_words(kept));
        }
    }
    member.map_or(Ok(()), |m| end_own_after(db, m))
}

/// What the person does about an S3 key, which nothing here can end (§3.7).
fn s3_key_words(kept: &Value) -> String {
    format!(
        "An S3 key ends at its provider alone: delete the one the lost or expelled device used for the bucket {} \
         there. This device's is {}; if they used the same one, `datum sync vault connect s3` here with a new one",
        kept["bucket"].as_str().unwrap_or_default(),
        kept["access_key_id"].as_str().unwrap_or_default()
    )
}

/// Ends the access of every device to `kept`'s vault, or says how it is ended.
#[cfg(feature = "net")]
fn everywhere(db: &Db, kept: &Value) -> Result<()> {
    const THEN: &str = "Then connect it once, `datum sync vault connect";
    match kept["store"].as_str() {
        Some("dropbox") => {
            dropbox::end_all(&all_of(db, kept)?).context(
                "Dropbox was not told of every grant, so this one is kept: try again, \
                 `datum sync vault disconnect --everywhere`",
            )?;
            db.vault_store_forget_one(kept)?;
            println!(
                "The vault is disconnected for every device and agent: its grants are ended at Dropbox. \
                 {THEN} dropbox`, and keep this device on until the others have synced"
            );
        }
        Some("onedrive") => {
            all_of(db, kept)?;
            db.vault_store_forget_one(kept)?;
            println!(
                "The vault is forgotten here. Now remove datum from the Microsoft account's apps, at \
                 account.live.com/consent/Manage: that ends every device's and agent's access. \
                 {THEN} onedrive`, and keep this device on until the others have synced"
            );
        }
        Some("s3") => println!("{}", s3_key_words(kept)),
        _ => {
            db.vault_store_forget_one(kept)?;
            println!("disconnected: {} is forgotten here", handle(kept));
        }
    }
    Ok(())
}

/// The grant the chain shares to `new`'s store, where it still works, which
/// this copy takes again if it had disconnected it.
fn shared(db: &Db, new: &Value) -> Result<Option<Value>> {
    db.vault_leave(&datum_core::db::vault_identity(new), false)?;
    let kept = same(db, new)?;
    match kept {
        Some(k) if db.vault_grant_known(&k)? && works(&k) => Ok(Some(k)),
        _ => Ok(None),
    }
}

/// Whether the grant `kept` still reaches its store. The page, which alone
/// reaches it there, says of a dead one that it is (`"dead"`).
fn works(kept: &Value) -> bool {
    #[cfg(feature = "net")]
    return channel::store_of(kept).is_ok_and(|s| s.list(None).is_ok());
    #[cfg(not(feature = "net"))]
    return kept.is_object();
}

/// Said where a connect finds the chain's own grant at work.
#[cfg(feature = "net")]
const GOES_ON: &str = "Vault connected: this copy uses the grant its sync chain shares, so the one just allowed is not kept. `datum sync vault disconnect --everywhere` ends the shared one";

/// The grant kept to the same store as `kept`, if any: one a vault.
fn same(db: &Db, kept: &Value) -> Result<Option<Value>> {
    let id = datum_core::db::vault_identity(kept);
    let all = db.vault_stores()?;
    Ok(all
        .into_iter()
        .find(|k| datum_core::db::vault_identity(k) == id))
}

/// The words `disconnect` names a grant by, the longest last: `dropbox`
/// or `onedrive`, or its account id; a bucket, then with its prefix, then its endpoint
/// too; a directory's path.
fn handles(kept: &Value) -> Vec<String> {
    let s = |k: &str| kept[k].as_str().unwrap_or_default().to_string();
    match s("store").as_str() {
        "s3" => {
            let at = match s("prefix").as_str() {
                "" => s("bucket"),
                p => format!("{}/{p}", s("bucket")),
            };
            vec![s("bucket"), at.clone(), format!("{}/{at}", s("endpoint"))]
        }
        store @ ("dropbox" | "onedrive") => vec![store.into(), s("account_id")],
        _ => vec![s("path")],
    }
}

/// The word `disconnect` names a grant by, its shortest.
fn handle(kept: &Value) -> String {
    handles(kept).swap_remove(0)
}

/// The grant `named` names, the one kept where it names none: a bare
/// `disconnect` with several kept is refused, naming each (da_o0iyrnwl).
fn which(db: &Db, named: Option<&str>) -> Result<Option<Value>> {
    let all = db.vault_stores()?;
    // Each by its shortest word no other vault kept shares (canary, #2670).
    let words: Vec<String> = (all.iter().enumerate())
        .map(|(i, k)| {
            let mut hs = handles(k);
            let theirs = |h: &String| {
                (all.iter().enumerate()).any(|(j, o)| j != i && handles(o).contains(h))
            };
            let last = hs.pop().unwrap_or_default();
            hs.into_iter().find(|h| !theirs(h)).unwrap_or(last)
        })
        .collect();
    let Some(named) = named else {
        ensure!(
            all.len() <= 1,
            "{} vaults are connected: name the one to disconnect, `datum sync vault disconnect <{}>`",
            all.len(),
            words.join("|")
        );
        return Ok(all.into_iter().next());
    };
    let found: Vec<Value> = (all.into_iter())
        .filter(|k| handles(k).iter().any(|h| h == named))
        .collect();
    match found.len() {
        1 => Ok(found.into_iter().next()),
        0 => Err(anyhow!(
            "no vault connected is {named}: {}",
            words.join(", ")
        )),
        _ => {
            let longest: Vec<String> = found.iter().filter_map(|k| handles(k).pop()).collect();
            Err(anyhow!(
                "{named} is {} vaults: name one, {}",
                found.len(),
                longest.join(" or ")
            ))
        }
    }
}

/// Checks the folder `kept` reaches is its chain's vault, saying on stderr
/// why where it is not: an empty folder, or another vault (da-jwhg0).
#[cfg(feature = "net")]
fn checked(db: &Db, kept: &Value, names: channel::Names) {
    let channel::Names::Key(k) = names else {
        return;
    };
    let why = channel::store_of(kept).and_then(|s| channel::folder_check(db, &*s, k));
    match why {
        Ok(Some(why)) => eprintln!("⚠ {why}"),
        Ok(None) => {}
        Err(e) => eprintln!("⚠ the vault's folder could not be checked: {e:#}"),
    }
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

/// Bare `datum sync`'s exchange, after its sessions: its line, if it ran,
/// and whether it exchanged, waiting on nothing.
#[cfg(feature = "net")]
pub(super) fn now(db: &Db) -> Result<Option<(String, bool)>> {
    let x = channel::exchange_kept(db, signs()?.as_ref())?;
    if x.as_ref().is_some_and(|x| x.admitted) {
        listed(db);
    }
    Ok(x.map(|x| (x.line(), x.waits.is_empty())))
}

/// This copy, just admitted by its account, on the account's pages of
/// devices (da_q2f4gdiq): the record and pages signed again, with what the
/// relays held, so a device signing in next lists it. Best effort.
#[cfg(feature = "net")]
fn listed(db: &Db) {
    let renewed = super::sync::account()
        .and_then(|a| a.ok_or_else(|| anyhow!("not signed in")))
        .and_then(|a| super::sync::renew_record(db, &a));
    match renewed {
        Ok(said) => println!("{said}"),
        Err(e) => eprintln!("⚠ the account's list of devices was not signed again: {e:#}"),
    }
}

/// The account key's secret, where this process holds the PRF output: it
/// opens the account's door to the vault (docs/sync-vault.md §1.8).
fn signs() -> Result<Option<[u8; 32]>> {
    Ok(super::sync::account()?.and_then(|a| a.sign()))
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
                match channel::exchange_kept(&db, signs().ok().flatten().as_ref()) {
                    Ok(Some(x)) if x.admitted => {
                        println!("{} {}", stamp(), x.line());
                        listed(&db);
                    }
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
    system_timestamp().to_rfc3339_secs()
}

/// The store kept, never its secret, with what its last pass waits on, and
/// `approve` where that is a locked chain's pin (da_0p5824qz).
fn shown(db: &Db, kept: Option<&Value>) -> Result<Value> {
    let mut v = match kept {
        None => json!({"store": null}),
        Some(k) if k["store"] == "s3" => json!({
            "store": "s3", "endpoint": k["endpoint"], "region": k["region"],
            "bucket": k["bucket"], "prefix": k["prefix"],
            "access_key_id": k["access_key_id"], "connected": k["connected"],
        }),
        Some(k) => json!({
            "store": k["store"], "account_id": k["account_id"],
            "scope": k["scope"], "connected": k["connected"],
            // The app's public key, for the page's next Allow.
            "client_id": k["client_id"],
        }),
    };
    if kept.is_some() {
        let noted = db.vault_noted()?.unwrap_or(Value::Null);
        let waits = noted["waits"].clone();
        let on = |w: &str| (waits.as_array().into_iter().flatten()).any(|x| x == w);
        v["approve"] = on(channel::APPROVAL).into();
        // Its account's door, which datum.day opens with a passkey touch.
        // Said by its own line there, the rest of the waits as they are.
        v["passkey"] = on(channel::PASSKEY).into();
        v["waits"] = match waits.as_array() {
            Some(w) => w
                .iter()
                .filter(|w| *w != channel::PASSKEY)
                .cloned()
                .collect(),
            None => waits,
        };
        // Why its last exchange failed, as `sync status --json` says it.
        v["error"] = noted["error"].clone();
    }
    if let Some(k) = kept {
        // Whether it can disconnect the vault for every device.
        let chain = db.sync_chain()?;
        v["full"] = chain.vault_member(&db.sync_endpoint_id()?).into();
        v["read_wanted"] = db.vault_grants_wanted(k)?.contains(&Access::Read).into();
    }
    Ok(v)
}

fn said(kept: Option<&Value>) -> String {
    let Some(k) = kept else {
        return "no vault connected: `datum sync vault connect dropbox`, `connect onedrive` or `connect s3`".into();
    };
    let s = |key: &str| k[key].as_str().unwrap_or_default();
    let mut words = format!("vault: {}", channel::store_word(k));
    if s("store") == "s3" {
        let under = match s("prefix") {
            "" => String::new(),
            p => format!(", under {p}"),
        };
        words.push_str(&format!(
            " at {}{under}, key {}",
            s("endpoint"),
            s("access_key_id")
        ));
    }
    if s("store") == "local" {
        words.push_str(&format!(" at {}", s("path")));
    }
    if let Some(at) = k["connected"].as_str() {
        words.push_str(&format!(
            ", connected {}",
            datum_core::time::on_readers_clock(at, "%Y-%m-%d %H:%M")
        ));
    }
    words
}

#[cfg(feature = "net")]
mod dropbox {
    use datum_parse::time::{system_timestamp, TimestampExt};
    use std::io::{BufRead, IsTerminal};

    use anyhow::{bail, Context, Result};
    use datum_core::db::chain::Access;
    use datum_core::db::Db;
    use datum_sync::vault::channel;
    use datum_sync::vault::dropbox::{self, DropboxStore, Grant, Hosts, Pkce};
    use datum_sync::vault::{VaultError, VaultStore};
    use serde_json::Value;

    /// Where the app key comes from when `--app-key` does not say: it is
    /// configuration, the app's own (docs/sync-vault.md §3.1), never code's.
    const APP_KEY: &str = "DATUM_DROPBOX_APP_KEY";

    /// The key a release build carries, datum.day's own public client id, set
    /// by `DATUM_DROPBOX_APP_KEY` at build time (release.yml): the last resort.
    const BUILT_IN: Option<&str> = option_env!("DATUM_DROPBOX_APP_KEY");

    /// `--app-key`, then the environment's, then the build's: the first not blank.
    pub(super) fn key_of(
        flag: Option<String>,
        env: Option<String>,
        built_in: Option<&str>,
    ) -> Option<String> {
        [flag, env, built_in.map(str::to_owned)]
            .into_iter()
            .flatten()
            .map(|k| k.trim().to_owned())
            .find(|k| !k.is_empty())
    }

    #[test]
    fn the_flag_wins_then_the_environment_then_the_build() {
        let s = |k: &str| Some(k.to_owned());
        assert_eq!(key_of(s("f"), s("e"), Some("b")), s("f"));
        assert_eq!(key_of(None, s("e"), Some("b")), s("e"));
        assert_eq!(key_of(None, s(" "), Some(" b ")), s("b"));
        assert_eq!(key_of(None, None, None), None);
        assert_eq!(
            key_of(None, None, Some("")),
            None,
            "a blank build key is none"
        );
    }

    /// The Allow screen by paste (§3.2): its link, the code Dropbox shows,
    /// exchanged by PKCE for an offline grant; the folder listed once to see
    /// the grant reaches it, then kept. A grant kept before is revoked.
    ///
    /// `reset`, the grant the chain shares, is replaced for every holder
    /// (docs/sync-vault.md §3.5), and ended once its overlap is over.
    pub(super) fn connect(db: &Db, app_key: Option<String>) -> Result<()> {
        let Some(client_id) = key_of(app_key, std::env::var(APP_KEY).ok(), BUILT_IN) else {
            bail!("no Dropbox app key: --app-key <KEY>, or {APP_KEY} (the key on the app's page at dropbox.com/developers/apps)");
        };
        let hosts = Hosts::from_env()?;
        let Some(grant) = allow(&client_id, dropbox::SCOPES, &hosts)? else {
            bail!("no code: nothing connected");
        };
        let store = DropboxStore::new(grant.clone(), hosts.clone());
        store
            .list(None)
            .context("Dropbox gave a grant, and refused it the app folder")?;
        let mut kept = grant.to_json();
        if super::shared(db, &kept)?.is_some() {
            let _ = store.revoke();
            println!("{}", super::GOES_ON);
            return super::wanted(db, &kept);
        }
        db.vault_grant_fresh(&mut kept)?;
        let before = super::same(db, &kept)?;
        let names = match super::approve_pin(db, &mut kept, None)
            .and_then(|()| channel::names_key(db, &mut kept))
        {
            Ok(n) => n,
            Err(e) => {
                // Refused: the grant just made is ended, never left alive.
                let _ = store.revoke();
                return Err(
                    e.context("nothing connected, and the grant Dropbox just gave is ended")
                );
            }
        };
        kept["connected"] = system_timestamp().to_rfc3339().into();
        db.vault_store_keep(&kept)?;
        println!("{}", channel::connected(&kept, names));
        super::checked(db, &kept, names);
        super::wanted(db, &kept)?;
        end_replaced(before.as_ref(), &kept)
    }

    /// One Allow for `scopes`: its link, the code Dropbox shows pasted, and
    /// exchanged by PKCE for an offline grant; none where nothing is pasted.
    pub(super) fn allow(client_id: &str, scopes: &str, hosts: &Hosts) -> Result<Option<Grant>> {
        let pkce = Pkce::new();
        let link = dropbox::authorize_url_for(client_id, &pkce.challenge, None, scopes);
        let stdin = std::io::stdin();
        println!("Open this link, sign in to the Dropbox that keeps the vault, and click Allow:\n\n  {link}\n");
        if stdin.is_terminal() {
            super::super::sync::open_browser(&link);
        }
        eprint!("Then paste the code Dropbox shows: ");
        let mut code = String::new();
        stdin.lock().read_line(&mut code)?;
        let code = code.trim();
        if code.is_empty() {
            return Ok(None);
        }
        Ok(Some(dropbox::exchange(
            hosts,
            client_id,
            code,
            &pkce.verifier,
            None,
        )?))
    }

    /// A read-only grant beside `kept` (docs/sync-vault.md §3.3), one Allow
    /// sealed to each holder of `access`, now and later: every reader and
    /// every agent that does not write, or another person's devices. None is
    /// made where nothing is pasted.
    pub(super) fn allow_shared(db: &Db, kept: &Value, access: &Access) -> Result<()> {
        match access {
            Access::Person(p) => println!("@{p} reaches the vault by a read-only grant of their own, one Allow for all their devices."),
            _ => println!("The readers of this chain reach the vault by a read-only grant of their own, one Allow for all of them."),
        }
        let client_id = kept["client_id"].as_str().unwrap_or_default();
        let hosts = Hosts::from_env()?;
        let Some(grant) = allow(client_id, dropbox::READ_SCOPES, &hosts)? else {
            println!("No code pasted: a reader with no read-only grant reaches the vault's data only with a member online");
            return Ok(());
        };
        if let Err(e) = super::share_as(db, &mut grant.to_json(), access) {
            let _ = DropboxStore::new(grant, hosts).revoke();
            return Err(e.context("refused, and the read-only grant Dropbox just gave is ended"));
        }
        Ok(())
    }

    /// Ends each of `grants` at Dropbox: one ended already is done.
    pub(super) fn end_all(grants: &[Value]) -> Result<()> {
        for g in grants.iter().filter_map(Grant::from_json) {
            match DropboxStore::new(g, Hosts::from_env()?).revoke() {
                Ok(()) | Err(VaultError::Revoked) => {}
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    }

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

    /// End the grant `kept` at Dropbox, then forget it; kept if Dropbox
    /// could not be told, so a try again can.
    pub(super) fn disconnect(db: &Db, kept: &Value) -> Result<()> {
        let Some(grant) = Grant::from_json(kept) else {
            bail!(
                "the vault kept is {}, which this datum does not reach",
                kept["store"]
            );
        };
        if db.vault_grant_shared(kept)? {
            db.vault_store_forget_one(kept)?;
            println!("disconnected: this copy forgets the grant, which the chain's other devices go on with. The vault's files stay in the app folder");
            return Ok(());
        }
        match DropboxStore::new(grant, Hosts::from_env()?).revoke() {
            Ok(()) | Err(VaultError::Revoked) => {
                db.vault_store_forget_one(kept)?;
                println!("disconnected: the grant is ended at Dropbox and forgotten here. The vault's files stay in the app folder");
                Ok(())
            }
            Err(e) => Err(anyhow::Error::from(e)
                .context("Dropbox was not told, so the grant is kept: try again")),
        }
    }
}

#[cfg(feature = "net")]
mod onedrive {
    use anyhow::{bail, Context, Result};
    use datum_core::db::chain::Access;
    use datum_core::db::Db;
    use datum_parse::time::{system_timestamp, TimestampExt};
    use datum_sync::vault::channel;
    use datum_sync::vault::onedrive::{self, Grant, Hosts};
    use serde_json::Value;

    /// Where the client id comes from when `--client-id` does not say: the
    /// app registration's, configuration and never code's.
    const CLIENT_ID: &str = "DATUM_ONEDRIVE_CLIENT_ID";

    /// The client id a release build carries, set at build time: the last resort.
    const BUILT_IN: Option<&str> = option_env!("DATUM_ONEDRIVE_CLIENT_ID");

    /// The device code's sign-in (da_zvr22xzz): Microsoft's words, the page
    /// and the code, then a wait until the person has signed in; the grant
    /// kept as Dropbox's is. A native public client's grant, never a page's:
    /// it lives on while it is used, where a page's ends in a day.
    pub(super) fn connect(db: &Db, client_id: Option<String>) -> Result<()> {
        let env = std::env::var(CLIENT_ID).ok();
        let Some(client_id) = super::dropbox::key_of(client_id, env, BUILT_IN) else {
            bail!("no OneDrive client id: --client-id <ID>, or {CLIENT_ID} (the app's Application (client) ID in Microsoft Entra)");
        };
        let mut kept = sign_in(&client_id)?.to_json();
        if super::shared(db, &kept)?.is_some() {
            println!("{}", super::GOES_ON);
            return super::wanted(db, &kept);
        }
        db.vault_grant_fresh(&mut kept)?;
        let names = super::approve_pin(db, &mut kept, None)
            .and_then(|()| channel::names_key(db, &mut kept))
            .context("nothing connected: remove the app from the Microsoft account's apps to end the grant just made")?;
        kept["connected"] = system_timestamp().to_rfc3339().into();
        db.vault_store_keep(&kept)?;
        println!("{}", channel::connected(&kept, names));
        super::checked(db, &kept, names);
        super::wanted(db, &kept)
    }

    fn sign_in(client_id: &str) -> Result<Grant> {
        let hosts = Hosts::from_env()?;
        let device = onedrive::device_start(&hosts, client_id)?;
        println!(
            "{}\nSign in to the OneDrive that keeps the vault; this waits until you have.",
            device.message
        );
        Ok(onedrive::device_wait(&hosts, client_id, &device)?)
    }

    /// Another person's grant beside `kept`: OneDrive narrows none to reading.
    pub(super) fn allow_shared(db: &Db, kept: &Value, access: &Access) -> Result<()> {
        if let Access::Person(p) = access {
            println!("@{p} reaches the vault by a grant of their own, which can also delete and fill its files: OneDrive has none that only reads.");
        }
        let grant = sign_in(kept["client_id"].as_str().unwrap_or_default())?;
        super::share_as(db, &mut grant.to_json(), access)?;
        Ok(())
    }
}

#[cfg(feature = "net")]
pub(crate) mod s3 {
    use std::io::{BufRead, IsTerminal, Write};

    use anyhow::{bail, ensure, Context, Result};
    use datum_core::db::chain::Access;
    use datum_core::db::Db;
    use datum_parse::time::{system_timestamp, TimestampExt};
    use datum_sync::vault::channel;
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
        kept["connected"] = system_timestamp().to_rfc3339().into();
        let (before, names) = keep(db, &mut kept, &S3Store::new(grant))
            .with_context(|| format!("{bucket} with the key {id} is not kept"))?;
        println!("{}", channel::connected(&kept, names));
        super::checked(db, &kept, names);
        super::wanted(db, &kept)?;
        super::dropbox::end_replaced(before.as_ref(), &kept)
    }

    /// Another person's own key to `kept`'s bucket, made at the provider and
    /// typed here: one that only reads, and none of this device's.
    pub(super) fn allow_shared(db: &Db, kept: &Value, access: &Access) -> Result<()> {
        let Access::Person(p) = access else {
            return Ok(());
        };
        let s = |k: &str| kept[k].as_str().unwrap_or_default();
        println!("@{p} reaches the vault by an S3 key of their own: make one at the provider that only lists and reads the bucket {}.", s("bucket"));
        eprint!("Its access key id (Enter for none): ");
        let mut id = String::new();
        std::io::stdin().lock().read_line(&mut id)?;
        let id = id.trim();
        if id.is_empty() {
            println!("No key typed: @{p} reaches the vault's data only with a member online");
            return Ok(());
        }
        ensure!(id != s("access_key_id"), "{id} is this device's own key: @{p} needs one of their own, which an unshare can end alone");
        let grant = Grant::new(
            s("endpoint"),
            s("region"),
            s("bucket"),
            s("prefix"),
            id,
            &typed()?,
        )
        .map_err(anyhow::Error::msg)?;
        let store = S3Store::new(grant.clone());
        store
            .list(None)
            .context("the key does not list the bucket")?;
        // Asked of the bucket, where the vault writes: a key's reach is its
        // policy at the provider, which datum can neither read nor end.
        let own = S3Store::new(Grant::from_json(kept).map_err(anyhow::Error::msg)?);
        let channel::Names::Key(names) = channel::names_key(db, &mut kept.clone())? else {
            bail!("the vault's folder is not known here yet, so {id} is not shared");
        };
        let only = store.only_reads(&own, &channel::probed(db, &own, names)?);
        ensure!(
            only.context("whether the key only reads could not be told, so it is not shared")?,
            "the key {id} can write: make @{p} a read-only one"
        );
        super::share_as(db, &mut grant.to_json(), access)?;
        println!(
            "datum tried {id} where the vault's bundles, snapshots and doors go, and it could not write there. That is no proof: \
             datum did not try the vault's `keys/` folder, where a key that writes can stop every device's writes, and datum can't check the key's policy. \
             See at the provider that it only lists and reads the bucket, `keys/` too"
        );
        Ok(())
    }

    /// Keeps `kept` once `store`, the store it reaches, lists and the chain's
    /// vault is in it: a key that cannot list the vault, or reaches another
    /// store than the chain pins, is not kept. The store it replaces, if any,
    /// and its names key.
    pub(super) fn keep(
        db: &Db,
        kept: &mut Value,
        store: &impl VaultStore,
    ) -> Result<(Option<Value>, channel::Names)> {
        store.list(None)?;
        db.vault_grant_fresh(kept)?;
        super::approve_pin(db, kept, None)?;
        let names = channel::names_key(db, kept)?;
        let before = super::same(db, kept)?;
        db.vault_store_keep(kept)?;
        Ok((before, names))
    }

    /// Forgets the key: nothing here can end it at the provider (§3.7).
    pub(super) fn disconnect(db: &Db, kept: &Value) -> Result<()> {
        if let Ok(grant) = Grant::from_json(kept) {
            S3Store::new(grant).revoke()?;
        }
        db.vault_store_forget_one(kept)?;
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
        typed()
    }

    /// A secret access key from a line of stdin, asked for on a terminal.
    fn typed() -> Result<String> {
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
            assert!(keep(&db, &mut grant.to_json(), &reached).is_err());
            assert_eq!(db.vault_store().unwrap(), None, "a key refused is not kept");

            let reached = LocalStore::new(dir.path()).unwrap();
            keep(&db, &mut grant.to_json(), &reached).unwrap();
            let kept = db.vault_store().unwrap().unwrap();
            assert_eq!(Grant::from_json(&kept).unwrap(), grant);
            let shown = super::super::shown(&db, Some(&kept)).unwrap();
            assert_eq!(shown["bucket"], "b");
            assert_eq!(shown["access_key_id"], "id");
            assert!(!shown.to_string().contains("s3cret"), "{shown}");
            assert!(!super::super::said(Some(&kept)).contains("s3cret"));

            disconnect(&db, &kept).unwrap();
            assert_eq!(db.vault_store().unwrap(), None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `grant` changes nothing: in an open chain with no pin, where a full
    /// member's exchange would set one, it writes no record (da-hftu5).
    #[test]
    fn grant_writes_no_chain_record() {
        let db = Db::open_in_memory().unwrap();
        let genesis = json!({"type": "genesis", "chain": "c1", "admins": [], "label": "a"});
        db.sync_chain_write(genesis, true).unwrap();
        let dir = tempfile::tempdir().unwrap();
        db.vault_store_keep(&json!({"store": "local", "path": dir.path()}))
            .unwrap();
        let kept = db.vault_store().unwrap();
        run(&db, SyncVaultAct::Grant).unwrap();
        assert_eq!(db.sync_chain().unwrap().vault_names_commit(), None);
        assert_eq!(db.vault_store().unwrap(), kept, "the grant unchanged");
        // The exchange it leaves the key to sets the pin.
        let mut kept = kept.unwrap();
        channel::names_key(&db, &mut kept).unwrap();
        assert!(db.sync_chain().unwrap().vault_names_commit().is_some());
    }
}

/// Two S3 vaults in one bucket, under two prefixes: `disconnect <bucket>`
/// names both and is refused naming each in full, which each then names
/// alone (canary, #2670).
#[test]
fn disconnect_names_one_of_two_vaults_in_one_bucket() {
    let db = Db::open_in_memory().unwrap();
    let s3 = |prefix: &str| json!({"store": "s3", "endpoint": "https://e", "bucket": "b", "prefix": prefix});
    db.vault_store_keep(&s3("x")).unwrap();
    db.vault_store_keep(&s3("y")).unwrap();
    assert_eq!(
        db.vault_stores().unwrap().len(),
        2,
        "kept beside each other"
    );
    let e = which(&db, Some("b")).unwrap_err().to_string();
    assert!(e.contains("https://e/b/x or https://e/b/y"), "{e}");
    assert_eq!(which(&db, Some("b/y")).unwrap(), Some(s3("y")));
    assert_eq!(which(&db, Some("https://e/b/x")).unwrap(), Some(s3("x")));
    let bare = which(&db, None).unwrap_err().to_string();
    assert!(bare.contains("<b/x|b/y>"), "{bare}");
}
