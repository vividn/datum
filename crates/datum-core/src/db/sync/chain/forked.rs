//! An endpoint that signed two different ops at one seq (da-nfzam): its key
//! is in two hands, so the fold refuses its ops from that seq on, its
//! records too, on every copy holding both ops, whichever came first.

use super::*;

/// Each endpoint that signed two different ops at one seq this copy holds
/// both of, and the lowest such seq (da-nfzam). A database below schema 87,
/// which the migration tests write to with this build, holds none.
pub(in crate::db::sync) fn forks(conn: &Connection) -> Result<BTreeMap<String, i64>> {
    let sql = "SELECT endpoint, MIN(seq) FROM sync_forks GROUP BY endpoint";
    // Not cached: a cached statement outlives a table a migration drops.
    let Ok(mut stmt) = conn.prepare(sql) else {
        return Ok(BTreeMap::new());
    };
    let forks = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(forks)
}

impl Chain {
    /// Why `endpoint`'s op at `seq` is refused for its key signing two
    /// different ops at that seq or one before it, if it is (da-nfzam).
    pub(super) fn forked(&self, endpoint: &str, seq: i64) -> std::result::Result<(), String> {
        match self.forks.get(endpoint).filter(|n| seq >= **n) {
            Some(n) => Err(format!(
                "its endpoint signed two different ops at seq {n}, so its ops from there on are refused"
            )),
            None => Ok(()),
        }
    }

    /// The chain `ops` make where each endpoint `forks` names is refused from
    /// its seq there on, its records too (da-nfzam).
    pub(super) fn fold_forked(mut ops: Vec<Op>, forks: BTreeMap<String, i64>) -> Chain {
        ops.sort_by(|a, b| (&a.hlc, &a.endpoint).cmp(&(&b.hlc, &b.endpoint)));
        Self::judged(&ops, forks, BTreeMap::new())
    }
}
