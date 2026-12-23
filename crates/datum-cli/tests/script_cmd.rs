//! `datum script FILE` and `datum < FILE` (da-ygfeh): a script of command lines,
//! stopping at the first that fails with its line number and exit 1, going on
//! under `--allow-partial`, all or nothing under `--atomic`, written nowhere
//! under `--dry-run`, and every «now» one instant under `--now`.

use std::path::PathBuf;
use std::process::{Output, Stdio};

use rusqlite::Connection;
use tempfile::TempDir;

struct Env {
    tmp: TempDir,
    home: PathBuf,
    db: PathBuf,
}

impl Env {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        std::fs::create_dir_all(&home).unwrap();
        let db = tmp.path().join("s.db");
        Self { tmp, home, db }
    }

    /// `datum <args>` with `stdin`.
    fn datum(&self, args: &[&str], stdin: &str) -> Output {
        use std::io::Write;
        let mut child = crate::common::datum()
            .args(args)
            .env("DATUM_DB", &self.db)
            .env("DATUM_HOME", &self.home)
            .env("DATUM_CONFIG_HOME", &self.home)
            .env("NO_COLOR", "1")
            // A backtrace's frames differ between two runs, as CI prints them.
            .env("RUST_BACKTRACE", "0")
            .env("RUST_LIB_BACKTRACE", "0")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(stdin.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    }

    /// `datum script <lines> <flags>`, the lines written to a file.
    fn script(&self, lines: &[&str], flags: &[&str]) -> Output {
        let file = self.tmp.path().join("script.txt");
        std::fs::write(&file, lines.join("\n")).unwrap();
        let file = file.to_string_lossy().into_owned();
        self.datum(&[&["script", file.as_str()][..], flags].concat(), "")
    }

    /// Each live entry's field, in the order they were written.
    fn fields(&self) -> Vec<String> {
        if !self.db.exists() {
            return Vec::new();
        }
        let c = Connection::open(&self.db).unwrap();
        let mut s = c
            .prepare(
                "SELECT field FROM entries WHERE deleted_at IS NULL
                 AND field NOT IN ('spec', 'alias') ORDER BY create_time, rowid",
            )
            .unwrap();
        let rows = s.query_map([], |r| r.get(0)).unwrap();
        rows.collect::<rusqlite::Result<_>>().unwrap()
    }

    fn query(&self, sql: &str) -> Vec<String> {
        let c = Connection::open(&self.db).unwrap();
        let mut s = c.prepare(sql).unwrap();
        let rows = s.query_map([], |r| r.get(0)).unwrap();
        rows.collect::<rusqlite::Result<_>>().unwrap()
    }
}

const BAD: &[&str] = &[
    "moment coffee -y -t 9:00",
    "# a comment, and a blank line, are no lines that run",
    "",
    "moment tea -y -t 'not a time'",
    "moment cake -y -t 10:00",
];

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn a_bad_line_stops_the_script_there_with_its_number_and_exit_1() {
    let env = Env::new();
    let out = env.script(BAD, &[]);
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    let err = stderr(&out);
    assert!(err.contains("error: line 4: "), "{err}");
    assert!(err.contains("stopped at line 4"), "{err}");
    assert_eq!(env.fields(), ["coffee"]);
}

#[test]
fn allow_partial_runs_the_lines_after_a_bad_one_and_still_exits_1() {
    let env = Env::new();
    let out = env.script(BAD, &["--allow-partial"]);
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert!(
        stderr(&out).contains("1 of 3 lines failed: 4"),
        "{}",
        stderr(&out)
    );
    assert_eq!(env.fields(), ["coffee", "cake"]);
}

#[test]
fn atomic_leaves_nothing_after_a_failure() {
    let env = Env::new();
    env.script(&["moment seed -yy -t 8:00"], &[]);
    let out = env.script(BAD, &["--atomic"]);
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert!(
        stderr(&out).contains("nothing was written"),
        "{}",
        stderr(&out)
    );
    assert_eq!(env.fields(), ["seed"]);
}

/// da-qymsb: an atomic script that does not land prints nothing on stdout,
/// so `script --atomic > log` holds no write that never happened: not for a
/// line that fails, nor for one it refuses. One that lands prints each line.
#[test]
fn an_atomic_script_that_does_not_land_claims_no_write() {
    for lines in [
        &["moment at1 -y -t 9:00", "nosuchcommand"][..],
        &["on sleep -y -t 22:00", "off sleep -y -t 23:00 -L on"],
    ] {
        let env = Env::new();
        let out = env.script(lines, &["--atomic"]);
        assert_eq!(out.status.code(), Some(1), "{lines:?}: {}", stderr(&out));
        assert!(
            stderr(&out).contains("stopped at line 2: nothing was written"),
            "{lines:?}: {}",
            stderr(&out)
        );
        assert_eq!(String::from_utf8_lossy(&out.stdout), "", "{lines:?}");
        assert_eq!(env.fields(), Vec::<String>::new());
    }

    let env = Env::new();
    let out = env.script(
        &["moment at1 -y -t 9:00", "moment at2 -y -t 9:05"],
        &["--atomic"],
    );
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout)
            .matches("MOMENT")
            .count(),
        2
    );
    assert_eq!(env.fields(), ["at1", "at2"]);
}

#[test]
fn an_atomic_script_is_one_undo() {
    let env = Env::new();
    env.script(&["moment seed -yy -t 8:00"], &[]);
    let lines = [
        "moment coffee -y -t 9:00",
        "start walk -y -t 10:00",
        "moment cake -y -t 11:00",
    ];
    let out = env.script(&lines, &["--atomic"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(env.fields(), ["seed", "coffee", "walk", "cake"]);
    assert!(
        !env.tmp.path().join("s.db.spool").exists(),
        "the script did not land"
    );
    let out = env.datum(&["undo"], "");
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(env.fields(), ["seed"]);
}

#[test]
fn atomic_refuses_a_line_one_write_cannot_carry() {
    let env = Env::new();
    let out = env.script(
        &["moment coffee -y -t 9:00", "db config auto_setup false"],
        &["--atomic"],
    );
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert!(
        stderr(&out).contains("error: line 2: an --atomic script"),
        "{}",
        stderr(&out)
    );
    assert_eq!(env.fields(), Vec::<String>::new());
}

#[test]
fn a_dry_run_writes_nothing() {
    let env = Env::new();
    env.script(&["moment seed -yy -t 8:00"], &[]);
    let out = env.script(&["moment coffee -y -t 9:00"], &["--dry-run"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(String::from_utf8_lossy(&out.stdout).contains("DRYRUN"));
    // In front of `script`, the flag is still the script's.
    let out = env.datum(&["--dry-run", "script", "-"], "moment tea -y -t 9:00\n");
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(String::from_utf8_lossy(&out.stdout).contains("DRYRUN"));
    assert_eq!(env.fields(), ["seed"]);
}

#[test]
fn now_makes_every_bare_time_one_instant() {
    let env = Env::new();
    let lines = ["moment a", "start b", "moment c -t -5"];
    let out = env.script(&lines, &["--now", "2026-01-05T09:00:00Z"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let at = |f: &str| env.query(&format!("SELECT at FROM entries WHERE field = '{f}'"));
    assert_eq!(at("a"), ["2026-01-05T09:00:00+00:00"]);
    assert_eq!(at("b"), at("a"));
    assert_eq!(at("c"), ["2026-01-05T08:55:00+00:00"]);
    // Each was created at that now too; its op says the machine's time, which
    // is what other copies judge it by (da_e1mj03mz).
    let created =
        env.query("SELECT DISTINCT create_time FROM entries WHERE field IN ('a','b','c')");
    assert_eq!(created, at("a"));
    let hlcs = env.query("SELECT hlc FROM ops WHERE hlc < '2026-01-06'");
    assert_eq!(hlcs, Vec::<String>::new());
}

#[test]
fn tz_is_the_zone_every_line_reads_its_times_in() {
    let env = Env::new();
    let out = env.script(&["moment a -y -t 9:00"], &["--tz", "Asia/Tokyo"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let zone = env.query("SELECT at_tz FROM entries WHERE field = 'a'");
    assert_eq!(zone, ["Asia/Tokyo"]);
}

/// `datum < FILE` is `datum script FILE`: the same entries, the same words.
#[test]
fn stdin_and_a_file_agree() {
    let (piped, filed) = (Env::new(), Env::new());
    let a = piped.datum(&[], &BAD.join("\n"));
    let b = filed.script(BAD, &[]);
    assert_eq!(a.status.code(), b.status.code());
    assert_eq!(stderr(&a), stderr(&b));
    let words = |o: &Output| -> Vec<String> {
        let out = String::from_utf8_lossy(&o.stdout);
        out.lines()
            .map(|l| l.split(' ').next().unwrap().to_string())
            .collect()
    };
    assert_eq!(words(&a), words(&b));
    assert_eq!(piped.fields(), filed.fields());
}

/// Ctrl-C partway through a long script, once its lines have echoed some
/// entries: the process dies of the SIGINT, and says what it wrote.
#[cfg(unix)]
fn interrupted(env: &Env, flags: &[&str]) -> (Output, Option<i32>) {
    use std::io::BufRead;
    use std::os::unix::process::ExitStatusExt;
    let lines: Vec<String> = (0..3000).map(|i| format!("moment imp i={i}")).collect();
    let file = env.tmp.path().join("long.txt");
    std::fs::write(&file, lines.join("\n")).unwrap();
    let mut child = crate::common::datum()
        .args([&["script", file.to_str().unwrap()][..], flags].concat())
        .env("DATUM_DB", &env.db)
        .env("DATUM_HOME", &env.home)
        .env("DATUM_CONFIG_HOME", &env.home)
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdout = std::io::BufReader::new(child.stdout.take().unwrap());
    let mut echoed = String::new();
    while echoed.matches("MOMENT").count() < 20 {
        assert_ne!(stdout.read_line(&mut echoed).unwrap(), 0, "{echoed}");
    }
    // Twice, as `timeout -s INT` sends it (the child, then its group) and a
    // person may press it: a second landing on another thread while the
    // first is being said must not end the process first.
    // SAFETY: signals to the child this test spawned and has not reaped.
    unsafe {
        libc::kill(child.id() as libc::pid_t, libc::SIGINT);
        libc::kill(child.id() as libc::pid_t, libc::SIGINT);
    }
    std::io::copy(&mut stdout, &mut std::io::sink()).unwrap();
    let out = child.wait_with_output().unwrap();
    let signal = out.status.signal();
    (out, signal)
}

/// Ctrl-C to `script - --atomic` once it has run a line and is reading the
/// next: an atomic script prints nothing until it lands (da-qymsb), so a
/// `--dry-run` line's note on stderr says the lines before it ran.
#[cfg(unix)]
fn interrupted_atomic(env: &Env) -> (Output, Option<i32>) {
    use std::io::{BufRead, Write};
    use std::os::unix::process::ExitStatusExt;
    let mut child = crate::common::datum()
        .args(["script", "-", "--atomic"])
        .env("DATUM_DB", &env.db)
        .env("DATUM_HOME", &env.home)
        .env("DATUM_CONFIG_HOME", &env.home)
        .env("NO_COLOR", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin
        .write_all(b"moment intr1 -y -t 9:00\nmoment probe --dry-run\n")
        .unwrap();
    stdin.flush().unwrap();
    let mut stderr = std::io::BufReader::new(child.stderr.take().unwrap());
    let mut said = String::new();
    while !said.contains("[dry-run]") {
        assert_ne!(stderr.read_line(&mut said).unwrap(), 0, "{said}");
    }
    // SAFETY: a signal to the child this test spawned and has not reaped.
    unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGINT) };
    let mut rest = String::new();
    std::io::Read::read_to_string(&mut stderr, &mut rest).unwrap();
    drop(stdin);
    let mut out = child.wait_with_output().unwrap();
    out.stderr = (said + &rest).into_bytes();
    let signal = out.status.signal();
    (out, signal)
}

/// da-ykeor: an atomic script's echoes were never written, so its Ctrl-C
/// says so, as a failing line does, and its stdout claims none of them
/// (da-qymsb); a plain script's were, and says nothing.
#[cfg(unix)]
#[test]
fn ctrl_c_during_an_atomic_script_says_nothing_was_written() {
    let env = Env::new();
    let (out, signal) = interrupted_atomic(&env);
    assert_eq!(signal, Some(libc::SIGINT), "{}", stderr(&out));
    let err = stderr(&out);
    assert!(err.contains("Error: stopped at line "), "{err}");
    assert!(err.contains(": interrupted, nothing was written"), "{err}");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "");
    assert_eq!(env.fields(), Vec::<String>::new());

    let env = Env::new();
    let (out, signal) = interrupted(&env, &[]);
    assert_eq!(signal, Some(libc::SIGINT), "{}", stderr(&out));
    assert!(
        !stderr(&out).contains("nothing was written"),
        "{}",
        stderr(&out)
    );
    assert!(env.fields().len() >= 20, "{:?}", env.fields().len());
}
