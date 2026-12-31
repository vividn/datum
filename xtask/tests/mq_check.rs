//! scripts/mq-check.sh against a fixture repo. With --dry-run (da-678rb): what a
//! can's gate would run for a selection, for the whole-suite answer, and for a PR
//! into an integration branch. Without it, on stubs: what a can's gate runs at and
//! logs (da-9az39).
//!
//! origin/staging is `base` then `moved`, and the maps are of `moved`, so a PR
//! forked at `base` is older than its map, as a can's branch often is.

use std::path::{Path, PathBuf};
use std::process::Command;

const PERMIT: &str = r#"[[branch]]
name = "integration/tutorial"
epic = "da-x"
review = "light"
web_tests_glob = "tests/tutorial*.test.mjs"
web_tests = ["tests/tree.test.mjs", "tests/tutorial.test.mjs"]
"#;

struct Repo {
    dir: PathBuf,
    base: String,
    moved: String,
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Repo {
    /// The fixture, with `reaching` web test files besides a.test.mjs all
    /// reaching web/src/a.ts in the web map and importing it, checked out on
    /// `pr` at `base`. tree.test.mjs reaches it through two support modules,
    /// s.mjs and t.mjs, three hops, and reaches only b.ts in the map.
    fn new(case: &str, reaching: usize) -> Repo {
        let dir = std::env::temp_dir().join(format!("mq-check-{}-{case}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut repo = Repo {
            dir,
            base: String::new(),
            moved: String::new(),
        };
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        for f in [
            "scripts/mq-check.sh",
            "scripts/install-nextest.sh",
            "scripts/integration-permit.py",
            "web/scripts/testmap.mjs",
        ] {
            let to = repo.dir.join(f);
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::copy(root.join(f), to).unwrap();
        }
        repo.git(&["init", "-q", "-b", "main"]);
        repo.write(".forgejo/integration-branches.toml", PERMIT);
        for f in ["web/src/a.ts", "web/src/b.ts", "web/static/x.txt"] {
            repo.write(f, "one\n");
        }
        repo.write("crates/a/src/lib.rs", "pub fn a() -> u8 {\n    1\n}\n");
        repo.write("crates/a/tests/t.rs", "#[test]\nfn old() {}\n");
        repo.write("crates/a/Cargo.toml", "");
        repo.write("crates/b/Cargo.toml", "");
        let mut reached = vec!["tests/a.test.mjs".to_string()];
        reached.extend((0..reaching).map(|i| format!("tests/many{i}.test.mjs")));
        let others = ["tree", "tutorial", "b"].map(|t| format!("tests/{t}.test.mjs"));
        for t in &reached {
            repo.write(&format!("web/{t}"), "import '../src/a.ts';\n");
        }
        for t in &others {
            let text = if t.contains("tree") {
                "import './support/s.mjs';\n"
            } else {
                "// a test\n"
            };
            repo.write(&format!("web/{t}"), text);
        }
        repo.write("web/tests/support/s.mjs", "import './t.mjs';\n");
        repo.write("web/tests/support/t.mjs", "import '../../src/a.ts';\n");
        repo.base = repo.commit("base");
        repo.write("web/src/b.ts", "two\n");
        repo.moved = repo.commit("moved");
        repo.git(&["update-ref", "refs/remotes/origin/staging", &repo.moved]);

        let files: serde_json::Map<String, serde_json::Value> = reached
            .iter()
            .map(|t| (t.clone(), serde_json::json!(["src/a.ts"])))
            .chain(
                others
                    .iter()
                    .map(|t| (t.clone(), serde_json::json!(["src/b.ts"]))),
            )
            .collect();
        repo.git(&["checkout", "-q", "-b", "maps"]);
        repo.write(
            "testmap-web.json",
            &serde_json::json!({"commit": repo.moved, "files": files, "always": []}).to_string(),
        );
        repo.write(
            "testmap.json",
            &serde_json::json!({
                "commit": repo.moved,
                "tests": [["workspace", "a", "reaches_a"]],
                "sets": [[0]],
                "files": {"crates/a/src/lib.rs": [[1, 3, 0]]},
                "always": [],
            })
            .to_string(),
        );
        let maps = repo.commit("maps");
        repo.git(&["update-ref", "refs/remotes/origin/testmap", &maps]);
        repo.git(&["checkout", "-q", "-b", "pr", &repo.base]);
        repo
    }

    fn git(&self, args: &[&str]) -> String {
        let out = self
            .cmd("git")
            .args(["-c", "user.name=a", "-c", "user.email=a@example.com"])
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    }

    fn cmd(&self, program: &str) -> Command {
        let mut cmd = Command::new(program);
        cmd.current_dir(&self.dir)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1");
        cmd
    }

    fn write(&self, path: &str, text: &str) {
        let to = self.dir.join(path);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::write(to, text).unwrap();
    }

    fn commit(&self, message: &str) -> String {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", message]);
        self.git(&["rev-parse", "HEAD"])
    }

    /// The gate's plan, as `role` would run it: (exit ok, stdout + stderr).
    fn plan(&self, role: &str, flags: &[&str]) -> (bool, String) {
        self.plan_asking(role, flags, "")
    }

    /// `plan` with `web_tests` for DATUM_WEB_TESTS.
    fn plan_asking(&self, role: &str, flags: &[&str], web_tests: &str) -> (bool, String) {
        // The gate reads cargo-nextest's presence, not what it does.
        let stubs = self.dir.join(".git/stubs");
        std::fs::create_dir_all(&stubs).unwrap();
        let nextest = stubs.join("cargo-nextest");
        std::fs::write(&nextest, "#!/bin/sh\n").unwrap();
        self.cmd("chmod").arg("+x").arg(&nextest).status().unwrap();
        let path = format!(
            "{}:{}",
            stubs.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let out = self
            .cmd("bash")
            .args(["scripts/mq-check.sh", "--dry-run"])
            .args(flags)
            .env("PATH", path)
            .env("CT_ROLE", role)
            .env("MQ_XTASK", env!("CARGO_BIN_EXE_xtask"))
            .env_remove("GT_ROLE")
            .env_remove("MQ_BASE")
            .env_remove("MQ_FULL")
            .env("DATUM_WEB_TESTS", web_tests)
            .env_remove("CI")
            .output()
            .unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        (out.status.success(), text)
    }

    fn can_plan(&self) -> String {
        let (ok, text) = self.plan("daydumb/cans/x", &[]);
        assert!(ok, "{text}");
        text
    }
}

/// The test files the plan lists, its `  tests/…` lines.
fn listed(plan: &str) -> Vec<&str> {
    plan.lines()
        .filter_map(|l| l.strip_prefix("  tests/"))
        .filter(|l| !l.contains('←'))
        .collect()
}

#[test]
fn a_selection_runs_what_the_map_picks_though_the_map_is_newer_than_the_fork() {
    let repo = Repo::new("selection", 0);
    repo.write("web/src/a.ts", "changed\n");
    repo.write("crates/a/src/lib.rs", "pub fn a() -> u8 {\n    2\n}\n");
    repo.commit("the change");
    let plan = repo.can_plan();
    assert!(plan.contains("the selection, as CI"), "{plan}");
    assert_eq!(listed(&plan), ["a.test.mjs"], "{plan}");
    assert!(
        plan.contains("Rust tests (workspace): cargo nextest run --workspace --no-fail-fast --no-tests=pass -- --exact reaches_a"),
        "{plan}"
    );
    assert!(plan.contains("(e2e-full): no test reaches"), "{plan}");
}

/// A PR runs the narrow rule (da-6akb0qt1): a test naming the changed file, one
/// hop, and not one reaching it through two support modules, three.
#[test]
fn a_pr_runs_the_direct_reader_of_a_change_and_not_a_three_hop_one() {
    let repo = Repo::new("narrow", 0);
    repo.write("web/src/a.ts", "changed\n");
    repo.commit("the change");
    let plan = repo.can_plan();
    assert!(
        plan.contains("tests/a.test.mjs ← web/src/a.ts: names it (1 hop)"),
        "{plan}"
    );
    assert_eq!(listed(&plan), ["a.test.mjs"], "{plan}");
    assert!(plan.contains("1 of 4 web test files run"), "{plan}");
}

/// Two hops: tree.test.mjs names s.mjs, which imports the changed t.mjs.
#[test]
fn a_pr_runs_a_reader_of_a_module_importing_the_change_at_two_hops() {
    let repo = Repo::new("two-hops", 0);
    repo.write(
        "web/tests/support/t.mjs",
        "import '../../src/a.ts';\n// changed\n",
    );
    repo.commit("the change");
    let plan = repo.can_plan();
    assert!(
        plan.contains("tests/tree.test.mjs ← web/tests/support/t.mjs: names tests/support/s.mjs, which imports it (2 hops)"),
        "{plan}"
    );
    assert!(listed(&plan).contains(&"tree.test.mjs"), "{plan}");
}

#[test]
fn a_pr_runs_a_test_file_it_edits_at_zero_hops() {
    let repo = Repo::new("edited", 0);
    repo.write("web/tests/b.test.mjs", "// a test, edited\n");
    repo.commit("the change");
    let plan = repo.can_plan();
    assert!(
        plan.contains("tests/b.test.mjs ← web/tests/b.test.mjs: added or edited (0 hops)"),
        "{plan}"
    );
    assert_eq!(listed(&plan), ["b.test.mjs"], "{plan}");
}

/// The escape: a `Web-Tests: all` trailer selects by the map, which reaches
/// b.ts from three tests no import names it in.
#[test]
fn a_web_tests_all_trailer_selects_by_the_map() {
    let repo = Repo::new("escape", 0);
    repo.write("web/src/b.ts", "changed\n");
    repo.commit("the change");
    assert_eq!(listed(&repo.can_plan()), Vec::<&str>::new());
    repo.write("web/src/b.ts", "changed again\n");
    repo.commit("again\n\nWeb-Tests: all");
    let plan = repo.can_plan();
    assert!(
        plan.contains("by the map, as asked (a Web-Tests: all trailer)"),
        "{plan}"
    );
    assert_eq!(
        listed(&plan),
        ["b.test.mjs", "tree.test.mjs", "tutorial.test.mjs"],
        "{plan}"
    );
}

/// da_dynmxg7z: a name in a `Web-Tests:` trailer joins the selection, and one that is no test file is red.
#[test]
fn a_web_tests_trailer_adds_the_files_it_names_and_a_name_of_none_fails_the_gate() {
    let repo = Repo::new("named", 0);
    repo.write("web/src/b.ts", "changed\n");
    repo.commit("the change\n\nWeb-Tests: tutorial");
    let plan = repo.can_plan();
    assert_eq!(listed(&plan), ["tutorial.test.mjs"], "{plan}");
    repo.write("web/src/b.ts", "changed again\n");
    repo.commit("again\n\nWeb-Tests: tutorail");
    let (ok, plan) = repo.plan("daydumb/cans/x", &[]);
    assert!(!ok, "{plan}");
    assert!(plan.contains("names no web test file: tutorail"), "{plan}");
}

/// `reads_the_tree` reaches no function of the change, as a guard reading the
/// tree as text reaches none but its own (da-o2vna).
#[test]
fn a_change_under_crates_reaching_no_test_still_runs_what_reads_the_tree() {
    let repo = Repo::new("tree-reader", 0);
    repo.git(&["checkout", "-q", "maps"]);
    repo.write(
        "testmap.json",
        &serde_json::json!({
            "commit": repo.moved,
            "tests": [["workspace", "a", "reads_the_tree"]],
            "sets": [[]],
            "files": {"crates/a/src/lib.rs": [[1, 3, 0]]},
            "always": [0],
        })
        .to_string(),
    );
    let maps = repo.commit("a map with a reader of the tree");
    repo.git(&["update-ref", "refs/remotes/origin/testmap", &maps]);
    repo.git(&["checkout", "-q", "pr"]);
    repo.write("crates/a/src/lib.rs", "pub fn a() -> u8 {\n    2\n}\n");
    repo.commit("the change");
    let plan = repo.can_plan();
    assert!(
        plan.contains("--no-fail-fast --no-tests=pass -- --exact reads_the_tree"),
        "{plan}"
    );
}

/// A schema bump reaches the browser's upgrade path, and no other crate file
/// runs a web test (da-ako1r).
#[test]
fn a_migration_runs_the_web_tests_that_upgrade_a_file_and_no_other_crate_file_does() {
    let repo = Repo::new("migration", 0);
    repo.write("web/tests/first-paint.test.mjs", "// a test\n");
    repo.commit("the upgrade test");
    let base = repo.git(&["rev-parse", "HEAD"]);
    repo.git(&["update-ref", "refs/remotes/origin/staging", &base]);
    repo.write("crates/a/src/lib.rs", "pub fn a() -> u8 {\n    2\n}\n");
    repo.commit("a crate's change");
    let plan = repo.can_plan();
    assert!(!plan.contains("web tests:"), "{plan}");
    repo.write(
        "crates/datum-core/src/migrations/mod.rs",
        "pub const CURRENT_SCHEMA_VERSION: u32 = 2;\n",
    );
    repo.commit("a migration");
    let plan = repo.can_plan();
    assert_eq!(listed(&plan), ["first-paint.test.mjs"], "{plan}");
}

#[test]
fn the_whole_suite_answer_runs_the_prs_own_tests_and_says_why() {
    let repo = Repo::new("whole", 0);
    repo.write("web/static/x.txt", "changed\n");
    repo.write("web/tests/b.test.mjs", "// edited\n");
    repo.write("Cargo.lock", "# changed\n");
    repo.write(
        "crates/a/tests/t.rs",
        "#[test]\nfn old() {}\n#[test]\nfn mine() {}\n",
    );
    repo.commit("the change");
    let plan = repo.can_plan();
    assert!(
        plan.contains("web/static/x.txt: the web suite reads it"),
        "{plan}"
    );
    assert!(plan.contains("CI runs the rest"), "{plan}");
    assert_eq!(listed(&plan), ["b.test.mjs"], "{plan}");
    assert!(plan.contains("Cargo.lock: a manifest"), "{plan}");
    assert!(plan.contains("--no-tests=pass mine"), "{plan}");
    assert!(!plan.contains("--no-tests=pass old"), "{plan}");
}

#[test]
fn no_own_test_on_the_whole_suite_answer_runs_nothing_and_passes() {
    let repo = Repo::new("whole-none", 0);
    repo.write("web/static/x.txt", "changed\n");
    repo.commit("the change");
    let plan = repo.can_plan();
    assert!(plan.contains("web tests: 0 files"), "{plan}");
}

#[test]
fn a_selection_over_the_threshold_is_the_whole_suite_answer() {
    let script = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/mq-check.sh"),
    )
    .unwrap();
    let max: usize = script
        .lines()
        .find_map(|l| l.strip_prefix("MAX_LOCAL_WEB_FILES="))
        .unwrap()
        .parse()
        .unwrap();

    let at = Repo::new("at-threshold", max - 1);
    at.write("web/src/a.ts", "changed\n");
    at.commit("the change");
    let plan = at.can_plan();
    assert_eq!(listed(&plan).len(), max, "{plan}");

    let over = Repo::new("over-threshold", max);
    over.write("web/src/a.ts", "changed\n");
    over.write("web/tests/b.test.mjs", "// edited\n");
    over.commit("the change");
    let plan = over.can_plan();
    assert!(plan.contains("more than MAX_LOCAL_WEB_FILES"), "{plan}");
    assert_eq!(listed(&plan), ["b.test.mjs"], "{plan}");
}

/// `pr` on `integration/tutorial`, which left staging at `base`, so the maps'
/// commit is no ancestor of it.
fn on_tutorial(case: &str) -> Repo {
    let repo = Repo::new(case, 0);
    repo.write("web/tutorial.txt", "the branch's own\n");
    let tip = repo.commit("on the branch");
    repo.git(&[
        "update-ref",
        "refs/remotes/origin/integration/tutorial",
        &tip,
    ]);
    repo
}

#[test]
fn a_pr_into_an_integration_branch_runs_the_permits_list() {
    let repo = on_tutorial("tutorial");
    repo.write("web/src/a.ts", "changed\n");
    repo.write("web/tests/b.test.mjs", "// edited\n");
    repo.commit("the change");
    let plan = repo.can_plan();
    assert!(plan.contains("a PR into integration/tutorial"), "{plan}");
    assert!(plan.contains("the permit's list"), "{plan}");
    assert!(!plan.contains("not the selection"), "{plan}");
    assert_eq!(
        listed(&plan),
        ["b.test.mjs", "tree.test.mjs", "tutorial.test.mjs"],
        "{plan}"
    );
}

#[test]
fn an_integration_branchs_red_list_is_red_here_too() {
    let repo = on_tutorial("tutorial-glob");
    repo.write("web/tests/tutorial-new.test.mjs", "// new\n");
    repo.commit("the change");
    let (ok, text) = repo.plan("daydumb/cans/x", &[]);
    assert!(!ok && text.contains("is not in its web_tests"), "{text}");
}

#[test]
fn an_integration_branchs_own_tip_is_its_final_pr_into_staging() {
    let repo = on_tutorial("tutorial-tip");
    let plan = repo.can_plan();
    assert!(!plan.contains("a PR into integration"), "{plan}");
    assert!(plan.contains("not the selection"), "{plan}");
}

#[test]
fn the_flag_and_the_refinery_run_the_whole_web_suite() {
    let repo = Repo::new("full", 0);
    repo.write("web/src/a.ts", "changed\n");
    repo.commit("the change");
    for (role, flags) in [
        ("daydumb/cans/x", &["--full"][..]),
        ("daydumb/alchemiter", &[][..]),
    ] {
        let (ok, plan) = repo.plan(role, flags);
        assert!(ok, "{plan}");
        assert!(
            plan.contains("running the web check and suite"),
            "{role}: {plan}"
        );
        assert!(!plan.contains("web tests:"), "{role}: {plan}");
    }
}

/// da_v1ms9zv0: `--full` was green on a crates-only diff with no web test run.
#[test]
fn the_flag_runs_the_whole_web_suite_whatever_the_diff() {
    for path in ["crates/a/src/lib.rs", "README.md"] {
        let repo = Repo::new("full-no-web", 0);
        repo.write(path, "// changed\n");
        repo.commit("the change");
        let (ok, plan) = repo.plan("daydumb/cans/x", &["--full"]);
        assert!(ok, "{plan}");
        assert!(
            plan.contains("running the web check and suite"),
            "{path}: {plan}"
        );
        assert!(plan.contains("one of two box-wide slots"), "{path}: {plan}");
        assert!(!plan.contains("nothing to run"), "{path}: {plan}");
    }
}

/// da_0chgsysg: `DATUM_WEB_TESTS=all` beside a crate is the whole web suite, the Rust half still
/// the selection; with no crate changed it selects by the map.
#[test]
fn all_asked_of_a_diff_touching_crates_runs_the_whole_web_suite() {
    let repo = Repo::new("all-crates", 0);
    repo.write("crates/a/src/lib.rs", "pub fn a() -> u8 {\n    2\n}\n");
    repo.commit("the change");
    assert!(!repo.can_plan().contains("web check and suite"));
    let (ok, plan) = repo.plan_asking("daydumb/cans/x", &[], "all");
    assert!(ok, "{plan}");
    assert!(
        plan.contains("the diff touches crates/: running the web check and suite"),
        "{plan}"
    );
    assert!(plan.contains("one of two box-wide slots"), "{plan}");
    assert!(plan.contains("-- --exact reaches_a"), "{plan}");

    let web = Repo::new("all-web", 0);
    web.write("web/src/a.ts", "changed\n");
    web.commit("the change");
    let (ok, plan) = web.plan_asking("daydumb/cans/x", &[], "all");
    assert!(ok, "{plan}");
    assert!(plan.contains("by the map, as asked"), "{plan}");
    assert!(!plan.contains("web check and suite"), "{plan}");
}

/// A can's real gate, with `pnpm` and `cargo` a stub that says what it was given
/// and then runs `then`: its child, for the test to signal its bash, and the path
/// of what the stub said.
fn gate(repo: &Repo, then: &str) -> (std::process::Child, PathBuf) {
    gate_with(repo, then, &[])
}

fn gate_with(repo: &Repo, then: &str, flags: &[&str]) -> (std::process::Child, PathBuf) {
    gate_on(repo, then, flags, None)
}

/// The gate, its `node` the one at `node` where given, a stub printing nothing otherwise.
fn gate_on(
    repo: &Repo,
    then: &str,
    flags: &[&str],
    node: Option<&Path>,
) -> (std::process::Child, PathBuf) {
    gate_home(repo, then, flags, node, &repo.dir.join(".git/cargo-home"))
}

/// The gate, with `cargo_home` for its `CARGO_HOME`.
fn gate_home(
    repo: &Repo,
    then: &str,
    flags: &[&str],
    node: Option<&Path>,
    cargo_home: &Path,
) -> (std::process::Child, PathBuf) {
    let stubs = repo.dir.join(".git/stubs");
    std::fs::create_dir_all(&stubs).unwrap();
    let said = repo.dir.join(".git/said");
    let stub = format!(
        "#!/bin/sh\necho \"files=$DATUM_TEST_CONCURRENCY nice=$(nice)\" >>{}\n{then}\n",
        said.display()
    );
    for name in ["pnpm", "cargo"] {
        let to = stubs.join(name);
        std::fs::write(&to, &stub).unwrap();
        repo.cmd("chmod").arg("+x").arg(&to).status().unwrap();
    }
    // Seen on PATH, or the gate's fallback puts the real pnpm ahead of these. The
    // selection it leaves empty is the dry runs' to test: the gate reads none and goes on.
    let stub = stubs.join("node");
    let _ = std::fs::remove_file(&stub);
    match node {
        Some(real) => std::os::unix::fs::symlink(real, &stub).unwrap(),
        None => {
            std::fs::write(&stub, "#!/bin/sh\n").unwrap();
            repo.cmd("chmod").arg("+x").arg(&stub).status().unwrap();
        }
    }
    let path = format!(
        "{}:{}",
        stubs.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let out = std::fs::File::create(repo.dir.join(".git/gate.out")).unwrap();
    let child = repo
        .cmd("bash")
        .arg("scripts/mq-check.sh")
        .args(flags)
        .env("PATH", path)
        .env("TMPDIR", repo.dir.join(".git"))
        .env("CARGO_HOME", cargo_home)
        .env("MQ_SLOT_DIR", repo.dir.join(".git"))
        .env("CT_ROLE", "daydumb/cans/x")
        .env("DATUM_TEST_CONCURRENCY", "3")
        .env_remove("GT_ROLE")
        .env_remove("MQ_BASE")
        .env_remove("MQ_FULL")
        .env_remove("DATUM_WEB_TESTS")
        .env_remove("CI")
        .stdout(out.try_clone().unwrap())
        .stderr(out)
        .spawn()
        .unwrap();
    (child, said)
}

fn gate_log(repo: &Repo) -> String {
    std::fs::read_to_string(repo.dir.join(".git/datum-gates.log")).unwrap_or_default()
}

#[test]
fn a_cans_gate_runs_six_files_at_nice_10_whatever_it_pinned_and_logs_what_it_cost() {
    let repo = Repo::new("gate-line", 0);
    repo.write("web/src/a.ts", "changed\n");
    repo.commit("the change");
    let (mut child, said) = gate(&repo, "exit 0");
    assert!(child.wait().unwrap().success());
    let said = std::fs::read_to_string(said).unwrap();
    assert!(said.lines().last().unwrap() == "files=6 nice=10", "{said}");
    let log = gate_log(&repo);
    assert!(log.contains(" daydumb/cans/x ran="), "{log}");
    assert!(log.contains("s exit=0 load="), "{log}");
}

#[test]
fn a_failed_gate_logs_its_status_and_exits_with_it() {
    let repo = Repo::new("gate-red", 0);
    repo.write("web/src/a.ts", "changed\n");
    repo.commit("the change");
    let (mut child, _) = gate(&repo, "exit 7");
    assert_eq!(child.wait().unwrap().code(), Some(7));
    let log = gate_log(&repo);
    assert!(log.contains("s exit=7 load="), "{log}");
}

#[test]
fn a_killed_gate_does_not_log_as_passed() {
    let repo = Repo::new("gate-killed", 0);
    repo.write("web/src/a.ts", "changed\n");
    repo.commit("the change");
    // Its child ends with 0, the status a killed bash would otherwise log.
    let (mut child, said) = gate(&repo, "sleep 1; exit 0");
    while !said.exists() {
        if let Some(status) = child.try_wait().unwrap() {
            let out = std::fs::read_to_string(repo.dir.join(".git/gate.out")).unwrap();
            panic!("the gate ended with {status} before its stub ran:\n{out}");
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    repo.cmd("kill")
        .args(["-TERM", &child.id().to_string()])
        .status()
        .unwrap();
    assert_eq!(child.wait().unwrap().code(), Some(143));
    let log = gate_log(&repo);
    assert!(log.contains("s exit=143 load="), "{log}");
}

/// The last line of what the gate said, run on stubs that run `then`.
fn last_line(repo: &Repo, then: &str, flags: &[&str]) -> String {
    let (mut child, _) = gate_with(repo, then, flags);
    child.wait().unwrap();
    let out = std::fs::read_to_string(repo.dir.join(".git/gate.out")).unwrap();
    out.lines().last().unwrap().to_string()
}

/// da_7zppy4gm: two changes green here were reverted by tests this gate had not run,
/// and their cans wrote «all passed». The fixture has 4 web test files and 2 crates.
#[test]
fn the_last_line_says_what_ran_and_what_did_not() {
    let repo = Repo::new("last-line", 0);
    repo.write("web/tests/b.test.mjs", "// edited\n");
    repo.commit("one web test file");
    assert_eq!(
        repo.can_plan().lines().last().unwrap(),
        "mq-check: would run 1 web test files, 0 Rust tests; NOT run here: 3 web test files, 2 crates, left to CI"
    );

    // The suite's own record, not the plan, is what counts: here two files, then red.
    let some = "[ -z \"$DATUM_TEST_RAN\" ] || { printf 'tests/a.test.mjs\\ntests/b.test.mjs\\n' >\"$DATUM_TEST_RAN\"; exit 7; }";
    assert_eq!(
        last_line(&repo, some, &["--full"]),
        "mq-check: FAILED (exit 7); ran 2 web test files (NOT passed), 0 Rust tests; NOT run here: 2 web test files, 2 crates, left to CI"
    );
}

/// da_zf647c6o: a change to what counts as a member ended in «21 Rust tests (passed)», as a small one does.
#[test]
fn a_change_too_broad_to_select_says_so_in_the_last_line() {
    let repo = Repo::new("last-line-broad", 0);
    repo.write("crates/a/src/lib.rs", "pub fn a() -> u8 {\n    2\n}\n");
    repo.commit("a narrow change");
    let last = || repo.can_plan().lines().last().unwrap().to_string();
    let narrow = "mq-check: would run 0 web test files, 1 Rust tests; NOT run here: 4 web test files, the other Rust tests of 2 crates, left to CI";
    assert_eq!(last(), narrow);

    repo.write("crates/a/Cargo.toml", "# changed\n");
    repo.commit("a manifest");
    let line = last();
    let broad = "left to CI; NOT a small change's selection: only the PR's own tests run here, for rust (crates/a/Cargo.toml: ";
    assert!(line.contains(broad), "{line}");
    assert!(line.ends_with("); CI runs the rest"), "{line}");
    assert!(!line.contains("web ("), "{line}");

    repo.write("Cargo.lock", "# changed\n");
    repo.write("web/static/x.txt", "changed\n");
    repo.commit("another manifest, and what the web suite reads");
    let line = last();
    assert!(line.contains("; and 1 more), web (Cargo.lock: "), "{line}");
}

/// da_miianu67: a command's change went green on 14 web files and was reverted for two others.
#[test]
fn a_changed_commands_last_line_names_the_web_run_that_reads_it() {
    let clause = "; a changed command is read by web tests the selection doesn't reach: `cd web && pnpm test` runs them all";
    let repo = Repo::new("last-line-cli", 0);
    repo.write("scripts/install-nextest.sh", "exit 0\n");
    repo.write("scripts/check-changed.sh", "exit 0\n");
    let base = repo.commit("stubs");
    repo.git(&["update-ref", "refs/remotes/origin/staging", &base]);
    repo.write("web/tests/b.test.mjs", "// edited\n");
    repo.write("crates/datum-cli/tests/t.rs", "// a test\n");
    repo.commit("a web test and a crate's own");
    let ran = |files: &str| format!("[ -z \"$DATUM_TEST_RAN\" ] || {files} >\"$DATUM_TEST_RAN\"");
    let some = ran("echo tests/b.test.mjs");
    let line = last_line(&repo, &some, &[]);
    assert!(line.contains("ran 1 web test files (passed)"), "{line}");
    assert!(line.ends_with("left to CI"), "{line}");

    repo.write("crates/datum-cli/src/lib.rs", "// changed\n");
    repo.commit("a command");
    let line = last_line(&repo, &some, &[]);
    assert!(
        line.starts_with("mq-check: ran 1 web test files (passed)"),
        "{line}"
    );
    assert!(line.ends_with(&format!("left to CI{clause}")), "{line}");

    for (then, flags) in [
        (&some, &["--full"][..]),
        (&ran("find tests -name '*.test.mjs'"), &[]),
    ] {
        let line = last_line(&repo, then, flags);
        assert!(line.ends_with("left to CI"), "{line}");
    }
}

#[test]
fn a_full_run_of_everything_leaves_the_e2e_full_cohort_alone() {
    let repo = Repo::new("last-line-full", 0);
    repo.write("scripts/check-changed.sh", "echo all >\"$MQ_CRATES\"\n");
    repo.commit("a stub battery");
    repo.write("crates/a/src/lib.rs", "// changed\n");
    repo.commit("the change");
    let every = "[ -z \"$DATUM_TEST_RAN\" ] || find tests -name '*.test.mjs' >\"$DATUM_TEST_RAN\"";
    assert_eq!(
        last_line(&repo, every, &["--full"]),
        "mq-check: ran 4 web test files (passed), 2 crates' Rust tests (passed); NOT run here: the e2e-full cohort, left to CI"
    );
    repo.write(
        "scripts/check-changed.sh",
        "echo 1 >\"$MQ_CRATES\"; exit 5\n",
    );
    assert_eq!(
        last_line(&repo, every, &["--full"]),
        "mq-check: FAILED (exit 5); ran 0 web test files, 1 crates' Rust tests (NOT passed); NOT run here: 4 web test files, 1 crates and the e2e-full cohort, left to CI"
    );
}

/// A selection's count is nextest's own, colored or not: a name no test has runs none.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn a_selections_last_line_counts_what_nextest_ran() {
    let summary = r"\033[32;1m     Summary\033[0m [   0.1s] \033[1m7\033[0m tests run: 7 passed, 90 skipped\n";
    let installs = format!(
        "v=9.9.9\nprintf '%s\\n' 'echo release: 9.9.9' \"printf '{summary}'\" >$CARGO_HOME/bin/cargo-nextest\nchmod +x $CARGO_HOME/bin/cargo-nextest\n"
    );
    let (_repo, out) = gate_without_nextest("last-line-nextest", &installs, &[]);
    assert_eq!(
        out.lines().last().unwrap(),
        "mq-check: ran 0 web test files, 7 Rust tests (passed); NOT run here: 4 web test files, the other Rust tests of 2 crates, left to CI",
        "{out}"
    );
}

#[test]
fn a_dry_run_logs_nothing() {
    let repo = Repo::new("gate-none", 0);
    repo.write("web/src/a.ts", "changed\n");
    repo.commit("the change");
    repo.can_plan();
    assert_eq!(gate_log(&repo), "");
}

/// The gate over a Rust change, by a cargo that finds nextest only in its home's
/// bin, where the stub installer puts it unless it fails: what the gate said.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn gate_without_nextest(case: &str, installer: &str, flags: &[&str]) -> (Repo, String) {
    let repo = Repo::new(case, 0);
    repo.write("scripts/install-nextest.sh", installer);
    repo.write("scripts/check-changed.sh", "echo \"check-changed $*\"\n");
    let base = repo.commit("stubs");
    repo.git(&["update-ref", "refs/remotes/origin/staging", &base]);
    repo.write("crates/a/src/lib.rs", "pub fn a() -> u8 {\n    2\n}\n");
    repo.commit("the change");
    let home = repo.dir.join(".git/cargo-home");
    let then = format!(
        "[ \"$7\" != select ] || {{ mkdir -p \"${{10}}\"; echo reaches_a >\"${{10}}/workspace.tests\"; }}\n[ \"$1\" != nextest ] || exec {}/bin/cargo-nextest",
        home.display()
    );
    let (mut child, _) = gate_home(&repo, &then, flags, None, &home);
    let ok = child.wait().unwrap().success();
    let out = std::fs::read_to_string(repo.dir.join(".git/gate.out")).unwrap();
    assert!(ok, "{out}");
    (repo, out)
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const INSTALLS: &str = "v=9.9.9\necho 'echo release: 9.9.9' >$CARGO_HOME/bin/cargo-nextest\nchmod +x $CARGO_HOME/bin/cargo-nextest\n! flock -n $CARGO_HOME/.ci-install.lock true && echo installed under the lock\n";

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn a_missing_nextest_is_installed_and_the_selection_goes_on() {
    let (_repo, out) = gate_without_nextest("nextest-installs", INSTALLS, &[]);
    assert!(out.contains("installed under the lock"), "{out}");
    assert!(out.contains("--no-tests"), "{out}");
    assert!(!out.contains("whole crates"), "{out}");
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn a_nextest_that_cannot_be_installed_leaves_the_whole_crates_and_says_so() {
    let (_repo, out) = gate_without_nextest("nextest-fails", "v=9.9.9\nexit 6\n", &[]);
    assert!(
        out.contains("could not install cargo-nextest 9.9.9"),
        "{out}"
    );
    assert!(out.contains("whole crates run"), "{out}");
    assert!(!out.contains("--no-tests"), "{out}");
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn a_dry_run_installs_no_nextest_and_still_plans_the_selection() {
    let (repo, out) = gate_without_nextest("nextest-dry", INSTALLS, &["--dry-run"]);
    assert!(out.contains("would install cargo-nextest 9.9.9"), "{out}");
    assert!(!out.contains("whole crates"), "{out}");
    assert!(!repo.dir.join(".git/cargo-home").exists(), "{out}");
}

/// A process holding `file`'s flock until it is dropped.
struct Hold(std::process::Child);

impl Drop for Hold {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn hold(repo: &Repo, file: &Path) -> Hold {
    use std::io::BufRead;
    let mut child = repo
        .cmd("bash")
        .arg("-c")
        .arg("exec 9>>\"$0\"; flock 9; echo held; exec sleep 600")
        .arg(file)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let mut line = String::new();
    std::io::BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert_eq!(line, "held\n");
    Hold(child)
}

#[test]
fn a_full_web_run_waits_for_one_of_two_slots_and_says_so() {
    let repo = Repo::new("slots", 0);
    repo.write("web/src/a.ts", "changed\n");
    repo.commit("the change");
    let slot = |n| repo.dir.join(format!(".git/datum-web-suite.slot{n}"));
    let (one, two) = (hold(&repo, &slot(1)), hold(&repo, &slot(2)));
    // The suite, a child of the gate, finds slot 2 held: by the gate, for good.
    let then = format!(
        "if flock -n {} true; then echo slot=free; else echo slot=held; fi >>{}",
        slot(2).display(),
        repo.dir.join(".git/said").display()
    );
    let (mut child, said) = gate_with(&repo, &then, &["--full"]);
    let out = || std::fs::read_to_string(repo.dir.join(".git/gate.out")).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while !out().contains("waiting for one, since") {
        assert!(child.try_wait().unwrap().is_none(), "{}", out());
        assert!(std::time::Instant::now() < deadline, "no wait:\n{}", out());
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    std::thread::sleep(std::time::Duration::from_secs(3));
    assert!(!said.exists(), "it ran with both slots taken:\n{}", out());
    // It names who holds each slot, so a leaked holder can be found (da-8vead).
    for (n, held) in [(1, &one), (2, &two)] {
        let named = format!("  slot {n}: pid {} since ", held.0.id());
        assert!(out().contains(&named), "no {named:?}:\n{}", out());
    }
    drop(two);
    let ok = child.wait().unwrap().success();
    let out = out();
    assert!(ok, "{out}");
    assert!(
        out.contains("took web suite slot 2 of 2 after waiting "),
        "{out}"
    );
    let said = std::fs::read_to_string(said).unwrap();
    assert!(
        said.contains("slot=held") && !said.contains("slot=free"),
        "{said}"
    );
}

/// The node the web half runs: on PATH, else nvm's newest, as the gate's own
/// fallback finds it.
fn real_node() -> PathBuf {
    let on_path = std::env::var_os("PATH")
        .iter()
        .flat_map(std::env::split_paths)
        .map(|d| d.join("node"))
        .find(|n| n.is_file());
    let nvm = || {
        let home = PathBuf::from(std::env::var_os("HOME")?);
        let mut bins: Vec<_> = std::fs::read_dir(home.join(".nvm/versions/node"))
            .ok()?
            .flatten()
            .map(|e| e.path().join("bin/node"))
            .filter(|n| n.is_file())
            .collect();
        bins.sort();
        bins.pop()
    };
    on_path
        .or_else(nvm)
        .expect("no node on PATH or under ~/.nvm")
}

/// The rules over every test file (READS_TESTS, wait-caps and its kind) are
/// never the PR's own file, so the whole-suite answer ran none of them: #2236
/// and #2239 reached review with a cap only CI caught (da-riuti).
#[test]
fn a_test_file_changed_runs_the_rules_over_every_test_file_whatever_the_selection() {
    let repo = Repo::new("rules-plan", 0);
    repo.write("web/static/x.txt", "changed\n");
    repo.commit("a whole-suite change");
    let plan = repo.can_plan();
    assert!(
        !plan.contains("rules over every test or source file"),
        "{plan}"
    );
    repo.write("web/tests/support/x.mjs", "// a support module\n");
    repo.commit("and a support module");
    let plan = repo.can_plan();
    assert!(plan.contains("CI runs the rest"), "{plan}");
    assert!(
        plan.contains(
            "run first, with no build: tests/testmap-pure.test.mjs tests/wait-caps.test.mjs\n"
        ),
        "{plan}"
    );
}

/// initorder reads every component, and was red in CI alone (da_r2vvn0r1).
#[test]
fn a_source_file_changed_runs_the_rules_that_read_it_whatever_the_selection() {
    let repo = Repo::new("rules-src", 0);
    repo.write("web/static/x.txt", "changed\n");
    repo.write("web/src/a.svelte", "<p>changed</p>\n");
    repo.commit("a whole-suite change and a component");
    let plan = repo.can_plan();
    assert!(plan.contains("CI runs the rest"), "{plan}");
    assert!(
        plan.contains("run first, with no build: tests/act-guard.test.mjs tests/initorder.test.mjs tests/pointer-lift.test.mjs tests/testmap-pure.test.mjs\n"),
        "{plan}"
    );
}

#[test]
fn a_bare_cap_fails_the_gate_on_the_whole_suite_answer_naming_its_line() {
    let repo = Repo::new("rules-run", 0);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../web/tests");
    let copy = repo
        .cmd("cp")
        .arg("-r")
        .arg(&root)
        .arg(repo.dir.join("web"))
        .status()
        .unwrap();
    assert!(copy.success());
    // testmap-pure reads the build and node_modules, which the fixture has not.
    repo.write(
        "web/tests/testmap-pure.test.mjs",
        "import test from 'node:test';\ntest('held elsewhere', () => {});\n",
    );
    let base = repo.commit("the suite");
    repo.git(&["update-ref", "refs/remotes/origin/staging", &base]);
    repo.write("web/static/x.txt", "changed\n");
    let node = real_node();
    let out = || std::fs::read_to_string(repo.dir.join(".git/gate.out")).unwrap();

    // The control: an uncapped test passes the rules, and the gate.
    repo.write("web/tests/capped.test.mjs", "// a test\n");
    repo.commit("a whole-suite change and a test");
    let (mut child, _) = gate_on(&repo, "exit 0", &[], Some(&node));
    assert!(child.wait().unwrap().success(), "{}", out());
    assert!(
        out().contains("web/static/x.txt: the web suite reads it"),
        "{}",
        out()
    );
    assert!(
        out().contains("the rules over every test or source file passed in "),
        "{}",
        out()
    );

    repo.write(
        "web/tests/capped.test.mjs",
        "// a test\nawait page.waitForSelector('.x', { timeout: 2000 });\n",
    );
    repo.commit("a bare cap");
    let (mut child, _) = gate_on(&repo, "exit 0", &[], Some(&node));
    assert!(!child.wait().unwrap().success(), "{}", out());
    assert!(out().contains("capped.test.mjs:2: "), "{}", out());
    assert!(
        !out().contains("rules over every test or source file passed"),
        "{}",
        out()
    );
}

/// An added line holding a character the cannery hard-pauses for is refused,
/// naming it and its escape; what the cannery passes passes (da-quxws).
#[test]
fn an_added_invisible_character_is_refused_with_its_escape() {
    let repo = Repo::new("invisible", 0);
    repo.write("web/src/a.ts", "const re = /a\u{200b}b/;\n");
    repo.commit("a literal zero-width space");
    let (ok, text) = repo.plan("daydumb/cans/x", &[]);
    assert!(!ok, "{text}");
    assert!(
        text.contains("web/src/a.ts:1 adds U+200B ZERO WIDTH SPACE")
            && text.contains(&format!("spell it {}u200b", '\\')),
        "{text}"
    );
}

#[test]
fn what_the_cannery_passes_passes_and_a_control_in_testdata_warns() {
    let repo = Repo::new("visible", 0);
    repo.write("notes/a.txt", "a\tb\r\nc\n");
    repo.write("notes/b.md", "\u{2764}\u{fe0f} one VS16 after an emoji\n");
    repo.write(
        "crates/datum-commands/tests/goldens/terminal/a.ansi",
        "\x1b[1;38;5;196mred\x1b[0m\n",
    );
    repo.write(
        "crates/datum-parity/goldens/json/a.txt",
        "an \x1b in a golden\n",
    );
    repo.commit("what passes");
    let (ok, text) = repo.plan("daydumb/cans/x", &[]);
    assert!(ok, "{text}");
    assert!(!text.contains("adds U+"), "{text}");
    assert!(
        text.contains("warning: crates/datum-parity/goldens/json/a.txt:1 holds U+001B"),
        "{text}"
    );
    assert!(!text.contains("a.ansi:1"), "{text}");
}

/// A plain colour SGR passes where the deployed cannery's `sgr_place` passes it:
/// a mode-100644 file ending in one of its `SGR_EXTS` under one of its
/// `SGR_DIRS`. Elsewhere in test data it is warned of, as a conceal SGR is
/// anywhere, and outside test data refused (da-dhgji).
#[test]
fn a_plain_sgr_passes_wherever_the_cannerys_sgr_place_does() {
    let repo = Repo::new("sgr", 0);
    repo.write("x/fixtures/a.out", "\x1b[31mred\x1b[0m\n");
    repo.write("x/golden/b.snap", "\x1b[1;38;2;1;2;3mrgb\x1b[0m\n");
    repo.write("x/fixtures/a.rs", "// \x1b[31mred\n");
    repo.write("x/testdata/c.txt", "\x1b[8mhidden\x1b[0m\n");
    repo.write("x/src/d.txt", "\x1b[31mred\n");
    repo.commit("colour in test data and out of it");
    let (ok, text) = repo.plan("daydumb/cans/x", &[]);
    assert!(!ok, "{text}");
    assert!(
        !text.contains("a.out") && !text.contains("b.snap"),
        "{text}"
    );
    for warned in ["x/fixtures/a.rs:1", "x/testdata/c.txt:1"] {
        assert!(
            text.contains(&format!("warning: {warned} holds U+001B")),
            "{text}"
        );
    }
    assert!(text.contains("x/src/d.txt:1 adds U+001B"), "{text}");
}

#[test]
fn a_removed_invisible_character_is_not_read() {
    let repo = Repo::new("removed", 0);
    repo.write("notes/a.txt", "a\u{200b}b\n");
    let base = repo.commit("on staging already");
    repo.git(&["update-ref", "refs/remotes/origin/staging", &base]);
    repo.write("notes/a.txt", "ab\n");
    repo.commit("taken out");
    let (ok, text) = repo.plan("daydumb/cans/x", &[]);
    assert!(ok && !text.contains("U+200B"), "{text}");
}

/// A literal space of category Zs other than U+0020 is refused, naming its
/// escape; in a testdata path it only warns; U+0020 is untouched (da-x1yzj).
#[test]
fn an_added_non_ascii_space_is_refused_and_only_warned_of_in_testdata() {
    let repo = Repo::new("nbsp", 0);
    repo.write("web/src/a.ts", "const glyph = '\u{a0}';\n");
    repo.write("notes/b.md", "two plain  spaces\n");
    repo.write("crates/x/testdata/c.txt", "a\u{2009}thin space\n");
    repo.commit("a literal no-break space");
    let (ok, text) = repo.plan("daydumb/cans/x", &[]);
    assert!(!ok, "{text}");
    assert!(
        text.contains("web/src/a.ts:1 adds U+00A0 NO-BREAK SPACE")
            && text.contains(&format!("spell it {}u00a0", '\\'))
            && text.contains("&nbsp; in Markdown"),
        "{text}"
    );
    assert!(
        text.contains("warning: crates/x/testdata/c.txt:1 holds U+2009 THIN SPACE"),
        "{text}"
    );
    assert!(!text.contains("b.md"), "{text}");
}
