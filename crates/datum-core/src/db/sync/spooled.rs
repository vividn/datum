//! Landing what a command signed on a snapshot of this copy while another
//! held its write lock (da-9q3fr, `db/spool.rs`): the ops it signed, read
//! back, and signed again as this copy's next.

use super::*;

/// The highest seq this copy has signed: where a command run on a
/// snapshot starts, for [`signed_since`] to read back what it signed.
pub(crate) fn own_seq(conn: &Connection) -> Result<i64> {
    Ok(own_head(conn)?.1)
}

/// The ops this copy signed after `seq`, in order, as signed.
pub(crate) fn signed_since(conn: &Connection, seq: i64) -> Result<Vec<Value>> {
    let id = endpoint(conn)?.id;
    let mut stmt =
        conn.prepare("SELECT body FROM ops WHERE endpoint = ?1 AND seq > ?2 ORDER BY seq")?;
    let bodies = stmt
        .query_map(params![id, seq], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    bodies
        .iter()
        .map(|b| serde_json::from_str(b).map_err(Into::into))
        .collect()
}

/// Land ops a command signed on a snapshot of this copy while another held
/// its write lock (da-9q3fr, `db/spool.rs`): each is signed again as this
/// copy's next, with the `deps` it was made with, and its entry written
/// from its ops — so an op that landed since, which it never saw, stands
/// beside it as a sync's would. One action on the undo stack, as the
/// command was; an undo or a redo moves the stack as it did on the snapshot.
/// An op made before a wipe this copy carried out is the old copy's data
/// (da-59hwx): the order took every op signed before it, and this one,
/// signed again, would outlive it; one made before a wipe that has not
/// reached this copy yet carries when it was made (`queued`), which that
/// wipe reads (da-m6c4j). Whether any op was left to land.
pub(crate) fn apply_spooled(conn: &Connection, ops: &[Value]) -> Result<bool> {
    let wiped: Option<String> = conn
        .query_row(
            "SELECT value FROM _meta WHERE key = 'sync_wiped'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    // A line an older datum queued lands in today's names, as it is signed now.
    let mut ops = ops
        .iter()
        .map(|v| {
            let mut op = serde_json::from_value::<Op>(v.clone())?;
            read_as_today(&mut op.effect);
            Ok(op)
        })
        .collect::<Result<Vec<_>>>()?;
    ops.retain(|op| wiped.as_deref().is_none_or(|w| op.hlc.as_str() >= w));
    // A re-entry's replay of an op a member held all along (da-vcu8a): the
    // chain brought the op itself back, at its seq and clock.
    let mut held =
        conn.prepare_cached("SELECT 1 FROM ops WHERE endpoint = ?1 AND seq = ?2 AND hlc = ?3")?;
    let mut kept = Vec::new();
    for op in ops {
        if !held.exists(params![op.endpoint, op.seq, op.hlc])? {
            kept.push(op);
        }
    }
    drop(held);
    let ops = kept;
    if ops.is_empty() {
        return Ok(false);
    }
    let ep = endpoint(conn)?;
    if let Some(why) = read_only(conn, &ep)? {
        return Err(DatumError::Other(why.into()));
    }
    crate::undo_log::scope(|| {
        for op in &ops {
            if op.is_baseline() && has_ops(conn, &Hid::from(op.hid.clone()))? {
                continue;
            }
            let head = (op.hid.as_str(), op.slug.as_str(), op.field.clone());
            let made = (
                op.raw.clone(),
                op.alias_chain.clone(),
                op.origin.clone(),
                op.author.clone(),
                Some(op.hlc.as_str()),
            );
            sign(
                conn,
                &ep,
                head,
                &op.kind,
                op.effect.clone(),
                made,
                op.deps.clone(),
            )?;
            let kind = match op.kind.as_str() {
                "retime" => ChangeKind::Retime,
                "undo" => ChangeKind::Undo,
                "redo" => ChangeKind::Redo,
                "revert" => ChangeKind::Revert,
                "sync_conflict_resolve" => ChangeKind::SyncConflictResolve,
                _ => ChangeKind::UserEdit,
            };
            let pre = fetch_by_hid(conn, &op.hid)?;
            crate::history::as_author(op.author.clone(), || refold(conn, &op.hid, kind))?;
            crate::integrity::moved(pre.as_ref(), fetch_by_hid(conn, &op.hid)?.as_ref());
        }
        Ok::<_, DatumError>(())
    })?;
    // The action an undo took back is the newest on the stack that wrote
    // one of its entries; a redo's, the oldest undone one.
    for (kind, pick) in [
        ("undo", "a.undone = 0 ORDER BY a.id DESC"),
        ("redo", "a.undone = 1 ORDER BY a.id ASC"),
    ] {
        let hids: Vec<&str> = ops
            .iter()
            .filter(|o| o.kind == kind)
            .map(|o| o.hid.as_str())
            .collect();
        if hids.is_empty() {
            continue;
        }
        let action: Option<i64> = conn
            .query_row(
                &format!(
                    "SELECT a.id FROM undo_actions a JOIN entry_history h ON h.action_id = a.id
                     WHERE h.entry_hid IN (SELECT value FROM json_each(?1)) AND {pick} LIMIT 1"
                ),
                params![serde_json::to_string(&hids)?],
                |r| r.get(0),
            )
            .optional()?;
        match (kind, action) {
            ("undo", Some(id)) => crate::undo_log::set_undone(conn, id, &[])?,
            (_, Some(id)) => crate::undo_log::set_redone(conn, id)?,
            _ => {}
        }
    }
    Ok(true)
}
