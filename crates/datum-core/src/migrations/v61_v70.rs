//! Migration bodies for schema versions 60 → 70.

use rusqlite::Connection;

use super::support::{has_column, table_exists};

use crate::error::Result;

/// da-2vgj1: the listing orders by `occur_time ?? create_time`, so a
/// timeless row sits at its create time; these keep `tail` / `head` an
/// index walk, bare and with a field named. Local: an index never syncs.
pub(super) fn m60_to_61_hybrid_indexes(conn: &Connection) -> Result<()> {
    if table_exists(conn, "entries")? {
        conn.execute_batch(
            "CREATE INDEX IF NOT EXISTS entries_hybrid
                 ON entries (COALESCE(occur_time, create_time), slug)
                 WHERE deleted_at IS NULL;
             CREATE INDEX IF NOT EXISTS entries_live_field_hybrid
                 ON entries (field, COALESCE(occur_time, create_time), slug)
                 WHERE deleted_at IS NULL;",
        )?;
    }
    Ok(())
}

/// Reverse v60→v61.
pub(super) fn down_61_to_60_hybrid_indexes(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "DROP INDEX IF EXISTS entries_hybrid; DROP INDEX IF EXISTS entries_live_field_hybrid;",
    )?;
    Ok(())
}

/// da-qctsr: every command's first write runs `DELETE FROM undo_actions
/// WHERE undone = 1`, which scanned every action this copy ever made.
pub(super) fn m61_to_62_undo_undone_index(conn: &Connection) -> Result<()> {
    if table_exists(conn, "undo_actions")? {
        conn.execute_batch(
            "CREATE INDEX IF NOT EXISTS undo_actions_undone
                 ON undo_actions(id) WHERE undone = 1;",
        )?;
    }
    Ok(())
}

/// Reverse v61→v62.
pub(super) fn down_62_to_61_undo_undone_index(conn: &Connection) -> Result<()> {
    conn.execute_batch("DROP INDEX IF EXISTS undo_actions_undone;")?;
    Ok(())
}

/// da-ulu8f: `spec_alias_names`, every derived alias name by the spec row
/// carrying it, so the first word of a command is looked up by name and
/// not by reading every spec. Local: derived from the `spec` rows. The
/// v83→v84 migration drops it again, as no spec stores a list (da-oklbf).
pub(super) fn m62_to_63_spec_alias_names(conn: &Connection) -> Result<()> {
    if table_exists(conn, "entries")? {
        fill_spec_alias_names(conn)?;
    }
    Ok(())
}

/// Lay down `spec_alias_names` (its DDL as it was, `spec_alias_names.sql`)
/// and fill it from every `spec` row's stored `derived_aliases`.
pub(super) fn fill_spec_alias_names(conn: &Connection) -> Result<()> {
    conn.execute_batch(include_str!("spec_alias_names.sql"))?;
    conn.execute_batch(
        "DELETE FROM spec_alias_names;
         INSERT OR IGNORE INTO spec_alias_names
         SELECT json_extract(e.data, a.fullkey || '.state') AS name, e.rowid
           FROM entries e,
                json_each(CASE WHEN json_valid(e.data) THEN e.data END, '$.derived_aliases') a
          WHERE e.field = 'spec' AND name IS NOT NULL;",
    )?;
    Ok(())
}

/// Reverse v62→v63.
pub(super) fn down_63_to_62_spec_alias_names(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "DROP TRIGGER IF EXISTS spec_alias_names_insert;
         DROP TRIGGER IF EXISTS spec_alias_names_update;
         DROP TRIGGER IF EXISTS spec_alias_names_delete;
         DROP TABLE IF EXISTS spec_alias_names;",
    )?;
    Ok(())
}

/// da-ueb4p: whether a session's failure came before it reached the peer,
/// so `sync status` says a member that is not up is `offline`, not `error`.
pub(super) fn m63_to_64_sync_peer_offline(conn: &Connection) -> Result<()> {
    if table_exists(conn, "sync_peers")? && !has_column(conn, "sync_peers", "last_error_offline")? {
        conn.execute_batch(
            "ALTER TABLE sync_peers ADD COLUMN last_error_offline INTEGER NOT NULL DEFAULT 0;",
        )?;
    }
    Ok(())
}

/// Reverse v63→v64. Local: an offline failure reads as an error again.
pub(super) fn down_64_to_63_sync_peer_offline(conn: &Connection) -> Result<()> {
    if has_column(conn, "sync_peers", "last_error_offline")? {
        conn.execute_batch("ALTER TABLE sync_peers DROP COLUMN last_error_offline;")?;
    }
    Ok(())
}

/// da-38obu: `entries_spec_templates`, the spec rows whose field is a
/// template, so a field one covers finds it without reading every spec.
pub(super) fn m64_to_65_spec_templates_index(conn: &Connection) -> Result<()> {
    if table_exists(conn, "entries")? {
        conn.execute_batch(
            "CREATE INDEX IF NOT EXISTS entries_spec_templates
                 ON entries (slug) WHERE field = 'spec' AND slug GLOB '*%*%*';",
        )?;
    }
    Ok(())
}

/// Reverse v64→v65.
pub(super) fn down_65_to_64_spec_templates_index(conn: &Connection) -> Result<()> {
    conn.execute_batch("DROP INDEX IF EXISTS entries_spec_templates;")?;
    Ok(())
}

/// da-e853a: `entries_field_blocks`, the rows a state read looks ahead
/// through for a block still running at its instant. Without it the
/// lookahead walked every later row of a field with no later block, so a
/// past dayview cost by its distance from now.
pub(super) fn m65_to_66_field_blocks_index(conn: &Connection) -> Result<()> {
    if table_exists(conn, "entries")? {
        conn.execute_batch(
            "CREATE INDEX IF NOT EXISTS entries_field_blocks
                 ON entries (field, occur_time, slug)
                 WHERE occur_time IS NOT NULL AND deleted_at IS NULL AND superseded_by IS NULL
                   AND dur IS NOT NULL
                   AND NOT (verb = 'point' AND (state IS NULL OR state = 'true'));",
        )?;
    }
    Ok(())
}

/// Reverse v65→v66.
pub(super) fn down_66_to_65_field_blocks_index(conn: &Connection) -> Result<()> {
    conn.execute_batch("DROP INDEX IF EXISTS entries_field_blocks;")?;
    Ok(())
}

/// da-0c2ne: a refusal is a sync notice, not an integrity warning. Each
/// endpoint's `sync_unauthorised` rows become its one `refused` notice —
/// pending if one was, acked if all were settled — and leave
/// `integrity_warnings`, which holds timeline problems alone. Announced:
/// `check` showed them already. The label is the id's head; `sync status`
/// names a member by its own.
pub(super) fn m66_to_67_refusals_are_notices(conn: &Connection) -> Result<()> {
    if !table_exists(conn, "integrity_warnings")? {
        return Ok(());
    }
    if table_exists(conn, "sync_notices")? {
        conn.execute_batch(
            "INSERT OR IGNORE INTO sync_notices (subject, kind, label, at, via, announced, acked)
             SELECT 'refused:' || ep, 'refused', substr(ep, 1, 10),
                    coalesce(substr(hlc, 1, instr(hlc || '/', '/') - 1), detected_at),
                    coalesce(why, ''), 1, settled
             FROM (SELECT substr(op, 1, instr(op, '/') - 1) AS ep, hlc, why, detected_at,
                          resolution IS NOT NULL AS settled
                   FROM (SELECT json_extract(local_entry, '$.extra_metadata.sync_op.op') AS op,
                                json_extract(local_entry, '$.extra_metadata.sync_op.hlc') AS hlc,
                                json_extract(local_entry, '$.extra_metadata.sync_op.refused') AS why,
                                detected_at, resolution
                         FROM integrity_warnings WHERE kind = 'sync_unauthorised'))
             WHERE ep != ''
             ORDER BY settled, hlc;",
        )?;
    }
    conn.execute_batch("DELETE FROM integrity_warnings WHERE kind = 'sync_unauthorised';")?;
    Ok(())
}

/// Reverse v66→v67. The notices stay notices: a build before it reads
/// them as notices of a kind it does not know, and files a new warning at
/// the endpoint's next refused op.
pub(super) fn down_67_to_66_refusals_are_notices(_conn: &Connection) -> Result<()> {
    Ok(())
}

/// da-4be5x: `sync_state_hashes`, the verify's state hash kept until an
/// entry changes, and the triggers on `entries` that forget it.
pub(super) fn m67_to_68_sync_state_hashes(conn: &Connection) -> Result<()> {
    if table_exists(conn, "entries")? {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS sync_state_hashes (
                 key     TEXT NOT NULL PRIMARY KEY,
                 hash    TEXT NOT NULL,
                 per_key TEXT NOT NULL
             );
             CREATE TRIGGER IF NOT EXISTS sync_state_hashes_insert AFTER INSERT ON entries BEGIN
                 DELETE FROM sync_state_hashes;
             END;
             CREATE TRIGGER IF NOT EXISTS sync_state_hashes_update AFTER UPDATE ON entries BEGIN
                 DELETE FROM sync_state_hashes;
             END;
             CREATE TRIGGER IF NOT EXISTS sync_state_hashes_delete AFTER DELETE ON entries BEGIN
                 DELETE FROM sync_state_hashes;
             END;",
        )?;
    }
    Ok(())
}

/// Reverse v67→v68.
pub(super) fn down_68_to_67_sync_state_hashes(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "DROP TRIGGER IF EXISTS sync_state_hashes_insert;
         DROP TRIGGER IF EXISTS sync_state_hashes_update;
         DROP TRIGGER IF EXISTS sync_state_hashes_delete;
         DROP TABLE IF EXISTS sync_state_hashes;",
    )?;
    Ok(())
}

/// da-06jxa: a create-time id puts its `c` after the time. The rows are
/// rewritten by [`crate::db::Db`] as it opens, as signed edits every copy
/// folds alike, which a migration has no key to sign: this marks the file
/// as holding ids from before (`_meta` `create_time_ids`).
pub(super) fn m68_to_69_create_time_ids(conn: &Connection) -> Result<()> {
    if table_exists(conn, "entries")? {
        conn.execute_batch(
            "INSERT OR REPLACE INTO _meta (key, value) VALUES ('create_time_ids', 'c_before');",
        )?;
    }
    Ok(())
}

/// Reverse v68→v69. An id already rewritten stays so: a build before it
/// reads it as `datum check`'s slug drift, which `--fix` derives again.
pub(super) fn down_69_to_68_create_time_ids(conn: &Connection) -> Result<()> {
    conn.execute_batch("DELETE FROM _meta WHERE key = 'create_time_ids';")?;
    Ok(())
}

/// da-9ln3s: the summed state hash kept as rows change — each row's part,
/// the rows a write touched since, the sum per filter — and the triggers on
/// `entries` that name the rows. The first verify after it reads every row.
pub(super) fn m69_to_70_sync_row_hashes(conn: &Connection) -> Result<()> {
    if table_exists(conn, "entries")? {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS sync_row_hashes (
                 hid     TEXT NOT NULL PRIMARY KEY,
                 hash    TEXT NOT NULL,
                 belongs TEXT
             );
             CREATE TABLE IF NOT EXISTS sync_rows_changed (
                 hid TEXT NOT NULL PRIMARY KEY
             );
             CREATE TABLE IF NOT EXISTS sync_state_sums (
                 key TEXT NOT NULL PRIMARY KEY,
                 sum TEXT NOT NULL
             );
             CREATE TRIGGER IF NOT EXISTS sync_rows_changed_insert AFTER INSERT ON entries BEGIN
                 INSERT OR IGNORE INTO sync_rows_changed (hid) VALUES (NEW.hid);
             END;
             CREATE TRIGGER IF NOT EXISTS sync_rows_changed_update AFTER UPDATE ON entries BEGIN
                 INSERT OR IGNORE INTO sync_rows_changed (hid) VALUES (OLD.hid), (NEW.hid);
             END;
             CREATE TRIGGER IF NOT EXISTS sync_rows_changed_delete AFTER DELETE ON entries BEGIN
                 INSERT OR IGNORE INTO sync_rows_changed (hid) VALUES (OLD.hid);
             END;",
        )?;
    }
    Ok(())
}

/// Reverse v69→v70.
pub(super) fn down_70_to_69_sync_row_hashes(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "DROP TRIGGER IF EXISTS sync_rows_changed_insert;
         DROP TRIGGER IF EXISTS sync_rows_changed_update;
         DROP TRIGGER IF EXISTS sync_rows_changed_delete;
         DROP TABLE IF EXISTS sync_row_hashes;
         DROP TABLE IF EXISTS sync_rows_changed;
         DROP TABLE IF EXISTS sync_state_sums;
         DELETE FROM _meta WHERE key = 'sync_row_hashes';",
    )?;
    Ok(())
}
