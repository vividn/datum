//! The seqs a copy holds only provisionally, and a round's request naming
//! them (da-x5k3x): a stub a sender's `purged` word filled waits on the
//! signed op at its seq, which a peer holding it sends whatever the vector
//! says.

use std::collections::BTreeMap;

use crate::db::Db;
use crate::error::Result;

/// Per endpoint, runs of seqs `[from, to]`.
pub type Runs = BTreeMap<String, Vec<[i64; 2]>>;

/// The seqs a round reads of one endpoint: from `from` on, and the runs a
/// peer `asked` for, merged so that no seq is read twice.
pub(super) fn spans(asked: Option<&Vec<[i64; 2]>>, from: i64) -> Vec<[i64; 2]> {
    let mut all: Vec<[i64; 2]> = asked.into_iter().flatten().copied().collect();
    all.push([from, i64::MAX]);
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

impl Db {
    /// The seqs this copy holds only provisionally, per endpoint as runs
    /// `[from, to]`: stubs a sender's `purged` word filled (`take_purged`),
    /// each waiting on the signed op at its seq. A round's request names them
    /// beside the vector, and a sender holding such an op sends it
    /// ([`Db::sync_ops_round`], da-x5k3x). Read by `ops_hlc`: a stub's HLC
    /// is empty.
    pub fn sync_provisional(&self) -> Result<Runs> {
        let mut runs = Runs::new();
        let mut stmt = self.conn.prepare_cached(
            "SELECT endpoint, seq FROM ops WHERE hlc = '' AND applied = 3 AND body = ''
             ORDER BY endpoint, seq",
        )?;
        let mut rows = stmt.query([])?;
        while let Some(r) = rows.next()? {
            let (e, seq): (String, i64) = (r.get(0)?, r.get(1)?);
            let e = runs.entry(e).or_default();
            match e.last_mut() {
                Some(r) if r[1] == seq - 1 => r[1] = seq,
                _ => e.push([seq, seq]),
            }
        }
        Ok(runs)
    }
}

#[cfg(test)]
mod tests {
    use super::spans;

    /// A peer's runs may overlap, touch, reverse or fall past `from`: each
    /// seq is read once, and a reversed run not at all.
    #[test]
    fn spans_merge_what_a_peer_asked_with_what_it_lacks() {
        assert_eq!(spans(None, 5), [[5, i64::MAX]]);
        let asked = vec![[1, 2], [3, 4], [2, 3], [9, 7], [8, 9]];
        assert_eq!(spans(Some(&asked), 6), [[1, 4], [6, i64::MAX]]);
    }
}
