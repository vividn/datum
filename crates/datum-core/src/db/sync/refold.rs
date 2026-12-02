//! Refusing ops already applied, and folding their entries again without
//! them: a membership that moved ([`super::reconsider`]), or a create that
//! came to an entry a writer's ops were judged on (da-lgvu8).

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
                // One at a time, each still pointing at the gone row — out of
                // the identity indexes — while `write_merged` decides it: two
                // freed rows may share an identity, and the later merges into
                // the earlier. One that stands alone points at nothing after.
                for mut f in freed {
                    touched.push(f.hid.0.clone());
                    f.superseded_by = None;
                    let own = own(conn, &f)?;
                    write_merged(conn, Some(&f), own, ChangeKind::SyncMerge)?;
                    super::super::past_kit_indexes(conn, || {
                        conn.execute(
                            "UPDATE entries SET superseded_by = NULL WHERE hid = ?1 AND superseded_by = ?2",
                            params![f.hid, hid],
                        )
                    })?;
                }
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
