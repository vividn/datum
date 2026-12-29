//! scripts/fail-before.sh's web half (da_s8nla3ax) on a fixture repo whose `pnpm
//! test` only prints the runner's closing tables: each file is named with its own
//! outcome, so one the parent's run skipped never reads as one that failed.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

#[test]
fn each_web_file_is_named_with_its_outcome_on_the_parent() {
    let dir = std::env::temp_dir().join(format!("fail-before-web-rs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let write = |path: &str, text: &str| {
        let to = dir.join(path);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::write(to, text).unwrap();
    };
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .current_dir(&dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {out:?}");
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    };
    write(".gitignore", "/bin/\n/tmp/\n");
    write(
        "bin/pnpm",
        "#!/bin/sh\n\
         [ \"$1\" = test ] || exit 0\n\
         echo 'test: 3 files, slowest first (…):'\n\
         echo '    12.3 s ✗ tests/fails.test.mjs'\n\
         echo '     2.0 s ↻ tests/retried.test.mjs'\n\
         echo '     1.0 s   tests/passes.test.mjs'\n\
         echo 'test: 1 s of 15 s of file walls outside top-level tests (…), the largest first:'\n\
         echo '     0.3 s outside tests/fails.test.mjs'\n\
         echo '     0.2 s outside tests/retried.test.mjs'\n\
         echo '     0.1 s outside tests/passes.test.mjs'\n\
         exit 1\n",
    );
    std::fs::set_permissions(dir.join("bin/pnpm"), std::fs::Permissions::from_mode(0o755)).unwrap();
    write("web/tests/passes.test.mjs", "old\n");
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    git(&["commit", "-qm", "parent"]);
    let parent = git(&["rev-parse", "HEAD"]);
    for f in ["debug-skipped", "fails", "passes", "retried"] {
        write(&format!("web/tests/{f}.test.mjs"), "new\n");
    }
    git(&["add", "-A"]);
    git(&["commit", "-qm", "head"]);
    write("tmp/output", "");

    let path = format!(
        "{}:{}",
        dir.join("bin").display(),
        std::env::var("PATH").unwrap()
    );
    let run = Command::new("bash")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/fail-before.sh"))
        .arg("web")
        .current_dir(&dir)
        .env("PATH", path)
        .env("BASE_SHA", parent)
        .env("RUNNER_TEMP", dir.join("tmp"))
        .env("GITHUB_OUTPUT", dir.join("tmp/output"))
        .output()
        .unwrap();
    let says = std::fs::read_to_string(dir.join("tmp/output")).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(run.status.success(), "{run:?}");
    assert_eq!(
        says,
        "says<<FAIL_BEFORE_EOF\n\
         of the 4 it adds or changes, 2 pass on the parent:\n\
         - `web/tests/debug-skipped.test.mjs` (added): not run, or never completed\n\
         - `web/tests/fails.test.mjs` (added): fails\n\
         - `web/tests/passes.test.mjs` (changed): passes\n\
         - `web/tests/retried.test.mjs` (added): passes, only on its retry\n\
         FAIL_BEFORE_EOF\n",
        "{run:?}"
    );
}
