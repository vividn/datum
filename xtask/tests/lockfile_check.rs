//! scripts/lockfile-check.py (da-jks33) against a fixture repo: what a PR adds
//! to or changes in a lockfile is named, what it only removes is not, and a
//! `git` source in Cargo.lock fails.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const REGISTRY: &str = "registry+https://github.com/rust-lang/crates.io-index";

/// A Cargo.lock of a workspace crate and these (name, version, source).
fn cargo_lock(workspace: &str, packages: &[(&str, &str, &str)]) -> String {
    let mut lock =
        format!("version = 4\n\n[[package]]\nname = \"datum-cli\"\nversion = \"{workspace}\"\n");
    for (name, version, source) in packages {
        lock += &format!(
            "\n[[package]]\nname = \"{name}\"\nversion = \"{version}\"\nsource = \"{source}\"\nchecksum = \"aa\"\n"
        );
    }
    lock
}

/// A pnpm lockfile holding these (key, integrity), its snapshots and importers
/// beside them as a real one's are, which are no packages.
fn pnpm_lock(packages: &[(&str, &str)]) -> String {
    let mut lock = "lockfileVersion: '9.0'\n\nimporters:\n\n  .:\n    dependencies:\n      in-importers:\n        version: 9.9.9\n\npackages:\n\n".to_string();
    for (key, resolution) in packages {
        lock +=
            &format!("  '{key}':\n    resolution: {resolution}\n    engines: {{node: '>=18'}}\n\n");
    }
    lock += "snapshots:\n\n  in-snapshots@9.9.9: {}\n";
    lock
}

struct Repo(PathBuf);

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Repo {
    /// A repo whose first commit, the base, holds the two lockfiles.
    fn new(case: &str) -> Repo {
        let dir =
            std::env::temp_dir().join(format!("lockfile-check-{}-{case}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("web")).unwrap();
        let repo = Repo(dir);
        repo.git(&["init", "-q", "-b", "base"]);
        repo.commit(
            &cargo_lock(
                "0.1.0",
                &[
                    ("kept", "1.0.0", REGISTRY),
                    ("bumped", "1.0.0", REGISTRY),
                    ("gone", "1.0.0", REGISTRY),
                ],
            ),
            &pnpm_lock(&[
                ("@scope/kept@1.0.0", "{integrity: sha512-k}"),
                ("@scope/bumped@1.0.0", "{integrity: sha512-b}"),
                ("gone@1.0.0", "{integrity: sha512-g}"),
            ]),
        );
        repo
    }

    fn git(&self, args: &[&str]) {
        let out = Command::new("git")
            .args(["-c", "user.name=A", "-c", "user.email=a@example.com"])
            .args(args)
            .current_dir(&self.0)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn commit(&self, cargo: &str, pnpm: &str) {
        std::fs::write(self.0.join("Cargo.lock"), cargo).unwrap();
        std::fs::write(self.0.join("web/pnpm-lock.yaml"), pnpm).unwrap();
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "--allow-empty", "-m", "x"]);
    }

    /// The check of HEAD against its parent: its exit, what it named, its stderr.
    fn check(&self) -> (Output, String) {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/lockfile-check.py");
        let out = Command::new("python3")
            .arg(script)
            .args(["HEAD^", "HEAD"])
            .current_dir(&self.0)
            .output()
            .unwrap();
        let named = String::from_utf8_lossy(&out.stdout).into_owned();
        (out, named)
    }
}

#[test]
fn an_added_package_and_a_bumped_one_are_both_named_in_either_lockfile() {
    let repo = Repo::new("added");
    repo.commit(
        &cargo_lock(
            "0.2.0",
            &[
                ("kept", "1.0.0", REGISTRY),
                ("bumped", "1.1.0", REGISTRY),
                ("gone", "1.0.0", REGISTRY),
                ("new", "2.0.0", REGISTRY),
            ],
        ),
        &pnpm_lock(&[
            ("@scope/kept@1.0.0", "{integrity: sha512-k}"),
            ("@scope/bumped@1.1.0", "{integrity: sha512-c}"),
            ("gone@1.0.0", "{integrity: sha512-g}"),
            ("new@2.0.0", "{integrity: sha512-n}"),
        ]),
    );
    let (out, named) = repo.check();
    assert!(out.status.success(), "{named}");
    assert_eq!(
        named.lines().collect::<Vec<_>>(),
        [
            "Cargo.lock: bumped 1.0.0 -> 1.1.0",
            "Cargo.lock: new 2.0.0 added",
            "web/pnpm-lock.yaml: @scope/bumped 1.0.0 -> 1.1.0",
            "web/pnpm-lock.yaml: new 2.0.0 added",
        ],
        "and the workspace crate's own bump, 0.1.0 to 0.2.0, is not named"
    );
}

#[test]
fn a_removal_names_nothing() {
    let repo = Repo::new("removal");
    repo.commit(
        &cargo_lock(
            "0.1.0",
            &[("kept", "1.0.0", REGISTRY), ("bumped", "1.0.0", REGISTRY)],
        ),
        &pnpm_lock(&[
            ("@scope/kept@1.0.0", "{integrity: sha512-k}"),
            ("@scope/bumped@1.0.0", "{integrity: sha512-b}"),
        ]),
    );
    let (out, named) = repo.check();
    assert!(out.status.success());
    assert_eq!(named, "");
}

#[test]
fn a_git_source_in_cargo_lock_fails() {
    let repo = Repo::new("git");
    repo.commit(
        &cargo_lock(
            "0.1.0",
            &[
                ("kept", "1.0.0", REGISTRY),
                ("bumped", "1.0.0", REGISTRY),
                ("gone", "1.0.0", REGISTRY),
                ("forked", "1.0.0", "git+https://example.com/forked#abc"),
            ],
        ),
        &pnpm_lock(&[
            ("@scope/kept@1.0.0", "{integrity: sha512-k}"),
            ("@scope/bumped@1.0.0", "{integrity: sha512-b}"),
            ("gone@1.0.0", "{integrity: sha512-g}"),
        ]),
    );
    let (out, named) = repo.check();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(named, "Cargo.lock: forked 1.0.0 added\n");
    assert!(String::from_utf8_lossy(&out.stderr)
        .contains("git source: forked 1.0.0 from git+https://example.com/forked#abc"));
}

#[test]
fn one_version_pointed_at_another_source_or_tarball_is_named() {
    let repo = Repo::new("swapped");
    repo.commit(
        &cargo_lock(
            "0.1.0",
            &[
                ("kept", "1.0.0", "registry+https://example.com/other"),
                ("bumped", "1.0.0", REGISTRY),
                ("gone", "1.0.0", REGISTRY),
            ],
        ),
        &pnpm_lock(&[
            (
                "@scope/kept@1.0.0",
                "{tarball: https://example.com/kept.tgz}",
            ),
            ("@scope/bumped@1.0.0", "{integrity: sha512-b}"),
            ("gone@1.0.0", "{integrity: sha512-g}"),
        ]),
    );
    let (out, named) = repo.check();
    assert!(out.status.success());
    assert_eq!(
        named.lines().collect::<Vec<_>>(),
        [
            "Cargo.lock: kept 1.0.0 changed its source or checksum",
            "web/pnpm-lock.yaml: @scope/kept 1.0.0 changed its source or checksum",
        ]
    );
}

/// A lockfile whose shape the reader does not know must not read as every
/// package removed, which would ask nothing.
#[test]
fn a_lockfile_it_cannot_read_fails() {
    let repo = Repo::new("unread");
    let pnpm = pnpm_lock(&[("new@2.0.0", "{integrity: sha512-n}")])
        .replace("  'new@2.0.0':", "      'new@2.0.0':");
    repo.commit(&cargo_lock("0.1.0", &[("kept", "1.0.0", REGISTRY)]), &pnpm);
    let (out, _) = repo.check();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr)
        .contains("web/pnpm-lock.yaml at HEAD holds no package this reads"));
}

#[test]
fn a_version_may_hold_an_at_sign() {
    let repo = Repo::new("at");
    repo.commit(
        &cargo_lock(
            "0.1.0",
            &[
                ("kept", "1.0.0", REGISTRY),
                ("bumped", "1.0.0", REGISTRY),
                ("gone", "1.0.0", REGISTRY),
            ],
        ),
        &pnpm_lock(&[
            ("@scope/kept@1.0.0", "{integrity: sha512-k}"),
            (
                "@scope/bumped@1.0.0(@peer/x@2.0.0)",
                "{integrity: sha512-b}",
            ),
            ("gone@1.0.0", "{integrity: sha512-g}"),
        ]),
    );
    let (out, named) = repo.check();
    assert!(out.status.success());
    assert_eq!(
        named,
        "web/pnpm-lock.yaml: @scope/bumped 1.0.0 -> 1.0.0(@peer/x@2.0.0)\n"
    );
}

/// The same package at the same version from the same registry, other bytes:
/// the checksum alone differs, then the integrity alone.
#[test]
fn another_checksum_or_integrity_alone_is_named() {
    let repo = Repo::new("bytes");
    repo.commit(
        &cargo_lock(
            "0.1.0",
            &[
                ("kept", "1.0.0", REGISTRY),
                ("bumped", "1.0.0", REGISTRY),
                ("gone", "1.0.0", REGISTRY),
            ],
        )
        .replacen("checksum = \"aa\"", "checksum = \"bb\"", 1),
        &pnpm_lock(&[
            ("@scope/kept@1.0.0", "{integrity: sha512-swapped}"),
            ("@scope/bumped@1.0.0", "{integrity: sha512-b}"),
            ("gone@1.0.0", "{integrity: sha512-g}"),
        ]),
    );
    let (out, named) = repo.check();
    assert!(out.status.success());
    assert_eq!(
        named.lines().collect::<Vec<_>>(),
        [
            "Cargo.lock: kept 1.0.0 changed its source or checksum",
            "web/pnpm-lock.yaml: @scope/kept 1.0.0 changed its source or checksum",
        ]
    );
}

// --lane (da-ftorw): every line an advisory-driven patch bump from the same
// registry exits 0, which puts review/hero on the PR instead of review/steward.

const RUSTSEC_1_0_1: &str = "```toml\n[advisory]\nid = \"RUSTSEC-2026-0001\"\npackage = \"bumped\"\ndate = \"2026-11-01\"\n\n[versions]\npatched = [\">= 1.0.1, < 1.1.0\", \">= 1.1.2\"]\nunaffected = [\"< 0.9.0\"]\n```\n\n# A hole\n";
const NPM_1_0_1: &str = r#"{"@scope/bumped": [{"id": 1, "url": "https://github.com/advisories/GHSA-aaaa-bbbb-cccc", "vulnerable_versions": ">=0.9.0 <1.0.1"}]}"#;

impl Repo {
    /// HEAD with `bumped` at these (version, source) in Cargo.lock and (version,
    /// resolution) in the pnpm lockfile, the rest as the base holds them.
    fn bump(&self, cargo: (&str, &str), pnpm: (&str, &str)) {
        let key = format!("@scope/bumped@{}", pnpm.0);
        self.commit(
            &cargo_lock(
                "0.1.0",
                &[
                    ("kept", "1.0.0", REGISTRY),
                    ("bumped", cargo.0, cargo.1),
                    ("gone", "1.0.0", REGISTRY),
                ],
            ),
            &pnpm_lock(&[
                ("@scope/kept@1.0.0", "{integrity: sha512-k}"),
                (&key, pnpm.1),
                ("gone@1.0.0", "{integrity: sha512-g}"),
            ]),
        );
    }

    /// The lane's check of HEAD against its parent, with these RustSec
    /// advisories of `bumped` and this answer from the npm registry.
    fn lane(&self, rustsec: &[&str], npm: &str) -> (Option<i32>, String) {
        let data = self.0.with_extension("advisories");
        let _ = std::fs::remove_dir_all(&data);
        let crate_dir = data.join("db/crates/bumped");
        std::fs::create_dir_all(&crate_dir).unwrap();
        for (n, advisory) in rustsec.iter().enumerate() {
            std::fs::write(crate_dir.join(format!("RUSTSEC-2026-000{n}.md")), advisory).unwrap();
        }
        std::fs::write(data.join("npm.json"), npm).unwrap();
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/lockfile-check.py");
        let out = Command::new("python3")
            .arg(script)
            .args(["--lane", "HEAD^", "HEAD"])
            .args([data.join("db"), data.join("npm.json")])
            .current_dir(&self.0)
            .output()
            .unwrap();
        let _ = std::fs::remove_dir_all(&data);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            out.status.code() != Some(1) || stderr.contains("::error::"),
            "an exit 1 says why: {stderr}"
        );
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    }
}

const SAME: (&str, &str) = ("1.0.0", "{integrity: sha512-b}");

#[test]
fn a_cargo_patch_bump_an_advisory_names_is_in_the_lane() {
    let repo = Repo::new("lane-cargo");
    repo.bump(("1.0.1", REGISTRY), SAME);
    let (code, named) = repo.lane(&[RUSTSEC_1_0_1], "{}");
    assert_eq!(
        (code, named.as_str()),
        (
            Some(0),
            "Cargo.lock: bumped 1.0.0 -> 1.0.1: RUSTSEC-2026-0001 https://rustsec.org/advisories/RUSTSEC-2026-0001.html\n"
        )
    );
}

#[test]
fn a_pnpm_patch_bump_an_advisory_names_is_in_the_lane() {
    let repo = Repo::new("lane-pnpm");
    repo.bump(("1.0.0", REGISTRY), ("1.0.1", "{integrity: sha512-c}"));
    let (code, named) = repo.lane(&[], NPM_1_0_1);
    assert_eq!(
        (code, named.as_str()),
        (
            Some(0),
            "web/pnpm-lock.yaml: @scope/bumped 1.0.0 -> 1.0.1: GHSA-aaaa-bbbb-cccc https://github.com/advisories/GHSA-aaaa-bbbb-cccc\n"
        )
    );
}

#[test]
fn a_minor_bump_holds_whatever_the_advisory() {
    let repo = Repo::new("lane-minor");
    repo.bump(("1.1.2", REGISTRY), ("1.1.0", "{integrity: sha512-c}"));
    let (code, named) = repo.lane(&[RUSTSEC_1_0_1], NPM_1_0_1);
    assert_eq!(code, Some(2), "{named}");
    assert_eq!(
        named.lines().collect::<Vec<_>>(),
        [
            "Cargo.lock: bumped 1.0.0 -> 1.1.2",
            "web/pnpm-lock.yaml: @scope/bumped 1.0.0 -> 1.1.0",
        ]
    );
}

#[test]
fn a_patch_bump_no_advisory_names_holds() {
    let repo = Repo::new("lane-none");
    repo.bump(("1.0.1", REGISTRY), ("1.0.1", "{integrity: sha512-c}"));
    let (code, named) = repo.lane(&[], "{}");
    assert_eq!(code, Some(2), "{named}");
    assert!(
        !named.contains(": RUSTSEC") && !named.contains(": GHSA"),
        "{named}"
    );
}

/// The advisory names the old version affected, but the new one is not yet
/// patched: 1.0.1 to 1.0.2 is no fix where the fix is 1.1.2.
#[test]
fn an_advisory_whose_patched_range_misses_the_new_version_holds() {
    let repo = Repo::new("lane-unpatched");
    let old = RUSTSEC_1_0_1.replace("\">= 1.0.1, < 1.1.0\", ", "");
    repo.bump(("1.0.1", REGISTRY), ("1.0.1", "{integrity: sha512-c}"));
    let npm = NPM_1_0_1.replace("<1.0.1", "<=1.0.1");
    let (code, named) = repo.lane(&[&old], &npm);
    assert_eq!(code, Some(2), "{named}");
    assert!(
        !named.contains(": RUSTSEC") && !named.contains(": GHSA"),
        "{named}"
    );
}

#[test]
fn one_version_from_another_source_holds() {
    let repo = Repo::new("lane-source");
    repo.bump(
        ("1.0.1", "registry+https://example.com/other"),
        ("1.0.1", "{tarball: https://example.com/bumped-1.0.1.tgz}"),
    );
    let (code, named) = repo.lane(&[RUSTSEC_1_0_1], NPM_1_0_1);
    assert_eq!(code, Some(2), "{named}");
    assert!(
        !named.contains(": RUSTSEC") && !named.contains(": GHSA"),
        "{named}"
    );
}

#[test]
fn a_changed_checksum_at_one_version_holds() {
    let repo = Repo::new("lane-checksum");
    repo.bump(
        ("1.0.0", REGISTRY),
        ("1.0.0", "{integrity: sha512-swapped}"),
    );
    let (code, named) = repo.lane(&[RUSTSEC_1_0_1], NPM_1_0_1);
    assert_eq!(code, Some(2), "{named}");
    assert_eq!(
        named,
        "web/pnpm-lock.yaml: @scope/bumped 1.0.0 changed its source or checksum\n"
    );
}

#[test]
fn one_line_out_of_the_lane_holds_the_lot() {
    let repo = Repo::new("lane-mixed");
    repo.bump(("1.0.1", REGISTRY), ("1.0.1", "{integrity: sha512-c}"));
    let (code, named) = repo.lane(&[RUSTSEC_1_0_1], "{}");
    assert_eq!(code, Some(2), "{named}");
    assert_eq!(
        named.lines().collect::<Vec<_>>(),
        [
            "Cargo.lock: bumped 1.0.0 -> 1.0.1: RUSTSEC-2026-0001 https://rustsec.org/advisories/RUSTSEC-2026-0001.html",
            "web/pnpm-lock.yaml: @scope/bumped 1.0.0 -> 1.0.1",
        ]
    );
}

/// What a failed fetch leaves: no answer from npm, an advisory cut short.
#[test]
fn advisories_it_cannot_read_hold() {
    let repo = Repo::new("lane-unread");
    repo.bump(("1.0.1", REGISTRY), ("1.0.1", "{integrity: sha512-c}"));
    let (code, _) = repo.lane(&[RUSTSEC_1_0_1], "");
    assert_eq!(code, Some(1));
    let (code, _) = repo.lane(&["```toml\n[advisory]\n"], NPM_1_0_1);
    assert_eq!(code, Some(1));
}

/// What the workflow asks the npm registry about: the old version of each
/// pnpm patch bump, nothing of Cargo.lock's or of another kind of change.
#[test]
fn the_npm_query_names_each_pnpm_patch_bump_old_version() {
    let repo = Repo::new("lane-query");
    repo.bump(("1.0.1", REGISTRY), ("1.0.1", "{integrity: sha512-c}"));
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/lockfile-check.py");
    let out = Command::new("python3")
        .arg(script)
        .args(["--npm-query", "HEAD^", "HEAD"])
        .current_dir(&repo.0)
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "{\"@scope/bumped\": [\"1.0.0\"]}\n"
    );
}

/// No change at all is no advisory-driven bump: the lane is for lines.
#[test]
fn no_change_is_not_in_the_lane() {
    let repo = Repo::new("lane-empty");
    repo.bump(("1.0.0", REGISTRY), SAME);
    assert_eq!(
        repo.lane(&[RUSTSEC_1_0_1], NPM_1_0_1),
        (Some(2), String::new())
    );
}

/// The bounds as cargo and npm read them, the script's own reading of each
/// against a table: a caret below the first figure that is not 0, a tilde the
/// minor, a pre-release just below its release, and npm's sets.
#[test]
fn ranges_read_as_cargo_and_npm_read_them() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/lockfile-check.py");
    let check = r#"
import importlib.util, sys
spec = importlib.util.spec_from_file_location("lc", sys.argv[1])
lc = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lc)
cases = [
    ("1.9.9", "^1.2.3", "^", True), ("2.0.0", "^1.2.3", "^", False),
    ("0.2.9", "^0.2.3", "^", True), ("0.3.0", "^0.2.3", "^", False),
    ("0.0.3", "^0.0.3", "^", True), ("0.0.4", "^0.0.3", "^", False),
    ("0.0.9", "^0.0", "^", True), ("0.1.0", "^0.0", "^", False),
    ("1.2.9", "~1.2.3", "^", True), ("1.3.0", "~1.2", "^", False), ("1.9.0", "~1", "^", True),
    ("1.2.3", "1.2.3", "^", True), ("1.3.0", "1.2.3", "^", True), ("1.2.4", "1.2.3", "=", False),
    ("1.5.3", ">= 1.5.1, < 1.6.0", "^", True), ("1.6.0", ">= 1.5.1, < 1.6.0", "^", False),
    ("0.103.9", "< 0.104.0-alpha.1", "^", True), ("0.104.0", "< 0.104.0-alpha.1", "^", False),
    ("0.104.0", ">= 0.104.0-alpha.8", "^", True),
    ("4.17.23", ">=4.0.0 <=4.17.23", "=", True), ("4.17.24", ">=4.0.0 <=4.17.23", "=", False),
    ("1.5.0", "1.0.0 - 1.5.0", "=", True), ("1.5.1", "1.0.0 - 1.5.0", "=", False),
    ("1.5.1", "<1.0.0 || >=1.5.1", "=", True), ("1.2.0", "<1.0.0 || >=1.5.1", "=", False),
    ("9.9.9", "*", "=", True),
]
wrong = [c for c in cases if lc.within(lc.version(c[0]), c[1], c[2]) != c[3]]
for unread in ["1.x", "<=1.2", "^1.0.0-alpha", ">0"]:
    try:
        lc.within(lc.version("1.0.0"), unread, "=")
        wrong.append(("read", unread))
    except ValueError:
        pass
sys.exit(f"read wrong: {wrong}" if wrong else 0)
"#;
    let out = Command::new("python3")
        .args(["-c", check])
        .arg(script)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

// A companion (da-qv5so; vividn, 2026-11-30): a patch bump no advisory names
// rides the lane when the NEW lock entry of a line an advisory names depends on
// it, as url 2.5.9, RUSTSEC-2026-0592's fix, requires form_urlencoded 1.2.3 (#2156).

const COMPANION_OF_BUMPED: &str = "Cargo.lock: bumped 1.0.0 -> 1.0.1: RUSTSEC-2026-0001 https://rustsec.org/advisories/RUSTSEC-2026-0001.html";

impl Repo {
    /// A base holding `companion` at `from` (version, source), then HEAD with
    /// `bumped` at 1.0.1 whose entry lists `deps`, and `companion` at `to`.
    fn companion(&self, deps: &str, from: (&str, &str), to: (&str, &str)) {
        for (bumped, companion, deps) in [("1.0.0", from, ""), ("1.0.1", to, deps)] {
            let lock = cargo_lock(
                "0.1.0",
                &[
                    ("kept", "1.0.0", REGISTRY),
                    ("bumped", bumped, REGISTRY),
                    ("gone", "1.0.0", REGISTRY),
                    ("companion", companion.0, companion.1),
                ],
            );
            let lock = lock.replace(
                &format!("name = \"bumped\"\nversion = \"{bumped}\"\n"),
                &format!("name = \"bumped\"\nversion = \"{bumped}\"\ndependencies = [{deps}]\n"),
            );
            self.commit(
                &lock,
                &pnpm_lock(&[("gone@1.0.0", "{integrity: sha512-g}")]),
            );
        }
    }
}

#[test]
fn a_companion_the_advisory_crate_depends_on_is_in_the_lane() {
    for (case, deps) in [
        ("lane-companion", "\"companion\", \"kept\""),
        ("lane-companion-at", "\"companion 1.2.3\""),
    ] {
        let repo = Repo::new(case);
        repo.companion(deps, ("1.2.2", REGISTRY), ("1.2.3", REGISTRY));
        let (code, named) = repo.lane(&[RUSTSEC_1_0_1], "{}");
        assert_eq!(code, Some(0), "{deps}: {named}");
        assert_eq!(
            named.lines().collect::<Vec<_>>(),
            [
                COMPANION_OF_BUMPED,
                "Cargo.lock: companion 1.2.2 -> 1.2.3: companion of bumped (RUSTSEC-2026-0001)",
            ],
            "{deps}"
        );
    }
}

#[test]
fn a_companion_the_advisory_crate_does_not_depend_on_holds() {
    for (case, deps) in [
        ("lane-companion-unlisted", "\"kept\""),
        ("lane-companion-other", "\"companion 1.2.2\""),
    ] {
        let repo = Repo::new(case);
        repo.companion(deps, ("1.2.2", REGISTRY), ("1.2.3", REGISTRY));
        let (code, named) = repo.lane(&[RUSTSEC_1_0_1], "{}");
        assert_eq!(code, Some(2), "{deps}: {named}");
        assert_eq!(
            named.lines().collect::<Vec<_>>(),
            [COMPANION_OF_BUMPED, "Cargo.lock: companion 1.2.2 -> 1.2.3"],
            "{deps}"
        );
    }
}

#[test]
fn a_companion_with_a_minor_bump_holds() {
    let repo = Repo::new("lane-companion-minor");
    repo.companion("\"companion\"", ("1.2.2", REGISTRY), ("1.3.0", REGISTRY));
    let (code, named) = repo.lane(&[RUSTSEC_1_0_1], "{}");
    assert_eq!(code, Some(2), "{named}");
    assert_eq!(
        named.lines().collect::<Vec<_>>(),
        [COMPANION_OF_BUMPED, "Cargo.lock: companion 1.2.2 -> 1.3.0"]
    );
}

#[test]
fn a_companion_from_another_source_holds() {
    let other = "registry+https://example.com/other";
    let repo = Repo::new("lane-companion-source");
    repo.companion("\"companion\"", ("1.2.2", REGISTRY), ("1.2.3", other));
    let (code, named) = repo.lane(&[RUSTSEC_1_0_1], "{}");
    assert_eq!(code, Some(2), "{named}");
    assert_eq!(
        named.lines().collect::<Vec<_>>(),
        [
            COMPANION_OF_BUMPED,
            "Cargo.lock: companion 1.2.2 -> 1.2.3 (held: from registry+https://example.com/other, not crates.io)"
        ]
    );
}

/// The advisory crate's line is what puts its companion in: without an
/// advisory naming it, both lines hold.
#[test]
fn companions_with_no_line_an_advisory_names_hold() {
    let repo = Repo::new("lane-companion-alone");
    repo.companion("\"companion\"", ("1.2.2", REGISTRY), ("1.2.3", REGISTRY));
    let (code, named) = repo.lane(&[], "{}");
    assert_eq!(code, Some(2), "{named}");
    assert_eq!(
        named.lines().collect::<Vec<_>>(),
        [
            "Cargo.lock: bumped 1.0.0 -> 1.0.1",
            "Cargo.lock: companion 1.2.2 -> 1.2.3",
        ]
    );
}

/// pnpm's lockfile gives its edges in `snapshots:`, a key there carrying its
/// peers: the same rule over them.
#[test]
fn a_pnpm_companion_the_snapshot_depends_on_is_in_the_lane() {
    let repo = Repo::new("lane-companion-pnpm");
    let cargo = cargo_lock("0.1.0", &[("kept", "1.0.0", REGISTRY)]);
    let snapshots = |bumped: &str, companion: &str| {
        pnpm_lock(&[
            (&format!("@scope/bumped@{bumped}"), "{integrity: sha512-b}"),
            (&format!("companion@{companion}"), "{integrity: sha512-c}"),
        ])
        .replace(
            "snapshots:\n\n",
            &format!("snapshots:\n\n  '@scope/bumped@{bumped}(peer@2.0.0)':\n    dependencies:\n      companion: {companion}\n      kept: 1.0.0(peer@2.0.0)\n\n  companion@{companion}: {{}}\n\n"),
        )
    };
    repo.commit(&cargo, &snapshots("1.0.0", "1.2.2"));
    repo.commit(&cargo, &snapshots("1.0.1", "1.2.3"));
    let (code, named) = repo.lane(&[], NPM_1_0_1);
    assert_eq!(code, Some(0), "{named}");
    assert_eq!(
        named.lines().collect::<Vec<_>>(),
        [
            "web/pnpm-lock.yaml: @scope/bumped 1.0.0 -> 1.0.1: GHSA-aaaa-bbbb-cccc https://github.com/advisories/GHSA-aaaa-bbbb-cccc",
            "web/pnpm-lock.yaml: companion 1.2.2 -> 1.2.3: companion of @scope/bumped (GHSA-aaaa-bbbb-cccc)",
        ]
    );
}

// Cargo.lock's lane is crates.io's alone (da-uar51): a crate from another
// registry named like an advised crates.io one is no fix of it.

const SPARSE: &str = "sparse+https://index.crates.io/";

#[test]
fn an_advisory_named_bump_from_another_registry_holds_naming_its_source() {
    for (case, source) in [
        ("lane-other-registry", "registry+https://evil.example/index"),
        ("lane-other-sparse", "sparse+https://evil.example/"),
    ] {
        let repo = Repo::new(case);
        repo.commit(
            &cargo_lock("0.1.0", &[("bumped", "1.0.0", source)]),
            &pnpm_lock(&[("gone@1.0.0", "{integrity: sha512-g}")]),
        );
        repo.commit(
            &cargo_lock("0.1.0", &[("bumped", "1.0.1", source)]),
            &pnpm_lock(&[("gone@1.0.0", "{integrity: sha512-g}")]),
        );
        let (code, named) = repo.lane(&[RUSTSEC_1_0_1], "{}");
        assert_eq!(code, Some(2), "{source}: {named}");
        assert_eq!(
            named,
            format!("Cargo.lock: bumped 1.0.0 -> 1.0.1 (held: from {source}, not crates.io)\n")
        );
    }
}

#[test]
fn an_advisory_named_bump_from_either_crates_io_source_is_in_the_lane() {
    for (case, source) in [
        ("lane-crates-io", REGISTRY),
        ("lane-crates-io-sparse", SPARSE),
    ] {
        let repo = Repo::new(case);
        repo.commit(
            &cargo_lock("0.1.0", &[("bumped", "1.0.0", source)]),
            &pnpm_lock(&[("gone@1.0.0", "{integrity: sha512-g}")]),
        );
        repo.commit(
            &cargo_lock("0.1.0", &[("bumped", "1.0.1", source)]),
            &pnpm_lock(&[("gone@1.0.0", "{integrity: sha512-g}")]),
        );
        let (code, named) = repo.lane(&[RUSTSEC_1_0_1], "{}");
        assert_eq!(code, Some(0), "{source}: {named}");
        assert_eq!(named, format!("{COMPANION_OF_BUMPED}\n"), "{source}");
    }
}

/// A listing naming a source names that source's crate: a companion from
/// crates.io is no dependency of a listing that names another registry.
#[test]
fn a_companion_listed_from_another_source_holds() {
    let repo = Repo::new("lane-companion-listed-elsewhere");
    let deps = "\"companion 1.2.3 (registry+https://evil.example/index)\"";
    repo.companion(deps, ("1.2.2", REGISTRY), ("1.2.3", REGISTRY));
    let (code, named) = repo.lane(&[RUSTSEC_1_0_1], "{}");
    assert_eq!(code, Some(2), "{named}");
    assert_eq!(
        named.lines().collect::<Vec<_>>(),
        [COMPANION_OF_BUMPED, "Cargo.lock: companion 1.2.2 -> 1.2.3"]
    );
    let repo = Repo::new("lane-companion-listed-here");
    let deps = format!("\"companion 1.2.3 ({REGISTRY})\"");
    repo.companion(&deps, ("1.2.2", REGISTRY), ("1.2.3", REGISTRY));
    let (code, named) = repo.lane(&[RUSTSEC_1_0_1], "{}");
    assert_eq!(code, Some(0), "its own source named: {named}");
}
