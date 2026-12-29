//! Migration bodies for schema versions 80 → 90 — the current era.
//!
//! New migrations land here. When `CURRENT_SCHEMA_VERSION` crosses 90,
//! start `v91_v100.rs` rather than growing this file.

use rusqlite::{Connection, OptionalExtension};

use super::support::{has_column, table_exists};

use crate::db::ATTACHMENT_FIELD;
use crate::error::{DatumError, Result};

/// da-52vdj: the sync floor each peer said in its handshake, beside its
/// schema, so a copy says which of two across a floor must update. Local.
pub(super) fn m80_to_81_peer_floor(conn: &Connection) -> Result<()> {
    if table_exists(conn, "sync_peers")? && !has_column(conn, "sync_peers", "floor")? {
        conn.execute_batch("ALTER TABLE sync_peers ADD COLUMN floor INTEGER;")?;
    }
    Ok(())
}

/// Reverse v80→v81: the floors go, read again at each peer's next handshake.
pub(super) fn down_81_to_80_peer_floor(conn: &Connection) -> Result<()> {
    if table_exists(conn, "sync_peers")? && has_column(conn, "sync_peers", "floor")? {
        conn.execute_batch("ALTER TABLE sync_peers DROP COLUMN floor;")?;
    }
    Ok(())
}

/// da-7z5i9: `dayview --digests`' kept days and the triggers that say which
/// a write reached (`dayview_kept.sql`), laid empty. Local and derived.
pub(super) fn m81_to_82_dayview_kept(conn: &Connection) -> Result<()> {
    if table_exists(conn, "entries")? && table_exists(conn, "integrity_warnings")? {
        conn.execute_batch(crate::db::DAYVIEW_KEPT_SQL)?;
    }
    Ok(())
}

/// Reverse v81→v82: a v81 build draws every day it checks.
pub(super) fn down_82_to_81_dayview_kept(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "DROP TRIGGER IF EXISTS dayview_kept_insert;
         DROP TRIGGER IF EXISTS dayview_kept_update;
         DROP TRIGGER IF EXISTS dayview_kept_delete;
         DROP TRIGGER IF EXISTS dayview_kept_warning_insert;
         DROP TRIGGER IF EXISTS dayview_kept_warning_update;
         DROP TRIGGER IF EXISTS dayview_kept_warning_delete;
         DROP TABLE IF EXISTS dayview_kept;
         DROP TABLE IF EXISTS dayview_kept_dirty;",
    )?;
    Ok(())
}

/// da-wgf4a: `attachment` is reserved for images kept by their hash, the
/// entries `attachment:<sha256>`, as `setting` was (v71). Nothing moves; a
/// database with life data logged under `attachment` is refused rather than
/// having that data hidden from every surface and its field made unwritable.
pub(super) fn m82_to_83_attachment_is_reserved(conn: &Connection) -> Result<()> {
    if !table_exists(conn, "entries")? {
        return Ok(());
    }
    let clashing: i64 = conn.query_row(
        "SELECT COUNT(*) FROM entries WHERE field = ?1 AND deleted_at IS NULL
           AND slug IS NOT ?1 || ':' || json_extract(data, '$.name')",
        [ATTACHMENT_FIELD],
        |row| row.get(0),
    )?;
    if clashing > 0 {
        return Err(DatumError::Other(format!(
            "cannot reserve `{ATTACHMENT_FIELD}` for kept images: this database has \
             {clashing} entr{} of a field named `{ATTACHMENT_FIELD}`. Rename that field \
             with an older datum first; nothing was changed.",
            if clashing == 1 { "y" } else { "ies" }
        )));
    }
    Ok(())
}

/// Reverse v82→v83. The `attachment:<sha256>` entries stay: to a v82 binary
/// they are plain logs of a field named `attachment`.
pub(super) fn down_83_to_82_attachment_is_reserved(_conn: &Connection) -> Result<()> {
    Ok(())
}

/// da-oklbf: a spec stores no alias list, and a line's first word reads a
/// field's and a state's word live from the specs. `spec_alias_names`, the
/// stored names by spec, goes, and `spec_states`, each listed state by its
/// spec, is laid and filled. The stored lists are dropped by
/// [`crate::db::Db`] as it opens, as signed edits every copy folds alike,
/// which a migration has no key to sign: this marks the file as holding
/// specs from before (`_meta` `derived_aliases`), as v73 did for its keys.
pub(super) fn m83_to_84_no_derived_aliases(conn: &Connection) -> Result<()> {
    conn.execute_batch(DROP_SPEC_ALIAS_NAMES)?;
    if table_exists(conn, "entries")? {
        crate::db::fill_spec_states(conn)?;
        conn.execute_batch(
            "INSERT OR REPLACE INTO _meta (key, value) VALUES ('derived_aliases', 'stored');",
        )?;
    }
    Ok(())
}

/// Reverse v83→v84: `spec_states` goes and `spec_alias_names` is laid and
/// filled again from what the specs still store, which a dropped list no
/// longer gives: a v83 build then reads a field's own word alone.
pub(super) fn down_84_to_83_no_derived_aliases(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "DROP TRIGGER IF EXISTS spec_states_insert;
         DROP TRIGGER IF EXISTS spec_states_update;
         DROP TRIGGER IF EXISTS spec_states_delete;
         DROP TABLE IF EXISTS spec_states;",
    )?;
    if table_exists(conn, "entries")? {
        conn.execute_batch("DELETE FROM _meta WHERE key = 'derived_aliases';")?;
        super::v61_v70::fill_spec_alias_names(conn)?;
    }
    Ok(())
}

const DROP_SPEC_ALIAS_NAMES: &str = "DROP TRIGGER IF EXISTS spec_alias_names_insert;
     DROP TRIGGER IF EXISTS spec_alias_names_update;
     DROP TRIGGER IF EXISTS spec_alias_names_delete;
     DROP TABLE IF EXISTS spec_alias_names;";

/// da-zi3ix: the sync vault's `vault_seen`, laid empty. Local: a copy that
/// lacks it reads the vault's every bundle again.
pub(super) fn m84_to_85_vault_seen(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS vault_seen
            (name TEXT NOT NULL PRIMARY KEY, covers TEXT NOT NULL, waits TEXT);",
    )?;
    Ok(())
}

/// Reverse v84→v85: what this copy read of the vault is forgotten.
pub(super) fn down_85_to_84_vault_seen(conn: &Connection) -> Result<()> {
    conn.execute_batch("DROP TABLE IF EXISTS vault_seen;")?;
    Ok(())
}

/// da-ub1p8: `purge_floors`, a purge's taken seqs as one purge floor per endpoint,
/// laid empty. Local: the stub rows a copy holds stay rows until they
/// collapse into it.
pub(super) fn m85_to_86_purge_floors(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS purge_floors
            (endpoint TEXT NOT NULL PRIMARY KEY, seq INTEGER NOT NULL,
             settled INTEGER NOT NULL DEFAULT 0);",
    )?;
    Ok(())
}

/// Reverse v85→v86: each purge floor goes back to a stub row per seq it covers,
/// as a v85 build holds them, so no seq it speaks for opens a gap.
pub(super) fn down_86_to_85_purge_floors(conn: &Connection) -> Result<()> {
    if table_exists(conn, "purge_floors")? {
        conn.execute_batch(
            "WITH RECURSIVE s(endpoint, n, top, settled) AS (
                 SELECT endpoint, 1, seq, settled FROM purge_floors WHERE seq > 0
                 UNION ALL SELECT endpoint, n + 1, top, settled FROM s WHERE n < top)
             INSERT OR IGNORE INTO ops (endpoint, seq, hlc, hid, slug, kind, applied, body)
             SELECT endpoint, n, CASE WHEN n <= settled THEN 'floor' ELSE '' END,
                    '~purged', '', 'purged', 3, '' FROM s;
             DROP TABLE purge_floors;",
        )?;
    }
    Ok(())
}

/// da-nfzam: `sync_forks`, laid empty. A copy that held two ops at one seq
/// before it kept the first alone, so it has none to lay.
pub(super) fn m86_to_87_sync_forks(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS sync_forks
            (endpoint TEXT NOT NULL, seq INTEGER NOT NULL, body TEXT NOT NULL,
             PRIMARY KEY (endpoint, seq));",
    )?;
    Ok(())
}

/// Reverse v86→v87: the second ops go, and each copy keeps the op it had.
pub(super) fn down_87_to_86_sync_forks(conn: &Connection) -> Result<()> {
    conn.execute_batch("DROP TABLE IF EXISTS sync_forks;")?;
    Ok(())
}

/// `modify_time_ms` in integer arithmetic alone (da-gnaow1t0): the whole
/// seconds of `modify_time` with its fraction cut out, ×1000, plus the
/// fraction's first three digits. schema.sql spells it byte for byte.
pub(super) const MODIFY_TIME_MS_INT: &str =
    "(unixepoch(substr(modify_time, 1, instr(modify_time || '.', '.') - 1)
        || ltrim(substr(modify_time, instr(modify_time || '.', '.') + 1), '0123456789')) * 1000
        + CAST(substr(substr(modify_time, instr(modify_time || '.', '.') + 1,
        (length(modify_time) - instr(modify_time || '.', '.')
        - length(ltrim(substr(modify_time, instr(modify_time || '.', '.') + 1), '0123456789'))))
        || '00', 1, 3) AS INTEGER))";

/// Swap `modify_time_ms`'s expression `from` → `to` in the stored `entries`
/// DDL and build its index again. The column is VIRTUAL, so no row holds
/// it: only the index does, which the REINDEX writes under the new one.
fn swap_modify_time_ms(conn: &Connection, from: &str, to: &str) -> Result<()> {
    let sql: Option<String> = conn
        .query_row(
            "SELECT sql FROM sqlite_schema WHERE type = 'table' AND name = 'entries'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    let Some(sql) = sql.filter(|s| s.contains(from)) else {
        return Ok(());
    };
    let v: i64 = conn.query_row("PRAGMA schema_version", [], |r| r.get(0))?;
    conn.execute_batch("PRAGMA writable_schema = 1;")?;
    conn.execute(
        "UPDATE sqlite_schema SET sql = ?1 WHERE type = 'table' AND name = 'entries'",
        [sql.replace(from, to)],
    )?;
    conn.execute_batch(&format!(
        "PRAGMA schema_version = {}; PRAGMA writable_schema = 0;",
        v + 1
    ))?;
    if conn
        .query_row(
            "SELECT 1 FROM sqlite_schema WHERE name = 'entries_modify_time_ms'",
            [],
            |_| Ok(()),
        )
        .optional()?
        .is_some()
    {
        conn.execute_batch("REINDEX entries_modify_time_ms;")?;
    }
    Ok(())
}

/// da-gnaow1t0: `modify_time_ms` went through a float, which SQLite builds
/// rounded differently (`…05.999696599` was 1780617005999 under one and
/// …006000 under another), so an index one build wrote read as missing rows
/// to the next. Local: the column is derived and never synced.
pub(super) fn m87_to_88_modify_time_ms_int(conn: &Connection) -> Result<()> {
    swap_modify_time_ms(
        conn,
        super::v21_v30::MODIFY_TIME_MS_EXPR,
        MODIFY_TIME_MS_INT,
    )
}

/// Reverse v87→v88: the float expression again.
pub(super) fn down_88_to_87_modify_time_ms_int(conn: &Connection) -> Result<()> {
    swap_modify_time_ms(
        conn,
        MODIFY_TIME_MS_INT,
        super::v21_v30::MODIFY_TIME_MS_EXPR,
    )
}

/// A migration that changes no table, both ways nothing: v88→v89 raises the
/// sync floor alone (da_9p5pq5yl), as the fold admits sessions, and v90→v91
/// (da_yxjrlgek), as it admits an account's device in full.
pub(super) fn no_change(_: &Connection) -> Result<()> {
    Ok(())
}

/// da_lgraujlz: when each peer's version was read, at a handshake or from a
/// vault bundle, so a later read, or an entry op it signed since, clears a
/// floor's warning exactly. Local.
pub(super) fn m89_to_90_peer_version_at(conn: &Connection) -> Result<()> {
    if table_exists(conn, "sync_peers")? && !has_column(conn, "sync_peers", "version_at")? {
        conn.execute_batch("ALTER TABLE sync_peers ADD COLUMN version_at TEXT;")?;
    }
    Ok(())
}

/// Reverse v89→v90: the times go, and each version stands as read.
pub(super) fn down_90_to_89_peer_version_at(conn: &Connection) -> Result<()> {
    if table_exists(conn, "sync_peers")? && has_column(conn, "sync_peers", "version_at")? {
        conn.execute_batch("ALTER TABLE sync_peers DROP COLUMN version_at;")?;
    }
    Ok(())
}
