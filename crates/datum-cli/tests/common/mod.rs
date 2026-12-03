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
