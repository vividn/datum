//! One module per `datum` command.
//!
//! Each subcommand exposes a typed entry point (`<cmd>(args, db)`) that
//! delegates to a heavyweight handler in `crate::cmd`. These files are the
//! thin, permanent public surface.

pub mod add;
pub mod alias;
mod alias_fields;
pub mod allday;
#[cfg(feature = "net")]
pub mod backup_daemon;
pub mod backup_restore;
pub mod backup_rotation;
pub mod backup_store;
pub mod check;
pub mod complete;
pub mod completions;
pub mod config;
pub mod conflicts;
pub mod count;
pub mod dayview;
pub mod db;
pub mod debug;
pub mod del;
pub mod edit;
pub mod end;
pub mod field_visuals;
pub mod fields;
pub mod flag;
pub mod follow_zone;
pub mod get;
pub mod get_search;
pub mod grep;
pub mod head;
pub mod help;
pub mod helpers;
pub mod history;
pub mod ids;
pub mod info;
#[cfg(feature = "net")]
pub mod install;
pub mod jsonl;
pub mod kit;
pub mod kit_command;
pub mod log_core;
pub mod merge;
pub mod meta;
pub mod migrate;
pub mod note;
pub mod now;
pub mod nowview;
pub mod occur;
pub mod premade;
pub mod question;
pub(crate) mod reading;
pub mod rekey;
pub mod rename;
pub mod render_helpers;
pub mod reparse;
pub mod retime;
pub mod spec;
pub mod start;
pub mod states;
pub mod stats;
pub mod switch;
pub mod sync;
pub mod sync_account;
pub mod sync_agent;
#[cfg(feature = "net")]
pub mod sync_daemon;
pub mod sync_diagnose;
pub mod sync_grant;
pub mod sync_grid;
pub mod sync_status;
pub mod sync_upgrade;
pub mod sync_vault;
pub mod tail;
pub mod tail_state;
// The `tail --watch` TUI drives a terminal (crossterm); absent from a wasm
// build. See the `native` feature in Cargo.toml.
#[cfg(feature = "native")]
pub mod tail_tui;
pub mod time_bounds;
pub mod track;
pub mod undo;
pub mod update;
pub mod update_core;
pub mod view;
pub mod watch;
pub mod why;
