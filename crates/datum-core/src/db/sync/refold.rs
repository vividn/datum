//! Refusing ops already applied, and folding their entries again without
//! them: a membership that moved ([`super::reconsider`]), or a create that
//! came to an entry a writer's ops were judged on (da-lgvu8). And rows set
//! aside under one that is gone or deleted, standing on their own again.

use std::collections::BTreeSet;

use rusqlite::{params, Connection};

use super::chain::{Chain, Role};
use super::*;
use crate::error::Result;

/// Op `op` came, applied or refused: where it is a create, or its hid's
/// first settled op to name its slug, every hid that slug relates
/// to its hid now ([`writer::sharing`]) has its writers' applied ops judged
/// again, by the creates now held, and is refolded without those refused
/// now (da-lgvu8, da-7piyf). The creates and the hids sharing a slug are
/// read from every op held, refused too, so they only grow, a verdict only
/// tightens, no verdict here depends on the order ops are judged in, and
/// every copy holding them ends alike. A purge alone takes ops away, and
/// `reconsider` then judges every refused op again on what is left. Only a writer's op is judged again:
/// no entry op moves anyone else's verdict, which is its membership's.
pub(super) fn rejudge(
    conn: &Connection,
    chain: &Chain,
    op: &Op,
    s: &mut ApplySummary,
) -> Result<()> {
    let writes = |e: &str| {
        chain
            .member(e)
            .is_some_and(|m| m.roles.iter().any(|s| s.role == Role::Writer))
    };
    if !chain.members.iter().any(|m| writes(&m.endpoint)) {
        return Ok(());
    }
    let named = "SELECT 1 FROM ops WHERE hid = ?1 AND slug = ?2 AND applied IN (1, 2)
                   AND NOT (endpoint = ?3 AND seq = ?4)";
    if op.effect.get("create").is_none()
        && conn
            .prepare_cached(named)?
            .exists(params![op.hid, op.slug, op.endpoint, op.seq])?
    {
        return Ok(());
    }
    let mut refused = BTreeSet::new();
    for hid in writer::sharing(conn, &op.hid)? {
        for o in ops_of(conn, &hid)?.iter().filter(|o| writes(&o.endpoint)) {
            if let Err(why) = writer::allowed(conn, chain, o)? {
                refuse(conn, chain, o, &why, "refused", s)?;
                refused.insert(hid.clone());
            }
        }
    }
    without(conn, refused).map(drop)
}

/// The refused ops `chain` allows wait again, of entry `hid` or of any.
pub(super) fn allow_again(conn: &Connection, chain: &Chain, hid: Option<&str>) -> Result<()> {
    let refused: Vec<Op> = match hid {
        Some(_) => conn.prepare_cached("SELECT body FROM ops WHERE hid = ?1 AND applied = 2")?,
        None => conn.prepare_cached("SELECT body FROM ops WHERE applied = 2 AND ?1 IS NULL")?,
    }
    .query_map([hid], |r| r.get::<_, String>(0))?
    .map(|b| Op::parse(&b?))
    .collect::<Result<_>>()?;
    for op in refused {
        if writer::allowed(conn, chain, &op)?.is_ok() {
            conn.execute(
                "UPDATE ops SET applied = 0 WHERE endpoint = ?1 AND seq = ?2",
                params![op.endpoint, op.seq],
            )?;
        }
    }
    Ok(())
}

/// Each of `hids` folded again from the ops still applied, after some were
/// refused. An entry left with no create is gone, and the rows merged into
/// it stand on their own again. Every hid it wrote.
pub(super) fn without(conn: &Connection, hids: BTreeSet<String>) -> Result<BTreeSet<String>> {
    let mut touched = Vec::new();
    for hid in hids {
        let pre = fetch_by_hid(conn, &hid)?;
        touched.push(hid.clone());
        match fold(&ops_of(conn, &hid)?, None) {
            Some(r) => write_merged(conn, pre.as_ref(), entry_from(r)?, ChangeKind::SyncMerge)?,
            None => {
                let Some(pre) = pre else { continue };
                history::record(conn, &pre, ChangeKind::SyncMerge)?;
                let freed: Vec<Entry> = conn
                    .prepare_cached("SELECT * FROM entries WHERE superseded_by = ?1")?
                    .query_map(params![hid], row_to_entry)?
                    .collect::<rusqlite::Result<_>>()?;
                conn.execute("DELETE FROM entries WHERE hid = ?1", params![hid])?;
                touched.extend(free(conn, &hid, freed, ChangeKind::SyncMerge)?);
                if let Some(kept) = &pre.superseded_by {
                    touched.push(kept.0.clone());
                    rederive(conn, kept.as_str(), ChangeKind::SyncMerge)?;
                }
            }
        }
    }
    for hid in &touched {
        refresh_conflicts(conn, hid)?;
    }
    Ok(touched.into_iter().collect())
}

/// Each of `rows`, superseded by `hid`, stands on its own again: one at a
/// time, each still pointing at `hid` — out of the identity indexes — while
/// [`write_merged`] decides it, since two freed rows may share an identity
/// and the later merges into the earlier. One that stands alone points at
/// nothing after. Every hid it wrote.
pub(super) fn free(
    conn: &Connection,
    hid: &str,
    rows: Vec<Entry>,
    kind: ChangeKind,
) -> Result<Vec<String>> {
    let mut touched = Vec::new();
    for mut f in rows {
        touched.push(f.hid.0.clone());
        f.superseded_by = None;
        let own = own(conn, &f)?;
        write_merged(conn, Some(&f), own, kind)?;
        past_kit_indexes(conn, || {
            conn.execute(
                "UPDATE entries SET superseded_by = NULL WHERE hid = ?1 AND superseded_by = ?2",
                params![f.hid, hid],
            )
        })?;
    }
    Ok(touched)
}

/// A deleted survivor hides no entry that only shared its instant
/// (da_smo44x5e): such a row is an entry of its own, set aside because a
/// timeline holds one live state at an instant ([`blockers`]), and with the
/// survivor a tombstone it stands again. A row merged into the survivor is
/// part of the entry deleted, and stays under it. Decided from the rows
/// alone, so every copy holding the delete frees the same rows.
pub(super) fn release(conn: &Connection, s: &Entry, kind: ChangeKind) -> Result<()> {
    if s.deleted_at.is_none() || s.superseded_by.is_some() {
        return Ok(());
    }
    let mut aside: Vec<Entry> = conn
        .prepare_cached("SELECT * FROM entries WHERE superseded_by = ?1 AND deleted_at IS NULL")?
        .query_map(params![s.hid], row_to_entry)?
        .collect::<rusqlite::Result<_>>()?;
    if aside.is_empty() {
        return Ok(());
    }
    let merged: Vec<Hid> = merged_into(conn, s)?.into_iter().map(|e| e.hid).collect();
    aside.retain(|e| !merged.contains(&e.hid));
    for hid in free(conn, s.hid.as_str(), aside, kind)? {
        refresh_conflicts(conn, &hid)?;
    }
    refresh_conflicts(conn, s.hid.as_str()).map(drop)
}

/// The tombstone `e` is set aside under though only its instant is theirs,
/// which [`release`] frees it from: a row left so by a build before it.
pub(super) fn hidden_by(conn: &Connection, e: &Entry) -> Result<Option<Entry>> {
    let Some(s) = e.superseded_by.as_ref().filter(|_| e.deleted_at.is_none()) else {
        return Ok(None);
    };
    let Some(s) = fetch_by_hid(conn, s.as_str())?.filter(|s| s.deleted_at.is_some()) else {
        return Ok(None);
    };
    let merged = merged_into(conn, &s)?.iter().any(|m| m.hid == e.hid);
    Ok((!merged).then_some(s))
}

/// Op `op` of entry `hid` came, applied or refused for its row: a row
/// refuses an op by the ops beside it, so the entry's ops the chain allows
/// are judged again together, each kept in fold order where the row it
/// and those kept before it fold to passes the write's check, and the rest
/// refused (da_f98d2jed). The same ops so leave the same row on every
/// copy, whichever came first. A refusal the check does not explain (a
/// write that fails for another cause) stays as it was.
pub(super) fn by_rows(
    conn: &Connection,
    chain: &Chain,
    hid: &str,
    s: &mut ApplySummary,
) -> Result<()> {
    let mut ops = Vec::new();
    for b in conn
        .prepare_cached("SELECT body FROM ops WHERE hid = ?1 AND applied = 2")?
        .query_map([hid], |r| r.get::<_, String>(0))?
    {
        let op = Op::parse(&b?)?;
        if writer::allowed(conn, chain, &op)?.is_ok() {
            ops.push(op);
        }
    }
    if ops.is_empty() {
        return Ok(());
    }
    let applied = ops_of(conn, hid)?;
    ops.extend(applied.iter().cloned());
    ops.sort_by(|a, b| a.order().cmp(&b.order()));
    let pre = fetch_by_hid(conn, hid)?;
    let base = pre
        .as_ref()
        .filter(|_| ops.first().is_none_or(|o| o.effect.get("create").is_none()));
    let takes = |row: Option<Map<String, Value>>| {
        row.is_none_or(|r| {
            entry_from(r).is_ok_and(|e| {
                crate::db::spec::check_meta_entry(e.slug.as_str(), &e, e.data.as_ref()).is_ok()
            })
        })
    };
    let (mut kept, mut out) = (Vec::new(), Vec::new());
    for op in ops {
        kept.push(op);
        if !takes(fold(&kept, base)) {
            out.extend(kept.pop());
        }
    }
    if kept.len() == applied.len() && kept.iter().zip(&applied).all(|(k, a)| k.same(a)) {
        return Ok(());
    }
    conn.execute_batch("SAVEPOINT by_rows")?;
    let set = "UPDATE ops SET applied = ?3 WHERE endpoint = ?1 AND seq = ?2";
    let judged = (|| {
        for op in &kept {
            conn.execute(set, params![op.endpoint, op.seq, 1])?;
        }
        for op in &out {
            conn.execute(set, params![op.endpoint, op.seq, 2])?;
        }
        refold(conn, hid, ChangeKind::SyncMerge)
    })();
    match judged {
        Ok(n) => {
            conn.execute_batch("RELEASE by_rows")?;
            s.conflicts += n;
            for op in out.iter().filter(|o| applied.iter().any(|a| a.same(o))) {
                refuse(
                    conn,
                    chain,
                    op,
                    "its row, beside the ops before it",
                    UNWRITTEN,
                    s,
                )?;
            }
            Ok(())
        }
        Err(e) => {
            conn.execute_batch("ROLLBACK TO by_rows; RELEASE by_rows")?;
            if of_the_moment(&e) {
                return Err(e);
            }
            Ok(())
        }
    }
}
