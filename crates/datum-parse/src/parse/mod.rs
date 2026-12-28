//! Bespoke argv parser for the `datum` CLI.
//!
//! Walks `argv` token-by-token, dispatches on the subcommand name, and
//! produces a [`Cli`] intent for each known verb.
//!
//! # Scope
//!
//! This parser is the back half of the `datum` command line; the
//! pre-pass (alias expansion, stacked short-flag expansion) runs before `parse_argv` is called.
//! Callers that want the whole pipeline should go through
//! `datum_commands::args::expand_argv` first (which returns the
//! already-expanded argv).
//!
//! # Flag form support
//!
//! * `--long VALUE` and `--long=VALUE`
//! * `-l VALUE` and `-l=VALUE`
//! * Repeatable flags push onto a `Vec<String>`.
//! * Bool flags (no value).
//! * Count-action flags (`-y`, `-q`) are expected to arrive already
//!   single-letter — the pre-pass expands `-yy` → `-y -y`.
//! * Values that start with `-` are allowed only via the `=` form
//!   (default behaviour without explicit allow-hyphen-values opt-in).
//!   A handful of known-hyphen-friendly flags (`--offset`, `-t/--time`
//!   on `retime`, and every `-d`/`-t` with offsets on `occur`/`start`/
//!   `stop`/`switch`/`add`/`tail`) keep a historical quirk: only the
//!   `=` form gets to carry a hyphen prefix, which is what the existing
//!   tests lock in.

use crate::alias::expand::shell_split;
use crate::cli::*;
use crate::error::{ParseError, Result};
use crate::input::{self, Show};

mod alias;
mod conflicts;
mod core;
mod debug;
mod flag;
mod get_delete;
mod history;
mod info_db;
mod kit;
pub(crate) mod log;
mod meta;
mod migrate_io;
mod now;
mod retime;
mod search;
mod spec;
pub use self::core::reads_as_flag;
pub use self::spec::SETUP;
mod sync;
mod tail;
mod track_ignore;
mod update;
mod views;

use self::alias::*;
use self::conflicts::*;
use self::core::*;
use self::debug::*;
use self::flag::*;
use self::get_delete::*;
use self::history::*;
use self::info_db::*;
use self::kit::*;
use self::log::*;
use self::migrate_io::parse_backup_cmd;
use self::sync::*;
// Re-exported so the help-drift guard (`help::tests`) can compare the
// documented log-verb flags against the flags the parser actually accepts.
#[cfg(test)]
pub(crate) use self::log::log_args_registry;
use self::meta::*;
use self::now::*;
use self::retime::*;
use self::search::*;
use self::spec::*;
use self::tail::*;
use self::track_ignore::*;
use self::update::*;
use self::views::*;

/// Entry point: parse an argv (including `argv[0]`) into a [`Cli`].
pub fn parse_argv(argv: &[String]) -> Result<Cli> {
    // Strip argv[0] ("datum" or whatever binary name the caller passed).
    parse_argv_showing(argv, None)
}

/// [`parse_argv`], with a `--show` asked for from outside argv —
/// `DATUM_SHOW`, which the caller reads (da-vx31e). It is the value a
/// command takes when argv names none: a typed `--show` wins, and a command
/// with no rendering for it ignores it rather than failing, so `help` under
/// `DATUM_SHOW=json` is still the help.
pub fn parse_argv_showing(argv: &[String], fallback: Option<Show>) -> Result<Cli> {
    // Strip argv[0] ("datum" or whatever binary name the caller passed).
    let tail: Vec<&str> = argv.iter().skip(1).map(|s| s.as_str()).collect();
    parse_tail(&tail, fallback)
}

/// String-API variant: shell-tokenize, then parse.
///
/// Tokenization is delegated to [`shell_split`](crate::alias::expand::shell_split),
/// the single canonical splitter shared with the alias-expansion pipeline.
pub fn parse_argv_string(s: &str) -> Result<Cli> {
    let argv = shell_split(s);
    let tail: Vec<&str> = argv.iter().map(|s| s.as_str()).collect();
    parse_tail(&tail, None)
}

fn parse_tail(tail: &[&str], fallback: Option<Show>) -> Result<Cli> {
    // Consume global flags before the subcommand.
    //
    // `--db NAME_OR_PATH` and `--color WHEN` are the pre-subcommand
    // globals. We walk linearly; the first non-flag token (or an unknown
    // flag) is the subcommand name.
    let mut db: Option<String> = None;
    let mut color: Option<bool> = None;
    let mut i = 0;
    let sub_idx = loop {
        let Some(tok) = tail.get(i) else {
            // No subcommand after consuming global flags: drop into the
            // REPL with whatever global context (e.g. `--db NAME`) the
            // caller supplied. `dm` and `dm --db finance` both land here.
            return Ok(Cli {
                db,
                color,
                width: None,
                iso_times: false,
                command: Command::Repl,
            });
        };
        if *tok == "--" && i + 1 < tail.len() {
            break i + 1; // `--` ends the flags in front of the command
        }
        match split_flag(tok) {
            FlagSplit::LongAttached("db", v) => {
                db = Some(v.to_string());
                i += 1;
            }
            FlagSplit::Long("db") => {
                let v = tail
                    .get(i + 1)
                    .ok_or_else(|| ParseError::InvalidArg("--db requires a value".into()))?;
                db = Some((*v).to_string());
                i += 2;
            }
            FlagSplit::LongAttached("color", v) => {
                color = parse_color(v)?;
                i += 1;
            }
            FlagSplit::Long("color") => {
                let v = tail
                    .get(i + 1)
                    .ok_or_else(|| ParseError::InvalidArg("--color requires a value".into()))?;
                color = parse_color(v)?;
                i += 2;
            }
            // `datum --help tail` is `datum help tail`.
            FlagSplit::Long("help") | FlagSplit::Short('h')
                if tail.get(i + 1).is_some_and(|t| !t.starts_with('-')) =>
            {
                return parse_tail(&[&["help"], &tail[i + 1..]].concat(), fallback);
            }
            FlagSplit::LongAttached("help", _) | FlagSplit::Long("help") => {
                return Err(ParseError::HelpRequested(None));
            }
            FlagSplit::ShortAttached('h', _) | FlagSplit::Short('h') => {
                return Err(ParseError::HelpRequested(None));
            }
            FlagSplit::LongAttached("version", _) | FlagSplit::Long("version") => {
                return Err(ParseError::VersionRequested);
            }
            FlagSplit::ShortAttached('V', _) | FlagSplit::Short('V') => {
                return Err(ParseError::VersionRequested);
            }
            FlagSplit::LongAttached("man", v) => {
                return Err(ParseError::ManRequested(Some(v.to_string())));
            }
            FlagSplit::Long("man") => {
                // Optional positional subcommand: `datum --man tail`.
                // Skip flags so `datum --man --foo` still renders the
                // top-level page.
                let next = tail
                    .get(i + 1)
                    .copied()
                    .filter(|s| !s.starts_with('-'))
                    .map(String::from);
                return Err(ParseError::ManRequested(next));
            }
            // `--show` / `--json` in front of the subcommand: stepped over
            // here and read by the shared sweep below, which takes them
            // wherever they appear. Only the missing value is caught here,
            // because the sweep never sees a token this loop skipped past.
            FlagSplit::Long("show") => {
                if tail.get(i + 1).is_none() {
                    return Err(ParseError::InvalidArg("--show requires a value".into()));
                }
                i += 2;
            }
            FlagSplit::LongAttached("show", _) | FlagSplit::Long("json") => i += 1,
            FlagSplit::Positional(_) => break i,
            FlagSplit::Long(name) | FlagSplit::LongAttached(name, _) => {
                return Err(ParseError::InvalidArg(format!(
                    "unexpected flag before subcommand: --{name}"
                )));
            }
            FlagSplit::Short(c) | FlagSplit::ShortAttached(c, _) => {
                return Err(ParseError::InvalidArg(format!(
                    "unexpected flag before subcommand: -{c}"
                )));
            }
        }
    };

    // `spec` is `setup`'s alias (da-3ie71): read as `setup` from here on, so
    // its help, its `--show` renderings and its errors are `setup`'s.
    let sub = match tail[sub_idx] {
        "spec" => SETUP,
        sub => sub,
    };

    // Per-subcommand `--help` / `-h` short-circuit. Walk the tokens once
    // and bail with a HelpRequested if we find either form; this saves
    // every subcommand parser from having to handle them individually,
    // and it runs BEFORE the output sweep so `datum X --help` answers
    // even when the rest of the line is nonsense.
    for tok in &tail[sub_idx + 1..] {
        match *tok {
            // `db purge --help` is purge's page, not db's (da-2bb7z).
            "--help" | "-h" => {
                let words = &tail[sub_idx + 1..];
                return Err(unknown_subcommand(sub, words).unwrap_or_else(|| {
                    ParseError::HelpRequested(Some(crate::help::page_name(sub, words)))
                }));
            }
            // `datum SUB --man` lands here; `datum --man SUB` is read above.
            "--man" => return Err(ParseError::ManRequested(Some(sub.to_string()))),
            _ => {}
        }
    }

    // The output family (`--show <V>`, `--json`) is read HERE, for every
    // command, the way `--db` is — not thirteen times by hand in the
    // per-command registries (da-qt6z). Both halves of `tail` are swept,
    // so `datum --show json occur x` and `datum occur x --show json` are
    // the same invocation; the last one wins; and a value the named
    // command has no rendering for is an error rather than a no-op.
    //
    // `setup` is in the family too: its `--json <JSON>` input flag was
    // renamed `--from-json` (vividn, 2026-09-15), so nothing collides.
    //
    // The leading half's survivors are the globals the loop above already
    // consumed, so only its `--show` matters; a later one outranks it.
    // `readline`'s words are its base command's, its `--show` among them,
    // read again with each line it runs (da-xloff).
    if sub == "readline" {
        // Its own flags come before the base's command (da-1lnm4).
        let mut base = &tail[sub_idx + 1..];
        let mut compact = false;
        while let Some((&"--compact", rest)) = base.split_first() {
            (compact, base) = (true, rest);
        }
        if base.is_empty() {
            return Err(ParseError::InvalidArg(
                "readline takes a command: datum readline <command> [args…]".into(),
            ));
        }
        return Ok(Cli {
            db,
            color,
            width: None,
            iso_times: false,
            command: Command::Readline(ReadlineArgs {
                base: base.iter().map(|w| w.to_string()).collect(),
                compact,
            }),
        });
    }
    let (before, _) = input::take_show(&tail[..sub_idx])?;
    let (after, swept) = input::take_show(&tail[sub_idx + 1..])?;
    let show = after.or(before);
    // `--width N`, the width a list of rows fits (da-ky7m6), is read here
    // as `--show` is; `dayview` and `nowview` keep theirs, in pixels.
    let (width, swept) = match sub {
        "dayview" | "nowview" => (None, swept),
        _ => input::take_width(&swept)?,
    };
    let (iso_times, swept) = input::take_iso_times(&swept);
    let rest: &[&str] = &swept;

    let command = match sub {
        "moment" | "occur" => Command::Occur(parse_log_args(rest)?),
        "start" | "on" => Command::Start(parse_log_args(rest)?),
        "stop" | "end" | "off" => Command::Stop(parse_log_args(rest)?),
        "change" | "switch" => Command::Switch(parse_log_args(rest)?),
        "record" | "add" | "card" => Command::Add(parse_log_args(rest)?),
        "remark" | "note" => Command::Note(parse_log_args(rest)?),
        "allday" => Command::AllDay(parse_log_args(rest)?),

        "tail" => Command::Tail(parse_tail_args(rest)?),
        "head" => {
            // `head` is tail with oldest-first: reuse tail's parser and flip
            // the default.
            let mut args = parse_tail_args(rest)?;
            args.oldest_first = true;
            Command::Head(args)
        }
        "now" => Command::Now(parse_now_args(rest)?),

        "get" => Command::Get(parse_get_args(rest)?),
        "delete" | "del" => Command::Delete(parse_delete_args(rest)?),
        "undo" => Command::Undo(parse_undo_args(rest)?),
        "redo" => Command::Redo(parse_redo_args(rest)?),
        "revert" => Command::Revert(parse_revert_args(rest)?),

        "history" => Command::History(parse_history_args(rest)?),
        "why" => Command::Why(parse_why_args(rest)?),

        "edit" => Command::Edit(parse_edit_args(rest)?),

        "update" => Command::Update(parse_update_args(rest)?),
        "comment" => Command::Update(parse_comment_args(rest)?),
        "merge" => Command::Merge(parse_update_args(rest)?),
        "rekey" => Command::Rekey(parse_update_args(rest)?),

        "retime" | "rt" => Command::Retime(parse_retime_args(rest)?),
        "rename" => Command::Rename(parse_rename_args(rest)?),
        "script" => Command::Script(parse_script_args(rest)?),
        "import" => Command::Import(parse_import_args(rest)?),
        "export" => Command::Export(parse_export_args(rest)?),

        SETUP => Command::Spec(parse_spec_cmd(rest)?),
        "alias" => Command::Alias(parse_alias_cmd(rest)?),
        "kit" => Command::Kit(parse_kit_cmd(rest)?),
        "conflicts" => Command::Conflicts(parse_conflicts_cmd(rest)?),
        "debug" => Command::Debug(parse_debug_cmd(rest)?),

        "track" => Command::Track(parse_status(rest, true)?),
        "ignore" => Command::Ignore(parse_status(rest, false)?),
        "attend" => Command::Attend(parse_status(rest, true)?),
        "finish" => Command::Finish(track_ignore::parse_finish(rest)?),

        "meta" => Command::Meta(parse_meta_cmd(rest)?),

        "flag" => Command::Flag(parse_flag_cmd(rest)?),

        "grep" => Command::Grep(parse_grep_args(rest)?),
        "check" => Command::Check(parse_check_args(rest)?),

        "count" => Command::Count(parse_count_args(rest)?),
        "stats" => Command::Stats(parse_stats_args(rest)?),
        "ids" => Command::Ids(parse_ids_args(rest)?),
        "fields" => Command::Fields(parse_fields_args(rest)?),
        "states" => Command::States(parse_states_args(rest)?),

        "dayview" => Command::Dayview(parse_dayview_args(rest)?),
        "nowview" => Command::Nowview(parse_nowview_args(rest)?),
        "view" => Command::View(parse_view_args(rest)?),
        "sql" => Command::View(parse_sql_args(rest)?),

        // `db purge --chain` is `sync chain purge --data`, spelled where a
        // person looks for a purge (da-2bb7z, da-n0zx1): one command, two names.
        "db" if rest.first() == Some(&"purge") && rest.contains(&"--chain") => {
            if rest
                .iter()
                .any(|t| matches!(*t, "--leave" | "--rejoin" | "--force"))
            {
                return Err(ParseError::InvalidArg(
                    "db purge: --chain purges every copy in the chain; \
                     --leave and --rejoin purge this copy alone"
                        .into(),
                ));
            }
            let argv: Vec<&str> = ["chain", "purge"]
                .into_iter()
                .chain(rest[1..].iter().map(|t| match *t {
                    "--chain" => "--data",
                    "-y" => "--yes",
                    t => t,
                }))
                .collect();
            Command::Sync(parse_sync_cmd(&argv)?)
        }
        "db" => Command::Db(parse_db_cmd(rest)?),
        // `db backup`'s other name, as it was in v2 (da-tsna7; vividn,
        // 2026-11-04: «a common enough thing not to hide inside of db»).
        "backup" => Command::Db(parse_backup_cmd(rest)?),

        "config" => Command::Config(parse_config_cmd(rest)?),

        // Sync's checks are `check`'s machinery, its sync checker alone.
        "sync" => match rest.split_first() {
            Some((&"check", tail)) => Command::Check(parse_sync_check_args(tail)?),
            _ => Command::Sync(parse_sync_cmd(rest)?),
        },

        "reparse" => Command::Reparse(parse_reparse_args(rest)?),

        "follow-zone" => Command::FollowZone,

        "completions" => Command::Completions(parse_completions_cmd(rest)?),

        "install" => Command::Install(parse_install_args(rest)?),
        "uninstall" => match rest {
            [] => Command::Uninstall,
            [tok, ..] => return Err(unknown_flag(split_flag(tok))),
        },
        "upgrade" => parse_upgrade_args(rest)?,

        "help" => {
            // `datum help <cmd> [<sub>…]` → help request with that page.
            if let Some(e) = rest
                .split_first()
                .and_then(|(c, w)| unknown_subcommand(c, w))
            {
                return Err(e);
            }
            let cmd = rest
                .split_first()
                .map(|(cmd, words)| crate::help::page_name(cmd, words));
            // `datum help --json` → the command table itself (da-r13j);
            // with a page, that page's structure (da-efruz).
            if show == Some(Show::Json) {
                return Err(ParseError::GrammarRequested(cmd));
            }
            return Err(ParseError::HelpRequested(cmd));
        }

        other => {
            // da-sg3b: this arm is the typo guard, not a gap to fill.
            // Softening it into "log an occurrence on `{other}`" is the
            // one change it must never take: a bare unrecognised token
            // becoming an occurrence made every mistyped field a silent
            // new field. That fallthrough was deliberate very early on
            // and its author repudiated it on 2026-08-10. A friendlier
            // message — "did you mean `datum alias set …`?" — is welcome;
            // doing it automatically is not.
            return Err(ParseError::InvalidArg(format!(
                "unknown subcommand: '{other}'"
            )));
        }
    };

    let mut command = command;
    // `sync check` is `check`'s machinery, and draws what `check` does.
    let sub = match command {
        Command::Check(_) => "check",
        _ => sub,
    };
    let typed = show.is_some();
    let show = show.or(fallback.filter(|s| input::shows_for(sub).contains(s)));
    if let Some(show) = show {
        // Only now that the subcommand is known to be real: a typo'd verb
        // deserves the typo guard's message, not a lecture about the
        // renderings it does not have (da-sg3b).
        //
        // A typed `--show` the parsed command has no place for is refused,
        // where it used to be dropped: by the subcommand's own words in a
        // group, whose `json` is the subcommands' that carry it (da-07594,
        // da-8un1i, da-a6p7v). `DATUM_SHOW` they still ignore.
        if !apply_show(&mut command, show) && typed {
            let words = match (sub, rest.first()) {
                ("sync", Some(&("chain" | "admin" | "daemon" | "pipe")))
                | ("db", Some(&"migrate")) => 2,
                ("alias", Some(&"list")) if rest.get(1) == Some(&"--names") => 2,
                ("sync" | "alias" | "config" | "conflicts" | "db", _) => 1,
                _ => 0,
            };
            let name = [&[sub], &rest[..words.min(rest.len())]].concat().join(" ");
            input::check_show_in(show, &name, &[Show::Default])?;
        }
        input::check_show(show, sub)?;
    }
    let named = match (sub, rest.first()) {
        ("kit" | "alias", Some(word)) => format!("{sub} {word}"),
        _ => sub.to_string(),
    };
    if width.is_some() && !input::ROW_LISTS.contains(&named.as_str()) {
        return Err(ParseError::InvalidArg(format!(
            "`{named}` prints no rows to fit: --width is for {}",
            input::ROW_LISTS.join(", ")
        )));
    }
    if iso_times && !input::ISO_TIME_LISTS.contains(&named.as_str()) {
        return Err(ParseError::InvalidArg(format!(
            "`{named}` prints no rows: --iso-times is for {}",
            input::ISO_TIME_LISTS.join(", ")
        )));
    }
    Ok(Cli {
        db,
        color,
        width,
        iso_times,
        command,
    })
}

/// `--color auto|always|never`, as git, cargo and ripgrep spell it.
/// The error `datum CMD WORDS…` gives without its `--help`, when that error
/// is a group's «unknown … subcommand»: help asked for on a mistyped word
/// says so, as the plain form does, rather than show the group's page as if
/// the word were not there (da-rnv1z).
fn unknown_subcommand(cmd: &str, words: &[&str]) -> Option<ParseError> {
    crate::help::find_command(cmd)?;
    let line: Vec<&str> = std::iter::once(cmd)
        .chain(
            words
                .iter()
                .copied()
                .filter(|w| !matches!(*w, "--help" | "-h")),
        )
        .collect();
    match parse_tail(&line, None) {
        Err(ParseError::InvalidArg(m))
            if m.starts_with("unknown ") && m.contains(" subcommand: '") =>
        {
            Some(ParseError::InvalidArg(m))
        }
        _ => None,
    }
}

fn parse_color(v: &str) -> Result<Option<bool>> {
    match v {
        "auto" => Ok(None),
        "always" => Ok(Some(true)),
        "never" => Ok(Some(false)),
        _ => Err(ParseError::InvalidArg(format!(
            "--color takes auto, always or never, not '{v}'"
        ))),
    }
}

/// Hand the swept `--show` to whichever intent carries the output level.
///
/// Two shapes, because the render layers differ: the commands that draw
/// entry documents or tables resolve through an [`OutputArgs`](input::OutputArgs)
/// (which also carries `-A` and `-o`), while a reader with a JSON
/// document beside its stock output just needs the level. The thirteen
/// readers used to carry a hand-wired `json: bool` each; they carry a
/// `show` now, and `--json` is the value `json` (da-qt6z).
///
/// Returns whether the intent had a place for it.
fn apply_show(command: &mut Command, show: Show) -> bool {
    let named = show.name().to_string();
    match command {
        Command::Occur(a)
        | Command::Start(a)
        | Command::Stop(a)
        | Command::Switch(a)
        | Command::Add(a)
        | Command::Note(a)
        | Command::AllDay(a) => a.output.show = Some(named),
        Command::Tail(a) | Command::Head(a) => a.output.show = Some(named),
        Command::Get(a) => a.output.show = Some(named),
        Command::Delete(a) => a.output.show = Some(named),
        Command::Retime(a) => a.output.show = Some(named),
        Command::Undo(a) => a.output.show = Some(named),
        Command::Redo(a) => a.output.show = Some(named),
        Command::Revert(a) => a.output.show = Some(named),
        Command::Update(a) | Command::Merge(a) | Command::Rekey(a) => a.output.show = Some(named),
        Command::Edit(a) => a.output.show = Some(named),
        Command::Grep(a) => a.output.show = Some(named),

        Command::Now(a) => a.show = show,
        Command::Nowview(a) => a.show = show,
        Command::Dayview(a) => a.show = show,
        Command::Stats(a) => a.show = show,
        Command::Count(a) => a.show = show,
        Command::States(a) => a.show = show,
        Command::Ids(a) => a.show = show,
        Command::Fields(a) => {
            a.show = show;
            // `--show all` is the other spelling of `-A` here (da-1lnf).
            a.include_ignored |= show == Show::All;
        }
        Command::History(a) => a.show = show,
        Command::Check(a) => a.show = show,
        Command::Config(ConfigCommand::Show(a)) => a.show = show,
        // `setup F` draws its block or its JSON; a change or a delete echoes
        // the spec entry (da-ez40f). The listing has one rendering.
        Command::Spec(
            SpecCommand::Show { show: s, .. }
            | SpecCommand::Delete { show: s, .. }
            | SpecCommand::Premade { show: s },
        ) => *s = show,
        Command::Spec(SpecCommand::Set(a))
        | Command::Track(a)
        | Command::Ignore(a)
        | Command::Attend(a) => a.show = show,
        Command::Finish(a) => a.show = show,
        Command::Alias(AliasCommand::List {
            show: s,
            names: false,
            ..
        }) => *s = show,
        Command::Conflicts(ConflictsCommand::List(a)) => a.show = show,
        Command::Sync(c) => {
            // `sync --as` carries the level its command does.
            let c = match c {
                SyncCommand::As(_, c) => &mut **c,
                c => c,
            };
            match c {
                SyncCommand::Members { show: s, .. }
                | SyncCommand::AdminList { show: s }
                | SyncCommand::Status { show: s, .. }
                | SyncCommand::Agent { show: s, .. }
                | SyncCommand::Grid { show: s }
                | SyncCommand::Apply { show: s }
                | SyncCommand::Diff { show: s, .. }
                | SyncCommand::Refold { show: s, .. }
                | SyncCommand::Vault(SyncVaultAct::Status { show: s })
                | SyncCommand::Admin {
                    act:
                        SyncAdminAct::Expel {
                            unjoin: true,
                            show: s,
                            ..
                        },
                    ..
                } => *s = show,
                _ => return false,
            }
        }
        Command::Db(DbCommand::Restore(a)) => a.show = show,
        Command::Db(DbCommand::BackupRotation(a)) => a.show = show,

        // The rest draw `default` alone: there is nowhere to carry a level.
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(words: &[&str]) -> Vec<String> {
        std::iter::once("datum")
            .chain(words.iter().copied())
            .map(|s| s.to_string())
            .collect()
    }

    /// da-2bb7z: the chain-wide purge's other name is the same parse, not a
    /// second command, and refuses the flags that purge this copy alone.
    /// Its old name, `--keep-sync-chain`, is no flag at all (da-n0zx1).
    #[test]
    fn db_purge_chain_is_sync_chain_purge_data() {
        let cmd = |w: &[&str]| format!("{:?}", parse_argv(&argv(w)).unwrap().command);
        for tail in [&[][..], &["--yes"], &["--admin-key", "k"]] {
            let db = [&["db", "purge", "--chain"][..], tail].concat();
            let chain = [&["sync", "chain", "purge", "--data"][..], tail].concat();
            assert_eq!(cmd(&db), cmd(&chain));
        }
        // `db purge`'s `-y` is `--yes` here too: a spelling, not a flag.
        assert_eq!(
            cmd(&["db", "purge", "--chain", "-y"]),
            cmd(&["sync", "chain", "purge", "--data", "--yes"])
        );
        for local in ["--leave", "--rejoin"] {
            let e = parse_argv(&argv(&["db", "purge", "--chain", local])).unwrap_err();
            assert!(e.to_string().contains("purge this copy alone"), "{e}");
        }
        let e = parse_argv(&argv(&["db", "purge", "--keep-sync-chain"])).unwrap_err();
        assert!(e.to_string().contains("--keep-sync-chain"), "{e}");
    }

    /// da-y8pvg: a word after `upgrade --check` is named, not the flag.
    #[test]
    fn upgrade_check_names_an_extra_word() {
        let e = |w: &[&str]| parse_argv(&argv(w)).unwrap_err().to_string();
        assert!(matches!(
            parse_argv(&argv(&["upgrade", "--check"])).unwrap().command,
            Command::Upgrade {
                check: true,
                auto: None,
                to: None,
                past_pin: None
            }
        ));
        assert!(matches!(
            parse_argv(&argv(&["upgrade", "--no-auto"]))
                .unwrap()
                .command,
            Command::Upgrade {
                check: false,
                auto: Some(false),
                to: None,
                past_pin: None
            }
        ));
        assert!(e(&["upgrade", "--auto", "--check"]).contains("unexpected argument: '--check'"));
        assert!(e(&["upgrade", "--check", "x"]).contains("unexpected argument: 'x'"));
        assert!(e(&["upgrade", "status", "x"]).contains("unexpected argument: 'x'"));
        // da-bq7l1: a word before `status` is a subcommand, named with the one it takes.
        assert!(e(&["upgrade", "statsu"])
            .ends_with("unknown upgrade subcommand: 'statsu' (expected status)"));
        assert!(e(&["upgrade", "--nope"]).contains("unexpected flag: --nope"));
    }

    /// da-kf328: past a pin by `--force-upgrade` or `--leave-behind`, one of
    /// the two; the force names the newest, so no `--check` or `--to`.
    #[test]
    fn upgrade_past_a_pin_takes_one_way() {
        let past = |w: &[&str]| match parse_argv(&argv(w)).unwrap().command {
            Command::Upgrade { past_pin, .. } => past_pin,
            _ => panic!("expected Upgrade"),
        };
        let e = |w: &[&str]| parse_argv(&argv(w)).unwrap_err().to_string();
        assert_eq!(past(&["upgrade"]), None);
        assert_eq!(past(&["upgrade", "--force-upgrade"]), Some(PastPin::Force));
        assert_eq!(
            past(&["upgrade", "--leave-behind", "--to", "3.2"]),
            Some(PastPin::LeaveBehind)
        );
        assert_eq!(past(&["upgrade", "--daily"]), Some(PastPin::Daily));
        assert!(e(&["upgrade", "--force-upgrade", "--leave-behind"]).contains("not both"));
        assert!(e(&["upgrade", "--force-upgrade", "--to", "3.2"]).contains("not with --to"));
        assert!(e(&["upgrade", "--check", "--force-upgrade"]).contains("not with --check"));
    }

    /// da-ec8y8: `--to` names a kept release by the version `--version`
    /// prints, its tag's `v` and its `-beta` read too.
    #[test]
    fn upgrade_to_names_a_version() {
        let to = |w: &[&str]| match parse_argv(&argv(w)).unwrap().command {
            Command::Upgrade { to, .. } => to,
            _ => panic!("expected Upgrade"),
        };
        for w in ["3.0.2375", "v3.0.2375", "3.0.2375-beta"] {
            assert_eq!(to(&["upgrade", "--to", w]).as_deref(), Some("3.0.2375"));
        }
        assert_eq!(
            to(&["upgrade", "--check", "--to=3.0.7"]).as_deref(),
            Some("3.0.7")
        );
        assert_eq!(
            to(&["upgrade", "status", "--to", "3.0.7"]).as_deref(),
            Some("3.0.7")
        );
        let e = |w: &[&str]| parse_argv(&argv(w)).unwrap_err().to_string();
        assert!(e(&["upgrade", "--to"]).contains("--to takes a version"));
        assert!(e(&["upgrade", "--to", "latest"]).contains("not 'latest'"));
        // A minor alone is that minor's newest build (da-ec8y8).
        for w in ["3.2", "v3.2", "3.2-beta"] {
            assert_eq!(to(&["upgrade", "--to", w]).as_deref(), Some("3.2"));
        }
        assert!(e(&["upgrade", "--to", "3"]).contains("not '3'"));
        assert!(e(&["upgrade", "--to", "3.2.1.0"]).contains("not '3.2.1.0'"));
    }

    #[test]
    fn occur_minimal() {
        let cli = parse_argv(&argv(&["occur", "coffee"])).unwrap();
        match cli.command {
            Command::Occur(a) => {
                assert_eq!(a.field_or_verb, "coffee");
                assert!(a.rest.is_empty());
            }
            _ => panic!("expected Occur"),
        }
    }

    #[test]
    fn occur_with_global_db_flag() {
        let cli = parse_argv(&argv(&["--db", "work", "occur", "coffee"])).unwrap();
        assert_eq!(cli.db.as_deref(), Some("work"));
    }

    #[test]
    fn the_last_global_db_in_front_of_the_command_wins() {
        for line in [
            &["--db", "a", "--db", "b", "occur", "f"][..],
            &["--db=a", "--db=b", "occur", "f"],
            &["--db", "a", "--db=b", "occur", "f"],
        ] {
            assert_eq!(parse_argv(&argv(line)).unwrap().db.as_deref(), Some("b"));
        }
    }

    #[test]
    fn a_global_db_with_no_value_is_an_error() {
        for line in [&["--db"][..], &["--db", "a", "--db"]] {
            let e = parse_argv(&argv(line)).unwrap_err().to_string();
            assert!(e.contains("--db requires a value"), "{e}");
        }
    }

    #[test]
    fn the_last_global_color_in_front_of_the_command_wins() {
        let cli = parse_argv(&argv(&["--color", "always", "--color=never", "occur", "f"]));
        assert_eq!(cli.unwrap().color, Some(false));
    }

    #[test]
    fn bare_invocation_is_repl() {
        let cli = parse_argv(&argv(&[])).unwrap();
        assert!(matches!(cli.command, Command::Repl));
        assert!(cli.db.is_none());
    }

    #[test]
    fn db_flag_without_subcommand_is_repl() {
        // da-g6nl: `dm --db finance` should enter REPL with the DB hint,
        // not error on a missing subcommand.
        let cli = parse_argv(&argv(&["--db", "finance"])).unwrap();
        assert!(matches!(cli.command, Command::Repl));
        assert_eq!(cli.db.as_deref(), Some("finance"));
    }

    #[test]
    fn db_flag_eq_form_without_subcommand_is_repl() {
        let cli = parse_argv(&argv(&["--db=finance"])).unwrap();
        assert!(matches!(cli.command, Command::Repl));
        assert_eq!(cli.db.as_deref(), Some("finance"));
    }

    #[test]
    fn db_flag_with_subcommand_still_dispatches() {
        // Counterpart: `--db NAME` followed by a real verb still runs
        // that verb against the named DB.
        let cli = parse_argv(&argv(&["--db", "finance", "get", "xyz"])).unwrap();
        assert!(matches!(cli.command, Command::Get(_)));
        assert_eq!(cli.db.as_deref(), Some("finance"));
    }

    #[test]
    fn db_backup_rotation_flags() {
        // da-d5cmj, da-tsna7: --to alone is the timer's step, --list and
        // --dry-run the rest of the rotation; a bare path the file.
        let rot = |words: &[&str]| match parse_argv(&argv(words)).map(|c| c.command) {
            Ok(Command::Db(DbCommand::BackupRotation(a))) => a,
            other => panic!("expected a rotation for {words:?}, got {other:?}"),
        };
        let a = rot(&["db", "backup", "--to", "bk", "--json"]);
        assert_eq!(a.action, RotationAction::To("bk".into()));
        assert_eq!((a.every, a.slots, a.show), (None, None, Show::Json));
        assert!(rot(&["backup", "--to", "bk", "--all"]).all);
        assert_eq!(
            rot(&["db", "backup", "--list", "bk"]).action,
            RotationAction::List("bk".into())
        );
        let a = rot(&["db", "backup", "--plan", "--every", "30m", "--span", "2d"]);
        assert_eq!(
            (a.action, a.every, a.slots),
            (
                RotationAction::Plan {
                    span: Some(172_800),
                    to: None
                },
                Some(1800),
                None
            )
        );
        // `--dry-run` is `--plan`'s new name, and takes what `--auto` does.
        let a = rot(&[
            "backup",
            "--to",
            "bk",
            "--auto",
            "--slots",
            "4",
            "--dry-run",
        ]);
        assert_eq!(
            (a.action, a.every, a.slots),
            (
                RotationAction::Plan {
                    span: None,
                    to: Some("bk".into())
                },
                Some(BACKUP_EVERY_SECS),
                Some(4)
            )
        );
        let daemon = |words: &[&str]| match parse_argv(&argv(words)).map(|c| c.command) {
            Ok(Command::Db(DbCommand::BackupDaemon(a))) => Ok(a),
            other => Err(format!("{other:?}")),
        };
        let install = |words: &[&str]| match daemon(words) {
            Ok(BackupDaemonAct::Install {
                to,
                every,
                slots,
                all,
            }) => (to, every, slots, all),
            other => panic!("{words:?}: {other:?}"),
        };
        // --auto is every 30 minutes, --every sets it and implies --auto.
        for words in [
            &["backup", "--to", "bk", "--auto"][..],
            &["db", "backup", "--to=bk", "--auto"],
        ] {
            assert_eq!(install(words), (Some("bk".into()), 1800, None, false));
        }
        assert_eq!(
            install(&["backup", "--to", "bk", "--every=1h", "--slots", "8"]),
            (Some("bk".into()), 3600, Some(8), false)
        );
        assert_eq!(
            install(&["backup", "--auto", "--every", "1h", "--all"]),
            (None, 3600, None, true)
        );
        assert!(matches!(
            daemon(&["backup", "--no-auto", "--to", "bk"]),
            Ok(BackupDaemonAct::Uninstall { to: Some(t), all: false }) if t == "bk"
        ));
        assert!(matches!(
            daemon(&["backup", "--no-auto", "--all"]),
            Ok(BackupDaemonAct::Uninstall {
                to: None,
                all: true
            })
        ));
        for words in [&["backup", "status"][..], &["db", "backup", "status"]] {
            assert!(matches!(daemon(words), Ok(BackupDaemonAct::Status)));
        }
        // da-9g5w9: a store of the backups' own, apart from the vault's.
        assert_eq!(
            daemon(&["backup", "connect", "dropbox", "--app-key", "k"]).unwrap(),
            BackupDaemonAct::Connect(crate::cli::VaultConnect::Dropbox {
                app_key: Some("k".into())
            })
        );
        assert!(matches!(
            daemon(&["backup", "connect", "s3", "--endpoint", "https://e", "--bucket", "b"]),
            Ok(BackupDaemonAct::Connect(crate::cli::VaultConnect::S3 { bucket, .. })) if bucket == "b"
        ));
        assert!(daemon(&["backup", "connect", "s3", "--bucket", "b"]).is_err());
        assert_eq!(
            daemon(&["backup", "disconnect", "s3"]).unwrap(),
            BackupDaemonAct::Disconnect("s3".into())
        );
        assert!(daemon(&["backup", "disconnect"]).is_err());
        // da-gbac0: the `daemon` words stay, install taking --every.
        assert_eq!(
            install(&["db", "backup", "daemon", "install", "--to", "bk", "--every", "15m"]),
            (Some("bk".into()), 900, None, false)
        );
        // No --to: the data directory's backups/ (vividn, 2026-11-02).
        assert_eq!(
            install(&["backup", "daemon", "install", "--every", "1h", "--slots", "4"]),
            (None, 3600, Some(4), false)
        );
        assert_eq!(
            install(&["db", "backup", "daemon", "install", "--all", "--every", "1h"]),
            (None, 3600, None, true)
        );
        let uninstall = |words: &[&str]| match daemon(words) {
            Ok(BackupDaemonAct::Uninstall { to, all: false }) => to,
            other => panic!("{other:?}"),
        };
        assert_eq!(uninstall(&["db", "backup", "daemon", "uninstall"]), None);
        assert_eq!(
            uninstall(&["db", "backup", "daemon", "uninstall", "--to", "bk"]),
            Some("bk".into())
        );
        assert_eq!(
            uninstall(&["db", "backup", "daemon", "uninstall", "--to=bk"]),
            Some("bk".into())
        );
        assert!(matches!(
            daemon(&["db", "backup", "daemon", "uninstall", "--all", "--to=bk"]),
            Ok(BackupDaemonAct::Uninstall { to: Some(t), all: true }) if t == "bk"
        ));
        assert!(matches!(
            daemon(&["db", "backup", "daemon", "status"]),
            Ok(BackupDaemonAct::Status)
        ));
        for bad in [
            &["db", "backup", "daemon"][..],
            &["db", "backup", "daemon", "install", "--to", "bk"],
            &["db", "backup", "daemon", "install", "--auto"],
            &["db", "backup", "daemon", "install"],
            &["db", "backup", "daemon", "uninstall", "--to"],
            &["db", "backup", "daemon", "uninstall", "--every", "1h"],
            &["db", "backup", "daemon", "install", "--list", "bk"],
            &["db", "backup", "daemon", "status", "x"],
            &["db", "backup", "daemon", "run"],
        ] {
            assert!(daemon(bad).is_err(), "{bad:?}");
        }
        // A file is one file: it never starts a rotation.
        for words in [
            &["db", "backup", "out.jsonl.gz"][..],
            &["backup", "-"],
            &["backup", "./status"],
        ] {
            assert!(matches!(
                parse_argv(&argv(words)).unwrap().command,
                Command::Db(DbCommand::Backup(_))
            ));
        }
        for bad in [
            &["backup"][..],
            &["backup", "status", "x"],
            &["backup", "--to", "bk", "--slots", "8"],
            &["backup", "--slots", "8"],
            &["backup", "--all"],
            &["backup", "--auto", "--no-auto"],
            &["backup", "--no-auto", "--every", "1h"],
            &["backup", "--no-auto", "--slots", "4"],
            &["backup", "--no-auto", "--dry-run"],
            &["backup", "--to", "bk", "--span", "2d"],
            &["backup", "--auto", "--span", "2d"],
            &["backup", "out.jsonl", "--auto"],
            &["backup", "out.jsonl", "--dry-run"],
            &["backup", "out.jsonl", "--no-auto"],
            &[
                "db", "backup", "--to", "bk", "--every", "1h", "--slots", "0",
            ],
            &[
                "db", "backup", "--to", "bk", "--list", "bk", "--every", "1h",
            ],
            &["db", "backup", "out.jsonl", "--every", "1h"],
            &["db", "backup", "out.jsonl", "--all"],
            &["db", "backup", "--list", "bk", "--all"],
            &["db", "backup", "out.jsonl", "--to", "bk", "--every", "1h"],
            &["db", "backup", "--list", "bk", "--slots", "8"],
            &["db", "backup", "--list", "bk", "--every", "1h"],
            &["db", "backup", "--list", "bk", "--span", "2d"],
            &["db", "backup", "--list", "bk", "--auto"],
            &[
                "db", "backup", "--to", "bk", "--every", "1h", "--span", "2d",
            ],
        ] {
            assert!(parse_argv(&argv(bad)).is_err(), "{bad:?} should be refused");
        }
    }

    /// da-tsna7: `sync --auto | --no-auto` is the sync daemon on or off, and
    /// `upgrade status` is `upgrade --check`.
    #[test]
    fn sync_auto_and_upgrade_status() {
        let cmd = |words: &[&str]| format!("{:?}", parse_argv(&argv(words)).unwrap().command);
        assert_eq!(
            cmd(&["sync", "--auto"]),
            cmd(&["sync", "daemon", "install"])
        );
        assert_eq!(
            cmd(&["sync", "--no-auto"]),
            cmd(&["sync", "daemon", "uninstall"])
        );
        assert!(parse_argv(&argv(&["sync", "--auto", "x"])).is_err());
        assert_eq!(cmd(&["upgrade", "status"]), cmd(&["upgrade", "--check"]));
        assert!(parse_argv(&argv(&["upgrade", "status", "x"])).is_err());
    }

    #[test]
    fn tail_watch_default_missing_value() {
        let cli = parse_argv(&argv(&["tail", "-w"])).unwrap();
        match cli.command {
            Command::Tail(a) => assert_eq!(a.watch, Some(1.0)),
            _ => panic!("expected Tail"),
        }
    }

    #[test]
    fn tail_watch_with_value() {
        let cli = parse_argv(&argv(&["tail", "-w", "5"])).unwrap();
        match cli.command {
            Command::Tail(a) => assert_eq!(a.watch, Some(5.0)),
            _ => panic!("expected Tail"),
        }
    }

    #[test]
    fn tail_bare_field_carries_no_state_filter() {
        // da-plbb: a bare field positional leaves state_filter unset and
        // tail renders in entry mode.
        let cli = parse_argv(&argv(&["tail", "mood"])).unwrap();
        match cli.command {
            Command::Tail(a) => {
                assert_eq!(a.fields, vec!["mood".to_string()]);
                assert_eq!(a.state_filter, None);
            }
            _ => panic!("expected Tail"),
        }
    }

    #[test]
    fn tail_comma_fields_carry_no_state_filter() {
        // da-hrnp: multi-field positional stays in entry mode (no `:`).
        let cli = parse_argv(&argv(&["tail", "mood,project"])).unwrap();
        match cli.command {
            Command::Tail(a) => {
                assert_eq!(a.fields, vec!["mood".to_string(), "project".to_string()]);
                assert_eq!(a.state_filter, None);
            }
            _ => panic!("expected Tail"),
        }
    }

    #[test]
    fn tail_field_colon_state_splits_into_filter() {
        // da-plbb: `tail mood:happy` → fields=["mood"], state_filter=["happy"].
        let cli = parse_argv(&argv(&["tail", "mood:happy"])).unwrap();
        match cli.command {
            Command::Tail(a) => {
                assert_eq!(a.fields, vec!["mood".to_string()]);
                assert_eq!(a.state_filter.as_deref(), Some(&["happy".to_string()][..]));
            }
            _ => panic!("expected Tail"),
        }
    }

    #[test]
    fn tail_field_colon_comma_state_splits_into_parallel_filter() {
        // da-plbb: `tail body:vertical,sit` → parallel-state filter. The
        // presence of `:` flips the comma from field-separator to
        // state-element-separator, so `body` is the only field.
        let cli = parse_argv(&argv(&["tail", "body:vertical,sit"])).unwrap();
        match cli.command {
            Command::Tail(a) => {
                assert_eq!(a.fields, vec!["body".to_string()]);
                assert_eq!(
                    a.state_filter.as_deref(),
                    Some(&["vertical".to_string(), "sit".to_string()][..])
                );
            }
            _ => panic!("expected Tail"),
        }
    }

    #[test]
    fn tail_trailing_colon_is_bare_field() {
        // da-plbb: `tail mood:` (empty state spec) treats the colon as a
        // no-op — there's nothing to filter against.
        let cli = parse_argv(&argv(&["tail", "mood:"])).unwrap();
        match cli.command {
            Command::Tail(a) => {
                assert_eq!(a.fields, vec!["mood".to_string()]);
                assert_eq!(a.state_filter, None);
            }
            _ => panic!("expected Tail"),
        }
    }

    #[test]
    fn long_eq_form_negative() {
        // --time=-5 should be accepted even though -5 starts with a hyphen.
        let cli = parse_argv(&argv(&["occur", "--time=-5", "coffee"])).unwrap();
        match cli.command {
            Command::Occur(a) => assert_eq!(a.time.time.as_deref(), Some("-5")),
            _ => panic!(),
        }
    }

    #[test]
    fn short_eq_form_negative() {
        // -t=-5
        let cli = parse_argv(&argv(&["occur", "-t=-5", "coffee"])).unwrap();
        match cli.command {
            Command::Occur(a) => assert_eq!(a.time.time.as_deref(), Some("-5")),
            _ => panic!(),
        }
    }

    #[test]
    fn del_alias() {
        let cli = parse_argv(&argv(&["del", "some:id"])).unwrap();
        match cli.command {
            Command::Delete(a) => {
                assert_eq!(a.id_or_slug.as_deref(), Some("some:id"));
            }
            _ => panic!(),
        }
    }

    #[test]
    fn bare_add_missing_field_errors() {
        let err = parse_argv(&argv(&["add"])).unwrap_err();
        let msg = format!("{err}");
        assert!(
            msg.contains("missing required") || msg.contains("FIELD"),
            "expected required-field error, got: {msg}"
        );
    }

    // ─── da-sd96: `dm check` positional checker UX ──────────────────────

    #[test]
    fn check_bare_runs_full_battery() {
        let cli = parse_argv(&argv(&["check"])).unwrap();
        match cli.command {
            Command::Check(a) => {
                assert!(a.checkers.is_empty());
                assert!(!a.fix);
                assert!(!a.list);
            }
            _ => panic!("expected Check"),
        }
    }

    #[test]
    fn check_positional_verbs_only() {
        let cli = parse_argv(&argv(&["check", "verbs"])).unwrap();
        match cli.command {
            Command::Check(a) => assert_eq!(a.checkers, vec!["verbs".to_string()]),
            _ => panic!(),
        }
    }

    #[test]
    fn check_positional_multiple_with_fix() {
        let cli = parse_argv(&argv(&["check", "aliases", "verbs", "--fix"])).unwrap();
        match cli.command {
            Command::Check(a) => {
                assert_eq!(a.checkers, vec!["aliases".to_string(), "verbs".to_string()]);
                assert!(a.fix);
            }
            _ => panic!(),
        }
    }

    #[test]
    fn check_unknown_checker_errors_with_hint() {
        let err = parse_argv(&argv(&["check", "vrebs"])).unwrap_err();
        let msg = format!("{err}");
        assert!(msg.contains("unknown checker"), "got: {msg}");
        assert!(msg.contains("verbs"), "hint must list known names: {msg}");
        assert!(msg.contains("aliases"), "hint must list known names: {msg}");
        assert!(msg.contains("slugs"), "hint must list known names: {msg}");
    }

    #[test]
    fn check_positional_slugs_only() {
        let cli = parse_argv(&argv(&["check", "slugs", "--fix"])).unwrap();
        match cli.command {
            Command::Check(a) => {
                assert_eq!(a.checkers, vec!["slugs".to_string()]);
                assert!(a.fix);
            }
            _ => panic!(),
        }
    }

    #[test]
    fn check_list_flag() {
        let cli = parse_argv(&argv(&["check", "--list"])).unwrap();
        match cli.command {
            Command::Check(a) => assert!(a.list),
            _ => panic!(),
        }
    }

    /// da-xn8j: bare `datum meta <field> <text>` lands as a MetaCommand::Add
    /// with the text joined on spaces. Required form for the iterative
    /// classification-decision journal.
    #[test]
    fn meta_add_joins_tail_into_text() {
        let cli = parse_argv(&argv(&[
            "meta",
            "body",
            "Split",
            "sit",
            "into",
            "sit_office",
        ]))
        .unwrap();
        match cli.command {
            Command::Meta(MetaCommand::Add { field, text }) => {
                assert_eq!(field, "body");
                assert_eq!(text, "Split sit into sit_office");
            }
            other => panic!("expected MetaCommand::Add, got {other:?}"),
        }
    }

    #[test]
    fn meta_show_with_field() {
        let cli = parse_argv(&argv(&["meta", "show", "mood"])).unwrap();
        match cli.command {
            Command::Meta(MetaCommand::Show { field }) => assert_eq!(field, "mood"),
            other => panic!("expected MetaCommand::Show, got {other:?}"),
        }
    }

    /// `datum meta` with no positional must error — silently dispatching
    /// nothing would mask a user typo.
    #[test]
    fn meta_without_field_errors() {
        let err = parse_argv(&argv(&["meta"])).unwrap_err();
        let msg = format!("{err}");
        assert!(
            msg.contains("<FIELD>") || msg.contains("FIELD"),
            "got: {msg}"
        );
    }

    /// `datum meta <field>` without a note must error — an empty note
    /// is not a journal entry.
    #[test]
    fn meta_without_note_errors() {
        let err = parse_argv(&argv(&["meta", "body"])).unwrap_err();
        let msg = format!("{err}");
        assert!(msg.contains("requires a note"), "got: {msg}");
    }

    /// `datum meta show` without a field is an error.
    #[test]
    fn meta_show_without_field_errors() {
        let err = parse_argv(&argv(&["meta", "show"])).unwrap_err();
        let msg = format!("{err}");
        assert!(msg.contains("<FIELD>"), "got: {msg}");
    }

    // ─── da-yhh1: `datum get` matcher token detection ────────────────────

    /// Bare `datum get` quickId — no matchers, no change to existing
    /// behavior.
    #[test]
    fn get_bare_quickid_has_no_matchers() {
        let cli = parse_argv(&argv(&["get", "u1hrr"])).unwrap();
        match cli.command {
            Command::Get(a) => {
                assert_eq!(a.id_or_slug.as_deref(), Some("u1hrr"));
                assert!(a.matchers.is_empty());
            }
            _ => panic!("expected Get"),
        }
    }

    #[test]
    fn get_field_with_symbol_matchers() {
        let cli = parse_argv(&argv(&["get", "sleep", "state=happy", "dur>PT4H"])).unwrap();
        match cli.command {
            Command::Get(a) => {
                assert_eq!(a.id_or_slug.as_deref(), Some("sleep"));
                assert_eq!(a.matchers.len(), 2);
                assert_eq!(a.matchers[0].key, "state");
                assert_eq!(a.matchers[1].key, "dur");
            }
            _ => panic!("expected Get"),
        }
    }

    #[test]
    fn get_field_with_named_form_matchers() {
        let cli = parse_argv(&argv(&[
            "get",
            "weight",
            "weight=gt=75",
            "state=ne=ignored",
        ]))
        .unwrap();
        match cli.command {
            Command::Get(a) => {
                use crate::input::MatcherOp;
                assert_eq!(a.matchers[0].op, MatcherOp::Gt);
                assert_eq!(a.matchers[1].op, MatcherOp::Ne);
                assert_eq!(a.matchers[1].value, "ignored");
            }
            _ => panic!("expected Get"),
        }
    }

    /// A bare positional after the field is a user error — we won't
    /// silently treat `datum get sleep happy` as anything.
    #[test]
    fn get_bare_positional_after_field_errors() {
        let err = parse_argv(&argv(&["get", "sleep", "happy"])).unwrap_err();
        let msg = format!("{err}");
        assert!(msg.contains("not a matcher"), "got: {msg}");
    }

    /// da_ojl950r0: two ids with a space point at the comma list.
    #[test]
    fn get_two_ids_with_a_space_points_at_the_comma_list() {
        let err = parse_argv(&argv(&["get", "di91z", "k3m0p"])).unwrap_err();
        let msg = format!("{err}");
        assert!(msg.contains("`datum get di91z,k3m0p`"), "got: {msg}");
    }

    /// da_kffofprf: a state word after the field is offered the matcher
    /// too, not only the comma list.
    #[test]
    fn get_field_and_word_offers_the_matcher_and_the_comma_list() {
        let err = parse_argv(&argv(&["get", "sleep", "happy"])).unwrap_err();
        let msg = format!("{err}");
        assert!(msg.contains("`datum get sleep state=happy`"), "got: {msg}");
        assert!(msg.contains("`datum get sleep,happy`"), "got: {msg}");
    }

    // ─── da-dnnn: `datum flag` ─────────────────────────────────────────

    #[test]
    fn flag_bare_field_has_empty_comment() {
        let cli = parse_argv(&argv(&["flag", "body"])).unwrap();
        match cli.command {
            Command::Flag(a) => {
                assert_eq!(a.field, "body");
                assert_eq!(a.comment, "");
                assert!(a.time.time.is_none());
            }
            _ => panic!("expected Flag"),
        }
    }

    #[test]
    fn flag_joins_comment_positionals_on_space() {
        let cli = parse_argv(&argv(&[
            "flag",
            "mood",
            "double-check",
            "yesterday's",
            "data",
        ]))
        .unwrap();
        match cli.command {
            Command::Flag(a) => {
                assert_eq!(a.field, "mood");
                assert_eq!(a.comment, "double-check yesterday's data");
            }
            _ => panic!("expected Flag"),
        }
    }

    #[test]
    fn flag_accepts_time_flags_for_backdating() {
        let cli = parse_argv(&argv(&["flag", "mood", "double-check", "-t", "9:00", "-y"])).unwrap();
        match cli.command {
            Command::Flag(a) => {
                assert_eq!(a.field, "mood");
                assert_eq!(a.comment, "double-check");
                assert_eq!(a.time.time.as_deref(), Some("9:00"));
                assert_eq!(a.time.yesterday, 1);
            }
            _ => panic!("expected Flag"),
        }
    }

    #[test]
    fn flag_without_field_errors() {
        let err = parse_argv(&argv(&["flag"])).unwrap_err();
        let msg = format!("{err}");
        assert!(msg.contains("<FIELD>"), "got: {msg}");
    }

    // ─── da-rorg: retime parser surface ─────────────────────────────────

    /// `rename OLD NEW`: `--dry-run` anywhere, any other flag refused,
    /// exactly two fields.
    #[test]
    fn rename_takes_two_fields_and_dry_run() {
        for args in [
            &["rename", "mood", "feeling", "--dry-run"][..],
            &["rename", "--dry-run", "mood", "feeling"],
        ] {
            let Command::Rename(a) = parse_argv(&argv(args)).unwrap().command else {
                panic!("expected Rename")
            };
            let want = RenameArgs {
                old: "mood".into(),
                new: "feeling".into(),
                field: None,
                dry_run: true,
                merge: false,
            };
            assert_eq!(a, want);
        }
        // `--state` (da-zbkqb): a field, then the state and its new name.
        let Command::Rename(a) = parse_argv(&argv(&["rename", "mood", "--state", "meh", "okay"]))
            .unwrap()
            .command
        else {
            panic!("expected Rename")
        };
        assert_eq!(
            (a.field.as_deref(), &*a.old, &*a.new),
            (Some("mood"), "meh", "okay")
        );
        assert!(parse_argv(&argv(&["rename", "mood", "--state", "meh"])).is_err());
        assert!(parse_argv(&argv(&["rename", "--state", "a", "b"])).is_err());
        let Command::Rename(a) = parse_argv(&argv(&["rename", "a", "b", "--merge"]))
            .unwrap()
            .command
        else {
            panic!("expected Rename")
        };
        assert!(a.merge && !a.dry_run);
        assert!(parse_argv(&argv(&["rename", "mood"])).is_err());
        assert!(parse_argv(&argv(&["rename", "mood", "feeling", "--force"])).is_err());
    }

    #[test]
    fn retime_bare_invocation_has_no_slug_no_offset() {
        // Bare `retime` with no positionals is valid — the command
        // layer fills in `_LAST` and "set to now".
        let cli = parse_argv(&argv(&["retime"])).unwrap();
        match cli.command {
            Command::Retime(a) => {
                assert!(a.slug.is_none());
                assert!(a.offset.is_none());
                assert!(!a.relative);
                assert!(a.time.time.is_none() && a.time.yesterday == 0 && a.time.quick == 0);
            }
            _ => panic!("expected Retime"),
        }
    }

    /// da-jix52: the positional after the slug is a `-t` value in every
    /// form `-t` takes, and lands in `-t`'s own slot.
    #[test]
    fn retime_positional_after_the_slug_is_a_time() {
        for when in ["1040", "-5", "+5", "30", "-1h", "yesterday", "9:15am"] {
            match parse_argv(&argv(&["retime", "coffee:2024", when]))
                .unwrap()
                .command
            {
                Command::Retime(a) => {
                    assert_eq!(a.slug.as_deref(), Some("coffee:2024"), "{when}");
                    assert_eq!(a.time.time.as_deref(), Some(when));
                    let flag = parse_argv(&argv(&["retime", "coffee:2024", "-t", when])).unwrap();
                    let Command::Retime(flag) = flag.command else {
                        panic!("expected Retime")
                    };
                    assert_eq!(a.time, flag.time, "{when}");
                }
                _ => panic!("expected Retime"),
            }
        }
    }

    #[test]
    fn retime_unsigned_number_before_a_slug_is_the_slug() {
        // A short hid is the hid's first five characters, and about one in
        // three hundred is all digits (da-q1k4p): `retime 15437 -t 0930`
        // names entry 15437; it must not read 15437 as a time for `_LAST`.
        for (args, when) in [
            (&["retime", "15437", "-t", "0930"][..], Some("0930")),
            (&["retime", "15437"], None),
            (&["retime", "15437", "30"], Some("30")),
        ] {
            match parse_argv(&argv(args)).unwrap().command {
                Command::Retime(a) => {
                    assert_eq!(a.slug.as_deref(), Some("15437"), "{args:?}");
                    assert_eq!(a.time.time.as_deref(), when, "{args:?}");
                }
                _ => panic!("expected Retime"),
            }
        }
    }

    /// Alone, a signed positional is the time and the slug is `_LAST`.
    #[test]
    fn retime_signed_positional_alone_is_a_time() {
        for when in ["+30", "-5", "-1h"] {
            match parse_argv(&argv(&["retime", when])).unwrap().command {
                Command::Retime(a) => {
                    assert!(a.slug.is_none(), "{when}");
                    assert_eq!(a.time.time.as_deref(), Some(when));
                }
                _ => panic!("expected Retime"),
            }
        }
    }

    #[test]
    fn retime_r_flag_sets_relative_bit() {
        let cli = parse_argv(&argv(&["retime", "coffee:abc", "-r", "-t", "-5"])).unwrap();
        match cli.command {
            Command::Retime(a) => {
                assert!(a.relative);
                assert_eq!(a.time.time.as_deref(), Some("-5"));
            }
            _ => panic!("expected Retime"),
        }
    }

    #[test]
    fn retime_offset_conflicts_with_a_positional_time() {
        let err =
            parse_argv(&argv(&["retime", "coffee:abc", "5", "--offset", "PT5M"])).unwrap_err();
        let msg = format!("{err}");
        assert!(msg.contains("--offset is mutually exclusive"), "got: {msg}");
    }

    #[test]
    fn retime_offset_conflicts_with_time_args() {
        let err =
            parse_argv(&argv(&["retime", "coffee:abc", "--offset", "PT5M", "-r"])).unwrap_err();
        let msg = format!("{err}");
        assert!(msg.contains("--offset"), "got: {msg}");
    }

    /// da-1d0v2: `-T` takes the time away, so a flag placing it is refused.
    #[test]
    fn retime_no_timestamp_conflicts_with_placing_flags() {
        for extra in [
            &["-t", "0930"][..],
            &["-r"],
            &["-y"],
            &["-q"],
            &["-d", "-1"],
            &["-D"],
            &["-z", "+4"],
        ] {
            let mut args = vec!["retime", "coffee:abc", "-T"];
            args.extend_from_slice(extra);
            let msg = format!("{}", parse_argv(&argv(&args)).unwrap_err());
            assert!(
                msg.contains("-T/--no-timestamp removes the time"),
                "{extra:?} got: {msg}"
            );
        }
        assert!(parse_argv(&argv(&["retime", "coffee:abc", "-T"])).is_ok());
    }

    /// da-k5oa5: a positional time beside the time flags is not dropped: it
    /// is one more `-t` value, stacking as two `-t`s do. `-T` still refuses.
    #[test]
    fn retime_positional_time_composes_with_time_flags() {
        let cli = parse_argv(&argv(&["retime", "coffee:abc", "-5", "-t", "0930", "-y"])).unwrap();
        match cli.command {
            Command::Retime(a) => {
                assert_eq!(a.time.time.as_deref(), Some("0930"));
                assert_eq!(a.time.time_offsets, ["-5"]);
                assert_eq!(a.time.yesterday, 1);
            }
            _ => panic!("expected Retime"),
        }
        let msg = parse_argv(&argv(&["retime", "coffee:abc", "-5", "-T"]))
            .unwrap_err()
            .to_string();
        assert!(msg.contains("-T/--no-timestamp removes the time"), "{msg}");
    }

    #[test]
    fn retime_two_times_after_the_slug_errors() {
        let err = parse_argv(&argv(&["retime", "coffee:abc", "5", "10"])).unwrap_err();
        let msg = format!("{err}");
        assert!(
            msg.contains("unexpected positional after the time: '10'"),
            "got: {msg}"
        );
    }

    /// `conflicts` draws JSON for its listing alone (da-07594): typed on
    /// `resolve` it is refused, and from `DATUM_SHOW` it is ignored.
    #[test]
    fn conflicts_resolve_refuses_a_typed_json_and_ignores_the_fallback() {
        let list = parse_argv(&argv(&["conflicts", "--json"])).unwrap();
        assert!(matches!(
            list.command,
            Command::Conflicts(ConflictsCommand::List(a)) if a.show == Show::Json
        ));
        let resolve = ["conflicts", "resolve", "abc", "--use-a"];
        let typed = [&resolve[..], &["--json"]].concat();
        assert_eq!(
            parse_argv(&argv(&typed)).unwrap_err().to_string(),
            "Invalid argument: conflicts resolve: --show json is not a rendering \
             conflicts resolve has (it draws: default)"
        );
        let asked = parse_argv_showing(&argv(&resolve), Some(Show::Json)).unwrap();
        assert!(matches!(
            asked.command,
            Command::Conflicts(ConflictsCommand::Resolve(a)) if a.strategy.is_some()
        ));
    }

    /// da-nhnip: the error names the flag typed and what THAT flag accepts.
    #[test]
    fn strategy_and_conflict_errors_name_their_own_flag_and_values() {
        for (words, want) in [
            (
                &["update", "doc:z", "--strategy", "ignore", "foo=bar"][..],
                "invalid --strategy value: 'ignore' (expected update|merge|rekey|useOld|useNew|\
                 preferOld|preferNew|append)",
            ),
            (
                &["add", "doc", "--conflict", "xor", "foo=bar"][..],
                "invalid --conflict value: 'xor' (expected replace|update|merge|refuse|rekey)",
            ),
            (
                &["setup", "mood", "--key-conflict", "tag=bogus"][..],
                "--key-conflict expects KEY=replace|update|merge|refuse (KEY= clears it), \
                 got 'tag=bogus'",
            ),
        ] {
            let msg = format!("{}", parse_argv(&argv(words)).unwrap_err());
            assert!(msg.ends_with(want), "{words:?} got: {msg}");
        }
        assert!(parse_argv(&argv(&["add", "doc", "--conflict", "refuse"])).is_ok());
    }

    /// da-scdm3: merge is datum's merge and preferNew its own combine row,
    /// not merge; da-zd0vx: the six combineData rows vividn left out are refused.
    #[test]
    fn prefer_new_is_its_combine_and_the_rows_left_out_are_refused() {
        let strategy = |s| match parse_argv(&argv(&["update", "doc:z", "--strategy", s])) {
            Ok(Cli {
                command: Command::Update(a),
                ..
            }) => a.strategy,
            _ => None,
        };
        assert_eq!(strategy("merge"), Some(UpdateStrategyArg::Merge));
        assert_eq!(
            strategy("preferNew"),
            Some(UpdateStrategyArg::Combine(
                crate::combine::Combine::PREFER_B
            ))
        );
        for s in [
            "intersection",
            "removeConflicting",
            "xor",
            "prepend",
            "mergeSort",
            "appendSort",
        ] {
            assert_eq!(strategy(s), None, "{s}");
        }
    }

    #[test]
    fn view_list_flag_parses_without_name() {
        let cli = parse_argv(&argv(&["view", "--list"])).unwrap();
        match cli.command {
            Command::View(args) => {
                assert!(args.list);
                assert_eq!(args.name, "");
            }
            other => panic!("expected View, got {other:?}"),
        }
    }

    /// `sql` with no query, or two, says how to give one, `-` for stdin;
    /// a bad flag keeps its own error.
    #[test]
    fn sql_without_one_query_says_how_to_give_it() {
        for words in [&["sql"][..], &["sql", "SELECT 1", "SELECT 2"]] {
            let err = parse_argv(&argv(words)).unwrap_err().to_string();
            assert!(err.contains("sql takes one query"), "{words:?}: {err}");
            assert!(err.contains("`-` for stdin"), "{words:?}: {err}");
        }
        let err = parse_argv(&argv(&["sql", "SELECT 1", "-f", "yaml"]))
            .unwrap_err()
            .to_string();
        assert!(err.contains("--format"), "{err}");
        match parse_argv(&argv(&["sql", "-"])).unwrap().command {
            Command::View(a) => assert_eq!(a.sql.as_deref(), Some("-")),
            other => panic!("expected View, got {other:?}"),
        }
    }

    #[test]
    fn view_list_with_positional_errors() {
        let err = parse_argv(&argv(&["view", "--list", "stray"])).unwrap_err();
        let msg = format!("{err}");
        assert!(msg.contains("--list"), "got: {msg}");
    }

    #[test]
    fn view_without_name_or_list_errors() {
        let err = parse_argv(&argv(&["view"])).unwrap_err();
        let msg = format!("{err}");
        assert!(msg.contains("requires a name"), "got: {msg}");
    }

    /// da-8un1i: `sync` is a group, and a typed `--json` is refused by each
    /// subcommand that draws no document, by its own name, where it used to
    /// be dropped. `DATUM_SHOW=json` those still ignore.
    #[test]
    fn a_typed_json_is_refused_by_a_sync_subcommand_that_draws_none() {
        let words = |name: &str, args: &str| -> Vec<String> {
            let line = format!("{name} {args}");
            argv(&line.split_whitespace().collect::<Vec<_>>())
        };
        let debug = |cli: Result<Cli>| format!("{:?}", cli.unwrap().command);

        for (name, args) in [
            ("sync status", ""),
            ("sync chain list", ""),
            ("sync chain expel", "bob --unjoin"),
            ("sync admin list", ""),
            ("sync pipe apply", ""),
            ("sync diff", "bob"),
            ("sync refold", ""),
        ] {
            let typed = debug(parse_argv(&words(name, &format!("{args} --json"))));
            assert!(typed.contains("show: Json"), "{name}: {typed}");
            let env = debug(parse_argv_showing(&words(name, args), Some(Show::Json)));
            assert_eq!(env, typed, "{name}");
        }

        let dropped = [
            ("sync", ""),
            ("sync pause", ""),
            ("sync resume", ""),
            ("sync chain invite", ""),
            ("sync chain join", "ticket"),
            ("sync chain leave", ""),
            ("sync chain rename", "bob Bobby"),
            ("sync chain expel", "bob"),
            ("sync chain role", "bob reader"),
            ("sync chain ack", "bob"),
            ("sync chain rekey", ""),
            ("sync admin add", "key"),
            ("sync admin remove", "bob"),
            ("sync daemon install", ""),
            ("sync daemon uninstall", ""),
            ("sync daemon status", ""),
            ("sync daemon run", ""),
            ("sync pipe vector", ""),
            ("sync pipe ops", ""),
            ("sync pipe verify", ""),
            ("sync pipe digest", ""),
            ("sync pipe held", ""),
            ("sync run", ""),
            ("sync endpoint-key", ""),
            ("sync holds", ""),
            ("sync record-session", "ab"),
            ("sync handshake", "ab --label l --addr a"),
            ("sync new-invite", ""),
            ("sync approve", "link"),
            ("sync qr", "text"),
            ("sync account", ""),
        ];
        for (name, args) in dropped {
            let plain = debug(parse_argv(&words(name, args)));
            for flag in ["--json", "--show json", "--show=json"] {
                let err = parse_argv(&words(name, &format!("{args} {flag}"))).unwrap_err();
                assert_eq!(
                    err.to_string(),
                    format!(
                        "Invalid argument: {name}: --show json is not a rendering {name} has (it draws: default)"
                    ),
                );
            }
            // Typed anywhere on the line, the group's word included.
            let mut early = words(name, args);
            early.insert(1, "--json".into());
            assert!(parse_argv(&early).is_err(), "{name}");
            // The rendering it does have is not refused, and the env is ignored.
            let default = parse_argv(&words(name, &format!("{args} --show default")));
            assert_eq!(debug(default), plain, "{name}");
            let env = parse_argv_showing(&words(name, args), Some(Show::Json));
            assert_eq!(debug(env), plain, "{name}");
        }
    }

    /// da-a6p7v: so is it by every command with no place for it. `alias`,
    /// `db` and `setup` are groups as `sync` is, and `redo` carries the
    /// level `undo` does, where it had no arm and dropped it.
    #[test]
    fn a_typed_show_is_refused_by_any_command_with_no_place_for_it() {
        let parse = |line: &str| parse_argv(&argv(&line.split_whitespace().collect::<Vec<_>>()));
        let env = |line: &str| {
            let words = argv(&line.split_whitespace().collect::<Vec<_>>());
            format!(
                "{:?}",
                parse_argv_showing(&words, Some(Show::Json))
                    .unwrap()
                    .command
            )
        };
        let debug = |cli: Result<Cli>| format!("{:?}", cli.unwrap().command);

        for carried in [
            "alias list",
            "config show",
            "db restore f",
            "db backup --to d",
            "backup --to d",
            "backup --list d",
            "db backup --plan --every 1h --span 1d",
            "backup --to d --auto --dry-run",
            "undo",
            "redo",
            "revert a",
        ] {
            let typed = debug(parse(&format!("{carried} --json")));
            assert_ne!(typed, debug(parse(carried)), "{carried}");
            assert_eq!(env(carried), typed, "{carried}");
        }
        // `setup F` draws JSON with it, and a change echoes with it.
        for carried in ["setup x", "setup x --color red", "setup x --delete"] {
            let typed = debug(parse(&format!("{carried} --json")));
            assert_ne!(typed, debug(parse(carried)), "{carried}");
            assert_eq!(env(carried), typed, "{carried}");
        }

        for (name, args) in [
            ("alias set", "zz occur"),
            ("alias show", "zz"),
            ("alias remove", "zz"),
            ("db migrate", ""),
            ("db purge", ""),
            ("db backup", "f"),
            ("backup", "f"),
            ("backup", "--auto"),
            ("backup", "--to d --every 1h"),
            ("db migrate run", ""),
            ("db migrate status", ""),
            ("db migrate edit", ""),
            ("db v2import", "f"),
            ("setup", ""),
        ] {
            let plain = debug(parse(&format!("{name} {args}")));
            for show in ["json", "none"] {
                let err = parse(&format!("{name} {args} --show {show}")).unwrap_err();
                assert_eq!(
                    err.to_string(),
                    format!(
                        "Invalid argument: {name}: --show {show} is not a rendering {name} has (it draws: default)"
                    ),
                );
            }
            assert!(parse(&format!("{name} --json {args}")).is_err(), "{name}");
            // The rendering it does have is not refused, and the env is ignored.
            let default = parse(&format!("{name} {args} --show default"));
            assert_eq!(debug(default), plain, "{name}");
            assert_eq!(env(&format!("{name} {args}")), plain, "{name}");
        }
    }
}
