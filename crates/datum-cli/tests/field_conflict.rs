//! da-wudrc: a log colliding with one of its field's entries resolves by the
//! field's conflict strategy, `setup F --conflict replace|update|merge|refuse`
//! (v2's useNew, preferNew, merge, fail), update when the spec names none.

use std::process::Output;

use serde_json::{json, Value};
use tempfile::TempDir;

fn run(dir: &TempDir, args: &[&str]) -> Output {
    crate::common::datum()
        .env("DATUM_DB", dir.path().join("a.db"))
        .env("DATUM_HOME", dir.path())
        .env("DATUM_CONFIG_HOME", dir.path())
        .env("HOME", dir.path())
        .env("TZ", "UTC")
        .env("NO_COLOR", "1")
        .args(args)
        .output()
        .expect("spawn datum")
}

fn ok(dir: &TempDir, args: &[&str]) -> String {
    let out = run(dir, args);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "datum {args:?} failed: {stderr}");
    String::from_utf8(out.stdout).unwrap()
}

/// The day's mood, logged with `words` after the state: its echo.
fn mood(dir: &TempDir, words: &[&str]) -> Value {
    let mut argv = vec!["change", "mood"];
    argv.extend(words);
    argv.extend(["-m", "-D", "-d", "2026-11-01", "--show", "json"]);
    let out: Value = serde_json::from_str(&ok(dir, &argv)).unwrap();
    out["docs"][0].clone()
}

/// Every live mood entry, as `tail` lists it: (state, data).
fn moods(dir: &TempDir) -> Vec<(Value, Value)> {
    let out: Value = serde_json::from_str(&ok(dir, &["tail", "mood", "--json"])).unwrap();
    let rows = out["rows"].as_array().unwrap();
    rows.iter()
        .map(|r| (r["state"].clone(), r["data"].clone()))
        .collect()
}

#[test]
fn with_no_strategy_a_collision_updates_and_a_repeat_is_nodiff() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(mood(&dir, &["good", "note=a"])["action"], "ALLDAY");
    let second = mood(&dir, &["bad"]);
    assert_eq!(second["action"], "UPDATE", "{second}");
    assert_eq!(moods(&dir), [(json!("bad"), json!({"note": "a"}))]);
    let again = mood(&dir, &["bad"]);
    assert_eq!(again["action"], "NODIFF", "{again}");
    assert_eq!(moods(&dir), [(json!("bad"), json!({"note": "a"}))]);
}

#[test]
fn replace_merge_and_refuse_resolve_as_set() {
    let dir = tempfile::tempdir().unwrap();
    ok(
        &dir,
        &["setup", "mood", "--kind", "change", "--conflict", "replace"],
    );
    assert!(ok(&dir, &["setup", "mood"]).contains("conflict  replace"));
    mood(&dir, &["good", "note=a"]);
    assert_eq!(mood(&dir, &["bad", "x=1"])["action"], "UPDATE");
    assert_eq!(moods(&dir), [(json!("bad"), json!({"x": 1}))]);

    ok(&dir, &["setup", "mood", "--conflict", "merge"]);
    mood(&dir, &["good", "x=2"]);
    assert_eq!(
        moods(&dir),
        [(json!(["bad", "good"]), json!({"x": [1, 2]}))]
    );

    ok(&dir, &["setup", "mood", "--conflict", "refuse"]);
    let argv = ["change", "mood", "sad", "-m", "-D", "-d", "2026-11-01"];
    let out = run(&dir, &argv);
    assert_eq!(out.status.code(), Some(11), "{out:?}");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("already has an entry"), "{stderr}");
    assert_eq!(
        moods(&dir),
        [(json!(["bad", "good"]), json!({"x": [1, 2]}))]
    );

    // A line's own flag wins over the field's; `''` clears the field's.
    let mut over = argv.to_vec();
    over.push("--update");
    ok(&dir, &over);
    assert_eq!(moods(&dir)[0].0, json!("sad"));
    ok(&dir, &["setup", "mood", "--conflict", ""]);
    assert!(!ok(&dir, &["setup", "mood"]).contains("conflict"));
    assert_eq!(mood(&dir, &["calm"])["action"], "UPDATE");
}

/// da-c2nwv: a data key's own strategy, over the field's for that key alone.
#[test]
fn a_key_takes_its_own_strategy_over_the_fields() {
    let dir = tempfile::tempdir().unwrap();
    ok(&dir, &["setup", "mood", "--kind", "change"]);
    assert!(!ok(&dir, &["setup", "mood"]).contains("key conflict"));
    let bad = run(&dir, &["setup", "mood", "--key-conflict", "tag=bogus"]);
    assert!(!bad.status.success());
    let stderr = String::from_utf8_lossy(&bad.stderr);
    assert!(
        stderr.contains("--key-conflict") && stderr.contains("tag=bogus"),
        "{stderr}"
    );
    ok(&dir, &["setup", "mood", "--key-conflict", "tag=merge"]);
    assert!(ok(&dir, &["setup", "mood"]).contains("key conflict  tag=merge"));

    // The field updates; its key `tag` merges.
    mood(&dir, &["good", "tag=a", "x=1"]);
    assert_eq!(mood(&dir, &["bad", "tag=b", "x=2"])["action"], "UPDATE");
    assert_eq!(
        moods(&dir),
        [(json!("bad"), json!({"tag": ["a", "b"], "x": 2}))]
    );

    // The field refuses, but not a change to `tag`.
    ok(&dir, &["setup", "mood", "--conflict", "refuse"]);
    mood(&dir, &["bad", "tag=c", "x=2"]);
    assert_eq!(
        moods(&dir),
        [(json!("bad"), json!({"tag": ["a", "b", "c"], "x": 2}))]
    );
    let argv = [
        "change",
        "mood",
        "bad",
        "tag=d",
        "x=3",
        "-m",
        "-D",
        "-d",
        "2026-11-01",
    ];
    let out = run(&dir, &argv);
    assert_eq!(out.status.code(), Some(11), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).contains("its key x"));

    // A key on refuse refuses a change to it on a field that updates.
    ok(
        &dir,
        &[
            "setup",
            "mood",
            "--conflict",
            "",
            "--key-conflict",
            "x=refuse",
        ],
    );
    let out = run(&dir, &argv);
    assert_eq!(out.status.code(), Some(11), "{out:?}");
    assert_eq!(
        moods(&dir),
        [(json!("bad"), json!({"tag": ["a", "b", "c"], "x": 2}))]
    );

    // A line's own flag wins over the keys' too; `KEY=` clears one.
    let mut over = argv.to_vec();
    over.push("--update");
    ok(&dir, &over);
    assert_eq!(moods(&dir), [(json!("bad"), json!({"tag": "d", "x": 3}))]);
    ok(
        &dir,
        &[
            "setup",
            "mood",
            "--key-conflict",
            "tag=",
            "--key-conflict",
            "x=",
        ],
    );
    assert!(!ok(&dir, &["setup", "mood"]).contains("key conflict"));
}

/// da-nsn52: each side of a line of several meets the entry it lands on as it
/// would alone, and the line is still all or nothing.
#[test]
fn each_side_of_a_line_resolves_its_own_collision() {
    let dir = tempfile::tempdir().unwrap();
    let field = |name: &str| -> Vec<(Value, Value)> {
        let out: Value = serde_json::from_str(&ok(&dir, &["tail", name, "--json"])).unwrap();
        let rows = out["rows"].as_array().unwrap();
        rows.iter()
            .map(|r| (r["state"].clone(), r["data"].clone()))
            .collect()
    };
    let line = |words: &str| run(&dir, &words.split(' ').collect::<Vec<_>>());
    let action = |out: &Output, word: &str| {
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(stdout.lines().any(|l| l.starts_with(word)), "{out:?}");
    };

    // The line's flag, the default, and NODIFF beside a change.
    assert!(line("record word x a=1").status.success());
    let out = line("record word x a=2 --update , allday steps 8000");
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    action(&out, "UPDATE");
    assert_eq!(field("word")[0].1, json!({"a": 2}));
    let out = line("allday steps 8000 , allday weight 70");
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    action(&out, "NODIFF");
    action(&out, "ALLDAY");

    // A side that refuses a change takes the whole line with it.
    let out = line("allday steps 9000 , allday weight 71 --conflict refuse");
    assert_eq!(out.status.code(), Some(11), "{out:?}");
    assert_eq!(field("steps")[0].0, json!(8000));
    assert_eq!(field("weight")[0].0, json!(70));
    // One that refuses and finds the same entry is EXISTS; the rest lands.
    let out = line("allday steps 8000 --conflict refuse , allday weight 71");
    assert_eq!(out.status.code(), Some(11), "{out:?}");
    action(&out, "EXISTS");
    assert_eq!(field("weight")[0].0, json!(71));

    // Sides merged into one row take the strategy a later side names.
    ok(&dir, &["setup", "mood", "--kind", "change"]);
    ok(&dir, &["setup", "mood", "--conflict", "refuse"]);
    mood(&dir, &["good"]);
    let out =
        line("change mood bad -m -D -d 2026-11-01 , change mood calm -m -D -d 2026-11-01 --merge");
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(field("mood")[0].0, json!(["good", "bad", "calm"]));

    // Two sides on one slug are two events: neither changes the other.
    let out = line("record word z a=1 , record word z a=2");
    assert_eq!(out.status.code(), Some(11), "{out:?}");
    assert_eq!(field("word").len(), 1);
}

/// da_8foqmyzo: replace reaches the entry's length and its following off too,
/// so a start over a moment at its instant leaves a plain start.
#[test]
fn replace_turns_a_moment_into_a_start() {
    let dir = tempfile::tempdir().unwrap();
    let at = ["-d", "2026-11-01", "-t", "10:00", "--show", "json"];
    let log = |words: &[&str]| -> Value {
        let out: Value = serde_json::from_str(&ok(&dir, &[words, &at].concat())).unwrap();
        out["docs"][0]["action"].clone()
    };
    let held = || -> Value {
        let out: Value = serde_json::from_str(&ok(&dir, &["tail", "guest", "--json"])).unwrap();
        assert_eq!(out["rows"].as_array().unwrap().len(), 1, "{out}");
        out["rows"][0].clone()
    };
    let replace = ["--conflict", "replace"];

    log(&["on", "guest", "-m"]);
    let moment = held();
    assert!(!moment["dur"].is_null(), "{moment}");
    assert_eq!(moment["following_state"], json!(false), "{moment}");

    // The default keeps the moment.
    assert_eq!(log(&["start", "guest"]), "NODIFF");
    assert_eq!(held(), moment);

    assert_eq!(log(&[&["start", "guest"], &replace[..]].concat()), "UPDATE");
    let start = held();
    assert_eq!(start["hid"], moment["hid"]);
    assert_eq!(start["state"], json!(true), "{start}");
    assert!(start["dur"].is_null(), "{start}");
    // A start's verb; a following off would make it a compound one.
    assert_eq!(start["verb"], "switch", "{start}");
    assert_eq!(log(&[&["start", "guest"], &replace[..]].concat()), "NODIFF");
}

/// The off a field's first log carries declares the field: a re-log under
/// replace is the same entry, and keeps it.
#[test]
fn replace_keeps_the_off_that_declared_the_field() {
    let dir = tempfile::tempdir().unwrap();
    let argv = ["moment", "tea", "-d", "2026-11-01", "-t", "10:00"];
    ok(&dir, &argv);
    let again = ok(&dir, &[&argv[..], &["--conflict", "replace"]].concat());
    assert!(again.starts_with("NODIFF"), "{again}");
}
