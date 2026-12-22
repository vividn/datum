//! scripts/base-test.sh (da_qtffywgm) on a fixture repo whose vite and wasm
//! module are stubs and whose runner is `node --test`: a test the head breaks
//! fails in the head's column alone, one red on staging too in both, and a base
//! with another lockfile is refused. No worktree outlives a run.

use std::path::{Path, PathBuf};
use std::process::Command;

struct Repo(PathBuf);

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Repo {
    /// Staging and the head at one commit, where `web/value` is 1, as its test wants.
    fn new(case: &str) -> Repo {
        let dir = std::env::temp_dir().join(format!("base-test-rs-{}-{case}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let repo = Repo(dir);
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/base-test.sh");
        repo.write(
            "scripts/base-test.sh",
            &std::fs::read_to_string(script).unwrap(),
        );
        repo.write(".gitignore", "node_modules/\nwasm/\n/tmp/\n");
        repo.write("web/pnpm-lock.yaml", "lock\n");
        repo.write("web/node_modules/.pnpm/lock.yaml", "lock\n");
        repo.write("web/node_modules/vite/bin/vite.js", "");
        repo.write("web/src/lib/wasm/SOURCE", "");
        repo.write(
            "web/scripts/ensure-wasm.mjs",
            "console.log('ensure-wasm: kept');\n",
        );
        repo.write(
            "web/scripts/test.mjs",
            "import { readFileSync } from 'node:fs';\n\
             import { spawnSync } from 'node:child_process';\n\
             const f = readFileSync(process.env.DATUM_TEST_ONLY, 'utf8').trim();\n\
             const r = spawnSync(process.execPath, ['--test', '--test-reporter=tap', f], { stdio: 'inherit' });\n\
             console.log('test: 1 files, slowest first');\n\
             process.exit(r.status);\n",
        );
        repo.write(
            "web/tests/v.test.mjs",
            "import test from 'node:test';\n\
             import assert from 'node:assert/strict';\n\
             import { readFileSync } from 'node:fs';\n\
             test('the value is one', () => {\n\
             \tassert.equal(readFileSync('value', 'utf8'), '1');\n\
             });\n",
        );
        repo.write("web/value", "1");
        repo.git(&["init", "-q"]);
        repo.commit();
        repo.staging_here();
        repo
    }

    fn write(&self, path: &str, text: &str) {
        let to = self.0.join(path);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::write(to, text).unwrap();
    }

    fn cmd(&self, program: &str) -> Command {
        let mut cmd = Command::new(program);
        cmd.current_dir(&self.0)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1");
        cmd
    }

    fn git(&self, args: &[&str]) -> String {
        let out = self
            .cmd("git")
            .args(["-c", "user.name=a", "-c", "user.email=a@example.com"])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
        String::from_utf8(out.stdout).unwrap()
    }

    fn commit(&self) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", "c"]);
    }

    fn staging_here(&self) {
        self.git(&["update-ref", "refs/remotes/origin/staging", "HEAD"]);
    }

    /// The script's exit and what it said, two runs a side.
    fn run(&self) -> (Option<i32>, String) {
        std::fs::create_dir_all(self.0.join("tmp")).unwrap();
        let out = self
            .cmd("bash")
            .args(["scripts/base-test.sh", "web/tests/v.test.mjs", "x2"])
            .env("TMPDIR", self.0.join("tmp"))
            .env_remove("NODE_OPTIONS")
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
        assert_eq!(
            self.git(&["worktree", "list"]).lines().count(),
            1,
            "a worktree is left: {said}"
        );
        (out.status.code(), said.into_owned())
    }
}

/// The table's last row, its columns one space apart.
fn failed(said: &str) -> String {
    let row = said.lines().find(|l| l.starts_with("failed "));
    let row = row.unwrap_or_else(|| panic!("no table: {said}"));
    row.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn a_test_the_head_breaks_fails_in_the_heads_column_alone() {
    let repo = Repo::new("head");
    repo.write("web/value", "2");
    repo.commit();
    let (code, said) = repo.run();
    assert_eq!(code, Some(0), "{said}");
    assert_eq!(failed(&said), "failed 0 of 2 2 of 2", "{said}");
    let shown = "    the value is one\n      web/tests/v.test.mjs:5\n";
    assert_eq!(said.matches(shown).count(), 2, "{said}");
    assert_eq!(said.matches("'2' !== '1'").count(), 2, "{said}");
    assert!(said.contains("load average"), "{said}");
}

#[test]
fn a_test_red_on_staging_too_fails_in_both() {
    let repo = Repo::new("both");
    repo.write("web/value", "2");
    repo.commit();
    repo.staging_here();
    repo.write("web/other", "mine");
    repo.commit();
    let (_, said) = repo.run();
    assert_eq!(failed(&said), "failed 2 of 2 2 of 2", "{said}");
}

#[test]
fn a_base_with_another_lockfile_is_refused() {
    let repo = Repo::new("lock");
    repo.write("web/pnpm-lock.yaml", "newer\n");
    repo.write("web/node_modules/.pnpm/lock.yaml", "newer\n");
    repo.commit();
    let (code, said) = repo.run();
    assert_eq!(code, Some(2), "{said}");
    assert!(
        said.contains("can't: the base's") && said.contains("pnpm-lock.yaml"),
        "{said}"
    );
    let left = std::fs::read_dir(repo.0.join("tmp")).unwrap().count();
    assert_eq!(left, 0, "a refused run leaves its directory");
}
