//! `datum sync` — Easy Sync. The merge is `datum_core::db::sync` (da-k329q),
//! and here is the pipe it runs over: ops as JSON lines on stdout (`pipe
//! ops`) and stdin (`pipe apply`). Pairing and syncing over iroh is `datum_sync`
//! (da-rugg8), behind the `net` feature. The sync chain's admin acts
//! (da-odwc7) are signed here, with a key file or by a passkey on datum.day
//! — once the chain has an admin; an open one's are the members' own
//! (da-6177s).

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, IsTerminal, Read};

use anyhow::{bail, ensure, Context, Result};
use datum_core::db::account;
use datum_core::db::chain::{self, Chain, Notice};
use datum_core::db::Db;
use datum_core::error::DatumError;
use datum_core::migrations::CURRENT_SCHEMA_VERSION;
use datum_core::time::on_readers_clock;
use serde_json::{json, Value};

use super::sync_account::{
    account_held, account_joins, keep_devices, listed_words, pages_json, record_body, vault_words,
};
#[cfg(feature = "net")]
use super::sync_account::{held_devices, login_devices};
use crate::args::{ShowFlag, SyncAdminAct, SyncCommand, SyncFields, SyncFilter};
use crate::commands::check::{Domain, Issue, Severity, Source};
use crate::render::colors::{paint, BOLD, GREY_FG};

pub(super) const NO_CHAIN: &str = "this copy is in no sync chain: `datum sync chain invite` on this device starts one, or `datum sync chain join <TICKET>` joins one with a ticket from another";

/// What a copy of a chain a purge dissolved says (da-qzrj9): it is in none,
/// though it keeps the chain's records to pass the order on.
fn dissolved(chain: &Chain) -> Option<String> {
    chain.dissolved().map(|w| {
        format!(
            "this copy is in no sync chain: a purge dissolved sync chain {} at {}, and this copy \
             passes that on to its members still to hear of it. `datum sync chain invite` starts a \
             new one, or `datum sync chain join <TICKET>` joins one",
            chain.id,
            chain::hlc_time(&w.hlc)
        )
    })
}

/// What a copy joining a chain through `label` (`endpoint`) says of it.
fn joining(label: &str, endpoint: &str) -> String {
    format!(
        "joining a sync chain through {label} ({}): its first sync did not finish — `datum sync` resumes it",
        &endpoint[..10.min(endpoint.len())]
    )
}

/// What a pending join says of itself (da-4qpwf): never an error, unless a
/// member refused it for good, and then what to do. Never its ticket.
fn pending_words(j: &datum_core::db::PendingJoin) -> String {
    let from = j.from.as_deref().unwrap_or("the inviting device");
    if let Some(why) = &j.refused {
        return format!("could not join {from}'s sync chain: {why}. Ask {from} for a new link");
    }
    let until = j
        .expires
        .and_then(|at| chrono::DateTime::from_timestamp(at as i64, 0))
        .map(|at| format!(" (the invite holds until {})", local(&at.to_rfc3339())))
        .unwrap_or_default();
    format!(
        "waiting for its first sync: joined {from}'s sync chain from its link; syncing starts \
         when {from} or another device in the chain is online{until}{}{}",
        listed_words(&j.devices),
        vault_words(j.vault.as_deref()),
    )
}

/// A pending join in `--json`: what it says of itself, never its ticket.
fn pending_json(j: &datum_core::db::PendingJoin) -> Value {
    json!({"label": j.label, "from": j.from, "chain": j.chain, "expires": j.expires, "since": j.since, "refused": j.refused,
        "devices": j.devices, "vault": j.vault})
}

/// What an open chain says beside its members.
const OPEN: &str =
    "no admin: any device can add devices — `datum sync admin add` to protect the chain";

/// `datum sync …`. A session it ran bound this thread to the endpoint it
/// began as, and that ends with the command (da-otz0d): the next one here, a
/// REPL's next line, may purge or rekey the copy.
pub fn sync(cmd: SyncCommand, cli_db: Option<&str>, db: &Db) -> Result<()> {
    let is_tty = std::io::stdin().is_terminal();
    sync_with_io(
        cmd,
        cli_db,
        db,
        &mut BufReader::new(std::io::stdin()),
        is_tty,
    )
}

/// Test seam — [`sync`] with the reader a confirmation is answered on, and
/// whether it is a TTY, injected, as `db::purge_with_io` has them.
pub fn sync_with_io(
    cmd: SyncCommand,
    cli_db: Option<&str>,
    db: &Db,
    stdin: &mut dyn BufRead,
    is_tty: bool,
) -> Result<()> {
    let done = command(cmd, db, &mut |canonical| {
        confirmed(canonical, db, cli_db, stdin, is_tty)
    });
    db.sync_session_as(None);
    done
}

/// Without `--yes`, a destructive act once it has said what goes
/// (da-a2wyw): on a TTY, and of datum.day, it asks for the database's name,
/// as `db purge` does; anywhere else it changes nothing and names the command
/// as typed, with `--yes`. `canonical` is the command where nothing was typed.
fn confirmed(
    canonical: &str,
    db: &Db,
    cli_db: Option<&str>,
    stdin: &mut dyn BufRead,
    is_tty: bool,
) -> Result<bool> {
    // The hint is pasteable, so keeps the global `--db` / `--color` the
    // prompt's label, the command itself, leaves out.
    let (typed, label) =
        match crate::args::peek_intent_context().filter(|c| !c.raw_input.is_empty()) {
            Some(c) => {
                let argv = std::iter::once(String::new()).chain(c.raw_argv).collect();
                let (argv, _db) = crate::config::split_off_global_db_flag(argv);
                let (argv, _color) = crate::config::split_off_global_color_flag(argv);
                (c.raw_input, datum_parse::alias::shell_join(&argv[1..]))
            }
            None => (canonical.into(), canonical.into()),
        };
    if !is_tty && !super::question::page() {
        println!("nothing changed: `datum {typed} --yes` does it");
        return Ok(false);
    }
    let confirm = super::db::purge_confirmation_token(cli_db, db);
    super::db::confirm_by_name(&label, "", stdin, is_tty, &confirm)?;
    Ok(true)
}

fn command(cmd: SyncCommand, db: &Db, ask: &mut dyn FnMut(&str) -> Result<bool>) -> Result<()> {
    match cmd {
        SyncCommand::As(endpoint, cmd) => {
            db.sync_session_as(Some(&endpoint));
            command(*cmd, db, ask)?
        }
        SyncCommand::Now { verbose } => {
            db.sync_refuse_debug()?;
            let pending = db.sync_join_pending()?.is_some();
            if !pending && !db.sync_chain()?.exists() && db.sync_joining()?.is_empty() {
                println!("{NO_CHAIN}");
                return Ok(());
            }
            if let Some(at) = db.sync_paused()? {
                bail!(
                    "sync is paused on this copy since {}: `datum sync resume` to sync again",
                    local(&at)
                );
            }
            bind_device(db);
            #[cfg(feature = "net")]
            let records = super::sync_grant::records(db);
            #[cfg(feature = "net")]
            let synced = datum_sync::now_all(db, verbose);
            #[cfg(not(feature = "net"))]
            let synced: Result<()> = Err(anyhow::anyhow!(NO_NET));
            // The vault after the sessions, whichever failed (da-zi3ix). Its
            // exchange is a sync: with it, every member offline is no failure
            // (da_4b9wpna5).
            #[cfg(feature = "net")]
            let synced = match super::sync_vault::now(db) {
                Ok(x) => {
                    let exchanged = x.as_ref().is_some_and(|(_, done)| *done);
                    x.into_iter().for_each(|(l, _)| println!("{l}"));
                    match synced {
                        Err(e) if exchanged && e.is::<datum_sync::NoneSynced>() => Ok(()),
                        synced => synced,
                    }
                }
                // Said where the sessions' error is the one returned.
                Err(e) => {
                    if synced.is_err() {
                        println!("the vault: failed: {e:#}");
                    }
                    synced.and(Err(e.context("the vault")))
                }
            };
            if let Some(line) = summary(db)? {
                println!("{line}");
            }
            // What it brought for this device (da-n0uj1.4) is this device's
            // whichever session failed, and the sync's error stays (da-ogje9).
            #[cfg(feature = "net")]
            let synced = synced.and(super::sync_grant::redeem(db, records));
            // What the chain asks of this copy's datum (da-w8zp5), the same.
            #[cfg(feature = "net")]
            if let (Err(e), Some(exe)) = (&synced, super::sync_upgrade::follow(db, false)) {
                super::sync_upgrade::again(e, &exe)?;
            }
            synced?
        }
        SyncCommand::Pin { version, admin_key } => {
            super::sync_upgrade::pin(db, version, admin_key.as_deref())?
        }
        #[cfg(feature = "net")]
        SyncCommand::Upgrade => super::sync_upgrade::ask(db)?,
        SyncCommand::Pause => {
            ensure!(db.sync_chain()?.exists(), NO_CHAIN);
            match db.sync_set_paused(true)? {
                Some(at) => println!("sync was already paused, since {}", local(&at)),
                None => println!(
                    "sync paused: this copy neither sends nor receives until `datum sync resume`"
                ),
            }
        }
        SyncCommand::Relay { set } => {
            if let Some(url) = set {
                let url = url.as_deref().map(relay_bound).transpose()?;
                db.sync_set_relay(url.as_deref())?;
            }
            match db.sync_relay()? {
                Some(url) => println!("relay {url}"),
                None => println!("relay n0 (default)"),
            }
        }
        SyncCommand::Resume => match db.sync_set_paused(false)? {
            Some(at) => println!("sync resumed (paused since {})", local(&at)),
            None => println!("sync was not paused"),
        },
        SyncCommand::Vector { provisional } => {
            let vector = db.sync_vector()?;
            match provisional {
                true => println!(
                    "{}",
                    json!({ "vector": vector, "provisional": db.sync_provisional()? })
                ),
                false => println!("{}", serde_json::to_string(&vector)?),
            }
        }
        SyncCommand::Ops {
            since,
            asked,
            overlap,
            peer,
            limit,
        } => {
            let since: BTreeMap<String, i64> = match since {
                Some(v) => serde_json::from_str(&v)
                    .with_context(|| format!("--since is not a version vector: {v}"))?,
                None => BTreeMap::new(),
            };
            let asked: datum_core::db::Runs = match asked {
                Some(r) => serde_json::from_str(&r)
                    .with_context(|| format!("--asked is not runs of seqs: {r}"))?,
                None => Default::default(),
            };
            for line in db.sync_ops_round(&since, &asked, overlap, peer.as_deref(), limit)? {
                println!("{line}");
            }
        }
        SyncCommand::Records => {
            for line in db.sync_chain_records()? {
                println!("{line}");
            }
        }
        SyncCommand::Hold => {
            let mut input = String::new();
            std::io::stdin().read_to_string(&mut input)?;
            db.sync_hold_records(&input)?;
        }
        SyncCommand::Standing { chain } => {
            let mut input = String::new();
            std::io::stdin().read_to_string(&mut input)?;
            let device = datum_core::db::chain::read_admin_secret(&input)
                .context("stdin is not a device secret, 32 bytes in hex")?;
            println!("{}", db.sync_standing_claim(&device, &chain)?);
        }
        SyncCommand::Known => {
            for p in db.sync_known_peers()? {
                if !p.addrs.is_empty() {
                    println!("{}", p.addrs);
                }
            }
        }
        SyncCommand::Apply { show } => {
            let mut input = String::new();
            std::io::stdin().read_to_string(&mut input)?;
            let s = db.sync_apply(&input)?;
            // A session's apply (datum.day's transport): the refusals are
            // the summary's, as the native session reports them, not a failure.
            if show == ShowFlag::Json {
                let out = json!({
                    "applied": s.applied, "already_had": s.already_had, "held": s.held, "held_why": s.held_why,
                    "conflicts": s.conflicts, "refused": s.refused,
                });
                println!("{out}");
                return Ok(());
            }
            for why in &s.refused {
                eprintln!("refused: {why}");
            }
            println!(
                "applied {} · already had {} · held {} · conflicts {}",
                s.applied, s.already_had, s.held, s.conflicts
            );
            if !s.refused.is_empty() {
                anyhow::bail!("{} op(s) refused", s.refused.len());
            }
        }
        SyncCommand::Leave {
            alone,
            dry_run,
            force,
        } => {
            let chain = db.sync_chain()?;
            ensure!(chain.exists(), NO_CHAIN);
            let mut told = None;
            match alone {
                true => db.sync_chain_leave_alone(dry_run)?,
                false if dry_run => {}
                false => {
                    if !force && chain.dissolved().is_none() {
                        told = depart(db, &chain.id, "datum sync chain leave")?;
                    }
                    db.sync_chain_leave()?
                }
            }
            if !dry_run {
                println!(
                    "left sync chain {}: this copy is in none, its entries kept",
                    chain.id
                );
                if let Some(told) = told {
                    println!(
                        "its departure is with {}: every member learns of it through them",
                        told.join(", ")
                    );
                }
                if !alone {
                    println!(
                        "new endpoint key {}: an invite from this copy starts a new chain",
                        db.sync_endpoint_id()?
                    );
                }
            }
        }
        // Run before the database opens (`datum-cli`), as no open here reads
        // the file it is for: on a line of several, or in the REPL, it is not.
        SyncCommand::Reenter => bail!(
            "sync chain reenter runs alone, on a file a newer datum migrated: \
             `datum sync chain reenter`"
        ),
        SyncCommand::Rekey => {
            println!("new endpoint key {}", db.sync_rekey()?);
            println!(
                "the new key is no member of this copy's sync chain: join it again with an invite"
            );
        }
        SyncCommand::Verify {
            ordered,
            verbose,
            peer,
        } => {
            let peer = peer.as_deref();
            let (hash, per_column) = match ordered || verbose {
                true => db.sync_state_hash_ordered(peer)?,
                false => Default::default(),
            };
            match ordered {
                true => println!("{hash}"),
                false => println!("{}", db.sync_state_hash(peer)?),
            }
            if verbose {
                for (column, hash) in per_column {
                    println!("  {column:<24} {hash}");
                }
            }
        }
        SyncCommand::Digest { peer } => {
            println!("{}", json!(db.sync_digest(peer.as_deref())?));
        }
        SyncCommand::Held { peer } => {
            let mut input = String::new();
            std::io::stdin().read_to_string(&mut input)?;
            let hids: Vec<String> =
                serde_json::from_str(&input).context("stdin is not a JSON array of hids")?;
            println!("{}", json!(db.sync_held(peer.as_deref(), &hids)?));
        }
        SyncCommand::Grid { show } => super::sync_grid::grid(db, show == ShowFlag::Json)?,
        SyncCommand::Refold { dry_run, show } => {
            super::sync_diagnose::refold(db, dry_run, show == ShowFlag::Json)?
        }
        SyncCommand::Admin {
            act,
            who,
            label,
            admin_key,
            allow_unlock,
            allow_unproven,
        } => {
            let chain = db.sync_chain()?;
            ensure!(chain.exists(), NO_CHAIN);
            // `expel --unjoin --wipe` writes two, under one approval: what it
            // wrote withdrawn, then its copy ordered deleted. An expel of a
            // device's endpoint revokes its standing admission too (da-zkwiu),
            // or the device's next copy would be admitted again.
            let mut first = vec![];
            // A record that demotes or expels stands to the subject's ops this
            // copy holds (da-l0as8): its ops past them are judged by it,
            // whatever HLC they carry.
            let stands_to =
                |m: &str| -> Result<i64> { Ok(db.sync_vector()?.get(m).copied().unwrap_or(0)) };
            let (record, said) = match act {
                SyncAdminAct::Expel {
                    unjoin,
                    wipe,
                    yes,
                    show,
                } => {
                    // An agent's expel is one record naming each of its
                    // sessions to its head here (docs/sync-vault.md §4.2).
                    if let Some(device) = agent_named(&chain, &who).filter(|_| !unjoin && !wipe) {
                        let sessions = sessions_of(db, &chain, &device)?;
                        let n = sessions.as_object().map_or(0, |s| s.len());
                        let r = json!({"type": "revoke_standing", "chain": chain.id,
                            "device": device, "sessions": sessions,
                            "created": chrono::Utc::now().to_rfc3339()});
                        sign(db, r, &chain, admin_key.as_deref())?;
                        println!(
                            "expelled {who}: its code admits no new session, and its {n} \
                             session(s) sync no more; what they wrote stays"
                        );
                        return Ok(());
                    }
                    let m = match (member(&chain, &who), agent_named(&chain, &who)) {
                        (Ok(m), _) => m,
                        (Err(_), Some(_)) => bail!(
                            "{who} is an agent's code: a plain expel revokes it and its sessions; \
                             name one session by its id to unjoin or wipe it"
                        ),
                        (Err(e), None) => return Err(e),
                    };
                    let it = chain.member(&m);
                    let mut taken = None;
                    if unjoin {
                        let purged = it.and_then(|m| m.purged.as_deref());
                        let p = db.sync_purge_preview(&m)?;
                        if show == ShowFlag::Json && !yes {
                            let out = json!({
                                "endpoint": m, "label": it.map(|m| m.label.as_str()), "created": p.created,
                                "edited": p.edited, "deleted": p.deleted, "defined": p.defined, "first": p.first,
                                "last": p.last, "purged": purged.map(chain::hlc_time),
                            });
                            println!("{out}");
                            return Ok(());
                        }
                        ensure!(
                            purged.is_none(),
                            "{who} is unjoined already: a fresh invite brings it back, its ops with it"
                        );
                        taken = Some(unjoin_words(&who, &m, &p));
                    }
                    if wipe {
                        ensure!(
                            m != db.sync_endpoint_id()?,
                            "{who} is this copy: `datum sync chain leave` takes it out of the chain, \
                             and `datum db purge --leave` deletes it too"
                        );
                        ensure!(
                            it.is_some_and(|m| m.left.is_none()),
                            "{who} left this chain: it is no copy of it any more"
                        );
                        ensure!(
                            it.is_some_and(|m| m.erase.is_none()),
                            "{who} is ordered to delete its copy already"
                        );
                    }
                    let limit = wipe_limit(unjoin);
                    let (preview, mut done) = match (&taken, wipe) {
                        (None, false) => (
                            String::new(),
                            format!("expelled {who}: it syncs no more and keeps its copy; what it wrote stays"),
                        ),
                        (Some(what), false) => (
                            what.clone(),
                            format!("unjoined: {what}\na fresh invite brings it back, its ops with it"),
                        ),
                        (None, true) => (
                            format!("{who} is expelled, and asked to delete its copy of this database: {limit}"),
                            format!("expelled {who}, and asked it to delete its copy of this database: {limit}"),
                        ),
                        (Some(what), true) => (
                            format!("{what}\n{who} is asked to delete its copy of this database: {limit}"),
                            format!(
                                "unjoined: {what}\nasked {who} to delete its copy of this database: {limit}\n\
                                 a fresh invite brings it back, its ops with it"
                            ),
                        ),
                    };
                    if !yes && (unjoin || wipe) {
                        println!("{preview}");
                        let flags = [(unjoin, " --unjoin"), (wipe, " --wipe")]
                            .map(|(on, flag)| if on { flag } else { "" })
                            .concat();
                        if !ask(&format!("sync chain expel {who}{flags}"))? {
                            return Ok(());
                        }
                    }
                    let record = match (unjoin, wipe) {
                        (false, false) => "revoke",
                        (true, false) => "purge",
                        (false, true) => "erase",
                        (true, true) => {
                            first.push(json!({"type": "purge", "endpoint": m}));
                            "erase"
                        }
                    };
                    let device = it.and_then(|m| m.device.as_deref());
                    if let Some(d) = device
                        .filter(|d| chain.standings.get(*d).is_some_and(|s| s.revoked.is_none()))
                    {
                        let sessions = sessions_of(db, &chain, d)?;
                        first.push(
                            json!({"type": "revoke_standing", "device": d, "sessions": sessions}),
                        );
                        done += "\nits device's standing admission is revoked: no new copy of it is admitted";
                    }
                    // What a signed-in device took with it (da-k04lr): nothing that signs.
                    if chain.admins.iter().any(|a| a.label == ACCOUNT) {
                        done += "\nsigned in to your account or not, it held no key that signs for it: \
                                 the account's admin acts ask your passkey";
                    }
                    let mut r = json!({"type": record, "endpoint": m});
                    if record != "purge" {
                        r["seq"] = stands_to(&m)?.into();
                    }
                    (r, done)
                }
                SyncAdminAct::Role { role, filter } => {
                    let m = member(&chain, &who)?;
                    // Only its standing grants an agent more than a writer's reach (da-10145).
                    ensure!(
                        !(role.as_str() == "member" && chain.agent(&m).is_some()),
                        "{}",
                        super::sync_agent::AT_MOST_A_WRITER
                    );
                    let role = role.as_str();
                    let filter = resolve(db, filter)?;
                    // Nothing to sign: in a locked chain, a passkey tap for nothing.
                    let now = chain
                        .member(&m)
                        .map(|m| (m.role().as_str(), m.filter.clone()));
                    let was = |f: &chain::Filter| {
                        filter.as_ref().is_some_and(|g| {
                            (&g.fields, g.window, g.specs) == (&f.fields, f.window, f.specs)
                        })
                    };
                    ensure!(
                        !now.as_ref().is_some_and(
                            |(r, f)| *r == role && f.as_ref().map_or(filter.is_none(), was)
                        ),
                        "{who} is already a {role}{}",
                        filter
                            .as_ref()
                            .map(|f| format!(" of those fields ({})", f.describe()))
                            .unwrap_or_default()
                    );
                    let seq = stands_to(&m)?;
                    let mut r = json!({"type": "role", "endpoint": m, "role": role, "seq": seq});
                    let said = match &filter {
                        Some(f) => {
                            for (k, v) in f.to_json().as_object().into_iter().flatten() {
                                r[k] = v.clone();
                            }
                            format!("{who} is a {role}, {}", f.describe())
                        }
                        None => format!("{who} is a {role}"),
                    };
                    (r, said)
                }
                SyncAdminAct::AddAdmin => {
                    // A passkey naming its account adds that key too, in one approval:
                    // datum.day moving a chain to one passkey for signing in and admin (da-wsx4k).
                    // `{"account"}` with no passkey is the account key alone: datum.day's «Use
                    // login key as admin» where it never saw the passkey's public key (da-3y39q).
                    let json = serde_json::from_str::<Value>(&who).ok();
                    let account = json.as_ref().and_then(|v| v["account"].as_str());
                    let alone = json.as_ref().is_some_and(|v| v.get("publicKey").is_none());
                    if let Some(a) = account {
                        let public = a
                            .strip_prefix("ed25519:")
                            .and_then(chain::read_admin_secret);
                        let public = public.with_context(|| format!("not an account key: {a}"))?;
                        // Alone, an open chain's first admin locks it (da-dlguk): the key
                        // proven by the account signed in here, as datum.day's «Use login key
                        // as admin» proves it. A locked chain's admin signs for it.
                        let locks = alone && chain.is_open();
                        let me = if locks { self::account()? } else { None };
                        if locks && me.as_ref().is_none_or(|m| m.public != public) {
                            if let Some(m) =
                                me.filter(|_| std::env::var_os("DATUM_ACCOUNT").is_some())
                            {
                                bail!(
                                    "{a} is not the account signed in here ({}): no admin added",
                                    m.key
                                );
                            }
                            if !allow_unproven {
                                let q = format!("{a} is a key this device can't prove: lock this chain under it?");
                                let yes = std::io::stdin().is_terminal()
                                    && super::question::is_yes(
                                        &super::question::Question::yes_no(q, "lock", Some(false))
                                            .ask()?,
                                    );
                                ensure!(yes, "{a} is no account signed in here, and the first admin locks this chain: \
                                    sign in with its passkey (`datum sync login`), or pass --allow-unproven to lock it under that key");
                            }
                        }
                    }
                    let (key, l) = match (account, who.trim_start().starts_with('{')) {
                        (Some(a), true) if alone => (a.to_string(), ACCOUNT.to_string()),
                        (Some(a), true) => {
                            ensure!(
                                !chain.is_open(),
                                r#"an open chain takes its first admin alone: add the passkey, or {{"account":…}} alone, then the other"#
                            );
                            if !chain.admins.iter().any(|x| x.key == a) {
                                first
                                    .push(json!({"type": "add_admin", "key": a, "label": ACCOUNT}));
                            }
                            passkey(&who)?
                        }
                        (_, true) => passkey(&who)?,
                        (_, false) => (
                            chain::ed25519_admin_key(&key_file(&who, true)?),
                            file_label(&who),
                        ),
                    };
                    let label = checked(label.unwrap_or(l))?;
                    let r = json!({"type": "add_admin", "key": key, "label": label});
                    (r, format!("added admin {label}"))
                }
                SyncAdminAct::RemoveAdmin => {
                    let hits: Vec<_> = chain
                        .admins
                        .iter()
                        .filter(|a| names(&who, &a.label, &a.key))
                        .collect();
                    let [a] = hits.as_slice() else {
                        bail!("{who} names {} admins of this chain", hits.len());
                    };
                    let mut r = json!({"type": "remove_admin", "key": a.key});
                    if chain.admins.len() > 1 {
                        (r, format!("removed admin {}", a.label))
                    } else {
                        ensure!(
                            allow_unlock,
                            "this is the last admin: removing it UNLOCKS the chain, so any device but an agent can add, expel or rename devices. Pass --allow-unlock to do it"
                        );
                        r["unlock"] = true.into();
                        (r, format!("removed admin {}: the chain is unlocked, so any device but an agent can add, expel or rename devices", a.label))
                    }
                }
            };
            let created = chrono::Utc::now().to_rfc3339();
            let records = Iterator::chain(first.into_iter(), [record])
                .map(|mut r: Value| {
                    r["chain"] = chain.id.clone().into();
                    r["created"] = created.clone().into();
                    r
                })
                .collect();
            sign_all(db, records, &chain, admin_key.as_deref())?;
            println!("{said}");
        }
        SyncCommand::Purge {
            all,
            yes,
            admin_key,
        } => purge(db, all, yes, admin_key.as_deref(), ask)?,
        SyncCommand::Members { show, show_revoked } => {
            members(db, show == ShowFlag::Json, show_revoked)?
        }
        SyncCommand::AdminList { show } => admins(db, show == ShowFlag::Json)?,
        SyncCommand::Rename {
            who,
            label,
            user,
            admin_key,
            check,
        } => {
            let label = label.map(|l| l.map(checked).transpose()).transpose()?;
            let user = user.map(checked).transpose()?;
            if check {
                return Ok(());
            }
            // Its admission held, not yet applied, a copy names itself
            // all the same: the name is written once it applies (da_baqj2fba).
            let chain = db.sync_chain_served()?;
            ensure!(chain.exists(), NO_CHAIN);
            let mine = db.sync_endpoint_id()?;
            let target = match &who {
                Some(who) => member(&chain, who)?,
                None => mine.clone(),
            };
            // Another device is named by an admitted copy alone: what this
            // copy signs before its admission applies, the chain refuses.
            if target != mine && db.sync_admission_waits()? {
                bail!("{ADMITTING}: rename other devices once it is admitted");
            }
            let m = chain.member(&target).context(
                match target == mine && !db.sync_chain()?.exists() {
                    true => ADMITTING,
                    false => "this copy is not a member",
                },
            )?;
            // `--user` alone keeps the label (da-xza37).
            let label = label.unwrap_or_else(|| (!m.auto).then(|| m.label.clone()));
            if let Some(user) = &user {
                crate::config::set_username(user)?;
            }
            // An old describe says no host: there is nothing to assemble from.
            ensure!(
                label.is_some() || target == mine || m.host.is_some(),
                "{} has not said what it runs on, so there is no label to assemble for it: \
                 give it one, or run `datum sync chain rename --unset` on that copy",
                m.label
            );
            if target == mine {
                let kind = m.kind.as_deref().unwrap_or(kind());
                describe_as(db, label.as_deref(), kind, user.as_deref())?;
                if db.sync_admission_waits()? {
                    let name = label.as_deref().unwrap_or("its assembled name");
                    println!("{ADMITTING}: it is named {name} once admitted");
                    return Ok(());
                }
            } else {
                let record = json!({
                    "type": "describe", "chain": chain.id, "endpoint": target,
                    "client": m.client, "label": label.as_ref().unwrap_or(&m.label),
                    "auto": label.is_none(), "kind": m.kind,
                    "user": m.user, "host": m.host, "db": m.db,
                    "created": chrono::Utc::now().to_rfc3339(),
                });
                sign(db, record, &chain, admin_key.as_deref())?;
            }
            let now = db.sync_chain()?.member(&target).map(|n| n.label.clone());
            println!("renamed {} to {}", m.label, now.unwrap_or_default());
        }
        SyncCommand::Status {
            show,
            show_revoked,
            no_grants,
        } => status(db, show == ShowFlag::Json, show_revoked, no_grants)?,
        // The page's network worker runs the transport outside the CLI, and
        // the iroh key IS this secret. Handing it over widens nothing: the
        // page can already read the whole db file, `sync_local` included
        // (vividn, 2026-09-29, da-rcb5m). Hidden from help and completions.
        SyncCommand::EndpointKey => {
            // datum.day's sync leader asks it as it starts: its sync's start.
            bind_device(db);
            let key = db.sync_endpoint_secret()?;
            println!(
                "{}",
                key.iter().map(|b| format!("{b:02x}")).collect::<String>()
            );
        }
        SyncCommand::Holds => println!("{}", db.sync_holds()?),
        SyncCommand::PendingJoin {
            hold,
            about,
            label,
            username,
            refused,
            gave_way,
            clear,
        } => {
            if let Some(ticket) = hold {
                let about: Value = about
                    .map(|a| serde_json::from_str(&a))
                    .transpose()
                    .context("--about is not JSON")?
                    .unwrap_or_default();
                db.sync_join_hold(&datum_core::db::PendingJoin {
                    ticket,
                    label,
                    username,
                    from: about["from"].as_str().map(Into::into),
                    chain: about["chain"].as_str().map(Into::into),
                    expires: about["expires"].as_u64(),
                    role: about["role"].as_str().map(Into::into),
                    fields: serde_json::from_value(about["fields"].clone()).ok(),
                    // The account's list of the chain's devices, and its vault (da_buol0ko5).
                    devices: serde_json::from_value(about["devices"].clone()).unwrap_or_default(),
                    vault: about["vault"].as_str().map(Into::into),
                    ..Default::default()
                })?;
            }
            if let Some(why) = refused {
                db.sync_join_refused(&why)?;
            }
            if gave_way {
                db.sync_join_gave_way()?;
            }
            if clear {
                db.sync_join_clear()?;
            }
            println!("{}", json!(db.sync_join_pending()?));
        }
        SyncCommand::RecordSession {
            endpoint,
            vector,
            verify,
            error,
            offline,
            met,
        } => {
            let vector: Option<BTreeMap<String, i64>> = vector
                .map(|v| serde_json::from_str(&v))
                .transpose()
                .context("--vector is not a version vector")?;
            db.sync_record_session(
                &endpoint,
                vector.as_ref(),
                verify,
                error.as_deref(),
                offline,
            )?;
            if let Some(met) = met {
                db.sync_introduce(&met)?;
            }
        }
        SyncCommand::Handshake {
            endpoint,
            label,
            addr,
            invite,
            chain,
            holds,
            version,
            floor,
            records,
            dialed,
        } => {
            let (invite, chain) = (invite.as_deref(), chain.as_deref());
            let mut shown = String::new();
            if records {
                std::io::stdin().read_to_string(&mut shown)?;
            }
            let records = records.then_some(shown.as_str());
            // A refusal's kind on stdout, for datum.day's store (da-b6xh6).
            let added = db
                .sync_handshake(
                    &endpoint, &label, &addr, invite, chain, holds, records, dialed,
                )
                .inspect_err(|e| {
                    if let DatumError::Refused(kind, _) = e {
                        println!("{}", json!(kind));
                    }
                })?;
            // Recording never stops a sync (da-3zqyv).
            if let Some((datum, schema)) = version {
                if let Ok(Some(w)) = db.sync_record_version(&endpoint, &datum, schema, floor) {
                    eprintln!("⚠ {w}");
                }
            }
            println!("{}", if added { "added" } else { "known" });
        }
        SyncCommand::NewInvite {
            role,
            filter,
            expires_secs,
            admin_key,
        } => {
            let expires = std::time::Duration::from_secs(expires_secs);
            let caps = caps(db, role, filter)?;
            invite(db, expires, admin_key.as_deref(), caps, None, true)?;
        }
        SyncCommand::Approve { link } => {
            let mut records = chain::approve_records(&link)
                .context("not an approve link: https://datum.day/sync/approve#<record>")?;
            // A batch may start the chain: `chain invite --like` into a database in
            // none (da-7bjai).
            let starts = records[0]["type"] == "genesis";
            let chain = db.sync_chain()?;
            ensure!(starts || chain.exists(), NO_CHAIN);
            let mut code = String::new();
            std::io::stdin().read_line(&mut code)?;
            ensure!(!code.trim().is_empty(), "no approval code");
            let batch = (records.len() > 1).then(|| chain::batch(&records));
            for r in &mut records {
                if let Some(b) = &batch {
                    r["batch"] = b.clone();
                }
            }
            let admins = match starts {
                true => account::genesis_admins(&records[0]),
                false => chain.admins.clone(),
            };
            let sig = account::pick_approval(&admins, &records, &code);
            for r in &mut records {
                r["sig"] = sig.into();
            }
            let what: Vec<&str> = records
                .iter()
                .map(|r| r["type"].as_str().unwrap_or("record"))
                .collect();
            let what = what.join(", ");
            // A wipe approved here is ordered by this copy, which writes its
            // backup first as `order_wipe` does: datum.day's order was
            // refused for its signature, and removed its own (da-459uh).
            let backup = match what == "wipe" {
                true => Some(wipe_backup(db)?),
                false => None,
            };
            if starts && chain.dissolved().is_some() {
                db.sync_chain_leave()?;
            }
            for r in records {
                if let Err(e) = db.sync_chain_write(r, true) {
                    if let Some(Some(to)) = &backup {
                        let _ = std::fs::remove_file(to);
                    }
                    return Err(e.into());
                }
            }
            if starts {
                if let Err(e) = describe_self(db, None, kind()) {
                    eprintln!("⚠ this copy could not describe itself ({e}); `datum sync chain rename <LABEL>` tries again");
                }
            }
            match backup {
                Some(backup) => println!("approved: wipe; backup: {}", backup_words(backup)),
                None => println!("approved: {what}"),
            }
        }
        SyncCommand::Account {
            invite,
            record,
            relay,
            with,
            read,
            devices,
            seal,
            approve,
            renew,
        } => {
            let a = account()?.context(NOT_SIGNED_IN)?;
            let key = a.key.clone();
            let mut out = json!({"key": key, "name": account::z32(&a.public), "kept": a.kept()});
            let opened = |body: &str| account::open(body, &a.public, &a.seal);
            let sign = || a.sign().context(ASK_PASSKEY);
            if record {
                // As every bind reads it: the flag, the variable, then this copy's.
                let relay = match relay.or_else(|| std::env::var("DATUM_SYNC_RELAY").ok()) {
                    Some(url) => Some(url),
                    None => db.sync_relay()?,
                };
                let made = record_body(db, &a, relay, with.as_deref(), &Default::default())?;
                out["pages"] = made.as_ref().map_or(json!([]), |(_, p)| pages_json(p));
                out["body"] = made.map(|(body, _)| body).into();
            }
            if renew {
                #[cfg(feature = "net")]
                {
                    out["renew"] = renew_record(db, &a)?.into();
                }
                #[cfg(not(feature = "net"))]
                bail!("the account's chain list is renewed by a native datum");
            }
            if let Some(hex) = read {
                let r = opened(&hex).context("not this account's record")?;
                // Every chain it lists, and the database here holding or joining it, so a sign-in says
                // what it found as well as what it joined (da-0u543).
                let held = account_held(db)?;
                let here = |chain: &str| {
                    held.iter()
                        .find(|(c, _)| c == chain)
                        .map(|(_, n)| n.clone())
                };
                // Each chain's pages of devices by their pkarr names, which only
                // the PRF output derives (da_buol0ko5), and its vault's store.
                let names = |c: &account::Listed| -> Vec<String> {
                    let prf = a.prf.as_ref();
                    let each = prf.into_iter().flat_map(|p| {
                        (0..c.pages).map(|n| {
                            account::z32(&account::public(&account::page_key(p, &c.chain, n)))
                        })
                    });
                    each.collect()
                };
                out["listed"] = r
                    .chains
                    .iter()
                    .map(|c| {
                        json!({"chain": c.chain, "db": c.db, "here": here(&c.chain),
                            "vault": c.vault, "pages": names(c)})
                    })
                    .collect::<Vec<_>>()
                    .into();
                out["joins"] = account_joins(&held, r)?.into();
            }
            if let Some(given) = devices {
                out["devices"] = keep_devices(db, &a, &given)?;
            }
            if let Some(link) = seal {
                let prf = a.prf.context(ASK_PASSKEY)?;
                let (to, nonce) = login_of(&link)?;
                out["message"] = chain::seal_login(&to, &nonce, &prf)
                    .map_err(anyhow::Error::msg)?
                    .into();
                out["to"] = to.into();
            }
            if let Some(link) = approve {
                out["code"] = account::approve_ed25519(&link, &sign()?)
                    .context("not an approve link: https://datum.day/sync/approve#<record>")?
                    .into();
            }
            if let Some(id) = invite {
                let caps = json!({});
                let (secret, expires, id, mut record) =
                    invite_record(&id, std::time::Duration::from_secs(7 * 24 * 3600), caps);
                // Its secret goes to every member the joiner dials: it admits
                // this copy alone (da-3bkpl).
                record["redeemer"] = db.sync_endpoint_id()?.into();
                record["sig"] = chain::sign_ed25519(&record, &sign()?).into();
                out["secret"] = chain::carry_invite(&secret, &record).into();
                out["expires"] = expires.into();
                out["id"] = id.into();
            }
            println!("{out}");
        }
        #[cfg(feature = "net")]
        SyncCommand::Login { label, user } => login(db, label, user)?,
        #[cfg(not(feature = "net"))]
        SyncCommand::Login { .. } => bail!(NO_NET),
        SyncCommand::Logout => {
            let path = crate::config::account_path()?;
            match crate::config::forget_account()? {
                true => println!(
                    "signed out: {} is gone, and this device no longer reads your account's chains. It held no key that signs for the account: each admin act asks your passkey",
                    path.display()
                ),
                false => println!("not signed in: `datum sync login` signs in"),
            }
            if std::env::var_os("DATUM_ACCOUNT").is_some() {
                println!("DATUM_ACCOUNT still signs this process in");
            }
        }
        SyncCommand::Vault(act) => super::sync_vault::run(db, act)?,
        SyncCommand::Qr { text } => {
            let code = qrcode::QrCode::new(text.as_bytes())?;
            println!("{}", code.render::<qrcode::render::svg::Color>().build());
        }
        SyncCommand::Ack { who: Some(who), .. } => {
            ensure!(db.sync_ack(&who)? > 0, "nothing to acknowledge for {who}");
            println!("acknowledged {who}");
        }
        // `--all`: every notice pending, each named, so none goes unseen.
        SyncCommand::Ack { all: true, .. } => {
            let notices = said(db, db.sync_notices_unacked()?);
            if notices.is_empty() {
                println!("nothing to acknowledge");
            }
            for (n, text) in notices {
                db.sync_ack(n.who())?;
                println!("acknowledged {text}");
            }
        }
        // Bare: the one notice pending, or the list to name one from.
        SyncCommand::Ack { who: None, .. } => match said(db, db.sync_notices_unacked()?).as_slice()
        {
            [] => bail!("nothing to acknowledge"),
            [(n, text)] => {
                db.sync_ack(n.who())?;
                println!("acknowledged {text}");
            }
            many => bail!(
                "{} to acknowledge; name one, or `datum sync chain ack --all`:\n{}",
                many.len(),
                many.iter()
                    .map(|(n, text)| format!("  ⚠ {text} — `datum sync chain ack {}`", n.who()))
                    .collect::<Vec<_>>()
                    .join("\n")
            ),
        },
        #[cfg(feature = "net")]
        SyncCommand::Invite {
            role,
            filter,
            qr,
            expires_secs,
            label,
            user,
            admin_key,
        } => {
            let starts = !db.sync_chain()?.exists();
            // A first invite enters this device in the chain it starts (da-xza37).
            let label = match starts {
                true => entering(label, user)?,
                false => {
                    if let Some(user) = user.map(checked).transpose()? {
                        crate::config::set_username(&user)?;
                        bind_device(db);
                    }
                    label.map(checked).transpose()?
                }
            };
            let expires = std::time::Duration::from_secs(expires_secs);
            // The daemon leaves the copy to the invite: a joiner it admitted
            // would never be seen here, which waits out the expiry (da-apd52).
            let _held = super::sync_daemon::first_sync(db)?;
            let caps = caps(db, role, filter)?;
            match (caps.get("fields"), chain::Filter::from_json(&caps)) {
                (Some(f), Some(c)) if f.as_array().is_some_and(Vec::is_empty) && !c.specs => {
                    eprintln!("the redeemer is a writer sent only the chain's records")
                }
                (_, Some(c)) if !c.by_field() => {
                    eprintln!("the redeemer is a {}, {}", role.as_str(), c.describe())
                }
                (Some(f), _) => {
                    let role = role.as_str();
                    eprintln!("the redeemer is a {role} sent only {f}, each with its spec")
                }
                _ => {}
            }
            if role == datum_parse::cli::SyncRole::Writer {
                let fields = caps["fields"].as_array().into_iter().flatten();
                let fields: Vec<String> =
                    fields.filter_map(|f| f.as_str().map(Into::into)).collect();
                eprintln!("it writes {}", datum_core::db::writer::writes_said(&fields));
            }
            let (secret, expires_at, _) = invite(
                db,
                expires,
                admin_key.as_deref(),
                caps,
                label.as_deref(),
                false,
            )?;
            if starts {
                super::sync_daemon::auto_install(db);
            }
            datum_sync::offer(db, &secret, expires, &local(&expires_at), qr)?
        }
        #[cfg(feature = "net")]
        SyncCommand::Join {
            ticket,
            label,
            user,
        } => {
            db.sync_refuse_debug()?;
            let ticket = match ticket {
                Some(t) => t,
                None => {
                    let mut t = String::new();
                    std::io::stdin().read_to_string(&mut t)?;
                    t
                }
            };
            let label = entering(label, user)?;
            let username = crate::config::username();
            let joins = !db.sync_chain()?.exists();
            let _first = super::sync_daemon::first_sync(db)?;
            // Admitted, it is a member whether or not its first sync ends:
            // unserved, every other copy times out on it (da-shfv4, da-qr7gz).
            // Stored, the join is the daemon's to finish (da-4qpwf).
            let install = || {
                if joins {
                    super::sync_daemon::auto_install(db);
                }
            };
            let held = || {
                install();
                super::sync_daemon::installed()
            };
            datum_sync::connect(
                db,
                &ticket,
                label.as_deref(),
                username.as_deref(),
                &held,
                &install,
                std::time::Duration::ZERO,
            )?;
        }
        SyncCommand::Agent {
            label,
            level,
            role,
            filter,
            any_entry,
            expires_secs,
            admin_key,
            show,
        } => super::sync_agent::agent(
            db,
            label,
            &level,
            role,
            filter,
            any_entry,
            expires_secs,
            admin_key.as_deref(),
            show == ShowFlag::Json,
        )?,
        #[cfg(feature = "net")]
        SyncCommand::Restore { code } => {
            db.sync_refuse_debug()?;
            super::sync_agent::restore(db, code)?
        }
        #[cfg(feature = "net")]
        SyncCommand::Diff { who, show } => {
            let chain = db.sync_chain()?;
            ensure!(chain.exists(), NO_CHAIN);
            let m = member(&chain, &who)?;
            ensure!(m != db.sync_endpoint_id()?, "{who} is this copy");
            let label = chain.member(&m).map_or(who.as_str(), |m| &m.label);
            super::sync_diagnose::diff(db, &m, label, show == ShowFlag::Json)?
        }
        SyncCommand::Grant {
            device,
            role,
            name,
            expires_secs,
            admin_key,
            ticket,
        } => super::sync_grant::grant(
            db,
            &device,
            role,
            name.as_deref(),
            std::time::Duration::from_secs(expires_secs),
            admin_key.as_deref(),
            ticket.as_ref().map(|(t, i)| (t.as_str(), i.as_str())),
        )?,
        SyncCommand::GrantLike {
            like,
            devices,
            expires_secs,
            admin_key,
            defer,
        } => super::sync_grant::grant_like(
            db,
            &like,
            devices.as_deref(),
            std::time::Duration::from_secs(expires_secs),
            admin_key.as_deref(),
            defer,
        )?,
        #[cfg(feature = "net")]
        SyncCommand::Run => {
            db.sync_refuse_debug()?;
            bind_device(db);
            let path = db
                .conn()
                .path()
                .filter(|p| !p.is_empty())
                .map(std::path::PathBuf::from);
            let grants = super::sync_grant::Watch::default();
            let up = |at| {
                if let Some(path) = &path {
                    super::sync_grant::say_where(path.clone(), at)
                }
            };
            super::sync_vault::beside(path.clone(), || {
                datum_sync::run_aside(db, up, || {
                    grants.tick(db);
                    super::sync_upgrade::follow(db, true);
                    path.as_deref()
                        .is_some_and(super::sync_daemon::in_first_sync)
                })
            })?
        }
        #[cfg(feature = "net")]
        SyncCommand::Daemon(act) => super::sync_daemon::daemon(act)?,
        #[cfg(not(feature = "net"))]
        _ => bail!(NO_NET),
    }
    Ok(())
}

#[cfg(not(feature = "net"))]
const NO_NET: &str = "peer-to-peer sync is not in this build (no networking)";

/// `datum sync chain reenter` (da-vcu8a) of the file at `path`, which a newer
/// datum migrated past this one's schema and so no handle opens.
pub fn reenter(path: &std::path::Path) -> Result<()> {
    let r = Db::sync_reenter(path)?;
    println!(
        "sync chain reenter: {} was at schema v{}, past this datum's v{CURRENT_SCHEMA_VERSION}",
        path.display(),
        r.schema
    );
    println!(
        "  kept: the file as it was, whole, at {}",
        r.backup.display()
    );
    println!("  kept: this copy's endpoint key, so it stays the member it was");
    for kept in &r.kept {
        println!("  in the backup alone, which this datum cannot hold: {kept}");
    }
    let db = Db::open(&path.to_string_lossy())?;
    super::db::refetch(&db, &r.sources);
    let drained = db.drain_spool()?;
    match drained.stuck {
        None if r.queued > 0 => {
            println!(
                "replayed {} change(s) made there that no member held",
                r.queued
            );
            #[cfg(feature = "net")]
            if let Err(e) = datum_sync::now_all(&db, false) {
                println!("not sent yet ({e:#}): `datum sync` sends them");
            }
        }
        None => {}
        Some(e) => println!(
            "{} change(s) made there that no member held wait to land once its own are back \
             ({e}): `datum sync`",
            r.queued
        ),
    }
    Ok(())
}

/// Bare `datum sync`'s one line: how the members stand after it (none
/// when there are none: the sync has said so).
fn summary(db: &Db) -> Result<Option<String>> {
    let peers: Vec<_> = db
        .sync_status()?
        .into_iter()
        .filter(|p| !p.revoked)
        .collect();
    let states: Vec<String> = ["synced", "pending", "offline", "error", "never"]
        .iter()
        .map(|s| (s, peers.iter().filter(|p| p.state == *s).count()))
        .filter(|(_, n)| *n > 0)
        .map(|(s, n)| format!("{n} {s}"))
        .collect();
    Ok((!states.is_empty())
        .then(|| format!("{} · `datum sync status` for more", states.join(" · "))))
}

/// A reader's or writer's filter as the chain records it (da-u81u1): its fields — a
/// kit's, those it holds specs for here — and how many fields the database
/// has, those named included; its window and whether it is sent every spec
/// (da-nflkk).
fn resolve(db: &Db, filter: Option<SyncFilter>) -> Result<Option<chain::Filter>> {
    let Some(filter) = filter else {
        return Ok(None);
    };
    let fields: Option<std::collections::BTreeSet<String>> = match filter.fields {
        None => None,
        Some(SyncFields::Named(f)) => Some(f.into_iter().collect()),
        Some(SyncFields::Kit(k)) => {
            let specs = db.load_specs_by_kit(&k)?;
            ensure!(!specs.is_empty(), "kit {k} has no fields in this database");
            Some(specs.into_iter().map(|s| s.field).collect())
        }
    };
    let mut all: std::collections::BTreeSet<String> = db.distinct_fields()?.into_iter().collect();
    all.extend(fields.iter().flatten().cloned());
    Ok(Some(chain::Filter {
        of: fields.as_ref().map_or(0, |_| all.len() as i64),
        fields,
        window: filter.window_secs.map(|w| w as i64),
        specs: filter.specs,
    }))
}

/// An invite's `caps`: a member's `{}`, a reader's or writer's role, and
/// its filter.
pub(super) fn caps(db: &Db, role: chain::Role, filter: Option<SyncFilter>) -> Result<Value> {
    let mut caps = match role {
        chain::Role::Member => json!({}),
        r => json!({"role": r.as_str()}),
    };
    if let Some(f) = resolve(db, filter)? {
        for (k, v) in f.to_json().as_object().into_iter().flatten() {
            caps[k] = v.clone();
        }
    }
    Ok(caps)
}

/// Write an invite any member admits the redeemer of, starting an open
/// chain with this copy its first member when it is in none: its secret,
/// which only the ticket carries, when it expires, and its id. `caps`: what the
/// redeemer is admitted as — a reader (da-9yvb6), filtered (da-u81u1) or
/// not. `label`: what this copy is named, in a chain it starts or the one it
/// is in (da-ey3hz). `print`: say the secret on
/// stdout before the record is signed, so a run that stops at an approve
/// link has handed it over (datum.day signs with `sync approve`, da-bjxts).
pub(super) fn invite(
    db: &Db,
    expires: std::time::Duration,
    admin_key: Option<&str>,
    caps: Value,
    label: Option<&str>,
    print: bool,
) -> Result<(String, String, String)> {
    let mut chain = db.sync_chain()?;
    // A purge dissolved it (da-qzrj9): the new chain is a new copy's.
    if chain.dissolved().is_some() {
        db.sync_chain_leave()?;
        chain = db.sync_chain()?;
    }
    let starts = !chain.exists();
    let name = label.map_or_else(copy_label, String::from);
    // The chain stands without it: a failure here is no reason to fail.
    let describe = || {
        if let Err(e) = describe_self(db, label, kind()) {
            eprintln!("⚠ this copy could not describe itself ({e}); `datum sync chain rename <LABEL>` tries again");
        }
    };
    let mut records = Vec::new();
    if starts {
        let mut genesis = json!({
            "type": "genesis", "chain": datum_core::ids::new_ulid().to_lowercase(),
            "admins": [], "label": name, "created": chrono::Utc::now().to_rfc3339(),
        });
        chain = Chain::default();
        chain.id = genesis["chain"].as_str().unwrap_or_default().into();
        // Signed in, the chain is the account's: its key an admin (da-nf1p4),
        // the genesis approved with the invite, a passkey asked once (da-k04lr).
        match account()? {
            Some(a) => {
                genesis["admins"] = json!([{"key": a.key, "label": ACCOUNT}]);
                // Its sign-in passkey too, as a passkey admin: one passkey for both (da-wsx4k).
                if let Some((key, label)) = a
                    .passkey
                    .as_ref()
                    .and_then(|p| passkey(&p.to_string()).ok())
                {
                    if let Some(admins) = genesis["admins"].as_array_mut() {
                        admins.push(json!({"key": key, "label": label}));
                    }
                }
                chain.admins = account::genesis_admins(&genesis);
                records.push(genesis);
            }
            None => {
                db.sync_chain_write(genesis, true)?;
                describe();
            }
        }
        eprintln!(
            "started sync chain {}; this copy is its first member",
            chain.id
        );
    }
    // Whom it admits, for the ticket datum.day makes of it (da-wm9wb).
    let mut said = json!({"role": caps["role"].as_str().unwrap_or("member")});
    if let Some(fields) = caps.get("fields") {
        said["fields"] = fields.clone();
    }
    let (secret, expires_at, id, record) = invite_record(&chain.id, expires, caps);
    if print {
        (said["secret"], said["expires"], said["id"]) = (
            secret.clone().into(),
            expires_at.clone().into(),
            id.clone().into(),
        );
        println!("{said}");
    }
    records.push(record);
    let genesis = records.len() > 1;
    sign_all(db, records, &chain, admin_key)?;
    if genesis {
        describe();
    }
    // In a chain it was in, only once the invite is signed: a refused
    // invite renames nothing.
    if !starts && label.is_some() {
        describe();
    }
    Ok((secret, expires_at, id))
}

/// An account admin's label (da-nf1p4).
const ACCOUNT: &str = "account";

const NOT_SIGNED_IN: &str = "not signed in: `datum sync login` signs in with a passkey";

/// The account this process is signed in to (da-nf1p4): its key, its public
/// half and its seal key, which read the account's record; and its PRF
/// output only where a passkey was just asked for it, which alone signs.
/// datum.day's kept form also names the passkey it signed in with
/// (da-wsx4k): its public key, as `admin add` takes it, which a chain
/// started signed in lists as an admin beside the account key.
pub(crate) struct Account {
    pub(super) key: String,
    pub(super) public: [u8; 32],
    pub(super) seal: [u8; 32],
    pub(super) prf: Option<[u8; 32]>,
    passkey: Option<Value>,
}

impl Account {
    /// A passkey's PRF output, as hex, or what a device keeps: `{"key", "seal"}`.
    fn read(text: &str) -> Option<Account> {
        if let Some(prf) = chain::read_admin_secret(text) {
            let keys = chain::account_keys(&prf);
            return Some(Account {
                key: chain::ed25519_admin_key(&keys.sign),
                public: account::public(&keys.sign),
                seal: keys.seal,
                prf: Some(prf),
                passkey: None,
            });
        }
        let v: Value = serde_json::from_str(text).ok()?;
        let key = v["key"].as_str()?;
        Some(Account {
            public: chain::read_admin_secret(key.strip_prefix("ed25519:")?)?,
            seal: chain::read_admin_secret(v["seal"].as_str()?)?,
            key: key.into(),
            prf: None,
            passkey: v
                .get("passkey")
                .filter(|p| passkey(&p.to_string()).is_ok())
                .cloned(),
        })
    }

    /// What a device keeps of it: no PRF output, so it signs nothing (da-k04lr).
    fn kept(&self) -> String {
        let mut kept = json!({"key": self.key, "seal": hexed(&self.seal)});
        if let Some(p) = &self.passkey {
            kept["passkey"] = p.clone();
        }
        kept.to_string()
    }

    /// The account key's secret: only from a PRF output in hand.
    pub(super) fn sign(&self) -> Option<[u8; 32]> {
        self.prf.map(|p| chain::account_keys(&p).sign)
    }

    pub(super) fn signs(&self) -> bool {
        self.prf.is_some()
    }
}

#[cfg(feature = "net")]
/// `curl` to `url` (as `datum upgrade` fetches), `put` the body of a PUT,
/// waiting `secs` at most: the HTTP status and what came back.
fn relay_call(url: &str, put: Option<&[u8]>, secs: u32) -> Result<(u16, Vec<u8>)> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut cmd = Command::new("curl");
    cmd.args([
        "-sS",
        "--max-time",
        &secs.to_string(),
        "-o",
        "-",
        "-w",
        "%{http_code}",
    ]);
    if put.is_some() {
        cmd.args(["-X", "PUT", "-H", "Expect:", "--data-binary", "@-"]);
    }
    let mut child = cmd
        .arg(url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("running curl")?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(put.unwrap_or_default())?;
    let got = child.wait_with_output()?;
    let out = got.stdout;
    let code = (out.len() >= 3)
        .then(|| {
            std::str::from_utf8(&out[out.len() - 3..])
                .ok()?
                .parse()
                .ok()
        })
        .flatten();
    match code {
        Some(code) if got.status.success() => Ok((code, out[..out.len() - 3].to_vec())),
        _ => bail!("{url}: {}", String::from_utf8_lossy(&got.stderr).trim()),
    }
}

#[cfg(feature = "net")]
/// The account record on the pkarr relays (`account::pkarr_relays`: ours,
/// then n0's, da-7rvvleun), hex: the newest the account signed, and the
/// longest any relay holding it keeps it past its signing. None where none
/// holds one; an error only where none answered. `secs` the most it waits
/// on each: `sync status` waits less than a renewal does.
pub(super) fn relay_record(public: &[u8; 32], secs: u32) -> Result<Option<(String, u64)>> {
    let (mut best, mut answered, mut failed) = (None::<(Option<u64>, Vec<u8>, u64)>, false, None);
    for r in account::pkarr_relays() {
        match relay_call(&r.url_of(public), None, secs) {
            Ok((200, body)) => {
                answered = true;
                let at = account::verified(&body, public);
                match &mut best {
                    Some((_, b, kept)) if *b == body => *kept = (*kept).max(r.kept_secs),
                    Some((s, _, _)) if *s >= at => {}
                    _ => best = Some((at, body, r.kept_secs)),
                }
            }
            Ok((404, _)) => answered = true,
            Ok((code, _)) => failed = failed.or(Some(anyhow::anyhow!("{} answered {code}", r.url))),
            Err(e) => failed = failed.or(Some(e)),
        }
    }
    match (best, answered, failed) {
        (Some((_, body, kept)), ..) => Ok(Some((hexed(&body), kept))),
        (None, false, Some(e)) => Err(e.context("no pkarr relay answered")),
        _ => Ok(None),
    }
}

#[cfg(feature = "net")]
/// When the account record the relays hold (`held`, hex) lapses there, in
/// words: its signed time, the seq, and the `kept` seconds of the relay
/// that keeps it longest.
fn lapses(held: &str, kept: u64) -> Option<String> {
    // `sig ‖ seq ‖ packet`: the seq, a u64, after the 64 bytes of signature
    // (account.rs's `SIG..SEQ`; the tests' `common/pkarr.rs` `seq` reads it too).
    let micros = u64::from_str_radix(held.get(128..144)?, 16).ok()?;
    let at = chrono::DateTime::from_timestamp_micros(micros as i64)?
        + chrono::Duration::seconds(kept as i64);
    Some(on_readers_clock(&at.to_rfc3339(), "%Y-%m-%d %H:%M"))
}

#[cfg(feature = "net")]
/// Said where this copy holds no key that signs the account record.
const RENEW_HOW: &str = "this copy keeps no key that signs it, so only your passkey renews it: Sync on datum.day («Renew with passkey»), or `datum sync login` again";

#[cfg(feature = "net")]
/// The account's chain list on the relay (da-j4e60), re-signed where `a`
/// holds the PRF output: the account's chains this install is in and what
/// the relays held besides, put on each, best effort, so it lapses a year on
/// ours and 7 days on n0's (da-7rvvleun). Where
/// `a` signs nothing, it says when the list lapses and how to renew it.
/// What `sync daemon run` does daily and `sync login` as it signs in.
pub(super) fn renew_record(db: &Db, a: &Account) -> Result<String> {
    let held = relay_record(&a.public, 10)?;
    if !a.signs() {
        return Ok(record_said(held.as_ref(), false));
    }
    let held = held.map(|(body, _)| body);
    // One that does not open here (an empty answer, a newer datum's format)
    // would be dropped from the union: its chains are left as they are.
    let opens = |h: &str| account::open(h, &a.public, &a.seal).is_some();
    ensure!(
        held.as_deref().is_none_or(opens),
        "the relay's chain list does not open here (a newer datum's?): left as it is"
    );
    let relay = match std::env::var("DATUM_SYNC_RELAY") {
        Ok(url) => Some(url),
        Err(_) => db.sync_relay()?,
    };
    let pages = held_devices(a, held.as_deref()).context("the account's list left as it is")?;
    let Some((body, pages)) = record_body(db, a, relay, held.as_deref(), &pages)? else {
        return Ok("the account's chain list: no chain of the account's to list".into());
    };
    let unhexed = |h: &str| -> Result<Vec<u8>> {
        (0..h.len())
            .step_by(2)
            .map(|i| Ok(u8::from_str_radix(h.get(i..i + 2).unwrap_or("x"), 16)?))
            .collect()
    };
    let bytes = unhexed(&body)?;
    // The pages of devices first, best effort: a record naming a page no
    // relay holds lists that chain's devices as none (da_buol0ko5).
    for (name, page) in &pages {
        let page = unhexed(page)?;
        for r in account::pkarr_relays() {
            let url = format!("{}/{name}", r.url.trim_end_matches('/'));
            if let Err(e) = relay_call(&url, Some(&page), 10) {
                eprintln!(
                    "⚠ a page of the account's devices was not put on {}: {e:#}",
                    r.url
                );
            }
        }
    }
    let (mut kept, mut refused) = (None, vec![]);
    for r in account::pkarr_relays() {
        match relay_call(&r.url_of(&a.public), Some(&bytes), 10) {
            Ok((200..=299, _)) => kept = kept.max(Some(r.kept_secs)),
            Ok((code, _)) => refused.push(format!("{} answered {code}", r.url)),
            Err(e) => refused.push(e.to_string()),
        }
    }
    match kept {
        Some(kept) => Ok(format!(
            "the account's chain list re-signed on the relay: it lapses {}",
            lapses(&body, kept).unwrap_or_default()
        )),
        None => bail!(
            "no pkarr relay took the account's chain list: {}",
            refused.join("; ")
        ),
    }
}

#[cfg(feature = "net")]
/// The account's chain list on the relay (`held`), for `sync status`.
fn record_said(held: Option<&(String, u64)>, signs: bool) -> String {
    let how = match signs {
        true => "a sync daemon holding the PRF output (`DATUM_ACCOUNT`) re-signs it daily",
        false => RENEW_HOW,
    };
    match held.and_then(|(body, kept)| lapses(body, *kept)) {
        Some(at) => format!("the account's chain list on the relay lapses {at}: {how}"),
        None => format!(
            "⚠ the relay holds no chain list of the account's, so a device signing in finds none of its chains: {how}"
        ),
    }
}

/// Said where an act needs the account key and holds no PRF output.
pub(super) const ASK_PASSKEY: &str = "this needs your passkey: a device signed in keeps no key that signs for the account, so datum.day asks the passkey for it (`DATUM_ACCOUNT` set to its PRF output, hex, signs too)";

/// The account this process is signed in to: `DATUM_ACCOUNT`, which
/// datum.day hands each command while a tab is signed in, its kept form or,
/// just after the passkey was asked, the PRF output (da-nf1p4); else the
/// one `datum sync login` kept (da-mzqs4). A kept PRF output, from before
/// da-k04lr, is rewritten as it is read to the form that signs nothing, and
/// signs nothing meanwhile. One that does not read is refused: a broken one
/// is no signing out.
pub(super) fn account() -> Result<Option<Account>> {
    if let Ok(text) = std::env::var("DATUM_ACCOUNT") {
        let a = Account::read(text.trim()).context(
            "DATUM_ACCOUNT is not an account: a PRF output (64 hex digits) or the kept form, {\"key\": \"ed25519:<hex>\", \"seal\": \"<hex>\"}",
        )?;
        return Ok(Some(a));
    }
    kept()
}

/// The account `datum sync login` kept, its PRF output from before da-k04lr
/// rewritten as it is read: `sync daemon run` reads it as it starts, which
/// `datum upgrade` restarts it to, so no device keeps one past an upgrade.
pub(crate) fn kept() -> Result<Option<Account>> {
    let Some(text) = crate::config::kept_account()? else {
        return Ok(None);
    };
    let path = crate::config::account_path()?;
    let mut a =
        Account::read(&text).with_context(|| format!("{} is not an account", path.display()))?;
    if a.prf.take().is_some() {
        crate::config::keep_account(&a.kept())?;
    }
    Ok(Some(a))
}

/// The device key and nonce a `datum sync login` link names.
fn login_of(link: &str) -> Result<(String, String)> {
    chain::login_of(link).context("not a datum login link")
}

/// `bytes` as hex.
fn hexed(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(feature = "net")]
/// `datum sync login` (da-mzqs4): a datum.day link, printed and opened where
/// it can, where a passkey signs in and the page sends the account sealed to
/// this install's device key, with the link's nonce; kept as `account` in the
/// data directory, and then each chain the account's record lists that this
/// install holds no copy of joined, as datum.day's sign-in does: named
/// `label`, else asked on a terminal before the link is shown (da-ec397).
fn login(db: &Db, label: Option<String>, user: Option<String>) -> Result<()> {
    let label = entering(label, user)?;
    let device =
        chain::read_admin_secret(&crate::config::device_key()?).context("no device key")?;
    // 16 random bytes as hex: a fresh secret's first half.
    let nonce = chain::new_admin_secret()[..32].to_string();
    let shown = |link: &str| {
        println!("Sign in with your passkey: open this link, on this device or another\n");
        println!("  {link}\n");
        // What the page shows too (`loginCode` in datum.day's syncView.ts).
        if let Some((to, _)) = chain::login_of(link) {
            println!(
                "The page shows the code {}: sign in only where it does.",
                chain::login_code(&to)
            );
        }
        println!("Waiting for the sign-in…");
        if std::io::stdout().is_terminal() {
            open_browser(link);
        }
        Ok(())
    };
    let opens = |m: &[u8]| {
        let prf = chain::open_login(m, &nonce).map_err(anyhow::Error::msg);
        if let Err(e) = &prf {
            eprintln!("⚠ a sign-in was refused: {e}");
        }
        prf
    };
    let limit = std::time::Duration::from_secs(15 * 60);
    let public = |prf: &[u8; 32]| account::public(&chain::account_keys(prf).sign);
    let (prf, record) = datum_sync::login(device, &nonce, limit, shown, opens, public)?;
    let keys = chain::account_keys(&prf);
    let kept = Account::read(&hexed(&prf)).context("no account")?;
    let path = crate::config::keep_account(&kept.kept())?;
    println!(
        "signed in to account {}, kept in {} (readable by this user alone)",
        kept.key,
        path.display()
    );
    println!(
        "it reads your account's chains; it signs nothing for the account: each admin act asks your passkey"
    );
    // The passkey's answer in hand, a sign-in renews the chain list as
    // datum.day's does (da-j4e60), a lapsed one too.
    match renew_record(db, &kept) {
        Ok(said) => println!("{said}"),
        Err(e) => eprintln!("⚠ the account's chain list was not renewed: {e:#}"),
    }
    let body = match record {
        Ok(body) => body,
        Err(e) => {
            println!("no chain of the account's to join: its record was not read ({e:#})");
            return Ok(());
        }
    };
    let r = account::open(&hexed(&body), &public(&prf), &keys.seal)
        .context("the account's record does not open with its key")?;
    let listed = r.chains.clone();
    let joins = account_joins(&account_held(db)?, r)?;
    if joins.is_empty() {
        println!("every chain of the account's is on this device already");
    }
    for j in joins {
        let (name, id) = (
            j["db"].as_str().unwrap_or_default(),
            j["chain"].as_str().unwrap_or_default(),
        );
        let members: Vec<String> = serde_json::from_value(j["members"].clone())?;
        let (secret, _, _, mut invite) =
            invite_record(id, std::time::Duration::from_secs(7 * 24 * 3600), json!({}));
        // It admits the copy `chain join` joins with alone (da-3bkpl): `name`,
        // a free database of this install, not `db`, which `login` runs on;
        // opened for its key, which the join keeps, as it holds nothing.
        let path =
            crate::config::locate_db(Some(name)).context("Cannot determine data directory")?;
        invite["redeemer"] = Db::open(&path.to_string_lossy())?
            .sync_endpoint_id()?
            .into();
        invite["sig"] = chain::sign_ed25519(&invite, &keys.sign).into();
        let secret = chain::carry_invite(&secret, &invite);
        let g = super::sync_grant::Granted {
            name: name.into(),
            ticket: datum_sync::account_ticket(&members, &secret, id)?,
            from: "your account".into(),
            label: label.clone(),
        };
        println!("joining «{name}», a chain of the account's");
        let joined = super::sync_grant::join(&g, false);
        // Kept on the join while it waits, which is when `sync status` lists them (da_xn25dqg6).
        if let Some(c) = listed.iter().find(|c| c.chain == id) {
            login_devices(&path.to_string_lossy(), &kept, &prf, c);
        }
        match joined {
            Ok(said) => println!("{said}"),
            Err(e) => eprintln!(
                "⚠ {e:#}; signed in all the same: «{name}» joins once a device of your account comes online"
            ),
        }
    }
    Ok(())
}

#[cfg(feature = "net")]
/// Open `link` in the browser, where this system has a way to: unheard if not.
pub(super) fn open_browser(link: &str) {
    let opener = match std::env::consts::OS {
        "macos" => "open",
        "windows" => "explorer",
        _ => "xdg-open",
    };
    let _ = std::process::Command::new(opener)
        .arg(link)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

/// A new invite of chain `chain`, unsigned: its secret, when it expires, its
/// id and its record.
pub(super) fn invite_record(
    chain: &str,
    expires: std::time::Duration,
    caps: Value,
) -> (String, String, String, Value) {
    let (secret, expires_at) = datum_core::db::peers::invite_secret(expires);
    // The id names the invite in its redeemer's `via` (da-2bvxq).
    let id = datum_core::ids::new_ulid().to_lowercase();
    let record = json!({
        "type": "invite", "chain": chain,
        "invite_id": id,
        "secret_hash": chain::secret_hash(&secret), "expires": expires_at,
        "caps": caps,
        "created": chrono::Utc::now().to_rfc3339(),
    });
    (secret, expires_at, id, record)
}

/// A copy whose admission is held, not yet applied (da_baqj2fba).
const ADMITTING: &str = "waiting for a device to admit this one";

/// Write this copy's `describe`: `label`, or one assembled from what it
/// runs on (da-xijlw) — a browser, datum.day, has no user or host but that.
/// Its user is this install's username (da-xza37), else natively the one it
/// runs as; a browser with none names none.
pub(super) fn describe_self(db: &Db, label: Option<&str>, kind: &str) -> Result<()> {
    describe_as(db, label, kind, crate::config::username().as_deref())
}

/// [`describe_self`], its user `user` where one is given.
fn describe_as(db: &Db, label: Option<&str>, kind: &str, user: Option<&str>) -> Result<()> {
    let user = user
        .filter(|u| !u.is_empty())
        .map(String::from)
        .or_else(crate::config::username);
    // The name its person gave the device, as `label_alone` promised (da_ctt4sco0).
    let label = label.map(String::from).or_else(crate::config::device_name);
    let label = label.as_deref();
    #[cfg(feature = "net")]
    return datum_sync::describe_self(db, label, kind, user.as_deref());
    #[cfg(not(feature = "net"))]
    Ok(db.sync_describe_self(label, kind, user.as_deref(), "datum.day")?)
}

/// What this copy's chain will name it, read in no chain (da-l341o): the
/// label a first share's `describe` is assembled to, as `describe_self`
/// writes it.
fn label_alone(db: &Db) -> String {
    if let Some(name) = crate::config::device_name() {
        return name;
    }
    let user = crate::config::username();
    #[cfg(feature = "net")]
    return datum_sync::label_alone(db, user.as_deref());
    #[cfg(not(feature = "net"))]
    db.sync_label_alone(user.as_deref(), "datum.day")
}

/// How this copy names itself in the chain.
pub(super) fn copy_label() -> String {
    if let Some(name) = crate::config::device_name() {
        return name;
    }
    #[cfg(feature = "net")]
    return datum_sync::label(crate::config::username().as_deref());
    #[cfg(not(feature = "net"))]
    "datum.day".into()
}

/// What a device entering a chain is named, and whose it is (da-xza37):
/// `label` and `user` as given, each asked on a terminal when not, Enter
/// keeping what is offered; piped, nothing is asked. A username given or
/// typed is kept for the install, and every later chain offers it. Returns
/// the label, `None` for the one the chain assembles.
#[cfg(feature = "net")]
fn entering(label: Option<String>, user: Option<String>) -> Result<Option<String>> {
    let stdin = std::io::stdin();
    let terminal = stdin.is_terminal();
    let (label, user) = who_enters(label, user, &mut stdin.lock(), terminal)?;
    if let Some(user) = user {
        crate::config::set_username(&user)?;
    }
    Ok(label)
}

/// [`entering`]'s questions, on `stdin`: the label and a username to keep,
/// each `None` where Enter kept what was offered.
#[cfg(feature = "net")]
fn who_enters(
    label: Option<String>,
    user: Option<String>,
    stdin: &mut dyn std::io::BufRead,
    terminal: bool,
) -> Result<(Option<String>, Option<String>)> {
    use super::question::Question;
    let (mut label, mut user) = (
        label.map(checked).transpose()?,
        user.map(checked).transpose()?,
    );
    if !terminal {
        return Ok((label, user));
    }
    if label.is_none() {
        let offered = copy_label();
        let typed = Question::text("This device's name", &offered).ask_on(stdin, true)?;
        label = (typed != offered).then(|| checked(typed)).transpose()?;
    }
    if user.is_none() {
        let offered = crate::config::username()
            .or_else(datum_sync::user)
            .unwrap_or_default();
        let typed = Question::text("Your username (optional)", &offered).ask_on(stdin, true)?;
        user = (typed != offered).then(|| checked(typed)).transpose()?;
    }
    Ok((label, user))
}

/// `label`, or why no member or admin may carry it — before anything is
/// signed; the chain refuses it too.
pub(super) fn checked(label: String) -> Result<String> {
    match chain::label_problem(&label) {
        Some(why) => bail!(why),
        None => Ok(label),
    }
}

/// How output names a client (da-z99wr): the label of the chain member it
/// runs as, read now so a rename relabels every row it wrote, else `<kind>
/// <short id>`, whose kind this copy knows for its own client alone. An
/// entry written with `-M` has no client, and says so.
pub(crate) fn client_labeller(db: &Db) -> Result<impl Fn(&str) -> String> {
    let chain = db.sync_chain()?;
    let mine = crate::config::client_id().ok();
    Ok(move |id: &str| {
        if id.is_empty() {
            return "no client".to_string();
        }
        let member = chain
            .members
            .iter()
            .rev()
            .find(|m| m.client.as_deref() == Some(id));
        member.map(|m| m.label.clone()).unwrap_or_else(|| {
            let kind = if mine.as_deref() == Some(id) {
                kind()
            } else {
                "client"
            };
            format!("{kind} {}", id.chars().take(8).collect::<String>())
        })
    })
}

/// Bind this copy to this install's device once (da-n0uj1.2): a copy
/// chained before the binding, or bound under another key (two tabs of a
/// browser's first visit each making one), describes itself again as a sync
/// starts, its label kept as `rename` keeps it. Bound, it writes nothing. A
/// failure is said and the sync goes on.
pub(super) fn bind_device(db: &Db) {
    let bound = || -> Result<()> {
        crate::config::device_key()?;
        let Some(device) = datum_core::db::device_id() else {
            return Ok(());
        };
        let chain = db.sync_chain()?;
        if !chain.exists() || chain.dissolved().is_some() {
            return Ok(());
        }
        let Some(m) = chain.member(&db.sync_endpoint_id()?) else {
            return Ok(());
        };
        // One that never described itself is joining: its join's describe
        // binds it, and one here would push mid-join (da-qlffb).
        let Some(kind) = m.kind.as_deref() else {
            return Ok(());
        };
        // A username changed or forgotten since (`rename --user`) describes
        // it again too: against the user a describe now names, the kept one,
        // else natively the OS user's, else in a browser none. Natively with
        // neither (a daemon run without `USER`) it says nothing, so two runs
        // never undo each other's describe.
        #[cfg(feature = "net")]
        let same_user = {
            let user = crate::config::username().or_else(datum_sync::user);
            let user = user.map(|u| chain::fit(&u, chain::MAX_LABEL));
            user.is_none() || m.user == user
        };
        #[cfg(not(feature = "net"))]
        let same_user =
            m.user == crate::config::username().map(|u| chain::fit(&u, chain::MAX_LABEL));
        if m.device.as_ref() == Some(&device) && same_user || m.revoked.is_some() {
            return Ok(());
        }
        let label = (!m.auto).then_some(m.label.as_str());
        describe_self(db, label, kind)
    };
    if let Err(e) = bound() {
        eprintln!("⚠ this copy could not bind itself to this device: {e:#}");
    }
}

/// What this build is to its peers: the native CLI, or datum.day's, whose
/// wasm build has no `net` feature.
pub(super) fn kind() -> &'static str {
    if cfg!(feature = "net") {
        "cli"
    } else {
        "web"
    }
}

/// `who` names `id`: as its label, or as at least [`chain::MIN_PREFIX`]
/// characters of it.
fn names(who: &str, label: &str, id: &str) -> bool {
    label == who || who.len() >= chain::MIN_PREFIX && id.starts_with(who)
}

/// `datum sync chain purge --data | --all` (da-qzrj9): a signed order every
/// copy carries out as it comes to hold it, this one first, each after a
/// backup of its entries beside its database (da-acwey, vividn: «every member
/// keeps one»). Without `--yes`, who learns of it when, and then it asks.
fn purge(
    db: &Db,
    all: bool,
    yes: bool,
    admin_key: Option<&str>,
    ask: &mut dyn FnMut(&str) -> Result<bool>,
) -> Result<()> {
    let chain = db.sync_chain()?;
    ensure!(chain.exists() && chain.dissolved().is_none(), NO_CHAIN);
    let (flag, scope, what) = match all {
        false => ("--data", "data", "its members stay"),
        true => (
            "--all",
            "all",
            "the chain dissolves, and each copy is in no sync chain",
        ),
    };
    println!(
        "every copy in sync chain {} drops every entry, op and history, each keeping a backup \
         of its entries beside its database; {what}:",
        chain.id
    );
    print!("{}", wipe_reach(db, "purges")?);
    println!("  this copy purges now, after a backup of its entries beside the database");
    if !yes && !ask(&format!("sync chain purge {flag}"))? {
        return Ok(());
    }
    let backup = order_wipe(db, &chain, wipe_record(&chain, scope, false), admin_key)?;
    println!("purged: every other copy follows when it next connects; backup: {backup}");
    Ok(())
}

/// When each other member of this copy's chain carries out a wipe order,
/// one line each: `does` is what it does then. This copy, which carries it
/// out at once, is each caller's own line.
pub(crate) fn wipe_reach(db: &Db, does: &str) -> Result<String> {
    let mut out = String::new();
    for p in db.sync_status()? {
        let who = format!("{} ({})", p.label, &p.endpoint[..10]);
        out += &match (p.revoked, &p.last_seen) {
            (true, _) => format!("  {who} is expelled: it is never told, and keeps what it holds\n"),
            (_, Some(at)) => {
                format!("  {who} last synced with this copy at {}: it {does} when it next connects\n", local(at))
            }
            (_, None) => format!(
                "  {who} has not synced with this copy: it {does} when it next connects to a member\n"
            ),
        };
    }
    Ok(out)
}

/// A `wipe {scope}` order of `chain`. A `restore`'s order says so; every
/// copy an order of either kind reaches keeps a backup of its own
/// (da-uk23v, da-acwey).
/// `created` is when it was made, which a signature covers: one a passkey
/// approved keeps its dry run's (da-sd7xt), and the HLC it is written at
/// orders it.
pub(crate) fn wipe_record(chain: &chain::Chain, scope: &str, restore: bool) -> Value {
    let mut record = json!({
        "type": "wipe", "scope": scope, "chain": chain.id,
        "created": chrono::Utc::now().to_rfc3339(),
    });
    if restore {
        record["restore"] = true.into();
    }
    record
}

/// Sign a wipe order, `record`, which this copy carries out at once, after
/// a backup of its entries beside the database; refused, it leaves none.
/// Returns where the backup is, in words.
pub(crate) fn order_wipe(
    db: &Db,
    chain: &chain::Chain,
    record: Value,
    admin_key: Option<&str>,
) -> Result<String> {
    let backup = wipe_backup(db)?;
    // Refused, it leaves no backup of a purge that never happened.
    if let Err(e) = sign(db, record, chain, admin_key) {
        if let Some(to) = &backup {
            let _ = std::fs::remove_file(to);
        }
        return Err(e);
    }
    Ok(backup_words(backup))
}

/// A backup of this copy's entries beside the database, before a wipe it
/// orders or approves: where it is, or none for a database with no file.
fn wipe_backup(db: &Db) -> Result<Option<std::path::PathBuf>> {
    let Some(path) = db.path() else {
        return Ok(None);
    };
    // Beside the database, its name as the file system has it.
    let now = chrono::Utc::now();
    let header = super::backup_restore::BackupHeader::new(db, path.display().to_string(), now)?;
    let (to, file) = claim_beside(path, &format!(".purge-{}", now.format("%Y%m%dT%H%M%SZ")))?;
    if let Err(e) = super::backup_restore::write_jsonl_gz(file, db, &header) {
        let _ = std::fs::remove_file(&to);
        return Err(e);
    }
    Ok(Some(to))
}

/// `<db><stem>.jsonl.gz`, or `<db><stem>-<n>.jsonl.gz` for the first `n`
/// free, created here as a new file. The name is predictable to the second,
/// so anything already at it, a link included, makes it taken: the create
/// is `O_CREAT | O_EXCL`, which never follows a link (da-6vc3e).
fn claim_beside(db: &std::path::Path, stem: &str) -> Result<(std::path::PathBuf, std::fs::File)> {
    for n in 1.. {
        let mut to = db.as_os_str().to_owned();
        to.push(match n {
            1 => format!("{stem}.jsonl.gz"),
            n => format!("{stem}-{n}.jsonl.gz"),
        });
        let to = std::path::PathBuf::from(to);
        let mut new = std::fs::OpenOptions::new();
        match datum_core::db::sidecar::open(&to, new.write(true).create_new(true)) {
            Ok(file) => return Ok((to, file)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e).with_context(|| format!("creating {}", to.display())),
        }
    }
    unreachable!("an unbounded range ends")
}

fn backup_words(backup: Option<std::path::PathBuf>) -> String {
    backup.map_or("none: this database has no file".into(), |to| {
        to.display().to_string()
    })
}

/// What `sync chain expel --wipe` does, and the limit of it (da-n0uj1.6);
/// with `--unjoin`, what it synced does not stay.
fn wipe_limit(unjoin: bool) -> String {
    let until = match unjoin {
        true => "it keeps what it holds, and no other copy takes any of it. What it wrote",
        false => {
            "this is an expel, and it keeps what it holds. What it synced stays on every other \
             copy; what it wrote"
        }
    };
    format!(
        "it does when it next reaches a member of this chain, or one reaches it. A device that \
         never comes back online cannot be made to delete anything: until it obeys, {until} \
         since it last synced goes with its copy."
    )
}

/// What unjoining `who` sets aside, in words (da-ry11c): a verb agrees with
/// its count, and a count of zero says nothing (da-sivjb).
fn unjoin_words(who: &str, endpoint: &str, p: &chain::PurgePreview) -> String {
    let minute = |t: &Option<String>| t.as_deref().map(local);
    let id = &endpoint[..10];
    let many = |n: usize, one: &str, more: &str| match n {
        1 => format!("1 {one}"),
        n => format!("{n} {more}"),
    };
    let go = |n: usize| if n == 1 { "goes" } else { "go" };
    let defs = many(p.defined, "definition", "definitions");
    let (Some(first), Some(last)) = (minute(&p.first), minute(&p.last)) else {
        return match p.defined {
            0 => format!("{who} ({id}) signed no change to an entry: unjoining it only expels it"),
            n => format!(
                "{who} ({id}) signed no change to an entry, only {defs}: unjoining it expels \
                 it and sets {} aside",
                if n == 1 { "that" } else { "them" }
            ),
        };
    };
    let mut what = vec![];
    if p.created > 0 {
        let n = p.created;
        what.push(format!(
            "{} it created {}",
            many(n, "entry", "entries"),
            go(n)
        ));
    }
    let back: Vec<_> = [(p.edited, "edited"), (p.deleted, "deleted")]
        .into_iter()
        .filter(|&(n, _)| n > 0)
        .enumerate()
        .map(|(i, (n, did))| match i == 0 && what.is_empty() {
            true => format!("{} it {did}", many(n, "entry", "entries")),
            false => format!("{n} it {did}"),
        })
        .collect();
    if !back.is_empty() {
        let n = p.edited + p.deleted;
        what.push(format!(
            "{} {} back to the state without it",
            back.join(" and "),
            go(n)
        ));
    }
    if p.defined > 0 {
        what.push(format!("{defs} it signed {}", go(p.defined)));
    }
    format!(
        "{who} ({id}) — every op it signed, {first} to {last}: {}; it is expelled",
        what.join(", ")
    )
}

/// The chain member `who` names, by label or a prefix of its endpoint id;
/// else by a prefix of the device key it is bound to (da-n0uj1.4), one that
/// left aside: a device that left and joined again is its new endpoint.
/// Of several, the one live: an agent's sessions share its label and device,
/// and [`agent_named`] names the agent (docs/sync-vault.md §4.2).
fn member(chain: &Chain, who: &str) -> Result<String> {
    let by_device = |m: &chain::Member| {
        m.left.is_none() && m.device.as_deref().is_some_and(|d| names(who, "", d))
    };
    let mut hits: Vec<_> = chain
        .members
        .iter()
        .filter(|m| names(who, &m.label, &m.endpoint))
        .collect();
    if hits.is_empty() {
        hits = chain.members.iter().filter(|m| by_device(m)).collect();
    }
    let live = |m: &&chain::Member| m.revoked.is_none() && m.left.is_none();
    if hits.iter().filter(|m| live(m)).count() == 1 {
        hits.retain(live);
    }
    match hits.as_slice() {
        [m] => Ok(m.endpoint.clone()),
        _ => bail!("{who} names {} members of this chain", hits.len()),
    }
}

/// The device of the live standing admission `who` names, by its label or
/// a prefix of its device key, or by one of its sessions (§4.2).
fn agent_named(chain: &Chain, who: &str) -> Option<String> {
    let session = |d: &str| chain.sessions(d).any(|m| names(who, &m.label, &m.endpoint));
    let hits: Vec<_> = (chain.standings.iter())
        .filter(|(d, s)| s.revoked.is_none() && (names(who, &s.label, d) || session(d)))
        .collect();
    match hits.as_slice() {
        [(d, _)] => Some(d.to_string()),
        _ => None,
    }
}

/// Each session of `device` this copy holds, to its head here: what a
/// `revoke_standing` names (§4.2).
fn sessions_of(db: &Db, chain: &Chain, device: &str) -> Result<Value> {
    let heads = db.sync_vector()?;
    let named: serde_json::Map<String, Value> = (chain.sessions(device))
        .map(|m| {
            (
                m.endpoint.clone(),
                heads.get(&m.endpoint).copied().unwrap_or(0).into(),
            )
        })
        .collect();
    Ok(named.into())
}

/// A passkey's admin key and label, from `{"alg", "publicKey", "label"}`.
fn passkey(json: &str) -> Result<(String, String)> {
    let v: Value = serde_json::from_str(json).context("the passkey is not JSON")?;
    let key = chain::passkey_admin_key(&v).map_err(anyhow::Error::msg)?;
    let label = checked(v["label"].as_str().unwrap_or("passkey").to_string())?;
    Ok((key, label))
}

/// A key file's admin label: its name, not its path, which every member
/// would otherwise hold.
fn file_label(path: &str) -> String {
    let name = std::path::Path::new(path).file_name();
    name.map_or(path.into(), |n| n.to_string_lossy().into_owned())
}

/// The Ed25519 secret in a key file; with `create`, a new one written there
/// first when there is none.
pub(super) fn key_file(path: &str, create: bool) -> Result<[u8; 32]> {
    if create && !std::path::Path::new(path).exists() {
        let mut f = std::fs::OpenOptions::new();
        f.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut f, 0o600);
        std::io::Write::write_all(&mut f.open(path)?, chain::new_admin_secret().as_bytes())?;
        eprintln!("wrote a new admin key to {path}: whoever holds it administers the chain");
    }
    let text = std::fs::read_to_string(path).with_context(|| format!("admin key {path}"))?;
    chain::read_admin_secret(&text).with_context(|| format!("{path} is not an admin key"))
}

/// Sign a chain record and write it: with the key file, or by sending it
/// to datum.day to be approved with a passkey and reading the approval code
/// back — or, at a terminal, an empty line once datum.day has written it
/// into a copy of this database: a sync brings it here (da-bjxts). An open
/// chain's record goes unsigned: the fold asks no `sig` of it while the
/// chain has no admin (`Chain::step`), and this copy's endpoint key signs
/// its op like any other.
/// An admin's signature, when the chain is locked, on a record that has none:
/// one approved before it came here carries its own (da-sd7xt), which the
/// chain checks as it writes the record, refusing it unless an admin signed.
pub(super) fn sign(db: &Db, record: Value, chain: &Chain, admin_key: Option<&str>) -> Result<()> {
    sign_all(db, vec![record], chain, admin_key)
}

/// The account signed in, where its key is an admin of `chain` (da-nf1p4).
/// Only a PRF output a passkey was just asked for signs with it: what a
/// device keeps of the account signs nothing (da-k04lr).
pub(super) fn account_admin(chain: &Chain) -> Result<Option<Account>> {
    let admin = |a: &Account| chain.admins.iter().any(|x| x.key == a.key);
    Ok(account()?.filter(admin))
}

/// [`sign`] for records written together, in order: a key file signs each,
/// and a passkey approves them all at once (da-7bjai), each record carrying
/// the `batch` its one approval names. `chain` holds the admins who sign: a
/// genesis among `records` names its own.
pub(super) fn sign_all(
    db: &Db,
    mut records: Vec<Value>,
    chain: &Chain,
    admin_key: Option<&str>,
) -> Result<()> {
    let unsigned = !chain.is_open() && records.iter().any(|r| r.get("sig").is_none());
    let account = account_admin(chain)?;
    if unsigned {
        match admin_key
            .map(|path| key_file(path, false))
            .transpose()?
            .or(account.as_ref().and_then(Account::sign))
        {
            Some(secret) => {
                for r in &mut records {
                    r["sig"] = chain::sign_ed25519(r, &secret).into();
                }
            }
            None => {
                let (link, batch) = match records.as_slice() {
                    [one] => (chain::approve_link(one), None),
                    all => (chain::approve_batch_link(all), Some(chain::batch(all))),
                };
                let each: Vec<String> = records.iter().map(approving).collect();
                let what = match &batch {
                    None => each.join(""),
                    Some(_) => format!("these {}, at once: {}", records.len(), each.join("; ")),
                };
                let whose = match account {
                    Some(_) => "the passkey of the account signed in here, an admin of it",
                    None => "an admin's passkey",
                };
                eprintln!(
                    "Approve {what}, in sync chain {}, with {whose}:\n\n  {link}\n\nthen paste the approval code here, or press Enter once a browser holding this database has approved it:",
                    chain.id
                );
                let mut code = String::new();
                std::io::stdin().read_line(&mut code)?;
                if code.trim().is_empty() && std::io::IsTerminal::is_terminal(&std::io::stdin()) {
                    #[cfg(feature = "net")]
                    datum_sync::now_all(db, false)?;
                    let held = db.sync_chain()?;
                    ensure!(
                        records.iter().all(|r| held.holds(r)),
                        "not approved yet: no approval code, and no sync brought it"
                    );
                    return Ok(());
                }
                ensure!(
                    !code.trim().is_empty(),
                    "no approval code: {what} takes {whose}, which signs on datum.day at the link above"
                );
                for r in &mut records {
                    if let Some(b) = &batch {
                        r["batch"] = b.clone();
                    }
                }
                let sig = account::pick_approval(&chain.admins, &records, &code);
                for r in &mut records {
                    r["sig"] = sig.into();
                }
            }
        }
    }
    for r in records {
        db.sync_chain_write(r, true)?;
    }
    Ok(())
}

/// A record of a batch to approve, in a few words.
fn approving(r: &Value) -> String {
    let kind = r["type"].as_str().unwrap_or("record");
    match kind {
        "invite" if r["caps"]["role"] == "reader" => "an invite as a reader".into(),
        "invite" if r["caps"]["role"] == "writer" => "an invite as a writer".into(),
        "invite" => "an invite as a member".into(),
        "genesis" => format!(
            "a new sync chain {}",
            r["chain"].as_str().unwrap_or_default()
        ),
        "purge" => "an unjoin".into(),
        "erase" => "an order to delete its copy".into(),
        kind => format!("a {kind}"),
    }
}

/// The chain's admins, as `chain list --json` and `admin list --json` have
/// them.
fn admins_json(chain: &Chain) -> Vec<Value> {
    chain
        .admins
        .iter()
        .map(|a| json!({"key": a.key, "label": a.label, "added": chain::hlc_time(&a.added)}))
        .collect()
}

/// The chain's admins, one line each, or what an open chain says.
fn print_admins(chain: &Chain) {
    if chain.is_open() {
        println!("  {OPEN}");
    }
    for a in &chain.admins {
        let kind = a.key.split(':').next().unwrap_or_default();
        let key: String = a.key.chars().take(24).collect();
        println!(
            "  {}  {kind}  {key}…  added {}",
            a.label,
            local(chain::hlc_time(&a.added))
        );
    }
}

/// `datum sync admin list`.
fn admins(db: &Db, json: bool) -> Result<()> {
    let chain = db.sync_chain()?;
    // In no chain `--json` still answers, as `sync status --json` does
    // (da-y6oh6): the state asked about must not change the format. A
    // dissolved chain is none, as `chain list` says.
    if json {
        let out = match (chain.exists(), chain.dissolved()) {
            (true, None) => json!({"chain": chain.id, "admins": admins_json(&chain)}),
            (true, Some(_)) => json!({"chain": null, "admins": [], "dissolved": chain.id}),
            (false, _) => json!({"chain": null, "admins": []}),
        };
        println!("{out}");
        return Ok(());
    }
    ensure!(chain.exists(), NO_CHAIN);
    if let Some(words) = dissolved(&chain) {
        println!("{words}");
        return Ok(());
    }
    println!("sync chain {}\nadmins:", chain.id);
    print_admins(&chain);
    Ok(())
}

/// A filter as `--json` has it: `{fields, of}`, `window` (seconds) and
/// `specs` where it has them, and `said`, its words; or null.
fn filter_json(f: Option<&chain::Filter>) -> Value {
    f.map_or(Value::Null, |f| {
        let mut v = f.to_json();
        v["said"] = f.describe().into();
        v
    })
}

/// `datum sync chain list`.
/// A writing agent's scope (da-10145): `any` where it changes any entry of
/// its fields, `own` where only those it created.
fn agent_scope(chain: &Chain, m: &chain::Member) -> Option<&'static str> {
    chain.agent(&m.endpoint)?;
    m.role()
        .writes()
        .then(|| if m.any_entry() { "any" } else { "own" })
}

fn members(db: &Db, json: bool, show_revoked: bool) -> Result<()> {
    let chain = db.sync_chain_served()?;
    // A copy joining a chain is in none yet, and says through which copies
    // (da-idw54): datum.day reads this to resume the join.
    let through = db.sync_joining()?;
    let pending = db.sync_join_pending()?;
    if !chain.exists() {
        // In no chain `--json` still answers, as `sync status --json` does
        // (da-y6oh6); `joining` is there only while a join is under way,
        // `pending_join` while one waits for a member (da-4qpwf), and
        // `label` is what its chain will name it (da-l341o).
        if json {
            let label = label_alone(db);
            let mut out = json!({"chain": null, "admins": [], "members": [], "label": label});
            if !through.is_empty() {
                out["joining"] = through
                    .iter()
                    .map(|p| json!({"endpoint": p.id, "label": p.label}))
                    .collect();
            }
            if let Some(j) = &pending {
                out["pending_join"] = pending_json(j);
            }
            println!("{out}");
            return Ok(());
        }
        if let Some(j) = &pending {
            println!("{}", pending_words(j));
        }
        ensure!(!through.is_empty() || pending.is_some(), NO_CHAIN);
        through
            .iter()
            .for_each(|p| println!("{}", joining(&p.label, &p.id)));
        return Ok(());
    }
    if let Some(words) = dissolved(&chain) {
        match json {
            true => println!(
                "{}",
                json!({"chain": null, "admins": [], "members": [], "dissolved": chain.id})
            ),
            false => println!("{words}"),
        }
        return Ok(());
    }
    let mine = db.sync_endpoint_id()?;
    // What each runs: this copy's own, the others' as they last said (da-3zqyv).
    let mut versions = db.sync_versions()?;
    versions.insert(
        mine.clone(),
        (datum_core::build().into(), CURRENT_SCHEMA_VERSION),
    );
    if json {
        let admins = admins_json(&chain);
        let members: Vec<Value> = chain
            .members
            .iter()
            .map(|m| {
                json!({
                    "endpoint": m.endpoint, "label": m.label, "client": m.client,
                    "device": m.device, "kind": m.kind, "user": m.user, "host": m.host, "db": m.db,
                    "admitted": chain::hlc_time(&m.admitted), "via": m.via,
                    "revoked": m.revoked.as_deref().map(chain::hlc_time),
                    "purged": m.purged.as_deref().map(chain::hlc_time),
                    "left": m.left.as_deref().map(chain::hlc_time),
                    "erase": m.erase.as_deref().map(chain::hlc_time),
                    "erased": m.erased.as_deref().map(chain::hlc_time),
                    "rejoined": m.rejoined.as_deref().map(chain::hlc_time),
                    "role": m.role().as_str(), "this": m.endpoint == mine,
                    "agent": chain.agent(&m.endpoint).is_some(),
                    "scope": agent_scope(&chain, m),
                    "filter": filter_json(chain.filter(&m.endpoint)),
                    "datum": versions.get(&m.endpoint).map(|v| &v.0),
                    "schema": versions.get(&m.endpoint).map(|v| v.1),
                })
            })
            .collect();
        let removed: Vec<Value> = (chain.removed_admins.iter())
            .map(|a| json!({"key": a.key, "label": a.label}))
            .collect();
        let mut out = json!({"chain": chain.id, "admins": admins, "removed_admins": removed, "members": members});
        // A chain of one may be joining another (da-4qpwf).
        if let Some(j) = &pending {
            out["pending_join"] = pending_json(j);
        }
        println!("{out}");
        return Ok(());
    }
    println!("sync chain {}\nadmins:", chain.id);
    print_admins(&chain);
    println!("endpoints:");
    // This copy's own departure is pending until a member holds it, as
    // `leave` and `status` say (da-9bxhr); another's is held here already.
    let pending = match chain.member(&mine).is_some_and(|m| m.left.is_some()) {
        true => db.sync_depart()?.is_some_and(|told| told.is_empty()),
        false => false,
    };
    // This copy's own row stays even when revoked: it says why it is out.
    let (shown, hidden): (Vec<_>, Vec<_>) = chain
        .members
        .iter()
        .partition(|m| show_revoked || m.revoked.is_none() || m.endpoint == mine);
    // One row per agent, its sessions under it (docs/sync-vault.md §4.2).
    let device_of = |m: &chain::Member| chain.agent(&m.endpoint).and(m.device.clone());
    let (sessions, people): (Vec<_>, Vec<_>) =
        shown.into_iter().partition(|m| device_of(m).is_some());
    let mut agents: Vec<(String, Vec<&chain::Member>)> = Vec::new();
    for m in sessions {
        let d = device_of(m).expect("partitioned");
        match agents.iter_mut().find(|(a, _)| *a == d) {
            Some((_, ms)) => ms.push(m),
            None => agents.push((d, vec![m])),
        }
    }
    for m in people {
        member_line(&chain, m, &mine, &versions, pending, "  ");
    }
    for (d, ms) in agents {
        let st = chain.standings.get(&d);
        let label = st.map_or(ms[0].label.as_str(), |s| s.label.as_str());
        let ended = st.and_then(|s| s.revoked.as_deref()).map(chain::hlc_time);
        let ended = ended
            .map(|r| format!("  REVOKED {}", local(r)))
            .unwrap_or_default();
        println!(
            "  {label}  agent {}, {} session(s){ended}",
            &d[..10],
            ms.len()
        );
        for m in ms {
            member_line(&chain, m, &mine, &versions, pending, "    session ");
        }
    }
    print_hidden(hidden.len());
    Ok(())
}

/// One member's line of `chain list`, after `lead`.
fn member_line(
    chain: &Chain,
    m: &chain::Member,
    mine: &str,
    versions: &std::collections::BTreeMap<String, (String, u32)>,
    pending: bool,
    lead: &str,
) {
    {
        let at = |hlc: &str| local(chain::hlc_time(hlc));
        let revoked = m.revoked.as_deref().map(at);
        let rejoined = m.rejoined.as_deref().map(at);
        println!(
            "{lead}{}  {}{}{}  {}{}  admitted {}{} via {}{}{}{}",
            m.label,
            m.role().as_str(),
            match agent_scope(chain, m) {
                Some("any") => " (agent, any entry)",
                Some(_) => " (agent, own entries)",
                None if chain.agent(&m.endpoint).is_some() => " (agent)",
                None => "",
            },
            chain
                .filter(&m.endpoint)
                .map(|f| format!(" ({})", f.describe()))
                .unwrap_or_default(),
            &m.endpoint[..10],
            m.client
                .as_deref()
                .map(|c| format!("  {} on {c}", m.kind.as_deref().unwrap_or("?")))
                .unwrap_or_default(),
            at(&m.admitted),
            rejoined.map(|r| format!(", again {r}")).unwrap_or_default(),
            m.via,
            versions
                .get(&m.endpoint)
                .map(|(d, s)| format!("  datum {d} (schema {s})"))
                .unwrap_or_default(),
            match (m.purged.as_deref(), m.left.as_deref()) {
                (Some(p), _) => format!("  UNJOINED {}", at(p)),
                (_, Some(l)) if pending && m.endpoint == mine => {
                    format!(
                        "  LEAVING: signed {}, finishes once a member holds it",
                        at(l)
                    )
                }
                (_, Some(l)) => format!("  LEFT {}", at(l)),
                // No member sees the other device's disk: a copy that obeyed
                // is shown by its own word, beside its expulsion (da-4fo6v).
                // The fold takes an `erased` only after its `erase`: one
                // without would say no more than its expulsion.
                _ => match (m.erased.as_deref(), m.erase.as_deref()) {
                    (Some(w), Some(e)) =>
                        format!("  EXPELLED {}, said it deleted its copy {}", at(e), at(w)),
                    (_, Some(e)) => format!("  EXPELLED {}, asked to delete its copy", at(e)),
                    _ => revoked
                        .map(|r| format!("  EXPELLED {r}"))
                        .unwrap_or_default(),
                },
            },
            if m.endpoint == mine {
                "  (this copy)"
            } else {
                ""
            },
        );
    }
}

/// Tell the chain this copy leaves (da-dsob1): sign its departure, and
/// sync it to every member unless one holds it already. The members that
/// hold it; none, with no one to tell. Refused while none does: the copy
/// stays in its chain, its departure signed, until a sync delivers it.
/// `again` is the command that finishes it.
pub(crate) fn depart(db: &Db, chain: &str, again: &str) -> Result<Option<Vec<String>>> {
    let Some(told) = db.sync_depart()? else {
        return Ok(None);
    };
    // Signed, and held by no member yet: sync with every one, then ask
    // again. Each it reaches, or fails to, is a line of its own; a sync that
    // failed whole (no endpoint, say) is said with the refusal.
    #[cfg(feature = "net")]
    let (told, synced) = match told.is_empty() {
        true => {
            let synced = datum_sync::now_all(db, false);
            // The sessions bound this thread to the endpoint key they began
            // with (da-otz0d), and the leave mints a new one.
            db.sync_session_as(None);
            (db.sync_depart()?.unwrap_or_default(), synced)
        }
        false => (told, Ok(())),
    };
    #[cfg(not(feature = "net"))]
    let synced: Result<()> = Ok(());
    ensure!(
        !told.is_empty(),
        "no member holds this copy's departure from sync chain {chain} yet{}: it stays in the \
         chain, writing nothing, until a sync delivers it. `{again}` again once a member is \
         up, or `--force` to leave now, telling no one",
        synced
            .err()
            .map(|e| format!(" ({e:#})"))
            .unwrap_or_default()
    );
    Ok(Some(told))
}

/// The one line for the revoked members a human listing leaves out
/// (da-73gyz). A revert revokes too, and so does a leave (da-dsob1), so the
/// line says «former», which names all three. `status` counts only the two
/// it can show: a member that left is no copy to stand with, and has no row
/// there even with `--show-revoked`.
fn print_hidden(n: usize) {
    if let Some(line) = hidden_line(n) {
        println!("  {line}");
    }
}

fn hidden_line(n: usize) -> Option<String> {
    let s = if n == 1 { "" } else { "s" };
    (n > 0).then(|| format!("{n} former member{s} hidden — `--show-revoked`"))
}

pub(super) const GREEN: &str = "\x1b[32m";
pub(super) const YELLOW: &str = "\x1b[33m";
pub(super) const RED: &str = "\x1b[31m";

/// A table a person reads (da-hub6q): each cell a text and the color it is
/// painted in, each column as wide as its widest cell, two spaces between,
/// a column empty under its `heads` header rows left out. Painted after it is measured,
/// so color moves no column, and plain off a terminal or under `NO_COLOR`.
pub(super) fn table(rows: &[Vec<(String, &str)>], heads: usize) -> Vec<String> {
    let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
    let kept: Vec<usize> = (0..cols)
        .filter(|&j| {
            rows.iter()
                .skip(heads)
                .any(|r| r.get(j).is_some_and(|c| !c.0.is_empty()))
        })
        .collect();
    let width = |j: usize| {
        rows.iter()
            .filter_map(|r| r.get(j))
            .map(|c| c.0.chars().count())
            .max()
            .unwrap_or(0)
    };
    let widths: Vec<usize> = kept.iter().map(|&j| width(j)).collect();
    rows.iter()
        .map(|r| {
            let cells: Vec<String> = kept
                .iter()
                .zip(&widths)
                .map(|(&j, w)| {
                    let (text, code) = r.get(j).map_or(("", ""), |c| (c.0.as_str(), c.1));
                    let pad = w - text.chars().count();
                    format!("{}{}", paint(code, text), " ".repeat(pad))
                })
                .collect();
            cells.join("  ").trim_end().to_string()
        })
        .collect()
}

/// What a table leaves for below it (da-hub6q): after a blank line, a ⚠ in
/// yellow.
pub(super) fn print_below(lines: &[String]) {
    if !lines.is_empty() {
        println!();
    }
    for l in lines {
        match l.starts_with('⚠') {
            true => println!("{}", paint(YELLOW, l)),
            false => println!("{l}"),
        }
    }
}

/// `datum sync status`: per member, how this copy stands with it.
fn status(db: &Db, json: bool, show_revoked: bool, no_grants: bool) -> Result<()> {
    // A copy that joined across a sync floor holds the chain's records alone,
    // and is a member of it (da-52vdj).
    let chain = db.sync_chain_served()?;
    // What its handshake says it runs, a test's knobs too.
    let runs = datum_core::migrations::said_version();
    let mine = db.sync_endpoint_id()?;
    let pending = db.sync_join_pending()?;
    // Before a member admits it, the name its pending join joins as (da_ctt4sco0).
    let label = chain
        .member(&mine)
        .map(|m| m.label.clone())
        .unwrap_or_else(|| {
            pending
                .as_ref()
                .and_then(|j| j.label.clone())
                .unwrap_or_else(copy_label)
        });
    let peers = db.sync_status()?;
    let paused = db.sync_paused()?;
    let notices = db.sync_notices_unacked()?;
    let unlocks: Vec<_> = notices.iter().filter(|n| n.kind == "unlock").collect();
    let clock = db.sync_clock_waits()?;
    let upgrade = db.sync_upgrade_warnings()?;
    let (asked, asked_json) = super::sync_upgrade::shown(db, &chain)?;
    let unsent = db.sync_unsent()?;
    // A grant this database carries or grants (da-pofki): only with one
    // possible are the install's other databases opened to read them.
    let grants = match no_grants || (chain.grants.is_empty() && !chain.has_unused_invite()) {
        true => Vec::new(),
        false => super::sync_grant::seen(&super::sync_grid::chains(db)?)
            .into_iter()
            .filter(|s| {
                s.carrier == chain.id || s.what.as_ref().is_some_and(|w| w.chain == chain.id)
            })
            .collect(),
    };
    // What `datum check spool` finds: changes queued here, not landed (da-3j6g7).
    let spool: Vec<String> = crate::commands::check::spool_issues(db, false)?
        .into_iter()
        .map(|i| i.message)
        .collect();
    // The account this copy is signed in to (da-mzqs4): one unreadable is no account.
    // One that does not read is no account, and said below.
    let (signed_in, unread) = match account() {
        Ok(a) => (a, None),
        Err(e) => (None, Some(format!("{e:#}"))),
    };
    let signed = signed_in.as_ref().map(|a| a.key.clone());
    let admitting = db.sync_admission_waits()?;
    if json {
        let path = db.conn().path().unwrap_or_default();
        let name = std::path::Path::new(path)
            .file_stem()
            .map(|s| s.to_string_lossy());
        // A purge dissolved it (da-qzrj9): no chain, as `chain list` says;
        // a copy joining one names the member it joins through.
        let live = chain.exists() && chain.dissolved().is_none();
        let members: Vec<Value> = match chain.dissolved() {
            Some(_) => Vec::new(),
            None => peers
                .iter()
                .map(|p| {
                    let mut v = json!({
                        "endpoint": p.endpoint, "client": p.client, "label": p.label,
                        "kind": p.kind, "revoked": p.revoked, "purged": p.purged,
                        "reader": p.role == chain::Role::Reader, "role": p.role.as_str(),
                        "filter": filter_json(p.filter.as_ref()), "state": p.state,
                        "to_send": p.to_send, "last_seen": p.last_seen, "last_synced": p.last_synced, "last_heard": p.last_heard,
                        "last_verify": p.last_verify.as_ref().map(|(at, m)| json!({"at": at, "match": m})),
                        "error": p.error, "error_at": p.error_at, "addr": p.addr,
                    });
                    p.vault.iter().for_each(|said| v["vault"] = said.clone()); // absent unsaid (da_oi2rlnh0)
                    v
                })
                .collect(),
        };
        let unlocked: Vec<Value> = unlocks
            .iter()
            .map(|n| json!({"by": n.label, "at": n.at}))
            .collect();
        let out = json!({
            "db": name, "paused": paused, "relay": db.sync_relay()?,
            "chain": live.then_some(&chain.id),
            "dissolved": chain.dissolved().map(|_| &chain.id),
            "debug": db.debug_copy()?,
            "open": live && chain.is_open(), "unlocked": unlocked,
            "this": {
                "endpoint": mine, "client": db.sync_client_id()?, "label": label,
                "device": datum_core::db::device_id(), "account": signed,
                "datum": datum_core::build(), "schema": runs.0, "floor": runs.1,
                "reader": chain.member(&mine).is_some_and(|m| m.role() == chain::Role::Reader),
                "role": chain.member(&mine).map(|m| m.role().as_str()),
                "revoked": chain.member(&mine).and_then(|m| m.revoked.as_deref()).map(chain::hlc_time),
                "filter": filter_json(chain.filter(&mine)),
                "admitting": admitting,
            },
            "members": members,
            "notices": said(db, notices.clone()).into_iter().map(|(n, text)| json!({
                "subject": n.subject, "kind": n.kind, "label": n.label, "at": n.at, "via": n.via,
                "who": n.who(), "endpoint": n.endpoint(),
                "text": text,
            })).collect::<Vec<_>>(),
            "clock": clock.iter().map(|w| json!({
                "endpoint": w.endpoint, "label": w.label, "ops": w.ops,
                "ahead_ms": w.ahead_ms, "text": w.to_string(),
            })).collect::<Vec<_>>(),
            "upgrade": upgrade, "unsent": unsent, "spool": spool,
            "unheld": db.sync_unheld()?,
            "pin": asked_json["pin"], "asked": asked_json["asked"],
            "grants": grants.iter().map(|g| g.json()).collect::<Vec<_>>(),
            "pending_join": pending.as_ref().map(pending_json),
            "vault": super::sync_vault::status_json(db)?,
        });
        println!("{out}");
        return Ok(());
    }
    // Said in a chain or none: the pipe syncs copies in none.
    let mut below: Vec<String> = clock
        .iter()
        .map(ToString::to_string)
        .chain(spool)
        .map(|w| format!("⚠ {w}"))
        .collect();
    if let Some(key) = &signed {
        below.push(format!(
            "signed in to account {key} — `datum sync logout` signs out"
        ));
    }
    // Where it lapses on the relay (da-j4e60): asked of the relay, in words alone.
    #[cfg(feature = "net")]
    if let Some(a) = &signed_in {
        below.push(match relay_record(&a.public, 3) {
            Ok(held) => record_said(held.as_ref(), a.signs()),
            Err(e) => format!("⚠ the account's chain list on the relay was not read: {e:#}"),
        });
    }
    if let Some(why) = &unread {
        below.push(format!("⚠ signed in to no account: {why}"));
    }
    if let Err(why) = db.sync_refuse_debug() {
        println!("{why}");
        print_below(&below);
        return Ok(());
    }
    if let Some(words) = dissolved(&chain) {
        println!("{words}");
        print_below(&below);
        return Ok(());
    }
    if let Some(j) = &pending {
        println!("{}", pending_words(j));
    }
    if admitting {
        below.push(format!("{ADMITTING}: its admission is here, and applies once the chain's history before it has"));
    }
    if !chain.exists() {
        match peers.is_empty() {
            true if pending.is_some() => {}
            true => println!("{NO_CHAIN}"),
            false => peers
                .iter()
                .for_each(|p| println!("{}", joining(&p.label, &p.endpoint))),
        }
        print_below(&below);
        return Ok(());
    }
    if let Some(at) = &paused {
        below.push(format!(
            "⚠ paused since {}: this copy neither sends nor receives — `datum sync resume`",
            local(at)
        ));
    }
    below.extend(super::sync_vault::status_line(db)?);
    println!(
        "sync chain {} · this copy {label} ({})",
        chain.id,
        &mine[..10]
    );
    // An empty field here reads as «not shared», not «nothing logged».
    // A writer is filtered too (da-pbli4): the role is the member's.
    if let Some(f) = chain.filter(&mine) {
        let role = chain.member(&mine).map_or("reader", |m| m.role().as_str());
        let fields: Vec<&str> = f.fields.iter().flatten().map(String::as_str).collect();
        match fields.is_empty() {
            true => println!("a {role}, {}", f.describe()),
            false => println!("a {role}, {}: {}", f.describe(), fields.join(", ")),
        }
    }
    match chain.member(&mine).map(|m| (&m.left, &m.revoked)) {
        Some((Some(at), _)) => below.push(format!(
            "⚠ this copy signed its departure at {}: `datum sync chain leave` finishes once a \
             member holds it",
            local(chain::hlc_time(at))
        )),
        Some((_, Some(at))) => below.push(format!(
            "⚠ this copy was expelled at {}: it syncs again once a member's invite admits it, \
             or `datum sync chain leave` keeps every entry and starts afresh",
            local(chain::hlc_time(at))
        )),
        _ => {}
    }
    if chain.is_open() {
        below.push(OPEN.into());
    }
    #[cfg(feature = "net")]
    if super::sync_daemon::missing() {
        below.push(
            "⚠ no sync daemon: this copy syncs only when `datum sync` is run — \
             `datum sync --auto` keeps it syncing in the background"
                .into(),
        );
    }
    // What `datum sync check` shows too, from the same source (da-nq07y).
    below.extend(upgrade.iter().chain(&unsent).map(|w| format!("⚠ {w}")));
    below.extend(asked);
    below.extend(said(db, notices).iter().map(|(n, t)| notice_line(n, t)));
    below.extend(grants.iter().map(|g| g.line()));
    let (shown, hidden): (Vec<_>, Vec<_>) = peers.iter().partition(|p| show_revoked || !p.revoked);
    let head = ["DEVICE", "ID", "STATE", "TO SEND", "LAST", "ROLE", "NOTE"];
    let mut rows: Vec<Vec<(String, &str)>> = vec![head.map(|h| (h.to_string(), BOLD)).to_vec()];
    for p in &shown {
        let when = match p.state {
            "error" => p.error_at.clone(),
            "never" => None,
            // When it was last up: why it is not is the same every time.
            "offline" => p.last_seen.clone(),
            _ => p
                .last_verify
                .as_ref()
                .map(|(at, _)| at.clone())
                .or(p.last_seen.clone()),
        };
        let role = match (p.role, &p.filter) {
            (chain::Role::Member, _) => String::new(),
            (r, Some(f)) => format!("{} ({})", r.as_str(), f.describe()),
            (r, None) => r.as_str().into(),
        };
        let gone = match (p.purged, p.revoked) {
            (true, _) => Some("UNJOINED".to_string()),
            (_, true) => Some("EXPELLED".to_string()),
            _ => None,
        };
        let error = p
            .error
            .clone()
            .filter(|_| p.state != "offline")
            .or_else(|| p.no_address(&peers));
        let note: Vec<String> = gone.into_iter().chain(error).collect();
        let color = match p.state {
            "synced" => GREEN,
            "pending" => YELLOW,
            "error" => RED,
            _ => GREY_FG,
        };
        rows.push(vec![
            (p.label.clone(), ""),
            (p.endpoint[..10].to_string(), GREY_FG),
            (p.state.to_string(), color),
            (p.to_send.to_string(), ""),
            (when.as_deref().map_or("-".into(), local), ""),
            (role, ""),
            (
                note.join("  "),
                if p.purged || p.revoked { RED } else { "" },
            ),
        ]);
    }
    if !shown.is_empty() {
        for line in table(&rows, 1) {
            println!("  {line}");
        }
    }
    // What the count is, where one waits (da_0b5g04v9): a copy that just
    // joined holds one already, its own `describe`.
    if shown.iter().any(|p| p.to_send > 0) {
        below.insert(0, TO_SEND.into());
    }
    below.extend(hidden_line(hidden.len()));
    print_below(&below);
    Ok(())
}

/// What `sync status`'s TO SEND counts.
const TO_SEND: &str = "TO SEND counts the changes this copy holds that the member lacks: \
     to entries, to fields' specs (a field's first entry writes one), and to the chain's own \
     records (this copy's name, an admission)";

/// The warnings (da-odwc7): once, on the first command after the chain
/// admits an endpoint or an admin, since each can read and write
/// everything, or is unlocked. Each also stays in `datum sync check` and
/// `datum sync status` until `datum sync chain ack`. `before` is what was unannounced when the
/// command began, so a session never tells its own admissions to nobody,
/// and this runs after the command's output, which would push the warning
/// off the screen: a command that died first leaves it to the next
/// (da-36xnc).
pub fn warn_new_members(db: &Db, before: &[Notice]) {
    if before.is_empty() {
        return;
    }
    let mut now = db.sync_notices_unannounced().unwrap_or_default();
    now.retain(|n| before.iter().any(|b| b.subject == n.subject));
    for n in &now {
        let _ = db.sync_notice_announced(n);
    }
    for (n, text) in said(db, now) {
        eprintln!("{}", notice_line(&n, &text));
    }
}

/// The notices in words (da-o9xdd), in this reader's local time and by
/// the label the chain gives each device now, each with its text.
fn said(db: &Db, mut notices: Vec<Notice>) -> Vec<(Notice, String)> {
    if let Ok(chain) = db.sync_chain() {
        for n in &mut notices {
            if let Some(m) = n.endpoint().and_then(|e| chain.member(e)) {
                n.label = m.label.clone();
            }
        }
    }
    notices
        .into_iter()
        .map(|n| {
            let at = local(&n.at);
            let text = match n.kind.as_str() {
                "endpoint" => format!("another device joined: {}, at {at}", n.label),
                "rejoin" => format!("{} joined again, at {at}", n.label),
                "two_places" => format!(
                    "agent {}'s code is in use in two places: a copy replaced at {at} was in use at {}",
                    n.label,
                    local(&n.via)
                ),
                "admin" => format!("new sync admin {} ({}) added {at}", n.label, n.who()),
                "unlock" => format!("sync chain unlocked by {} at {at}", n.label),
                "refused" => format!("changes from {} refused ({}), since {at}", n.label, n.via),
                "unwritten" => format!(
                    "a change from {} this datum cannot write ({}), since {at}",
                    n.label, n.via
                ),
                "wipe" => format!(
                    "sync chain {} by {} at {at}: what this copy held is in {} \
                     — `datum db restore {} --merge` brings it back",
                    match n.subject.starts_with("purge:") {
                        true => "purged",
                        false => "restored to a backup",
                    },
                    n.label,
                    n.via,
                    n.via
                ),
                kind => format!("sync notice ({kind}): {}, at {at}", n.label),
            };
            (n, text)
        })
        .collect()
}

/// An RFC 3339 instant on this reader's clock: the time alone today.
pub(super) fn local(at: &str) -> String {
    on_readers_clock(at, "%H:%M")
}

/// A notice as a warning, with what clears it: a device's, what revokes
/// it, should it not be the reader's.
fn notice_line(n: &Notice, text: &str) -> String {
    let who = n.who();
    match n.kind.as_str() {
        "unlock" => format!("⚠ {text} — {UNLOCK_HINT}"),
        "wipe" => format!("⚠ {text}; `datum sync chain ack {who}` to acknowledge"),
        "endpoint" | "rejoin" => format!(
            "⚠ {text} — not yours? `datum sync chain expel {who}`; \
             `datum sync chain ack {who}` to acknowledge"
        ),
        "refused" => format!(
            "⚠ {text} — yours? `datum sync chain invite` admits it; \
             `datum sync chain ack {who}` to acknowledge"
        ),
        "unwritten" => format!(
            "⚠ {text} — `datum upgrade` may write it; \
             `datum sync chain ack {who}` to acknowledge"
        ),
        "two_places" => format!(
            "⚠ {text} — not yours? remove the agent, `datum sync chain expel {who}`, and make \
             a new code; `datum sync chain ack {who}` to acknowledge"
        ),
        _ => format!(
            "⚠ {text} — `datum sync chain list` to review, `datum sync chain ack {who}` to acknowledge"
        ),
    }
}

/// What an unlock notice asks of the person reading it.
const UNLOCK_HINT: &str =
    "other devices may have relied on the lock; `datum sync chain ack unlock` to acknowledge";

/// The sync chain's new endpoints and admins (da-odwc7), and its unlocks
/// (da-aam46), and the backups a chain restore or purge left here (da-uk23v,
/// da-acwey), until
/// `datum sync chain ack` says they are known; a member's newer schema; and
/// changes no other device has. `sync status` shows each from the same
/// source (da-nq07y).
pub fn notice_issues(db: &Db) -> Result<Vec<Issue>> {
    // One finding per section its notices' source names (da-0c2ne).
    let mut groups: Vec<Vec<(Notice, String)>> = Vec::new();
    let section = |n: &Notice| Source::Notice(&n.kind).section();
    for (n, text) in said(db, db.sync_notices_unacked()?) {
        match groups.iter_mut().find(|g| section(&g[0].0) == section(&n)) {
            Some(g) => g.push((n, text)),
            None => groups.push(vec![(n, text)]),
        }
    }
    let mut out = Vec::new();
    for notices in groups {
        let (domain, category) = section(&notices[0].0);
        let head = match notices[0].0.kind.as_str() {
            "unlock" => format!("the sync chain was unlocked: {UNLOCK_HINT}"),
            "wipe" => "a restore or purge of the sync chain dropped what this copy held, which \
                       a backup keeps; `datum sync chain ack` once it is back or not wanted"
                .into(),
            "refused" => format!(
                "changes from {} device(s) outside the sync chain were refused; \
                 they apply once the chain admits the device",
                notices.len()
            ),
            "unwritten" => format!(
                "changes from {} device(s) were refused, as this datum cannot write their rows; \
                 they are tried again once this copy upgrades",
                notices.len()
            ),
            "two_places" => format!(
                "{} agent code(s) in use in two places at once, the tell of a leaked code",
                notices.len()
            ),
            _ => format!("{} new to the sync chain", notices.len()),
        };
        // A device's line is `sync status`'s, with what acknowledges or revokes it.
        let lines: Vec<_> = notices
            .iter()
            .map(|(n, text)| match n.kind.as_str() {
                "unlock" | "wipe" => format!("  ⚠ {text}"),
                _ => format!("  {}", notice_line(n, text)),
            })
            .collect();
        out.push(Issue {
            domain,
            severity: Severity::Warning,
            category,
            message: format!("{head}:\n{}", lines.join("\n")),
            count: notices.len(),
            example: None,
            entries: Vec::new(),
            rendered_block: String::new(),
        });
    }
    // A member runs a newer schema than this copy (da-3zqyv), and changes
    // made here no other device has (da-u10rl).
    let upgrade = db.sync_upgrade_warnings()?.into_iter();
    let unsent = db.sync_unsent()?.into_iter();
    let warnings = upgrade.map(|w| ("sync_upgrade", w));
    for (category, w) in warnings.chain(unsent.map(|w| ("sync_unsent", w))) {
        out.push(Issue {
            domain: Domain::Sync,
            severity: Severity::Warning,
            category,
            message: format!("⚠ {w}"),
            count: 1,
            example: None,
            entries: Vec::new(),
            rendered_block: String::new(),
        });
    }
    Ok(out)
}

/// The relay the endpoint binds for `u`, refusing one it could not bind, and
/// only that (da-3id8q): it parses the URL as iroh's `RelayUrl`, a `url::Url`,
/// so this parses it with the same parser and takes http and https alone. The
/// parsed form is what is kept and shown, the relay that will be used.
fn relay_bound(u: &str) -> Result<String> {
    match url::Url::parse(u) {
        Ok(p) if matches!(p.scheme(), "http" | "https") => Ok(p.into()),
        Ok(_) | Err(url::ParseError::RelativeUrlWithoutBase) => {
            bail!("a relay is an http or https URL, got '{u}'")
        }
        Err(url::ParseError::EmptyHost) => bail!("a relay URL names its host, got '{u}'"),
        Err(e) => bail!("not a relay URL, '{u}': {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A device entering a chain on a terminal is asked its name and its
    /// person's username, Enter keeping what is offered; a username kept
    /// for the install is what a later chain offers; given both, or piped,
    /// nothing is asked (da-xza37).
    #[cfg(feature = "net")]
    #[test]
    fn a_device_entering_a_chain_is_asked_its_name_and_username() {
        use datum_test_util::{env_lock, ScopedEnv};
        let _lock = env_lock();
        let home = tempfile::tempdir().unwrap();
        let _home = ScopedEnv::set("DATUM_HOME", home.path());
        let _env = ScopedEnv::remove("DATUM_USERNAME");
        let asked = |label: Option<&str>, user: Option<&str>, typed: &str, terminal| {
            let (label, user) = (label.map(String::from), user.map(String::from));
            who_enters(label, user, &mut typed.as_bytes(), terminal).unwrap()
        };
        let some = |s: &str| Some(s.to_string());
        assert_eq!(
            asked(None, None, "desk\nbea\n", true),
            (some("desk"), some("bea"))
        );
        assert_eq!(asked(None, None, "\n\n", true), (None, None));
        // Given, each is asked no more: the one line typed answers the other.
        assert_eq!(
            asked(some("desk").as_deref(), None, "bea\n", true),
            (some("desk"), some("bea"))
        );
        assert_eq!(asked(None, None, "desk\nbea\n", false), (None, None));
        // Kept, the username is offered again: Enter keeps it.
        crate::config::set_username("bea").unwrap();
        assert_eq!(crate::config::username(), some("bea"));
        assert_eq!(asked(None, None, "\n\n", true), (None, None));
        assert_eq!(asked(None, None, "\nbea\n", true), (None, None));
        crate::config::set_username("").unwrap();
        assert_eq!(crate::config::username(), None);
    }

    /// A session's endpoint binds its command alone (da-otz0d): the next on
    /// this thread, a REPL's next line, gives the copy a new key.
    #[test]
    fn a_sessions_endpoint_is_bound_for_its_command_alone() {
        let db = Db::open_in_memory().unwrap();
        let id = db.sync_endpoint_id().unwrap();
        let vector = SyncCommand::As(
            id.clone(),
            Box::new(SyncCommand::Vector { provisional: false }),
        );
        sync(vector, None, &db).unwrap();
        assert_ne!(db.sync_rekey().unwrap(), id);
    }

    /// A verb agrees with its count, a count of zero says nothing, and the
    /// definitions a device signed beside its entries are named (da-sivjb).
    #[test]
    fn unjoin_words_agree_with_their_counts() {
        let words = |created, edited, deleted, defined| {
            let at = Some("2026-10-07T10:00:00Z".to_string());
            let p = chain::PurgePreview {
                created,
                edited,
                deleted,
                defined,
                first: at.clone(),
                last: at,
            };
            let w = unjoin_words("b", "0123456789abcdef", &p);
            w.split_once(": ").unwrap().1.to_string()
        };
        let back = "back to the state without it; it is expelled";
        assert_eq!(
            words(1, 1, 1, 0),
            format!("1 entry it created goes, 1 it edited and 1 it deleted go {back}")
        );
        assert_eq!(words(2, 0, 0, 0), "2 entries it created go; it is expelled");
        assert_eq!(words(0, 1, 0, 0), format!("1 entry it edited goes {back}"));
        assert_eq!(words(0, 0, 3, 0), format!("3 entries it deleted go {back}"));
        assert_eq!(
            words(1, 0, 1, 0),
            format!("1 entry it created goes, 1 it deleted goes {back}")
        );
        assert_eq!(
            words(1, 0, 0, 2),
            "1 entry it created goes, 2 definitions it signed go; it is expelled"
        );
        assert_eq!(
            words(0, 1, 0, 1),
            format!("1 entry it edited goes back to the state without it, 1 definition it signed goes; it is expelled")
        );
    }
}
