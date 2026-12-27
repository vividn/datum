//! The account's record and its pages of devices (da-rnxp4, da_buol0ko5):
//! what a device signed in publishes of the account's chains, and what a
//! device signing in reads of them, before any member is online.

use anyhow::{Context, Result};
use datum_core::db::account;
use datum_core::db::Db;
use datum_parse::time::system_timestamp;
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[cfg(feature = "net")]
use super::sync::relay_record;
use super::sync::{Account, ASK_PASSKEY};

/// Pages of devices, each its pkarr name and its relay body, hex.
type Pages = Vec<(String, String)>;

/// The devices a passkey's sign-in read from the account's pages (da_buol0ko5).
pub(super) fn listed_words(devices: &[account::Device]) -> String {
    if devices.is_empty() {
        return String::new();
    }
    let each: Vec<String> = devices
        .iter()
        .map(|d| match d.kind.as_str() {
            "member" => d.label.clone(),
            kind => format!("{} ({kind})", d.label),
        })
        .collect();
    format!(". Your account lists its devices: {}", each.join(", "))
}

/// The vault the account's record names for the chain, and how this device
/// reaches it: the person's grant once a member admits it, or one of its own
/// before (da_buol0ko5, docs/sync-vault.md §3.3).
pub(super) fn vault_words(vault: Option<&str>) -> String {
    match vault {
        None => String::new(),
        Some("dropbox") => ". It has a sync vault in Dropbox: this device connects once a member is online, or now with `datum sync vault connect dropbox`".into(),
        Some("onedrive") => ". It has a sync vault in OneDrive: this device connects once a member is online, or now with `datum sync vault connect onedrive`".into(),
        Some("s3") => ". It has a sync vault in an S3 bucket: `datum sync vault connect s3` with a key of this device's own".into(),
        Some(other) => format!(". It has a sync vault ({other})"),
    }
}

/// Whether pending join `j` may still be admitted: not refused, its invite not expired. One
/// that may not holds no chain, so signing in again joins it afresh (da_xn25dqg6).
pub(super) fn waits(j: &datum_core::db::PendingJoin) -> bool {
    let now = system_timestamp().as_second() as u64;
    j.refused.is_none() && j.expires.is_none_or(|e| e > now)
}

/// Each chain this install holds a copy of or is joining (da-rnxp4), with the database it is in.
pub(super) fn account_held(db: &Db) -> Result<Vec<(String, String)>> {
    let mut held: Vec<(String, String)> = super::sync_grid::chains(db)?
        .into_iter()
        .map(|(name, _, c)| (c.id, name))
        .collect();
    for (name, path) in crate::config::known_dbs() {
        if !path.exists() {
            continue;
        }
        let join = Db::open_read_only(&path.to_string_lossy()).and_then(|d| d.sync_join_pending());
        let join = join.ok().flatten().filter(waits);
        held.extend(join.and_then(|j| j.chain).map(|c| (c, name)));
    }
    let name = db
        .path()
        .and_then(|p| p.file_stem())
        .map(|s| s.to_string_lossy().into_owned());
    held.extend(
        db.sync_join_pending()?
            .filter(waits)
            .and_then(|j| j.chain)
            .map(|c| (c, name.unwrap_or_default())),
    );
    Ok(held)
}

/// The chains record `r` lists that `held` (`account_held`) does not name (da-rnxp4): each with the
/// database to join it into, as a grant's (`free_name`), and its members' addresses, by the record's relay.
pub(super) fn account_joins(held: &[(String, String)], r: account::Record) -> Result<Vec<Value>> {
    let addrs: Vec<Value> = r.relay.iter().map(|url| json!({"Relay": url})).collect();
    r.chains
        .into_iter()
        .filter(|c| held.iter().all(|(h, _)| *h != c.chain))
        .map(|c| {
            let members: Vec<String> = c
                .members
                .iter()
                .map(|id| json!({"id": id, "addrs": addrs}).to_string())
                .collect();
            let db = super::sync_grant::free_name(&c.db, &c.chain)?;
            Ok(json!({"chain": c.chain, "db": db, "members": members}))
        })
        .collect()
}

/// The account record to publish (da-rnxp4), as a pkarr relay's body, hex:
/// the account's chains this install is in, reached by `relay` when not
/// n0's, and those the record the relay held (`held`, hex) lists besides;
/// None with no chain to list. It signs, so only with the PRF output. Beside
/// it, each of those chains' pages of devices (da_buol0ko5), by their pkarr
/// names, signed as the record is: this copy's devices and those of the
/// pages the relays held (`held_pages`, by chain) it has not heard of, so two
/// devices renewing at once drop neither (da_q2f4gdiq).
pub(super) fn record_body(
    db: &Db,
    a: &Account,
    relay: Option<String>,
    held: Option<&str>,
    held_pages: &BTreeMap<String, Vec<account::Device>>,
) -> Result<Option<(String, Pages)>> {
    let prf = a.prf.context(ASK_PASSKEY)?;
    let mut devices = Vec::new();
    let mut mine = account::Record {
        relay,
        chains: Vec::new(),
    };
    for (name, path, _) in super::sync_grid::chains(db)? {
        let other;
        let here = match db
            .path()
            .is_some_and(|p| p.canonicalize().ok() == Some(path.clone()))
        {
            true => db,
            false => {
                other = Db::open_read_only(&path.to_string_lossy())?;
                &other
            }
        };
        if let Some(listed) = here.sync_account_listed(&a.key, &name)? {
            let held = held_pages.get(&listed.chain).map_or(&[][..], Vec::as_slice);
            devices.push((listed.chain.clone(), here.sync_account_devices(held)?));
            mine.chains.push(listed);
        }
    }
    let opened = |body: &str| account::open(body, &a.public, &a.seal);
    let held = held.filter(|w| opened(w).is_some());
    let mut mine = account::union(mine, held.and_then(opened));
    if mine.chains.is_empty() {
        return Ok(None);
    }
    let now = system_timestamp().as_microsecond() as u64;
    let micros = account::stamp(now, held);
    let mut pages = Vec::new();
    for (chain, devices) in devices {
        let these = account::publish_pages(&prf, &a.seal, &chain, &devices, micros)
            .map_err(anyhow::Error::msg)?;
        let listed = mine.chains.iter_mut().find(|c| c.chain == chain);
        listed.expect("listed above").pages = these.len() as u8;
        pages.extend(these);
    }
    let sign = a.sign().context(ASK_PASSKEY)?;
    let body = account::publish(&mine, &sign, &a.seal, micros);
    Ok(Some((body.map_err(anyhow::Error::msg)?, pages)))
}

/// The devices the pages `given` holds, `{"chain", "vault", "pages": [hex]}`,
/// each page as a relay held it, in order (da_buol0ko5): opened with the PRF
/// output, and kept on this copy's pending join of that chain, with the
/// vault's store, for `sync status` to show until a member admits it. A page
/// that does not open ends the list there.
pub(super) fn keep_devices(db: &Db, a: &Account, given: &str) -> Result<Value> {
    let prf = a.prf.context(ASK_PASSKEY)?;
    let given: Value = serde_json::from_str(given).context("--devices takes JSON")?;
    let chain = given["chain"]
        .as_str()
        .context("--devices names no chain")?;
    let pages = given["pages"].as_array().into_iter().flatten();
    let mut devices = Vec::new();
    for (n, page) in pages.enumerate() {
        let opened = page
            .as_str()
            .and_then(|p| account::open_page(p, &prf, &a.seal, chain, u8::try_from(n).ok()?));
        let Some(these) = opened else { break };
        devices.extend(these);
    }
    if let Some(mut j) = db
        .sync_join_pending()?
        .filter(|j| j.chain.as_deref() == Some(chain))
    {
        j.devices = devices.clone();
        j.vault = given["vault"].as_str().map(String::from);
        db.sync_join_hold(&j)?;
    }
    Ok(serde_json::to_value(devices)?)
}

/// Pages as `--record` prints them: `[{"name", "body"}]`.
pub(super) fn pages_json(pages: &[(String, String)]) -> Value {
    pages
        .iter()
        .map(|(name, body)| json!({"name": name, "body": body}))
        .collect()
}

#[cfg(feature = "net")]
/// The devices each chain's pages on the relays list, for the chains the
/// record `held` (hex) names, read with the PRF output as a sign-in reads them:
/// what a renewal keeps of another device's (da_q2f4gdiq). A page no relay
/// holds, or that does not open, ends that chain's list there; one no relay
/// answered for is an error, so the renewal leaves the relays' copy standing
/// rather than sign a list short of what it could not read (vremya, #2663).
pub(super) fn held_devices(
    a: &Account,
    held: Option<&str>,
) -> Result<BTreeMap<String, Vec<account::Device>>> {
    let r = held.and_then(|h| account::open(h, &a.public, &a.seal));
    let (Some(prf), Some(r)) = (&a.prf, r) else {
        return Ok(BTreeMap::new());
    };
    let mut out = BTreeMap::new();
    for c in &r.chains {
        let mut devices = Vec::new();
        for n in 0..c.pages {
            let key = account::public(&account::page_key(prf, &c.chain, n));
            let body = relay_record(&key, 10)
                .with_context(|| format!("page {n} of the account's devices was not read"))?;
            let page = body.and_then(|(b, _)| account::open_page(&b, prf, &a.seal, &c.chain, n));
            let Some(page) = page else { break };
            devices.extend(page);
        }
        out.insert(c.chain.clone(), devices);
    }
    Ok(out)
}

#[cfg(feature = "net")]
/// The devices the account's pages list for the chain `c` (da_buol0ko5),
/// read from the pkarr relays and kept on the join in the database at
/// `path`, so `sync status` lists them before a member is online. Best
/// effort: a sign-in goes on without them.
pub(super) fn login_devices(path: &str, a: &Account, prf: &[u8; 32], c: &account::Listed) {
    let pages: Vec<Value> = (0..c.pages)
        .map(|n| {
            let key = account::public(&account::page_key(prf, &c.chain, n));
            relay_record(&key, 10).ok().flatten().map(|(b, _)| b).into()
        })
        .collect();
    let given = json!({"chain": c.chain, "vault": c.vault, "pages": pages}).to_string();
    let kept = Db::open(path)
        .map_err(Into::into)
        .and_then(|d| keep_devices(&d, a, &given));
    match kept {
        Ok(v) if v.as_array().is_some_and(|d| !d.is_empty()) => {
            println!(
                "your account lists {} devices in it",
                v.as_array().map_or(0, Vec::len)
            )
        }
        Ok(_) => {}
        Err(e) => eprintln!("⚠ the account's list of devices was not read: {e:#}"),
    }
}
