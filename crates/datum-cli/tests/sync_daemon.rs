//! `datum sync daemon` (da-vd2sn): the systemd user unit written to a
//! throwaway home, `systemctl` and `loginctl` faked on PATH so nothing
//! reaches a real service manager. Linux only: that is the unit's platform.
#![cfg(target_os = "linux")]

use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Output, Stdio};

use tempfile::TempDir;

use crate::sync_net::{claim_port, eventually};

/// A long-running `datum`, killed when dropped.
struct Killed(Child);

impl Drop for Killed {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Home {
    tmp: TempDir,
    port: u16,
    _claim: std::net::TcpListener,
}

impl Home {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let bin = tmp.path().join("bin");
        std::fs::create_dir(&bin).unwrap();
        let log = tmp.path().join("ctl.log");
        for (name, body) in [
            (
                "systemctl",
                format!("echo \"systemctl $*\" >> {}", log.display()),
            ),
            ("loginctl", "echo no".to_string()),
            ("cargo", "true".to_string()),
        ] {
            let path = bin.join(name);
            std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let (port, _claim) = claim_port();
        Self { tmp, port, _claim }
    }

    fn path(&self, p: &str) -> PathBuf {
        self.tmp.path().join(p)
    }

    fn service(&self) -> PathBuf {
        self.path("config/systemd/user/datum-sync.service")
    }

    fn log(&self) -> String {
        std::fs::read_to_string(self.path("ctl.log")).unwrap_or_default()
    }

    fn command(&self, program: impl AsRef<std::ffi::OsStr>) -> Command {
        let mut c = Command::new(program);
        let path = format!(
            "{}:{}",
            self.path("bin").display(),
            std::env::var("PATH").unwrap_or_default()
        );
        c.env("PATH", path)
            .env("HOME", self.path("home"))
            .env("XDG_CONFIG_HOME", self.path("config"))
            .env("XDG_DATA_HOME", self.path("xdgdata"))
            .env("DATUM_HOME", self.path("data"))
            .env("DATUM_CONFIG_HOME", self.path("dc%onf"))
            .env("DATUM_DB", self.path("data/data.db"))
            .env("NO_COLOR", "1")
            .env("DATUM_SYNC_BIND", format!("127.0.0.1:{}", self.port))
            .env("USER", "tester")
            .env_remove("DATUM_DB_NOFOLLOW")
            .env_remove("DATUM_SYNC_NO_DAEMON");
        c
    }

    fn datum(&self, args: &[&str], env: &[(&str, &str)]) -> Output {
        let mut c = self.command(env!("CARGO_BIN_EXE_datum"));
        c.args(args).envs(env.iter().copied()).output().unwrap()
    }

    fn ok(&self, args: &[&str]) -> String {
        let out = self.datum(args, &[]);
        assert!(out.status.success(), "{args:?}: {out:?}");
        String::from_utf8(out.stdout).unwrap()
    }

    fn spawn(&self, args: &[&str], env: &[(&str, &str)]) -> Killed {
        let mut c = self.command(env!("CARGO_BIN_EXE_datum"));
        c.args(args).envs(env.iter().copied());
        c.stdout(Stdio::piped()).stderr(Stdio::piped());
        Killed(c.spawn().unwrap())
    }

    /// An invite serving, its ticket, and its stdout: kept open until the
    /// join is done, since the invite prints past the ticket, and a closed
    /// pipe ends it before it serves (exit 141, da-aa2hw).
    fn inviting(&self, env: &[(&str, &str)]) -> (Killed, BufReader<ChildStdout>, String) {
        let mut inviting = self.spawn(&["sync", "chain", "invite"], env);
        let mut out = BufReader::new(inviting.0.stdout.take().unwrap());
        let ticket = (&mut out)
            .lines()
            .map_while(Result::ok)
            .find_map(|l| {
                Some(
                    l.split("datum sync chain join ")
                        .nth(1)?
                        .trim()
                        .trim_matches('\'')
                        .to_string(),
                )
            })
            .unwrap();
        (inviting, out, ticket)
    }

    /// A first invite, served for a second and expiring: its stderr.
    fn invite(&self, env: &[(&str, &str)]) -> String {
        let out = self.datum(&["sync", "chain", "invite", "--expires", "1s"], env);
        String::from_utf8(out.stderr).unwrap()
    }
}

/// An installer's versioned binaries behind a link (da-tmmzh): this datum as
/// `v1/datum` and `v2/datum`, hard links beside the
/// build so nothing is copied, and `link` → v1. `upgrade` moves the link to
/// v2 and deletes v1, as a cleanup keeping one version does. The link's
/// directory and the one above it, the test's home, are set to 0755,
/// whatever the umask, so a unit names the link (da-d1uhd).
pub(crate) struct Versions {
    dir: TempDir,
    pub link: PathBuf,
}

impl Versions {
    pub fn new(link: PathBuf) -> Self {
        let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        for v in ["v1", "v2"] {
            let at = dir.path().join(v);
            std::fs::create_dir(&at).unwrap();
            std::fs::hard_link(env!("CARGO_BIN_EXE_datum"), at.join("datum")).unwrap();
        }
        std::os::unix::fs::symlink(dir.path().join("v1/datum"), &link).unwrap();
        Versions::mode_dir(link.parent().unwrap(), 0o755);
        Versions::mode_dir(&link, 0o755);
        Self { dir, link }
    }

    /// The directory `path` is in, set to `mode`.
    pub fn mode_dir(path: &Path, mode: u32) {
        let dir = path.parent().unwrap();
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    pub fn upgrade(&self) {
        std::fs::remove_file(&self.link).unwrap();
        std::os::unix::fs::symlink(self.dir.path().join("v2/datum"), &self.link).unwrap();
        std::fs::remove_dir_all(self.dir.path().join("v1")).unwrap();
    }
}

/// A unit carries `DATUM_DB_NOFOLLOW` from the shell that installed it, and
/// only when it was set (da-7t61y): a service inherits no shell.
#[test]
fn the_unit_carries_nofollow_only_when_set() {
    let h = Home::new();
    h.ok(&["sync", "daemon", "install"]);
    let service = std::fs::read_to_string(h.service()).unwrap();
    assert!(!service.contains("DATUM_DB_NOFOLLOW"), "{service}");
    let out = h.datum(
        &["sync", "daemon", "install"],
        &[("DATUM_DB_NOFOLLOW", "1")],
    );
    assert!(out.status.success(), "{out:?}");
    let service = std::fs::read_to_string(h.service()).unwrap();
    assert!(
        service.contains("\nEnvironment=\"DATUM_DB_NOFOLLOW=1\"\n"),
        "{service}"
    );
}

#[test]
fn install_status_and_uninstall() {
    let h = Home::new();
    assert!(h
        .ok(&["sync", "daemon", "status"])
        .contains("not installed"));

    let said = h.ok(&["sync", "daemon", "install"]);
    assert!(said.contains("systemd user service datum-sync"), "{said}");
    assert!(said.contains(&h.service().display().to_string()), "{said}");
    let service = std::fs::read_to_string(h.service()).unwrap();
    let exe = Path::new(env!("CARGO_BIN_EXE_datum")).display().to_string();
    assert!(
        service.contains(&format!("ExecStart=\"{exe}\" sync daemon run")),
        "{service}"
    );
    for (var, dir) in [
        ("DATUM_HOME", "data"),
        ("DATUM_CONFIG_HOME", "dc%onf"),
        ("XDG_DATA_HOME", "xdgdata"),
        ("XDG_CONFIG_HOME", "config"),
    ] {
        // systemd would read a lone `%` as a specifier.
        let dir = h.path(dir).display().to_string().replace('%', "%%");
        let line = format!("Environment=\"{var}={dir}\"");
        assert!(service.contains(&line), "{line}: {service}");
    }
    for call in [
        "--user daemon-reload",
        "--user enable datum-sync.service",
        "--user restart datum-sync.service",
    ] {
        assert!(h.log().contains(call), "{call}: {}", h.log());
    }

    let status = h.ok(&["sync", "daemon", "status"]);
    for line in [
        "installed: the systemd user service datum-sync",
        "running",
        "0 chained database(s)",
        "`loginctl enable-linger`",
    ] {
        assert!(status.contains(line), "{line}: {status}");
    }

    let said = h.ok(&["sync", "daemon", "uninstall"]);
    assert!(said.contains("removed the systemd user service"), "{said}");
    // None of them opened the active database, so none created it.
    assert!(!h.path("data/data.db").exists());
    assert!(!h.service().exists());
    assert!(h.log().contains("--user disable --now datum-sync.service"));
    assert!(h
        .ok(&["sync", "daemon", "status"])
        .contains("not installed"));
    assert!(h
        .ok(&["sync", "daemon", "uninstall"])
        .contains("not installed"));
}

#[test]
fn the_first_invite_installs_it_and_says_so() {
    let h = Home::new();
    let said = h.invite(&[]);
    assert!(
        said.contains("sync now runs in the background (systemd user service datum-sync)"),
        "{said}"
    );
    assert!(h.service().exists());
    let status = h.ok(&["sync", "daemon", "status"]);
    assert!(status.contains("1 chained database(s): data"), "{status}");

    // Not the first: a copy already in a chain leaves an uninstall alone.
    h.ok(&["sync", "daemon", "uninstall"]);
    assert!(!h.invite(&[]).contains("background"));
    assert!(!h.service().exists());
}

#[test]
fn no_daemon_skips_the_install() {
    let h = Home::new();
    assert!(!h
        .invite(&[("DATUM_SYNC_NO_DAEMON", "1")])
        .contains("background"));
    assert!(!h.service().exists());
    assert!(h.log().is_empty(), "{}", h.log());
}

/// A join admitted whose first sync then fails is still a member, and a
/// member the daemon does not serve is one the others time out on (da-shfv4).
/// The first sync fails as in `sync_net`'s `slow_first_sync`: the joiner
/// applies 300 ops at 20 ms each with no keepalives, on a 3 s timeout.
#[test]
fn a_join_whose_first_sync_fails_still_installs_it() {
    let (a, b) = (Home::new(), Home::new());
    for i in 0..300 {
        a.ok(&["occur", "step", &format!("n={i}")]);
    }
    let slow = [
        ("DATUM_SYNC_TIMEOUT_S", "3"),
        ("DATUM_SYNC_TEST_APPLY_DELAY_MS", "20"),
        ("DATUM_SYNC_TEST_KEEPALIVE", "0"),
    ];
    let (inviting, _out, ticket) = a.inviting(&slow);
    let joined = b.datum(&["sync", "chain", "join", &ticket], &slow);
    drop(inviting);
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&joined.stdout),
        String::from_utf8_lossy(&joined.stderr)
    );
    assert!(!joined.status.success(), "{said}");
    assert!(said.contains("paired with"), "{said}");
    assert!(said.contains("sync now runs in the background"), "{said}");
    assert!(b.service().exists());
}

/// `join` installs the daemon as it keeps the join (da-4qpwf), not after
/// its first sync (da-qr7gz): killed while that sync runs it has left the daemon, which
/// kept off the database for as long as the `join` lived, and finishes
/// the join. The joiner applies 300 ops at 20 ms each: six seconds to be
/// killed in.
#[test]
fn a_join_killed_at_its_first_sync_left_the_daemon_which_finishes_it() {
    let (a, b) = (Home::new(), Home::new());
    for i in 0..300 {
        a.ok(&["occur", "step", &format!("n={i}")]);
    }
    let (inviting, _out, ticket) = a.inviting(&[]);
    let slow = [("DATUM_SYNC_TEST_APPLY_DELAY_MS", "20")];
    let mut joining = b.spawn(&["sync", "chain", "join", &ticket], &slow);
    // Read no further, and kept open: a closed stderr would end the join.
    let mut err = BufReader::new(joining.0.stderr.take().unwrap());
    let said = (&mut err)
        .lines()
        .map_while(Result::ok)
        .any(|l| l.contains("sync now runs in the background"));
    assert!(said, "the join ended without installing the daemon");
    // Installed as the join is kept (da-4qpwf); once admitted, with the
    // first sync still to finish, the daemon leaves the database to the
    // `join` meanwhile.
    // Joining, or a member already: a join holds the chain's records before
    // the first round (da_baqj2fba), and `a` signed its entries after them.
    let joined =
        |s: &str| s.contains("joining a sync chain through") || s.starts_with("sync chain ");
    let start = std::time::Instant::now();
    let status = loop {
        let status = b.ok(&["sync", "status"]);
        if joined(&status) {
            break status;
        }
        assert!(start.elapsed().as_secs() < 10, "{status}");
        std::thread::sleep(std::time::Duration::from_millis(100));
    };
    assert!(!status.contains("waiting for its first sync"), "{status}");
    let daemon = b.ok(&["sync", "daemon", "status"]);
    assert!(daemon.contains("0 chained database(s)"), "{daemon}");

    drop(joining);
    // Killed, it left its lock's file behind, let go: the daemon reads past it.
    assert!(b.path("data/data.db.joining").exists());
    assert!(b.service().exists());
    assert!(b
        .log()
        .contains("systemctl --user restart datum-sync.service"));
    let status = b.ok(&["sync", "status"]);
    assert!(joined(&status), "{status}");
    let daemon = b.ok(&["sync", "daemon", "status"]);
    assert!(daemon.contains("1 chained database(s): data"), "{daemon}");

    drop(inviting);
    let _a_runs = a.spawn(&["sync", "run"], &[]);
    let _b_runs = b.spawn(&["sync", "daemon", "run"], &[]);
    eventually("the daemon finishing the join", || {
        b.ok(&["sync", "status"]).contains("  synced  ")
    });
    assert!(b.ok(&["tail", "-n", "1"]).contains("step"));
}

/// A writer opening or closing the file has a `-wal` and no `-shm` for an
/// instant, which refuses a read-only look. A daemon starting in that instant
/// looks again at once, where it took the copy for unchained and left it a
/// minute (da-mtsgn).
#[test]
fn a_look_a_writer_refuses_costs_the_daemon_no_minute() {
    let h = Home::new();
    // Not the database a command opens first, which would take up the `-wal`.
    let other = h.path("data/other.db");
    h.datum(
        &["sync", "chain", "invite", "--expires", "1s"],
        &[("DATUM_DB", other.to_str().unwrap())],
    );
    let wal = h.path("data/other.db-wal");
    assert!(!wal.exists());
    std::fs::write(&wal, "").unwrap();
    let mut daemon = h.spawn(&["sync", "daemon", "run"], &[]);
    let err = BufReader::new(daemon.0.stderr.take().unwrap());
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        err.lines()
            .map_while(Result::ok)
            .try_for_each(|l| tx.send(l))
    });
    std::thread::sleep(std::time::Duration::from_millis(500));
    std::fs::remove_file(&wal).unwrap();
    while !rx
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("the daemon taking the copy up within 10s")
        .ends_with("other.db: syncing")
    {}
}

/// An open invite holds the copy as `join` does (da-apd52): a daemon
/// serving it too binds its endpoint key in a second process and may admit
/// the joiner itself, and the invite, having seen nothing, waits out its
/// expiry. Redeemed, the invite says so and exits, and the daemon takes the
/// database up; expired, as `the_first_invite_installs_it_and_says_so` reads.
#[test]
fn an_open_invite_keeps_the_daemon_off_the_copy() {
    let (a, b) = (Home::new(), Home::new());
    let (mut inviting, out, ticket) = a.inviting(&[]);
    let daemon = a.ok(&["sync", "daemon", "status"]);
    assert!(daemon.contains("0 chained database(s)"), "{daemon}");

    b.ok(&["sync", "chain", "join", &ticket]);
    let said: Vec<String> = out.lines().map_while(Result::ok).collect();
    assert!(inviting.0.wait().unwrap().success(), "{said:?}");
    assert!(
        said.iter().any(|l| l.starts_with("added sync peer")),
        "{said:?}"
    );
    let daemon = a.ok(&["sync", "daemon", "status"]);
    assert!(daemon.contains("1 chained database(s): data"), "{daemon}");
}

/// An invite on a copy the daemon is ALREADY serving (da-8sah2): the lock
/// is read only when the daemon takes a database up, so the thread serving
/// it reads it too, and steps aside for the invite, which then admits the
/// joiner itself.
#[test]
fn an_invite_moves_the_daemon_serving_the_copy_aside() {
    let (a, b) = (Home::new(), Home::new());
    a.invite(&[("DATUM_SYNC_NO_DAEMON", "1")]);
    // On a port of its own: the invite binds the home's.
    let (port, _claim) = claim_port();
    let bind = format!("127.0.0.1:{port}");
    let mut daemon = a.spawn(&["sync", "daemon", "run"], &[("DATUM_SYNC_BIND", &bind)]);
    let err = BufReader::new(daemon.0.stderr.take().unwrap());
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        err.lines()
            .map_while(Result::ok)
            .try_for_each(|l| tx.send(l))
    });
    let says = |what: &str| {
        while !rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .unwrap_or_else(|_| panic!("the daemon saying {what:?} within 10s"))
            .contains(what)
        {}
    };
    says("is up");

    let (mut inviting, out, ticket) = a.inviting(&[]);
    says("stepping aside until it ends");
    b.ok(&["sync", "chain", "join", &ticket]);
    let said: Vec<String> = out.lines().map_while(Result::ok).collect();
    assert!(inviting.0.wait().unwrap().success(), "{said:?}");
    assert!(
        said.iter().any(|l| l.starts_with("added sync peer")),
        "{said:?}"
    );
}

/// A foreground `sync run` steps aside for an invite as the daemon does
/// (da-x5ynh), unbound until the join ends, and is up again after it.
#[test]
fn an_invite_moves_a_foreground_run_aside_until_it_ends() {
    let (a, b) = (Home::new(), Home::new());
    a.invite(&[("DATUM_SYNC_NO_DAEMON", "1")]);
    let (port, _claim) = claim_port();
    let bind = format!("127.0.0.1:{port}");
    let mut run = a.spawn(&["sync", "run"], &[("DATUM_SYNC_BIND", &bind)]);
    let err = BufReader::new(run.0.stderr.take().unwrap());
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        err.lines()
            .map_while(Result::ok)
            .try_for_each(|l| tx.send(l))
    });
    let says = |what: &str| {
        while !rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .unwrap_or_else(|_| panic!("the run saying {what:?} within 10s"))
            .contains(what)
        {}
    };
    says("is up");

    let (mut inviting, out, ticket) = a.inviting(&[]);
    says("stepping aside until it ends");
    b.ok(&["sync", "chain", "join", &ticket]);
    let said: Vec<String> = out.lines().map_while(Result::ok).collect();
    assert!(inviting.0.wait().unwrap().success(), "{said:?}");
    assert!(
        said.iter().any(|l| l.starts_with("added sync peer")),
        "{said:?}"
    );
    says("is up");
    assert!(run.0.try_wait().unwrap().is_none(), "the run ended");
}

#[test]
fn status_names_a_missing_daemon_on_a_chained_copy() {
    let h = Home::new();
    let missing = "no sync daemon";
    // A read creates no database (da-ov6x5): `db migrate` makes it.
    h.ok(&["db", "migrate"]);
    assert!(!h.ok(&["sync", "status"]).contains(missing));
    h.invite(&[("DATUM_SYNC_NO_DAEMON", "1")]);
    let status = h.ok(&["sync", "status"]);
    assert!(
        status.contains(missing) && status.contains("`datum sync --auto`"),
        "{status}"
    );
    let opted_out = h.datum(&["sync", "status"], &[("DATUM_SYNC_NO_DAEMON", "1")]);
    assert!(!String::from_utf8_lossy(&opted_out.stdout).contains(missing));
    h.ok(&["sync", "daemon", "install"]);
    assert!(!h.ok(&["sync", "status"]).contains(missing));
}

/// A database opened by path, outside the data directory, is the daemon's
/// once chained: the first invite keeps it in the registry (da-zrl7n).
#[test]
fn a_db_chained_by_path_is_the_daemons() {
    let h = Home::new();
    let db = h.path("elsewhere/bypath.db");
    let db = db.to_str().unwrap();
    h.ok(&["--db", db, "occur", "coffee"]);
    h.datum(
        &["--db", db, "sync", "chain", "invite", "--expires", "1s"],
        &[("DATUM_SYNC_NO_DAEMON", "1")],
    );
    h.ok(&["sync", "daemon", "install"]);
    let daemon = h.ok(&["sync", "daemon", "status"]);
    assert!(
        daemon.contains(&format!("1 chained database(s): {db}")),
        "{daemon}"
    );
}

/// `db rename` (da-o7ay8) moves a chained copy with the daemon serving it:
/// the daemon steps aside, the copy keeps its endpoint key and its chain, its
/// status names the new name, and both copies sync on under it.
#[test]
fn a_renamed_copy_is_the_same_member_under_its_new_name() {
    let (a, b) = (Home::new(), Home::new());
    a.ok(&["occur", "coffee"]);
    let (inviting, _out, ticket) = a.inviting(&[]);
    b.ok(&["--db", "old", "sync", "chain", "join", &ticket]);
    drop(inviting);
    let key = b.ok(&["--db", "old", "sync", "endpoint-key"]);
    let members = b.ok(&["--db", "old", "sync", "chain", "list"]);

    let (port, _claim) = claim_port();
    let bind = format!("127.0.0.1:{port}");
    let mut daemon = b.spawn(&["sync", "daemon", "run"], &[("DATUM_SYNC_BIND", &bind)]);
    let err = BufReader::new(daemon.0.stderr.take().unwrap());
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        err.lines()
            .map_while(Result::ok)
            .try_for_each(|l| tx.send(l))
    });
    while !rx
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("the daemon up within 10s")
        .contains("is up")
    {}
    let said = b.ok(&["--db", "old", "db", "rename", "new"]);
    assert!(
        said.contains("old.db → ") && said.ends_with("new.db\n"),
        "{said}"
    );
    drop(daemon);

    assert!(!b.path("data/old.db").exists());
    assert_eq!(b.ok(&["--db", "new", "sync", "endpoint-key"]), key);
    assert_eq!(b.ok(&["--db", "new", "sync", "chain", "list"]), members);
    let status = b.ok(&["sync", "daemon", "status"]);
    assert!(status.contains("1 chained database(s): new"), "{status}");

    let _a_runs = a.spawn(&["sync", "run"], &[]);
    a.ok(&["occur", "tea"]);
    b.ok(&["--db", "new", "occur", "cake"]);
    b.ok(&["--db", "new", "sync"]);
    for (h, args) in [(&a, &["count"][..]), (&b, &["--db", "new", "count"])] {
        eventually("both copies holding all three", || h.ok(args).trim() == "3");
    }
    assert_eq!(b.ok(&["--db", "new", "sync", "chain", "list"]), members);
}

/// A name that holds a database with anything in it is refused, naming the
/// purge that empties it; emptied, the rename puts this one in its place.
#[test]
fn a_rename_onto_a_database_that_holds_data_says_to_purge_it_first() {
    let h = Home::new();
    h.ok(&["--db", "finance-2", "occur", "coffee"]);
    // Its first log sets the field up: two entries, the spec among them.
    h.ok(&["--db", "finance", "occur", "tea"]);
    let refused = h.datum(&["--db", "finance-2", "db", "rename", "finance"], &[]);
    let said = String::from_utf8_lossy(&refused.stderr);
    assert!(!refused.status.success());
    assert!(
        said.contains("«finance» exists and holds 2 entries"),
        "{said}"
    );
    assert!(
        said.contains("`datum --db finance db purge`")
            && said.contains("`datum --db finance-2 db rename finance`"),
        "{said}"
    );
    assert!(h.ok(&["--db", "finance", "tail"]).contains("tea"));

    // A spec alone is something to lose too.
    h.ok(&["--db", "spec-only", "setup", "mood", "--verb", "switch"]);
    let refused = h.datum(&["--db", "finance-2", "db", "rename", "spec-only"], &[]);
    let said = String::from_utf8_lossy(&refused.stderr);
    assert!(
        said.contains("«spec-only» exists and holds 1 entry"),
        "{said}"
    );

    h.ok(&["--db", "finance", "db", "purge", "--yes"]);
    h.ok(&["--db", "finance-2", "db", "rename", "finance"]);
    assert!(h.ok(&["--db", "finance", "tail"]).contains("coffee"));
    let registry = std::fs::read_to_string(h.path("dc%onf/dbs.toml")).unwrap();
    assert!(!registry.contains("finance-2"), "{registry}");
}

/// Installed through a link to a versioned binary, the unit names the link
/// (da-tmmzh), so an upgrade that moves it and deletes the old version
/// leaves the daemon starting on the new one; a binary gone is said by
/// `status`.
#[test]
fn a_daemon_installed_through_a_link_follows_it_across_an_upgrade() {
    let h = Home::new();
    let versions = Versions::new(h.path("bin/datum"));
    // Run by name, found on PATH, as a shell runs it.
    let out = (h.command("datum").args(["sync", "daemon", "install"]))
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let service = std::fs::read_to_string(h.service()).unwrap();
    let link = versions.link.display().to_string();
    let run = format!("\"{link}\" sync daemon run");
    assert!(service.contains(&format!("ExecStart={run}\n")), "{service}");

    versions.upgrade();
    // Started as systemd would: still running a moment on.
    let mut daemon = Killed(
        h.command("sh")
            .args(["-c", &format!("exec {run}")])
            .spawn()
            .unwrap(),
    );
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert!(daemon.0.try_wait().unwrap().is_none(), "it exited");
    drop(daemon);
    let out = h
        .command(&link)
        .args(["sync", "daemon", "status"])
        .output()
        .unwrap();
    let said = String::from_utf8(out.stdout).unwrap();
    assert!(!said.contains("its binary"), "{said}");

    std::fs::remove_file(&versions.link).unwrap();
    let said = h.ok(&["sync", "daemon", "status"]);
    assert!(
        said.contains(&format!("its binary {link} is missing, so it cannot start")),
        "{said}"
    );
}

/// A link in a directory group or other may write is not named (da-d1uhd):
/// whoever can write it would decide what the daemon runs. The unit names
/// the file, and `status` says why. Other's write, since a group's may be
/// this user's alone (da-y30od).
#[test]
fn a_daemon_installed_through_a_link_others_can_write_names_the_file() {
    let h = Home::new();
    let versions = Versions::new(h.path("bin/datum"));
    let bin = h.path("bin");
    Versions::mode_dir(&versions.link, 0o757);
    let out = (h.command("datum").args(["sync", "daemon", "install"]))
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let file = std::fs::canonicalize(&versions.link).unwrap();
    let service = std::fs::read_to_string(h.service()).unwrap();
    let run = format!("\"{}\" sync daemon run", file.display());
    assert!(service.contains(&format!("ExecStart={run}\n")), "{service}");

    let out = (h.command("datum").args(["sync", "daemon", "status"]))
        .output()
        .unwrap();
    let said = String::from_utf8(out.stdout).unwrap();
    let why = format!(
        "it runs the file {}, not the link {} this datum was run by: {} is writable by group or other",
        file.display(),
        versions.link.display(),
        bin.display()
    );
    assert!(said.contains(&why), "{said}");

    Versions::mode_dir(&versions.link, 0o755);
    let out = (h.command("datum").args(["sync", "daemon", "install"]))
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let said = String::from_utf8(
        (h.command("datum").args(["sync", "daemon", "status"]))
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap();
    let link = versions.link.display();
    assert!(
        said.contains(&format!("it runs datum by the link {link}")),
        "{said}"
    );
}

/// The daemon renews the account's chain list on the relay as it starts and
/// daily after (da-j4e60), well inside the relay's 7 days: holding the PRF
/// output, it signs it again, past the record the relay held; signed in to
/// no account, it asks the relay nothing.
#[test]
fn the_daemon_renews_the_accounts_chain_list_and_a_copy_signed_out_asks_nothing() {
    use crate::common::pkarr::{seq, Relay};
    const PRF: &str = "0707070707070707070707070707070707070707070707070707070707070707";
    let lines = |daemon: &mut Killed| {
        let err = BufReader::new(daemon.0.stderr.take().unwrap());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            err.lines()
                .map_while(Result::ok)
                .try_for_each(|l| tx.send(l))
        });
        move |what: &str| {
            while !rx
                .recv_timeout(std::time::Duration::from_secs(20))
                .unwrap_or_else(|_| panic!("the daemon saying «{what}» within 20s"))
                .contains(what)
            {}
        }
    };
    for signed in [true, false] {
        let (h, relay) = (Home::new(), Relay::start());
        let account: &[(&str, &str)] = match signed {
            true => &[("DATUM_ACCOUNT", PRF)],
            false => &[],
        };
        let new = h.datum(&["sync", "new-invite"], account);
        assert!(new.status.success(), "{new:?}");
        let env = [account, &[("DATUM_SYNC_PKARR", relay.url.as_str())]].concat();
        let mut daemon = h.spawn(&["sync", "daemon", "run"], &env);
        let says = lines(&mut daemon);
        match signed {
            true => {
                says("the account's chain list re-signed on the relay: it lapses");
                // The record read, the chain's page of devices put, then the record (da_buol0ko5).
                let asked = relay.asked();
                assert_eq!(asked.len(), 3, "{asked:?}");
                let name = asked[2].strip_prefix("PUT ").unwrap();
                assert_eq!(asked[0], format!("GET {name}"));
                assert!(
                    asked[1].starts_with("PUT ") && asked[1] != asked[2],
                    "{asked:?}"
                );
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_micros() as u64;
                let signed_at = seq(&relay.held(name).unwrap());
                assert!(now - signed_at < 60_000_000, "{signed_at} at {now}");
            }
            // Renewed or not before the database is taken up: none asked.
            false => {
                says("data.db: syncing");
                assert_eq!(relay.asked(), Vec::<String>::new());
            }
        }
    }
}
