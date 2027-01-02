//! SQLite database layer for datum.
//!
//! All entry data, field specs, and aliases live in a single SQLite file.
//! The schema is designed to be CRDT-friendly (append-mostly, ULID-ordered).
//!
//! FieldSpec stores a field's schema (default verb, allowed states, color);
//! its field's and states' words are read from it live (da-oklbf). Tracking state — whether a field is tracked or ignored
//! — is NOT on the spec; it derives from the entry log via [`Db::state_at`].
//! [`Db::get_tracked_fields`] is a thin projection that walks every distinct
//! field in `entries` plus every declared spec, and labels each ignored or
//! tracked according to its most recent state-bearing entry — ignored only
//! when that entry says so, so a field without one is tracked (da-m1l8).
//!
//! ## Module layout
//!
//! The implementation is split across siblings inside `db/`. Each submodule
//! adds its own `impl Db { … }` block; this top-level file only carries the
//! `Db` struct, lifecycle (open / migrate / schema_version), and the
//! re-exports that make `datum_core::db::TimeMetric` etc. resolve at the
//! historical paths.

mod alias;
mod check_kept;
pub use check_kept::CheckKept;
pub(crate) use check_kept::CHECK_KEPT_SQL;
/// The entries no op covers, kept by triggers (`sync_uncovered.sql`, da-8hfta).
pub(crate) const SYNC_UNCOVERED_SQL: &str = include_str!("sync_uncovered.sql");
/// An entry's author, its latest change's (`entry_author.sql`, da-zpc98).
pub(crate) const ENTRY_AUTHOR_SQL: &str = include_str!("entry_author.sql");
/// The DDL an open lays and a purge lays again, in order: `CREATE … IF NOT
/// EXISTS`, so laying it twice changes nothing. A file added here is in
/// [`LAID`] too.
const EVERY_OPEN_SQL: [&str; 7] = [
    include_str!("../schema.sql"),
    STATS_CACHE_SQL,
    SPEC_STATES_SQL,
    CHECK_KEPT_SQL,
    SYNC_UNCOVERED_SQL,
    ENTRY_AUTHOR_SQL,
    DAYVIEW_KEPT_SQL,
];
/// What `_meta` `laid` starts with once this build has laid
/// [`EVERY_OPEN_SQL`] on [`crate::migrations::CURRENT_SCHEMA_VERSION`]
/// (da-4qq8v): FNV-1a of both, so another build's DDL or schema reads
/// as not laid.
const LAID: u64 = {
    let mut h = 0xcbf2_9ce4_8422_2325u64 ^ crate::migrations::CURRENT_SCHEMA_VERSION as u64;
    let mut f = 0;
    while f < EVERY_OPEN_SQL.len() {
        let bytes = EVERY_OPEN_SQL[f].as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            h = (h ^ bytes[i] as u64).wrapping_mul(0x100_0000_01b3);
            i += 1;
        }
        f += 1;
    }
    h
};
/// The schema objects a `laid` stamp counts: all but a kit's indices, which
/// [`Db::derive_kit_indices`] keeps.
const LAID_COUNT_SQL: &str =
    "(SELECT count(*) FROM sqlite_master WHERE name NOT LIKE 'kit!_%' ESCAPE '!')";
mod create_time_ids;
mod definition;
mod holder;
mod insert;
mod integrity;
mod kept;
pub use kept::keep_open;
mod kit;
mod kit_command;
mod kit_layout;
mod list;
mod lookup;
mod multi;
mod now;
mod progress;
pub use progress::with_progress;
mod query;
mod record;
mod rename;
mod rename_state;
mod row_mapper;
pub mod sidecar;
pub(crate) mod spec;
mod spec_states;
mod symbol_keys;
pub use spec_states::SpecStatesDrift;
pub(crate) use spec_states::{fill_spec_states, SPEC_STATES_SQL};
mod spool;
mod state;
mod stats_cache;
pub(crate) use stats_cache::STATS_CACHE_SQL;
mod dayview_kept;
pub use dayview_kept::KeptDay;
pub(crate) use dayview_kept::DAYVIEW_KEPT_SQL;
mod sync;
mod time;
mod tombstone;
mod types;
mod view;
pub(crate) mod write;
mod zone_timeline;
pub use write::{Seen, View, WriteBatch};

use std::cell::{Cell, OnceCell, RefCell};

use rusqlite::{params, Connection};

use crate::error::{DatumError, Result};

#[cfg(test)]
thread_local! {
    /// Run once by this thread's next open that lays the schema, between its
    /// backup and its migration: a test holds it there (da_f4izj1lz).
    pub(crate) static AFTER_BACKUP: Cell<Option<Box<dyn FnOnce()>>> = const { Cell::new(None) };
}

#[cfg(feature = "test-util")]
thread_local!(static FILES_OPENED: Cell<usize> = const { Cell::new(0) });

pub use crate::migrations::{MigrationReport, MAX_PRE_MIGRATION_BACKUPS};

pub use alias::{InstallAliasesReport, KitAliasOutcome, StoredAlias, ALIAS_FIELD};
pub use definition::{
    AttachmentEntry, SettingEntry, ATTACHMENT_FIELD, ATTACHMENT_MAX, COMMAND_FIELD, INDEX_FIELD,
    KIT_FIELD, SETTINGS, SETTING_FIELD, VIEW_FIELD,
};
pub use holder::lock_holder;
pub(crate) use kit::past_kit_indexes;
pub use kit::{
    take_dropped_kit_indexes, InstallReport, InstalledKit, InstalledKitIndex, KitFieldOutcome,
};
pub use kit_command::{
    validate_command, InstallCommandsReport, InstalledKitCommand, KitCommandOutcome,
};
pub use kit_layout::{InstallLayoutsReport, KitLayoutOutcome, LAYOUT_FIELD, LAYOUT_KIT_KEY};
pub use multi::{merge_group_key, merge_same_field_groups, Collision};
pub use now::{
    is_truthy, NowFieldActive, NowFieldIgnored, NowFieldTrackedFalse, NowFilter, NowSnapshot,
    SCHEMA_ID as NOW_SCHEMA_ID,
};
pub use record::{key_before, members, KeyDrift};
pub use rename::FieldRenamed;
pub use rename_state::StateRenamed;
pub use row_mapper::row_to_entry_public;
pub use spec::{has_meta_at, is_meta_field, Closer, META_FIELDS, SPEC_FIELD};
pub use spool::{busy, Drained, Spool};
pub use stats_cache::{CachedDay, CachedState, CachedSum, Dirty, Refill};
pub(crate) use sync::derive_all_conflicts;
pub use sync::vault::{vault_identity, CLEARS};
pub use sync::{
    account, canonical_json, chain, device_id, forget_invocation, ms_time, peers, row_diff,
    set_client_source, set_device_source, set_invocation, vault_round, writer, Apart, ApplySummary,
    DebugConflicts, FoldCheck, Named, Orphan, PendingJoin, Reentry, Runs, Stale, Version,
    REFOLD_AFTER_A_COMMAND,
};
pub use tombstone::{revert_in_tx, soft_delete_in_tx, take_back_in_tx, Steps};
pub use types::{
    AliasConflict, AliasConflictReason, ConflictStrategy, GroupColumn, GroupCount,
    HardReplaceCounts, InsertOutcome, KeyStrategies, ListParams, ReplaceCounts, RetimeFilter,
    Retimed, SaveSpecReport, TimeMetric, TimeOrderIssue, TimelineEntry, TrackedField,
    IGNORED_STATE_VALUE, NOT_FLAG_OR_META_SQL,
};
pub use view::{InstallViewsReport, InstalledView, KitViewOutcome, ViewResult};
pub use zone_timeline::{agreed_zone, NEIGHBOURS};

// `try_insert` is a `pub(crate)` free function in `insert.rs`; re-export it
// at `crate::db::try_insert` to preserve the historical import path used by
// `crate::migrations`.
pub(crate) use alias::new_alias_entry;
pub(crate) use definition::{definition_data, new_definition_entry};
pub use insert::check_bulk_entry;
pub(crate) use insert::try_insert;
pub(crate) use spec::{new_spec_entry, NOT_META_FIELD_SQL};
// The state-row column reader, shared by the SQL window behind `state_at`
// and the per-field cache in `crate::state` (da-u5l1o).
pub(crate) use state::{decode_state_row, read_state_columns, StateColumns};

// Canonical state-participation predicate + ordering (da-ylet), shared by
// every state oracle inside and outside the db module (`crate::state`,
// `crate::integrity`).
pub(crate) use types::{
    STATE_ORDER_NEWEST_FIRST, STATE_ORDER_OLDEST_FIRST, STATE_PARTICIPATION_SQL,
};

pub struct Db {
    /// Closed by [`Db`]'s drop, or handed back to be kept ([`keep_open`]).
    conn: std::mem::ManuallyDrop<Connection>,
    /// This handle's connection is kept when it drops (da-jm4sv).
    keep: bool,
    /// Records this handle's holds of the write lock (da-hyem1).
    holds: Option<std::sync::Arc<holder::Watch>>,
    /// The client a spec entry this handle writes is stamped with
    /// ([`Db::set_client_id`]); unset, the write says `local`.
    client_id: OnceCell<String>,
    /// What this open did to the schema, if anything. `None` when the DB
    /// was already current. datum-core never prints; the CLI reads this
    /// and tells the user (da-ksao).
    last_migration: Option<MigrationReport>,
    /// This open made the file: nothing was at its path before it.
    created: bool,
    /// Why this open's refold under a newer fold rule failed, when it did
    /// (da-sqpjt): the open goes on, and the CLI says so.
    refold_failed: RefCell<Option<String>>,
    /// The entries this open's rewrite of create-time ids could not save
    /// (da-06jxa): the open goes on, and the CLI says so.
    create_time_ids_left: RefCell<Vec<String>>,
    /// The file this handle was opened at, as it was named: what datum
    /// writes beside a database is beside this. `None` in memory.
    path: Option<std::path::PathBuf>,
    /// When this handle's run of sync apply chunks with no pause between
    /// them began, and when it last committed one (`sync_apply`, da-2ejbs).
    pub(crate) apply_run: Cell<Option<(std::time::Instant, std::time::Instant)>>,
    /// The file's length and modification time as an `immutable` open of
    /// it began ([`Db::open_read_only`]); `None` for any other handle.
    read_from: Option<(u64, std::time::SystemTime)>,
}

impl Drop for Db {
    fn drop(&mut self) {
        // SAFETY: taken here, once, and never read again.
        let conn = unsafe { std::mem::ManuallyDrop::take(&mut self.conn) };
        if let (true, Some(path)) = (self.keep, &self.path) {
            kept::give_back(&path.to_string_lossy(), conn);
        }
    }
}

/// The flag an open of the database at `path` adds: with `DATUM_DB_NOFOLLOW=1`
/// (da-bv58i) a database at a symbolic link is refused, naming it, and SQLite
/// opens it with `SQLITE_OPEN_NOFOLLOW`, so a link swapped in after the look
/// is refused too. Only the path's last component: a linked directory above
/// it is followed, as SQLite's flag does. Unset, a link is followed: a
/// database kept elsewhere and linked in is supported.
pub(crate) fn nofollow(path: &str) -> Result<rusqlite::OpenFlags> {
    if std::env::var_os("DATUM_DB_NOFOLLOW").is_none_or(|v| v != "1") {
        return Ok(rusqlite::OpenFlags::empty());
    }
    if sidecar::is_link(std::path::Path::new(path)) {
        return Err(DatumError::Other(format!(
            "{path} is a symbolic link, and DATUM_DB_NOFOLLOW=1 opens a database at none"
        )));
    }
    Ok(rusqlite::OpenFlags::SQLITE_OPEN_NOFOLLOW)
}

/// How long [`Db::open_read_only`] waits for a `-wal` or `-shm` alone to be
/// joined or gone. Measured under a `sync status` loop (da-tmahu): 0.07 ms at
/// the median, 25 ms at most, with 48 busy loops on 24 cores.
const WRITERS_INSTANT: std::time::Duration = std::time::Duration::from_millis(100);

/// A file's length and modification time.
fn stamp(path: &str) -> Result<(u64, std::time::SystemTime)> {
    let m = std::fs::metadata(path)?;
    Ok((m.len(), m.modified()?))
}

impl Db {
    /// Configure a file-backed connection for concurrent use (da-11qq).
    ///
    /// datum's design makes concurrency the normal mode — `--watch` loops
    /// read while the CLI writes — so every
    /// connection gets, explicitly and before any migration write:
    ///
    /// * `busy_timeout = 5000` — absorbs writer-vs-writer overlap instead
    ///   of surfacing SQLITE_BUSY. rusqlite happens to set this same 5s
    ///   default on open, but that is an internal detail of rusqlite —
    ///   datum's concurrency story shouldn't hinge on it. `sync run` alone
    ///   lowers it on its own connection, so a sync gives way to a person's
    ///   write rather than the reverse (`datum_sync::YIELD`, da-lk1s2).
    /// * `journal_mode = WAL` — readers never block the writer (in
    ///   rollback-journal mode a reader holding a transaction BUSYs any
    ///   writer). Persistent in the DB file, but set here rather than in
    ///   schema.sql so unmigrated opens and the migration walk itself run
    ///   under WAL too.
    /// * `synchronous = NORMAL` — the standard WAL pairing; fewer fsyncs
    ///   per commit with no integrity loss (WAL stays consistent on power
    ///   loss; at worst the last commit rolls back).
    ///
    /// All three pragmas cost microseconds — the CLI hot path stays
    /// instantaneous. (`execute_batch` because these pragmas return rows.)
    ///
    /// On wasm there is a fourth, `temp_store = MEMORY` (da-uhur). A WASI
    /// process has exactly one preopened directory and no temp directory at
    /// all, so the first query whose ephemeral table or sorter outgrows the
    /// page cache asks the VFS for a temp path and is answered
    /// `SQLITE_IOERR_GETTEMPPATH` (6410) — "disk I/O error", fatal, on a
    /// query that is merely large. `stats` did this on a ~20k-entry
    /// database in the browser. In memory there is nothing to ask the VFS
    /// for, and no query can reach that error again.
    ///
    /// `target_family = "wasm"` rather than `target_os = "wasi"`: the
    /// premise is not which WASI preview the shim implements but that a
    /// wasm build of datum has no host filesystem to spill into, which is
    /// true of every wasm target the CLI is compiled for. Native keeps
    /// SQLite's compile-time default (FILE), where a genuinely huge sort
    /// should spill to the disk that exists rather than eat the machine.
    ///
    /// And a fifth, `locking_mode = EXCLUSIVE` (da-o3sns): the connection
    /// takes its lock at the first read and keeps it until it closes. The
    /// browser already gives one process the files at a time, so the lock
    /// shuts nobody out — but released, SQLite took it again for every
    /// statement and re-read the file's header and size to check its cache:
    /// 100-250 times a command, each an OPFS call, ~3 ms of a command in a
    /// real profile and 90-280 ms in a private window, where every call is
    /// an IPC.
    ///
    /// And a sixth, `cache_size` of 64 MiB rather than SQLite's 2 MiB
    /// (da-89ujs). A process's cache is gone when it exits, and a write
    /// bigger than the cache read its pages again and spilled them early,
    /// each page an OPFS call: a 2k-op sync apply read 7,190 pages and wrote
    /// 2,410, against 152 and 1,740 with this. The cache grows only as pages
    /// are read; a small command stays small.
    ///
    /// Transactions are opened by `db::write` alone (da-8i7f0): a write
    /// IMMEDIATE, taking the lock at `BEGIN` where `busy_timeout` waits for
    /// it (da-5pulr: a DEFERRED write that read first fails at once with
    /// SQLITE_BUSY when another connection committed meanwhile), and a read
    /// DEFERRED, which takes no lock a writer waits on.
    fn configure_connection(conn: &mut Connection) -> Result<()> {
        // A bulk write runs a few dozen statements a row: the default 16
        // slots evicted each before its next use, and a statement on
        // `entries` compiles its triggers too (da-f4vrr).
        conn.set_prepared_statement_cache_capacity(256);
        conn.execute_batch(
            "PRAGMA busy_timeout = 5000;\n\
             PRAGMA journal_mode = WAL;\n\
             PRAGMA synchronous = NORMAL;\n\
             PRAGMA foreign_keys = ON;",
        )?;
        #[cfg(target_family = "wasm")]
        conn.execute_batch(
            "PRAGMA temp_store = MEMORY;\nPRAGMA locking_mode = EXCLUSIVE;\nPRAGMA cache_size = -65536;",
        )?;
        Ok(())
    }

    /// On WASI, every file opens through SQLite's `unix-none` VFS rather
    /// than the `unix-dotfile` its WASI build defaults to (da-dfmg8). That
    /// VFS reads the lock directory a connection made for itself as another
    /// process's reserved lock, and SQLite looks for a hot journal only
    /// once it holds that lock: so no journal was ever hot, and a write cut
    /// short — a tab closed, killed or crashed mid-commit — left its
    /// half-written pages for every process after to read, «database disk
    /// image is malformed». Nothing is given up: the lock directory lived
    /// in each process's own memory, so it never kept one process from
    /// another. The browser's OPFS handles and its Web Lock do that.
    fn choose_vfs() {
        #[cfg(feature = "test-util")]
        FILES_OPENED.with(|n| n.set(n.get() + 1));
        #[cfg(target_os = "wasi")]
        {
            static ONCE: std::sync::Once = std::sync::Once::new();
            // SAFETY: a VFS SQLite registered itself, found by name and made
            // the default before any connection is opened.
            ONCE.call_once(|| unsafe {
                let vfs = rusqlite::ffi::sqlite3_vfs_find(c"unix-none".as_ptr());
                assert!(!vfs.is_null(), "SQLite's WASI build has no unix-none VFS");
                rusqlite::ffi::sqlite3_vfs_register(vfs, 1);
            });
        }
    }

    /// How many files this thread has opened, every open passing
    /// [`Self::choose_vfs`]: for a test to count a command's (da-z75fs).
    #[cfg(feature = "test-util")]
    pub fn files_opened() -> usize {
        FILES_OPENED.with(Cell::get)
    }

    /// Open (or create) the database at the given path: on the connection
    /// kept for it, where one is ([`keep_open`]), migrated as a new one is.
    pub fn open(path: &str) -> Result<Self> {
        Self::open_with(path, nofollow(path)?)
    }

    /// [`Db::open`] of a database datum makes beside another and moves in
    /// (`.reentering`, da-j18ms): never through a link, opt-in or not, so
    /// one planted after datum removed the path is refused, naming it.
    pub(crate) fn open_own(path: &str) -> Result<Self> {
        Self::open_with(path, rusqlite::OpenFlags::SQLITE_OPEN_NOFOLLOW).map_err(|e| match e {
            DatumError::Db(rusqlite::Error::SqliteFailure(f, _))
                if f.extended_code == rusqlite::ffi::SQLITE_CANTOPEN_SYMLINK =>
            {
                DatumError::Other(sidecar::linked(std::path::Path::new(path)).to_string())
            }
            e => e,
        })
    }

    fn open_with(path: &str, nofollow: rusqlite::OpenFlags) -> Result<Self> {
        Self::choose_vfs();
        let created = !std::path::Path::new(path).exists();
        let (kept, keep) = kept::take(path);
        // A file gone since (removed, or emptied, which datum.day's `/data`
        // reads as gone) is no file the kept connection may go on reading:
        // it closes, and the open makes the file anew, as a process's did.
        let mut conn = match kept.filter(|_| !created) {
            Some(conn) => conn,
            None => Connection::open_with_flags(path, rusqlite::OpenFlags::default() | nofollow)?,
        };
        Self::configure_connection(&mut conn)?;
        let mut db = Db {
            holds: holder::watch(&mut conn, std::path::Path::new(path))?,
            conn: std::mem::ManuallyDrop::new(conn),
            keep,
            client_id: OnceCell::new(),
            apply_run: Cell::new(None),
            last_migration: None,
            created,
            refold_failed: Default::default(),
            create_time_ids_left: Default::default(),
            path: Some(path.into()),
            read_from: None,
        };
        db.last_migration = db.migrate(Some(std::path::Path::new(path)))?;
        db.after_wipe_owed();
        Ok(db)
    }

    /// Open the database without running migrations. Used by destructive
    /// recovery paths (`datum db purge`) that will rebuild the schema from
    /// scratch — auto-migrate on a half-state DB can fail before the
    /// recovery code has a chance to run. It still sets the journal mode,
    /// which is in the file's header: a reader that must not rewrite what
    /// it reads takes [`Db::open_read_only`].
    pub fn open_unmigrated(path: &str) -> Result<Self> {
        let nofollow = nofollow(path)?;
        Self::choose_vfs();
        let mut conn =
            Connection::open_with_flags(path, rusqlite::OpenFlags::default() | nofollow)?;
        Self::configure_connection(&mut conn)?;
        Ok(Db {
            holds: holder::watch(&mut conn, std::path::Path::new(path))?,
            conn: std::mem::ManuallyDrop::new(conn),
            keep: false,
            client_id: OnceCell::new(),
            apply_run: Cell::new(None),
            last_migration: None,
            created: false,
            refold_failed: Default::default(),
            create_time_ids_left: Default::default(),
            path: Some(path.into()),
            read_from: None,
        })
    }

    /// Open an existing database for reading only: no migration, no
    /// schema, no pragma that writes, and SQLite refuses every write on the
    /// handle. For readers that must not touch what they read, such as
    /// shell completion (`datum __complete`, da-bu09u). A missing file is an
    /// error, never a new database.
    ///
    /// A read-only open of a WAL database creates its `-wal` and `-shm`
    /// files when they are absent. Absent, and with no rollback journal to
    /// read either (WASI's every write, da-yajgu), the file is opened
    /// `immutable` and nothing is created beside it; SQLite then trusts the
    /// file not to change, so [`Db::changed_while_read`] says whether it
    /// did. Both there, a writer has the file open, and SQLite reads through
    /// them; one alone past [`WRITERS_INSTANT`], or either unreadable, is
    /// refused as the writer's (da-uxfj3). Beside a hot journal SQLite refuses the open
    /// (`SQLITE_READONLY_ROLLBACK`), as a read-only handle cannot roll it
    /// back: an error, never a cut write.
    pub fn open_read_only(path: &str) -> Result<Self> {
        use rusqlite::OpenFlags;
        let nofollow = nofollow(path)?;
        // Looked at, never opened (da-fgx1e): a process drops every POSIX
        // lock it holds on a file as it closes any descriptor of it, so a
        // look that opened the `-shm` of a database this process has open
        // too dropped its writer's locks, and the next process to open the
        // database truncated the `-shm` under that writer's map: SIGBUS.
        let beside = |ext: &str| -> std::io::Result<()> {
            let file = format!("{path}-{ext}");
            #[cfg(unix)]
            return match std::ffi::CString::new(file) {
                // SAFETY: a NUL-terminated path, read by `access` alone.
                Ok(c) if unsafe { libc::access(c.as_ptr(), libc::R_OK) } == 0 => Ok(()),
                Ok(_) => Err(std::io::Error::last_os_error()),
                Err(e) => Err(std::io::Error::other(e)),
            };
            #[cfg(not(unix))]
            std::fs::File::open(file).map(drop)
        };
        let there = |f: &std::io::Result<_>| !matches!(f, Err(e) if e.kind() == std::io::ErrorKind::NotFound);
        // A writer opening or closing the file has one alone for an instant:
        // waited out, as a refusal there says nothing about the database
        // (da-tmahu). One it cannot read is no instant.
        let began = std::time::Instant::now();
        let (wal, shm) = loop {
            let (wal, shm) = (beside("wal"), beside("shm"));
            let alone = there(&wal) != there(&shm) && (wal.is_ok() || shm.is_ok());
            if !alone || began.elapsed() >= WRITERS_INSTANT {
                break (wal, shm);
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        };
        match (there(&wal), there(&shm)) {
            (false, false) => {}
            (true, true) if wal.is_ok() && shm.is_ok() => {}
            _ => {
                let say = |f: &std::io::Result<_>, ext: &str| match f {
                    Ok(_) => format!("a -{ext}"),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => format!("no -{ext}"),
                    Err(e) => format!("a -{ext} it cannot read ({e})"),
                };
                return Err(DatumError::Other(format!(
                    "{path} is open in its writer's datum, or was left so, and this reader \
                     cannot read beside {} and {}: try again once its writer closes it, or \
                     its owner opens it once",
                    say(&wal, "wal"),
                    say(&shm, "shm")
                )));
            }
        }
        let checkpointed = !there(&wal)
            && std::fs::metadata(format!("{path}-journal")).map_or(true, |m| m.len() == 0);
        // A file whose stamp cannot be read is read unchecked, as before.
        let read_from = checkpointed.then(|| stamp(path).ok()).flatten();
        let escaped = path
            .replace('%', "%25")
            .replace('?', "%3f")
            .replace('#', "%23");
        let uri = format!(
            "file:{escaped}?mode=ro{}",
            if checkpointed { "&immutable=1" } else { "" }
        );
        Self::choose_vfs();
        let conn = Connection::open_with_flags(
            uri,
            OpenFlags::SQLITE_OPEN_READ_ONLY
                | OpenFlags::SQLITE_OPEN_NO_MUTEX
                | OpenFlags::SQLITE_OPEN_URI
                | nofollow,
        )?;
        Ok(Db {
            conn: std::mem::ManuallyDrop::new(conn),
            keep: false,
            holds: None,
            client_id: OnceCell::new(),
            apply_run: Cell::new(None),
            last_migration: None,
            created: false,
            refold_failed: Default::default(),
            create_time_ids_left: Default::default(),
            path: Some(path.into()),
            read_from,
        })
    }

    /// [`Db::open_read_only`] for a command that reads what the database
    /// holds (da-uxfj3): a schema other than this datum's is refused,
    /// naming both, as no migration may run on a reader's open.
    ///
    /// Its first read is tried twice: a writer that opened or closed
    /// between the look at its `-wal` and `-shm` and that read is looked at
    /// again.
    pub fn open_to_read(path: &str) -> Result<Self> {
        let open = || -> Result<(Self, u32)> {
            let db = Self::open_read_only(path)?;
            let at = crate::migrations::peek_schema_version(&db.conn)?;
            Ok((db, at))
        };
        let (db, at) = open().or_else(|_| open())?;
        let reads = crate::migrations::CURRENT_SCHEMA_VERSION;
        match at.cmp(&reads) {
            std::cmp::Ordering::Equal => Ok(db),
            std::cmp::Ordering::Less => Err(DatumError::IncompatibleSchema(format!(
                "{path} is at schema v{at} and this datum reads v{reads}: its owner opens it \
                 once to upgrade"
            ))),
            std::cmp::Ordering::Greater => Err(DatumError::IncompatibleSchema(format!(
                "{path} is at schema v{at}, newer than this datum's v{reads}: {}",
                crate::migrations::newer_schema_remedy(&db.conn)
            ))),
        }
    }

    /// Did the file an `immutable` open read change since it began? Then
    /// what was read may be half of a write (da-uxfj3). Always `false` for
    /// any other handle, whose reads SQLite keeps whole.
    pub fn changed_while_read(&self) -> bool {
        match (self.read_from, &self.path) {
            (Some(from), Some(path)) => stamp(&path.to_string_lossy()).ok() != Some(from),
            _ => false,
        }
    }

    /// Does SQLite refuse every write on this handle?
    pub fn read_only(&self) -> bool {
        self.conn.is_readonly(rusqlite::MAIN_DB).unwrap_or(false)
    }

    /// Can this process write the file at `path` and the directory it is
    /// in, as an open that writes needs (da-uxfj3)?
    pub fn writable(path: &std::path::Path) -> bool {
        let dir = (path.parent())
            .filter(|d| !d.as_os_str().is_empty())
            .unwrap_or(std::path::Path::new("."));
        #[cfg(unix)]
        return [path, dir].iter().all(|p| {
            use std::os::unix::ffi::OsStrExt;
            std::ffi::CString::new(p.as_os_str().as_bytes())
                // SAFETY: a NUL-terminated path, read by `access` alone.
                .is_ok_and(|c| unsafe { libc::access(c.as_ptr(), libc::W_OK) } == 0)
        });
        #[cfg(not(unix))]
        {
            let _ = dir;
            true
        }
    }

    /// Open an in-memory database (for tests).
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        let mut db = Db {
            conn: std::mem::ManuallyDrop::new(conn),
            keep: false,
            holds: None,
            client_id: OnceCell::new(),
            apply_run: Cell::new(None),
            last_migration: None,
            created: false,
            refold_failed: Default::default(),
            create_time_ids_left: Default::default(),
            path: None,
            read_from: None,
        };
        db.last_migration = db.migrate(None)?;
        Ok(db)
    }

    /// Call `log` with the time held and the rows written per table each
    /// time this handle lets go of the write lock after holding it `after`
    /// or longer (da-hyem1). A file-backed handle only, and not on wasm.
    pub fn on_long_hold(
        &self,
        after: std::time::Duration,
        log: impl Fn(std::time::Duration, &str) + Send + 'static,
    ) {
        if let Some(holds) = &self.holds {
            holds.on_long_hold(after, Box::new(log));
        }
    }

    /// Did this open make the file? `db migrate` says so (da-zg5ut).
    pub fn created(&self) -> bool {
        self.created
    }

    /// What the migration walk during [`Db::open`] did, or `None` if the
    /// database was already at the current schema version.
    pub fn last_migration(&self) -> Option<&MigrationReport> {
        self.last_migration.as_ref()
    }

    /// Why a refold under a newer fold rule ([`Db::refold_for_rule`]) on
    /// this connection failed, if one did since this was last asked: it was
    /// stamped all the same (da-sqpjt), so it is said once.
    pub fn refold_failed(&self) -> Option<String> {
        self.refold_failed.take()
    }

    /// Bring the schema to [`crate::migrations::CURRENT_SCHEMA_VERSION`],
    /// snapshotting the file first when there is real work to do.
    ///
    /// `db_path` is `None` only for in-memory databases, which are always
    /// created fresh at the current version and so never migrate.
    ///
    /// [`EVERY_OPEN_SQL`] is laid only where `_meta` `laid` does not hold
    /// [`LAID`] and the count of schema objects now there (da-4qq8v): so
    /// another build, another schema version or a dropped trigger lays it
    /// again, and a file this build laid reads one row. The passes
    /// after it run on every open: a kit index is derived from definitions a
    /// sync may have brought, and the fold rule's triggers are the
    /// connection's.
    fn migrate(&self, db_path: Option<&std::path::Path>) -> Result<Option<MigrationReport>> {
        let laid: bool = self
            .conn
            .query_row(
                &format!(
                    "SELECT (SELECT value FROM _meta WHERE key = 'schema_version') = ?1
                        AND (SELECT value FROM _meta WHERE key = 'laid') = ?2 || ':' || {LAID_COUNT_SQL}"
                ),
                params![crate::migrations::CURRENT_SCHEMA_VERSION.to_string(), format!("{LAID:016x}")],
                |row| row.get::<_, Option<bool>>(0),
            )
            .ok()
            .flatten()
            .unwrap_or(false);
        let mut report = if laid { None } else { self.lay(db_path)? };
        // A kit index is this device's, derived from the definitions the
        // file holds (da-fwwtn). One that will not build is no reason not
        // to open: it is only an index.
        let _ = self.derive_kit_indices();
        self.fold_rule_at_open()?;
        self.rewrite_create_time_ids()?;
        self.rename_symbol_keys()?;
        // Retention runs only after the migration succeeded — we never
        // delete an old snapshot to make room for one that may be needed.
        if let (Some(report), Some(path)) = (&mut report, db_path) {
            report.pruned = crate::migrations::prune_pre_migration_backups(path);
            report.unfinished = crate::migrations::unfinished_snapshots(path);
        }
        Ok(report)
    }

    /// [`Db::migrate`]'s walk and DDL, then the `laid` stamp: what the walk
    /// did, `None` where it did nothing.
    fn lay(&self, db_path: Option<&std::path::Path>) -> Result<Option<MigrationReport>> {
        // Reject pre-refactor entries tables (which have an `id` column):
        // this refactor drops ULID entirely and slug is now PK. Silent
        // migration would lose or re-key data unpredictably; the user must
        // delete the DB and re-create it.
        let legacy_entries_sql: String = self
            .conn
            .query_row(
                "SELECT sql FROM sqlite_master WHERE type='table' AND name='entries'",
                [],
                |row| row.get(0),
            )
            .unwrap_or_default();
        if !legacy_entries_sql.is_empty() {
            let upper = legacy_entries_sql.to_uppercase();
            // The pre-refactor schema named the ULID column `id` as the PK.
            // Our new schema has no such column.
            if upper.contains(" ID ") || upper.contains("\tID\t") || upper.contains("(ID ") {
                return Err(DatumError::IncompatibleSchema(
                    "legacy entries table with `id` column found; this version drops ULID \
                     and uses slug as PK. Delete the DB and recreate it, or migrate from a \
                     backup with `datum db v2import`."
                        .to_string(),
                ));
            }
        }

        // Stamp / advance the schema version. `infer_legacy_version`
        // short-circuits a fresh DB (no datum tables yet) to
        // CURRENT_SCHEMA_VERSION; legacy DBs walk their column-add probes
        // forward. Migrations add or rebuild the tables they need, so we
        // run them BEFORE schema.sql — no pre-flight ALTER hacks required.
        // Snapshot BEFORE the first write. A migration that runs without
        // its backup is the failure this guards against, so a backup
        // error aborts the open rather than being logged and ignored.
        let to = crate::migrations::CURRENT_SCHEMA_VERSION;
        let mut from = crate::migrations::peek_schema_version(&self.conn)?;
        // Held until the migration is in: an opener that waited here finds
        // it done, and takes no backup of its own (da_f4izj1lz).
        let _lock = match db_path {
            Some(path) if from < to => {
                let lock = crate::migrations::lock_migration(path);
                from = crate::migrations::peek_schema_version(&self.conn)?;
                lock
            }
            _ => None,
        };
        let backup_path = match db_path {
            Some(path) if from < to => Some(crate::migrations::backup_before_migration(
                &self.conn, path, from, to,
            )?),
            _ => None,
        };
        #[cfg(test)]
        if let Some(hold) = AFTER_BACKUP.take() {
            hold();
        }

        if from < to {
            kit::drop_kit_indexes(&self.conn)?;
        }
        let applied = crate::migrations::migrate_to_current(&self.conn)?;
        // schema.sql lands the final shape: any indexes / tables the
        // migration registry doesn't create (because they were always part
        // of schema.sql since they were introduced) are filled in here.
        // CREATE … IF NOT EXISTS keeps the pass idempotent on already-current
        // databases.
        for sql in EVERY_OPEN_SQL {
            self.conn.execute_batch(sql)?;
        }
        // Not waited for: with the lock another's, the next open lays and
        // stamps again.
        let _ = spool::waiting(&self.conn, std::time::Duration::ZERO, || {
            self.conn.execute(
                &format!(
                    "INSERT INTO _meta (key, value) SELECT 'laid', ?1 || ':' || {LAID_COUNT_SQL}
                     WHERE true ON CONFLICT(key) DO UPDATE SET value = excluded.value"
                ),
                params![format!("{LAID:016x}")],
            )
        });
        Ok((!applied.is_empty()).then(|| MigrationReport {
            from_version: from,
            to_version: to,
            backup_path,
            applied,
            pruned: Vec::new(),
            unfinished: Vec::new(),
        }))
    }

    /// Borrow the underlying connection. Low-level — callers should prefer
    /// the typed API; this is intended for `datum db migrate`, `datum db info`,
    /// and other schema-level tooling.
    pub fn conn(&self) -> &rusqlite::Connection {
        &self.conn
    }

    /// The connection to hook, which rusqlite takes `&mut` (a test's count).
    #[cfg(test)]
    pub(crate) fn conn_mut(&mut self) -> &mut rusqlite::Connection {
        &mut self.conn
    }

    /// The file this handle was opened at; `None` for an in-memory database.
    pub fn path(&self) -> Option<&std::path::Path> {
        self.path.as_deref()
    }

    /// Current stored schema version, read fresh from `_meta`.
    pub fn schema_version(&self) -> Result<u32> {
        match crate::migrations::read_schema_version(&self.conn)? {
            Some(v) => Ok(v),
            None => Ok(crate::migrations::CURRENT_SCHEMA_VERSION),
        }
    }

    /// Drop every table in the file and rebuild the schema from scratch.
    /// Used by `datum db purge`. Caller is responsible for warning about
    /// data loss before invoking this.
    ///
    /// Every table, read from the file rather than listed here: sync's
    /// `ops` carry each change's effect and the chain, and `sync_local` the
    /// endpoint key, so a purge that kept them kept the data and the
    /// membership both (da-8v7ua). The purged copy mints a new key on its
    /// next sync and is a new copy, in no chain.
    ///
    /// And nothing of them stays in the file, as deleting it would leave
    /// nothing (da-nc8i1): a dropped table's pages are only marked free, so
    /// `VACUUM` rewrites the file without them, and the `-wal`, which holds
    /// earlier images of those pages, is checkpointed and truncated. The
    /// file itself stays: a running `sync run` holds it open, and reads its
    /// changed endpoint key through that handle. A reader that will not let
    /// the checkpoint finish within `busy_timeout` is an error, and a
    /// second purge finishes the job.
    ///
    /// The drops and the new schema are ONE transaction (da-dfmg8): dropped
    /// one at a time, a DROP that failed — on a corrupt page, which DROP
    /// walks every page of a table to meet — kept the tables after it and
    /// not `_meta` or `entries` before them, and every open after read that
    /// file as schema v7 and refused to migrate it.
    pub fn force_recreate_schema(&self) -> Result<Vec<String>> {
        self.recreate_schema_with(|_| Ok(()))
    }

    /// [`Db::force_recreate_schema`], with `within` run in its transaction
    /// on the new schema before it commits: what it writes lands with the
    /// purge or not at all (`db purge --rejoin`, da-qjxfx).
    pub(crate) fn recreate_schema_with(
        &self,
        within: impl FnOnce(&Connection) -> Result<()>,
    ) -> Result<Vec<String>> {
        // One transaction over the whole file, by design (da-dfmg8 above).
        let tables = write::whole(&self.conn, |tx| {
            let tables: Vec<String> = tx
                .prepare(
                    "SELECT name FROM sqlite_master WHERE type = 'table' \
                 AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\' ORDER BY name",
                )?
                .query_map([], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            // IF EXISTS: dropping a virtual table drops its shadow tables,
            // which are later in the list (da-k3uqd).
            for t in &tables {
                let t = t.replace('"', "\"\"");
                tx.execute(&format!("DROP TABLE IF EXISTS \"{t}\""), [])?;
            }
            for sql in EVERY_OPEN_SQL {
                tx.execute_batch(sql)?;
            }
            crate::migrations::set_schema_version(tx, crate::migrations::CURRENT_SCHEMA_VERSION)?;
            within(tx)?;
            Ok(tables)
        })?;
        self.conn.execute_batch("VACUUM")?;
        // A kit index is this device's, derived from the definitions the
        // file holds (da-fwwtn). One that will not build is no reason not
        // to open: it is only an index.
        let _ = self.derive_kit_indices();
        // The first column is `busy`: 1 when a reader kept the checkpoint
        // from finishing. No row from an SQLite built without WAL,
        // datum.day's: it has no `-wal` to truncate.
        use rusqlite::OptionalExtension;
        let busy: Option<i64> = self
            .conn
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| row.get(0))
            .optional()?;
        if busy.is_some_and(|busy| busy != 0) {
            return Err(DatumError::Other(
                "the database is purged and usable, empty, but another process is reading \
                 it, so its -wal file still holds old pages: run the purge again to clear them"
                    .to_string(),
            ));
        }
        Ok(tables)
    }
}
