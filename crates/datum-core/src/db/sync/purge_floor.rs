//! A purge order's taken seqs held as one PURGE FLOOR per endpoint
//! (da-ub1p8), not one stub row per seq: every seq of an endpoint up to its
//! purge floor that this copy holds no row of was taken by an order. A row
//! at a seq, a chain record or a signed op that came later, is what it is;
//! the purge floor speaks only for the seqs no row holds. No kin of the sync
//! floors (`migrations::SYNC_FLOORS`), the schemas a session is gated on.
//!
//! Above `settled` a purge floor is provisional, as a stub a sender's
//! `purged` word filled is (da-u98ad): a round's request names those seqs,
//! and the signed op at one, arriving, is stored and applied, or scrubbed
//! where an order takes it. A newcomer's is all provisional. Stub rows, a
//! member's own that its wipe scrubbed and those an older build filled from
//! a sender's word alike, fold into it once every live member's vector is
//! past them ([`collapse`]): the settled ones into the settled part, the
//! provisional ones into the part still asked for.

use std::collections::BTreeMap;

use rusqlite::{params, Connection, OptionalExtension};

use super::chain::Chain;
use crate::error::Result;

/// Per endpoint, its floor and how far of it is settled.
pub(super) type Floors = BTreeMap<String, (i64, i64)>;

pub(super) fn all(conn: &Connection) -> Result<Floors> {
    Ok(conn
        .prepare_cached("SELECT endpoint, seq, settled FROM purge_floors")?
        .query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?
        .collect::<rusqlite::Result<_>>()?)
}

pub(super) fn of(conn: &Connection, endpoint: &str) -> Result<Option<(i64, i64)>> {
    Ok(conn
        .prepare_cached("SELECT seq, settled FROM purge_floors WHERE endpoint = ?1")?
        .query_row(params![endpoint], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?)
}

/// Raise `endpoint`'s floor to `seq`, provisional past what was settled.
pub(super) fn raise(conn: &Connection, endpoint: &str, seq: i64) -> Result<()> {
    conn.prepare_cached(
        "INSERT INTO purge_floors (endpoint, seq, settled) VALUES (?1, ?2, 0)
         ON CONFLICT (endpoint) DO UPDATE SET seq = MAX(seq, excluded.seq)",
    )?
    .execute(params![endpoint, seq])?;
    Ok(())
}

/// The seqs of `[a, b]` no row of `endpoint` holds, as runs; with `stubs`,
/// a purge's stub row counts as holding none.
pub(super) fn unheld(
    conn: &Connection,
    endpoint: &str,
    [a, b]: [i64; 2],
    stubs: bool,
) -> Result<Vec<[i64; 2]>> {
    let mut stmt = conn.prepare_cached(
        "SELECT seq FROM ops WHERE endpoint = ?1 AND seq BETWEEN ?2 AND ?3
           AND NOT (?4 AND applied = 3) ORDER BY seq",
    )?;
    let mut runs = Vec::new();
    let mut next = a;
    for seq in stmt.query_map(params![endpoint, a, b, stubs], |r| r.get::<_, i64>(0))? {
        let seq = seq?;
        if next < seq {
            runs.push([next, seq - 1]);
        }
        next = seq + 1;
    }
    if next <= b {
        runs.push([next, b]);
    }
    Ok(runs)
}

/// Fold this copy's stub rows into its floors (da-ub1p8, vividn,
/// 2026-12-07: «remove old purges eventually once all non revoked members
/// are past the purge»): per endpoint, every stub at or below the seq that
/// every live member's last vector here, and this copy's gapless head, have
/// passed. A member whose vector this copy never heard holds every
/// endpoint back, so a member still catching up is sent each seq as it
/// was; a copy that collapsed sends them from its floor anyway. The
/// endpoint's highest row stays, so no head read off the rows moves, and a
/// filtered copy, whose vector is its marks, collapses nothing. The rows
/// folded.
pub(super) fn collapse(conn: &Connection) -> Result<usize> {
    let chain = Chain::load(conn)?;
    let mine = super::endpoint(conn)?.id;
    if !chain.exists() || chain.filter(&mine).is_some() || super::marked(conn)? {
        return Ok(0);
    }
    let mut vectors = Vec::new();
    let mut last =
        conn.prepare_cached("SELECT last_vector FROM sync_peers WHERE endpoint_id = ?1")?;
    for m in &chain.members {
        let live = m.revoked.is_none() && m.left.is_none() && m.purged.is_none();
        if !live || m.endpoint == mine {
            continue;
        }
        let v: Option<String> = last
            .query_row(params![m.endpoint], |r| r.get(0))
            .optional()?
            .flatten();
        match v.and_then(|v| serde_json::from_str::<BTreeMap<String, i64>>(&v).ok()) {
            Some(v) => vectors.push(v),
            None => return Ok(0),
        }
    }
    // By `ops_hid`: a stub's hid is the purge's.
    let stubbed: Vec<String> = conn
        .prepare_cached("SELECT DISTINCT endpoint FROM ops WHERE hid = ?1 AND applied = 3")?
        .query_map(params![super::PURGED], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    if stubbed.is_empty() {
        return Ok(0);
    }
    // Gapless, with no filtered reader's marks standing: `settle` applies
    // each endpoint's ops in seq order.
    let held = super::floored_vector(conn)?;
    let mut top = conn.prepare_cached("SELECT MAX(seq) FROM ops WHERE endpoint = ?1")?;
    let mut first_provisional = conn.prepare_cached(
        "SELECT MIN(seq) FROM ops WHERE endpoint = ?1 AND seq > ?2 AND seq <= ?3
           AND applied = 3 AND hlc = ''",
    )?;
    let mut rows = conn.prepare_cached(
        "SELECT COUNT(*) FROM ops WHERE endpoint = ?1 AND seq > ?2 AND seq <= ?3",
    )?;
    let mut folded = 0;
    for e in stubbed {
        let top: i64 = top.query_row(params![e], |r| r.get(0))?;
        let past = |v: &BTreeMap<String, i64>| v.get(&e).copied().unwrap_or(0);
        let k = vectors
            .iter()
            .map(past)
            .chain([held.get(&e).copied().unwrap_or(0), top - 1])
            .min()
            .unwrap_or(0);
        let (floor, settled) = of(conn, &e)?.unwrap_or((0, 0));
        // A seq no row holds would read as taken: every one must be held.
        let rows: i64 = rows.query_row(params![e, floor, k], |r| r.get(0))?;
        if k <= floor || rows < k - floor {
            continue;
        }
        let settled = match settled == floor {
            true => first_provisional
                .query_row(params![e, floor, k], |r| r.get::<_, Option<i64>>(0))?
                .map_or(k, |s| s - 1),
            false => settled,
        };
        let gone = conn.execute(
            "DELETE FROM ops WHERE endpoint = ?1 AND seq > ?2 AND seq <= ?3 AND applied = 3
               AND body = ''",
            params![e, floor, k],
        )?;
        if gone == 0 {
            continue;
        }
        folded += gone;
        conn.execute(
            "INSERT INTO purge_floors (endpoint, seq, settled) VALUES (?1, ?2, ?3)
             ON CONFLICT (endpoint) DO UPDATE SET seq = excluded.seq, settled = excluded.settled",
            params![e, k, settled],
        )?;
    }
    Ok(folded)
}
