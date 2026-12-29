//! Shared CLI-level test harness.
//!
//! [`run_cli`] bypasses the process boundary but still routes args through the
//! full arg-parse → command-dispatch path, so behaviors like alias expansion,
//! trailing verbs, and stacked-flag expansion are exercised end-to-end.

// Only the `main` binary uses it; other binaries include `common` too.
#[allow(dead_code)]
pub mod pkarr;

use datum_cli::cmd::dispatch_argv;
use datum_core::db::Db;

/// Dispatch `args` as if the user typed `datum <args...>`.
///
/// The `db` is used both for the CLI pre-pass (alias resolution) and as the
/// target for command dispatch — matching the binary's behavior, minus
/// `config::resolve_db` and process boundaries.
pub fn run_cli(args: &[&str], db: &Db) -> anyhow::Result<()> {
    let argv: Vec<String> = std::iter::once("datum".to_string())
        .chain(args.iter().map(|s| s.to_string()))
        .collect();
    dispatch_argv(argv, db)
}

/// `datum` as a child process, kept off the runner's own files: HOME is a
/// scratch dir of this test's own (by its thread, so a test's spawns share
/// one identity), and DATUM_DB, DATUM_HOME, DATUM_CONFIG_HOME and the XDG
/// dirs are unset, so they derive from it, or from a HOME the test sets. No
/// one listens at its DATUM_SYNC_PKARR, so none reads or writes the real
/// relays (da_pvx4o1wo): a test that needs one names its [`pkarr::Relay`]. A
/// test's own `.env()` after this wins. Every spawn of the binary goes
/// through here; `main.rs`'s `every_spawn_has_a_scratch_home` refuses a
/// bare one (da_3gbkx9tn).
#[allow(dead_code)]
pub fn datum() -> std::process::Command {
    let thread = std::thread::current();
    let name = thread
        .name()
        .map_or(format!("{:?}", thread.id()), |n| n.replace("::", "."));
    let home = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("home-{}", std::process::id()))
        .join(name);
    let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_datum"));
    std::fs::create_dir_all(&home).unwrap();
    c.env("HOME", home)
        .env("DATUM_SYNC_PKARR", "http://127.0.0.1:9/pkarr");
    for key in [
        "DATUM_DB",
        "DATUM_HOME",
        "DATUM_CONFIG_HOME",
        "XDG_CONFIG_HOME",
        "XDG_DATA_HOME",
    ] {
        c.env_remove(key);
    }
    c
}
