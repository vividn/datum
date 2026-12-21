//! scripts/first-red.mjs (da_pko55211): a test step's output piped through it
//! posts `ci/first-red` at the suite's first failure, while the run goes on,
//! naming the test and where it failed; a log with no failure posts nothing.
//! The forge is a socket here, and the log is fed in two halves, the second
//! only once the post has come.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// The forge, and the known-flakes file the reporter reads.
struct Forge(TcpListener, std::path::PathBuf);

impl Drop for Forge {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.1);
    }
}

impl Forge {
    fn new() -> Forge {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        l.set_nonblocking(true).unwrap();
        let flakes = std::env::temp_dir().join(format!(
            "first-red-flakes-{}",
            l.local_addr().unwrap().port()
        ));
        std::fs::write(
            &flakes,
            "# known\ndb::flaky da_x\nweb/tests/flaky.test.mjs:3 da_y\n",
        )
        .unwrap();
        Forge(l, flakes)
    }

    /// The reporter, its stdout and stderr dropped, reporting to this forge.
    fn reporter(&self) -> Child {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/first-red.mjs");
        Command::new("node")
            .arg(script)
            .arg("cat")
            .env("RED_TOKEN", "t")
            .env(
                "RED_STATUSES",
                format!("http://{}/statuses/abc", self.0.local_addr().unwrap()),
            )
            .env("GITHUB_WORKSPACE", "/w")
            .env_remove("GITHUB_ENV")
            .env_remove("FIRST_RED")
            .env("DATUM_KNOWN_FLAKES", &self.1)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap()
    }

    /// The body of the next post, waiting up to `wait` for it.
    fn post(&self, wait: Duration) -> Option<String> {
        let end = Instant::now() + wait;
        let (s, _) = loop {
            match self.0.accept() {
                Ok(c) => break c,
                Err(_) if Instant::now() < end => std::thread::sleep(Duration::from_millis(20)),
                Err(_) => return None,
            }
        };
        s.set_nonblocking(false).unwrap();
        let mut r = BufReader::new(s);
        let mut len = 0;
        loop {
            let mut h = String::new();
            r.read_line(&mut h).unwrap();
            if let Some(v) = h.to_ascii_lowercase().strip_prefix("content-length:") {
                len = v.trim().parse().unwrap();
            }
            if h == "\r\n" {
                break;
            }
        }
        let mut body = vec![0; len];
        r.read_exact(&mut body).unwrap();
        r.into_inner()
            .write_all(b"HTTP/1.1 201 Created\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .unwrap();
        Some(String::from_utf8(body).unwrap())
    }

    /// Feeds `before`, takes the post it brings (if any) before `after` is
    /// fed, then the end; returns that post and every one after it.
    fn feed(&self, before: &str, after: &str) -> (Option<String>, Vec<String>) {
        let mut child = self.reporter();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(before.as_bytes()).unwrap();
        stdin.flush().unwrap();
        let early = self.post(Duration::from_secs(5));
        let mut posts = vec![];
        stdin.write_all(after.as_bytes()).unwrap();
        drop(stdin);
        posts.extend(self.post(Duration::from_millis(500)));
        assert!(child.wait().unwrap().success());
        posts.extend(self.post(Duration::from_millis(100)));
        (early, posts)
    }
}

const TAP_RED: &str = "TAP version 13\n# Subtest: shell draws\n    # Subtest: first paint\n    not ok 1 - first paint\n      ---\n      duration_ms: 3.2\n      location: '/w/web/tests/first-paint.test.mjs:238:3'\n      failureType: 'testCodeFailure'\n      ...\n";
const TAP_REST: &str = "not ok 1 - shell draws\n  ---\n  location: '/w/web/tests/first-paint.test.mjs:200:1'\n  ...\n# Subtest: later\nok 2 - later\n1..2\n";

#[test]
fn a_tap_failure_posts_once_before_the_run_ends() {
    let forge = Forge::new();
    let (early, late) = forge.feed(TAP_RED, TAP_REST);
    assert_eq!(late, Vec::<String>::new());
    let posts = [early.expect("no post before the run ended")];
    assert!(posts[0].contains(r#""state":"failure""#), "{}", posts[0]);
    assert!(
        posts[0].contains(r#""context":"ci/first-red""#),
        "{}",
        posts[0]
    );
    assert!(
        posts[0].contains("first paint at web/tests/first-paint.test.mjs:238:3 failed"),
        "{}",
        posts[0]
    );
}

#[test]
fn a_first_nextest_failure_posts_its_panic_location() {
    let forge = Forge::new();
    let before = "\x1b[32m        PASS\x1b[0m [   0.010s] (1/3) datum-core db::ok\n\
        \x1b[31m   TRY 1 FAIL\x1b[0m [   0.020s] (2/3) datum-core db::broken\n\
        stderr \u{2500}\u{2500}\u{2500}\n\
        thread 'db::broken' panicked at crates/datum-core/src/db/mod.rs:12:5:\n\
        assertion failed\n";
    let (early, late) = forge.feed(
        before,
        "        PASS [   0.010s] (3/3) datum-core db::fine\n",
    );
    assert_eq!(late, Vec::<String>::new());
    let posts = [early.expect("no post before the run ended")];
    assert!(
        posts[0].contains("datum-core db::broken at crates/datum-core/src/db/mod.rs:12:5 failed"),
        "{}",
        posts[0]
    );
}

#[test]
fn a_green_log_posts_nothing() {
    let forge = Forge::new();
    // A TODO, and a first failure of a test known-flakes.txt lists, Rust and web.
    let log = "TAP version 13\n# Subtest: a\nok 1 - a\nnot ok 2 - b # TODO\n  ---\n  ...\n\
        not ok 3 - c\n  ---\n  location: '/w/web/tests/flaky.test.mjs:9:1'\n  ...\n\
        \x20  TRY 1 FAIL [   0.020s] (1/2) datum-core db::flaky\n  panicked at crates/x.rs:1:1:\n\
        \x20  TRY 2 PASS [   0.020s] (1/2) datum-core db::flaky\n        PASS [   0.010s] (2/2) datum-core db::ok\n";
    assert_eq!(forge.feed(log, ""), (None, vec![]));
}

#[test]
fn a_listed_test_posts_when_its_retry_fails_too() {
    let forge = Forge::new();
    let before = "   TRY 1 FAIL [   0.020s] (1/2) datum-core db::flaky\n\
        thread 'db::flaky' panicked at crates/x.rs:1:1:\n\
        \x20 RETRY 2/2 [         ] (1/2) datum-core db::flaky\n\
        \x20  TRY 2 FAIL [   0.020s] (1/2) datum-core db::flaky\n\
        thread 'db::flaky' panicked at crates/x.rs:1:1:\n";
    let (early, late) = forge.feed(before, "        PASS [   0.010s] (2/2) datum-core db::ok\n");
    assert_eq!(late, Vec::<String>::new());
    let post = early.expect("no post before the run ended");
    assert!(
        post.contains("datum-core db::flaky at crates/x.rs:1:1 failed"),
        "{post}"
    );
}
