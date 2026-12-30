//! scripts/name-guard.py (da-r6o39) against a fixture repo: a NAME_GUARD
//! entry the PR adds — in a line, a commit, its title or body — fails, and
//! one it only removes passes. The entry is a made-up word. Every run posts its one
//! `ci/name-guard` status to a socket standing in for the forge (da_pf0r4cc9).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;

const WORD: &str = "zorblax";
const GUARD: &str = "quuxle\nZorblax\n";

struct Repo(PathBuf);

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Repo {
    /// A repo whose `base` branch holds `old.txt` with the word on line 2,
    /// checked out on `pr`, one commit past it.
    fn new(case: &str) -> Repo {
        let dir = std::env::temp_dir().join(format!("name-guard-{}-{case}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let repo = Repo(dir);
        repo.git(&["init", "-q", "-b", "base"]);
        repo.write("old.txt", &format!("one\n{WORD} was here\nthree\n"));
        repo.commit("ann@example.com", "cy@example.com", "base");
        repo.git(&["checkout", "-q", "-b", "pr"]);
        repo
    }

    fn git(&self, args: &[&str]) {
        let out = self.cmd("git").args(args).output().unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn cmd(&self, program: &str) -> Command {
        let mut cmd = Command::new(program);
        cmd.current_dir(&self.0)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1");
        cmd
    }

    fn write(&self, path: &str, text: &str) {
        std::fs::write(self.0.join(path), text).unwrap();
    }

    /// Commits everything as Ann <`author`>, committed by Cy <`committer`>.
    fn commit(&self, author: &str, committer: &str, message: &str) {
        self.git(&["add", "-A"]);
        let ident = format!("Ann <{author}>");
        let mut cmd = self.cmd("git");
        cmd.args([
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            message,
            "--author",
            &ident,
        ])
        .env("GIT_COMMITTER_NAME", "Cy")
        .env("GIT_COMMITTER_EMAIL", committer);
        assert!(cmd.status().unwrap().success());
    }

    /// Runs the guard against `base`, with `pr` as the forge's PR object, and
    /// holds it to one status, a fixed sentence that agrees with its verdict.
    fn guard(&self, guard: &str, pr: Option<&str>) -> (bool, String) {
        let forge = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/statuses/abc", forge.local_addr().unwrap());
        let taker = std::thread::spawn(move || {
            let body = take_post(&forge);
            forge.set_nonblocking(true).unwrap();
            (body, forge)
        });
        let (ok, text) = self.run(guard, pr, &url);
        assert!(!text.contains("::warning::"), "{text}");
        let (body, forge) = taker.join().unwrap();
        assert!(forge.accept().is_err(), "a second post");
        let (state, says) = if ok {
            ("success", "no guarded word was found")
        } else if text.contains("::error::NAME_GUARD") {
            ("failure", "the word list has a fault")
        } else {
            ("failure", "a guarded word was found")
        };
        assert_eq!(
            body,
            format!(
                r#"{{"state": "{state}", "context": "ci/name-guard", "description": "{says}", "target_url": "http://run/7"}}"#
            )
        );
        (ok, text)
    }

    /// Runs the guard, posting to `url`.
    fn run(&self, guard: &str, pr: Option<&str>, url: &str) -> (bool, String) {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/name-guard.py");
        let mut cmd = self.cmd("python3");
        cmd.arg(script)
            .arg("base")
            .env("NAME_GUARD", guard)
            .env("RED_STATUSES", url)
            .env("RED_TARGET", "http://run/7")
            .env("TOKEN", "t");
        if let Some(pr) = pr {
            self.write(".git/pr.json", pr);
            cmd.arg(self.0.join(".git/pr.json"));
        }
        let out = cmd.output().unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(
            !text.to_lowercase().contains(WORD),
            "the guard printed its entry:\n{text}"
        );
        (out.status.success(), text)
    }
}

/// The body of the next post, answered 201.
fn take_post(forge: &TcpListener) -> String {
    let mut r = BufReader::new(forge.accept().unwrap().0);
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
    String::from_utf8(body).unwrap()
}

/// The guard fails and its whole log is `places`, one a row, between the count
/// of entries and the verdict: so no line, file, sha or entry's number is in it.
fn fails_with(repo: &Repo, pr: Option<&str>, places: &[&str]) {
    let (ok, text) = repo.guard(GUARD, pr);
    assert!(!ok, "passed, expected {places:?}:\n{text}");
    let rows: Vec<&str> = text.lines().collect();
    assert_eq!(rows[0], "name guard: read 2 entries");
    assert_eq!(&rows[1..rows.len() - 1], places, "{text}");
    let verdict = rows[rows.len() - 1];
    assert!(
        verdict.starts_with("::error::") && !verdict.contains(|c: char| c.is_ascii_digit()),
        "{text}"
    );
}

#[test]
fn added_lines_fail_as_one_row() {
    let repo = Repo::new("added");
    repo.write(
        "new.txt",
        &format!("a\nb\nsaid {} hi\nquuxle\n{WORD}\n", WORD.to_uppercase()),
    );
    repo.commit("ann@example.com", "cy@example.com", "adds a file");
    fails_with(&repo, None, &["a line of the diff"]);
}

/// A guess a file or a commit must teach no more than a guess a line.
#[test]
fn many_files_and_commits_fail_as_one_row_a_kind() {
    let repo = Repo::new("many");
    let mail = format!("{WORD}@example.com");
    for n in 1..=3 {
        repo.write(&format!("g{n}.txt"), &format!("{WORD}\n"));
        repo.write(&format!("{WORD}{n}.txt"), "clean\n");
        repo.commit(&mail, &mail, &format!("guess {n}: {WORD}"));
    }
    fails_with(
        &repo,
        None,
        &[
            "a commit author",
            "a commit committer",
            "a commit message",
            "a line of the diff",
            "the path of an added file",
        ],
    );
}

#[test]
fn a_commit_message_fails() {
    let repo = Repo::new("message");
    repo.commit(
        "ann@example.com",
        "cy@example.com",
        &format!("thanks to {WORD}"),
    );
    fails_with(&repo, None, &["a commit message"]);
}

#[test]
fn an_author_email_fails() {
    let repo = Repo::new("author");
    repo.commit(&format!("{WORD}@example.com"), "cy@example.com", "plain");
    fails_with(&repo, None, &["a commit author"]);
}

#[test]
fn a_committer_email_fails() {
    let repo = Repo::new("committer");
    repo.commit("ann@example.com", &format!("{WORD}@example.com"), "plain");
    fails_with(&repo, None, &["a commit committer"]);
}

#[test]
fn a_pr_title_or_body_fails() {
    let repo = Repo::new("title");
    fails_with(
        &repo,
        Some(&format!(r#"{{"title":"for {WORD}","body":null}}"#)),
        &["the PR title"],
    );
    fails_with(
        &repo,
        Some(&format!(r#"{{"title":"t","body":"by {WORD}"}}"#)),
        &["the PR body"],
    );
}

#[test]
fn a_path_fails_without_printing_it() {
    let repo = Repo::new("path");
    repo.write(&format!("{WORD}.txt"), &format!("{WORD}\n"));
    repo.commit("ann@example.com", "cy@example.com", "plain");
    fails_with(
        &repo,
        None,
        &["a line of the diff", "the path of an added file"],
    );
}

#[test]
fn a_removed_line_and_a_clean_pr_pass() {
    let repo = Repo::new("removed");
    repo.write("old.txt", "one\nthree\n");
    repo.commit("ann@example.com", "cy@example.com", "takes a word out");
    let (ok, text) = repo.guard(GUARD, Some(r#"{"title":"t","body":"b"}"#));
    assert!(ok, "{text}");
    assert!(
        text.contains("read 2 entries") && text.contains("no entry found"),
        "{text}"
    );
}

#[test]
fn an_empty_guard_fails() {
    let repo = Repo::new("empty");
    for guard in ["", "\n  \n"] {
        let (ok, text) = repo.guard(guard, None);
        assert!(!ok && text.contains("NAME_GUARD secret missing"), "{text}");
    }
}

#[test]
fn an_entry_is_a_regex_so_a_word_can_be_whole() {
    let repo = Repo::new("regex");
    let guard = "quuxle\n\\bzorb\\b\n";
    for (title, caught) in [("said zorb hi", true), ("ZORB's", true), (WORD, false)] {
        let (ok, text) = repo.guard(guard, Some(&format!(r#"{{"title":"{title}","body":""}}"#)));
        assert_eq!(ok, !caught, "«{title}»:\n{text}");
        assert_eq!(
            text.contains("\nthe PR title\n"),
            caught,
            "«{title}»:\n{text}"
        );
    }
}

#[test]
fn an_entry_that_does_not_compile_fails_without_its_number() {
    let repo = Repo::new("badregex");
    let (ok, text) = repo.guard("quuxle\n(zorb\n", None);
    assert!(!ok, "{text}");
    assert_eq!(
        text,
        "::error::NAME_GUARD holds an entry that is not a valid regex\n"
    );
}

/// da-jeve9: `--text` prints a binary file's bytes as lines, and only `\n` ends
/// one. A form feed followed by `@@`, as a deleted font held, is no hunk header.
#[test]
fn a_form_feed_before_at_signs_is_no_hunk_header() {
    let repo = Repo::new("form-feed-hunk");
    repo.write("new.txt", "clean\x0c@@ not a hunk\n");
    repo.commit("ann@example.com", "cy@example.com", "adds a file");
    let (ok, text) = repo.guard(GUARD, None);
    assert!(ok, "{text}");
}

/// And what follows a form feed on an added line is on that line, read as added.
#[test]
fn a_word_after_a_form_feed_or_a_carriage_return_fails() {
    for (case, end) in [("form-feed", "\x0c"), ("return", "\r")] {
        let repo = Repo::new(case);
        repo.write("new.txt", &format!("a{end}said {WORD} hi\n"));
        repo.commit("ann@example.com", "cy@example.com", "adds a file");
        fails_with(&repo, None, &["a line of the diff"]);
    }
}

#[test]
fn a_failed_post_warns_and_leaves_the_verdict() {
    let repo = Repo::new("no-forge");
    for (title, clean) in [("t", true), (WORD, false)] {
        let pr = format!(r#"{{"title":"{title}","body":""}}"#);
        let (ok, text) = repo.run(GUARD, Some(&pr), "http://127.0.0.1:1/statuses/abc");
        assert_eq!(ok, clean, "{text}");
        assert!(
            text.contains("::warning::could not post ci/name-guard"),
            "{text}"
        );
    }
}
