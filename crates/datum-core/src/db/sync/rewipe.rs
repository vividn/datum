//! A purge order an older build carried out, carried out again by
//! [`super::Op::made`] at this build's first apply (da-mk7vu).

use std::collections::BTreeSet;

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::json;

use super::chain::{Chain, CHAIN_HID};
use super::{endpoint, refold, PURGED};
use crate::error::{DatumError, Result};

/// The ops a purge order takes, `?3` its HLC, `?4` whether it dissolved the
/// chain and `?5` this copy: every entry op made before it, a spooled one
/// when its command ran and never after its own clock (`Op::made`), and in
/// a dissolved chain every op of another copy's.
pub(super) const TAKEN: &str = "applied IN (1, 2) AND hid != ?2
    AND (MIN(COALESCE(CASE WHEN body != '' THEN body ->> '$.queued' END, hlc), hlc) < ?3
         OR ?4 AND endpoint != ?5)";

/// The entries that were ever one with any of `?1`, a JSON list of hids:
/// to any depth over `superseded_by` either way and over a slug two of
/// their ops wrote. One hop misses a row the merge has demoted since, now
/// pointing at the survivor that took its place, at a slug a retime moved
/// it to (da-abtdb).
const FAMILY: &str = "WITH RECURSIVE family(hid) AS (
    SELECT value FROM json_each(?1)
    UNION SELECT e.hid FROM family f JOIN entries e ON e.superseded_by = f.hid
    UNION SELECT e.superseded_by FROM family f JOIN entries e ON e.hid = f.hid
           WHERE e.superseded_by IS NOT NULL
    UNION SELECT b.hid FROM family f JOIN ops a ON a.hid = f.hid
           JOIN ops b ON b.slug = a.slug WHERE a.slug != '')
  SELECT hid FROM family";

/// What a wipe clears that is derived from entries, and is rebuilt: the
/// warnings, `_LAST`, the stats cache and the kept day layers.
pub(super) const DERIVED: &str = "DELETE FROM integrity_warnings; DELETE FROM last_docs;
    DELETE FROM stats_cache; DELETE FROM stats_cache_days;
    DELETE FROM stats_cache_through; DELETE FROM stats_cache_dirty;
    DELETE FROM dayview_kept; DELETE FROM dayview_kept_dirty;";

/// A purge order an older build carried out read an op's `queued` as when
/// it was made however far ahead of its clock, kept such an op and folded
/// its entry back (da-mk7vu). `sync_wiped_made` names the order this build's
/// [`super::wipe`] carried out; where `sync_wiped` names another, the ops that
/// order takes by [`super::Op::made`] are taken now, their entries folded again
/// without them, and what showed their data gone as at a wipe: the history
/// and undo of every entry that was ever one with a taken one, and what is
/// derived. In the apply's transaction; a copy whose order this build
/// carried out, or that carried none, reads two rows.
pub(super) fn wipe_made(conn: &Connection) -> Result<()> {
    let meta = |key: &str| -> Result<Option<String>> {
        let sql = "SELECT value FROM _meta WHERE key = ?1";
        Ok(conn.query_row(sql, [key], |r| r.get(0)).optional()?)
    };
    let Some(done) = meta("sync_wiped")? else {
        return Ok(());
    };
    if meta("sync_wiped_made")?.as_ref() == Some(&done) {
        return Ok(());
    }
    // The order it carried out, not a newer one its wipe has yet to back up.
    // Only the newest: what an older order took by when it was made was made
    // before this one too, and an order that dissolved the chain took every
    // other copy's ops by endpoint, never by `queued`, so the only op one
    // could have kept is this copy's own; another's arriving after it was
    // scrubbed at apply (`Chain::dissolved`).
    let chain = Chain::load(conn)?;
    if let Some(w) = chain.wipes.iter().rev().find(|w| w.hlc <= done) {
        let p = params![PURGED, CHAIN_HID, w.hlc, w.all, endpoint(conn)?.id];
        let hids: BTreeSet<String> = conn
            .prepare(&format!("SELECT DISTINCT hid FROM ops WHERE {TAKEN}"))?
            .query_map(p, |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        if !hids.is_empty() {
            let secure: i64 = conn.query_row("PRAGMA secure_delete", [], |r| r.get(0))?;
            conn.execute_batch("PRAGMA secure_delete = ON")?;
            // Whatever was ever one entry with a taken one showed its data:
            // its family, read before the scrub clears the taken ops' slugs.
            let mut gone: BTreeSet<String> = conn
                .prepare(FAMILY)?
                .query_map([json!(hids).to_string()], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            let slugs: BTreeSet<String> = conn
                .prepare(
                    "SELECT DISTINCT slug FROM ops
                     WHERE slug != '' AND hid IN (SELECT value FROM json_each(?1))",
                )?
                .query_map([json!(gone).to_string()], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            conn.execute(
                &format!("UPDATE ops SET applied = 3, hid = ?1, slug = '', kind = 'purged', body = '' WHERE {TAKEN}"),
                p,
            )?;
            gone.extend(refold::without(conn, hids)?);
            let (gone, slugs) = (json!(gone).to_string(), json!(slugs).to_string());
            let shown = "SELECT action_id FROM entry_history
                         WHERE entry_hid IN (SELECT value FROM json_each(?1))
                            OR snapshot ->> '$.slug' IN (SELECT value FROM json_each(?2))";
            conn.execute(
                &format!(
                    "DELETE FROM undo_actions WHERE id IN ({shown})
                       OR EXISTS (SELECT 1 FROM json_each(COALESCE(untracked, '[]')) j, json_each(?1) g
                                  WHERE j.value = g.value)
                       OR EXISTS (SELECT 1 FROM json_each(COALESCE(skipped, '[]')) j, json_each(?1) g
                                  WHERE j.value = g.value)"
                ),
                params![gone, slugs],
            )?;
            conn.execute(
                "DELETE FROM entry_history WHERE entry_hid IN (SELECT value FROM json_each(?1))
                   OR snapshot ->> '$.slug' IN (SELECT value FROM json_each(?2))",
                params![gone, slugs],
            )?;
            conn.execute_batch(DERIVED)?;
            conn.execute_batch(&format!("PRAGMA secure_delete = {secure}"))?;
        }
    }
    conn.execute(
        "INSERT INTO _meta (key, value) VALUES ('sync_wiped_made', ?1)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        [&done],
    )?;
    Ok(())
}

impl crate::db::Db {
    /// What a purge order took leaves no copy beside the file (da-qzrj9):
    /// the pre-migration snapshots go, as `db purge` removes them. The file
    /// is rewritten if it can be, another connection to it aside; what was
    /// freed was overwritten already ([`super::wipe`]). Owed until it succeeds
    /// (`_meta` `sync_after_wipe`, set in the wipe's transaction), so a
    /// failure or a kill after that commit is made good at the next open
    /// (da_9ro3w1bc).
    pub(crate) fn after_wipe(&self) -> Result<()> {
        for snapshot in self
            .path()
            .map(crate::migrations::pre_migration_backups)
            .unwrap_or_default()
        {
            std::fs::remove_file(&snapshot).map_err(|e| {
                DatumError::Other(format!("{} is not removed: {e}", snapshot.display()))
            })?;
        }
        // Each fails only while another connection holds the file, and the
        // purge stands: SQLite checkpoints at the last close.
        let _ = self.conn.execute_batch("VACUUM");
        let _ = self
            .conn
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
        self.conn
            .execute("DELETE FROM _meta WHERE key = 'sync_after_wipe'", [])?;
        Ok(())
    }

    /// [`Db::after_wipe`] where a purge left it owed. At open: a failure
    /// is said on stderr and leaves it owed for the next, and the command
    /// goes on.
    pub(crate) fn after_wipe_owed(&self) {
        let owed = self.conn.query_row(
            "SELECT 1 FROM _meta WHERE key = 'sync_after_wipe'",
            [],
            |_| Ok(()),
        );
        if let Err(e) = owed.map(|()| self.after_wipe()).unwrap_or(Ok(())) {
            eprintln!("a purge left a copy of what it took: {e} (tried again at the next open)");
        }
    }
}
