//! An agent's code (da-bdyor): `datum sync chain agent` makes a device key
//! and a standing admission for it (da-zkwiu), and prints the code that
//! holds the key, the chain and where to dial; `datum sync restore <code>`,
//! in a sandbox with nothing kept, makes a fresh copy of that device: a
//! session its own claim admits through the standing (da-tkbtu,
//! docs/sync-vault.md §4.2), from a member online or from the vault.

use anyhow::{bail, ensure, Context, Result};
use datum_core::db::chain::{self, Role};
use datum_core::db::Db;
use datum_parse::time::{system_timestamp, TimestampExt};
use jiff::SignedDuration;
use serde_json::json;

use super::sync::{caps, checked, invite, local, sign_all};
use crate::args::SyncFilter;
use std::time::Duration;

/// What a restored copy's last line says, since its sandbox keeps nothing.
const AFTER: &str =
    "Run `datum sync` after writing: an entry not yet synced is lost with this sandbox";

/// A restore whose code was accepted but that synced with no device of the
/// chain (da_48bxi54r): its last line says so, and `datum` exits with its
/// own code, saying nothing more.
#[derive(Debug)]
pub struct NotSynced;

impl std::fmt::Display for NotSynced {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("not synced yet")
    }
}

impl std::error::Error for NotSynced {}

/// A restore's last line when nothing synced: what is true whoever the
/// person is, browsers alone or not, and with a vault or none.
fn not_synced(vault: bool) -> String {
    let how = match vault {
        true => {
            "no device of the chain answered, and its sync vault had nothing yet. \
                 Keep a device of the chain online (the one that made the code, or any member)"
        }
        false => {
            "no device of the chain answered. Keep a device of the chain online \
                  (the one that made the code, or any member), or connect a sync vault"
        }
    };
    format!("Not synced yet: the code is accepted, but {how}, and run `datum sync`.")
}

/// How long a restore keeps trying the chain's devices (da_48bxi54r): a tab
/// that has just made the code may still be reaching its relay.
/// `DATUM_SYNC_RESTORE_WAIT_S` says otherwise, for the tests.
#[cfg(feature = "net")]
fn patience() -> Duration {
    let set = std::env::var("DATUM_SYNC_RESTORE_WAIT_S").ok();
    Duration::from_secs(set.and_then(|s| s.parse().ok()).unwrap_or(60))
}

/// Why `role` makes no agent a member (da-10145): an agent that writes is a
/// writer, changing only its own entries, unless its code grants it more.
pub(super) const AT_MOST_A_WRITER: &str = "an agent is at most a writer, changing only the \
    entries it created: for more, make it a new code with `--any-entry`";

/// `datum sync chain agent`: the standing record, signed as an admin act,
/// and the agent's code; `--json` says it for datum.day, which makes the
/// code itself from the secret, its CLI having no network.
#[allow(clippy::too_many_arguments)]
pub(super) fn agent(
    db: &Db,
    label: String,
    level: &str,
    role: Role,
    filter: Option<SyncFilter>,
    any_entry: bool,
    expires_secs: Option<u64>,
    admin_key: Option<&str>,
    json_out: bool,
) -> Result<()> {
    let mut chain = db.sync_chain()?;
    // A code needs a chain: a copy in none starts one, as datum.day does
    // (da_lopbl2e3). Only an invite starts one, and this one is never shown,
    // so it admits no one: a reader's, lapsing at once (da-ca5r3).
    if !chain.exists() || chain.dissolved().is_some() {
        let reader = caps(db, Role::Reader, None)?;
        invite(db, Duration::ZERO, admin_key, reader, None, false)?;
        #[cfg(feature = "net")]
        super::sync_daemon::auto_install(db);
        chain = db.sync_chain()?;
    }
    let label = checked(label.trim().into())?;
    ensure!(
        !label.is_empty(),
        "--label names the agent: it cannot be blank"
    );
    let filtered = filter.is_some();
    let mut caps = caps(db, role, filter)?;
    // Any-entry scope, its person's grant: every copy's fold reads it from
    // this record alone, and a member's role carries it (da-10145).
    if any_entry {
        caps["any_entry"] = true.into();
    }
    let secret = chain::new_admin_secret();
    let device = chain::read_admin_secret(&secret).context("a new device key")?;
    let device = chain::bind_device(&device, "", "").0;
    let expires =
        expires_secs.map(|s| system_timestamp().plus(SignedDuration::from_secs(s as i64)));
    // A standing admission makes its device an agent, never an admin
    // (`Chain.agents`, `Chain::agent_refuses`): one offered for a person's own
    // device would inherit that rule.
    let record = json!({
        "type": "standing", "chain": chain.id, "device": device, "caps": caps,
        "label": label, "expires": expires.map(|e| e.to_rfc3339()),
        "created": system_timestamp().to_rfc3339(),
    });
    let fields: Option<Vec<String>> = caps.get("fields").map(|f| {
        let f = f.as_array().into_iter().flatten();
        f.filter_map(|f| f.as_str().map(Into::into)).collect()
    });
    let until = expires.map(|e| e.as_second() as u64);
    // What its copy is sent, which its code says (da_jevdt48z): `{}` everything.
    let reads = chain::Filter::from_json(&caps).map_or(json!({}), |f| f.to_json());
    // Its own grant to the vault, so it restores with no device online
    // (docs/sync-vault.md §4.3 step 2); not under `--json`, whose stdout is
    // one line, no Allow link.
    #[cfg(feature = "net")]
    let vault = match json_out {
        true => None,
        false => super::sync_vault::agent_grant(db, &device, role.writes())?,
    };
    #[cfg(feature = "net")]
    let code = Some(ended_on_failure(
        db,
        &device,
        datum_sync::agent_code(
            db,
            &secret,
            &label,
            role.as_str(),
            fields.clone(),
            reads.clone(),
            until,
            vault,
        ),
    )?);
    #[cfg(not(feature = "net"))]
    let code: Option<String> = None;
    if json_out {
        let out = json!({
            "secret": secret, "device": device, "agent": label, "level": level,
            "role": role.as_str(), "fields": fields, "reads": reads, "code": code, "any_entry": any_entry,
            "expires": expires.map(|e| e.to_rfc3339()),
        });
        println!("{out}");
    }
    // Said first, as `sync new-invite` says its secret: datum.day signs a
    // locked chain's record by `sync approve`, from the approve link. An
    // approval refused leaves a secret no standing record names, which
    // admits no one.
    let signed = sign_all(db, vec![record], &chain, admin_key);
    #[cfg(feature = "net")]
    let signed = ended_on_failure(db, &device, signed);
    signed?;
    // The vault's names key and epochs, sealed to the standing now, so the
    // restore's one session carries them (docs/sync-vault.md §1.7).
    db.vault_names_seal_new_holders()?;
    db.vault_seal_new_holders()?;
    if json_out {
        return Ok(());
    }
    let mut what = match chain::Filter::from_json(&caps).filter(|_| filtered) {
        Some(f) => format!("a {}, {}", role.as_str(), f.describe()),
        None => format!("a {}", role.as_str()),
    };
    if role.writes() {
        what += match any_entry {
            true => ", changing any entry of its fields, yours too",
            false => ", changing only the entries it created",
        };
    }
    println!("agent {label} ({level}): {what}");
    println!("Its code makes a fresh copy of it each time, a session of its own.");
    match expires {
        Some(e) => println!(
            "Anyone with this code is this agent until it expires or you remove it.\n\
             It expires {}; `datum sync chain expel {label}` removes it. The code:",
            local(&e.to_rfc3339())
        ),
        None => println!(
            "Anyone with this code is this agent until you remove it: it never expires \
             (--expires never).\n`datum sync chain expel {label}` removes it. The code:"
        ),
    }
    println!();
    println!(
        "{}",
        code.as_deref()
            .unwrap_or("(this build has no network, so no code)")
    );
    println!();
    println!("On the agent, with nothing kept: `datum sync restore '<CODE>'`, or DATUM_AGENT_CODE=<CODE> and `datum sync restore`");
    Ok(())
}

/// `done`, the agent `device`'s grant ended where it failed: no standing
/// names it, so no expel could end it later. A failed ending is said, and
/// `done`'s own error returned.
#[cfg(feature = "net")]
fn ended_on_failure<T>(db: &Db, device: &str, done: Result<T>) -> Result<T> {
    if done.is_err() {
        if let Err(e) = super::sync_vault::end_agent_grant(db, device) {
            eprintln!("⚠ the agent's vault grant could not be ended: {e:#}");
        }
    }
    done
}

/// `datum sync restore [<CODE>]`: this install becomes the code's device,
/// and this database a fresh copy of the agent, joined by its standing
/// admission and synced at its level. A copy restored already syncs.
#[cfg(feature = "net")]
pub(super) fn restore(db: &Db, code: Option<String>) -> Result<()> {
    let env = std::env::var("DATUM_AGENT_CODE").ok();
    let code = code
        .or(env.filter(|c| !c.trim().is_empty()))
        .context("no code: `datum sync restore <CODE>`, or DATUM_AGENT_CODE in the env")?;
    let a = datum_sync::Agent::decode(&code)?;
    if let Some(at) = a
        .expires
        .filter(|at| *at as i64 <= system_timestamp().as_second())
    {
        let at = jiff::Timestamp::from_second(at as i64).unwrap_or_default();
        bail!(
            "this agent's code expired at {}: restoring nothing; {}",
            local(&at.to_rfc3339()),
            datum_core::db::chain::NEW_CODE
        );
    }
    // Every refusal before the device key is set, so a refused restore
    // leaves the install as it was; a live member of the code's chain, the
    // agent's copy or the person's own, only syncs.
    let chain = db.sync_chain()?;
    let me = db.sync_endpoint_id()?;
    if chain.exists() {
        ensure!(
            chain.id == a.chain && chain.dissolved().is_none(),
            "this database is in another sync chain: restore into a fresh one, `datum --db <NAME> sync restore`"
        );
        if chain.member(&me).is_some_and(|m| m.revoked.is_none()) {
            datum_sync::now_all(db, false)?;
            println!("{AFTER}");
            return Ok(());
        }
    }
    let device: String = a.device.iter().map(|b| format!("{b:02x}")).collect();
    crate::config::set_device_key(&device)?;
    // The code's own grant to the vault, kept as `sync vault keep` would.
    if let Some(mut grant) = a
        .vault
        .clone()
        .filter(|_| db.vault_store().ok().flatten().is_none())
    {
        grant["connected"] = system_timestamp().to_rfc3339().into();
        db.vault_store_keep(&grant)?;
    }
    let granted = db.vault_store()?.is_some();
    let _first = super::sync_daemon::first_sync(db)?;
    let proof = db.sync_standing_claim(&a.device, &a.chain)?;
    let label = a.label.clone();
    // A restore installs no daemon, so it keeps trying the chain's devices
    // itself; with a vault kept, it tries once and reads the vault.
    let wait = match db.vault_store()? {
        Some(_) => Duration::ZERO,
        None => patience(),
    };
    datum_sync::connect(
        db,
        &a.link(proof)?,
        label.as_deref(),
        None,
        &|| false,
        &|| {},
        wait,
    )?;
    // No member answered: the vault brings the chain, and this session's
    // claim admits it through the standing (docs/sync-vault.md §4.2).
    if db.sync_chain()?.member(&me).is_none() {
        if let Some((line, _)) = super::sync_vault::now(db)? {
            println!("{line}");
        }
    }
    if db.sync_chain()?.member(&me).is_some() {
        println!("{AFTER}");
    } else if !db.sync_floors_apart()?.is_empty() {
        // Across a sync floor only membership crossed (da-bt162): restoring
        // again changes nothing until one datum updates, which its line says.
        bail!("not restored: a sync floor stands between this copy and the chain; update datum as said above");
    } else {
        match granted {
            true => println!("This sandbox keeps nothing: in a fresh one, restore the code again"),
            false => println!(
                "This sandbox keeps nothing: in a fresh one, restore the code again. It carries no grant \
                 to the vault, so it restores only with a member online: its person makes a new code \
                 with the vault connected"
            ),
        }
        println!("{}", not_synced(granted));
        return Err(NotSynced.into());
    }
    Ok(())
}
