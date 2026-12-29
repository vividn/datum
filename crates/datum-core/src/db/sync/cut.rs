//! Where a round of ops begins and ends (`Db::sync_ops_round`).

use rusqlite::{params, Connection};

use crate::error::Result;

/// Of the ops in `spans` that `goes` (its endpoint, `applied` and hid), the
/// HLC a round past the `skip` lowest begins after, and the one it ends at,
/// each none where it has no such bound, as with no `limit`; none at all where no op is past
/// `skip`. Read without the bodies: the value of the nth lowest, which no
/// order of equal HLCs changes, and the round is every op at or below it, so
/// ops that share it go together.
pub(super) fn cut<'a>(
    tx: &Connection,
    spans: impl Iterator<Item = (&'a str, [i64; 2])>,
    goes: impl Fn(&str, i64, &str) -> bool,
    skip: usize,
    limit: Option<usize>,
) -> Result<Option<(Option<String>, Option<String>)>> {
    let Some(n) = limit else {
        return Ok(Some((None, None)));
    };
    let mut stmt = tx.prepare(
        "SELECT applied, hid, hlc FROM ops
         WHERE endpoint = ?1 AND seq BETWEEN ?2 AND ?3 AND applied IN (1, 2)",
    )?;
    let mut hlcs: Vec<String> = Vec::new();
    for (e, [a, b]) in spans {
        let mut rows = stmt.query(params![e, a, b])?;
        while let Some(r) = rows.next()? {
            if goes(e, r.get(0)?, &r.get::<_, String>(1)?) {
                hlcs.push(r.get(2)?);
            }
        }
    }
    let mut nth =
        |n: usize| (n > 0 && hlcs.len() > n).then(|| hlcs.select_nth_unstable(n - 1).1.clone());
    let (floor, cut) = (nth(skip), nth(skip.saturating_add(n)));
    Ok((skip == 0 || floor.is_some()).then_some((floor, cut)))
}
