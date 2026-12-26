//! An op refused, by the chain or for its row, and which failures abort a
//! receive instead (da-0c2ne, da-xjfol, da-tk8g3).

use super::*;

/// Is `e` about the moment, not the row: the lock, the disk, memory, the
/// file itself? Only such a failure aborts a receive (da-tk8g3). SQLite's
/// code is read, not its kind of failure, and any code not listed is the
/// row's, a plain `SQLITE_ERROR` among them (malformed JSON, a kit index's
/// overflow); so is an error with no SQLite code: `derive_verb`'s, serde's,
/// rusqlite's own. Its op is refused as unwritten, said by `sync status` and
/// `sync check`, and tried again by the next build, so a bug in the write
/// is loud and mended by its fix. `Io` is the moment's by where it arises
/// in a write: the file, never a row's value.
pub(super) fn of_the_moment(e: &DatumError) -> bool {
    use rusqlite::ErrorCode::*;
    match e {
        DatumError::Io(_) => true,
        DatumError::Db(e) => matches!(
            e.sqlite_error_code(),
            Some(
                DatabaseBusy
                    | DatabaseLocked
                    | SystemIoFailure
                    | DiskFull
                    | OutOfMemory
                    | ReadOnly
                    | OperationInterrupted
                    | DatabaseCorrupt
                    | NotADatabase
                    | CannotOpen
                    | FileLockingProtocolFailed
            )
        ),
        _ => false,
    }
}

/// The notice kind of an op whose row this copy did not write.
pub(crate) const UNWRITTEN: &str = "unwritten";

/// The `_meta` key naming the build that last refused an op's row.
pub(super) const UNWRITTEN_BY: &str = "sync_unwritten_by";

/// Refuse an op the chain does not allow, or whose row this copy does not
/// write: it is kept, applied = 2, so it is not asked for again,
/// and a membership that later allows it lets it wait again
/// ([`reconsider`]), as does another build for a row ([`settle`]). The
/// first refused of an endpoint files its sync notice of `kind`, `refused`
/// (da-0c2ne) or [`UNWRITTEN`], which `datum sync chain ack` settles — but
/// for a purged endpoint's, set aside on purpose (da-ry11c).
pub(super) fn refuse(
    conn: &Connection,
    chain: &Chain,
    op: &Op,
    why: &str,
    kind: &str,
    s: &mut ApplySummary,
) -> Result<()> {
    conn.execute(
        "UPDATE ops SET applied = 2 WHERE endpoint = ?1 AND seq = ?2",
        params![op.endpoint, op.seq],
    )?;
    // An op refused again in one settle (a row's, tried again after each
    // record) is said once; a chain's refusal never repeats there.
    let line = format!("{}/{}: {why}", op.endpoint, op.seq);
    if !s.refused.contains(&line) {
        s.refused.push(line);
    }
    let member = chain.member(&op.endpoint);
    // A purged endpoint's refusals are on purpose, and warn of nothing.
    if member.is_some_and(|m| m.purged.is_some()) {
        return Ok(());
    }
    // A device outside the chain has no label in it: the host it says it is.
    let host = op.origin.as_ref().and_then(|o| o["host"].as_str());
    let label = member.map_or(host.unwrap_or(&op.endpoint[..10]), |m| &m.label);
    conn.prepare_cached(
        "INSERT OR IGNORE INTO sync_notices (subject, kind, label, at, via)
         VALUES (?1, ?5, ?2, ?3, ?4)",
    )?
    .execute(params![
        format!("{kind}:{}", op.endpoint),
        label,
        chain::hlc_time(&op.hlc),
        why,
        kind
    ])?;
    Ok(())
}

/// The ops held waiting.
pub(super) fn waiting_ops(conn: &Connection) -> Result<Vec<Op>> {
    conn.prepare_cached("SELECT body FROM ops WHERE applied = 0")?
        .query_map([], |r| r.get::<_, String>(0))?
        .map(|b| Op::parse(&b?))
        .collect()
}

/// Leave out of `deps` what a non-member's refused ops added: this copy's
/// entries show none of it, and no copy is sent it (da_3rhgjr9b). Read from
/// the notice each such endpoint has, so a log with none loads no chain.
pub(super) fn unname(conn: &Connection, deps: &mut BTreeMap<String, i64>) -> Result<()> {
    let refused: Vec<String> = conn
        .prepare_cached("SELECT substr(subject, 9) FROM sync_notices WHERE kind = 'refused'")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    if !refused.iter().any(|e| deps.contains_key(e)) {
        return Ok(());
    }
    let chain = Chain::load(conn)?;
    for e in refused.iter().filter(|e| chain.member(e).is_none()) {
        let applied = "SELECT COALESCE(MAX(seq), 0) FROM ops WHERE endpoint = ?1 AND applied = 1";
        let applied: i64 = conn.query_row(applied, [e], |r| r.get(0))?;
        if let Some(n) = deps.get_mut(e) {
            *n = applied.min(*n);
        }
    }
    deps.retain(|e, n| *n > 0 || !refused.contains(e));
    Ok(())
}

/// The first of `op`'s deps this copy lacks and waits for. Not one on an
/// endpoint neither of `chains`, the records applied and those waiting too,
/// has as a member: its ops change nothing and no copy relays them, so what
/// named one, signed before [`unname`], waited for good
/// (da_3rhgjr9b). Admitted by a record still to come, its ops fold in then: a
/// create names that record too, and waits for it, and an edit refused
/// meanwhile is judged again as they land ([`refold::by_rows`]).
pub(super) fn lacks<'a>(
    op: &'a Op,
    chains: [&Chain; 2],
    vector: &BTreeMap<String, i64>,
) -> Option<(&'a String, &'a i64)> {
    let stranger = |e: &str| chains.iter().all(|c| c.exists() && c.member(e).is_none());
    op.deps
        .iter()
        .find(|(e, n)| vector.get(*e).copied().unwrap_or(0) < **n && !stranger(e))
}

/// What `op`, held, waits for, by `vector` and the clock at `now`
/// (da_immyclv1): this clock, a seq of its own endpoint's (a gap), or an op
/// of another's its deps name (a dep).
pub(super) fn waits_for(
    op: &Op,
    chains: [&Chain; 2],
    vector: &BTreeMap<String, i64>,
    now: i64,
) -> String {
    let have = |e: &str| vector.get(e).copied().unwrap_or(0);
    let at = format!("{}/{}", op.endpoint, op.seq);
    if let Some(ahead) = clock_ahead(&op.hlc, now) {
        return format!("{at}: its clock is {}s ahead of this copy's", ahead / 1000);
    }
    if op.seq > have(&op.endpoint) + 1 {
        return format!(
            "{at}: a gap, this copy holds its endpoint's ops to {}",
            have(&op.endpoint)
        );
    }
    match lacks(op, chains, vector) {
        Some((e, n)) => format!(
            "{at}: a dep, {e}/{n}, where this copy holds {e}'s to {}",
            have(e)
        ),
        None => format!("{at}: waits"),
    }
}
