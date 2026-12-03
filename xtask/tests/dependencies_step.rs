//! .forgejo/workflows/dependencies.yml's step, run as the runner runs it, under
//! `bash -e`, with git, curl and scripts/lockfile-check.py stubbed: whatever
//! lockfile-check exits, the step puts its label on the PR and comments
//! (da-h78u7, where its exit 2 out of the advisory lane ended the step first).

use std::path::{Path, PathBuf};
use std::process::Command;

/// The step's `run:` block, dedented, with the repository filled in.
fn step() -> String {
    let yml = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.forgejo/workflows/dependencies.yml");
    let yml = std::fs::read_to_string(yml).unwrap();
    let lines = yml
        .lines()
        .skip_while(|l| !l.contains("- name: Name them, and hold the PR"))
        .skip_while(|l| l.trim() != "run: |")
        .skip(1);
    let indent = lines.clone().next().unwrap().find(|c| c != ' ').unwrap();
    lines
        .take_while(|l| l.trim().is_empty() || l.starts_with(&" ".repeat(indent)))
        .map(|l| l.get(indent..).unwrap_or("").to_string() + "\n")
        .collect::<String>()
        .replace("${{ github.repository }}", "vividn/datum")
}

const GIT: &str = r#"#!/bin/sh
case "$1" in
  rev-parse) echo "$HEAD" ;;
  merge-base) echo fork ;;
  clone) for dir; do :; done; mkdir -p "$dir" ;;
esac
"#;

/// Logs each call; answers the label POST with the label posted, not exclusive.
const CURL: &str = r#"#!/bin/sh
case " $* " in *" -K "*) cat >/dev/null ;; esac
echo "$*" >> "$RUNNER_TEMP/curl.log"
case "$*" in
  *advisories/bulk*) echo '{}' ;;
  *'"labels"'*) printf '%s' "$*" | sed 's/.*"labels":\["\([^"]*\)".*/[{"name":"\1","exclusive":false}]/' ;;
  *-X\ POST*) echo '{}' ;;
  *) echo '[]' ;;
esac
"#;

const CHECK: &str = r#"import os, sys
if sys.argv[1] == "--npm-query": print("{}"); sys.exit(0)
lane = sys.argv[1] == "--lane"
print("Cargo.lock: x 1.0.0 -> 1.0.1" + (": no advisory" if lane else ""))
sys.exit(int(os.environ["STUB_LANE" if lane else "STUB_VERDICT"]))
"#;

/// The step's exit and what it sent curl, then what it printed, lockfile-check exiting `verdict`
/// plain and `lane` with `--lane`.
fn run(case: &str, verdict: i32, lane: i32) -> (Option<i32>, String) {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("dependencies-step-{}-{case}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for sub in ["bin", "scripts", "tmp"] {
        std::fs::create_dir_all(dir.join(sub)).unwrap();
    }
    for (name, body) in [("bin/git", GIT), ("bin/curl", CURL)] {
        std::fs::write(dir.join(name), body).unwrap();
        Command::new("chmod")
            .arg("+x")
            .arg(dir.join(name))
            .status()
            .unwrap();
    }
    std::fs::write(dir.join("scripts/lockfile-check.py"), CHECK).unwrap();
    std::fs::write(dir.join("step.sh"), step()).unwrap();
    let path = format!(
        "{}:{}",
        dir.join("bin").display(),
        std::env::var("PATH").unwrap()
    );
    let out = Command::new("bash")
        .args(["--noprofile", "--norc", "-e", "-o", "pipefail", "step.sh"])
        .current_dir(&dir)
        .env("PATH", path)
        .env("RUNNER_TEMP", dir.join("tmp"))
        .envs([
            ("NUMBER", "7"),
            ("BASE", "base"),
            ("HEAD", "head"),
            ("TOKEN", "t"),
        ])
        .env("SERVER", "https://forge.example/")
        .env("STUB_VERDICT", verdict.to_string())
        .env("STUB_LANE", lane.to_string())
        .output()
        .unwrap();
    let calls = std::fs::read_to_string(dir.join("tmp/curl.log")).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&dir);
    let said = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
    (
        out.status.code(),
        format!("{calls}--- the step said:\n{said}"),
    )
}

fn labeled_and_commented(calls: &str, label: &str) -> bool {
    calls.contains(&format!(r#"{{"labels":["{label}"]}}"#))
        && calls
            .lines()
            .any(|c| c.contains("-X POST --data @") && c.ends_with("/comments"))
}

#[test]
fn a_line_out_of_the_advisory_lane_holds_for_vividn() {
    let (code, calls) = run("out", 0, 2);
    assert_eq!(code, Some(0), "{calls}");
    assert!(labeled_and_commented(&calls, "review/steward"), "{calls}");
}

#[test]
fn advisories_it_cannot_read_hold_for_vividn() {
    let (code, calls) = run("unread", 0, 1);
    assert_eq!(code, Some(0), "{calls}");
    assert!(labeled_and_commented(&calls, "review/steward"), "{calls}");
}

#[test]
fn a_git_source_fails_and_still_holds_for_vividn() {
    let (code, calls) = run("git", 1, 0);
    assert_eq!(code, Some(1), "{calls}");
    assert!(labeled_and_commented(&calls, "review/steward"), "{calls}");
}

#[test]
fn the_advisory_lane_goes_to_the_hero() {
    let (code, calls) = run("lane", 0, 0);
    assert_eq!(code, Some(0), "{calls}");
    assert!(labeled_and_commented(&calls, "review/hero"), "{calls}");
}
