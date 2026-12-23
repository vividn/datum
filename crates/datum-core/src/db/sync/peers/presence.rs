//! When each member last reached the chain (da_hovcm9gb): a copy's word,
//! signed by its own endpoint key, that it is in a session now. Each side
//! puts its own in its handshake beside `known`, with the newest it holds of
//! every other live member; the other keeps them once the session has
//! synced, the newest a member, so a device that only reads is seen as
//! reaching the chain by copies that never meet it. Local, never an op.

use std::collections::BTreeMap;

use chrono::{DateTime, Duration, Utc};
use ed25519_dalek::{Signature, Signer, VerifyingKey};
use rusqlite::{Connection, OptionalExtension};
use serde_json::{json, Value};

use crate::db::sync::chain::Chain;
use crate::db::sync::{digest, endpoint, hex, unhex};
use crate::db::{Db, WriteBatch};
use crate::error::{DatumError, Result};
use crate::time::system_now;

const DOMAIN: &str = "datum presence v1";
const KEY: &str = "sync_presence";

/// What a word's signature is over: a domain tag, the chain, the signer and
/// the time, so no other signature of an endpoint's reads as one, nor a word
/// of another chain.
fn signed(chain: &str, by: &str, at: &str) -> [u8; 32] {
    digest(&json!({"domain": DOMAIN, "chain": chain, "by": by, "at": at}))
}

/// A live member's: not revoked, left or purged, so an expelled member's
/// word is neither kept nor passed on.
fn live(chain: &Chain, by: &str) -> bool {
    chain
        .member(by)
        .is_some_and(|m| m.revoked.is_none() && m.left.is_none() && m.purged.is_none())
}

/// `line`'s signer and time, if it is a word `by` signed for `chain`.
fn read(chain: &str, line: &str) -> Option<(String, DateTime<Utc>)> {
    let v: Value = serde_json::from_str(line).ok()?;
    let (by, at) = (v["presence"].as_str()?, v["at"].as_str()?);
    let key = VerifyingKey::from_bytes(&unhex::<32>(by)?).ok()?;
    let sig = Signature::from_bytes(&unhex::<64>(v["sig"].as_str()?)?);
    key.verify_strict(&signed(chain, by, at), &sig).ok()?;
    Some((by.to_owned(), DateTime::parse_from_rfc3339(at).ok()?.into()))
}

/// The words this copy holds, by their member.
fn held(conn: &Connection) -> Result<BTreeMap<String, String>> {
    let held: Option<String> = conn
        .query_row("SELECT value FROM _meta WHERE key = ?1", [KEY], |r| {
            r.get(0)
        })
        .optional()?;
    Ok(held
        .and_then(|h| serde_json::from_str(&h).ok())
        .unwrap_or_default())
}

impl Db {
    /// This copy's word that it reaches the chain now, then the newest held
    /// of each other live member: what a handshake passes on. None outside a
    /// chain.
    pub fn sync_presence(&self) -> Result<Vec<String>> {
        let chain = self.sync_chain()?;
        if !chain.exists() {
            return Ok(Vec::new());
        }
        let ep = endpoint(&self.conn)?;
        let at = system_now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let sig = ep.key.sign(&signed(&chain.id, &ep.id, &at));
        let mine = json!({"presence": ep.id, "at": at, "sig": hex(&sig.to_bytes())});
        let held = held(&self.conn)?;
        let others = held
            .into_iter()
            .filter(|(by, _)| *by != ep.id && live(&chain, by));
        Ok([mine.to_string()]
            .into_iter()
            .chain(others.map(|(_, l)| l))
            .collect())
    }

    /// Keep each word of `lines` that a live member other than this copy
    /// signed for this chain, where newer than the one held and not ahead of
    /// this clock by more than five minutes; the rest are dropped. `lines`
    /// is a JSON list of them.
    pub fn sync_keep_presence(&self, lines: &str) -> Result<()> {
        let lines: Vec<String> = serde_json::from_str(lines)
            .map_err(|e| DatumError::Other(format!("not a list of lines: {e}")))?;
        let ahead = system_now() + Duration::minutes(5);
        let mine = endpoint(&self.conn)?.id;
        self.compute_then_write(|view| {
            let chain = Chain::load(view.conn())?;
            let mut held = held(view.conn())?;
            let at = |line: &str| read(&chain.id, line).map(|(_, at)| at);
            for line in &lines {
                let Some((by, when)) = read(&chain.id, line) else {
                    continue;
                };
                let newer = held
                    .get(&by)
                    .and_then(|l| at(l))
                    .is_none_or(|was| when > was);
                if by != mine && live(&chain, &by) && newer && when <= ahead {
                    held.insert(by, line.clone());
                }
            }
            held.retain(|by, _| live(&chain, by));
            let mut keep = WriteBatch::on(view.seen());
            keep.push(
                "INSERT OR REPLACE INTO _meta (key, value) VALUES (?1, ?2)",
                vec![KEY.to_owned().into(), serde_json::to_string(&held)?.into()],
            );
            Ok::<_, DatumError>((keep, ()))
        })
    }

    /// Each live member's newest word held, by endpoint: when it said it
    /// reached the chain.
    pub fn sync_reached(&self) -> Result<BTreeMap<String, String>> {
        self.reached_in(&self.sync_chain()?)
    }

    /// [`Db::sync_reached`], by a chain already read. Each held word's
    /// signature is checked again as it is read, here and in a keep: one a
    /// member, microseconds each, and a word edited in `_meta` is never
    /// believed.
    pub(in crate::db::sync) fn reached_in(
        &self,
        chain: &Chain,
    ) -> Result<BTreeMap<String, String>> {
        let held = held(&self.conn)?;
        Ok(held
            .into_iter()
            .filter(|(by, _)| live(chain, by))
            .filter_map(|(_, l)| read(&chain.id, &l))
            .map(|(by, at)| (by, at.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)))
            .collect())
    }
}
