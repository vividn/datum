//! `Db::open_read_only` beside a writer (da-uxfj3): a reader reads through
//! the `-wal` and `-shm` of a writer that has the file open, refuses when it
//! cannot, and an `immutable` read knows when the file changed under it.

use datum_core::db::Db;

fn writer(path: &std::path::Path) -> Db {
    let db = Db::open(path.to_str().unwrap()).unwrap();
    db.conn()
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS t(x);
             WITH RECURSIVE s(v) AS (SELECT 1 UNION ALL SELECT v + 1 FROM s WHERE v < 5000)
             INSERT INTO t SELECT 1 FROM s;",
        )
        .unwrap();
    db
}

fn sum(db: &Db) -> i64 {
    db.conn()
        .query_row("SELECT sum(x) FROM t", [], |r| r.get(0))
        .unwrap()
}

/// A writer mid-transaction, its uncommitted pages spilled into the `-wal`:
/// the reader reads what was committed.
#[test]
fn a_reader_reads_the_committed_state_through_a_writers_open_transaction() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("town.db");
    let w = writer(&path);
    w.conn()
        .execute_batch("PRAGMA cache_size = 1; BEGIN IMMEDIATE; UPDATE t SET x = 2;")
        .unwrap();
    for f in ["town.db-wal", "town.db-shm"] {
        assert!(dir.path().join(f).exists(), "no {f} beside a writer");
    }
    let r = Db::open_read_only(path.to_str().unwrap()).unwrap();
    assert_eq!(sum(&r), 5000, "read the open transaction's pages");
    assert!(!r.changed_while_read());
    w.conn().execute_batch("ROLLBACK").unwrap();
}

/// A checkpointed file is read `immutable`, which SQLite trusts not to
/// change: a write that lands on it meanwhile is noticed, never trusted.
#[test]
fn a_write_landing_during_an_immutable_read_is_noticed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("town.db");
    drop(writer(&path));
    assert!(!dir.path().join("town.db-wal").exists());
    let r = Db::open_read_only(path.to_str().unwrap()).unwrap();
    assert_eq!(sum(&r), 5000);
    assert!(!r.changed_while_read(), "a read no write met");
    // Past a coarse clock's tick, so the write's mtime is another.
    std::thread::sleep(std::time::Duration::from_millis(20));
    drop(writer(&path));
    assert!(!dir.path().join("town.db-wal").exists());
    assert!(
        r.changed_while_read(),
        "a write during the read went unnoticed"
    );
    let again = Db::open_read_only(path.to_str().unwrap()).unwrap();
    assert_eq!(sum(&again), 10000);
    assert!(!again.changed_while_read());
}

/// A `-shm` with no `-wal` is a writer opening or closing the file: the
/// reader refuses, saying so, and creates nothing.
#[test]
fn a_reader_refuses_a_shm_with_no_wal_as_its_writers() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("town.db");
    drop(writer(&path));
    std::fs::write(dir.path().join("town.db-shm"), b"").unwrap();
    let err = Db::open_read_only(path.to_str().unwrap())
        .err()
        .expect("read beside a lone -shm");
    assert!(
        err.to_string().contains("open in its writer's datum"),
        "{err}"
    );
    assert!(!dir.path().join("town.db-wal").exists());
}

/// A writer closing the file leaves a `-wal` alone for an instant, and a
/// reader in it reads on (da-tmahu). Tried five times, as a loaded box can hold
/// the thread past the wait; with no wait every try is refused.
#[test]
fn a_reader_waits_out_a_writers_instant_with_a_wal_alone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("town.db");
    drop(writer(&path));
    let wal = dir.path().join("town.db-wal");
    let read = (0..5).any(|_| {
        std::fs::write(&wal, b"").unwrap();
        let closing = {
            let wal = wal.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(20));
                std::fs::remove_file(wal).unwrap();
            })
        };
        let opened = Db::open_read_only(path.to_str().unwrap());
        closing.join().unwrap();
        opened.is_ok()
    });
    assert!(
        read,
        "refused a -wal alone that went within 20 ms, five times"
    );
}

/// A `-wal` a crash left alone does not go: past the wait it is refused.
#[test]
fn a_reader_refuses_a_wal_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("town.db");
    drop(writer(&path));
    std::fs::write(dir.path().join("town.db-wal"), b"").unwrap();
    let err = Db::open_read_only(path.to_str().unwrap())
        .err()
        .expect("read beside a lone -wal");
    assert!(err.to_string().contains("a -wal and no -shm"), "{err}");
}

/// The look at a writer's `-wal` and `-shm` opens neither (da-fgx1e). A
/// process drops every POSIX lock it holds on a file as it closes any
/// descriptor of it, so a read-only open beside its own writer — a `sync
/// run` reading each chain of its install, its own among them, for a grant
/// — dropped the writer's locks on the `-shm`. The next process to open the
/// database took the `-shm` for unused and truncated it, and the run died of
/// SIGBUS.
#[cfg(target_os = "linux")]
#[test]
fn a_read_only_open_beside_its_own_processs_writer_leaves_the_writers_locks() {
    use std::os::unix::fs::MetadataExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("town.db");
    let w = writer(&path);
    let shm = std::fs::metadata(dir.path().join("town.db-shm")).unwrap();
    // Does this process hold a lock on the `-shm`? Asked of the kernel on
    // the writer's own descriptor of it, so nothing is opened or closed to
    // ask: an OFD lock's owner is the descriptor, not the process, so the
    // query meets the process's POSIX locks. `/proc/locks` was read a page
    // at a time, and another process's locks changing between two pages
    // skipped this one's line (da-nvcb0).
    let held = || {
        std::fs::read_dir("/proc/self/fd")
            .unwrap()
            .flatten()
            .any(|e| {
                let Ok(fd) = e.file_name().to_string_lossy().parse::<i32>() else {
                    return false;
                };
                if !std::fs::metadata(e.path())
                    .is_ok_and(|m| m.dev() == shm.dev() && m.ino() == shm.ino())
                {
                    return false;
                }
                // SAFETY: a zeroed `flock` is a valid one to fill in.
                let mut lock: libc::flock = unsafe { std::mem::zeroed() };
                lock.l_type = libc::F_WRLCK as _;
                lock.l_whence = libc::SEEK_SET as _;
                // SAFETY: `fd` is open, and `lock` a `flock` F_OFD_GETLK fills in.
                (unsafe { libc::fcntl(fd, libc::F_OFD_GETLK, &mut lock) }) == 0
                    && lock.l_type != libc::F_UNLCK as libc::c_short
                    && lock.l_pid == std::process::id() as i32
            })
    };
    assert!(held(), "the writer holds no lock on its -shm to keep");
    let r = Db::open_read_only(path.to_str().unwrap()).unwrap();
    assert_eq!(sum(&r), 5000);
    drop(r);
    assert!(
        held(),
        "a read-only open dropped its writer's locks on the -shm"
    );
    assert_eq!(sum(&w), 5000);
}

/// A copy in no chain has no sync endpoint yet: counting what it holds, as a
/// sign-in does before it joins one, makes none (da_7qwl86wl).
#[test]
fn what_a_copy_holds_is_counted_on_a_file_it_cannot_write() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("town.db");
    drop(writer(&path));
    let r = Db::open_read_only(path.to_str().unwrap()).unwrap();
    assert_eq!(r.sync_holds().unwrap(), 0);
}
