#![doc = include_str!("../README.md")]

//! Library view of the `datum` CLI — lets integration tests dispatch through
//! the full arg-parse → command-dispatch path without spawning a subprocess.
//!
//! Most functionality now lives in the sibling `datum-commands` crate.
//! `datum-cli` keeps the binary entry point and re-exports `datum-commands`
//! modules under their pre-R1 names so existing tests keep compiling.

pub use datum_commands::args;
pub use datum_commands::cmd;
pub use datum_commands::commands::check;
pub use datum_commands::config;
pub use datum_commands::render as output;

#[cfg(feature = "native")]
pub mod repl;

use anyhow::Result;
pub(crate) use datum_commands::cmd::{only_reads, writes_nothing};
use datum_commands::commands;
use datum_core::db::Db;
use datum_parse::cli::MetaCommand;
use datum_parse::{help, ParseError};

use crate::args::{
    AliasCommand, BackupRotationArgs, Cli, Command, ConflictsCommand, DbCommand, InfoArgs,
    Invocation, KitCommand, RotationAction, SpecCommand, SyncCommand,
};

/// `datum <major>.<minor>.<height>-beta (<sha7>)`, from git at build time (da-5172a,
/// da-cv118, `build.rs`).
pub const VERSION_BANNER: &str = concat!("datum ", env!("DATUM_BUILD"));

/// If `e` is one of the "clean stdout print" parse errors
/// (help/version/man requested), render it to stdout and return
/// `Some(Ok(()))`. Otherwise return `None` — the caller should
/// propagate the original error (or apply its own fallbacks first).
///
/// The set itself lives in `datum_parse::help::special_output`, which is
/// where the web runner reaches it too (da-e0m6) — so `run`, `repl::run_line`
/// and the browser all honour exactly the same contract. `help NAME` for a
/// name only `db` defines, an alias or a kit command, is answered from it
/// first (da-3odno). A help page, text or `--json`, is fitted to the width
/// it was given, `$COLUMNS` or the terminal's (da-nt53d, da-nrjze).
pub fn render_parse_special(e: &ParseError, db: Option<&datum_core::db::Db>) -> Option<Result<()>> {
    let width = output::term_layout::given_cols(20);
    if let (Some(name), Some(db)) = (commands::help::asks_the_db(e), db) {
        match commands::help::page(name, db) {
            Ok(Some(text)) => {
                let text = match width {
                    Some(width) => help::fit(&text, width),
                    None => text,
                };
                match e {
                    ParseError::GrammarRequested(_) => print!("{}", help::render_page_json(&text)),
                    _ => print!("{text}"),
                }
                return Some(Ok(()));
            }
            Ok(None) => {}
            Err(e) => return Some(Err(e)),
        }
    }
    print!("{}", help::special_output(e, VERSION_BANNER, width)?);
    Some(Ok(()))
}

/// A command copied from `help`'s examples starts with `datum`, which in
/// datum.day's input bar or the REPL, or doubled in a shell, is one too many
/// (da-5c2lq, da-lszdo). Only when `datum` is still unknown after alias
/// expansion, so an alias named `datum` keeps working. `rest` is what
/// follows it.
pub fn leading_datum(e: &ParseError, rest: &str) -> Option<String> {
    if !matches!(e, ParseError::InvalidArg(m) if m == "unknown subcommand: 'datum'") {
        return None;
    }
    Some(match rest {
        "" => "leave off `datum`: type a command, or `help`".to_string(),
        rest => format!("leave off `datum`: `{rest}`"),
    })
}

/// The first word of a line naming no command but a state some field
/// archived (da-z6g2s): its alias went with it, and the refusal says why
/// and how to bring it back.
pub fn archived_state(e: &ParseError, db: &datum_core::db::Db) -> Option<String> {
    let word = unknown_command(e)?;
    let fields = db.fields_archiving(word).ok()?;
    let quoted = |w: &str| datum_parse::alias::shell_join(&[w.to_string()]);
    let back = format!("--add-state {}", quoted(word));
    match fields.as_slice() {
        [] => None,
        [field] => Some(format!(
            "'{word}' is an archived state of '{field}': `datum setup {} {back}` brings it back",
            quoted(field)
        )),
        _ => Some(format!(
            "'{word}' is an archived state of '{}': `datum setup <FIELD> {back}` brings it back to one",
            fields.join("', '")
        )),
    }
}

/// The first word no level resolves (da-1h170): it says so, offers the
/// words near it among the commands and `db`'s fields, states and aliases,
/// and `setup` to begin tracking it. Only this path reads them, so a word
/// that resolves pays nothing.
pub fn unknown_word(e: &ParseError, db: Option<&datum_core::db::Db>) -> Option<String> {
    let word = unknown_command(e)?;
    let words = db.and_then(|db| db.first_words().ok()).unwrap_or_default();
    let commands = datum_parse::alias::KNOWN_SUBCOMMANDS.iter().copied();
    let near =
        datum_parse::near::near_misses(word, commands.chain(words.iter().map(String::as_str)));
    let mut hint = format!("'{word}' is no command, field, state or hid.");
    if let Some((last, rest)) = near.split_last() {
        let tick = |w: &String| format!("`{w}`");
        let rest: Vec<_> = rest.iter().map(tick).collect();
        let list = match rest.is_empty() {
            true => tick(last),
            false => format!("{} or {}", rest.join(", "), tick(last)),
        };
        hint.push_str(&format!(" Did you mean {list}?"));
    }
    if datum_parse::field_name::check(word).is_ok() {
        let quoted = datum_parse::alias::shell_join(&[word.to_string()]);
        hint.push_str(&format!(" To track it: `datum setup {quoted}`"));
    }
    Some(hint)
}

/// The word of an «unknown subcommand» refusal.
fn unknown_command(e: &ParseError) -> Option<&str> {
    let ParseError::InvalidArg(m) = e else {
        return None;
    };
    m.strip_prefix("unknown subcommand: '")?.strip_suffix('\'')
}

/// Drive a captured `argv` through the same path the `datum` binary
/// uses for `datum <subcommand>` invocations. Carved out of `main.rs`
/// so the bin-smoke E2E gate (`tests/e2e_bin_smoke.rs`, da-1wat) can
/// exercise the actual binary entry path in-process — no subprocess
/// spawn, no parallel "tests-only" dispatch path.
///
/// Does **not** route through the REPL — callers handle the empty-argv
/// case themselves.
pub fn run(argv: Vec<String>) -> Result<()> {
    let _ = datum_core::BUILD.set(env!("DATUM_BUILD"));
    // Before any open: a drain or a snapshot signs ops ahead of `dispatch`,
    // and with no client yet `sync::endpoint` would mint this copy a new
    // key (da-9q3fr).
    datum_core::db::set_client_source(|| config::client_id().ok());
    datum_core::db::set_device_source(|| config::device_key().ok());
    // Shell completion's hidden reader (da-bu09u): before any parse or db
    // open, and it never fails — a TAB must not print an error. Global
    // options may stand before it (da-ejoes).
    if let Some(at) = commands::complete::position(&argv) {
        commands::complete::run(&argv[1..at], &argv[at + 1..]);
        return Ok(());
    }
    // Clear the dedup-no-op flag so it reflects only this invocation
    // (da-9sfm). `main` reads it after a clean run to choose exit code 11.
    args::reset_duplicate_noop();
    let mut parsed = args::parse_invocation_opening(argv.clone());
    if (0..argv.len()).any(dry_run_flag(&argv)) {
        match parsed {
            // Its own dry run, but of a database not there yet, which no
            // dry run makes. A line of several runs whole on a copy.
            Ok((Invocation::Single(cli), opened)) if dry_runs_itself(&cli.command) => {
                let new = missing(cli.db.as_deref()).is_some() && dry_runs_on_a_copy(&cli.command);
                if new {
                    return dry_run(&argv, Invocation::Single(cli), None);
                }
                parsed = Ok((Invocation::Single(cli), opened));
            }
            // A dry run asked of a line that does not parse without the flag
            // says why it does not: it never runs that line for real.
            _ => match args::parse_invocation_opening(without_dry_run(&argv)) {
                // `script`'s and `import`'s dry runs are their own, wherever
                // the flag stands.
                Ok((Invocation::Single(mut cli), opened))
                    if matches!(cli.command, Command::Script(_) | Command::Import(_)) =>
                {
                    match &mut cli.command {
                        Command::Script(a) => a.dry_run = true,
                        Command::Import(a) => a.dry_run = true,
                        _ => {}
                    }
                    parsed = Ok((Invocation::Single(cli), opened));
                }
                Ok((invocation, opened)) => {
                    drop(parsed);
                    return dry_run(&argv, invocation, opened.as_ref());
                }
                Err(e) => parsed = Err(e),
            },
        }
    }
    let (invocation, opened) = match parsed {
        Ok(parsed) => parsed,
        Err(e) => {
            // Propagate `--help` / `--version` / `--man` as a clean stdout print.
            if let Some(pe) = e.downcast_ref::<ParseError>() {
                // A second open: the parse's own died inside it. Only a help
                // request for a name no table knows pays it, and the first
                // open already migrated.
                let db =
                    commands::help::asks_the_db(pe).and_then(|_| args::open_existing_db(&argv));
                if let Some(result) = render_parse_special(pe, db.as_ref()) {
                    return result;
                }
                let unknown = unknown_command(pe).is_some();
                if unknown {
                    if let Some(()) = try_kit_level2_dispatch()? {
                        return Ok(());
                    }
                }
                let db = unknown.then(|| args::open_existing_db(&argv)).flatten();
                if let Some(hint) = db.as_ref().and_then(|db| archived_state(pe, db)) {
                    anyhow::bail!(hint);
                }
                let after = argv
                    .iter()
                    .enumerate()
                    .skip(1)
                    .find(|(i, w)| {
                        *w == "datum" && !matches!(argv[i - 1].as_str(), "--db" | "--color")
                    })
                    .map_or(&argv[..0], |(i, _)| &argv[i + 1..]);
                if let Some(hint) = leading_datum(pe, &datum_parse::alias::shell_join(after)) {
                    anyhow::bail!(hint);
                }
                if let Some(hint) = unknown_word(pe, db.as_ref()) {
                    anyhow::bail!(hint);
                }
            }
            return Err(e);
        }
    };

    // A list in `--db` is the backup timers' alone yet (da-bw7ur).
    for cli in sides(&invocation) {
        if !matches!(cli.command, Command::Db(DbCommand::BackupDaemon(_))) {
            config::one_db(cli.db.as_deref())?;
        }
    }

    let result = match invocation {
        Invocation::Single(cli) => dispatch_single(cli, opened),
        Invocation::Multi { .. } => dispatch_multi(invocation, opened),
    };
    // Parsed again: the first parse was moved into its dispatch, and `Cli`
    // is not `Clone`. Same argv, against the same file; an alias a drain
    // landed in between resolves as it would for the next command.
    if let Some(Locked(path)) = result.as_ref().err().and_then(|e| e.downcast_ref()) {
        return queue(path, args::parse_invocation(argv)?);
    }
    result
}

/// The commands of `invocation`, one a side.
pub(crate) fn sides(invocation: &Invocation) -> &[Cli] {
    match invocation {
        Invocation::Single(cli) => std::slice::from_ref(cli),
        Invocation::Multi { sides, .. } => sides,
    }
}

/// `--dry-run`, or its spelling `--dryrun`, before any `--`.
pub(crate) fn dry_run_flag(argv: &[String]) -> impl Fn(usize) -> bool + '_ {
    let end = argv.iter().position(|a| a == "--").unwrap_or(argv.len());
    move |i| i < end && matches!(argv[i].as_str(), "--dry-run" | "--dryrun")
}

/// `argv` without its `--dry-run`: the line of a command that does not run
/// a dry run itself, which [`dry_run`] runs (da-7r1v4).
pub(crate) fn without_dry_run(argv: &[String]) -> Vec<String> {
    let flag = dry_run_flag(argv);
    let rest = (0..argv.len()).filter(|i| !flag(*i));
    rest.map(|i| argv[i].clone()).collect()
}

/// Was `command` parsed with a `--dry-run` of its own, which it runs as it
/// always has: the log commands, `update`, `delete`, `redo`, `rename`, `kit
/// install`, `db restore`, `db v2import`, `backup`'s rotation, `sync chain
/// leave` and `sync refold`.
pub(crate) fn dry_runs_itself(command: &Command) -> bool {
    match command {
        Command::Occur(a)
        | Command::Start(a)
        | Command::Stop(a)
        | Command::Switch(a)
        | Command::Add(a)
        | Command::Note(a)
        | Command::AllDay(a) => a.dry_run,
        Command::Update(a) | Command::Merge(a) | Command::Rekey(a) => a.dry_run,
        Command::Delete(a) => a.dry_run,
        Command::Redo(a) => a.dry_run,
        Command::Rename(a) => a.dry_run,
        Command::Script(a) => a.dry_run,
        // Each line is the base command's, its `--dry-run` with it.
        Command::Readline(_) => true,
        Command::Import(a) => a.dry_run,
        Command::Kit(KitCommand::Install(a)) => a.dry_run,
        Command::Db(DbCommand::Restore(a)) => a.dry_run,
        Command::Db(DbCommand::V2import(a)) => a.dry_run,
        Command::Db(DbCommand::BackupRotation(a)) => {
            matches!(a.action, RotationAction::Plan { .. })
        }
        Command::Sync(c) => sync_dry_runs_itself(c),
        _ => false,
    }
}

/// `sync chain leave` and `sync refold`, `--as` an endpoint or not: datum.day's
/// store asks `sync --as <ENDPOINT> chain leave --alone --dry-run` before a join.
fn sync_dry_runs_itself(command: &SyncCommand) -> bool {
    match command {
        SyncCommand::Leave { dry_run, .. } | SyncCommand::Refold { dry_run, .. } => *dry_run,
        SyncCommand::As(_, inner) => sync_dry_runs_itself(inner),
        _ => false,
    }
}

/// Does `command` change only what the database holds? Then its dry run is
/// the command itself, run on a copy of the database in memory. The help
/// pages that say so are `DRY_RUNS_ON_A_COPY` in `datum-parse`'s
/// `help/render.rs`: a command added here is added there.
fn dry_runs_on_a_copy(command: &Command) -> bool {
    match command {
        Command::Spec(c) => matches!(c, SpecCommand::Set(_) | SpecCommand::Delete { .. }),
        Command::Alias(c) => matches!(c, AliasCommand::Set { .. } | AliasCommand::Remove { .. }),
        Command::Kit(c) => matches!(c, KitCommand::Uninstall(_)),
        Command::Conflicts(c) => matches!(c, ConflictsCommand::Resolve(_)),
        Command::Meta(c) => matches!(c, MetaCommand::Add { .. }),
        Command::Check(a) => a.fix,
        Command::Db(DbCommand::Config(a)) => a.value.is_some(),
        Command::Db(DbCommand::Attachment(hash)) => hash.is_none(),
        Command::Db(DbCommand::OpsImport(_)) => true,
        // `--user` keeps this install's username, outside the database.
        Command::Sync(SyncCommand::Rename { user, .. }) => user.is_none(),
        Command::Sync(c) => matches!(
            c,
            SyncCommand::Pause
                | SyncCommand::Resume
                | SyncCommand::Relay { set: Some(_) }
                | SyncCommand::Pin { .. }
                | SyncCommand::Ack { .. }
                | SyncCommand::Rekey
                | SyncCommand::Admin { .. }
        ),
        c => {
            matches!(
                c,
                Command::Reparse(_) | Command::FollowZone | Command::Import(_)
            ) || changes_entries(c)
        }
    }
}

/// The words of `argv` naming its command: the first, and the second where
/// it is one of the first's subcommands.
fn command_words(argv: &[String]) -> String {
    let (argv, _) = config::split_off_global_db_flag(argv.to_vec());
    let (argv, _) = config::split_off_global_color_flag(argv);
    let flag = dry_run_flag(&argv);
    let mut words = (1..argv.len()).filter(|i| !flag(*i)).map(|i| &argv[i]);
    let first = words.next().map_or("", String::as_str);
    match (help::find_command(first), words.next()) {
        (Some((spec, _)), Some(sub)) if spec.subcommands.iter().any(|s| s.name == sub) => {
            format!("{first} {sub}")
        }
        _ => first.to_string(),
    }
}

/// Run `invocation`, which `argv` asked for a dry run of, on a copy in
/// memory of the database `db`, or of a new one where there is none, with
/// DRYRUN for its every action word: it parses, resolves and prints as the
/// real run would, and what it writes is written nowhere (da-7r1v4).
pub(crate) fn dry_run(argv: &[String], invocation: Invocation, db: Option<&Db>) -> Result<()> {
    for (i, cli) in sides(&invocation).iter().enumerate() {
        // A line of several is refused by the side's name, not its first.
        let words = || match &invocation {
            Invocation::Multi { side_argvs, .. } => command_words(&side_argvs[i]),
            Invocation::Single(_) => command_words(argv),
        };
        if writes_nothing(&cli.command) {
            anyhow::bail!("nothing to dry-run: {} writes nothing", words());
        }
        if !dry_runs_on_a_copy(&cli.command) {
            anyhow::bail!(
                "{} has no --dry-run: it changes what is outside the database (a file, a timer, the network)",
                words()
            );
        }
    }
    let _color = sides(&invocation)
        .first()
        .and_then(|c| c.color)
        .map(output::colors::ColorOverride::set);
    // None opened: a database not there yet is a fresh one, and one there
    // that would not open fails as the real run does.
    let named = sides(&invocation).first().and_then(|c| c.db.clone());
    let copy = match (db, missing(named.as_deref())) {
        (Some(db), _) => db.copy_in_memory()?,
        (None, Some(_)) => Db::open_in_memory()?,
        (None, None) => {
            // Opened as the alias pass opens it, saying why it would not.
            let path = config::resolve_db(named.as_deref())?.path;
            let at = path.to_string_lossy();
            match Db::writable(&path) {
                true => Db::open(&at)?,
                false => Db::open_to_read(&at)?,
            }
            .copy_in_memory()?
        }
    };
    let own = sides(&invocation)
        .iter()
        .all(|c| dry_runs_itself(&c.command));
    if own {
        return cmd::dispatch_on_copy(invocation, &copy);
    }
    {
        let _dry = output::Queued::dry_run();
        cmd::dispatch_on_copy(invocation, &copy)?;
    }
    eprintln!("[dry-run] nothing written");
    Ok(())
}

/// Exit code for a duplicate / "already have this" outcome. Matches datum v2
/// (`reference/datum-v2/src/index.ts`, `process.exit(11)` on `DocExistsError`)
/// so idempotent loggers can treat a re-log as a benign skip:
///
/// ```sh
/// datum occur coffee ; [ $? -eq 11 ] && echo "already logged, skipping"
/// ```
///
/// Fires for both flavours of duplicate:
///   * a content-identical re-log (deduped to `EXISTS`, surfaced via the
///     `took_duplicate_noop` side-signal — a *successful* no-op, not an error)
///   * a slug collision with conflicting data (a `DatumError::Duplicate` error)
///
/// Kept to this single distinct code — exit-code sprawl is its own footgun.
pub const EXIT_DUPLICATE: i32 = 11;

/// Exit code when the reader of stdout goes away (`datum tail | head -1`):
/// 128 + SIGPIPE, what a shell reports for any unix tool killed that way.
pub const EXIT_BROKEN_PIPE: i32 = 141;

/// Exit code when a question went unanswered (da-jytnl): no answer on stdin,
/// and no default to take. The question is already on stderr; datum.day shows
/// it and runs the line again with the answer on stdin (`commands::question`).
pub const EXIT_UNANSWERED: i32 = 12;

/// `sync restore` accepted its code, but no device of the chain answered:
/// nothing synced yet, which its last line says (da_48bxi54r).
pub const EXIT_NOT_SYNCED: i32 = 13;

/// The exit code of a command that ended in `result`, its error printed: the
/// binary's, and each of datum.day's commands' ([`reactor`]).
pub fn exit_code(result: Result<()>) -> i32 {
    for (index, why) in datum_core::db::take_dropped_kit_indexes() {
        eprintln!("warning: kit index {index} refused a write ({why}): dropped, and the write landed; `datum check` names it until the kit is fixed or uninstalled");
    }
    match result {
        Ok(()) if args::took_duplicate_noop() => EXIT_DUPLICATE,
        Ok(()) => 0,
        Err(e) if e.chain().any(|c| c.is::<commands::question::Unanswered>()) => {
            eprintln!();
            EXIT_UNANSWERED
        }
        Err(e) if e.chain().any(|c| c.is::<commands::sync_agent::NotSynced>()) => EXIT_NOT_SYNCED,
        Err(e) => {
            // Mirror anyhow's default `main`: print the full error chain,
            // a value it quotes drawn visibly (da-0z8cb).
            eprintln!("Error: {}", datum_core::visible::visible(&format!("{e:?}")));
            // A `Duplicate` (slug collision) gets the distinct, scriptable
            // code; everything else is a generic failure. The whole source
            // chain, so a wrapped (`.context()`'d) `Duplicate` still maps.
            let duplicate = e.chain().any(|cause| {
                matches!(
                    cause.downcast_ref::<datum_core::error::DatumError>(),
                    Some(datum_core::error::DatumError::Duplicate(_))
                )
            });
            if duplicate {
                EXIT_DUPLICATE
            } else {
                1
            }
        }
    }
}

/// datum.day's entry (da-jm4sv): the CLI built as a WASI reactor
/// (`web/scripts/build-cli-wasm.mjs`), one instance in the database worker
/// that runs command after command (`web/src/lib/cli.ts`), where each was a
/// process of its own. Each call is one: the worker sets its argv, env,
/// stdin, stdout, stderr and wall clock before it, and this runs it as `main`
/// does and returns its exit code.
///
/// What a process left behind it at exit is put down here: the env is read
/// again, stdout flushed and stdin read to its end, so no buffered line of one
/// command reaches the next. The database files named by `DATUM_KEEP_OPEN`
/// (a comma-separated list of paths, removed from the env) keep their
/// connection between calls ([`datum_core::db::keep_open`]), so a command
/// finds SQLite's cache as the last one left it. A trap ends the instance,
/// and the worker starts another.
#[cfg(target_os = "wasi")]
pub mod reactor {
    use std::io::Write;

    extern "C" {
        /// wasi-libc's: the env is read from the host again at its next use.
        fn __wasilibc_deinitialize_environ();
    }

    /// Run the command the worker set up; its exit code.
    #[no_mangle]
    pub extern "C" fn datum_line() -> i32 {
        // SAFETY: one thread, and no reference into the env is held across it.
        unsafe { __wasilibc_deinitialize_environ() };
        let keep = std::env::var("DATUM_KEEP_OPEN").unwrap_or_default();
        // SAFETY: one thread.
        unsafe { std::env::remove_var("DATUM_KEEP_OPEN") };
        let keep: Vec<String> = keep
            .split(',')
            .filter(|p| !p.is_empty())
            .map(String::from)
            .collect();
        datum_core::db::keep_open(&keep);
        datum_core::db::forget_invocation();
        let code = super::exit_code(super::run(std::env::args().collect()));
        let _ = std::io::stdout().flush();
        let _ = std::io::copy(&mut std::io::stdin().lock(), &mut std::io::sink());
        code
    }
}

/// A command that writes, finding the database's write lock held and
/// having written nothing (da-9q3fr): [`run`] spools it instead.
#[derive(Debug)]
pub(crate) struct Locked(String);

impl std::fmt::Display for Locked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: database is locked", self.0)
    }
}

impl std::error::Error for Locked {}

/// How long a command that writes waits for the lock before it spools: past
/// a sync apply's 500 ms chunk and its pause (`APPLY_HOLD`, da-2ejbs), so a
/// write beside one lands as before, and within a second to QUEUED.
const SPOOL_AFTER: std::time::Duration = std::time::Duration::from_millis(750);

/// Does `command` change entries, and so spool when it can't write? Every
/// command that does, but sync's, `db`'s and `config`'s, which act on the
/// file, the network or a device rather than on what it holds, and `kit`'s,
/// whose indices are DDL no op carries. None in the browser, whose database
/// is one process's at a time. Nor a [`claims`] command.
fn spools(command: &Command) -> bool {
    !cfg!(target_family = "wasm") && !claims(command) && changes_entries(command)
}

/// The commands that change entries, in any build: [`spools`]' and the
/// [`claims`].
fn changes_entries(command: &Command) -> bool {
    matches!(
        command,
        Command::Occur(_)
            | Command::Start(_)
            | Command::Stop(_)
            | Command::Switch(_)
            | Command::Add(_)
            | Command::Note(_)
            | Command::AllDay(_)
            | Command::Delete(_)
            | Command::Undo(_)
            | Command::Redo(_)
            | Command::Revert(_)
            | Command::Edit(_)
            | Command::Update(_)
            | Command::Merge(_)
            | Command::Rekey(_)
            | Command::Retime(_)
            | Command::Rename(_)
            | Command::Spec(_)
            | Command::Alias(_)
            | Command::Conflicts(_)
            | Command::Track(_)
            | Command::Ignore(_)
            | Command::Attend(_)
            | Command::Finish(_)
            | Command::Flag(_)
    )
}

/// Is `command` a `-L` claim (da-ovnf9), or a switch that edits its field's
/// states (`+=`, `-=`, `_0`, da-9eh7d)? Either holds only against the
/// database as it is when it lands, so it is never queued: it waits for the
/// lock, and refuses while changes queued before it have not landed.
fn claims(command: &Command) -> bool {
    matches!(
        command,
        Command::Occur(a)
            | Command::Start(a)
            | Command::Stop(a)
            | Command::Switch(a)
            | Command::Add(a)
            | Command::Note(a)
            | Command::AllDay(a) if a.ensure_last_state
    ) || matches!(command, Command::Switch(a) if edits_states(&a.rest))
}

/// A word of a switch line that edits the states: a `+=` or `-=` key, or a
/// state holding `_0`. A word it misreads only waits for the lock.
fn edits_states(rest: &[String]) -> bool {
    rest.iter().any(|w| {
        let state = w
            .strip_prefix("state=")
            .or(datum_parse::input::split_key_value(w)
                .is_none()
                .then_some(w.as_str()));
        w.starts_with("+=")
            || w.starts_with("-=")
            || state.is_some_and(|s| s.split(',').any(|p| p == "_0"))
    })
}

/// Refuse a [`claims`] command while changes queued before it wait.
fn claim_behind_queue(db: &datum_core::db::Db, path: &str, command: &Command) -> Result<()> {
    if claims(command) && db.spool_waiting() {
        anyhow::bail!(
            "changes queued in {path}.spool have not landed, and this line reads its field's state where it lands; try again"
        );
    }
    Ok(())
}

/// Does `command` only read the database? Then one that is not there is an
/// error, and only a write makes it (da-oo6tr). The browser's database is
/// made by the page.
fn reads(command: &Command) -> bool {
    !cfg!(target_family = "wasm") && only_reads(command)
}

/// Does a command that [`reads`] the database at `path` open it read-only
/// (da-uxfj3)? Where this process cannot write it or its directory: a
/// reader then writes nothing anywhere, not even a `-wal`. Its owner's reads
/// open it as a write does, so they land what is spooled and keep the schema
/// current and `stats`' cache filled. `check --fix` writes what it finds.
/// `datum sql` opens read-only whoever runs it: SQLite then refuses a write
/// whatever got past the guards in `execute_read_only` (da_i4hv6ky9).
fn reader(path: &str, command: &Command) -> bool {
    reads(command)
        && !matches!(command, Command::Check(a) if a.fix)
        && (matches!(command, Command::View(a) if a.sql.is_some())
            || !datum_core::db::Db::writable(std::path::Path::new(path)))
}

/// Does `command` watch? A watch opens the database again as it changes
/// (da-xwde8), so the first handle's file changing is no cause of its end.
fn watches(command: &Command) -> bool {
    match command {
        Command::Dayview(a) => a.watch,
        Command::Nowview(a) => a.watch,
        Command::View(a) => a.watch,
        _ => false,
    }
}

/// `result`, failed if the file a read-only `db` read changed meanwhile:
/// a failure of its own is kept, as the change may or may not be its cause.
fn whole(result: Result<()>, db: &datum_core::db::Db) -> Result<()> {
    if !db.changed_while_read() {
        return result;
    }
    let changed = "the database changed while this command read it, so what it printed may hold half of a write: run it again";
    match result {
        Ok(()) => Err(anyhow::anyhow!(changed)),
        Err(e) => Err(e.context(changed)),
    }
}

/// Refuse a read of a database that does not exist, before anything is made.
fn refuse_missing(db: Option<&str>) -> Result<()> {
    match missing(db) {
        Some(path) => anyhow::bail!(
            "no database at {}: a read does not create one, the first write does (e.g. `datum moment <field>`)",
            path.display()
        ),
        None => Ok(()),
    }
}

/// Where the database `db` names would be, when no file is there.
fn missing(db: Option<&str>) -> Option<std::path::PathBuf> {
    config::locate_db(db).ok().filter(|path| !path.exists())
}

/// Does `command` ask its person about an entry it found, and so run on a
/// snapshot (`ask_first`)? `edit` always (its editor), and a change to `_LAST`
/// named by default (the stale-`_LAST` question). This is not every command
/// that may ask (`commands::question`): one that asks only sometimes, a log,
/// asks before its transaction opens, holds no lock while a person reads, and
/// must not pay a snapshot on every run.
fn asks(command: &Command) -> bool {
    match command {
        Command::Edit(_) => true,
        // `update_core::parse_update_payload`'s rule: no bare token, `_LAST`.
        Command::Update(a) | Command::Merge(a) | Command::Rekey(a) => a
            .id_or_slug
            .iter()
            .chain(&a.rest)
            .all(|t| datum_parse::input::split_key_value(t).is_some()),
        Command::Retime(a) => a.slug.is_none(),
        _ => false,
    }
}

/// Run a command that may ask its person on a snapshot from the start
/// (vividn, 2026-10-15: «it shouldn't rerun anything. It should just write the
/// database at the right spot»): what it asks is about the entry it finds,
/// and what it signs is that answer, computed once. Its ops land as a
/// drain lands a line, now when the lock is free, and else at the next
/// drain, so a change made meanwhile to the same entry by another copy is
/// a sync conflict (da-9q3fr). A snapshot costs ~1 ms per MB copied, which a
/// command waiting on a person can spend and a log cannot.
///
/// Its receipt says QUEUED when a log's would (da-zwvok): the lock held past
/// [`SPOOL_AFTER`], or changes queued ahead of it, checked before it runs, as
/// it prints before it lands. A lock let go meanwhile reads QUEUED for a
/// change that lands at once, the side that claims no write before it is made.
fn ask_first(path: &str, cli: Cli) -> Result<()> {
    let db = datum_core::db::Db::open(path);
    let queues = db
        .as_ref()
        .map_or(true, |db| ready_to_write(db, path, true).is_err());
    let _queued = queues.then(output::Queued::hold);
    let (snapshot, spool) = datum_core::db::Db::spool_open(path)?;
    snapshot_notes(path, &spool);
    let (signed, ran) = spooled(&snapshot, spool, || cmd::dispatch(cli, &snapshot))?;
    if signed
        && db
            .as_ref()
            .map_or(true, |db| db.drain_spool().is_err() || db.spool_waiting())
    {
        eprintln!("note: the database is locked: this change is queued in {path}.spool and lands at the next command");
    }
    ran
}

/// The database the alias pass `opened`, where it is `path` opened as the
/// dispatch would open it, writer or `read_only`: a process opens its file
/// once (da-z75fs). Any other is closed here, before the dispatch's open.
fn reuse(opened: Option<Db>, path: &str, read_only: bool) -> Option<Db> {
    opened.filter(|db| db.path() == Some(std::path::Path::new(path)) && db.read_only() == read_only)
}

/// Open `path` for a command that only reads it, read-only.
fn open_to_read(path: &str, opened: Option<Db>) -> Result<Db> {
    match reuse(opened, path, true) {
        Some(db) => Ok(db),
        None => Ok(Db::open_to_read(path)?),
    }
}

/// Open `path` for `run` to write, landing what is spooled beside it, or
/// say [`Locked`] when `spools` and another holds the write lock.
fn open_to_write(path: &str, spools: bool, opened: Option<Db>) -> Result<Db> {
    let db = match reuse(opened, path, false) {
        Some(db) => db,
        None => {
            let db = match Db::open(path) {
                Err(e) if spools && datum_core::db::busy(&e) => {
                    return Err(Locked(path.into()).into())
                }
                r => r?,
            };
            datum_commands::announce_migration(&db);
            db
        }
    };
    ready_to_write(&db, path, spools)?;
    Ok(db)
}

/// Land what is spooled beside `db`, at `path`, and say [`Locked`] when
/// `spools` and a write now would not land.
pub(crate) fn ready_to_write(db: &datum_core::db::Db, path: &str, spools: bool) -> Result<()> {
    #[cfg(not(target_family = "wasm"))]
    {
        let stuck = match db.drain_spool() {
            Ok(d) => {
                if d.landed > 0 {
                    eprintln!("note: {} queued change(s) written", d.landed);
                }
                if d.wiped > 0 {
                    eprintln!(
                        "note: dropped {} queued change(s) made before the sync chain's purge",
                        d.wiped
                    );
                }
                set_aside(path, &d.set_aside);
                d.stuck
            }
            Err(e) => Some(e),
        };
        if let Some(e) = stuck {
            eprintln!(
                "⚠ the changes queued in {path}.spool cannot land: {e} — `datum check spool` shows them"
            );
        }
    }
    // Behind changes still queued (a drain stepped aside, or a line waits),
    // a write queues too: this copy's changes land in the order they were
    // made, and its ops in that order (da-9q3fr).
    if spools && (db.spool_waiting() || !db.can_write(SPOOL_AFTER)?) {
        return Err(Locked(path.into()).into());
    }
    Ok(())
}

/// Run `invocation` on `db`, open at `path`, as a command of its own runs
/// (da-3j6g7): a REPL line. What is spooled lands first, one that may ask
/// its person runs on a snapshot from the start, and a write the lock
/// refuses is [`Locked`], for the caller to [`queue`].
#[cfg(feature = "native")]
pub(crate) fn run_on(db: &datum_core::db::Db, path: &str, invocation: Invocation) -> Result<()> {
    let (spools, color) = match &invocation {
        Invocation::Multi { sides, .. } => (
            sides.iter().any(|c| spools(&c.command)),
            sides.first().and_then(|c| c.color),
        ),
        Invocation::Single(c) => (spools(&c.command), c.color),
    };
    // A line's `--color` is that line's, as a run's is the run's (da-3f9nl).
    let _color = color.map(output::colors::ColorOverride::set);
    let invocation = match invocation {
        Invocation::Single(cli) if spools && asks(&cli.command) => return ask_first(path, cli),
        i => i,
    };
    ready_to_write(db, path, spools)?;
    if let Invocation::Single(cli) = &invocation {
        claim_behind_queue(db, path, &cli.command)?;
    }
    let before = db.conn().total_changes();
    locked_out(
        cmd::dispatch_invocation(invocation, db),
        db,
        before,
        spools,
        path,
    )
}

/// Say where each line queued beside `path` that could not be read was set
/// aside (da-29om3).
fn set_aside(path: &str, to: &[std::path::PathBuf]) {
    for p in to {
        eprintln!(
            "warning: a change queued in {path}.spool could not be read: set aside in {}",
            p.display()
        );
    }
}

/// Say what the snapshot of `path` a command runs on could not take from
/// the spool: lines set aside, and the queued changes it stops short of.
fn snapshot_notes(path: &str, spool: &datum_core::db::Spool) {
    set_aside(path, spool.set_aside());
    if let Some(e) = spool.short() {
        eprintln!("warning: this command ran without some changes queued in {path}.spool: {e}");
    }
}

/// Whether `result`, of a command that `spools` and changed nothing on
/// `db` since `before`, failed for the lock: then it is [`Locked`] too.
fn locked_out(
    result: Result<()>,
    db: &datum_core::db::Db,
    before: u64,
    spools: bool,
    path: &str,
) -> Result<()> {
    match result {
        Err(e)
            if spools
                && db.conn().total_changes() == before
                && e.chain().any(datum_core::db::busy) =>
        {
            Err(Locked(path.into()).into())
        }
        r => r,
    }
}

/// Run `invocation` on a snapshot of the database at `path`, printing
/// QUEUED for its action word, and spool what it signed (da-9q3fr).
pub(crate) fn queue(path: &str, invocation: Invocation) -> Result<()> {
    let (snapshot, spool) = datum_core::db::Db::spool_open(path)?;
    snapshot_notes(path, &spool);
    let _queued = output::Queued::hold();
    spooled(&snapshot, spool, || {
        cmd::dispatch_invocation(invocation, &snapshot)
    })?
    .1
}

thread_local! {
    static SPOOLING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Is this thread running a command whose line is not yet spooled? Then a
/// broken stdout unwinds to [`spooled`] instead of exiting (da-su4rl).
pub fn spooling() -> bool {
    SPOOLING.get()
}

/// Is `message` a panic's for printing to a stdout whose reader is gone?
pub fn broken_stdout(message: &str) -> bool {
    message.starts_with("failed printing to stdout") && message.contains("Broken pipe")
}

/// Run `dispatch` on `snapshot` and append what it signed to `spool`,
/// saying whether there was any, and how `dispatch` ended: one that failed
/// after a write keeps it (`--no-atomic`, da_6oz35fuh). A receipt printed to a closed stdout
/// panics, which would exit before the line is written (da-su4rl): the
/// panic unwinds here instead, the line is written, and then the process
/// exits as a broken pipe does. Only what the snapshot committed is signed,
/// so the spool holds what a direct write would have kept.
fn spooled(
    snapshot: &datum_core::db::Db,
    spool: datum_core::db::Spool,
    dispatch: impl FnOnce() -> Result<()>,
) -> Result<(bool, Result<()>)> {
    let ran = broke_stdout(dispatch);
    let signed = spool.append(snapshot)?;
    if matches!(ran, Ok(true)) {
        std::process::exit(EXIT_BROKEN_PIPE);
    }
    Ok((signed, ran.map(drop)))
}

/// Run `run`, saying whether it stopped at a receipt printed to a closed
/// stdout, which unwinds here rather than exiting. A write prints its
/// receipt once it has committed, so what it wrote is kept. Any other panic
/// goes on.
pub(crate) fn broke_stdout(run: impl FnOnce() -> Result<()>) -> Result<bool> {
    SPOOLING.set(true);
    let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run));
    SPOOLING.set(false);
    match ran {
        Ok(result) => result.map(|()| false),
        Err(panic) => {
            let message = panic
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| panic.downcast_ref::<&str>().copied());
            if message.is_some_and(broken_stdout) {
                return Ok(true);
            }
            std::panic::resume_unwind(panic)
        }
    }
}

fn dispatch_single(cli: Cli, opened: Option<Db>) -> Result<()> {
    // `--color always|never` outranks the environment for the whole run,
    // a REPL started under it included.
    let _color = cli.color.map(output::colors::ColorOverride::set);
    if matches!(
        &cli.command,
        Command::Repl | Command::Script(_) | Command::Readline(_)
    ) {
        drop(opened);
        #[cfg(feature = "native")]
        return match cli.command {
            Command::Script(args) => repl::script(&args, cli.db.as_deref()),
            Command::Readline(args) => repl::readline(&args, cli.db.as_deref()),
            // `datum < FILE` is `datum script -` (da-ygfeh).
            _ if !std::io::IsTerminal::is_terminal(&std::io::stdin()) => {
                repl::script(&Default::default(), cli.db.as_deref())
            }
            _ => repl::run(cli.db.as_deref()),
        };
        // No line editor under WASI; the browser has its own REPL.
        #[cfg(not(feature = "native"))]
        anyhow::bail!("the repl and `script` are unavailable in this build");
    }

    // `datum config show`, `datum completions`, `setup --premade` (the file
    // compiled in), `datum sync daemon`, `db backup
    // daemon`, `db rename` (which moves the file),
    // `install | uninstall | upgrade` and `alias install | uninstall` run against an in-memory placeholder: they
    // do not read the entry db (the daemon opens each chained db itself, and
    // must not create the default). Nor does `nowview --overlay`, a picture
    // with no data (da-0e06p), nor `db backup --plan` and `--list DIR`, arithmetic
    // and DIR's own index (da-bch69), nor `db backup --all`, which opens each
    // database itself (da-bw7ur).
    if matches!(
        &cli.command,
        Command::Config(_)
            | Command::Completions(_)
            | Command::Spec(SpecCommand::Premade { .. })
            | Command::Install(_)
            | Command::Uninstall
            | Command::Upgrade { .. }
            | Command::Sync(SyncCommand::Daemon(_))
            | Command::Db(DbCommand::Rename(_) | DbCommand::BackupDaemon(_))
            | Command::Db(DbCommand::BackupRotation(BackupRotationArgs {
                action: RotationAction::Plan { .. } | RotationAction::List(_),
                ..
            }))
            | Command::Db(DbCommand::BackupRotation(BackupRotationArgs {
                all: true,
                ..
            }))
            | Command::Alias(AliasCommand::Install { .. } | AliasCommand::Uninstall { .. })
    ) || matches!(&cli.command, Command::Nowview(a) if a.overlay)
        || matches!(&cli.command, Command::Import(a) if a.schema)
    {
        drop(opened);
        let placeholder = datum_core::db::Db::open_in_memory()?;
        return cmd::dispatch(cli, &placeholder);
    }

    if matches!(
        &cli.command,
        Command::Db(DbCommand::Info(InfoArgs { all: true, .. }))
            | Command::Db(DbCommand::Info(InfoArgs {
                target: Some(_),
                ..
            }))
    ) && cli.db.is_none()
        // A missing active database is reported `✗ (missing)`, as a TARGET is.
        || matches!(&cli.command, Command::Db(DbCommand::Info(_)))
            && missing(cli.db.as_deref()).is_some()
    {
        drop(opened);
        let placeholder = datum_core::db::Db::open_in_memory()?;
        return cmd::dispatch(cli, &placeholder);
    }

    // A file a newer datum migrated, which no open here reads (da-vcu8a).
    if matches!(&cli.command, Command::Sync(SyncCommand::Reenter)) {
        drop(opened);
        refuse_missing(cli.db.as_deref())?;
        let path = config::resolve_db(cli.db.as_deref())?.path;
        return datum_commands::commands::sync::reenter(&path);
    }
    if reads(&cli.command) {
        refuse_missing(cli.db.as_deref())?;
    }
    let resolved = config::resolve_db(cli.db.as_deref())?;

    if resolved.created_new {
        if let Some(name) = resolved.name.as_deref() {
            eprintln!(
                "note: created new database '{name}' at {}",
                resolved.path.display()
            );
        }
    }

    let path = resolved.path.to_string_lossy().into_owned();
    let spools = spools(&cli.command);
    if spools && asks(&cli.command) {
        if resolved.name.is_some() {
            let _ = config::ensure_registered(&resolved);
        }
        drop(opened);
        return ask_first(&path, cli);
    }
    let db = name_holder(
        if matches!(&cli.command, Command::Db(DbCommand::Purge(_))) {
            drop(opened);
            Db::open_unmigrated(&path)
                .inspect(datum_commands::announce_migration)
                .map_err(Into::into)
        } else if reader(&path, &cli.command) {
            open_to_read(&path, opened)
        } else {
            open_to_write(&path, spools, opened)
        },
        &resolved.path,
    )?;

    if resolved.name.is_some() {
        let _ = config::ensure_registered(&resolved);
    }
    claim_behind_queue(&db, &path, &cli.command)?;

    let before = db.conn().total_changes();
    let watching = watches(&cli.command);
    let result = locked_out(cmd::dispatch(cli, &db), &db, before, spools, &path);
    let result = if watching { result } else { whole(result, &db) };
    datum_commands::refold_after(&db);
    name_holder(result, &resolved.path)
}

/// A write that waited out the lock says who held it (da-hyem1).
fn name_holder<T>(result: Result<T>, db: &std::path::Path) -> Result<T> {
    result.map_err(|e| match datum_core::db::lock_holder(db) {
        Some(holder) if e.chain().any(datum_core::db::busy) => {
            e.context(format!("the database is locked by {holder}"))
        }
        _ => e,
    })
}

fn dispatch_multi(invocation: Invocation, opened: Option<Db>) -> Result<()> {
    // The global flags are prepended to every side, so the first has them.
    let first = match &invocation {
        Invocation::Multi { sides, .. } => sides.first(),
        _ => None,
    };
    let db_hint = first.and_then(|c| c.db.clone());
    let _color = first
        .and_then(|c| c.color)
        .map(output::colors::ColorOverride::set);
    if matches!(&invocation, Invocation::Multi { sides, .. } if sides.iter().all(|c| reads(&c.command)))
    {
        refuse_missing(db_hint.as_deref())?;
    }
    let resolved = config::resolve_db(db_hint.as_deref())?;
    if resolved.created_new {
        if let Some(name) = resolved.name.as_deref() {
            eprintln!(
                "note: created new database '{name}' at {}",
                resolved.path.display()
            );
        }
    }
    let path = resolved.path.to_string_lossy().into_owned();
    let spools = match &invocation {
        Invocation::Multi { sides, .. } => sides.iter().any(|c| spools(&c.command)),
        Invocation::Single(c) => spools(&c.command),
    };
    let reads_only = match &invocation {
        Invocation::Multi { sides, .. } => sides.iter().all(|c| reader(&path, &c.command)),
        Invocation::Single(c) => reader(&path, &c.command),
    };
    let db = if reads_only {
        open_to_read(&path, opened)?
    } else {
        name_holder(open_to_write(&path, spools, opened), &resolved.path)?
    };
    if resolved.name.is_some() {
        let _ = config::ensure_registered(&resolved);
    }
    let before = db.conn().total_changes();
    let watching = match &invocation {
        Invocation::Multi { sides, .. } => sides.iter().any(|c| watches(&c.command)),
        Invocation::Single(c) => watches(&c.command),
    };
    let result = locked_out(
        cmd::dispatch_invocation(invocation, &db),
        &db,
        before,
        spools,
        &path,
    );
    let result = if watching { result } else { whole(result, &db) };
    datum_commands::refold_after(&db);
    name_holder(result, &resolved.path)
}

fn try_kit_level2_dispatch() -> Result<Option<()>> {
    let raw: Vec<String> = std::env::args()
        .map(datum_parse::alias::spell_color)
        .collect();
    // A `--db NAME` names the database the command runs against — the web
    // passes one on every named database (da-1mkej) — and a `--color WHEN`
    // in front was already checked by the parse that failed.
    let named = config::pre_scan_db_flag(&raw);
    let (raw, _db) = config::split_off_global_db_flag(raw);
    let (raw, color) = config::split_off_global_color_flag(raw);
    let color = color.iter().rfind(|tok| *tok != "--color");
    let color = color.and_then(|tok| match tok.strip_prefix("--color=").unwrap_or(tok) {
        "always" => Some(true),
        "never" => Some(false),
        _ => None,
    });
    let _color = color.map(output::colors::ColorOverride::set);
    if raw.len() < 2 {
        return Ok(None);
    }

    let resolved = config::resolve_db(named.as_deref())?;
    if !resolved.path.exists() {
        return Ok(None);
    }
    let path = resolved.path.to_string_lossy();
    // A kit command that runs a view only reads (da-uxfj3).
    let db = if datum_core::db::Db::writable(&resolved.path) {
        let db = datum_core::db::Db::open(&path)?;
        datum_commands::announce_migration(&db);
        db
    } else {
        datum_core::db::Db::open_to_read(&path)?
    };

    let expanded = args::expand_argv_with_db(raw, &db)?;
    if expanded.len() < 2 {
        return Ok(None);
    }
    let name = &expanded[1];

    let Some(cmd) = db.get_kit_command(name)? else {
        return Ok(None);
    };
    if cmd.script_text.is_some() {
        let lines = commands::kit_command::script_lines(&cmd, &expanded[2..])?;
        #[cfg(feature = "native")]
        return repl::kit_script(name, lines, &db, &path).map(Some);
        #[cfg(not(feature = "native"))]
        {
            drop(lines);
            anyhow::bail!("kit command '{name}' runs a script, which only the datum CLI runs yet");
        }
    }
    if cmd.view_name.is_none() {
        return Ok(None);
    }

    // A kit command prints rows, so it takes `--width N` (da-ky7m6).
    let words: Vec<&str> = expanded.iter().skip(2).map(String::as_str).collect();
    let (width, words) = datum_parse::input::take_width(&words)?;
    let _width = width.map(output::term_layout::WidthOverride::set);
    let (iso, words) = datum_parse::input::take_iso_times(&words);
    let _iso = iso.then(output::dates::IsoTimes::set);
    let extra: Vec<String> = words.into_iter().map(String::from).collect();
    whole(commands::kit_command::run(name, &extra, &db), &db)?;
    Ok(Some(()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use datum_parse::cli::ViewArgs;

    /// `sql` opens read-only on a database its process can write, where a
    /// named view opens as its owner's reads do (da_i4hv6ky9).
    #[test]
    fn sql_opens_read_only_on_a_writable_db() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("w.db");
        Db::open(path.to_str().unwrap()).unwrap();
        let path = path.to_str().unwrap();
        assert!(Db::writable(std::path::Path::new(path)));
        let sql = Command::View(ViewArgs {
            sql: Some("SELECT 1".into()),
            ..Default::default()
        });
        assert!(reader(path, &sql));
        let view = Command::View(ViewArgs {
            name: "v".into(),
            ..Default::default()
        });
        assert!(!reader(path, &view));
        // The handle that opens refuses a write the guards never saw.
        let db = Db::open_to_read(path).unwrap();
        let err = db
            .conn()
            .execute("DELETE FROM entries", [])
            .unwrap_err()
            .to_string();
        assert!(err.contains("readonly"), "{err}");
    }
}
