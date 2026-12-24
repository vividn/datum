//! CLI argument re-exports + DB-backed alias resolution.
//!
//! The intent-data types and the bespoke parser live in `datum-parse`.
//! This module stays as a thin shim so every `crate::args::Foo` import
//! across `datum-commands` keeps resolving, and hosts the bits of
//! integration that need `datum-core` / `datum-commands` types:
//!
//! * `IntentContext` — thread-local invocation provenance used by
//!   `log_entry` to stamp `raw_input` / `alias_chain` onto entries.
//! * `DbAliasResolver` — the concrete `datum_parse::alias::Resolver`
//!   implementation that looks up aliases against a `datum_core::db::Db`.
//! * `expand_argv` / `expand_argv_with_db` — the one-shot wrappers
//!   every caller used pre-R2; they now drive the datum-parse pre-pass
//!   and write the resulting chain onto [`IntentContext`].
//! * `Cli::parse_with_alias_resolution` / `Cli::try_parse_argv` — same
//!   API surface; internally dispatches to `datum_parse::parse_argv`.
//! * `impl`-blocks that attach `datum-commands::render::OutputArgs` and
//!   `datum-core::db::ConflictStrategy` conversions to the shared
//!   intent structs.

use std::cell::RefCell;

use datum_core::db::ConflictStrategy;
use datum_parse::alias::{self as palias, AliasStep as ParseAliasStep, Resolver};
use datum_parse::cli as pcli;
use datum_parse::error::ParseError;
use datum_parse::time::chrono_compat::utc;
use serde_json::json;

use crate::render::{OutputArgs, Show};

// ─── Re-exports of the intent shape ──────────────────────────────────────

pub use pcli::{
    AliasCommand, BackupArgs, BackupDaemonAct, BackupRotationArgs, CheckArgs, Cli, Command,
    ConfigCommand, ConfigShowArgs, ConflictStrategyArg, ConflictsCommand, ConflictsListArgs,
    ConflictsResolveArgs, CountArgs, DayviewArgs, DbCommand, DbConfigArgs, DbImportArgs,
    DbPurgeArgs, DebugCommand, DeleteArgs, EditArgs, FieldsArgs, GetArgs, GrepArgs, HistoryArgs,
    IdsArgs, InfoArgs, KitCommand, KitExportArgs, KitInstallArgs, KitUninstallArgs, LogArgs,
    MigrateCommand, NowArgs, NowviewArgs, RedoArgs, ReparseArgs, RestoreArgs, RetimeArgs,
    RevertArgs, RotationAction, SpecCommand, SpecSetArgs, StatsArgs, StatsPeriod, SyncAdminAct,
    SyncCommand, SyncDaemonAct, SyncFields, SyncFilter, TailArgs, UndoArgs, UpdateArgs, ViewArgs,
    ViewFormat, WhyArgs,
};
// Apart from the list above, which every added name reflows.
pub use pcli::StatesArgs;
pub use pcli::StatsWindowFlag;
pub use pcli::UpdateStrategyArg;
pub use pcli::{ExportArgs, ImportArgs};
pub use pcli::{FinishArgs, RenameArgs};
pub use pcli::{SyncVaultAct, VaultConnect};

/// The `--show` level the shared layer swept out of argv (da-qt6z).
///
/// Distinct from [`crate::render::Show`], which is the render layer's own
/// copy; [`resolve_parse_output_args`] is the bridge between the two. The
/// readers that used to carry a `json: bool` compare against this one.
pub use datum_parse::input::Show as ShowFlag;

// ─── Intent context (provenance for the current invocation) ──────────────

/// Provenance captured during the CLI pre-pass: the literal argv the
/// user typed and the chain of alias expansions (if any) that were
/// applied. Held for the invocation, and stamped onto each row it writes
/// ([`stamp_intent`]).
#[derive(Debug, Clone, Default)]
pub struct IntentContext {
    pub raw_input: String,
    /// Pre-expansion argv tail (i.e. argv[1..]). Distinct from
    /// `raw_input`'s shell-joined form so callers that need to
    /// reconstruct a canonical command (e.g. the `--alias` flag's
    /// post-success persist hook) don't have to re-shell-split.
    pub raw_argv: Vec<String>,
    pub alias_chain: Vec<AliasStep>,
}

/// One step in an alias expansion chain. Keeps the same shape as the
/// pre-R2 struct so persisted JSON round-trips unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AliasStep {
    pub name: String,
    pub expansion: String,
}

impl From<ParseAliasStep> for AliasStep {
    fn from(s: ParseAliasStep) -> Self {
        Self {
            name: s.name,
            expansion: s.expansion,
        }
    }
}

impl IntentContext {
    /// JSON form suitable for the entry's `alias_chain` column.
    pub fn alias_chain_json(&self) -> Option<serde_json::Value> {
        if self.alias_chain.is_empty() {
            return None;
        }
        let arr: Vec<serde_json::Value> = self
            .alias_chain
            .iter()
            .map(|step| json!({"name": step.name, "expansion": step.expansion}))
            .collect();
        Some(serde_json::Value::Array(arr))
    }
}

thread_local! {
    static INTENT_CTX: RefCell<Option<IntentContext>> = const { RefCell::new(None) };
    /// da-gh0.C: when `Some`, the log path pushes its prepared
    /// [`datum_core::entry::Entry`] (paired with the side's
    /// [`OutputArgs`]) onto this buffer *instead* of inserting it.
    /// The multi-dispatch driver enables the buffer around each side,
    /// collects all N entries, then runs them through
    /// [`datum_core::db::Db::insert_entries_atomic`] so the whole batch
    /// lands in a single transaction with same-field merge applied at
    /// write time. The retained `OutputArgs` lets the post-insert
    /// render path (da-dayk) honour per-side flags (`--show none`,
    /// `--format`, etc.) for the corresponding merged row.
    ///
    /// da-x34md: the window holds the one `now` every side's time is read
    /// from, and each entry says whether its side stated a time of its own.
    static MULTI_COLLECTOR: RefCell<Option<(datum_core::time::DatumTime, Vec<Collected>)>> =
        const { RefCell::new(None) };
    /// da-gvcen: the field declarations a multi window's sides made, to be
    /// written as specs only once the atomic insert has COMMITTED. The
    /// declaration rides in the entry's own `following_state`, but the
    /// SPEC is a second write in a second table, and both-or-neither is
    /// the property da-c8mh paid for with an atomic pair: a spec left
    /// behind by a failed insert makes every later log of that field see
    /// a spec, so `declares_field` is false and the field is never
    /// declared again — an IGNORED field would stay ignored for good.
    static PENDING_DECLARATIONS: RefCell<Vec<(String, datum_core::action::Action)>> =
        const { RefCell::new(Vec::new()) };
    /// The two readings of a repeated wall time an array of fields was asked
    /// about, of its first name, and which it took (da-p2ro6). Lasts the multi
    /// window.
    static ARRAY_READING: std::cell::Cell<Option<(Readings, bool)>> =
        const { std::cell::Cell::new(None) };
    /// da-9sfm: set when a content-identical re-log dedups to an existing row
    /// (`InsertOutcome::Ignored`). A dedup is a *successful* no-op — rendered
    /// as `EXISTS`, not an error — so it must not travel the error channel
    /// (the REPL would print it as "error:" and lose the friendly render).
    /// Instead the binary entry point (`datum-cli` `main`) consults this flag
    /// after a clean run and exits 11, restoring v2's distinct exit code for
    /// idempotent loggers. The REPL never reads it, so its behaviour is
    /// unchanged.
    static DUPLICATE_NOOP: RefCell<bool> = const { RefCell::new(false) };
    static SIDE: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// Record the invocation's line, and the aliases it went through, on a row
/// it writes: every row of a list and of a line of several commands gets it,
/// with which of the line's sides wrote it.
pub(crate) fn stamp_intent(entry: &mut datum_core::entry::Entry) {
    if let Some(ctx) = peek_intent_context() {
        entry.alias_chain = ctx.alias_chain_json();
        entry.raw_input = Some(ctx.raw_input).filter(|raw| !raw.is_empty());
    }
    if let Some(side) = SIDE.get() {
        push_chain_step(entry, json!({ "side": side }));
    }
}

/// Add a step of provenance beside the aliases in `alias_chain`.
pub(crate) fn push_chain_step(entry: &mut datum_core::entry::Entry, step: serde_json::Value) {
    match &mut entry.alias_chain {
        Some(serde_json::Value::Array(steps)) => steps.push(step),
        chain => *chain = Some(serde_json::Value::Array(vec![step])),
    }
}

/// Which side of a line of several is running.
pub(crate) fn set_side(side: usize) {
    SIDE.set(Some(side));
}

pub fn set_intent_context(ctx: IntentContext) {
    // Every op this invocation's changes emit carries its own line, not the
    // entry's first (da-k329q) — less the `--db` it ran against, which names
    // a file on this device and is no part of the intent.
    let argv = std::iter::once(String::new()).chain(ctx.raw_argv.iter().cloned());
    let (argv, _db) = crate::config::split_off_global_db_flag(argv.collect());
    datum_core::db::set_invocation(Some(palias::shell_join(&argv[1..])), ctx.alias_chain_json());
    INTENT_CTX.with(|slot| *slot.borrow_mut() = Some(ctx));
}

pub fn take_intent_context() -> Option<IntentContext> {
    INTENT_CTX.with(|slot| slot.borrow_mut().take())
}

pub fn peek_intent_context() -> Option<IntentContext> {
    INTENT_CTX.with(|slot| slot.borrow().clone())
}

/// Begin a multi-entry write window: subsequent calls to `log_entry`
/// push their prepared entries into the returned collector rather than
/// inserting them. Pair with [`end_multi_collector`] to drain the
/// buffer and atomically write at the end of the multi dispatch.
pub fn begin_multi_collector() {
    MULTI_COLLECTOR
        .with(|slot| *slot.borrow_mut() = Some((datum_core::time::DatumTime::now(), Vec::new())));
    PENDING_DECLARATIONS.with(|slot| slot.borrow_mut().clear());
    ARRAY_READING.set(None);
}

/// An instant's first and second reading.
pub type Readings = (chrono::DateTime<chrono::Utc>, chrono::DateTime<chrono::Utc>);

/// Which of `readings` an earlier name of this line's array took, if any.
pub fn array_reading(readings: Readings) -> Option<bool> {
    ARRAY_READING
        .get()
        .filter(|(asked, _)| *asked == readings)
        .map(|(_, later)| later)
}

/// Keep which of `readings` a name of an array took, for the rest of its names.
pub fn set_array_reading(readings: Readings, later: bool) {
    ARRAY_READING.set(Some((readings, later)));
}

/// Record that a side's entry declares its field, so the spec can be
/// written once the multi window's atomic insert has committed (da-gvcen).
pub fn push_pending_declaration(field: &str, action: datum_core::action::Action) {
    PENDING_DECLARATIONS.with(|slot| slot.borrow_mut().push((field.to_string(), action)));
}

/// Drain the declarations a multi window collected. Called ONLY after the
/// atomic insert succeeds; a failed window leaves them undrained and the
/// next `begin_multi_collector` clears them, so nothing is written for
/// rows that never landed.
pub fn take_pending_declarations() -> Vec<(String, datum_core::action::Action)> {
    PENDING_DECLARATIONS.with(|slot| std::mem::take(&mut *slot.borrow_mut()))
}

/// True when an earlier side of THIS window already declared `field`.
///
/// A field is declared ONCE, and the spec is no longer written eagerly to
/// say so, so the window has to remember for itself. It matters beyond
/// bookkeeping: a declaration makes a row a switching verb, and
/// `merge_group_key` keys a state-asserting row on its field and instant
/// alone — so two stateless sides that both declared would merge into one
/// where two distinct `--id` rows are meant (da-gvcen).
///
/// ⛔ "THIS window" is load-bearing and is checked, not assumed. The
/// buffer is a thread-local and a failed window's entries outlive it; in
/// a long-lived process (the REPL, an in-process harness) a later SINGLE
/// log of the same field would otherwise read a stale entry, decline to
/// declare, and land undeclared with no spec — which is exactly the
/// failure the buffer exists to prevent, reintroduced through the buffer
/// (canary-kimi-k3 on #75). With no window open the answer is no,
/// whatever the buffer still holds.
pub fn field_declared_in_window(field: &str) -> bool {
    if !in_multi_window() {
        return false;
    }
    PENDING_DECLARATIONS.with(|slot| slot.borrow().iter().any(|(f, _)| f == field))
}

/// Is a multi-entry write window open?
pub fn in_multi_window() -> bool {
    MULTI_COLLECTOR.with(|slot| slot.borrow().is_some())
}

/// A log side's [`datum_core::db::Collision`], and whether its line named
/// the strategy; `None`: a flag, which takes none.
pub type SideCollision = Option<(bool, datum_core::db::Collision)>;

/// A side's buffered entry, its [`OutputArgs`], whether the side stated a
/// time of its own (`-t`, `-d`, `-y`, `-q`, `-D`, `-T`, or a time key), its
/// [`SideCollision`], and whether it is a remark.
pub type Collected = (
    datum_core::entry::Entry,
    OutputArgs,
    bool,
    SideCollision,
    bool,
);

/// The `now` of the open multi window, which every side reads its time
/// from, so two sides with the same flags name the same instant.
pub fn window_now() -> Option<datum_core::time::DatumTime> {
    MULTI_COLLECTOR.with(|slot| slot.borrow().as_ref().map(|(now, _)| now.clone()))
}

/// da-2mg58: a timeless entry's id is its create time to the millisecond, so
/// in a multi window each side's is a millisecond past the last one's or
/// later. `t` outside a window.
pub(crate) fn own_create_time(t: chrono::DateTime<chrono::Utc>) -> chrono::DateTime<chrono::Utc> {
    MULTI_COLLECTOR.with(|slot| {
        let slot = slot.borrow();
        let sides = slot.iter().flat_map(|(_, buf)| buf);
        let timeless = sides.filter(|(e, ..)| e.at.is_none());
        let last = timeless.map(|(e, ..)| e.create_time).max();
        last.map_or(t, |last| {
            t.max(utc(last) + chrono::Duration::milliseconds(1))
        })
    })
}

/// Drain the multi-collector buffer, leaving the thread-local empty.
/// Returns `None` if no window is currently open. Each element pairs
/// the prepared entry with the originating side's [`OutputArgs`] so
/// downstream render code can honour per-side display flags.
pub fn end_multi_collector() -> Option<Vec<Collected>> {
    SIDE.set(None);
    MULTI_COLLECTOR.with(|slot| slot.borrow_mut().take().map(|(_, buf)| buf))
}

/// Push an entry (with its side's [`OutputArgs`]) into the active
/// multi-collector. Returns `true` when a collector is in scope (the
/// caller should skip the normal insert path); returns `false` when
/// there is no active window.
pub fn push_to_multi_collector(
    entry: datum_core::entry::Entry,
    output: OutputArgs,
    own_time: bool,
    collision: SideCollision,
    remark: bool,
) -> bool {
    MULTI_COLLECTOR.with(|slot| {
        if let Some((_, buf)) = slot.borrow_mut().as_mut() {
            buf.push((entry, output, own_time, collision, remark));
            true
        } else {
            false
        }
    })
}

/// Record that the just-completed insert deduped against an existing row
/// (a content-identical re-log). See [`DUPLICATE_NOOP`].
pub fn mark_duplicate_noop() {
    DUPLICATE_NOOP.with(|slot| *slot.borrow_mut() = true);
}

/// Clear the dedup-no-op flag. Called at the start of each top-level run so
/// the flag reflects only the current invocation (in-process test harnesses
/// drive many runs on one thread).
pub fn reset_duplicate_noop() {
    DUPLICATE_NOOP.with(|slot| *slot.borrow_mut() = false);
}

/// Whether the most recent run deduped a content-identical entry. The binary
/// maps `true` to process exit code 11 (datum v2 parity).
pub fn took_duplicate_noop() -> bool {
    DUPLICATE_NOOP.with(|slot| *slot.borrow())
}

// ─── Cli — convenience parser entry points ───────────────────────────────

/// Top-level outcome of the unified pre-pass: either a single parsed
/// [`Cli`] (the common case) or an N-sided multi-entry plan ready for
/// per-side dispatch through the multi-collector.
///
/// Both binary (`main.rs`) and the test/REPL entry points (`dispatch_argv`,
/// `repl::run_line`) route through [`parse_invocation`] /
/// [`parse_invocation_with_db`] and branch on this result. There is no
/// other comma-aware seam in the pipeline — the only way to produce a
/// multi-row write is via this enum's [`Self::Multi`] variant.
#[allow(clippy::large_enum_variant)] // Cli is large; boxing would
                                     // ripple into every match arm
                                     // for marginal stack savings.
pub enum Invocation {
    /// Single-row invocation — `cli` is the fully parsed intent.
    Single(Cli),
    /// Multi-row invocation — one parsed [`Cli`] per side, in side
    /// order. `argv0` is the binary name for diagnostic / argv-rebuild
    /// purposes. The shared multi-collector + atomic insert happens
    /// after dispatch of every side.
    Multi {
        sides: Vec<Cli>,
        side_argvs: Vec<Vec<String>>,
        argv0: String,
    },
}

/// Convenience methods that mirror the pre-R2 surface. The actual
/// parsing goes through `datum_parse::parse_argv`; this trait exposes
/// the top-level entry points used by `datum-cli/src/main.rs` and the
/// integration test harness.
pub trait CliExt: Sized {
    /// Capture argv, run the full pre-pass (including comma-split), then
    /// parse. Returns [`Invocation::Single`] or [`Invocation::Multi`].
    fn parse_invocation() -> anyhow::Result<Invocation>;

    /// Parse a raw argv without alias resolution / pre-passes. Test-only.
    fn try_parse_argv<I, S>(argv: I) -> datum_parse::Result<Self>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>;
}

impl CliExt for Cli {
    fn parse_invocation() -> anyhow::Result<Invocation> {
        let raw: Vec<String> = std::env::args().collect();
        parse_invocation(raw)
    }

    fn try_parse_argv<I, S>(argv: I) -> datum_parse::Result<Self>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let v: Vec<String> = argv.into_iter().map(Into::into).collect();
        datum_parse::parse_argv(&v)
    }
}

// ─── parse_invocation — unified pre-pass + parse pipeline ────────────────

/// Capture argv from `std::env::args`, open the configured DB
/// best-effort for alias lookup, then run the unified
/// comma-split-first pre-pass and parse each resulting side. The
/// returned [`Invocation`] is `Single` when no top-level standalone
/// comma is present and no multi-alias body fires, or `Multi` when N
/// sides were produced.
///
/// This is the canonical binary entry point: both `main.rs` and the
/// test/REPL harnesses route through it (via the env-args wrapper or
/// the explicit-DB variant below). There is no parallel path that
/// skips the comma-split — the multi-row feature can't be bypassed
/// at the binary level.
pub fn parse_invocation(argv: Vec<String>) -> anyhow::Result<Invocation> {
    parse_invocation_opening(argv).map(|(invocation, _)| invocation)
}

/// [`parse_invocation`], and the database its alias pass opened (and
/// announced the migration of), for the dispatch to run on rather than open
/// the file again (da-z75fs).
pub fn parse_invocation_opening(
    argv: Vec<String>,
) -> anyhow::Result<(Invocation, Option<datum_core::db::Db>)> {
    // A help, version or man page for a command datum knows is answered
    // without the database (da-wd5ip): opening it may migrate it, and
    // snapshot it first, for a page of text. One naming no known command
    // (`datum vbp --help`) may be an alias, which takes the database; so
    // may a topic's name (`datum time --help`), except after `help`,
    // where no alias fires. A short cluster is read whole (`tail -qh`).
    let asks_for_text = argv.iter().skip(1).any(|a| {
        a == "help"
            || ["--help", "--version", "--man"]
                .iter()
                .any(|f| a.starts_with(f))
            || (a.starts_with('-') && !a.starts_with("--") && a.contains(['h', 'V']))
    });
    let mut unanswered = None;
    if asks_for_text {
        if let Err(e) = parse_invocation_inner(argv.clone(), &palias::NoResolver) {
            let answered = match e.downcast_ref::<ParseError>() {
                Some(ParseError::VersionRequested) => true,
                Some(
                    ParseError::HelpRequested(c)
                    | ParseError::ManRequested(c)
                    | ParseError::GrammarRequested(c),
                ) => {
                    let after_help = crate::config::split_off_global_db_flag(argv.clone())
                        .0
                        .get(1)
                        .is_some_and(|a| a == "help");
                    c.as_deref().is_none_or(|c| {
                        datum_parse::help::find_command(c).is_some()
                            || after_help && datum_parse::help::find_topic(c).is_some()
                    })
                }
                _ => false,
            };
            if answered {
                return Err(e);
            }
            unanswered = Some(e);
        }
    }
    // da-hfi3: honour the global `--db <value>` / `--db=<value>` flag
    // when picking which DB to open for alias resolution. The bug this
    // fixes: a user with `--db /tmp/x.db` who'd defined `vbp` only in
    // that target saw "unknown subcommand: 'vbp'" because the resolver
    // opened the default db and the alias chain stayed empty. Now the
    // pre-scan routes the same db the dispatcher will use into the
    // alias resolver, so the two surfaces agree on which alias table
    // is canonical for this invocation.
    match open_existing_db(&argv) {
        Some(db) => {
            // This open runs BEFORE any dispatch, so it is usually the one
            // that migrates — and its `Db` dies here, taking the report with
            // it. Announce from here too or the first post-upgrade
            // invocation reshapes the user's data in total silence: the
            // dispatcher's later open finds the schema already current and
            // has nothing left to report (da-ksao).
            crate::announce_migration(&db);
            // `ALIAS --help` is the alias's own page, as `help ALIAS` is, and
            // not the page of the command it expands to (da-wxan9).
            let names_an_alias = |e: &anyhow::Error| {
                e.downcast_ref::<ParseError>()
                    .and_then(crate::commands::help::asks_the_db)
                    .is_some_and(|name| matches!(db.lookup_alias(name), Ok(Some(_))))
            };
            if let Some(e) = unanswered.filter(names_an_alias) {
                return Err(e);
            }
            let invocation = parse_invocation_inner(argv, &DbAliasResolver::new(&db))?;
            Ok((invocation, Some(db)))
        }
        None => Ok((parse_invocation_inner(argv, &ReservedWords)?, None)),
    }
}

/// The words every database has, for the line that will create its file:
/// `timezone` (da-yw6o2).
struct ReservedWords;

impl Resolver for ReservedWords {
    fn lookup(&self, name: &str) -> Option<palias::ResolvedAlias> {
        use datum_core::timezone_field::{TIMEZONE_ALIAS, TIMEZONE_FIELD};
        (name == TIMEZONE_FIELD).then(|| palias::ResolvedAlias {
            expands_to: TIMEZONE_ALIAS.to_string(),
            tokens: palias::shell_split(TIMEZONE_ALIAS),
        })
    }
}

/// The database `argv` names (its `--db`, else the configured one), opened
/// when it exists — never created, and read-only where this process cannot
/// write it, so a reader's alias pass writes nothing (da-uxfj3).
pub fn open_existing_db(argv: &[String]) -> Option<datum_core::db::Db> {
    use datum_core::db::Db;
    let cli_db = crate::config::pre_scan_db_flag(argv);
    let db_path = crate::config::locate_db(cli_db.as_deref()).ok()?;
    if !db_path.exists() {
        return None;
    }
    match Db::writable(&db_path) {
        true => Db::open(db_path.to_str()?).ok(),
        false => Db::open_to_read(db_path.to_str()?).ok(),
    }
}

/// Like [`parse_invocation`] but uses the provided `db` for alias
/// lookup. Used by integration tests, REPL, and the WASM frontend.
pub fn parse_invocation_with_db(
    argv: Vec<String>,
    db: &datum_core::db::Db,
) -> anyhow::Result<Invocation> {
    parse_invocation_inner(argv, &DbAliasResolver::new(db))
}

fn parse_invocation_inner(
    argv: Vec<String>,
    resolver: &dyn Resolver,
) -> anyhow::Result<Invocation> {
    let raw_argv: Vec<String> = argv.iter().skip(1).cloned().collect();
    let raw_input = palias::shell_join(&raw_argv);
    let argv: Vec<String> = argv.into_iter().map(palias::spell_color).collect();
    let argv0 = argv.first().cloned().unwrap_or_default();
    let show = crate::config::env_show()?;

    // da-hfi3: strip the global `--db <value>` / `--db=<value>` flag
    // before alias expansion. The alias resolver looks at argv[1] for
    // the candidate name — if `--db` sits there, the alias never gets
    // a chance and the user sees "unknown subcommand: <alias>". Split
    // the flag off, run expansion, then re-prepend it so the
    // downstream parser still sees the global flag at its usual
    // position. (The pre-scan that picked the resolver in
    // `parse_invocation` already used the same flag value, so the
    // alias DB and the dispatch DB stay aligned.)
    let (argv_for_expand, mut db_flag_tokens) = crate::config::split_off_global_db_flag(argv);
    // `--color WHEN` likewise, or a lone `--color=always` stands where
    // the alias name is looked up.
    let (argv_for_expand, color_tokens) =
        crate::config::split_off_global_color_flag(argv_for_expand);
    db_flag_tokens.extend(color_tokens);

    // da-wdo9: a zero-token tail (`datum`, `datum --db NAME`) is the
    // documented REPL invocation, not a comma-split. Route it straight
    // to `parse_argv` — the splitter would hand a single empty side to
    // the empty-side guard, which cannot tell it apart from the
    // trailing/doubled comma it exists to reject. Short-circuiting here
    // keeps that guard strict.
    if argv_for_expand.len() <= 1 {
        set_intent_context(IntentContext {
            raw_input,
            raw_argv,
            alias_chain: Vec::new(),
        });
        let mut side_argv = Vec::with_capacity(1 + db_flag_tokens.len());
        side_argv.push(argv0);
        side_argv.extend(db_flag_tokens);
        let cli = datum_parse::parse_argv_showing(&side_argv, show).map_err(anyhow::Error::from)?;
        return Ok(Invocation::Single(cli));
    }

    let expanded = palias::expand_into_sides(argv_for_expand, resolver)?;

    set_intent_context(IntentContext {
        raw_input,
        raw_argv,
        alias_chain: expanded.chain.into_iter().map(Into::into).collect(),
    });

    // da-b4k5: the two-sided `switch f X , Y` chain collapse now runs
    // inside `expand_into_sides` so it sequences correctly with the
    // switch-promote-override pass (collapse must precede promote, or
    // an `end`-state side gets rewritten to a Stop verb and the chain
    // detection misses it). `expanded.sides` is already collapsed when
    // applicable.
    let sides = expanded.sides;
    let in_array = expanded.in_array;
    let parsed = |side_argv: &Vec<String>, i: usize| -> anyhow::Result<Cli> {
        let mut cli = datum_parse::parse_argv_showing(side_argv, show)?;
        if let (Some(true), Some(line)) = (in_array.get(i), cli.command.log_args_mut()) {
            line.in_array = true;
        }
        Ok(cli)
    };

    if sides.is_empty() {
        // Shouldn't happen — split_argv_at_commas always returns >=1
        // side or errors. Treat as a malformed invocation.
        return Err(anyhow::anyhow!("empty argv after expansion"));
    }

    if sides.len() == 1 {
        let mut side_argv = Vec::with_capacity(sides[0].len() + 1 + db_flag_tokens.len());
        side_argv.push(argv0);
        // da-hfi3: re-prepend the stripped `--db` flag so the downstream
        // parser still sees it at its canonical post-argv0 position.
        side_argv.extend(db_flag_tokens.iter().cloned());
        side_argv.extend(sides.into_iter().next().unwrap());
        return Ok(Invocation::Single(parsed(&side_argv, 0)?));
    }

    let mut clis: Vec<Cli> = Vec::with_capacity(sides.len());
    let mut side_argvs: Vec<Vec<String>> = Vec::with_capacity(sides.len());
    for (i, side) in sides.into_iter().enumerate() {
        let mut side_argv = Vec::with_capacity(side.len() + 1 + db_flag_tokens.len());
        side_argv.push(argv0.clone());
        // da-hfi3: same re-prepend as the single-side branch above.
        side_argv.extend(db_flag_tokens.iter().cloned());
        side_argv.extend(side);
        clis.push(parsed(&side_argv, i)?);
        side_argvs.push(side_argv);
    }
    Ok(Invocation::Multi {
        sides: clis,
        side_argvs,
        argv0,
    })
}

/// Legacy flat-argv expansion: alias expansion + stacked-flag
/// expansion, returning a
/// single argv. Retained only for the Level-2 kit-command
/// post-parse-error recovery path in `datum-cli/src/main.rs`, which
/// needs the re-expanded argv to look up the verb after `parse_argv`
/// rejects it. Do not use for new dispatch paths — they MUST go
/// through [`parse_invocation`] so the comma-split seam stays canonical.
pub fn expand_argv_with_db(
    argv: Vec<String>,
    db: &datum_core::db::Db,
) -> anyhow::Result<Vec<String>> {
    let raw_argv: Vec<String> = argv.iter().skip(1).cloned().collect();
    let raw_input = palias::shell_join(&raw_argv);
    let mut ctx = IntentContext {
        raw_input,
        raw_argv,
        alias_chain: Vec::new(),
    };

    let resolver = DbAliasResolver::new(db);
    let (expanded, chain) = palias::expand_argv(argv, &resolver)?;

    ctx.alias_chain = chain.into_iter().map(Into::into).collect();
    set_intent_context(ctx);
    Ok(expanded)
}

/// An expansion as the alias pass takes it, split as a shell would.
fn resolved(expands_to: String) -> palias::ResolvedAlias {
    let tokens = palias::shell_split(&expands_to);
    palias::ResolvedAlias { expands_to, tokens }
}

/// DB-backed alias resolver. Looks each name up in `aliases` and
/// tokenises the stored `expands_to` via the shared shell-splitter.
pub struct DbAliasResolver<'a> {
    db: &'a datum_core::db::Db,
}

impl<'a> DbAliasResolver<'a> {
    pub fn new(db: &'a datum_core::db::Db) -> Self {
        Self { db }
    }
}

impl<'a> Resolver for DbAliasResolver<'a> {
    // The first word by level (da-zhlz0): the person's own alias here,
    // above the commands (one named like a command only with its shadow
    // mark); a kit's alias below them; then a field's or a
    // state's word, then a kit command that `expands_to`. Level 2 kit
    // commands (no `expands_to`) are not splice-style and are dispatched
    // after parsing.
    fn lookup(&self, name: &str) -> Option<palias::ResolvedAlias> {
        // The reserved word (da-yw6o2), whatever an alias says.
        if name == datum_core::timezone_field::TIMEZONE_FIELD {
            return ReservedWords.lookup(name);
        }
        let stored = self.db.stored_alias(name).ok().flatten()?;
        stored
            .above_commands()
            .then(|| resolved(stored.alias.expands_to))
    }

    /// A kit's alias, and the person's named like a command with no shadow
    /// mark (vividn, 2026-12-03): below the commands.
    fn kit_alias(&self, name: &str) -> Option<palias::ResolvedAlias> {
        let stored = self.db.stored_alias(name).ok().flatten()?;
        (!stored.above_commands()).then(|| resolved(stored.alias.expands_to))
    }

    /// A field's or a state's word, and below them, as before, a Level 1
    /// kit command (`expands_to`), which a field's word shadows.
    fn word(&self, name: &str) -> Option<palias::ResolvedAlias> {
        if let Some(alias) = self.db.field_word(name).ok().flatten() {
            return Some(resolved(alias.expands_to));
        }
        let cmd = self.db.get_kit_command(name).ok().flatten()?;
        cmd.expands_to.map(resolved)
    }

    /// The entries whose hid `prefix` starts (da-lr0nh), by the primary
    /// key, unless the word starts a field's name (one with no spec too, as
    /// an import leaves it), so `coff del` meant for `coffee` never deletes
    /// an entry drawn before new hids kept clear of fields, or a kit command
    /// (dispatched after parsing) has it. A read that
    /// fails finds nothing, as every level's does (`Resolver`): the word is
    /// then an unknown command, which writes nothing.
    fn hids_starting(&self, prefix: &str) -> Vec<(String, String)> {
        if self.db.field_starting(prefix).unwrap_or(true)
            || self.db.get_kit_command(prefix).ok().flatten().is_some()
        {
            return Vec::new();
        }
        let rows = self.db.conn().prepare_cached(
            "SELECT hid, field, deleted_at IS NULL FROM entries \
             WHERE hid >= ?1 AND hid < ?1 || char(1114111) ORDER BY hid",
        );
        let rows: Vec<(String, String, bool)> = rows
            .and_then(|mut stmt| {
                stmt.query_map([prefix], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                    .collect()
            })
            .unwrap_or_default();
        let live = rows.iter().any(|(_, _, live)| *live);
        rows.into_iter()
            .filter(|(_, _, l)| *l || !live)
            .map(|(hid, field, _)| (hid, field))
            .collect()
    }

    fn starts_a_field(&self, start: &str) -> bool {
        self.db.field_starting(start).unwrap_or(false)
    }

    fn spec_keys(
        &self,
        field: &str,
        state: Option<&str>,
    ) -> Vec<datum_parse::spec_keys::DeclaredKey> {
        let spec = self.db.load_spec(field).ok().flatten();
        spec.map(|s| s.declared_keys(state)).unwrap_or_default()
    }

    fn spec_remainder(&self, field: &str) -> datum_parse::spec_keys::SpecRemainder {
        let spec = self.db.load_spec(field).ok().flatten();
        spec.map(|s| s.spec_remainder()).unwrap_or_default()
    }

    fn spec_has_id_template(&self, field: &str) -> bool {
        let spec = self.db.load_spec(field).ok().flatten();
        spec.is_some_and(|s| s.id_template.is_some())
    }
}

// ─── Extension traits: attach convenience methods to intent structs ──────
//
// The intent structs live in `datum-parse`, so inherent impls can't go
// here. Extension traits expose the pre-R2 method shape (`args.output()`,
// `args.conflict_strategy()`, `args.resolved_path()`) to every caller
// that already imported `crate::args::*`.

/// Render-time resolution starting from the composed
/// [`datum_parse::input::OutputArgs`].
///
/// Errors when `--show format` was selected (explicitly or implied) but no
/// `-o <format>` was supplied — renderers downstream would silently emit
/// nothing in that case (da-9q9r). Caught at the boundary so every command
/// reports the same diagnostic instead of exiting 0 with an empty stdout.
pub fn resolve_parse_output_args(o: &datum_parse::input::OutputArgs) -> anyhow::Result<OutputArgs> {
    use datum_parse::input::output_args as parse_output;

    let resolved = o.resolve();
    let show = match resolved.show {
        parse_output::Show::Default => Show::Default,
        parse_output::Show::None => Show::None,
        parse_output::Show::Minimal => Show::Minimal,
        parse_output::Show::Standard => Show::Standard,
        parse_output::Show::Format => Show::Format,
        parse_output::Show::All => Show::All,
        parse_output::Show::Json => Show::Json,
    };
    if show == Show::Format && resolved.format_string.is_none() {
        anyhow::bail!("--show format requires -o <format> (got no format string)");
    }
    Ok(OutputArgs {
        show,
        format_string: resolved.format_string,
    })
}

/// Adds `.output()` / `.conflict_strategy()` to the shared intent
/// structs. Imported wherever callers used the pre-R2 inherent methods.
pub trait LogArgsExt {
    fn output(&self) -> anyhow::Result<OutputArgs>;
    fn conflict_strategy(
        &self,
        spec: Option<&datum_core::field_spec::FieldSpec>,
    ) -> (ConflictStrategy, datum_core::db::KeyStrategies);
}

impl LogArgsExt for LogArgs {
    fn output(&self) -> anyhow::Result<OutputArgs> {
        resolve_parse_output_args(&self.output)
    }
    /// The line's own `--update`, `--merge` or `--conflict`, else the
    /// field's (its `spec`, da-wudrc), else update; and with none on the
    /// line, the spec's keys' own (da-c2nwv).
    fn conflict_strategy(
        &self,
        spec: Option<&datum_core::field_spec::FieldSpec>,
    ) -> (ConflictStrategy, datum_core::db::KeyStrategies) {
        let line = match (self.update, self.merge) {
            (true, _) => Some(ConflictStrategyArg::Update),
            (_, true) => Some(ConflictStrategyArg::Merge),
            _ => self.conflict,
        };
        let keys = match (line, spec) {
            (None, Some(s)) => s
                .key_conflict
                .iter()
                .map(|(k, c)| (k.clone(), (*c).into()))
                .collect(),
            _ => Default::default(),
        };
        let field = spec.and_then(|s| s.conflict);
        (
            line.or(field).map_or(ConflictStrategy::Update, Into::into),
            keys,
        )
    }
}

/// Generic `.output()` bridge for intents whose composed [`OutputArgs`]
/// field needs render-time resolution.
pub trait OutputFlagsExt {
    fn output(&self) -> anyhow::Result<OutputArgs>;
}

macro_rules! impl_output_args_ext {
    ($ty:ty) => {
        impl OutputFlagsExt for $ty {
            fn output(&self) -> anyhow::Result<OutputArgs> {
                resolve_parse_output_args(&self.output)
            }
        }
    };
}

impl_output_args_ext!(TailArgs);
impl_output_args_ext!(GrepArgs);
impl_output_args_ext!(GetArgs);
impl_output_args_ext!(UpdateArgs);
impl_output_args_ext!(EditArgs);
impl_output_args_ext!(DeleteArgs);
impl_output_args_ext!(RetimeArgs);
impl_output_args_ext!(UndoArgs);
impl_output_args_ext!(RedoArgs);
impl_output_args_ext!(RevertArgs);

/// `.resolved_path()` on [`DbImportArgs`].
pub trait DbImportArgsExt {
    fn resolved_path(&self) -> anyhow::Result<&str>;
}

impl DbImportArgsExt for DbImportArgs {
    fn resolved_path(&self) -> anyhow::Result<&str> {
        self.backup_file
            .as_deref()
            .or(self.backup_file_positional.as_deref())
            .ok_or_else(|| {
                anyhow::anyhow!("db v2import requires a backup file (pass as positional or --from)")
            })
    }
}

// `datum-parse` returns `ParseError`, but most callers use `anyhow`.
// The conversion is automatic through anyhow's blanket
// `From<E: std::error::Error + Send + Sync + 'static>` impl.
#[allow(dead_code)]
fn _parse_error_goes_into_anyhow(e: ParseError) -> anyhow::Error {
    anyhow::Error::from(e)
}

#[cfg(test)]
mod global_flag_tests {
    use super::*;

    fn parsed(line: &[&str]) -> anyhow::Result<Invocation> {
        let argv = std::iter::once("datum").chain(line.iter().copied());
        parse_invocation_inner(argv.map(String::from).collect(), &palias::NoResolver)
    }

    fn db_of(line: &[&str]) -> Option<String> {
        match parsed(line).unwrap() {
            Invocation::Single(cli) => cli.db,
            Invocation::Multi { sides, .. } => {
                let dbs: Vec<_> = sides.into_iter().map(|cli| cli.db).collect();
                assert!(dbs.windows(2).all(|two| two[0] == two[1]), "{dbs:?}");
                dbs[0].clone()
            }
        }
    }

    #[test]
    fn the_last_db_on_the_line_wins_wherever_it_stands() {
        for (line, db) in [
            (&["--db", "t1", "occur", "f", "--db", "t2"][..], "t2"),
            (&["occur", "f", "--db", "t3", "--db", "t4"], "t4"),
            (&["--db", "t1", "tail", "--db", "t2"], "t2"),
            (&["--db=t1", "occur", "f", "--db=t2"], "t2"),
            (&["occur", "f", "--db", "t3"], "t3"),
            (&["--db", "t1", "--db", "t5", "occur", "f"], "t5"),
        ] {
            assert_eq!(db_of(line).as_deref(), Some(db), "{line:?}");
        }
    }

    /// The whole line runs against one database: a `--db` on any side of a
    /// `,` is every side's, and the last on the line wins for all of them.
    #[test]
    fn a_line_of_commands_runs_against_its_last_db() {
        for (line, db) in [
            (&["occur", "a", "--db", "x", ",", "occur", "b"][..], "x"),
            (&["occur", "a", ",", "occur", "b", "--db", "x"], "x"),
            (
                &["occur", "a", "--db", "x", ",", "occur", "b", "--db", "y"],
                "y",
            ),
        ] {
            assert_eq!(db_of(line).as_deref(), Some(db), "{line:?}");
        }
    }

    #[test]
    fn a_separator_ends_the_flags() {
        let Invocation::Single(cli) = parsed(&["note", "jot", "--", "--db", "x"]).unwrap() else {
            panic!("one command");
        };
        assert_eq!(cli.db, None);
    }

    #[test]
    fn a_db_with_no_value_is_still_an_error() {
        for line in [
            &["occur", "f", "--db"][..],
            &["--db", "a", "occur", "f", "--db"],
        ] {
            assert!(parsed(line).is_err(), "{line:?}");
        }
    }

    /// In front of the command they all come off, so none stands where an
    /// alias is looked up. After it `--color` is `setup`'s, so it stays.
    #[test]
    fn every_color_in_front_comes_off_and_none_after() {
        let line = |l: &[&str]| {
            let argv = std::iter::once("datum").chain(l.iter().copied());
            let (rest, flag) =
                crate::config::split_off_global_color_flag(argv.map(String::from).collect());
            (rest[1..].join(" "), flag.join(" "))
        };
        assert_eq!(
            line(&["--color", "always", "--color=never", "al"]),
            ("al".into(), "--color always --color=never".into())
        );
        assert_eq!(
            line(&["setup", "x", "--color", "red"]),
            ("setup x --color red".into(), String::new())
        );
    }
}
