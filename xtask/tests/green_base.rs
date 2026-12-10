//! scripts/green-base.sh (da_c7q5vn7r): a PR's ci/base is judged on its base
//! branch's newest commit a green ci.yml push or dispatch run tested, not on a
//! red tip. The forge's API is a fake `curl` answering from a file per sha.

use std::path::{Path, PathBuf};
use std::process::Command;

struct Repo(PathBuf);

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Repo {
    /// Three commits on `staging`, oldest first; returns their shas.
    fn new(case: &str) -> (Repo, Vec<String>) {
        let dir = std::env::temp_dir().join(format!("green-base-{}-{case}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        std::fs::create_dir_all(dir.join("runs")).unwrap();
        std::fs::create_dir_all(dir.join("git")).unwrap();
        let repo = Repo(dir);
        // The fake API: the last argument is the URL; `runs/<sha>` holds the
        // sha's runs, a line each, and `runs/FAIL` fails every call.
        let curl = repo.0.join("bin/curl");
        std::fs::write(
            &curl,
            "#!/usr/bin/env bash\ncat >/dev/null\nurl=${@: -1}\nsha=${url#*head_sha=}; sha=${sha%%&*}\n\
             d=$(dirname \"$0\")/../runs\n[ -e \"$d/FAIL\" ] && { echo 'curl: (22) 502' >&2; exit 22; }\n\
             echo \"{\\\"workflow_runs\\\":[$(paste -sd, \"$d/$sha\" 2>/dev/null)]}\"\n",
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&curl, std::fs::Permissions::from_mode(0o755)).unwrap();
        repo.git(&["init", "-q", "-b", "staging"]);
        let shas = ["green", "red", "running"]
            .iter()
            .map(|m| {
                repo.git(&[
                    "-c",
                    "user.name=ci",
                    "-c",
                    "user.email=ci@localhost",
                    "-c",
                    "commit.gpgsign=false",
                    "commit",
                    "-q",
                    "--allow-empty",
                    "-m",
                    m,
                ]);
                repo.out("git", &["rev-parse", "HEAD"]).1.trim().to_string()
            })
            .collect();
        (repo, shas)
    }

    fn cmd(&self, program: &str) -> Command {
        let mut cmd = Command::new(program);
        cmd.current_dir(self.0.join("git"))
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1");
        cmd
    }

    fn git(&self, args: &[&str]) {
        let (ok, _, err) = self.out("git", args);
        assert!(ok, "git {args:?}: {err}");
    }

    fn out(&self, program: &str, args: &[&str]) -> (bool, String, String) {
        let out = self.cmd(program).args(args).output().unwrap();
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    /// A run of `workflow` on `sha`, as the forge lists it.
    fn run(&self, sha: &str, workflow: &str, trigger: &str, status: &str) {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.0.join(format!("runs/{sha}")))
            .unwrap();
        writeln!(
            file,
            r#"{{"workflow_id":"{workflow}","trigger_event":"{trigger}","status":"{status}","commit_sha":"{sha}"}}"#
        )
        .unwrap();
    }

    /// The base the script picks for `staging`, and its stderr.
    fn pick(&self) -> (String, String) {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/green-base.sh");
        let path = format!(
            "{}:{}",
            self.0.join("bin").display(),
            std::env::var("PATH").unwrap()
        );
        let out = self
            .cmd("bash")
            .arg(script)
            .arg("staging")
            .env("PATH", path)
            .env("TOKEN", "t")
            .env("SERVER", "https://forge.invalid/")
            .env("REPO", "o/r")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        (
            String::from_utf8_lossy(&out.stdout).trim().to_string(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }
}

#[test]
fn a_red_tip_is_judged_on_the_newest_green_commit() {
    let (repo, shas) = Repo::new("red");
    repo.run(&shas[0], "ci.yml", "push", "success");
    repo.run(&shas[1], "ci.yml", "push", "failure");
    // Another workflow's green run, and a PR run, of a merged tree, make no
    // commit green.
    repo.run(&shas[1], "parity.yml", "push", "success");
    repo.run(&shas[1], "ci.yml", "pull_request", "success");
    repo.run(&shas[2], "ci.yml", "push", "running");
    let (base, said) = repo.pick();
    assert_eq!(base, shas[0], "{said}");
    assert!(said.contains("is not green"), "{said}");
}

#[test]
fn a_green_tip_is_its_own_base() {
    let (repo, shas) = Repo::new("tip");
    repo.run(&shas[0], "ci.yml", "push", "success");
    repo.run(&shas[2], "ci.yml", "workflow_dispatch", "failure");
    repo.run(&shas[2], "ci.yml", "workflow_dispatch", "success");
    assert_eq!(repo.pick().0, shas[2]);
}

#[test]
fn no_green_commit_or_no_api_judges_on_the_tip() {
    let (repo, shas) = Repo::new("none");
    let (base, said) = repo.pick();
    assert_eq!(base, shas[2]);
    assert!(said.contains("none of staging's last 50"), "{said}");
    repo.run(&shas[0], "ci.yml", "push", "success");
    std::fs::write(repo.0.join(format!("runs/{}", shas[2])), "<html>\n").unwrap();
    let (base, said) = repo.pick();
    assert_eq!(base, shas[2]);
    assert!(said.contains("did not answer a run list"), "{said}");
    std::fs::write(repo.0.join("runs/FAIL"), "").unwrap();
    let (base, said) = repo.pick();
    assert_eq!(base, shas[2]);
    assert!(said.contains("could not read"), "{said}");
}
