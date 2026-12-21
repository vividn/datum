//! scripts/ci-cache.sh (da_3ix3uldz): a job unpacks the shared cache's pnpm
//! store only when every member is a file or a directory under the store's
//! top. The bucket is a fake `curl` that answers with one tarball.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `src/v11` filled by `fill`, packed as the writer packs a store, and the
/// script's stdout from unpacking it into `store/v11`.
fn unpack(case: &str, fill: impl FnOnce(&Path)) -> (Dir, String) {
    let dir = Dir(std::env::temp_dir().join(format!("ci-cache-{}-{case}", std::process::id())));
    let _ = std::fs::remove_dir_all(&dir.0);
    let top = dir.0.join("src/v11");
    std::fs::create_dir_all(&top).unwrap();
    std::fs::create_dir_all(dir.0.join("bin")).unwrap();
    fill(&top);
    let tarball = dir.0.join("store.tgz");
    let ok = Command::new("tar")
        .args(["--sort=name", "-czf"])
        .arg(&tarball)
        .arg("-C")
        .arg(dir.0.join("src"))
        .arg("v11")
        .status()
        .unwrap();
    assert!(ok.success());
    let curl = dir.0.join("bin/curl");
    std::fs::write(
        &curl,
        "#!/usr/bin/env bash\nwhile [ $# -gt 0 ]; do [ \"$1\" = -o ] && exec cp \"$FIXTURE\" \"$2\"; shift; done; exit 22\n",
    )
    .unwrap();
    std::fs::set_permissions(&curl, std::fs::Permissions::from_mode(0o755)).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let out = Command::new("bash")
        .arg(root.join("scripts/ci-cache.sh"))
        .arg("pnpm-store")
        .arg(dir.0.join("store/v11"))
        .current_dir(&root)
        .env(
            "PATH",
            format!(
                "{}:{}",
                dir.0.join("bin").display(),
                std::env::var("PATH").unwrap()
            ),
        )
        .env("FIXTURE", &tarball)
        .env("CI_CACHE_ENDPOINT", "https://bucket.invalid")
        .env("CI_CACHE_BUCKET", "b")
        .env_remove("CI_CACHE_KEY_ID")
        .output()
        .unwrap();
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success(), "{said}");
    (dir, said)
}

#[test]
fn a_store_of_files_unpacks() {
    let (dir, said) = unpack("good", |top| {
        std::fs::create_dir_all(top.join("files")).unwrap();
        std::fs::write(top.join("files/a"), "a").unwrap();
    });
    assert!(dir.0.join("store/v11/files/a").is_file(), "{said}");
}

/// The pnpm path runs under the script's pipefail: a check that stops reading
/// at the first bad member (`grep -q`) kills `tar` with SIGPIPE once more than
/// a pipe buffer of listing follows it, and the refusal never ran.
#[test]
fn a_symlink_before_a_long_listing_is_refused() {
    let (dir, said) = unpack("link", |top| {
        std::os::unix::fs::symlink("/etc", top.join("aaa-link")).unwrap();
        std::fs::create_dir_all(top.join("files")).unwrap();
        for i in 0..3000 {
            std::fs::write(
                top.join(format!("files/f{i:04}-a-name-long-enough-to-fill-the-pipe")),
                "",
            )
            .unwrap();
        }
    });
    assert!(said.contains("refused"), "{said}");
    assert!(!dir.0.join("store").exists(), "{said}");
}
