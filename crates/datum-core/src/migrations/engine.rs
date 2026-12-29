//! The migration runner: version bookkeeping, the forward and backward
//! walkers, and the pre-migration snapshot.
//!
//! This module knows how to *walk* a registry; it does not know what any
//! individual step does. That separation is the point — the registry in
//! [`super`] grows with the schema, the runner does not.

use rusqlite::{params, Connection, OptionalExtension};

use crate::error::{DatumError, Result};
use crate::time::system_timestamp;

use super::support::{has_column, table_exists};
use super::{Migration, CURRENT_SCHEMA_VERSION, MIGRATIONS};

/// Create the `_meta` key/value table if it does not exist.
pub fn ensure_meta_table(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS _meta (
            key    TEXT PRIMARY KEY,
            value  TEXT NOT NULL
        );",
    )?;
    Ok(())
}

/// Read the stored schema version, if any. It writes nothing, so a
/// read-only handle can ask (da-1duhj): a file with no `_meta` has none.
pub fn read_schema_version(conn: &Connection) -> Result<Option<u32>> {
    let has_meta = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='_meta'",
        [],
        |row| row.get::<_, i64>(0),
    )? > 0;
    if !has_meta {
        return Ok(None);
    }
    let value: Option<String> = conn
        .query_row(
            "SELECT value FROM _meta WHERE key = 'schema_version'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    match value {
        Some(s) => s
            .parse::<u32>()
            .map(Some)
            .map_err(|e| DatumError::Other(format!("bad schema_version in _meta: {e}"))),
        None => Ok(None),
    }
}

/// Write the schema version.
pub fn set_schema_version(conn: &Connection, version: u32) -> Result<()> {
    ensure_meta_table(conn)?;
    conn.execute(
        "INSERT INTO _meta (key, value) VALUES ('schema_version', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![version.to_string()],
    )?;
    Ok(())
}

/// Detect the schema shape of a DB that predates `_meta`. Returns the
/// version we should stamp it at, by introspecting actual table/column
/// shapes — never blindly 1.
///
/// **Why this matters (2026-04-30 incident).** Before this function was
/// shape-aware, it returned 1 unconditionally and `schema.sql` carried a
/// literal `INSERT OR IGNORE INTO _meta VALUES ('schema_version', '18')`
/// seed. Together those two paths produced silent half-states: a legacy
/// DB without `_meta` had its version stamped at 18 by schema.sql, then
/// `migrate_to_current` saw no work to do, and migrations v1..v17 — including
/// the `m12_to_13` step that adds `field_specs.kit_id` — never ran. The
/// next `dm` invocation hit "no such column: kit_id". Fix: schema.sql no
/// longer seeds `_meta`; this function does the stamping after walking the
/// real shape.
///
/// **Floor at v3.** Pre-v3 entries (ULID `id` PK) are rejected upstream in
/// `Db::migrate`. A fresh DB (no datum tables yet) short-circuits to
/// [`CURRENT_SCHEMA_VERSION`] before any column probe can return low, so
/// the destructive migrations v1→v2 (DROP/CREATE `sync_state`) and v2→v3
/// (DROP `entries`) are unreachable via infer — both would wipe live rows
/// if they ran against a real-data DB. Real-data DBs always have at least
/// one datum table present, fall through past the short-circuit, and the
/// column probes return ≥ 6 (or [`CURRENT_SCHEMA_VERSION`] when fully
/// current).
///
/// **How we detect.** First a fresh-DB short-circuit: if no non-`_meta`
/// datum table exists, the DB was just created and schema.sql will lay
/// down the current shape — stamp current and skip the registry walk.
/// Otherwise walk the column-add migrations in order. Adding a column to
/// a pre-existing table is the one operation `CREATE TABLE IF NOT EXISTS`
/// cannot mask: if a legacy DB is at v12 shape, `field_specs.kit_id` is
/// genuinely absent, and we can prove it. The first missing column fixes
/// the resume point at the version *immediately before* the migration
/// that adds it.
pub fn infer_legacy_version(conn: &Connection) -> Result<u32> {
    // Fresh-DB short-circuit. `Db::migrate` no longer runs schema.sql
    // before this function, so a brand-new file has zero datum tables.
    // Stamp at CURRENT_SCHEMA_VERSION so schema.sql can lay down the
    // latest shape directly — and so the destructive v1→v2 / v2→v3
    // migrations (which assume legacy `sync_state` / `entries` tables to
    // drop) are unreachable. `_meta` is excluded: `read_schema_version`
    // created it as a side-effect until da-1duhj, so its presence is not
    // evidence of pre-existing user data.
    let datum_tables: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master \
             WHERE type='table' AND name NOT LIKE 'sqlite_%' AND name != '_meta'",
            [],
            |row| row.get(0),
        )
        .unwrap_or(0);
    if datum_tables == 0 {
        return Ok(CURRENT_SCHEMA_VERSION);
    }

    // m6_to_7: sync_state.my_push_seq. (`sync_state` is gone from v41 on.)
    if table_exists(conn, "sync_state")? && !has_column(conn, "sync_state", "my_push_seq")? {
        return Ok(6);
    }
    // m7_to_8: entries.user_asserted_last_state.
    if !has_column(conn, "entries", "user_asserted_last_state")? {
        return Ok(7);
    }
    // m11_to_12: entries.extra_metadata.
    if !has_column(conn, "entries", "extra_metadata")? {
        return Ok(11);
    }
    // m12_to_13: field_specs.kit_id — the 2026-04-30 regression site.
    // (`field_specs` is gone from v38 on, so its absence proves nothing.)
    if table_exists(conn, "field_specs")? && !has_column(conn, "field_specs", "kit_id")? {
        return Ok(12);
    }
    // m15_to_16: aliases.kit_id. (`aliases` is gone from v39 on.)
    if table_exists(conn, "aliases")? && !has_column(conn, "aliases", "kit_id")? {
        return Ok(15);
    }
    // m17_to_18: field_specs.tags.
    if table_exists(conn, "field_specs")? && !has_column(conn, "field_specs", "tags")? {
        return Ok(17);
    }
    // m18_to_19: field_specs.render_json.
    if table_exists(conn, "field_specs")? && !has_column(conn, "field_specs", "render_json")? {
        return Ok(18);
    }
    // m19_to_20: time-shape pivot — entries.start_time was dropped in
    // favour of entries.occur_time. A v=19 DB still carries `start_time`
    // post-schema.sql (the `CREATE TABLE IF NOT EXISTS` no-ops on the
    // existing v19 entries shape), so its presence pins the DB at v=19
    // and the runner walks it forward through the rebuild.
    if has_column(conn, "entries", "start_time")? {
        return Ok(19);
    }
    // m20_to_21: aliases.derived_from_field was dropped at v=21. Its
    // presence pins the DB at v=20.
    if has_column(conn, "aliases", "derived_from_field")? {
        return Ok(20);
    }
    // m22_to_23: entries.unit was dropped (and entries.dur_precision
    // added) at v=23. A legacy v=22 DB still carries `unit` post-
    // schema.sql because `CREATE TABLE IF NOT EXISTS` no-ops on the
    // existing v=22 entries shape; its presence pins the DB at v=22 so
    // the runner walks the rebuild forward. Pre-v22 verb canonicalization
    // (m21→m22) is an in-place UPDATE with no structural footprint, so
    // we do not probe for it here.
    if has_column(conn, "entries", "unit")? {
        return Ok(22);
    }
    // All column-add features present → DB is already at current shape.
    // Idempotent re-runs are CREATE/INDEX-IF-NOT-EXISTS and will no-op.
    Ok(CURRENT_SCHEMA_VERSION)
}

/// Run forward migrations from `current` up to `target`, using the given
/// registry. All pending steps run inside a single transaction so a partial
/// failure rolls back to `current` instead of leaving a half-migrated DB.
/// Returns a list of summary strings for each migration applied.
pub fn apply_migrations(
    conn: &Connection,
    migrations: &[Migration],
    current: u32,
    target: u32,
) -> Result<Vec<String>> {
    if current == target {
        return Ok(vec![]);
    }
    let refuse_newer = |version: u32| match version > target {
        true => Err(DatumError::IncompatibleSchema(format!(
            "database schema version {version} is newer than this binary supports \
             (expected ≤ {target}); {}",
            newer_schema_remedy(conn)
        ))),
        false => Ok(()),
    };
    refuse_newer(current)?;
    // Every step in one transaction, by design: a migration is all or nothing.
    crate::db::write::whole(conn, |tx| {
        let mut applied = Vec::new();
        // Read again under the lock: another connection may have migrated
        // while this one waited for it (da_f4izj1lz).
        let mut version = read_schema_version(tx)?.unwrap_or(current);
        refuse_newer(version)?;
        while version < target {
            let next = migrations
                .iter()
                .find(|m| m.from == version)
                .ok_or_else(|| {
                    DatumError::IncompatibleSchema(format!(
                        "no migration path from schema v{version} to v{target}"
                    ))
                })?;
            (next.apply)(tx)?;
            version = next.to;
            set_schema_version(tx, version)?;
            applied.push(format!("v{}→v{}: {}", next.from, next.to, next.summary));
        }
        Ok(applied)
    })
}

/// What a file a newer datum migrated is refused with (da-vcu8a): upgrade
/// datum, or, where it is in a sync chain, re-enter the chain at this
/// datum's version.
pub fn newer_schema_remedy(conn: &Connection) -> &'static str {
    let chained = conn
        .query_row(
            "SELECT 1 FROM ops WHERE hid = ?1 LIMIT 1",
            [crate::db::chain::CHAIN_HID],
            |_| Ok(()),
        )
        .is_ok();
    match chained {
        true => {
            "upgrade datum, or re-enter its sync chain at this datum's version: \
                 `datum sync chain reenter`"
        }
        false => "upgrade datum",
    }
}

/// Status row reported by [`migration_status`].
#[derive(Debug, Clone)]
pub struct MigrationStatusRow {
    pub from: u32,
    pub to: u32,
    pub summary: &'static str,
    pub applied: bool,
}

/// Snapshot of migration state for reporting. Returns the current stored
/// schema version, the binary's target version, and a row per registered
/// migration tagged as applied/pending.
pub fn migration_status(
    conn: &Connection,
    migrations: &[Migration],
) -> Result<(u32, u32, Vec<MigrationStatusRow>)> {
    let current = read_schema_version(conn)?.unwrap_or(CURRENT_SCHEMA_VERSION);
    let target = CURRENT_SCHEMA_VERSION;
    let rows = migrations
        .iter()
        .map(|m| MigrationStatusRow {
            from: m.from,
            to: m.to,
            summary: m.summary,
            applied: m.to <= current,
        })
        .collect();
    Ok((current, target, rows))
}

/// Walk the registry backward from `current` down to `target`, calling
/// each step's `down` in version-descending order. All steps run inside
/// a single transaction so a partial failure rolls back to `current`.
/// Returns one summary line per applied down step.
pub fn apply_migrations_down(
    conn: &Connection,
    migrations: &[Migration],
    current: u32,
    target: u32,
) -> Result<Vec<String>> {
    if current == target {
        return Ok(vec![]);
    }
    if current < target {
        return Err(DatumError::IncompatibleSchema(format!(
            "down-walk requires current ({current}) >= target ({target})"
        )));
    }
    // One transaction, by design, as `apply_migrations`.
    crate::db::write::whole(conn, |tx| {
        let mut applied = Vec::new();
        let mut version = current;
        while version > target {
            let step = migrations.iter().find(|m| m.to == version).ok_or_else(|| {
                DatumError::IncompatibleSchema(format!(
                    "no down-migration path from schema v{version} toward v{target}"
                ))
            })?;
            (step.down)(tx)?;
            version = step.from;
            set_schema_version(tx, version)?;
            applied.push(format!(
                "v{}→v{}: down — {}",
                step.to, step.from, step.summary
            ));
        }
        Ok(applied)
    })
}

/// Walk the module-level [`MIGRATIONS`] registry backward to `target`.
/// Convenience wrapper around [`apply_migrations_down`].
pub fn migrate_down_to(conn: &Connection, target: u32) -> Result<Vec<String>> {
    let current = read_schema_version(conn)?.unwrap_or(CURRENT_SCHEMA_VERSION);
    apply_migrations_down(conn, MIGRATIONS, current, target)
}

/// Migrate an open connection to [`CURRENT_SCHEMA_VERSION`] using the
/// module-level [`MIGRATIONS`] registry. Returns the summary lines.
pub fn migrate_to_current(conn: &Connection) -> Result<Vec<String>> {
    let current = match read_schema_version(conn)? {
        Some(v) => v,
        None => {
            // In one transaction, so the stamp never lands on a version
            // another connection migrated to meanwhile (da_f4izj1lz).
            crate::db::write::whole(conn, |tx| {
                let version = peek_schema_version(tx)?;
                set_schema_version(tx, version)?;
                Ok(version)
            })?
        }
    };
    apply_migrations(conn, MIGRATIONS, current, CURRENT_SCHEMA_VERSION)
}

/// The schema version a DB is at, resolved without writing to it.
///
/// [`migrate_to_current`] resolves the same value but stamps `_meta` as a
/// side-effect. The pre-migration backup has to know `from` *before* any
/// write lands, so this variant infers without stamping.
pub fn peek_schema_version(conn: &Connection) -> Result<u32> {
    match read_schema_version(conn)? {
        Some(v) => Ok(v),
        None => infer_legacy_version(conn),
    }
}

/// What a single [`crate::db::Db::open`] did to the schema, so the CLI can
/// say so. `datum-core` is deliberately silent — the migration happens
/// here, the telling happens at the edge.
#[derive(Debug, Clone)]
pub struct MigrationReport {
    pub from_version: u32,
    pub to_version: u32,
    /// The pre-migration snapshot. `None` only for in-memory databases,
    /// which have no file to snapshot.
    pub backup_path: Option<std::path::PathBuf>,
    /// One summary line per migration step applied.
    pub applied: Vec<String>,
    /// Older snapshots removed by retention after this migration.
    pub pruned: Vec<std::path::PathBuf>,
    /// Snapshots beside the file that were never finished
    /// ([`unfinished_snapshots`]).
    pub unfinished: Vec<std::path::PathBuf>,
}

/// How many pre-migration snapshots to keep alongside a database. Older
/// ones are pruned after a successful migration — never before, so a
/// failed migration can never cost you a backup. Fewer in datum.day (the
/// CLI built for WASI), where each is a full copy against the browser's
/// storage quota (da-hse93).
pub const MAX_PRE_MIGRATION_BACKUPS: usize = if cfg!(target_os = "wasi") { 2 } else { 5 };

/// Wait for, and take, the lock on migrating `db_path`: `<db>.migrate.lock`,
/// held from the look at the version to the migration's commit, so openers
/// that race take one backup between them (da_f4izj1lz). Not SQLite's write
/// lock: its backup API refuses to read through a connection that holds it,
/// and the openers waiting out a large copy would time out as busy. The file
/// takes the database's permission bits, so whoever may open the one may lock
/// the other, and stays. The wait has no time limit, by design: a large copy
/// takes minutes, and the holder's exit lets the lock go.
///
/// `None` where it can't be locked: the migration goes on, since the lock
/// only spares a backup, and [`apply_migrations`] runs no step twice without
/// it. Always `None` in datum.day, whose database is one process's.
pub(crate) fn lock_migration(db_path: &std::path::Path) -> Option<std::fs::File> {
    if cfg!(target_os = "wasi") {
        return None;
    }
    let mut path = db_path.as_os_str().to_owned();
    path.push(".migrate.lock");
    let file = crate::db::sidecar::open(
        path.as_ref(),
        std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true),
    )
    .ok()?;
    // Refused where the file is another user's, who set them.
    if let Ok(db) = std::fs::metadata(db_path) {
        let _ = file.set_permissions(db.permissions());
    }
    file.lock().ok()?;
    Some(file)
}

/// Snapshot the database file before migrating it. Returns the snapshot's
/// path: the one written, or an identical one already beside the file.
///
/// SQLite's backup API, not a filesystem copy: connections run in WAL mode,
/// so the `.db` file on its own is not the whole database, and a copy taken
/// without the `-wal` sidecar can be stale. The backup reads through this
/// connection, `-wal` included, into one self-contained file holding
/// exactly the committed pages, and — the point of the exercise — it goes
/// through SQLite, not through datum's serialisation code, which is the
/// code the migration is changing. See [`fill_snapshot`] for why not
/// `VACUUM INTO`.
///
/// The caller must treat a failure here as fatal: a migration that runs
/// after a failed backup is worse than no backup policy at all, because
/// the note printed afterwards would claim a snapshot that isn't there.
pub fn backup_before_migration(
    conn: &Connection,
    db_path: &std::path::Path,
    from: u32,
    to: u32,
) -> Result<std::path::PathBuf> {
    let refuse = |dest: &std::path::Path, e: &dyn std::fmt::Display| {
        DatumError::Other(format!(
            "refusing to migrate schema v{from}→v{to}: could not write the \
             pre-migration backup to {}: {e}",
            dest.display()
        ))
    };
    let (partial, claimed) =
        claim_backup_path(db_path, from, to).map_err(|(dest, e)| refuse(&dest, &e))?;
    let dest = partial.with_extension("");
    // A failure removes the file claimed, and only while the name is still
    // it: anything else there is not ours to remove.
    fill_snapshot(conn, db_path, &partial, &claimed)
        .and_then(|()| name_whole(&partial, &dest).map_err(|e| e.to_string()))
        .map_err(|e| {
            if is_claimed(&partial, &claimed) {
                let _ = std::fs::remove_file(&partial);
            }
            refuse(&dest, &e)
        })?;
    // A migration that fails leaves the file as it was, so the next open
    // snapshots the same bytes again, and retention never runs (da-wd5ip).
    // Keep the newest snapshot of this `from` when it holds exactly these
    // bytes: every distinct state still has one, and nothing is deleted
    // that is not a copy of what stays.
    let prefix = format!(
        "{}.pre-v{from}-to-",
        db_path.file_name().unwrap_or_default().to_string_lossy()
    );
    let dir = dest.parent().unwrap_or(std::path::Path::new("."));
    let newest = backups_by_stamp(dir, &prefix, ".bak")
        .into_iter()
        .filter(|(_, path)| *path != dest)
        .max();
    if let Some((_, prev)) = newest {
        let same = matches!(
            (std::fs::read(&prev), std::fs::read(&dest)),
            (Ok(a), Ok(b)) if a == b
        );
        if same && std::fs::remove_file(&dest).is_ok() {
            return Ok(prev);
        }
    }
    Ok(dest)
}

/// `<db file name>.pre-v<from>-to-v<to>-<UTC timestamp>.bak.partial`, next to
/// the database, with a `-<n>` disambiguator before the `.bak` if that name
/// or the one without [`PARTIAL`] is taken, created here as a new empty file.
/// It loses the suffix once whole ([`name_whole`]), so one whose process was
/// killed is never taken for a snapshot (da_ejexe3io). The name is
/// predictable to the second, so
/// anything already at it, a dangling link included, makes it taken: the
/// create is `O_CREAT | O_EXCL` (and `O_NOFOLLOW`), which never follows a
/// link, so the snapshot is never written through one planted at its name
/// before or after a check (da-jj9a6). Any other failure is the caller's.
/// It is created 0600, and [`fill_snapshot`] gives it the database's own
/// permission bits once it is written (da-tkgov).
pub(super) fn claim_backup_path(
    db_path: &std::path::Path,
    from: u32,
    to: u32,
) -> std::result::Result<(std::path::PathBuf, std::fs::File), (std::path::PathBuf, std::io::Error)>
{
    let stamp = system_timestamp().strftime("%Y%m%dT%H%M%SZ");
    let base = format!(
        "{}.pre-v{from}-to-v{to}-{stamp}",
        db_path.file_name().unwrap_or_default().to_string_lossy()
    );
    let dir = db_path.parent().unwrap_or(std::path::Path::new("."));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW).mode(0o600);
    }
    for n in 1.. {
        let whole = match n {
            1 => dir.join(format!("{base}.bak")),
            n => dir.join(format!("{base}-{n}.bak")),
        };
        let mut partial = whole.clone().into_os_string();
        partial.push(PARTIAL);
        let partial = std::path::PathBuf::from(partial);
        match options.open(&partial) {
            // Looked for only once the partial is claimed: another process
            // that just finished at this name has named its own whole by then.
            Ok(file) if std::fs::symlink_metadata(&whole).is_err() => return Ok((partial, file)),
            Ok(_) => {
                let _ = std::fs::remove_file(&partial);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err((partial, e)),
        }
    }
    unreachable!("an unbounded range ends")
}

/// What a snapshot's name ends in until it is whole.
const PARTIAL: &str = ".partial";

/// Give the filled `partial` its final name, replacing nothing there: a hard
/// link, which fails on a name taken, where a rename would replace it. A
/// filesystem with no hard links (exFAT) gets a look and then a rename.
pub(super) fn name_whole(
    partial: &std::path::Path,
    whole: &std::path::Path,
) -> std::io::Result<()> {
    match std::fs::hard_link(partial, whole) {
        Ok(()) => {
            let _ = std::fs::remove_file(partial);
            Ok(())
        }
        Err(_) if std::fs::symlink_metadata(whole).is_err() => std::fs::rename(partial, whole),
        Err(e) => Err(e),
    }
}

/// Fill the empty file [`claim_backup_path`] made at `dest` with the
/// database (da-tkgov). SQLite opens a file only by name, and the name lies
/// in a directory others may be able to write: there, in the moment between
/// the claim and SQLite's open, one of them can put a link at it, and
/// `VACUUM INTO` created a whole copy wherever it pointed. So the copy is
/// SQLite's backup API, into a connection opened on the name with
/// `SQLITE_OPEN_NOFOLLOW` and without `SQLITE_OPEN_CREATE`: a symbolic link
/// there is refused and creates nothing, and once open SQLite writes to the
/// file it opened, whatever the name becomes. Anything else at the name (a
/// hard link, a file renamed in) is refused once the copy is written, which
/// the descriptor held since the claim tells: the copy is not in the file
/// claimed, or the name no longer names it. That copy has gone to the file
/// put there, the one case left, and the refusal says so.
///
/// The backup copies the pages as they are, so a page that does not read
/// is kept as it was rather than refusing the migration, and its header
/// says WAL as the database's does. It is set back to rollback through the
/// descriptor, as `VACUUM INTO` wrote it: a snapshot opened makes no `-wal`
/// beside it. Nothing more goes through the connection once the copy is
/// in, since it would read that header and open a `-wal` by name.
///
/// Last, the file takes the database's own permission bits, as SQLite gives
/// its `-wal` and `-shm`: a private database's snapshot is as private, where
/// the 0644 SQLite created it with was anyone's to read under a loose umask.
pub(super) fn fill_snapshot(
    conn: &Connection,
    db_path: &std::path::Path,
    dest: &std::path::Path,
    claimed: &std::fs::File,
) -> std::result::Result<(), String> {
    use rusqlite::OpenFlags;
    use std::io::{Seek, SeekFrom, Write};
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
        | OpenFlags::SQLITE_OPEN_NO_MUTEX
        | OpenFlags::SQLITE_OPEN_NOFOLLOW;
    let mut into = Connection::open_with_flags(dest, flags).map_err(|e| e.to_string())?;
    into.pragma_update(None, "journal_mode", "OFF")
        .map_err(|e| e.to_string())?;
    let done = rusqlite::backup::Backup::new(conn, &mut into)
        .and_then(|b| b.step(-1))
        .map_err(|e| e.to_string())?;
    drop(into);
    if !matches!(done, rusqlite::backup::StepResult::Done) {
        return Err(format!("the copy did not finish: {done:?}"));
    }
    // The file claimed was empty, and only SQLite writes it, into the file
    // it opened: a copy that went to another leaves it empty, whatever the
    // name names by now.
    let landed = claimed.metadata().is_ok_and(|m| m.len() > 0);
    if !landed || !is_claimed(dest, claimed) {
        return Err("something else was put at its name as it was written".into());
    }
    let mut file = claimed;
    file.seek(SeekFrom::Start(18))
        .and_then(|_| file.write_all(&[1, 1]))
        .map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(db_path).map_err(|e| e.to_string())?;
        let mode = std::fs::Permissions::from_mode(mode.permissions().mode() & 0o777);
        claimed.set_permissions(mode).map_err(|e| e.to_string())?;
    }
    #[cfg(not(unix))]
    let _ = db_path;
    Ok(())
}

/// Whether `path` still names the file `claimed` holds open. Only a unix
/// says: datum.day's filesystem is one process's.
pub(super) fn is_claimed(path: &std::path::Path, claimed: &std::fs::File) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        match (std::fs::symlink_metadata(path), claimed.metadata()) {
            (Ok(a), Ok(b)) => (a.dev(), a.ino()) == (b.dev(), b.ino()),
            _ => false,
        }
    }
    #[cfg(not(unix))]
    {
        let _ = (path, claimed);
        true
    }
}

/// The snapshots in `dir` whose names start with `prefix` and end with
/// `suffix` (`.bak`, or `.bak.partial` for the unfinished), each with its
/// place in time as its own name gives it: the UTC stamp [`claim_backup_path`]
/// writes (`%Y%m%dT%H%M%SZ`, which sorts as it reads) and its `-<n>`.
/// Not `modified()`: datum.day's filesystem dates every file at the epoch,
/// so the newest snapshot tied with the oldest and could be the one pruned
/// (da-hse93). A name not of that form — a `to` that is not a number, a
/// stamp that is not a real UTC time, an `-n` that is not a number, anything
/// after it — is left out: never ranked, never removed. So is a link,
/// which datum never writes: one planted at a snapshot's name, dated ahead,
/// would otherwise rank newest and have retention prune the real ones
/// (da-jj9a6).
fn backups_by_stamp(
    dir: &std::path::Path,
    prefix: &str,
    suffix: &str,
) -> Vec<((String, u32), std::path::PathBuf)> {
    let stamp = |name: &str| -> Option<(String, u32)> {
        let rest = name
            .strip_suffix(suffix)
            .filter(|_| name.starts_with(prefix))?;
        let mut parts = rest.rsplit_once("-to-v")?.1.split('-');
        parts.next()?.parse::<u32>().ok()?;
        let stamp = parts.next().filter(|s| {
            s.len() == 16 && jiff::civil::DateTime::strptime("%Y%m%dT%H%M%SZ", s).is_ok()
        })?;
        let n = parts.next().map_or(Some(1), |n| n.parse().ok())?;
        parts.next().is_none().then(|| (stamp.to_string(), n))
    };
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| !e.file_type().is_ok_and(|t| t.is_symlink()))
        .filter_map(|e| Some((stamp(&e.file_name().to_string_lossy())?, e.path())))
        .collect()
}

/// Every whole copy of an earlier state of this database beside it: each
/// pre-migration snapshot, oldest first, then each file a `sync chain
/// reenter` kept (da-vcu8a).
pub fn pre_migration_backups(db_path: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut found = migration_snapshots(db_path, ".bak");
    let (Some(dir), Some(name)) = (db_path.parent(), db_path.file_name()) else {
        return found;
    };
    let kept = format!("{}.reentered-from-v", name.to_string_lossy());
    let dir = if dir.as_os_str().is_empty() {
        std::path::Path::new(".")
    } else {
        dir
    };
    let mut reentered: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(&kept))
        .map(|e| e.path())
        .collect();
    reentered.sort();
    found.extend(reentered);
    found
}

/// Every copy of this database's data beside it, whole or not: what a purge
/// removes.
pub fn copies_to_purge(db_path: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut found = pre_migration_backups(db_path);
    found.extend(unfinished_snapshots(db_path));
    found
}

/// The snapshots never finished, oldest first: their process was killed as it
/// filled them, or is filling them still. Which one can't be told, so none is
/// removed but by a purge.
pub fn unfinished_snapshots(db_path: &std::path::Path) -> Vec<std::path::PathBuf> {
    migration_snapshots(db_path, &format!(".bak{PARTIAL}"))
}

/// The pre-migration snapshots alone, oldest first, those ending in `suffix`:
/// the `.bak` are what retention prunes. A re-entry's file is never pruned,
/// holding what its chain's datum could not.
fn migration_snapshots(db_path: &std::path::Path, suffix: &str) -> Vec<std::path::PathBuf> {
    let (Some(dir), Some(name)) = (db_path.parent(), db_path.file_name()) else {
        return Vec::new();
    };
    // A bare file name's parent is "", which no directory listing reads.
    let dir = if dir.as_os_str().is_empty() {
        std::path::Path::new(".")
    } else {
        dir
    };
    let mut found = backups_by_stamp(dir, &format!("{}.pre-v", name.to_string_lossy()), suffix);
    found.sort();
    found.into_iter().map(|(_, path)| path).collect()
}

/// Drop all but the newest [`MAX_PRE_MIGRATION_BACKUPS`] snapshots taken
/// for this database. Best-effort: anything we cannot read or remove is
/// left alone, since failing to prune is harmless and refusing to open the
/// database over it would not be.
pub fn prune_pre_migration_backups(db_path: &std::path::Path) -> Vec<std::path::PathBuf> {
    let found = migration_snapshots(db_path, ".bak");
    let extra = found.len().saturating_sub(MAX_PRE_MIGRATION_BACKUPS);
    found
        .into_iter()
        .take(extra)
        .filter(|path| std::fs::remove_file(path).is_ok())
        .collect()
}
