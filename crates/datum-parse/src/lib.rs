#![doc = include_str!("../README.md")]

//! datum-parse — pure-Rust parsing primitives for the datum CLI.
//!
//! This crate owns:
//! * Time parsing ([`time`]) — date/time/duration string parsers,
//!   uncertainty, `DatumTime`, `UncertaintyUnit`.
//! * Argv parsing primitives ([`input`]) — port of datum's
//!   `src/input/*.ts` (flexiblePositional, consolidateKeys, dataArgs, …).
//! * The bespoke CLI parser ([`parse`]) and its intent IR ([`cli`]):
//!   owns argv parsing for the `datum` binary.
//! * Alias expansion ([`alias`]) — pre-pass that resolves DB-backed and
//!   spec-generated aliases before the parser runs. Callers plug in a
//!   [`alias::Resolver`] implementation.
//! * Hand-authored help rendering ([`help`]).
//! * Public error type ([`error`]) — `ParseError` and the shared
//!   `Result` alias for callers that want to match on the variants.
//! * What a field name may be ([`field_name`]) — the rule `setup`
//!   enforces so no field is declared that nothing can log to.
//! * The pure entry-shape rules the storage layer applies but does not
//!   own: the duration type ([`dur`]), the verb truth table ([`verb`]),
//!   and entry identity ([`entry_id`] — hid, slug, content hash).
//!   `datum-core` re-exports all three (da-7scm).
//!
//! ## WASM-safety
//!
//! The crate builds for `wasm32-unknown-unknown` when default features
//! are disabled:
//!
//! ```bash
//! cargo build --target wasm32-unknown-unknown -p datum-parse --no-default-features
//! ```
//!
//! The `native` feature (default-on) enables `DatumTime::now()` via
//! `iana-time-zone` for local-timezone detection. Callers targeting
//! WASM must supply a timezone explicitly.

// Turning `native` off on a host target compiles cleanly and yields a binary
// with dead zone detection — every local time silently resolved to UTC, and
// nothing anywhere said so. `--no-default-features` is for wasm; on any other
// target it is a mistake, so make it one (da-2pgd).
#[cfg(all(not(feature = "native"), not(target_arch = "wasm32")))]
compile_error!(
    "datum-parse: the `native` feature is required off wasm — without it local \
     timezone detection is compiled out and every host time resolves to UTC. \
     Disable default features only together with \
     `--target wasm32-unknown-unknown`."
);

pub mod alias;
pub mod cli;
pub mod combine;
pub mod dur;
pub mod entry_id;
pub mod error;
pub mod field_name;
pub mod field_template;
pub mod help;
pub mod input;
pub mod near;
pub mod parse;
pub mod shape;
pub mod spec_keys;
pub mod time;
pub mod verb;

pub use alias::expand::shell_split;
pub use cli::{Cli, Command};
pub use dur::{Dur, DurSpan};
pub use error::{ParseError, Readings, Result};
pub use input::{consolidate_keys, flexible_positional, FlexibleTarget};
pub use parse::{parse_argv, parse_argv_showing, parse_argv_string};
pub use time::{DateArg, DatumTime, TimeArg, TimeBuilder, Uncertainty, UncertaintyUnit};
pub use verb::{derive_verb, Verb};

/// This build's version, `<major>.<minor>.<height>-beta (<sha7>)`, which the `datum`
/// binary sets as it starts: what `--version` prints, what a man page's
/// header names (da-wg2dx), and what a copy says it runs to its sync peers
/// (da-3zqyv). Cargo's version where nothing set it.
pub static BUILD: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();

pub fn build() -> &'static str {
    BUILD.get().copied().unwrap_or(env!("CARGO_PKG_VERSION"))
}
