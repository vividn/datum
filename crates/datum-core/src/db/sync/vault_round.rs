//! The sync vault's side of a copy (docs/sync-vault.md §1.2-§1.3, da-l5xn9):
//! what a bundle's lines are believed to hold, the round of every bundle a
//! pull opened applied through [`Db::sync_apply`] as a session's is, and
//! `vault_seen`, the names this copy has opened and what each covers.
//!
//! **Covers.** A bundle covers the seqs of the ops it carries whose
//! signatures verify, and of the purge stubs (`applied` = 3) its believed
//! `purged` lines name once they applied; never what its own `covers` line
//! claims, which anyone writing to the folder could set to every seq
//! (ístina). So a `purged` word covers what the apply filled, which it does
//! only on a copy holding a wipe order, as a session's does, and the table
//! bounds it, however long a run it names (ístina, #2375).
//!
//! **Words.** A line that is no op (`purged`, `caught_up`, `remove`,
//! `dormant`) is believed only wrapped as [`Db::vault_sign_word`] wraps it,
//! signed by the bundle's writer over a domain tag and the chain's id, and
//! only while that writer is a live full member: a forged `purged` line
//! would otherwise fill a gap with nothing and lose the op for good. A
//! `purged` or `dormant` word naming the writer's own ops alone is the
//! writer speaking for itself, believed from any live member, a writer's
//! included, which relays nothing else (ístina, da-f7fib). Who a member is
//! is read after the round's ops applied, so a bundle carrying a copy's
//! admission and its words is believed in one pull.
//!
//! **Seen.** A bundle is seen for good only once every line in it was
//! judged, or refused for a reason that cannot change (ístina, #2375).
//! Otherwise it is kept with what its ops cover and marked `again`, with
//! what it waits on: a word whose writer is no live full member yet (its
//! admission waits on a gap or a clock, or lies past a pull's cut, vremya),
//! and a `purged` word naming a seq this copy holds no row for (no wipe
//! order yet, or a gap before it). Either reads otherwise only once the
//! chain has moved, or the copy holds more of the run's endpoint, so the
//! mark is the count of the chain's records applied, every kind, and of the
//! seqs held of each such endpoint, and a pull reads the bundle again only
//! once it differs (ístina, da-f7fib): no one outside the membership moves
//! either, so a word signed by any key costs one read, not one a pull. A
//! bad signature never waits.
//!
//! **`vault_seen`** is local, never synced, and gone with a purge, which
//! drops every table (`schema.sql`, the v84→v85 migration). Its covers are
//! kept as runs and read as runs ([`Held`]): the vault's vector and a push's
//! «does it hold these» never lay a history out seq by seq.

use std::collections::{BTreeMap, BTreeSet};

use ed25519_dalek::{Signature, Signer, VerifyingKey};
use rusqlite::params;
use serde_json::{json, Value};

use super::chain::{Chain, CHAIN_HID};
use super::{canonical_json, digest, endpoint, hex, is_word, unhex, ApplySummary, Op};
use crate::db::Db;
use crate::error::Result;

/// Per endpoint, the seqs a bundle holds.
pub type Covers = BTreeMap<String, BTreeSet<i64>>;

/// A bundle a pull opened: its name in the store, the endpoint its body
/// says wrote it, and its lines after the `covers` hint.
#[derive(Debug)]
pub struct Opened {
    pub name: String,
    /// The chain the bundle's folder is: its words are signed for it.
    pub chain: String,
    pub writer: String,
    pub lines: Vec<String>,
}

/// What applying a pull's bundles did, and each line not believed, named.
#[derive(Debug, Default)]
pub struct VaultApplied {
    pub summary: ApplySummary,
    pub dropped: Vec<String>,
}

impl VaultApplied {
    /// Add a later round's to these.
    pub fn add(&mut self, other: VaultApplied) {
        self.add_summary(other.summary);
        self.dropped.extend(other.dropped);
    }

    fn add_summary(&mut self, s: ApplySummary) {
        self.summary.applied += s.applied;
        self.summary.already_had += s.already_had;
        self.summary.held = s.held;
        self.summary.held_why = s.held_why;
        self.summary.conflicts += s.conflicts;
        self.summary.refused.extend(s.refused);
        self.summary.wiped |= s.wiped;
    }
}

/// What the names kept under a folder cover, per endpoint as sorted,
/// merged runs `[from, to]`: read from `vault_seen`'s runs, never seq by seq.
#[derive(Debug, Default)]
pub struct Held(BTreeMap<String, Vec<[i64; 2]>>);

/// A key of covers naming the seqs a filtered round's mark read past, not
/// ops the vault holds: `past:<endpoint>`. Only a push's own vector reads
/// them (da_ksqyy7de).
const PAST: &str = "past:";

impl Held {
    fn add(&mut self, v: &Value, past: bool) {
        for (e, runs) in v.as_object().into_iter().flatten() {
            let e = match e.strip_prefix(PAST) {
                Some(e) if past => e,
                Some(_) => continue,
                None => e,
            };
            let held = self.0.entry(e.to_string()).or_default();
            for run in runs.as_array().into_iter().flatten() {
                if let (Some(a), Some(b)) = (run[0].as_i64(), run[1].as_i64()) {
                    held.push([a, b]);
                }
            }
        }
    }

    fn merged(mut self) -> Held {
        for runs in self.0.values_mut() {
            runs.sort_unstable();
            let mut out: Vec<[i64; 2]> = Vec::with_capacity(runs.len());
            for r in runs.drain(..) {
                match out.last_mut() {
                    Some(l) if r[0] <= l[1].saturating_add(1) => l[1] = l[1].max(r[1]),
                    _ => out.push(r),
                }
            }
            *runs = out;
        }
        self
    }

    /// As a version vector: per endpoint, the highest seq from 1 with none
    /// missing. A gap, a deleted bundle's, ends it there.
    pub fn vector(&self) -> BTreeMap<String, i64> {
        (self.0.iter())
            .filter_map(|(e, runs)| Some((e.clone(), runs.first().filter(|r| r[0] <= 1)?[1])))
            .collect()
    }

    /// Whether every seq `covers` names is held.
    pub fn holds(&self, covers: &Covers) -> bool {
        covers.iter().all(|(e, seqs)| {
            let e = e.strip_prefix(PAST).unwrap_or(e);
            let runs = self.0.get(e).map(Vec::as_slice).unwrap_or_default();
            seqs.iter().all(|s| {
                let i = runs.partition_point(|r| r[1] < *s);
                runs.get(i).is_some_and(|r| r[0] <= *s)
            })
        })
    }
}

/// A bundle's lines, sorted: its ops to apply and what they cover, its
/// signed words waiting on the chain to be judged, and what was dropped.
#[derive(Default)]
struct Read {
    ops: Vec<String>,
    covers: Covers,
    words: Vec<(String, Value)>,
    dropped: Vec<String>,
    /// A line may read otherwise once the chain moves, or this copy holds
    /// more of one of these endpoints: it is read `again`.
    waits: Option<BTreeSet<String>>,
}

fn read(writer: &str, chain: &str, lines: &[String]) -> Read {
    let mut r = Read::default();
    for line in lines.iter().map(|l| l.trim()).filter(|l| !l.is_empty()) {
        if is_word(line) {
            r.dropped.push(format!("an unsigned line: {}", cut(line)));
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            r.dropped.push(format!("an unreadable line: {}", cut(line)));
            continue;
        };
        if v.get("word").is_some() {
            match signed_word(writer, chain, &v) {
                Ok(word) => r.words.push((word, v["word"].clone())),
                Err(why) => r.dropped.push(format!("{why}: {}", cut(line))),
            }
            continue;
        }
        // An op, or one entry's ops as an array: each verified alone.
        let ops = match &v {
            Value::Array(ops) => ops.iter().map(Value::to_string).collect(),
            _ => vec![line.to_string()],
        };
        for body in &ops {
            if let Ok(op) = Op::parse(body) {
                if super::check_signature(body, &op).is_ok() {
                    r.covers.entry(op.endpoint).or_default().insert(op.seq);
                }
            }
        }
        // The line goes to the apply as it came, every op of it: covers
        // never decide what applies, and `sync_apply` checks each signature
        // again, refusing a forged op an array carries.
        r.ops.push(line.to_string());
    }
    r
}

/// What a word's signature is over: a domain tag, the chain, the signer
/// and the word, so no other signature of an endpoint's reads as one, nor a
/// word of another chain.
fn signed(chain: &str, by: &str, word: &Value) -> [u8; 32] {
    digest(&json!({"domain": WORD_DOMAIN, "chain": chain, "by": by, "word": word}))
}

const WORD_DOMAIN: &str = "datum vault word v1";

/// A word `v` wraps, as the line the apply reads, if `writer` signed it
/// for `chain`.
fn signed_word(writer: &str, chain: &str, v: &Value) -> std::result::Result<String, &'static str> {
    let by = v["by"].as_str().ok_or("a word naming no signer")?;
    if by != writer {
        return Err("a word another endpoint than the bundle's writer signed");
    }
    if v["chain"] != chain {
        return Err("a word of another chain");
    }
    let key = unhex::<32>(by)
        .and_then(|b| VerifyingKey::from_bytes(&b).ok())
        .ok_or("a word whose signer is no key")?;
    let sig = v["sig"]
        .as_str()
        .and_then(unhex::<64>)
        .ok_or("a word with no signature")?;
    key.verify_strict(&signed(chain, by, &v["word"]), &Signature::from_bytes(&sig))
        .map_err(|_| "a word whose signature is bad")?;
    let word = canonical_json(&v["word"]);
    match is_word(&word) {
        true => Ok(word),
        false => Err("a signed line that is no word"),
    }
}

/// A line as a message names it: its first 80 characters.
fn cut(line: &str) -> String {
    match line.char_indices().nth(80) {
        Some((i, _)) => format!("{}…", &line[..i]),
        None => line.to_string(),
    }
}

/// Whether `word` is believed from `writer`: a live full member's, or a
/// live member's word whose every key is `purged` or `dormant` naming some
/// of its own ops and no other's, which a writer serves of itself as
/// `sync_ops_round` does (ístina, da-f7fib).
fn speaks(chain: &Chain, writer: &str, word: &Value) -> bool {
    let Some(m) = chain
        .member(writer)
        .filter(|m| m.revoked.is_none() && m.left.is_none() && m.purged.is_none())
    else {
        return false;
    };
    let own = |(key, v): (&String, &Value)| match key.as_str() {
        "purged" => v
            .as_object()
            .is_some_and(|runs| !runs.is_empty() && runs.keys().all(|e| e == writer)),
        "dormant" => v.as_array().is_some_and(|ops| {
            !ops.is_empty()
                && ops.iter().all(|op| {
                    let op = op.as_str().map(Op::parse);
                    op.is_some_and(|op| op.is_ok_and(|op| op.endpoint == writer))
                })
        }),
        _ => false,
    };
    let of_itself = word.as_object().is_some_and(|w| w.iter().all(own));
    of_itself || m.role().relays()
}

/// `read`'s words judged by `chain`: the lines of those believed, which
/// stay in `r.words` for [`filled`] to count once they applied.
fn believe(chain: &Chain, writer: &str, r: &mut Read) -> Vec<String> {
    let mut believed = Vec::new();
    for (line, word) in std::mem::take(&mut r.words) {
        if !speaks(chain, writer, &word) {
            r.waits.get_or_insert_default();
            r.dropped.push(format!(
                "a word {} signed, which is no live full member, and no word of its own ops alone: {}",
                &writer[..writer.len().min(10)],
                cut(&line)
            ));
            continue;
        }
        believed.push(line.clone());
        r.words.push((line, word));
    }
    believed
}

/// What `r`'s believed `purged` words cover as `conn` holds them now: the
/// purge stubs (`applied` = 3) in their runs, and the seqs of its floor no
/// row holds (da-ub1p8), which the apply fills only on a copy holding a
/// wipe order, as a session's does. A seq in a run with no
/// row at all may yet be filled: `r` is read `again` once this copy holds
/// more of that endpoint, or the chain moves.
fn filled(conn: &rusqlite::Connection, r: &mut Read) -> Result<()> {
    let mut stubs = conn.prepare_cached(
        "SELECT seq FROM ops WHERE endpoint = ?1 AND seq BETWEEN ?2 AND ?3 AND applied = 3",
    )?;
    let mut rows = conn
        .prepare_cached("SELECT COUNT(*) FROM ops WHERE endpoint = ?1 AND seq BETWEEN ?2 AND ?3")?;
    for (_, word) in &r.words {
        for (e, runs) in word["purged"].as_object().into_iter().flatten() {
            for run in runs.as_array().into_iter().flatten() {
                let (Some(a), Some(b)) = (run[0].as_i64(), run[1].as_i64()) else {
                    continue;
                };
                let floor = super::purge_floor::of(conn, e)?.map_or(0, |f| f.0);
                let floored = match floor >= a {
                    true => super::purge_floor::unheld(conn, e, [a, b.min(floor)], false)?,
                    false => Vec::new(),
                };
                let mut held: i64 = rows.query_row(params![e, a, b], |row| row.get(0))?;
                held += floored.iter().map(|[x, y]| y - x + 1).sum::<i64>();
                if held <= b.saturating_sub(a) {
                    r.waits.get_or_insert_default().insert(e.clone());
                }
                let seqs = stubs.query_map(params![e, a, b], |row| row.get::<_, i64>(0))?;
                let covers = r.covers.entry(e.clone()).or_default();
                for seq in seqs {
                    covers.insert(seq?);
                }
                covers.extend(floored.iter().flat_map(|[x, y]| *x..=*y));
            }
        }
    }
    Ok(())
}

/// What a bundle waiting on `endpoints` waits on, as `conn` holds it now:
/// how many of the chain's records applied, and of each endpoint how many
/// seqs this copy holds, rows of every kind and its floor's (da-ub1p8), which
/// grows as its head does.
/// The whole endpoint's, not the run's: a held op landing past a gap moves
/// it, and so does any other seq of the endpoint landing, which reads the
/// bundle once more and keeps the mark again.
fn mark(conn: &rusqlite::Connection, endpoints: &BTreeSet<String>) -> Result<Value> {
    let chain: i64 = conn
        .prepare_cached("SELECT COUNT(*) FROM ops WHERE hid = ?1 AND applied = 1")?
        .query_row(params![CHAIN_HID], |r| r.get(0))?;
    let mut held = conn.prepare_cached(
        "WITH f(seq) AS (SELECT COALESCE((SELECT seq FROM purge_floors WHERE endpoint = ?1), 0))
         SELECT f.seq + (SELECT COUNT(*) FROM ops WHERE endpoint = ?1 AND seq > f.seq) FROM f",
    )?;
    let mut of = serde_json::Map::new();
    for e in endpoints {
        let n: i64 = held.query_row(params![e], |r| r.get(0))?;
        of.insert(e.clone(), n.into());
    }
    Ok(json!({"chain": chain, "held": of}))
}

/// Covers as `{endpoint: [[from, to], …]}`, its seqs in runs.
fn runs(covers: &Covers) -> Value {
    let mut out = serde_json::Map::new();
    for (e, seqs) in covers {
        let mut runs: Vec<[i64; 2]> = Vec::new();
        for &s in seqs {
            match runs.last_mut() {
                Some(r) if r[1] == s - 1 => r[1] = s,
                _ => runs.push([s, s]),
            }
        }
        out.insert(e.clone(), json!(runs));
    }
    Value::Object(out)
}

fn from_runs(v: &Value) -> Covers {
    let mut covers = Covers::new();
    for (e, runs) in v.as_object().into_iter().flatten() {
        let seqs = covers.entry(e.clone()).or_default();
        for run in runs.as_array().into_iter().flatten() {
            if let (Some(a), Some(b)) = (run[0].as_i64(), run[1].as_i64()) {
                seqs.extend(a..=b);
            }
        }
    }
    covers
}

impl Db {
    /// `word`, a line that is no op, wrapped and signed by this copy's
    /// endpoint, as a bundle carries it: `{"by", "chain", "sig", "word"}`,
    /// the signature over the SHA-256 of the canonical JSON of `{"domain":
    /// "datum vault word v1", "chain", "by", "word"}`.
    pub fn vault_sign_word(&self, word: &str) -> Result<String> {
        let ep = endpoint(&self.conn)?;
        let chain = Chain::load(&self.conn)?.id;
        let word: Value = serde_json::from_str(word)?;
        let sig = ep.key.sign(&signed(&chain, &ep.id, &word));
        let line = json!({"by": ep.id, "chain": chain, "sig": hex(&sig.to_bytes()), "word": word});
        Ok(canonical_json(&line))
    }

    /// What a push sends the vault holding `since`, as a bundle carries it:
    /// what [`Db::sync_ops_round`] sends a peer, at most `limit` ops, each
    /// line that is no op signed by [`Db::vault_sign_word`]. With no peer, so
    /// unfiltered, the audience `all`; and without the overlap, the one op a
    /// session repeats to catch a copy sharing this key, which a bundle would
    /// only carry twice. A copy that relays nothing (a writer) sends its own
    /// ops alone, as `sync_ops_round` serves them.
    pub fn vault_ops(&self, since: &BTreeMap<String, i64>, limit: usize) -> Result<Vec<String>> {
        let lines = self.sync_ops_round(since, &Default::default(), false, None, 0, Some(limit))?;
        lines
            .into_iter()
            .map(|l| match is_word(&l) {
                true => self.vault_sign_word(&l),
                false => Ok(l),
            })
            .collect()
    }

    /// [`Db::vault_ops`] for `audience` (docs/sync-vault.md §2.1, da-vj9iq):
    /// `all`'s, or a filtered holder's, the lines a session sends that
    /// holder, `ops_since` with its filter, each word signed. A copy that
    /// relays nothing sends its own alone, as it serves them.
    pub fn vault_ops_to(
        &self,
        audience: &str,
        since: &BTreeMap<String, i64>,
        limit: usize,
    ) -> Result<Vec<String>> {
        if audience == super::chain::ALL {
            return self.vault_ops(since, limit);
        }
        self.sync_sign_baselines(since, None)?;
        let mine = endpoint(&self.conn)?;
        let only = super::own_alone(&self.conn, &mine)?.then_some(mine.id.as_str());
        let lines = self.read(|view| {
            let chain = Chain::load(view.conn())?;
            let filter = chain.vault_filter(audience).cloned().ok_or_else(|| {
                crate::error::DatumError::Other(format!(
                    "no filtered holder's audience: {audience}"
                ))
            })?;
            Ok::<_, crate::error::DatumError>(
                super::filtered_lines(view.conn(), since, &filter, &chain, only)?.0,
            )
        })?;
        lines
            .into_iter()
            .map(|l| match is_word(&l) {
                true => self.vault_sign_word(&l),
                false => Ok(l),
            })
            .collect()
    }

    /// Apply the bundles a pull opened as ONE round through
    /// [`Db::sync_apply`]: every op line, records first and in HLC order,
    /// an op past a gap waiting until the bundle that fills it is pulled;
    /// then the words believed, as the chain stands after. Each bundle is
    /// kept in `vault_seen` with what it covers once its round applied, to
    /// be read `again` while a word of it waits on its writer's membership.
    pub fn vault_apply(&self, opened: &[Opened]) -> Result<VaultApplied> {
        let mut read: Vec<Read> = opened
            .iter()
            .map(|b| read(&b.writer, &b.chain, &b.lines))
            .collect();
        let ops: Vec<&str> = read
            .iter()
            .flat_map(|r| &r.ops)
            .map(String::as_str)
            .collect();
        let mut out = VaultApplied::default();
        if !ops.is_empty() {
            out.summary = self.sync_apply(&ops.join("\n"))?;
        }
        let chain = Chain::load(&self.conn)?;
        let mut words = Vec::new();
        for (b, r) in opened.iter().zip(&mut read) {
            words.extend(believe(&chain, &b.writer, r));
        }
        if !words.is_empty() {
            out.add_summary(self.sync_apply(&words.join("\n"))?);
        }
        for (b, mut r) in opened.iter().zip(read) {
            filled(&self.conn, &mut r)?;
            self.keep(&b.name, &r.covers, r.waits.as_ref())?;
            out.dropped
                .extend(r.dropped.into_iter().map(|d| format!("{}: {d}", b.name)));
        }
        Ok(out)
    }

    /// What `lines`, a bundle `writer` made, covers as the chain stands:
    /// a push's own bundle, kept by [`Db::vault_keep`] as it is put.
    pub fn vault_covers(&self, writer: &str, lines: &[String]) -> Result<Covers> {
        let chain = Chain::load(&self.conn)?;
        let mut r = read(writer, &chain.id, lines);
        believe(&chain, writer, &mut r);
        filled(&self.conn, &mut r)?;
        // A filtered round's mark covers what the round read past, the ops
        // its filter left out too, so the next push starts after them
        // (da_ksqyy7de).
        for (_, word) in &r.words {
            for (e, to) in word["caught_up"].as_object().into_iter().flatten() {
                let from = word["since"][e].as_i64().unwrap_or(0);
                let covers = r.covers.entry(format!("{PAST}{e}")).or_default();
                covers.extend(from + 1..=to.as_i64().unwrap_or(0));
            }
        }
        Ok(r.covers)
    }

    /// Keep `name` as opened, covering `covers`: nothing, for a bundle
    /// refused unread.
    pub fn vault_keep(&self, name: &str, covers: &Covers) -> Result<()> {
        self.keep(name, covers, None)
    }

    /// Keep `name`, read `again` once [`mark`] for `waits` moves.
    fn keep(&self, name: &str, covers: &Covers, waits: Option<&BTreeSet<String>>) -> Result<()> {
        let waits = waits.map(|w| mark(&self.conn, w)).transpose()?;
        self.conn.execute(
            "INSERT OR REPLACE INTO vault_seen (name, covers, waits) VALUES (?1, ?2, ?3)",
            params![name, runs(covers).to_string(), waits.map(|w| w.to_string())],
        )?;
        Ok(())
    }

    /// Keep `name` covering nothing, to be read `again` once this copy holds
    /// the key of `epoch`: sealed to a key not here yet (da-vj9iq), where a
    /// bundle that does not open is kept for good. Its record may come only
    /// in `keys/`, its ops past a gap this very bundle fills, so it waits on
    /// the key, not on the chain.
    pub fn vault_wait(&self, name: &str, epoch: &str) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO vault_seen (name, covers, waits) VALUES (?1, '{}', ?2)",
            params![name, json!({ "key": epoch }).to_string()],
        )?;
        Ok(())
    }

    /// Keep `name` covering nothing, to be read again by another build: its
    /// header's `v` is one this datum does not read (da-mc16v), a newer
    /// datum's, so it waits for an upgrade, and is never refused for good.
    pub fn vault_wait_build(&self, name: &str) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO vault_seen (name, covers, waits) VALUES (?1, '{}', ?2)",
            params![
                name,
                json!({ "build": crate::migrations::said_build() }).to_string()
            ],
        )?;
        Ok(())
    }

    /// Keep `name` covering nothing, its writer below this copy's sync floor
    /// (da_t3jtoxki): read again, its entries applied, once a bundle of
    /// `writer`'s says it runs past the floor ([`Db::vault_lift`]).
    pub fn vault_wait_writer(&self, name: &str, writer: &str) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO vault_seen (name, covers, waits) VALUES (?1, '{}', ?2)",
            params![name, json!({ "below": writer }).to_string()],
        )?;
        Ok(())
    }

    /// `writer` runs past this copy's sync floor now: the bundles of its kept
    /// below it are read again, as a session takes every op of a copy updated.
    pub fn vault_lift(&self, writer: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE vault_seen SET waits = json_object('lifted', ?1)
             WHERE json_extract(waits, '$.below') = ?1",
            params![writer],
        )?;
        Ok(())
    }

    /// The names kept below the floor whose writer has since passed it.
    pub fn vault_lifted(&self) -> Result<BTreeSet<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT name FROM vault_seen WHERE json_extract(waits, '$.lifted') IS NOT NULL",
        )?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Whether a name is kept for another build to read, and the writers
    /// whose names are kept for them to pass this copy's sync floor: what a
    /// pull that read neither still waits on.
    pub fn vault_kept_for_builds(&self) -> Result<(bool, BTreeSet<String>)> {
        let build: bool = self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM vault_seen WHERE json_extract(waits, '$.build') IS NOT NULL)",
            [],
            |r| r.get(0),
        )?;
        let mut stmt = self.conn.prepare(
            "SELECT DISTINCT json_extract(waits, '$.below') FROM vault_seen
             WHERE json_extract(waits, '$.below') IS NOT NULL",
        )?;
        let below = stmt.query_map([], |r| r.get::<_, String>(0))?;
        Ok((build, below.collect::<rusqlite::Result<_>>()?))
    }

    /// The names a pull reads again, holding the keys of the epochs `keys`:
    /// each waits on what has moved since it was kept, on a key now here, on
    /// a build other than the one that kept it, or on a writer now past this
    /// copy's sync floor.
    pub fn vault_again(&self, keys: &BTreeSet<String>) -> Result<BTreeSet<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT name, waits FROM vault_seen WHERE waits IS NOT NULL")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        let mut again = BTreeSet::new();
        for row in rows {
            let (name, waits) = row?;
            let kept: Value = serde_json::from_str(&waits)?;
            if let Some(build) = kept["build"].as_str() {
                if build != crate::migrations::said_build() {
                    again.insert(name);
                }
                continue;
            }
            if kept["below"].is_string() || kept["lifted"].is_string() {
                if kept["lifted"].is_string() {
                    again.insert(name);
                }
                continue;
            }
            if let Some(epoch) = kept["key"].as_str() {
                if keys.contains(epoch) {
                    again.insert(name);
                }
                continue;
            }
            let on = kept["held"].as_object().into_iter().flatten();
            if kept != mark(&self.conn, &on.map(|(e, _)| e.clone()).collect())? {
                again.insert(name);
            }
        }
        Ok(again)
    }

    /// Every name kept, opened or put.
    pub fn vault_names(&self) -> Result<BTreeSet<String>> {
        let mut stmt = self.conn.prepare("SELECT name FROM vault_seen")?;
        let names = stmt.query_map([], |r| r.get::<_, String>(0))?;
        Ok(names.collect::<rusqlite::Result<_>>()?)
    }

    /// What the names kept under `folder` (a prefix: `""` for all) cover,
    /// with what a push's filtered rounds read past: a push's vector.
    pub fn vault_held(&self, folder: &str) -> Result<Held> {
        self.held(folder, true)
    }

    fn held(&self, folder: &str, past: bool) -> Result<Held> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT covers FROM vault_seen WHERE substr(name, 1, length(?1)) = ?1",
        )?;
        let mut held = Held::default();
        for covers in stmt.query_map([folder], |r| r.get::<_, String>(0))? {
            held.add(&serde_json::from_str(&covers?)?, past);
        }
        Ok(held.merged())
    }

    /// Every name opened, and what each covers.
    pub fn vault_seen(&self) -> Result<BTreeMap<String, Covers>> {
        let mut stmt = self.conn.prepare("SELECT name, covers FROM vault_seen")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        let mut seen = BTreeMap::new();
        for row in rows {
            let (name, covers) = row?;
            seen.insert(name, from_runs(&serde_json::from_str(&covers)?));
        }
        Ok(seen)
    }

    /// Forget `names`, gone from the listing: their covers no longer count.
    pub fn vault_forget(&self, names: &[String]) -> Result<()> {
        let mut stmt = self
            .conn
            .prepare("DELETE FROM vault_seen WHERE name = ?1")?;
        for n in names {
            stmt.execute([n])?;
        }
        Ok(())
    }

    /// What the vault holds as a version vector: per endpoint, the highest
    /// seq from 1 with none missing in the covers of every name kept. A
    /// gap, a deleted bundle's, ends it there, so a push sends from it.
    pub fn vault_vector(&self) -> Result<BTreeMap<String, i64>> {
        Ok(self.held("", false)?.vector())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_keep_as_runs_and_read_back() {
        let covers: Covers = [("e".to_string(), BTreeSet::from([1, 2, 3, 5, 7, 8]))].into();
        assert_eq!(runs(&covers), json!({"e": [[1, 3], [5, 5], [7, 8]]}));
        assert_eq!(from_runs(&runs(&covers)), covers);
    }

    /// ístina: a word's signature binds the chain, so a word signed for one
    /// chain reads as no word of another's.
    #[test]
    fn a_word_is_signed_for_its_chain_alone() {
        let db = Db::open_in_memory().unwrap();
        let genesis = json!({"type": "genesis", "chain": "c1", "admins": [], "label": "a"});
        db.sync_chain_write(genesis, true).unwrap();
        let me = db.sync_endpoint_id().unwrap();
        let line = db.vault_sign_word(r#"{"purged": {}}"#).unwrap();
        let v: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(
            signed_word(&me, "c1", &v),
            Ok(r#"{"purged":{}}"#.to_string())
        );
        assert_eq!(signed_word(&me, "c2", &v), Err("a word of another chain"));
        let mut moved = v.clone();
        moved["chain"] = "c2".into();
        assert_eq!(
            signed_word(&me, "c2", &moved),
            Err("a word whose signature is bad")
        );
    }

    #[test]
    fn held_runs_merge_and_answer_whether_they_hold_a_bundles_seqs() {
        let db = Db::open_in_memory().unwrap();
        let c = |e: &str, s: &[i64]| Covers::from([(e.to_string(), s.iter().copied().collect())]);
        db.vault_keep("f/a", &c("e", &[1, 2, 3, 7])).unwrap();
        db.vault_keep("f/b", &c("e", &[4, 5])).unwrap();
        db.vault_keep("g/c", &c("e", &[6])).unwrap();
        let f = db.vault_held("f/").unwrap();
        assert_eq!(f.vector(), BTreeMap::from([("e".into(), 5)]));
        assert!(f.holds(&c("e", &[1, 5, 7])));
        assert!(!f.holds(&c("e", &[6])), "under another folder");
        assert!(!f.holds(&c("x", &[1])));
        assert_eq!(db.vault_held("").unwrap().vector()["e"], 7);
    }

    /// What a filtered round read past moves a push's vector, never what
    /// the vault is said to hold (da_ksqyy7de).
    #[test]
    fn what_a_round_read_past_is_the_pushs_alone() {
        let db = Db::open_in_memory().unwrap();
        let c = |e: &str, s: &[i64]| Covers::from([(e.to_string(), s.iter().copied().collect())]);
        db.vault_keep("f/a", &c("e", &[1])).unwrap();
        db.vault_keep("f/b", &c("past:e", &[2, 3])).unwrap();
        let f = db.vault_held("f/").unwrap();
        assert_eq!(f.vector()["e"], 3);
        assert!(f.holds(&c("past:e", &[3])) && !f.holds(&c("past:e", &[4])));
        assert_eq!(db.vault_vector().unwrap()["e"], 1);
    }

    #[test]
    fn the_vector_stops_at_the_first_seq_no_name_covers() {
        let db = Db::open_in_memory().unwrap();
        let c = |e: &str, s: &[i64]| Covers::from([(e.to_string(), s.iter().copied().collect())]);
        db.vault_keep("a", &c("e", &[1, 2])).unwrap();
        db.vault_keep("b", &c("e", &[4, 5])).unwrap();
        db.vault_keep("c", &c("f", &[2])).unwrap();
        assert_eq!(
            db.vault_vector().unwrap(),
            BTreeMap::from([("e".into(), 2)])
        );
        db.vault_keep("d", &c("e", &[3])).unwrap();
        assert_eq!(
            db.vault_vector().unwrap(),
            BTreeMap::from([("e".into(), 5)])
        );
        db.vault_forget(&["a".into()]).unwrap();
        assert_eq!(db.vault_vector().unwrap(), BTreeMap::new());
    }
}
