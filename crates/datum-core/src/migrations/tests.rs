//! Tests for the migration registry, the runner and the snapshot path.
//!
//! Per-step round-trip coverage lives in `tests/migration_roundtrip.rs`;
//! the whole-chain walk lives in `tests/migration_chain.rs`.

use super::engine::{claim_backup_path, fill_snapshot, is_claimed, name_whole};
use super::support::has_column;
use super::*;
use crate::db::Db;
use crate::error::DatumError;
use crate::time::now_timestamp;
use jiff::SignedDuration;

#[test]
fn fresh_db_stamps_current_schema_version() {
    let db = Db::open_in_memory().unwrap();
    assert_eq!(
        read_schema_version(db.conn()).unwrap(),
        Some(CURRENT_SCHEMA_VERSION)
    );
}

/// Each sync floor names a migration, in the order they run (da-ryhmi).
#[test]
fn sync_floors_name_migrations_in_order() {
    assert!(
        SYNC_FLOORS.windows(2).all(|w| w[0] < w[1]),
        "{SYNC_FLOORS:?}"
    );
    for floor in SYNC_FLOORS {
        assert!(
            MIGRATIONS.iter().any(|m| m.to == *floor),
            "no migration to {floor}"
        );
    }
}

/// A floor appended here bumps the minor version with it (da-ec8y8): the
/// workspace's minor is the number of floors, so the build that first
/// syncs with no copy below a floor names a version of its own, and the
/// kept release of it (release/kept-tags.sh) its tag.
#[test]
fn the_minor_version_counts_the_sync_floors() {
    let minor: usize = env!("CARGO_PKG_VERSION_MINOR").parse().unwrap();
    assert_eq!(
        minor,
        SYNC_FLOORS.len(),
        "SYNC_FLOORS holds {} floors: [workspace.package] version in Cargo.toml is {}.{}.0-{}",
        SYNC_FLOORS.len(),
        env!("CARGO_PKG_VERSION_MAJOR"),
        SYNC_FLOORS.len(),
        env!("CARGO_PKG_VERSION_PRE"),
    );
}

/// da-bq31: fresh `Db::open_in_memory` must materialize exactly the
/// shape declared in `schema.sql` — no extra indexes from migration
/// rebuilds, no missing tables. Locks down the new migrate() flow
/// (schema.sql runs once, at the end) so any drift between the
/// migration registry and schema.sql is caught at test time.
#[test]
fn fresh_db_matches_schema_sql_shape() {
    let db = Db::open_in_memory().unwrap();

    let mut tables: Vec<String> = db
        .conn()
        .prepare(
            "SELECT name FROM sqlite_master \
             WHERE type='table' AND name NOT LIKE 'sqlite_%' \
             ORDER BY name",
        )
        .unwrap()
        .query_map([], |row| row.get::<_, String>(0))
        .unwrap()
        .collect::<rusqlite::Result<Vec<_>>>()
        .unwrap();
    tables.sort();
    let expected_tables = vec![
        "_meta",
        "check_changes",
        "check_kept",
        "dayview_kept",
        "dayview_kept_dirty",
        "entries",
        "entry_history",
        "integrity_warnings",
        "last_docs",
        "ops",
        "purge_floors",
        "spec_states",
        "stats_cache",
        "stats_cache_days",
        "stats_cache_dirty",
        "stats_cache_through",
        "sync_caught_up",
        "sync_forks",
        "sync_local",
        "sync_notices",
        "sync_peers",
        "sync_row_hashes",
        "sync_rows_changed",
        "sync_state_hashes",
        "sync_state_sums",
        "sync_uncovered",
        "undo_actions",
        "vault_seen",
    ];
    assert_eq!(tables, expected_tables);

    let mut indexes: Vec<String> = db
        .conn()
        .prepare(
            "SELECT name FROM sqlite_master \
             WHERE type='index' AND name NOT LIKE 'sqlite_%' \
             ORDER BY name",
        )
        .unwrap()
        .query_map([], |row| row.get::<_, String>(0))
        .unwrap()
        .collect::<rusqlite::Result<Vec<_>>>()
        .unwrap();
    indexes.sort();
    let expected_indexes = vec![
        "entries_asserted_base",
        "entries_at",
        "entries_conflicts",
        "entries_content_hash",
        "entries_field_at",
        "entries_field_at_unique",
        "entries_field_blocks",
        "entries_field_deciding",
        "entries_field_state",
        "entries_field_states",
        "entries_field_structure",
        "entries_hybrid",
        "entries_id_structure",
        "entries_live_field_at",
        "entries_live_field_hybrid",
        "entries_modify_time_ms",
        "entries_slug",
        "entries_slug_lookup",
        "entries_spec_templates",
        "entries_superseded_by",
        "entries_verb",
        "entries_zoned",
        "entry_history_action",
        "entry_history_change_kind",
        "entry_history_entry",
        "integrity_warnings_hid",
        "integrity_warnings_pending",
        "integrity_warnings_slug",
        "ops_held",
        "ops_hid",
        "ops_hlc",
        "ops_slug",
        "spec_states_spec",
        "undo_actions_undone",
    ];
    assert_eq!(indexes, expected_indexes);
}

#[test]
fn opening_db_with_newer_schema_version_errors() {
    let db = Db::open_in_memory().unwrap();
    // Force _meta.schema_version above what this binary supports.
    set_schema_version(db.conn(), CURRENT_SCHEMA_VERSION + 5).unwrap();
    drop(db);

    // Re-running migrate_to_current directly (Db::open_in_memory would
    // lose state) emulates what Db::migrate does on a file-backed DB.
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    set_schema_version(&conn, CURRENT_SCHEMA_VERSION + 1).unwrap();
    let err = migrate_to_current(&conn).unwrap_err();
    assert!(
        matches!(err, DatumError::IncompatibleSchema(_)),
        "expected IncompatibleSchema, got {err:?}"
    );
}

#[test]
fn apply_migrations_runs_registered_steps_in_order() {
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    ensure_meta_table(&conn).unwrap();
    set_schema_version(&conn, 1).unwrap();

    fn m1_to_2(conn: &Connection) -> Result<()> {
        conn.execute_batch("CREATE TABLE IF NOT EXISTS synth_v2 (x INTEGER);")?;
        Ok(())
    }
    fn m2_to_3(conn: &Connection) -> Result<()> {
        conn.execute_batch("CREATE TABLE IF NOT EXISTS synth_v3 (y INTEGER);")?;
        Ok(())
    }
    fn noop_down(_: &Connection) -> Result<()> {
        Ok(())
    }
    let migrations = &[
        Migration {
            from: 1,
            to: 2,
            summary: "v2 table",
            apply: m1_to_2,
            down: noop_down,
        },
        Migration {
            from: 2,
            to: 3,
            summary: "v3 table",
            apply: m2_to_3,
            down: noop_down,
        },
    ];
    let applied = apply_migrations(&conn, migrations, 1, 3).unwrap();
    assert_eq!(applied.len(), 2);
    assert_eq!(read_schema_version(&conn).unwrap(), Some(3));
    // Both migrated tables exist.
    let n: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE name IN ('synth_v2','synth_v3')",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(n, 2);
}

#[test]
fn apply_migrations_errors_when_no_path_exists() {
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    ensure_meta_table(&conn).unwrap();
    set_schema_version(&conn, 1).unwrap();
    let err = apply_migrations(&conn, &[], 1, 2).unwrap_err();
    assert!(
        matches!(err, DatumError::IncompatibleSchema(_)),
        "expected IncompatibleSchema for missing migration path, got {err:?}"
    );
}

#[test]
fn migrate_advances_schema_version() {
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    ensure_meta_table(&conn).unwrap();
    set_schema_version(&conn, 1).unwrap();

    fn m1_to_2(c: &Connection) -> Result<()> {
        c.execute_batch("CREATE TABLE IF NOT EXISTS t2 (x INTEGER);")?;
        Ok(())
    }
    fn m2_to_3(c: &Connection) -> Result<()> {
        c.execute_batch("CREATE TABLE IF NOT EXISTS t3 (x INTEGER);")?;
        Ok(())
    }
    fn noop_down(_: &Connection) -> Result<()> {
        Ok(())
    }
    let migrations = &[
        Migration {
            from: 1,
            to: 2,
            summary: "add t2",
            apply: m1_to_2,
            down: noop_down,
        },
        Migration {
            from: 2,
            to: 3,
            summary: "add t3",
            apply: m2_to_3,
            down: noop_down,
        },
    ];

    apply_migrations(&conn, migrations, 1, 3).unwrap();
    assert_eq!(read_schema_version(&conn).unwrap(), Some(3));
}

#[test]
fn migrate_runs_pending_only() {
    // DB already at v2; only v2→v3 and v3→v4 should run. The v1→v2 step
    // must NOT be re-executed.
    fn m1_to_2(c: &Connection) -> Result<()> {
        c.execute_batch("CREATE TABLE IF NOT EXISTS ran_1_2 (x INTEGER);")?;
        Ok(())
    }
    fn m2_to_3(c: &Connection) -> Result<()> {
        c.execute_batch("CREATE TABLE IF NOT EXISTS ran_2_3 (x INTEGER);")?;
        Ok(())
    }
    fn m3_to_4(c: &Connection) -> Result<()> {
        c.execute_batch("CREATE TABLE IF NOT EXISTS ran_3_4 (x INTEGER);")?;
        Ok(())
    }
    fn noop_down(_: &Connection) -> Result<()> {
        Ok(())
    }
    let migrations = &[
        Migration {
            from: 1,
            to: 2,
            summary: "m12",
            apply: m1_to_2,
            down: noop_down,
        },
        Migration {
            from: 2,
            to: 3,
            summary: "m23",
            apply: m2_to_3,
            down: noop_down,
        },
        Migration {
            from: 3,
            to: 4,
            summary: "m34",
            apply: m3_to_4,
            down: noop_down,
        },
    ];

    let conn = rusqlite::Connection::open_in_memory().unwrap();
    ensure_meta_table(&conn).unwrap();
    set_schema_version(&conn, 2).unwrap();

    let applied = apply_migrations(&conn, migrations, 2, 4).unwrap();
    assert_eq!(applied.len(), 2, "only two steps should run");
    assert_eq!(read_schema_version(&conn).unwrap(), Some(4));

    fn table_exists(c: &Connection, name: &str) -> bool {
        c.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
            rusqlite::params![name],
            |row| row.get::<_, i64>(0).map(|n| n > 0),
        )
        .unwrap_or(false)
    }
    assert!(
        !table_exists(&conn, "ran_1_2"),
        "v1→v2 must NOT have re-run"
    );
    assert!(table_exists(&conn, "ran_2_3"), "v2→v3 should have run");
    assert!(table_exists(&conn, "ran_3_4"), "v3→v4 should have run");
}

#[test]
fn migrate_is_idempotent_on_already_current_db() {
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    ensure_meta_table(&conn).unwrap();
    set_schema_version(&conn, CURRENT_SCHEMA_VERSION).unwrap();

    let first = migrate_to_current(&conn).unwrap();
    assert!(first.is_empty(), "no migrations should run on a current DB");
    assert_eq!(
        read_schema_version(&conn).unwrap(),
        Some(CURRENT_SCHEMA_VERSION)
    );

    let second = migrate_to_current(&conn).unwrap();
    assert!(second.is_empty(), "second run remains a no-op");
    assert_eq!(
        read_schema_version(&conn).unwrap(),
        Some(CURRENT_SCHEMA_VERSION)
    );
}

#[test]
fn force_recreate_resets_schema_version_to_current() {
    let db = Db::open_in_memory().unwrap();
    // Seed _meta.version to something wrong, then force-recreate.
    set_schema_version(db.conn(), 99).unwrap();
    db.force_recreate_schema().unwrap();
    assert_eq!(
        read_schema_version(db.conn()).unwrap(),
        Some(CURRENT_SCHEMA_VERSION)
    );
}

/// da-nc8i1: a purged file holds none of what it held, as a deleted one
/// would not: no page of a dropped table stays in it or in its `-wal`. A
/// reader that keeps the `-wal` from being truncated is an error, and the
/// purge run again once it lets go finishes.
#[test]
fn force_recreate_leaves_no_old_page_in_the_file_or_its_wal() {
    const MARK: &str = "zebra-marker-77";
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("purged.db").to_string_lossy().to_string();
    let db = Db::open(&path).unwrap();
    db.conn()
        .execute_batch(&format!(
            "CREATE TABLE planted (x);
             WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 2000)
             INSERT INTO planted SELECT '{MARK}' FROM n;"
        ))
        .unwrap();
    let held = || -> usize {
        ["", "-wal"]
            .iter()
            .map(|ext| {
                let bytes = std::fs::read(format!("{path}{ext}")).unwrap_or_default();
                bytes
                    .windows(MARK.len())
                    .filter(|w| *w == MARK.as_bytes())
                    .count()
            })
            .sum()
    };
    assert!(held() >= 2000);

    let reader = rusqlite::Connection::open(&path).unwrap();
    reader
        .execute_batch("BEGIN; SELECT count(*) FROM planted;")
        .unwrap();
    db.conn().busy_timeout(std::time::Duration::ZERO).unwrap();
    let err = db.force_recreate_schema().unwrap_err().to_string();
    assert!(err.contains("run the purge again"), "{err}");
    assert!(held() > 0, "the reader's snapshot is still in the -wal");

    reader.execute_batch("COMMIT").unwrap();
    db.force_recreate_schema().unwrap();
    assert_eq!(held(), 0);
    assert_eq!(std::fs::metadata(format!("{path}-wal")).unwrap().len(), 0);
}

/// da-k3uqd: dropping a virtual table drops its shadow tables, which the
/// loop then reaches already gone; and a name with a `"` in it is quoted.
#[test]
fn force_recreate_drops_virtual_tables_and_quoted_names() {
    let db = Db::open_in_memory().unwrap();
    db.conn()
        .execute_batch(
            "CREATE VIRTUAL TABLE notes_fts USING fts5(body);
             CREATE TABLE \"we\"\"ird\" (x);",
        )
        .unwrap();
    let dropped = db.force_recreate_schema().unwrap();
    assert!(dropped.contains(&"notes_fts".to_string()));
    assert!(dropped.contains(&"notes_fts_data".to_string()));
    assert!(dropped.contains(&"we\"ird".to_string()));
    let left: i64 = db
        .conn()
        .query_row(
            "SELECT count(*) FROM sqlite_master \
             WHERE name LIKE 'notes_fts%' OR name = 'we\"ird'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(left, 0);
}

/// da-a7g: v17→v18 adds the `tags` column with default `'[]'` so existing
/// rows stay readable as having no tags.
#[test]
fn m17_to_18_adds_tags_column_with_default_empty_array() {
    // Build a v17-shape connection from scratch so the test exercises
    // the migration end-to-end. We avoid `ALTER TABLE DROP COLUMN` here
    // because it leaves a generated-column-style residue on some SQLite
    // builds when other generated columns reference table-wide state.
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    ensure_meta_table(&conn).unwrap();
    conn.execute_batch(
        "CREATE TABLE field_specs (
            field      TEXT NOT NULL PRIMARY KEY,
            spec_json  TEXT NOT NULL,
            kit_id     TEXT
         );",
    )
    .unwrap();
    conn.execute(
        "INSERT INTO field_specs (field, spec_json) VALUES (?1, ?2)",
        rusqlite::params![
            "legacy",
            r#"{"field":"legacy","default_verb":"occur","subfields":{}}"#,
        ],
    )
    .unwrap();
    set_schema_version(&conn, 17).unwrap();

    // Walk just this step: from v38 on the table is gone (da-lc26c).
    let applied = apply_migrations(&conn, MIGRATIONS, 17, 18).unwrap();
    assert!(applied.iter().any(|s| s.contains("v17→v18")));
    assert_eq!(read_schema_version(&conn).unwrap(), Some(18));

    let tags: String = conn
        .query_row(
            "SELECT tags FROM field_specs WHERE field = 'legacy'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(tags, "[]", "default tags JSON must be '[]' for legacy rows");

    // Re-running migrate_to_current is a no-op and doesn't error on the
    // already-present column.
    let step = MIGRATIONS.iter().find(|m| m.from == 17).unwrap();
    (step.apply)(&conn).unwrap();
}

/// da-0f8g: a MIGRATED `entry_history.raw_input` must end up nullable, not
/// just a freshly-created one.
///
/// The v31→v32 step drops the NOT NULL by rewriting the stored CREATE TABLE
/// text, and `swap_column_type` returns `None` when it finds nothing to
/// rewrite — which the caller turns into `Ok(())`. That silence is deliberate
/// (it keeps the migration idempotent against partial schemas) and it means a
/// mismatch here can never go red on its own. So assert the OUTCOME.
///
/// The padding matters and is the reason this test exists: `m3_to_4_entry_history`
/// writes `raw_input` with NINE spaces before the type, while schema.sql uses
/// seven. A matcher keyed to a particular width passes every fresh-database
/// test and silently no-ops on every real upgrade.
#[test]
fn migrated_entry_history_raw_input_is_nullable() {
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    ensure_meta_table(&conn).unwrap();
    // Byte-for-byte the shape m3_to_4_entry_history creates — nine spaces.
    conn.execute_batch(
        "CREATE TABLE entry_history (
            entry_hid         TEXT NOT NULL,
            version           INTEGER NOT NULL,
            snapshot          TEXT NOT NULL,
            modify_time       TEXT NOT NULL,
            raw_input         TEXT NOT NULL,
            alias_chain       TEXT,
            device_id         TEXT NOT NULL,
            change_kind       TEXT NOT NULL,
            PRIMARY KEY (entry_hid, version)
         );",
    )
    .unwrap();
    set_schema_version(&conn, 31).unwrap();

    migrate_to_current(&conn).unwrap();

    let sql: String = conn
        .query_row(
            "SELECT sql FROM sqlite_schema WHERE type='table' AND name='entry_history'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let clause = sql
        .lines()
        .find(|l| l.trim_start().starts_with("raw_input"))
        .expect("entry_history should still declare raw_input");
    assert!(
        !clause.contains("NOT NULL"),
        "migrated entry_history.raw_input is still NOT NULL: {clause:?}"
    );

    // And prove it in behaviour, not only in the schema text: a NULL insert
    // must succeed. The stored CREATE TABLE and the enforced constraint are
    // two different things — rewriting the text without bumping
    // schema_version leaves the old constraint live on the connection.
    conn.execute(
        "INSERT INTO entry_history
           (entry_hid, version, snapshot, modify_time, raw_input, client_id, change_kind)
         VALUES ('h1', 1, '{}', '2026-01-01T00:00:00Z', NULL, 'dev', 'create')",
        [],
    )
    .expect("a migrated entry_history must accept a NULL raw_input");
}

/// da-2zd: v18→v19 adds the nullable `render_json` column. Existing
/// rows stay readable as having no render override (NULL = visible
/// everywhere).
#[test]
fn m18_to_19_adds_render_json_column_nullable() {
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    ensure_meta_table(&conn).unwrap();
    // Build a v18-shape field_specs from scratch (no render_json column).
    conn.execute_batch(
        "CREATE TABLE field_specs (
            field      TEXT NOT NULL PRIMARY KEY,
            spec_json  TEXT NOT NULL,
            kit_id     TEXT,
            tags       TEXT NOT NULL DEFAULT '[]'
         );",
    )
    .unwrap();
    conn.execute(
        "INSERT INTO field_specs (field, spec_json) VALUES (?1, ?2)",
        rusqlite::params![
            "legacy",
            r#"{"field":"legacy","default_verb":"occur","subfields":{}}"#,
        ],
    )
    .unwrap();
    set_schema_version(&conn, 18).unwrap();

    // Walk just this step: from v38 on the table is gone (da-lc26c).
    let applied = apply_migrations(&conn, MIGRATIONS, 18, 19).unwrap();
    assert!(applied.iter().any(|s| s.contains("v18→v19")));
    assert_eq!(read_schema_version(&conn).unwrap(), Some(19));

    // Legacy row's render_json must default to NULL — visible everywhere.
    let render_json: Option<String> = conn
        .query_row(
            "SELECT render_json FROM field_specs WHERE field = 'legacy'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(render_json.is_none(), "expected NULL, got {render_json:?}");

    // Idempotent — re-running is a no-op.
    let step = MIGRATIONS.iter().find(|m| m.from == 18).unwrap();
    (step.apply)(&conn).unwrap();
}

/// da-ga8b: v24→v25 creates the partial UNIQUE on `(field, occur_time)`
/// over a live, collision-free DB. The new index must exist and be
/// flagged UNIQUE in `sqlite_master`. Re-running migrate_to_current is
/// a no-op (the CREATE is `IF NOT EXISTS`).
#[test]
fn m24_to_25_creates_partial_unique_on_clean_db() {
    let db = Db::open_in_memory().unwrap();
    // Fresh DB is already at CURRENT_SCHEMA_VERSION; the index exists.
    let n: i64 = db
        .conn()
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master \
             WHERE type='index' AND name='entries_field_at_unique'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 1, "fresh DB must carry the field/occur_time index");

    // Re-running is a no-op.
    let again = migrate_to_current(db.conn()).unwrap();
    assert!(again.is_empty());
}

/// da-2fkr: the index the registry migrates a database into and the one
/// `schema.sql` lays down fresh must be one text, byte for byte. `Db::open`
/// replays `schema.sql` with `CREATE … IF NOT EXISTS`, so a migrated
/// database whose predicate has drifted keeps the drifted one forever, and
/// nothing downstream would ever say so — a migrated db would refuse the
/// second transaction on a day that a fresh one accepts.
#[test]
fn migrated_and_fresh_field_occurtime_index_agree() {
    let fresh = Db::open_in_memory().unwrap();
    let want = field_occurtime_sql(fresh.conn());
    assert!(
        want.contains("state IS NOT NULL"),
        "the fresh index must be state-scoped: {want}"
    );

    // Walk a database down past the v35→36 step and back up through the
    // registry alone; the index must come back identical.
    let walked = Db::open_in_memory().unwrap();
    apply_migrations_down(walked.conn(), MIGRATIONS, CURRENT_SCHEMA_VERSION, 34).unwrap();
    apply_migrations(walked.conn(), MIGRATIONS, 34, CURRENT_SCHEMA_VERSION).unwrap();
    assert_eq!(field_occurtime_sql(walked.conn()), want);
}

fn field_occurtime_sql(conn: &rusqlite::Connection) -> String {
    conn.query_row(
        "SELECT sql FROM sqlite_master WHERE type='index' AND name='entries_field_at_unique'",
        [],
        |r| r.get::<_, String>(0),
    )
    .unwrap()
}

/// da-ga8b: v24→v25 fails cleanly when live rows already collide on
/// `(field, occur_time)`. The error message lists each offending
/// group with field, occur_time, and the hids.
#[test]
fn m24_to_25_aborts_with_diagnostic_on_dirty_db() {
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    ensure_meta_table(&conn).unwrap();
    // Minimal v24-shape entries table: only the columns the pre-check
    // and CREATE INDEX care about. We bypass the schema's full DDL
    // (and the slug UNIQUE constraint) to plant the dirty rows.
    conn.execute_batch(
        "CREATE TABLE entries (
            hid          TEXT PRIMARY KEY,
            slug         TEXT NOT NULL,
            field        TEXT NOT NULL,
            occur_time   TEXT,
            deleted_at   TEXT
         );",
    )
    .unwrap();
    // Two distinct hids/slugs sharing the same (field, occur_time).
    conn.execute(
        "INSERT INTO entries (hid, slug, field, occur_time, deleted_at) VALUES \
         ('hidA000000001', 'project:2026-05-13T09:00Z', 'project', '2026-05-13T09:00:00Z', NULL), \
         ('hidB000000002', 'custom-id-B',               'project', '2026-05-13T09:00:00Z', NULL)",
        [],
    )
    .unwrap();
    set_schema_version(&conn, 24).unwrap();

    let err = migrate_to_current(&conn).unwrap_err();
    let msg = format!("{err}");
    assert!(
        msg.contains("v24→v25"),
        "diagnostic must name the failing step: {msg}"
    );
    assert!(
        msg.contains("project") && msg.contains("2026-05-13T09:00:00Z"),
        "diagnostic must include field + occur_time: {msg}"
    );
    assert!(
        msg.contains("hidA000000001") && msg.contains("hidB000000002"),
        "diagnostic must list the offending hids: {msg}"
    );

    // Tx rolled back: schema_version still at 24 and the index is absent.
    assert_eq!(read_schema_version(&conn).unwrap(), Some(24));
    let n: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master \
             WHERE type='index' AND name='entries_field_at_unique'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 0, "failed migration must not leave the index behind");
}

/// da-ga8b: the pre-check filters tombstoned rows, so soft-delete +
/// re-insert at the same (field, occur_time) does not block the
/// migration.
#[test]
fn m24_to_25_ignores_tombstones() {
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    ensure_meta_table(&conn).unwrap();
    conn.execute_batch(
        "CREATE TABLE entries (
            hid          TEXT PRIMARY KEY,
            slug         TEXT NOT NULL,
            field        TEXT NOT NULL,
            occur_time   TEXT,
            deleted_at   TEXT
         );",
    )
    .unwrap();
    // Live row + tombstoned row at the same (field, occur_time) is fine.
    conn.execute(
        "INSERT INTO entries (hid, slug, field, occur_time, deleted_at) VALUES \
         ('hidA000000001', 'a', 'mood', '2026-05-13T09:00:00Z', NULL), \
         ('hidB000000002', 'b', 'mood', '2026-05-13T09:00:00Z', '2026-05-13T10:00:00Z')",
        [],
    )
    .unwrap();
    set_schema_version(&conn, 24).unwrap();

    // Scope to the v24→v25 step under test. The minimal fixture omits
    // most entries columns (only the pre-check's field/occur_time/
    // deleted_at matter here); the v28→v29 rebuild (da-lxyw) needs the
    // full column set, so a `migrate_to_current` would trip on the
    // stub. The clean-DB and roundtrip suites cover the full chain.
    let applied = apply_migrations(&conn, MIGRATIONS, 24, 25).unwrap();
    assert!(applied.iter().any(|s| s.contains("v24→v25")));
    assert_eq!(read_schema_version(&conn).unwrap(), Some(25));
}

/// da-9u9.1: `infer_legacy_version` returns the correct resume point
/// for each column-add boundary. The first missing column fixes the
/// resume point at the version *immediately before* the migration
/// that adds it.
#[test]
fn infer_legacy_version_resumes_at_first_missing_column() {
    // Helper: build a synthetic shape and assert the inferred resume.
    fn assert_resume(setup: &str, expected: u32, label: &str) {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        conn.execute_batch(setup).unwrap();
        let v = infer_legacy_version(&conn).unwrap();
        assert_eq!(v, expected, "{label}: expected v{expected}, got v{v}");
    }

    // sync_state without my_push_seq → resume at 6.
    assert_resume(
        "CREATE TABLE sync_state (db_id TEXT PRIMARY KEY);",
        6,
        "missing my_push_seq",
    );

    // entries without user_asserted_last_state → resume at 7.
    assert_resume(
        "CREATE TABLE sync_state (db_id TEXT PRIMARY KEY, my_push_seq INTEGER);
         CREATE TABLE entries (hid TEXT PRIMARY KEY);",
        7,
        "missing user_asserted_last_state",
    );

    // field_specs without kit_id → resume at 12 (the 2026-04-30 case).
    assert_resume(
        "CREATE TABLE sync_state (db_id TEXT PRIMARY KEY, my_push_seq INTEGER);
         CREATE TABLE entries (hid TEXT PRIMARY KEY,
                               user_asserted_last_state TEXT,
                               extra_metadata TEXT);
         CREATE TABLE field_specs (field TEXT PRIMARY KEY, spec_json TEXT);",
        12,
        "missing field_specs.kit_id",
    );

    // All column-add features present → at current shape.
    assert_resume(
        "CREATE TABLE sync_state (db_id TEXT PRIMARY KEY, my_push_seq INTEGER);
         CREATE TABLE entries (hid TEXT PRIMARY KEY,
                               user_asserted_last_state TEXT,
                               extra_metadata TEXT);
         CREATE TABLE field_specs (field TEXT PRIMARY KEY, spec_json TEXT,
                                   kit_id TEXT, tags TEXT, render_json TEXT);
         CREATE TABLE aliases (name TEXT PRIMARY KEY, kit_id TEXT);",
        CURRENT_SCHEMA_VERSION,
        "all column features present",
    );
}

/// da-9u9.1: `Db::open_unmigrated` returns a usable connection that
/// has NOT had migrations applied. It's the recovery path's foothold:
/// `db purge` opens a possibly-corrupt DB without auto-migrate, then
/// drops & recreates the schema.
#[test]
fn open_unmigrated_skips_migration_pipeline() {
    // Build a temp file path — we need real path-backed open() since
    // open_unmigrated takes &str.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("corrupt.db");
    let path_str = path.to_string_lossy().to_string();

    // Pre-corrupt the DB: write a `_meta.schema_version` past
    // CURRENT_SCHEMA_VERSION so a normal `Db::open` would error.
    {
        let conn = rusqlite::Connection::open(&path_str).unwrap();
        ensure_meta_table(&conn).unwrap();
        set_schema_version(&conn, CURRENT_SCHEMA_VERSION + 99).unwrap();
    }

    // `Db::open` errors on the bad version.
    match Db::open(&path_str) {
        Err(DatumError::IncompatibleSchema(_)) => {}
        Err(other) => panic!("expected IncompatibleSchema, got {other:?}"),
        Ok(_) => panic!("Db::open must surface the corrupt version"),
    }

    // `Db::open_unmigrated` succeeds — it does not consult _meta.
    let db = Db::open_unmigrated(&path_str).unwrap();
    // And from here, purge brings the DB back to current.
    db.force_recreate_schema().unwrap();
    assert_eq!(
        read_schema_version(db.conn()).unwrap(),
        Some(CURRENT_SCHEMA_VERSION),
    );
}

/// Seed a DB with the row shapes whose hashes the v33 definition moves:
/// a plain point, a block, a block-switch (`following_state` set), and a
/// tombstone. Returns the db.
fn db_with_hashable_rows() -> Db {
    use crate::entry::Verb;
    use crate::time::DatumTime;

    let db = Db::open_in_memory().unwrap();
    let at =
        |s: &str| DatumTime::from_utc_and_tz(s.parse::<jiff::Timestamp>().unwrap(), "UTC").unwrap();

    let point = crate::entry::Entry::new(
        "coffee",
        Verb::Point,
        None,
        None,
        Some(at("2026-01-02T03:04:05Z")),
        None,
        "dev",
    );
    db.insert_entry(&point).unwrap();

    let block = crate::entry::Entry::new(
        "project",
        Verb::Block,
        Some(serde_json::json!("writing")),
        None,
        Some(at("2026-01-02T09:00:00Z")),
        Some(crate::dur::Dur::of_secs(1800)),
        "dev",
    );
    db.insert_entry(&block).unwrap();

    let mut block_switch = crate::entry::Entry::new(
        "project",
        Verb::Block,
        Some(serde_json::json!("writing")),
        None,
        Some(at("2026-01-02T11:00:00Z")),
        Some(crate::dur::Dur::of_secs(1800)),
        "dev",
    );
    block_switch.following_state = Some(serde_json::json!("resting"));
    db.insert_entry(&block_switch).unwrap();

    let doomed = crate::entry::Entry::new(
        "coffee",
        Verb::Point,
        None,
        None,
        Some(at("2026-01-02T15:00:00Z")),
        None,
        "dev",
    );
    db.insert_entry(&doomed).unwrap();
    db.soft_delete_entry(doomed.slug.as_str()).unwrap();

    db
}

/// Read every row through the live `Entry` mapper while the schema is
/// still pre-v34, where the two uncertainty columns carry their
/// `*_precision` names. Same aliasing `rehash_all_entries` does, and
/// for the same reason: the mapper speaks today's column names, a
/// mid-walk schema does not (da-b8rs).
fn entries_pre_v34(db: &Db) -> Vec<crate::entry::Entry> {
    let conn = db.conn();
    let mut stmt = conn
        .prepare(
            "SELECT *, occur_time AS at, occur_time_offset AS at_offset, occur_time_tz AS at_tz, \
             occur_time_precision AS at_uncertainty, \
             dur_precision AS dur_uncertainty, device_id AS client_id FROM entries",
        )
        .unwrap();
    let rows = stmt.query_map([], crate::db::row_to_entry_public).unwrap();
    rows.map(|r| r.unwrap()).collect()
}

/// da-4vyw acceptance: a v32 database opens, migrates to v33, and every
/// row's stored `content_hash` equals its `expected_content_hash`
/// afterwards — the same predicate `datum check` uses, so a migrated DB
/// reports no hash drift.
#[test]
fn m32_to_33_rewrites_every_content_hash() {
    let db = db_with_hashable_rows();

    // Walk back to v32 — `down_33_to_32` restores the pre-da-4vyw
    // five-input hashes, which is exactly the on-disk state of a
    // database written by the previous release.
    migrate_down_to(db.conn(), 32).unwrap();
    assert_eq!(read_schema_version(db.conn()).unwrap(), Some(32));
    let stale: Vec<String> = entries_pre_v34(&db)
        .iter()
        .map(|e| e.content_hash.clone())
        .collect();
    assert_eq!(stale.len(), 4);
    for entry in entries_pre_v34(&db) {
        assert_ne!(
            entry.content_hash,
            entry.expected_content_hash(),
            "the v32 hash must actually differ, or this proves nothing"
        );
    }

    let applied = migrate_to_current(db.conn()).unwrap();
    assert!(applied.iter().any(|s| s.contains("v32→v33")), "{applied:?}");

    let migrated = db.list_including_deleted().unwrap();
    assert_eq!(migrated.len(), 4);
    for entry in &migrated {
        assert_eq!(
            entry.content_hash,
            entry.expected_content_hash(),
            "row {} still carries a drifted hash after v33",
            entry.slug
        );
    }
    // Tombstones are included in the walk, not just live rows.
    assert!(migrated.iter().any(|e| e.deleted_at.is_some()));

    // Idempotent — re-running is a no-op.
    assert!(migrate_to_current(db.conn()).unwrap().is_empty());
}

/// Soft-delete moves the row's `content_hash` — a tombstone must not
/// keep reading as identical content to the live row it replaced — and
/// the stored value must stay in step with `expected_content_hash` so
/// `datum check` sees no drift.
#[test]
fn soft_delete_and_undelete_keep_the_content_hash_in_step() {
    use crate::entry::Verb;
    use crate::time::DatumTime;

    let db = Db::open_in_memory().unwrap();
    let entry = crate::entry::Entry::new(
        "coffee",
        Verb::Point,
        None,
        None,
        Some(
            DatumTime::from_utc_and_tz(
                "2026-01-02T03:04:05Z".parse::<jiff::Timestamp>().unwrap(),
                "UTC",
            )
            .unwrap(),
        ),
        None,
        "dev",
    );
    db.insert_entry(&entry).unwrap();
    let live_hash = db.list_including_deleted().unwrap()[0].content_hash.clone();

    db.soft_delete_entry(entry.slug.as_str()).unwrap();
    let dead = db.list_including_deleted().unwrap().remove(0);
    assert!(dead.deleted_at.is_some());
    assert_ne!(dead.content_hash, live_hash, "tombstone must rehash");
    assert_eq!(dead.content_hash, dead.expected_content_hash());

    db.revert_entry_to(entry.slug.as_str(), 1).unwrap();
    let revived = db.list_including_deleted().unwrap().remove(0);
    assert_eq!(
        revived.content_hash, live_hash,
        "clearing the tombstone must restore the live hash"
    );
    assert_eq!(revived.content_hash, revived.expected_content_hash());
}

// ---- pre-migration backups (da-ksao) -------------------------------

/// Build a file-backed DB, put a row in it, then walk the schema back
/// to `version` so the next `Db::open` has real migration work to do.
fn legacy_file_db(path: &std::path::Path, version: u32) {
    let db = Db::open(path.to_str().unwrap()).unwrap();
    let entry = crate::entry::Entry::new(
        "coffee",
        crate::entry::Verb::Point,
        None,
        None,
        Some(
            crate::time::DatumTime::from_utc_and_tz(
                "2026-01-02T03:04:05Z".parse::<jiff::Timestamp>().unwrap(),
                "UTC",
            )
            .unwrap(),
        ),
        None,
        "dev",
    );
    db.insert_entry(&entry).unwrap();
    migrate_down_to(db.conn(), version).unwrap();
}

/// Read a schema version without the `ensure_meta_table` write, so
/// inspecting a backup cannot modify it.
fn version_of(path: &std::path::Path) -> u32 {
    let conn = Connection::open(path).unwrap();
    peek_schema_version(&conn).unwrap()
}

fn backups_beside(db_path: &std::path::Path) -> Vec<std::path::PathBuf> {
    let prefix = format!("{}.pre-v", db_path.file_name().unwrap().to_string_lossy());
    let mut found: Vec<_> = std::fs::read_dir(db_path.parent().unwrap())
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let n = p.file_name().unwrap().to_string_lossy().into_owned();
            n.starts_with(&prefix) && n.ends_with(".bak")
        })
        .collect();
    found.sort();
    found
}

/// A DB that actually needs migrating is snapshotted first, and the
/// snapshot holds the *pre*-migration schema and the user's rows.
#[test]
fn migrating_a_file_db_snapshots_it_first() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("datum.db");
    legacy_file_db(&path, 30);
    assert_eq!(version_of(&path), 30);
    assert!(backups_beside(&path).is_empty(), "nothing to back up yet");

    let db = Db::open(path.to_str().unwrap()).unwrap();
    let report = db.last_migration().expect("migration must be reported");
    assert_eq!(report.from_version, 30);
    assert_eq!(report.to_version, CURRENT_SCHEMA_VERSION);
    assert_eq!(report.applied.len(), (CURRENT_SCHEMA_VERSION - 30) as usize);
    assert_eq!(db.schema_version().unwrap(), CURRENT_SCHEMA_VERSION);

    let backup = report
        .backup_path
        .as_ref()
        .expect("file DBs get a snapshot");
    assert_eq!(backups_beside(&path), vec![backup.clone()]);
    assert!(backup
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with(&format!("datum.db.pre-v30-to-v{CURRENT_SCHEMA_VERSION}-")));

    // The snapshot is the old database, not the new one — old shape,
    // and the user's row is in it.
    assert_eq!(version_of(backup), 30);
    let snap = Connection::open(backup).unwrap();
    let rows: i64 = snap
        .query_row("SELECT COUNT(*) FROM entries", [], |r| r.get(0))
        .unwrap();
    assert_eq!(rows, 1);
}

/// A DB already at the current version is opened untouched: no
/// snapshot, no report. Migrations are rare; backups must be too.
#[test]
fn an_up_to_date_db_is_not_backed_up() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("datum.db");
    assert!(Db::open(path.to_str().unwrap())
        .unwrap()
        .last_migration()
        .is_none());
    assert!(Db::open(path.to_str().unwrap())
        .unwrap()
        .last_migration()
        .is_none());
    assert!(backups_beside(&path).is_empty());
}

/// The guard: if the snapshot cannot be written, the migration must
/// not run. Forced by a database filename long enough that appending
/// the 36-byte `.pre-v30-to-v33-<stamp>.bak` suffix overruns the
/// filesystem's 255-byte name limit while `…db`, `…db-wal` and
/// `…db-shm` all still fit — so the database opens and is writable
/// and only the backup target is unreachable, which is the disk-full
/// / read-only shape we are guarding against.
#[test]
fn a_failed_backup_aborts_the_migration() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(format!("{}.db", "d".repeat(240)));
    legacy_file_db(&path, 30);

    let msg = match Db::open(path.to_str().unwrap()) {
        Err(e) => e.to_string(),
        Ok(_) => panic!("open must fail when the snapshot cannot be written"),
    };
    assert!(msg.contains("refusing to migrate"), "{msg}");
    assert!(
        msg.contains(&format!("v30→v{CURRENT_SCHEMA_VERSION}")),
        "{msg}"
    );

    // The database is untouched — still at the old version, no
    // half-written snapshot left beside it.
    assert_eq!(version_of(&path), 30);
    assert!(backups_beside(&path).is_empty());
}

/// da-jj9a6: the snapshot's name is predictable to the second, so whoever
/// can write beside a database could plant a dangling link at it, and
/// `VACUUM INTO` created the link's target: a whole copy of the database
/// wherever they chose. A link at the name makes the name taken; the
/// snapshot goes to the next one, a regular file of its own holding the
/// pre-migration rows, and nothing is created where the links point.
#[cfg(unix)]
#[test]
fn a_link_planted_at_the_snapshot_name_is_never_written_through() {
    let dir = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let path = dir.path().join("datum.db");
    legacy_file_db(&path, 30);
    let now = now_timestamp();
    let mut planted = Vec::new();
    for s in 0..30 {
        let stamp = (now + SignedDuration::from_secs(s)).strftime("%Y%m%dT%H%M%SZ");
        let link = dir.path().join(format!(
            "datum.db.pre-v30-to-v{CURRENT_SCHEMA_VERSION}-{stamp}.bak"
        ));
        std::os::unix::fs::symlink(elsewhere.path().join(format!("copy-{s}")), &link).unwrap();
        planted.push(link);
    }

    let db = Db::open(path.to_str().unwrap()).unwrap();
    let backup = db.last_migration().unwrap().backup_path.clone().unwrap();

    assert_eq!(
        std::fs::read_dir(elsewhere.path()).unwrap().count(),
        0,
        "nothing is created where a planted link points"
    );
    for link in &planted {
        assert!(std::fs::symlink_metadata(link)
            .unwrap()
            .file_type()
            .is_symlink());
    }
    assert!(!planted.contains(&backup), "{backup:?}");
    assert!(backup.to_string_lossy().ends_with("-2.bak"), "{backup:?}");
    assert!(std::fs::symlink_metadata(&backup)
        .unwrap()
        .file_type()
        .is_file());
    assert_eq!(version_of(&backup), 30);
    let rows: i64 = Connection::open(&backup)
        .unwrap()
        .query_row("SELECT COUNT(*) FROM entries", [], |r| r.get(0))
        .unwrap();
    assert_eq!(rows, 1);
}

/// da-xcmum: a fill that fails has already created the snapshot's file. The
/// refusal removes it, so failing opens leave no empty snapshot each beside
/// the database. Here the database is another's to write, locked whole.
#[test]
fn a_backup_that_fails_leaves_no_snapshot() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("datum.db");
    legacy_file_db(&path, 30);
    let holder = Connection::open(&path).unwrap();
    holder
        .execute_batch("PRAGMA journal_mode = DELETE; BEGIN EXCLUSIVE")
        .unwrap();
    let conn = Connection::open(&path).unwrap();
    conn.busy_timeout(std::time::Duration::ZERO).unwrap();

    for _ in 0..2 {
        let e = backup_before_migration(&conn, &path, 30, CURRENT_SCHEMA_VERSION).unwrap_err();
        assert!(e.to_string().contains("refusing to migrate"), "{e}");
    }
    assert_eq!(copies_to_purge(&path), Vec::<std::path::PathBuf>::new());
}

/// da_ejexe3io: a process killed as it fills a snapshot leaves the file
/// claimed, part written. It is no snapshot to retention, which would push
/// out a whole one for it, nor to `pre_migration_backups`; the next migration
/// reports it, and a purge removes it, holding data as it does.
#[test]
fn a_snapshot_killed_mid_fill_is_neither_counted_nor_listed() {
    use std::io::Write;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("datum.db");
    legacy_file_db(&path, 30);
    let whole: Vec<_> = (0..MAX_PRE_MIGRATION_BACKUPS)
        .map(|i| {
            let name = format!("datum.db.pre-v{i}-to-v29-20200101T00000{i}Z.bak");
            let whole = dir.path().join(name);
            std::fs::write(&whole, b"").unwrap();
            whole
        })
        .collect();
    // Where a kill mid-fill stops: claimed, some pages in, no more.
    let (killed, mut claimed) = claim_backup_path(&path, 30, CURRENT_SCHEMA_VERSION).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    claimed.write_all(&bytes[..bytes.len() / 2]).unwrap();
    drop(claimed);

    assert!(prune_pre_migration_backups(&path).is_empty());
    assert_eq!(pre_migration_backups(&path), whole);

    let db = Db::open(path.to_str().unwrap()).unwrap();
    let report = db.last_migration().unwrap();
    assert_eq!(report.unfinished, std::slice::from_ref(&killed));
    assert_eq!(report.pruned, whole[..1], "one new whole one, one old out");
    assert_eq!(version_of(report.backup_path.as_ref().unwrap()), 30);
    assert!(copies_to_purge(&path).contains(&killed));
}

/// da_ejexe3io: a finished snapshot replaces nothing at its final name.
#[test]
fn naming_a_snapshot_whole_replaces_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (partial, whole) = (dir.path().join("x.bak.partial"), dir.path().join("x.bak"));
    std::fs::write(&partial, b"new").unwrap();
    std::fs::write(&whole, b"theirs").unwrap();
    assert!(name_whole(&partial, &whole).is_err());
    assert_eq!(std::fs::read(&whole).unwrap(), b"theirs");
    std::fs::remove_file(&whole).unwrap();
    name_whole(&partial, &whole).unwrap();
    assert_eq!(std::fs::read(&whole).unwrap(), b"new");
    assert!(!partial.exists());
}

/// da-tkgov: the snapshot copies the pages as they are, so a page that does
/// not read is kept as it was, and no longer refuses the migration it did
/// not stop (da-xcmum's `VACUUM INTO` read every row, and refused).
#[test]
fn a_corrupt_page_is_kept_in_the_snapshot_as_it_was() {
    use std::io::{Seek, Write};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("datum.db");
    legacy_file_db(&path, 30);
    let (root, page_size): (u64, u64) = {
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch(
            "CREATE TABLE filler (x);
             WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 200)
             INSERT INTO filler SELECT randomblob(500) FROM n;
             PRAGMA wal_checkpoint(TRUNCATE);",
        )
        .unwrap();
        let root = raw
            .query_row(
                "SELECT rootpage FROM sqlite_master WHERE name = 'filler'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let size = raw.query_row("PRAGMA page_size", [], |r| r.get(0)).unwrap();
        (root, size)
    };
    let at = (root - 1) * page_size;
    let mut file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    file.seek(std::io::SeekFrom::Start(at)).unwrap();
    file.write_all(&vec![0xff; page_size as usize]).unwrap();
    drop(file);

    let db = Db::open(path.to_str().unwrap()).unwrap();
    let backup = db.last_migration().unwrap().backup_path.clone().unwrap();
    let bytes = std::fs::read(&backup).unwrap();
    let page = &bytes[at as usize..(at + page_size) as usize];
    assert!(page.iter().all(|b| *b == 0xff));
    assert_eq!(version_of(&backup), 30);
}

/// da-tkgov: a snapshot is a whole copy of the database, so it is as
/// private as the database is: SQLite created it 0644 whatever the
/// database's own mode, readable by anyone under a loose umask.
#[cfg(unix)]
#[test]
fn the_snapshot_takes_the_databases_own_permission_bits() {
    use std::os::unix::fs::PermissionsExt;
    for mode in [0o600, 0o644] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("datum.db");
        legacy_file_db(&path, 30);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
        let db = Db::open(path.to_str().unwrap()).unwrap();
        let backup = db.last_migration().unwrap().backup_path.clone().unwrap();
        let got = std::fs::metadata(&backup).unwrap().permissions().mode() & 0o777;
        assert_eq!(got, mode, "{mode:o}");
    }
}

/// da-tkgov: SQLite opens the claimed snapshot again by its name, and in a
/// directory others may write one of them can put something else there
/// between the claim and the fill. A link there is refused, and nothing is
/// created where it points; a file renamed in is refused once written.
/// Neither is removed: it is not ours.
#[cfg(unix)]
#[test]
fn what_is_put_at_the_claimed_name_before_the_fill_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let path = dir.path().join("datum.db");
    legacy_file_db(&path, 30);
    let conn = Connection::open(&path).unwrap();
    let target = elsewhere.path().join("copy");

    let (dest, claimed) = claim_backup_path(&path, 30, CURRENT_SCHEMA_VERSION).unwrap();
    std::fs::remove_file(&dest).unwrap();
    std::os::unix::fs::symlink(&target, &dest).unwrap();
    assert!(fill_snapshot(&conn, &path, &dest, &claimed).is_err());
    assert!(!is_claimed(&dest, &claimed));
    assert_eq!(std::fs::read_dir(elsewhere.path()).unwrap().count(), 0);
    assert!(std::fs::symlink_metadata(&dest)
        .unwrap()
        .file_type()
        .is_symlink());

    let (dest, claimed) = claim_backup_path(&path, 30, CURRENT_SCHEMA_VERSION).unwrap();
    std::fs::rename(&dest, dir.path().join("aside")).unwrap();
    std::fs::File::create(&target).unwrap();
    std::fs::rename(&target, &dest).unwrap();
    let e = fill_snapshot(&conn, &path, &dest, &claimed).unwrap_err();
    assert!(e.contains("something else was put at its name"), "{e}");
    // Each of the two checks sees it on its own.
    assert!(!is_claimed(&dest, &claimed));
    assert_eq!(claimed.metadata().unwrap().len(), 0);
}

/// da-wd5ip: a migration that fails leaves the file as it was, and every
/// open tries it again. One snapshot of each state the file was in is
/// enough; a snapshot per open grew to 153 copies of one database.
#[test]
fn a_migration_that_keeps_failing_keeps_one_snapshot_per_state() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("datum.db");
    legacy_file_db(&path, 48);
    // A file v48→v49 cannot migrate: the table it adds columns to is gone.
    let raw = Connection::open(&path).unwrap();
    raw.execute_batch("DROP TABLE sync_local").unwrap();
    let fail = || match Db::open(path.to_str().unwrap()) {
        Err(e) => assert!(e.to_string().contains("no such table: sync_local"), "{e}"),
        Ok(_) => panic!("the migration must fail"),
    };

    fail();
    fail();
    let kept = backups_beside(&path);
    assert_eq!(kept.len(), 1, "two failing opens, one snapshot: {kept:?}");
    assert_eq!(version_of(&kept[0]), 48);

    // A file that changed between opens is a new state, and gets its own.
    raw.execute_batch("CREATE TABLE scratch (x)").unwrap();
    fail();
    fail();
    assert_eq!(backups_beside(&path).len(), 2);
    assert!(backups_beside(&path).contains(&kept[0]));
}

/// da_f4izj1lz: a second open while the first is between its backup and its
/// commit waits for it, then takes no backup and runs no step.
#[test]
fn two_racing_opens_take_one_backup_and_run_each_step_once() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("datum.db");
    legacy_file_db(&path, 30);
    let steps = |path: &std::path::Path| {
        let db = Db::open(path.to_str().unwrap()).unwrap();
        db.last_migration().map_or(0, |r| r.applied.len())
    };

    let (done, second) = std::sync::mpsc::channel();
    let second = std::rc::Rc::new(second);
    let (held, theirs) = (second.clone(), path.clone());
    crate::db::AFTER_BACKUP.set(Some(Box::new(move || {
        std::thread::spawn(move || done.send(steps(&theirs)).unwrap());
        // Unserialized, the second open finishes here; serialized, it can't.
        let early = held.recv_timeout(std::time::Duration::from_secs(2));
        assert!(early.is_err(), "the second open did not wait: {early:?}");
    })));

    assert_eq!(steps(&path), (CURRENT_SCHEMA_VERSION - 30) as usize);
    assert_eq!(second.recv().unwrap(), 0, "the second open ran steps");
    assert_eq!(backups_beside(&path).len(), 1);
}

/// da_f4izj1lz: a migration that waited for the write lock while another
/// connection migrated goes on from the version it finds, not the one it
/// read before it waited.
#[test]
fn a_migration_that_waited_for_the_lock_runs_no_step_again() {
    use std::sync::atomic::{AtomicBool, Ordering};
    static WAITING: AtomicBool = AtomicBool::new(false);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("datum.db");
    legacy_file_db(&path, CURRENT_SCHEMA_VERSION - 1);

    let first = Connection::open(&path).unwrap();
    let second = crate::db::write::whole(&first, |tx| {
        let mut second = Connection::open(&path).unwrap();
        let second = std::thread::spawn(move || {
            second
                .busy_handler(Some(|_| {
                    WAITING.store(true, Ordering::SeqCst);
                    std::thread::sleep(std::time::Duration::from_millis(1));
                    true
                }))
                .unwrap();
            migrate_to_current(&second).unwrap()
        });
        while !WAITING.load(Ordering::SeqCst) {
            assert!(!second.is_finished(), "the second never waited");
            std::thread::yield_now();
        }
        (MIGRATIONS.last().unwrap().apply)(tx)?;
        set_schema_version(tx, CURRENT_SCHEMA_VERSION)?;
        Ok(second)
    })
    .unwrap();
    assert_eq!(second.join().unwrap(), Vec::<String>::new());
}

/// da-95klk: a v48 file whose `sync_local` already has v48→v49's columns
/// opens, reaches the current schema with both, and reads its entries, as
/// one with neither does. The one found in the wild was written by the pause
/// branch, which numbered its migration v47→v48: a v47 file with both
/// columns, stamped 48, never renamed to `client_id` (`from` 47).
#[test]
fn a_v48_file_with_the_sync_pause_columns_already_there_opens() {
    for (from, present) in [
        (48, &[][..]),
        (48, &["paused_at"]),
        (48, &["warned_at"]),
        (48, &["paused_at", "warned_at"]),
        (47, &["paused_at", "warned_at"]),
    ] {
        let case = format!("v{from} with {present:?}");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("datum.db");
        legacy_file_db(&path, from);
        let raw = Connection::open(&path).unwrap();
        for column in present {
            raw.execute_batch(&format!("ALTER TABLE sync_local ADD COLUMN {column} TEXT"))
                .unwrap();
        }
        set_schema_version(&raw, 48).unwrap();
        let hid: String = raw
            .query_row("SELECT hid FROM entries", [], |r| r.get(0))
            .unwrap();
        drop(raw);

        let db = Db::open(path.to_str().unwrap()).unwrap_or_else(|e| panic!("{case}: {e}"));
        assert_eq!(
            peek_schema_version(db.conn()).unwrap(),
            CURRENT_SCHEMA_VERSION,
            "{case}"
        );
        for column in ["paused_at", "warned_at", "client_id"] {
            assert!(
                has_column(db.conn(), "sync_local", column).unwrap(),
                "{case}: {column}"
            );
        }
        let entry = db.get_entry(&hid).unwrap_or_else(|e| panic!("{case}: {e}"));
        assert_eq!(entry.field, "coffee", "{case}");
    }
}

/// Retention keeps the newest [`MAX_PRE_MIGRATION_BACKUPS`] snapshots
/// and reports what it removed, so the accumulation is neither
/// unbounded nor silent. Newest by the stamp in the name, not by mtime,
/// which datum.day's filesystem leaves at the epoch for every file
/// (da-hse93): here the mtimes run backwards, and the names still win.
#[test]
fn retention_prunes_the_oldest_snapshots() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("datum.db");
    std::fs::write(&path, b"").unwrap();
    // Unrelated neighbours that must survive, and names with no real stamp:
    // ranked, the bogus one would be "newest" and cost a real snapshot.
    std::fs::write(dir.path().join("other.db.pre-v1-to-v2-x.bak"), b"").unwrap();
    std::fs::write(dir.path().join("datum.db.bak"), b"").unwrap();
    std::fs::write(dir.path().join("datum.db.pre-v1-to-v2-t.bak"), b"").unwrap();
    std::fs::write(
        dir.path()
            .join("datum.db.pre-v1-to-v2-99999999T999999Z.bak"),
        b"",
    )
    .unwrap();

    let epoch = std::time::SystemTime::UNIX_EPOCH;
    let mut made = Vec::new();
    for i in 0..MAX_PRE_MIGRATION_BACKUPS + 2 {
        // The last two share a second: `-2` is the later of them.
        let (sec, n) = if i == MAX_PRE_MIGRATION_BACKUPS + 1 {
            (i - 1, "-2")
        } else {
            (i, "")
        };
        let p = dir.path().join(format!(
            "datum.db.pre-v{i}-to-v33-20260101T0000{sec:02}Z{n}.bak"
        ));
        let f = std::fs::File::create(&p).unwrap();
        f.set_modified(epoch + std::time::Duration::from_secs(100 - i as u64))
            .unwrap();
        made.push(p);
    }

    let mut pruned = prune_pre_migration_backups(&path);
    pruned.sort();
    assert_eq!(pruned, made[..2].to_vec(), "the two oldest go");
    // The kept ones, and the two with no stamp (one not a real time).
    assert_eq!(backups_beside(&path).len(), MAX_PRE_MIGRATION_BACKUPS + 2);
    assert!(dir.path().join("other.db.pre-v1-to-v2-x.bak").exists());
    assert!(dir.path().join("datum.db.bak").exists());
    assert!(dir.path().join("datum.db.pre-v1-to-v2-t.bak").exists());
    assert!(dir
        .path()
        .join("datum.db.pre-v1-to-v2-99999999T999999Z.bak")
        .exists());
    assert!(made.last().unwrap().exists(), "the newest stays");

    // Idempotent once the directory is inside the keep window.
    assert!(prune_pre_migration_backups(&path).is_empty());
}

/// da-fwwtn: v40 reads a `kit_indices` row's definition back out of its DDL.
/// A `)` inside any of SQLite's four quotings is not the expression's end,
/// and every index reads back as the one that wrote the DDL.
#[test]
fn v40_reads_an_index_back_out_of_its_ddl() {
    use crate::kit::IndexEntry;
    let index = |expression: &str, where_clause: Option<&str>, unique| IndexEntry {
        name: "ix".into(),
        on: "entries".into(),
        expression: expression.into(),
        where_clause: where_clause.map(str::to_string),
        unique,
    };
    for ix in [
        index("field", None, false),
        index("json_extract(data, '$.a)')", None, true),
        index("\"a)b\", [c)d], `e)f`", None, false),
        index(
            "lower(field), (occur_time)",
            Some("field IN ('x)', (1))"),
            false,
        ),
    ] {
        // A `unique` one an older install wrote (da-9lo90 refuses it now).
        let plain = IndexEntry {
            unique: false,
            ..ix.clone()
        }
        .build_ddl("k")
        .unwrap();
        let ddl = if ix.unique {
            plain.replacen("CREATE ", "CREATE UNIQUE ", 1)
        } else {
            plain
        };
        assert_eq!(index_entry_from_ddl("ix", "k", &ddl), Some(ix), "{ddl}");
    }
    // Not DDL a kit install writes: refused, never guessed at.
    assert_eq!(
        index_entry_from_ddl("ix", "k", "CREATE INDEX \"kit_k__ix\" ON entries(field)"),
        None
    );
}
