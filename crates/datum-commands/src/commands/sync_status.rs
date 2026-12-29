//! `datum sync status`: per member, how this copy stands with it, as a
//! table a person reads or `--show json`.

use anyhow::Result;
use datum_core::db::chain;
use datum_core::db::Db;
use serde_json::{json, Value};

use super::sync::*;
use crate::render::colors::{BOLD, GREY_FG};

/// `datum sync status`: per member, how this copy stands with it.
pub(super) fn status(db: &Db, json: bool, show_revoked: bool, no_grants: bool) -> Result<()> {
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
                        "to_send": p.to_send, "last_seen": p.last_seen, "last_synced": p.last_synced, "last_heard": p.last_heard, "reached": p.reached,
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
        below.push(format!("{ADMITTING}: its admission is here, dated ahead of this clock, and applies once this clock reaches it"));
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
