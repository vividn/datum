//! `datum sync chain rekey` (da-p79vq): a new endpoint key for a copy found
//! sharing one, and what it signed past its key's fork signed again (da-nfzam).

use super::*;

impl Db {
    /// Mint a new endpoint key for this copy — one of two copies found
    /// sharing a key (da-p79vq). Its ops so far stay signed by the old key;
    /// new ones use the new, which is also a new iroh endpoint id and no
    /// member of the chain: the copy joins it again. Returns the new id.
    /// Refused, as a session's copy is, it changes nothing (da-otz0d).
    ///
    /// Where the old key signed two different ops at one seq, which every
    /// copy holding both refuses it from (da-nfzam), what this copy signed
    /// from there on is signed again with the new key, in order, so what was
    /// entered here after the two parted is kept, and lands on every copy
    /// once the new key is admitted. Every such op is this copy's own: an op
    /// of the other copy's at a seq held here is kept as the fork, and one
    /// past what this copy signed is refused unkept.
    pub fn sync_rekey(&self) -> Result<String> {
        self.write_with(|tx| {
            let old = endpoint(tx)?.id;
            let from = chain::forks(tx)?.get(&old).copied();
            // Blanked, not deleted: the pause is this copy's, whatever its key.
            tx.execute("UPDATE sync_local SET endpoint_secret = ''", [])?;
            let ep = endpoint(tx)?;
            if let Some(n) = from {
                resign_past_fork(tx, &ep, &old, n)?;
            }
            Ok(ep.id)
        })
    }
}

/// [`Db::sync_rekey`]'s second half: each entry op `old` signed from seq
/// `from` on, signed again by `ep` as its next, and its entry written from
/// its ops. Its deps on `old` stop short of the fork, which every copy
/// holds, and the old op is refused here as it is on every copy.
fn resign_past_fork(conn: &Connection, ep: &Endpoint, old: &str, from: i64) -> Result<()> {
    let bodies: Vec<String> = conn
        .prepare(
            "SELECT body FROM ops WHERE endpoint = ?1 AND seq >= ?2 AND hid != ?3 ORDER BY seq",
        )?
        .query_map(params![old, from, CHAIN_HID], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for body in bodies {
        let op = Op::parse(&body)?;
        let mut deps = op.deps.clone();
        // A fork at seq 1 leaves no op of `old` before it to depend on.
        match deps.get_mut(old) {
            Some(n) if from > 1 => *n = (*n).min(from - 1),
            Some(_) => drop(deps.remove(old)),
            None => {}
        }
        let made = (
            op.raw.clone(),
            op.alias_chain.clone(),
            op.origin.clone(),
            op.author.clone(),
            Some(op.hlc.as_str()),
        );
        let head = (op.hid.as_str(), op.slug.as_str(), op.field.clone());
        sign(conn, ep, head, &op.kind, op.effect.clone(), made, deps)?;
        conn.execute(
            "UPDATE ops SET applied = 2 WHERE endpoint = ?1 AND seq = ?2",
            params![old, op.seq],
        )?;
        refold(conn, &op.hid, ChangeKind::SyncMerge)?;
    }
    Ok(())
}
