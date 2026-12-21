//! scripts/nextest-retry.sh (da_bop9hspo): every failed Rust test is retried
//! once; a listed flake that passes its retry is green and logged, an unlisted
//! one red and marked, a double failure red. A fake `nextest` prints what the
//! real one prints for each case (as nextest 0.9.146 printed it on a scratch
//! crate) and exits as it would, once it is given the wrapper's flags.

use std::process::Command;

/// The wrapper over a fake run printing `summary` and exiting `code`, the
/// known-flakes file listing `a::flaky`. Returns its exit code and output.
fn wrapped(summary: &str, code: i32) -> (i32, String) {
    wrapped_over(
        "# a comment\na::flaky da-x\nweb/tests/x.test.mjs da-y\n",
        summary,
        code,
    )
}

fn wrapped_over(list: &str, summary: &str, code: i32) -> (i32, String) {
    let dir = std::env::temp_dir().join(format!(
        "nextest-retry-{}-{code}-{}",
        std::process::id(),
        summary.len() + list.len()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let flakes = dir.join("known-flakes.txt");
    std::fs::write(&flakes, list).unwrap();
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../scripts/nextest-retry.sh");
    let out = Command::new("bash")
        .args([
            script,
            "bash",
            "-c",
            "[ \"$1 $2 $3 $4 $5\" = '--retries 1 --final-status-level flaky --' ] && printf %s \"$6\" && exit \"$7\"",
            "-",
        ])
        .args(["--", summary, &code.to_string()])
        .env("DATUM_KNOWN_FLAKES", &flakes)
        .env_remove("GITHUB_RUN_NUMBER")
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    (
        out.status.code().unwrap(),
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr),
    )
}

#[test]
fn a_listed_flake_is_green_and_logged() {
    let (code, out) = wrapped(
        "   \x1b[33mFLAKY\x1b[0m 2/2 [   0.1s] (1/2) xtask::t a::flaky\n     Summary [   0.1s] 2 tests run: 2 passed (1 flaky), 0 skipped\n",
        0,
    );
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("::warning::RETRIED a::flaky (da-x): failed once, passed its retry"),
        "{out}"
    );
}

#[test]
fn an_unlisted_flake_is_red_and_marked() {
    let (code, out) = wrapped(
        "   FLAKY 2/2 [   0.1s] (1/2) xtask::t a::other\n     Summary [   0.1s] 2 tests run: 2 passed (1 flaky), 0 skipped\n",
        0,
    );
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("flaky, unlisted: a::other"), "{out}");
    assert!(!out.contains("::error::"), "{out}");
}

#[test]
fn a_test_failing_twice_is_red_listed_or_not() {
    let (code, out) = wrapped("  TRY 2 FAIL [   0.1s] (1/2) xtask::t a::flaky\n", 100);
    assert_eq!(code, 100, "{out}");
    assert!(
        !out.contains("RETRIED") && !out.contains("flaky, unlisted"),
        "{out}"
    );
}

/// nextest exits 0 on a flake, so a flake whose FLAKY line this cannot read
/// (another final status level, a new format) must not pass as no flake.
#[test]
fn a_flake_counted_but_not_named_is_red() {
    let (code, out) = wrapped(
        "     Summary [   0.1s] 2 tests run: 2 passed (1 flaky), 0 skipped\n",
        0,
    );
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("nextest counted 1 flaky tests and this read 0 FLAKY lines"),
        "{out}"
    );
}

/// A format nextest changed whole, FLAKY lines and Summary alike, is no pass.
#[test]
fn a_pass_with_no_summary_read_is_red() {
    let (code, out) = wrapped("     Done [   0.1s] 2 tests run, 1 flaky\n", 0);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("this read no Summary line"), "{out}");
}

#[test]
fn a_known_flakes_line_with_no_issue_is_refused() {
    let (code, out) = wrapped_over("a::flaky\n", "", 0);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("wants '<test> <issue>' lines"), "{out}");
}

/// The summary counts slow tests in the same parentheses (da_vpifkw7s).
#[test]
fn a_listed_flake_beside_slow_tests_is_green() {
    let (code, out) = wrapped(
        "   FLAKY 2/2 [   0.1s] (1/5) xtask::t a::flaky\n     Summary [   0.1s] 5 tests run: 5 passed (3 slow, 1 flaky), 0 skipped\n",
        0,
    );
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("RETRIED a::flaky (da-x)"), "{out}");
    let (code, out) = wrapped(
        "     Summary [   0.1s] 5 tests run: 5 passed (3 slow, 1 flaky), 0 skipped\n",
        0,
    );
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("nextest counted 1 flaky tests and this read 0"),
        "{out}"
    );
}
