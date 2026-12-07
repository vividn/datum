//! The seqs a copy holds only provisionally, and a round's request naming
//! them (da-x5k3x): a stub a sender's `purged` word filled waits on the
//! signed op at its seq, which a peer holding it sends whatever the vector
//! says.

use std::collections::BTreeMap;

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;

use super::chain::{Chain, CHAIN_HID};
use super::{endpoint, taken, vector_where, Op, PURGED};
use crate::db::Db;
use crate::error::{DatumError, Result};

/// Per endpoint, runs of seqs `[from, to]`.
pub type Runs = BTreeMap<String, Vec<[i64; 2]>>;

/// The most runs one round's request may name (da-f3ee1). An honest copy's
/// stubs stop at the highest seq it holds of their endpoint and at a held op
/// no wipe takes (da-u98ad), so its runs come from wipes and the chain
/// records between their stubs: tens, or hundreds on a long-lived chain. A
/// copy holding more asks for its first runs this many at a time
/// ([`Db::sync_provisional`]), and a sender refuses a request over it whole.
pub const MOST_ASKED: usize = 4096;

/// Per endpoint, the highest seq of it a held op's `deps` name, of the ops
/// a chain restore's signer wrote after its order and the chain allows: how
/// far past the ops held a purge word may fill (da-vvwzl). Those ops name
/// every op the restoring copy held, its order's scrubbed ones among them;
/// any other op, a non-member's above all, names nothing here.
pub(super) fn named(conn: &Connection, chain: &Chain) -> Result<BTreeMap<String, i64>> {
    let restored = |e: &str, hlc: &str| {
        let by = |w: &&super::chain::Wipe| w.restore && w.by == e && w.hlc.as_str() < hlc;
        chain.wipes.iter().any(|w| by(&w))
    };
    let mut most = BTreeMap::new();
    for op in super::waiting_ops(conn)? {
        if restored(&op.endpoint, &op.hlc) && chain.allows(&op.endpoint, &op.hlc, op.seq).is_ok() {
            for (e, n) in op.deps {
                let m = most.entry(e).or_insert(0);
                *m = n.max(*m);
            }
        }
    }
    Ok(most)
}

/// Runs sorted and merged, a reversed one dropped: each seq once.
fn merged(mut all: Vec<[i64; 2]>) -> Vec<[i64; 2]> {
    all.sort_unstable();
    let mut spans: Vec<[i64; 2]> = Vec::new();
    for [a, b] in all.into_iter().filter(|[a, b]| a <= b) {
        match spans.last_mut() {
            Some(s) if a <= s[1].saturating_add(1) => s[1] = s[1].max(b),
            _ => spans.push([a, b]),
        }
    }
    spans
}

/// A peer's asked runs, merged per endpoint, or the request refused whole
/// where it names more than [`MOST_ASKED`].
pub(super) fn asked(runs: &Runs) -> Result<BTreeMap<&str, Vec<[i64; 2]>>> {
    let n: usize = runs.values().map(Vec::len).sum();
    if n > MOST_ASKED {
        return Err(DatumError::Other(format!(
            "refused: the peer asked for {n} runs of seqs it holds only provisionally, \
             more than the {MOST_ASKED} one round serves"
        )));
    }
    Ok(runs
        .iter()
        .map(|(e, r)| (e.as_str(), merged(r.clone())))
        .collect())
}

/// Whether `seq` is in one of `runs`, sorted and merged: a binary search.
pub(super) fn holds(runs: &[[i64; 2]], seq: i64) -> bool {
    let i = runs.partition_point(|r| r[1] < seq);
    runs.get(i).is_some_and(|r| r[0] <= seq)
}

/// The seqs a round reads of one endpoint: from `from` on, and the runs a
/// peer `asked` for, merged so that no seq is read twice.
pub(super) fn spans(asked: Option<&Vec<[i64; 2]>>, from: i64) -> Vec<[i64; 2]> {
    let mut all: Vec<[i64; 2]> = asked.into_iter().flatten().copied().collect();
    all.push([from, i64::MAX]);
    merged(all)
}

impl Db {
    /// The seqs this copy holds only provisionally, per endpoint as runs
    /// `[from, to]`: stubs a sender's `purged` word filled (`take_purged`),
    /// each waiting on the signed op at its seq. A round's request names them
    /// beside the vector, and a sender holding such an op sends it
    /// ([`Db::sync_ops_round`], da-x5k3x). Read by `ops_hlc`: a stub's HLC
    /// is empty. [`MOST_ASKED`] runs at most, taken round-robin across the
    /// endpoints, each one's lowest first (da-h0tit): a stub whose op was
    /// truly purged never fills, so an endpoint holding that many such runs
    /// starves only its own later ones, never another endpoint's.
    pub fn sync_provisional(&self) -> Result<Runs> {
        let mut runs = Runs::new();
        let mut stmt = self.conn.prepare_cached(
            "WITH stubs AS (
               -- gaps and islands: consecutive seqs share seq - row number, a run's id
               SELECT endpoint, seq, seq - ROW_NUMBER() OVER (PARTITION BY endpoint ORDER BY seq) AS run
               FROM ops WHERE hlc = '' AND applied = 3 AND body = ''),
             runs AS (
               SELECT endpoint, MIN(seq) AS lo, MAX(seq) AS hi FROM stubs GROUP BY endpoint, run)
             SELECT endpoint, lo, hi FROM runs
             ORDER BY ROW_NUMBER() OVER (PARTITION BY endpoint ORDER BY lo), endpoint
             LIMIT ?1",
        )?;
        let mut rows = stmt.query([MOST_ASKED as i64])?;
        while let Some(r) = rows.next()? {
            let e: String = r.get(0)?;
            runs.entry(e).or_default().push([r.get(1)?, r.get(2)?]);
        }
        Ok(runs)
    }
}

/// Fill this copy's gaps with the seqs a sender says a purge order took
/// (da-qzrj9) — only while it holds an order, and per endpoint only on from
/// what it holds, so a seq it lacks is never skipped: `settle` applies a
/// member's ops in seq order, so its vector is a gapless head. A filtered
/// reader's is not — it holds what its filter keeps — but it is served no
/// such line ([`filtered_lines`](super::filtered_lines)) and waits on no gap.
///
/// A sender's word may delay an op, never decide it (da-u98ad): each stub
/// filled here is provisional, its HLC empty, and the signed op arriving at
/// its seq takes its place ([`apply_in`](super::apply_in)). Only a gap before
/// an op held waits, so a fill stops at the endpoint's highest seq held or the
/// highest a chain restore's held ops name ([`named`]), scrubbed ops a joiner
/// holds none of (da-vvwzl), the latter
/// [`MOST_SKIPPED`](super::ops_io::MOST_SKIPPED) in all, or sooner at a held
/// entry op no order takes.
pub(super) fn take_purged(conn: &Connection, words: &[Value]) -> Result<()> {
    let ordered = conn
        .prepare_cached(
            "SELECT 1 FROM ops WHERE hid = ?1 AND json_extract(body, '$.effect.type') = 'wipe'",
        )?
        .exists(params![CHAIN_HID])?;
    if !ordered {
        return Ok(());
    }
    // The order may be in this very batch, waiting on the gap it explains.
    let (chain, mine) = (Chain::load_with_waiting(conn)?, endpoint(conn)?.id);
    let vector = vector_where(conn, None)?;
    let mut held = conn.prepare_cached("SELECT body FROM ops WHERE endpoint = ?1 AND seq = ?2")?;
    let mut top = conn.prepare_cached("SELECT MAX(seq) FROM ops WHERE endpoint = ?1")?;
    let (named, mut budget) = (named(conn, &chain)?, super::ops_io::MOST_SKIPPED);
    for runs in words.iter().filter_map(|w| w["purged"].as_object()) {
        for (e, runs) in runs {
            let took = |n: i64| {
                runs.as_array().into_iter().flatten().any(|r| {
                    r[0].as_i64().is_some_and(|a| a <= n) && r[1].as_i64().is_some_and(|b| n <= b)
                })
            };
            let top = top.query_row(params![e], |r| r.get::<_, Option<i64>>(0))?;
            let (from, top) = (vector.get(e).copied().unwrap_or(0), top.unwrap_or(0) - 1);
            let past = named
                .get(e)
                .map_or(0, |n| *n.min(&(from.max(top) + budget)));
            budget -= (past - from.max(top)).max(0);
            for n in from + 1..=top.max(past) {
                match held
                    .query_row(params![e, n], |r| r.get::<_, String>(0))
                    .optional()?
                {
                    // An entry op no order takes was made after them, as
                    // was every seq past it; a chain record says nothing.
                    Some(body) => {
                        let op = Op::parse(&body)?;
                        if !op.is_chain() && !taken(&chain, &op, &mine) {
                            break;
                        }
                    }
                    None if took(n) => {
                        conn.execute(
                            "INSERT INTO ops (endpoint, seq, hlc, hid, slug, kind, applied, body)
                             VALUES (?1, ?2, '', ?3, '', 'purged', 3, '')",
                            params![e, n, PURGED],
                        )?;
                    }
                    None => break,
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{holds, merged, spans, Runs, MOST_ASKED};
    use crate::db::Db;
    use crate::entry::{Entry, Verb};
    use std::time::{Duration, Instant};

    /// A peer's runs may overlap, touch, reverse or fall past `from`: each
    /// seq is read once, and a reversed run not at all.
    #[test]
    fn spans_merge_what_a_peer_asked_with_what_it_lacks() {
        assert_eq!(spans(None, 5), [[5, i64::MAX]]);
        let asked = vec![[1, 2], [3, 4], [2, 3], [9, 7], [8, 9]];
        assert_eq!(spans(Some(&asked), 6), [[1, 4], [6, i64::MAX]]);
    }

    /// `n` runs of one seq each, of an endpoint no copy holds.
    fn padding(n: usize) -> Vec<[i64; 2]> {
        (0..n as i64).map(|i| [2 * i, 2 * i]).collect()
    }

    /// A request naming the most runs a round serves is served, the op at a
    /// seq it asks for sent though the vector is past it; one run more is
    /// refused whole, saying so, and nothing is sent (da-f3ee1).
    #[test]
    fn a_request_at_the_cap_is_served_and_one_over_it_refused() {
        let db = Db::open_in_memory().unwrap();
        db.insert_entry(&Entry::new(
            "coffee",
            Verb::Point,
            None,
            None,
            None,
            None,
            "t",
        ))
        .unwrap();
        let mine = db.sync_endpoint_id().unwrap();
        let since = db.sync_vector().unwrap();
        assert_eq!(since.get(&mine), Some(&1));
        let ask = |pad: usize| -> Runs {
            [(mine.clone(), vec![[1, 1]]), ("x".into(), padding(pad))].into()
        };
        let round = |asked: &Runs| db.sync_ops_round(&since, asked, false, None, None);
        let served = round(&ask(MOST_ASKED - 1)).unwrap();
        assert_eq!(served.len(), 1, "the asked op is sent: {served:?}");
        assert!(served[0].contains("coffee"), "{served:?}");
        let refused = round(&ask(MOST_ASKED)).unwrap_err().to_string();
        assert!(
            refused.contains(&format!("{} runs", MOST_ASKED + 1))
                && refused.contains(&format!("more than the {MOST_ASKED}")),
            "{refused}"
        );
    }

    /// A copy holding more stubs than a request may name asks for its
    /// lowest runs alone, so an honest request is never refused.
    #[test]
    fn a_copy_asks_for_its_first_runs_alone() {
        let db = Db::open_in_memory().unwrap();
        let mut stmt = db
            .conn
            .prepare(
                "INSERT INTO ops (endpoint, seq, hlc, hid, slug, kind, applied, body)
                 VALUES ('x', ?1, '', '', '', 'purged', 3, '')",
            )
            .unwrap();
        for [seq, _] in padding(MOST_ASKED + 5) {
            stmt.execute([seq]).unwrap();
        }
        let runs = db.sync_provisional().unwrap();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs["x"], padding(MOST_ASKED));
    }

    /// A stub whose op was truly purged never fills: an endpoint holding
    /// more such runs than a request may name leaves another endpoint still
    /// asked about, its runs and the first's shared round-robin (da-h0tit).
    #[test]
    fn one_endpoints_stubs_starve_no_other_endpoint() {
        let db = Db::open_in_memory().unwrap();
        let mut stmt = db
            .conn
            .prepare(
                "INSERT INTO ops (endpoint, seq, hlc, hid, slug, kind, applied, body)
                 VALUES (?1, ?2, '', '', '', 'purged', 3, '')",
            )
            .unwrap();
        for [seq, _] in padding(MOST_ASKED + 5) {
            stmt.execute(rusqlite::params!["x", seq]).unwrap();
        }
        for seq in [3, 4, 5] {
            stmt.execute(rusqlite::params!["y", seq]).unwrap();
        }
        let runs = db.sync_provisional().unwrap();
        assert_eq!(runs["y"], [[3, 5]]);
        assert_eq!(runs["x"], padding(MOST_ASKED - 1));
    }

    /// An asked seq is found by a binary search: a million lookups over
    /// the most runs a request may name take a fraction of a second, where
    /// a scan of every run for every row took billions of steps.
    #[test]
    fn an_asked_seq_is_found_without_scanning_every_run() {
        let runs = merged(padding(MOST_ASKED));
        assert_eq!(runs.len(), MOST_ASKED);
        let top = 2 * MOST_ASKED as i64 + 2;
        for seq in -1..=top {
            let scan = runs.iter().any(|[a, b]| (*a..=*b).contains(&seq));
            assert_eq!(holds(&runs, seq), scan, "seq {seq}");
        }
        let start = Instant::now();
        let found = (0..1_000_000i64).filter(|i| holds(&runs, i % top)).count();
        assert!(found > 0);
        let took = start.elapsed();
        assert!(took < Duration::from_secs(2), "took {took:?}");
    }
}
