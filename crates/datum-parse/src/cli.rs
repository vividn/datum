//! CLI intent — the parsed shape of a `datum` invocation.
//!
//! [`Cli`] is the top-level `CommandIntent`: global flags plus a
//! [`Command`] variant carrying the subcommand's typed args. The bespoke
//! parser in [`crate::parse`] produces one of these; `datum-commands`
//! consumes it via `dispatch`.
//!
//! All types here are pure data — no derives, no I/O. Convenience
//! methods that reference `datum-commands` render types (e.g.
//! `OutputArgs`, `ConflictStrategy`) live in `datum-commands::args`
//! alongside the re-exports.

use crate::input::{DurationArgs, Matcher, OutputArgs, Show, TimeArgs};

#[derive(Debug)]
pub struct Cli {
    pub db: Option<String>,
    /// `--color always|never` (`Some(true)` / `Some(false)`); `auto`, or no
    /// flag, leaves it to `NO_COLOR`, `CLICOLOR_FORCE` / `FORCE_COLOR` and
    /// the tty.
    pub color: Option<bool>,
    /// `--width N`, the width a list of rows fits (da-ky7m6): `Some(0)`
    /// unlimited, `None` the terminal's when stdout is one, else unlimited.
    pub width: Option<usize>,
    /// `--iso-times`: every time and date cell of the rows in full ISO 8601
    /// (da-9rda8).
    pub iso_times: bool,
    pub command: Command,
}

#[derive(Debug)]
pub enum Command {
    /// No subcommand given — drop into the interactive REPL. Carries no
    /// args because every global flag (`--db`, etc.) already lives on
    /// the outer [`Cli`]. Reached when argv has only global flags (or is
    /// empty after `argv[0]`).
    Repl,
    /// `datum script [FILE]`, and `datum < FILE`: a script of command lines
    /// (da-ygfeh).
    Script(ScriptArgs),
    /// `datum readline [--compact] <command> [args…]`: each line typed runs
    /// `<command> [args…] -- <line>` (da-xloff).
    Readline(ReadlineArgs),
    /// `datum import [FILE|-]`: JSONL rows, one entry a line (da-jouhm).
    Import(ImportArgs),
    /// `datum export --jsonl [FIELD…]`: the rows `import` reads (da-jouhm).
    Export(ExportArgs),
    Occur(LogArgs),
    Start(LogArgs),
    Stop(LogArgs),
    Switch(LogArgs),
    Add(LogArgs),
    /// `datum note <field>` — timeless, auto create_time id (da-r17h).
    Note(LogArgs),
    /// `datum allday <field> [value]` — a whole day's value, `-t` refused
    /// (da-rvvce).
    AllDay(LogArgs),

    Tail(TailArgs),
    /// Show oldest entries — powered by Tail with `oldest_first = true`.
    Head(TailArgs),
    Now(NowArgs),

    Get(GetArgs),
    Delete(DeleteArgs),
    Undo(UndoArgs),
    Redo(RedoArgs),
    Revert(RevertArgs),

    History(HistoryArgs),
    Why(WhyArgs),

    Edit(EditArgs),

    Update(UpdateArgs),
    Merge(UpdateArgs),
    Rekey(UpdateArgs),

    Retime(RetimeArgs),
    /// `datum rename OLD NEW` — a field's entries and spec under another
    /// name (da-ftls7).
    Rename(RenameArgs),

    Spec(SpecCommand),
    Alias(AliasCommand),
    Kit(KitCommand),
    /// `datum conflicts` — the entries whose ops leave a key contested:
    /// list them, resolve one (da-05rkv, da-07594).
    Conflicts(ConflictsCommand),
    /// `datum debug <what>` — test situations made in the current database
    /// (da-4dvk7). Kept off the command list; `datum help debug` has it.
    Debug(DebugCommand),

    /// `track F [CHANGES]` and `ignore F [CHANGES]` (da-ijf3p): `setup F
    /// [CHANGES] --track` / `--ignore`, with `track` or `ignore` set.
    Track(Box<SpecSetArgs>),
    Ignore(Box<SpecSetArgs>),
    /// `attend F [CHANGES]` (da_d2hmrs7h): `track` of a field that is there.
    Attend(Box<SpecSetArgs>),
    /// `finish F [DATA]` (da-udkd3): its FINISHED row, carrying data as a
    /// log's does (da_8fg82ovh).
    Finish(Box<FinishArgs>),

    /// `datum meta <field> <text>` — record an out-of-band protocol
    /// note about how a field is being classified or interpreted.
    /// `datum meta show <field>` lists every note for a field in
    /// `create_time` order. Notes are stored as timeless entries on
    /// the field with `extra_metadata.meta = true`.
    Meta(MetaCommand),

    /// `datum flag <field> [comment] [-t/-d/-y/-q]` — drop a manual
    /// review-later marker on a field at a time point. Stored as a
    /// regular entry carrying `extra_metadata.flag = true` so it
    /// surfaces in `datum check`'s pending-review sweep while
    /// staying out of tail / dayview / now (per da-dnnn Option A).
    Flag(FlagArgs),

    Grep(GrepArgs),
    Check(CheckArgs),

    Count(CountArgs),
    Stats(StatsArgs),
    Ids(IdsArgs),
    /// `datum fields` — every field the database knows, with its spec and
    /// the states it has been logged with.
    Fields(FieldsArgs),
    /// `datum states <field>` — the states a field declares and the states
    /// it has been logged with, each with its count and last use (da-7905t).
    States(StatesArgs),

    Dayview(DayviewArgs),
    Nowview(NowviewArgs),
    /// `datum view <name>` — execute a named SELECT installed via a kit
    /// (or declared by the user) and render the rows. Slice 4 (da-d4t.4).
    View(ViewArgs),

    /// `datum db <subcommand>` — DB-lifecycle group. Houses every database
    /// administration verb: `info` (and `db` alone), `purge`, `backup`, `restore`,
    /// `migrate`, `v2import` (da-33g consolidated the standalone verbs).
    Db(DbCommand),

    Config(ConfigCommand),

    /// `datum sync <…>` — Easy Sync: pairing and syncing over iroh
    /// (da-rugg8), and the core's pipe (da-k329q).
    Sync(SyncCommand),

    /// `dm reparse` — replay each entry's stored `raw_input` through the
    /// current parser, reporting (or fixing with `--fix`) drift between
    /// what the parser produces today vs. the persisted columns.
    Reparse(ReparseArgs),

    /// Hidden: `datum follow-zone` — what datum.day runs as it loads: the
    /// question a log at now would ask where this device is in another zone
    /// than the `timezone` field, or with `timezone_follow = auto` the switch
    /// (da-mvt5i).
    FollowZone,

    /// `datum completions <shell | install | uninstall>` — shell tab
    /// completion (da-bu09u).
    Completions(CompletionsCommand),

    /// `datum install`, `uninstall` and `upgrade`: the binary sets itself
    /// up, takes itself down, and replaces itself with the newest release
    /// (da-uphgn).
    Install(InstallArgs),
    Uninstall,
    Upgrade {
        /// `--check`: only say whether a newer release exists, and whether
        /// the daily upgrade timer is on.
        check: bool,
        /// `--auto` installs the daily upgrade timer, `--no-auto` removes
        /// it (da-f7ckm).
        auto: Option<bool>,
        /// `--to <version>`: the kept release of that version, `3.<minor>.<height>`,
        /// or `3.<minor>` for that minor's newest build, in place of the
        /// newest (da-ec8y8).
        to: Option<String>,
        /// `--force-upgrade` or `--leave-behind`: past a pin another member
        /// set, which a plain upgrade refuses (da-kf328).
        past_pin: Option<PastPin>,
    },
}

/// How `datum upgrade` goes past its sync chain's pin (da-kf328).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PastPin {
    /// `--force-upgrade`: lift the pin, and ask every member to upgrade.
    Force,
    /// `--leave-behind`: this copy alone, the members told as they sync.
    LeaveBehind,
    /// `--daily`, hidden: the daily timer's run, which holds at another
    /// member's pin as at this copy's own, saying so, where a person's
    /// upgrade is refused.
    Daily,
}

impl Command {
    /// The line of a command an array of fields may name (da-p2ro6).
    pub fn log_args(&self) -> Option<&LogArgs> {
        match self {
            Self::Occur(a) | Self::Start(a) | Self::Stop(a) | Self::Switch(a) => Some(a),
            _ => None,
        }
    }

    /// [`log_args`](Self::log_args), to change.
    pub fn log_args_mut(&mut self) -> Option<&mut LogArgs> {
        match self {
            Self::Occur(a) | Self::Start(a) | Self::Stop(a) | Self::Switch(a) => Some(a),
            _ => None,
        }
    }
}

#[derive(Debug, Default)]
pub struct InstallArgs {
    /// `--shell`: the shell to complete for; `None` reads `$SHELL`.
    pub shell: Option<Shell>,
    /// `--daemon`: install the sync daemon even with no database syncing.
    pub daemon: bool,
    pub no_completions: bool,
    /// `--yes` / `--no`: the answer to whether datum upgrades daily, which
    /// it otherwise asks (da-f7ckm).
    pub auto_upgrade: Option<bool>,
}

// ─── Completions ──────────────────────────────────────────────────────────

/// A shell `datum completions` has a script for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    Zsh,
    Bash,
    Fish,
}

impl Shell {
    pub const ALL: [Shell; 3] = [Shell::Zsh, Shell::Bash, Shell::Fish];

    pub fn name(self) -> &'static str {
        match self {
            Shell::Zsh => "zsh",
            Shell::Bash => "bash",
            Shell::Fish => "fish",
        }
    }

    pub fn from_name(name: &str) -> Option<Shell> {
        Shell::ALL.into_iter().find(|s| s.name() == name)
    }
}

#[derive(Debug)]
pub enum CompletionsCommand {
    /// Print the script for a shell.
    Script(Shell),
    /// Write it where the shell autoloads it; `None` detects the shell.
    Install(Option<Shell>),
    Uninstall(Option<Shell>),
}

// ─── Config ───────────────────────────────────────────────────────────────

#[derive(Debug)]
pub enum ConfigCommand {
    Show(ConfigShowArgs),
}

#[derive(Debug, Default)]
pub struct ConfigShowArgs {
    /// The output level the shared layer swept out of argv (da-qt6z).
    /// `--json` is the value `json`; `Show::None` prints nothing.
    pub show: Show,
}

// ─── Info ─────────────────────────────────────────────────────────

#[derive(Debug, Default)]
pub struct InfoArgs {
    pub target: Option<String>,
    pub all: bool,
}

/// `datum reparse <hid>...` — replay one or more named entries' stored
/// `raw_input` through the current parser, diffing the result against
/// the stored columns.
///
/// Closes the persisted-intent loop (da-g5uk): the insert path stamps
/// `raw_input` + `alias_chain` + `parser_version` on every row; this
/// command is the consumer that lets a parser-bug fix retroactively
/// correct already-stored rows. Replay is hermetic to the alias state
/// at write time — `alias_chain` is rehydrated as the resolver, never
/// the live aliases.
///
/// Per da-bkak: reparse operates ONLY on entries the user explicitly
/// names by hid. Walking all entries is out of scope — long-standing
/// data validated by the user is sacrosanct, never bulk-rewritten.
#[derive(Debug, Default)]
pub struct ReparseArgs {
    /// Hids (or slugs / quickIds) of the entries to re-parse. At least
    /// one is required; reparse never walks the entry log implicitly.
    pub hids: Vec<String>,
    /// UPDATE rows where the parser produced a different shape; bumps
    /// `parser_version` and recomputes `content_hash`. Default is dry-run.
    pub fix: bool,
}

// ─── Db (subcommand group) ────────────────────────────────────────────────

#[derive(Debug)]
pub enum DbCommand {
    /// `datum db info [TARGET] [--all]`, and `datum db` alone — health and
    /// metadata of a database (da-demfi; it was the top-level `info`).
    Info(InfoArgs),
    /// `datum db purge` — drop every datum table and rebuild from scratch.
    Purge(DbPurgeArgs),
    /// `datum backup <PATH>` (`db backup`) — dump live entries to JSONL or
    /// tar.gz.
    Backup(BackupArgs),
    /// `datum backup --to DIR | --list DIR | --dry-run` — the Tower of
    /// Hanoi rotation (da-d5cmj).
    BackupRotation(BackupRotationArgs),
    /// `datum backup --auto | --every D | --no-auto | status` (`backup
    /// daemon install | uninstall | status`) — that rotation on a systemd
    /// timer (da-gbac0, da-tsna7).
    BackupDaemon(BackupDaemonAct),
    /// `datum db restore` — replay entries from a backup file.
    Restore(RestoreArgs),
    /// `datum db migrate` — schema migration runner: bare or `run` applies
    /// what is pending; `status`, `edit`.
    Migrate(MigrateCommand),
    /// `datum db v2import` — load a legacy datum CouchDB backup JSON.
    V2import(DbImportArgs),
    /// `datum db config [KEY [true|false]]` — the database's own settings,
    /// entries that sync (da-w6pp2).
    Config(DbConfigArgs),
    /// `datum db attachment [HASH]` — keep the image on stdin, raw or a
    /// `data:` URL, by its hash, printing `attachment:<hash>`; with HASH,
    /// print that one as a `data:` URL (da-wgf4a).
    Attachment(Option<String>),
    /// `datum db rename NEW` — the database `--db` names, under the name
    /// NEW, its sync chain and endpoint key with it (da-o7ay8).
    Rename(String),
    /// `datum db ops export [--vouch]` — every op held, as JSON lines
    /// (da-tllzg); `--vouch` first says they are this install's (da-fx82w).
    OpsExport(bool),
    /// `datum db ops import [FILE | -]` — those lines applied, into a copy
    /// in no sync chain (da-tllzg).
    OpsImport(Option<String>),
}

#[derive(Debug, Default)]
pub struct DbConfigArgs {
    /// The setting named; `None` lists them all.
    pub key: Option<String>,
    /// The value to set it to; `None` prints it.
    pub value: Option<serde_json::Value>,
}

#[derive(Debug, Default)]
pub struct DbPurgeArgs {
    /// `--yes` / `-y` — skip the type-the-database-path confirmation prompt
    /// and purge non-interactively. Required when stdin is not a TTY.
    pub yes: bool,
    /// `--leave` — a chained copy tells its chain it leaves, then is wiped
    /// (da-qjxfx); `--force` with it tells no one.
    pub leave: bool,
    pub force: bool,
    /// `--rejoin` — a chained copy is wiped and stays a member, with its
    /// endpoint key, refetching everything from the chain (da-qjxfx).
    pub rejoin: bool,
}

#[derive(Debug, Default)]
pub struct DbImportArgs {
    pub backup_file: Option<String>,
    pub backup_file_positional: Option<String>,
    pub dry_run: bool,
    /// `--skip-log <path>` — write the full list of skipped docs (with
    /// reason and original id) to this file for triage. The summary always
    /// reports a reason-grouped count; this flag persists the detail.
    pub skip_log: Option<String>,
}

// ─── Logging commands (occur/start/stop/switch/add) ──────────────────────

/// The shared arg bag for all logging verbs. Composed shape (da-e2e
/// Phase A): timing/duration/output flags live in their concern bags so
/// callers can call `args.time.build()`, `args.duration.build()`,
/// `args.output.resolve()` directly. Log-specific extras (keys,
/// slug_keys, conflict, …) remain as direct fields since no shared
/// concern module owns them.
#[derive(Debug, Default)]
pub struct LogArgs {
    pub field_or_verb: String,
    /// This line is one name of an array of fields (`stop a,b`, da-p2ro6):
    /// set after the parse, never by a flag.
    pub in_array: bool,
    pub rest: Vec<String>,
    /// The words after a bare `--`: positionals as typed (da-gqy3b).
    pub verbatim: Vec<String>,
    /// `-y/-q/-d/-t/-z/-T/-D` — composed timing concern.
    pub time: TimeArgs,
    /// `-m/--moment` + the resolved duration — composed duration concern.
    pub duration: DurationArgs,
    /// `-A/--show-all` / `--show` / `-o/--format-string`.
    pub output: OutputArgs,
    /// `-u/--undo` — delete the most recent live entry that matches this
    /// command (same field + state). Re-creates original datum's undo
    /// semantics so the user's `uu` muscle-memory alias (re-run last
    /// command with `-u` appended) reverses the prior insert.
    pub undo: bool,
    /// `-k` and `-K` slots, in the order their flags appear (da-zwp7g).
    pub keys: Vec<String>,
    /// The `-K` slots again, which the slug is built from.
    pub slug_keys: Vec<String>,
    /// `-F` / `--field-key` (da-0csuh): a `-k` slot whose value is
    /// appended to the field, `__`-joined, and not stored (da-vk747) —
    /// `issue -F issue_id ex7` logs `issue__ex7`. Same K / K= / K=val forms.
    pub field_keys: Vec<String>,
    /// `-c` / `--comment`. Repeatable; each flag APPENDS one string to the
    /// `data.comment` array, which is an array however many there are
    /// (da-ult68). Joined into the entry by
    /// [`crate::input::data_args::handle_data_args`].
    pub comment: Vec<String>,
    /// `-R` / `--remainder`: route un-keyed positionals to `<field>` in
    /// `extra_data` instead of the primary `value` column. Mirrors datum's
    /// remainder-bucket override.
    pub remainder: Option<String>,
    /// `-S` / `--string-remainder`: join the remainder positionals into
    /// one space-separated string instead of an array. When supplied
    /// without `-R`/`-C`, "the rest" lands in the `extra_data` bucket
    /// rather than erroring.
    pub string_remainder: bool,
    /// `-C` / `--comment-remainder`: shorthand for `-SR comment` —
    /// remainder positionals join into a single string, appended to the
    /// `data.comment` array.
    pub comment_remainder: bool,
    /// `-I` / `--string-state`: join the remainder positionals into the
    /// entry's state (canonical slot `state.id`) as one space-separated
    /// string — the state-targeting analogue of `-S`. (da-vo0y Feature 1.)
    pub string_state: bool,
    /// `--id`'s template. Once one is given it holds every `-K` too, in the
    /// order given ([`Self::push_id_part`]).
    pub id: Option<String>,
    /// `--id-delimiter` raw CLI value. `None` means "fall through to env /
    /// `datumrc.toml` / built-in default" at the slug-interpolation site;
    /// `Some(_)` is the user's per-invocation override.
    pub id_delimiter: Option<String>,
    /// `-l`/`--last-state` user assertion (or `-L`'s, below).
    ///
    /// * `None` — flag not supplied.
    /// * `Some("<value>")` — `-l <value>`/`--last-state=<value>`; recorded
    ///   as an assertion on the entry's `user_asserted_last_state`, and on
    ///   Stop closes the most recent open block.
    /// * `Some("")` — never from the parser, which requires a value; set
    ///   internally by `end_time=` on a switch that names no state.
    pub last_state: Option<String>,
    /// `-L`/`--ensure-last-state` (da-ovnf9): `last_state` is a CLAIM — the
    /// write lands only if the field holds it, checked in its transaction.
    pub ensure_last_state: bool,
    pub conflict: Option<ConflictStrategyArg>,
    pub update: bool,
    pub merge: bool,
    pub no_metadata: bool,
    /// `--alias <NAME>` — when set, after the command succeeds, persist
    /// `<NAME> -> <canonical-form>` to the alias table. The canonical
    /// form is the original argv with the alias-naming flag (and any
    /// `--alias-overwrite`) stripped.
    pub alias_name: Option<String>,
    /// `--alias-overwrite` — companion to `--alias`. Allows replacing an
    /// existing alias of the same name; without it, a name collision is
    /// an error.
    pub alias_overwrite: bool,
    /// `--dry-run` / `--dryrun` — compute the full effect of the write
    /// (build the would-be Entry, including slug derivation, field
    /// interpolation, conflict detection) and print a preview without
    /// touching the database.
    pub dry_run: bool,
    /// `--if-changed` (switch/start/end only, da-hxmtg) — write nothing
    /// when the field already holds this state at the entry's time.
    pub if_changed: bool,
    /// `--setup` (da-j04cq): this write may create its field where a
    /// covering template's `auto_setup` is false.
    pub setup: bool,
    /// The types the field's spec declares for its keys (da-b2f8o) — not
    /// a flag; filled from the spec before the line is parsed.
    pub key_types: std::collections::BTreeMap<String, crate::input::KeyType>,
}

impl LogArgs {
    /// da-znksm: whether an `add` line's first bare word is its id: where
    /// today the line is refused for having none. So no `-K` or `--id`, no
    /// time (`-T`, a time flag, or an `at=` / `start_time=` /
    /// `end_time=` key, whose instant is the id), and no `-R`/`-S`/`-C`
    /// to take its bare words. A spec's `id_template` is the caller's to
    /// rule out.
    pub fn takes_positional_id(&self) -> bool {
        let timed = |t: &String| {
            matches!(
                crate::input::split_key_value(t),
                Some(("at" | "occur_time" | "start_time" | "end_time", _))
            )
        };
        self.slug_keys.is_empty()
            && self.id.is_none()
            && !self.time.omit_timestamp
            && !self.time.places()
            && !self.rest.iter().any(timed)
            && self.remainder.is_none()
            && !self.string_remainder
            && !self.comment_remainder
    }

    /// Append a part to the id, `__`-joined, as v2's `idParts` (da-14ri0):
    /// the first takes in the `-K`s before it, so `-K a --id %b -K c` is
    /// `%a%__%b%__%c%`.
    pub fn push_id_part(&mut self, part: &str) {
        match &mut self.id {
            Some(id) => {
                id.push_str("__");
                id.push_str(part);
            }
            None => {
                let mut parts: Vec<String> =
                    self.slug_keys.iter().map(|k| slug_key_part(k)).collect();
                parts.push(part.to_string());
                self.id = Some(parts.join("__"));
            }
        }
    }

    /// A `-K`: its key is a part of the id, after any `--id` before it.
    pub fn push_slug_key(&mut self, spec: String) {
        if self.id.is_some() {
            self.push_id_part(&slug_key_part(&spec));
        }
        self.slug_keys.push(spec);
    }

    /// Start from `Default` with `field_or_verb` pre-set — the one field
    /// every logging caller supplies up front.
    pub fn with_field(field_or_verb: impl Into<String>) -> Self {
        Self {
            field_or_verb: field_or_verb.into(),
            ..Self::default()
        }
    }
}

/// A `-K` slot's part of the id: `%key%`, whatever default it carries.
pub fn slug_key_part(spec: &str) -> String {
    let name = spec.split_once('=').map_or(spec, |(n, _)| n);
    format!("%{name}%")
}

/// Mirrors `datum_core::db::ConflictStrategy`; lives here so `datum-parse`
/// stays `datum-core`-free. The `From<ConflictStrategyArg> for
/// ConflictStrategy` conversion lives in `datum-core::db::types`.
///
/// How a log that collides with an entry resolves (da-wudrc): `replace`,
/// `update`, `merge` are v2's `useNew`, `preferNew`, `merge`, and `refuse`
/// its `fail`. A field's spec stores one as `conflict`; `rekey` is a
/// line's alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConflictStrategyArg {
    Replace,
    Update,
    Merge,
    Rekey,
    Refuse,
}

impl ConflictStrategyArg {
    /// The word `--conflict` takes for it, and a spec stores.
    pub fn word(self) -> &'static str {
        match self {
            Self::Replace => "replace",
            Self::Update => "update",
            Self::Merge => "merge",
            Self::Rekey => "rekey",
            Self::Refuse => "refuse",
        }
    }
}

/// `update --strategy`: daydumb's update | merge | rekey, or a row of the
/// original datum's combineData table by its name there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateStrategyArg {
    Update,
    Merge,
    Rekey,
    Combine(crate::combine::Combine),
}

// ─── Read / list commands ─────────────────────────────────────────────────

#[derive(Debug)]
pub struct TailArgs {
    /// Zero, one, or many field names. Comma-separated on the CLI:
    /// `datum tail mood,project` parses to `["mood", "project"]`. Empty = no
    /// filter. Multi-field rows interleave by at in render.
    pub fields: Vec<String>,
    pub count: Option<usize>,
    pub metric: String,
    pub reverse: bool,
    pub columns: Vec<String>,
    /// `-y/-q/-d/-t` — composed timing concern. Tail does not expose
    /// `-z/-T/-D`; the parser strips those specs when building the
    /// registry.
    pub time: TimeArgs,
    /// Take the first N (oldest) instead of the last N (newest). Powers
    /// `datum head`, which routes through tail with this flag set.
    pub oldest_first: bool,
    pub watch: Option<f64>,
    /// `--table`: force the legacy columnar view (time | field | state | dur |
    /// hid). Default is the info-line renderer matching `show_create` /
    /// `show_update`. Auto-enabled when `--column` or a non-hybrid `--metric`
    /// is set — those are tabular concerns.
    pub table: bool,
    /// `field:state` form (da-plbb): when set, `tail` renders state-blocks
    /// (start/end/dur) for periods where `fields[0]` was in the matching
    /// state. Parsed from the positional by splitting on the first `:`
    /// and then on `,` to form the parallel-state array. Mutually
    /// exclusive with the comma-separated multi-field form — when the
    /// positional contains `:`, the whole token is treated as a
    /// state-filter, not as a field list. Stored as raw strings;
    /// normalization happens in the command layer at compare time.
    pub state_filter: Option<Vec<String>>,
    /// `--show-meta`: bring back the meta fields' entries — specs, layouts,
    /// aliases, views, kit commands and kit index definitions (da-lc26c,
    /// da-b3752, da-fwwtn) — which an unnamed tail leaves out, as `_N`
    /// does. A flag marker or meta note is listed either way (da-9e02u).
    pub show_meta: bool,
    /// `--above <ID>`: only the rows listed above that entry, whatever the
    /// page that listed it (da-mhcla). Unlike `-t` it tells two rows at one
    /// instant apart.
    pub above: Option<String>,
    /// `--below <ID>`: only the rows listed below that entry (da-lqz3j),
    /// `--above`'s other side; with `head`, the nearest of them.
    pub below: Option<String>,
    /// `--since <TIME>`: only the rows at or after it, `count`'s grammar
    /// (da-lqz3j). With `-t`, the rows between the two.
    pub since: Option<String>,
    /// `--state <STATE>`, repeatable: only the entries in one of these states
    /// (da-w48r3), each read as a state on the line is, so `a,b` and the
    /// bracket form are any of their elements; an array state is in each of its own.
    pub states: Vec<String>,
    /// `-A/--show-all` / `-o/--format-string`, plus the swept `--show`.
    ///
    /// `--show json` (da-c7uw's `--json`) emits one named object per row
    /// instead of the human table. The table's column set is a display
    /// decision and has changed under scripts that position-parsed it;
    /// this is the shape consumers are meant to read. With `--watch` the
    /// rows stream as JSON Lines, one document per changed frame.
    pub output: OutputArgs,
}

impl Default for TailArgs {
    fn default() -> Self {
        Self {
            fields: Vec::new(),
            state_filter: None,
            count: None,
            metric: "hybrid".to_string(),
            reverse: false,
            columns: Vec::new(),
            time: TimeArgs::default(),
            oldest_first: false,
            watch: None,
            table: false,
            show_meta: false,
            above: None,
            below: None,
            since: None,
            states: Vec::new(),
            output: OutputArgs::default(),
        }
    }
}

#[derive(Debug, Default)]
pub struct GetArgs {
    /// Optional. When omitted, callers default to the `_LAST` quickId
    /// token (resolves against the last-accessed pointer). Repurposed
    /// as the `<field>` positional in search mode (`matchers` non-empty).
    pub id_or_slug: Option<String>,
    pub pretty: bool,
    /// da-xxqdb: `--backlinks`, the records referring to the field's.
    pub backlinks: bool,
    /// `-A/--show-all` / `--show` / `-o/--format-string`.
    pub output: OutputArgs,
    /// da-yhh1: matcher tokens (`k=v`, `k>v`, `k=gte=v`, …) supplied
    /// after the positional. When non-empty the dispatcher routes to
    /// the search path; when empty the existing quickId resolve runs.
    pub matchers: Vec<Matcher>,
}

impl GetArgs {
    /// Start from `Default` with the positional id/slug pre-set. The bare
    /// `datum get` form uses `GetArgs::default()` directly.
    pub fn with_id(id_or_slug: impl Into<String>) -> Self {
        Self {
            id_or_slug: Some(id_or_slug.into()),
            ..Self::default()
        }
    }
}

// ─── Mutation (update / merge / rekey) ────────────────────────────────────

#[derive(Debug, Default)]
pub struct UpdateArgs {
    /// Optional. When omitted, callers default to the
    /// `_LAST_WITH_PROTECTION` quickId token (resolves against the
    /// last-accessed pointer, refusing if it's > 15 min stale).
    pub id_or_slug: Option<String>,
    pub rest: Vec<String>,
    /// The words after a bare `--`: positionals as typed (da-gqy3b).
    pub verbatim: Vec<String>,
    pub strategy: Option<UpdateStrategyArg>,
    pub id: Option<String>,
    /// `--id-delimiter` raw CLI value. `None` falls through to env /
    /// `datumrc.toml` / built-in default at the slug-interpolation site.
    pub id_delimiter: Option<String>,
    pub keys: Vec<String>,
    /// `-c` / `--comment`. Repeatable: a single flag yields a string, two
    /// or more yield an array — see [`LogArgs::comment`].
    pub comment: Vec<String>,
    /// `-C` / `--comment-remainder`: the words after the id are one
    /// appended comment.
    pub comment_remainder: bool,
    pub dry_run: bool,
    /// `--no-atomic`: of several entries, write those that can be and name the
    /// rest; the default writes all or none (docs/dev/cli.md).
    pub no_atomic: bool,
    /// `-A/--show-all` / `--show` / `-o/--format-string`.
    pub output: OutputArgs,
}

/// `datum script [FILE|-] [--atomic | --allow-partial] [--dry-run] [--now T]
/// [--tz ZONE] [--db DB]` (da-ygfeh).
/// `datum import [FILE|-] [--csv [--field F]] [--allow-partial] [--dry-run]
/// [--tz ZONE] [--schema]` (da-jouhm, da-tkppz).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ImportArgs {
    /// The rows; `None` or `-` is stdin.
    pub file: Option<String>,
    /// Write the rows that read, though another did not.
    pub allow_partial: bool,
    pub dry_run: bool,
    /// The zone a time that names none is read in, as `TZ` would say.
    pub tz: Option<String>,
    /// Print the rows' JSON Schema, and import nothing.
    pub schema: bool,
    /// The file is CSV: a header row, then a row an entry.
    pub csv: bool,
    /// `--field F`: every CSV row's field, for a file with no `field` column.
    pub field: Option<String>,
}

/// `datum export --jsonl [FIELD…]` (da-jouhm).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ExportArgs {
    pub fields: Vec<String>,
}

/// `datum readline`'s words: its own flags, then its base command's.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ReadlineArgs {
    /// The base command and its args, run with each line after `--`.
    pub base: Vec<String>,
    /// `--compact`: a terminal starts in the compact view (da-1lnm4).
    pub compact: bool,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ScriptArgs {
    /// The script; `None` or `-` is stdin.
    pub file: Option<String>,
    /// Every line or none, one `undo` for them all.
    pub atomic: bool,
    /// Go on past a line that fails.
    pub allow_partial: bool,
    pub dry_run: bool,
    /// Every «now» of the script is this one instant, read as `-t` reads.
    pub now: Option<String>,
    /// The zone every line reads its times in, as `TZ` would say.
    pub tz: Option<String>,
    pub db: Option<String>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct RenameArgs {
    pub old: String,
    pub new: String,
    /// `--state` (da-zbkqb): OLD and NEW are states of this field.
    pub field: Option<String>,
    /// `--dry-run`: say what would move, and move nothing.
    pub dry_run: bool,
    /// `--merge`: NEW may exist, and takes OLD's entries (da-icna7).
    pub merge: bool,
}

#[derive(Debug, Default)]
pub struct RetimeArgs {
    /// Optional. When omitted, the command resolves against `_LAST`
    /// (matching the update/merge/delete/undo default).
    pub slug: Option<String>,
    /// ISO-8601 duration shift relative to the current at.
    /// Mutually exclusive with `time` / `relative` (the parser enforces).
    pub offset: Option<String>,
    /// Time-arg group (`-t`/`-y`/`-q`/`-d`/`-z`/`-D`/`-T`), with the
    /// positional time in the `-t` slot (da-jix52). When no flag in the
    /// group is set, the command treats the request as "set to now".
    pub time: TimeArgs,
    pub field: Option<String>,
    pub after: Option<String>,
    pub before: Option<String>,
    /// `-r`/`--relative`: read `time` as a pure shift of the entry's
    /// at — `-y` moves it a day and keeps its clock.
    pub relative: bool,
    /// `--no-atomic`: of several entries, write those that can be and name the
    /// rest; the default writes all or none (docs/dev/cli.md).
    pub no_atomic: bool,
    /// A time flag (`-t`/`-q`/`-y`/`-d`/`-D`) was typed, the positional
    /// aside: without `-r` they read from now, as a log's do, and a
    /// positional alone from the entry's own time (da-1f9d5).
    pub time_flags: bool,
    /// `--show` / `-A` / `-o`: each moved row echoes as a write does (da-amc4h).
    pub output: OutputArgs,
}

#[derive(Debug)]
pub struct EditArgs {
    /// Optional. When omitted, the command edits `_LAST`, asking first when
    /// the pointer is stale (da-llcb7).
    pub id_or_slug: Option<String>,
    /// `-A/--show-all` / `--show` / `-o/--format-string`.
    pub output: OutputArgs,
}

#[derive(Debug, Default)]
pub struct DeleteArgs {
    /// Optional. When omitted, `delete` targets `_LAST` — plainly, with no
    /// protection window (da-s6no). Past ten minutes it warns on stderr with
    /// the pointer's age and proceeds; `datum undo` is the way back.
    pub id_or_slug: Option<String>,
    pub dry_run: bool,
    /// `--no-atomic`: of several entries, write those that can be and name the
    /// rest; the default writes all or none (docs/dev/cli.md).
    pub no_atomic: bool,
    /// `--all`: every live entry, as one command — one step of the undo
    /// stack, so a bare `undo` brings them all back (da-97gth).
    pub all: bool,
    /// `--keep-meta`, with `--all`: spare what `tail --show-meta` adds —
    /// specs, layouts, aliases, views, commands, indexes, kits, flags and
    /// `datum meta` notes.
    pub keep_meta: bool,
    /// `-c` / `--comment`: why — appended to each row's `data.comment` as
    /// `deleted: <why>` in the transaction that tombstones it (da-ult68).
    pub comment: Option<String>,
    /// `-A/--show-all` / `--show` / `-o/--format-string`.
    pub output: OutputArgs,
}

/// `datum undo [ID_OR_SLUG[,ID_OR_SLUG]...] [--to-version N]` — one step back along the
/// entry's history trail.
///
/// There is no staleness flag here any more (da-s6no): `undo` used to refuse
/// a `_LAST` pointer older than fifteen minutes unless `--force` was given,
/// and to hunt tombstones only inside `--window`. Both were gates on a
/// reversible operation, and `redo` made them cost more than they saved —
/// `undo` now always proceeds and warns instead. `--force` is still accepted
/// and parsed into nothing, so scripts carrying it keep working (`delete --force`
/// is gone: da-286x); `--window` took a value and is refused with a message that says
/// what replaced it.
#[derive(Debug, Default)]
pub struct UndoArgs {
    /// `--skip-changed`: undo leaves the entries another copy changed
    /// since as they are and takes back the rest (da-e3be3).
    pub skip_changed: bool,
    /// `-A/--show-all` / `--show` / `-o/--format-string`.
    pub output: OutputArgs,
}

/// `datum redo`: what the last `undo` took back, put back. It takes no name.
#[derive(Debug, Default)]
pub struct RedoArgs {
    /// `--dry-run`: step nothing, print nothing, and exit as the redo would —
    /// 0 when something lies ahead, 1 when there is nothing to redo. What the
    /// web's redo button asks before it lights (da-zq91a).
    pub dry_run: bool,
    /// `-A/--show-all` / `--show` / `-o/--format-string`.
    pub output: OutputArgs,
}

/// `datum revert <HID|FIELD>[,…] [--to-version N]`: each entry stepped back to
/// its previous state, or each field's last command taken back, as one command
/// on the undo stack (da-k5vg1).
#[derive(Debug, Default)]
pub struct RevertArgs {
    pub id_or_slug: String,
    pub to_version: Option<u32>,
    /// `-A/--show-all` / `--show` / `-o/--format-string`.
    pub output: OutputArgs,
}

#[derive(Debug)]
pub struct HistoryArgs {
    pub id_or_slug: String,
    pub version: Option<u32>,
    pub diff: Option<Vec<u32>>,
    /// The output level the shared layer swept out of argv (da-qt6z).
    /// `--json` is the value `json`; `Show::None` prints nothing.
    pub show: Show,
}

#[derive(Debug)]
pub struct WhyArgs {
    pub id_or_slug: String,
    pub full: bool,
}

// ─── Spec / alias management ──────────────────────────────────────────────

/// `datum setup [FIELD] [CHANGES]` (da-ez40f): no subcommands — the shape
/// of the line says which of these it is.
#[derive(Debug)]
pub enum SpecCommand {
    /// `datum setup [--tag T]` — the fields that have a spec.
    List { tag: Option<String> },
    /// `datum setup <FIELD>` — its spec as a block; `--json` as JSON.
    Show { field: String, show: Show },
    /// `datum setup <FIELD> <CHANGES>` — apply them.
    Set(Box<SpecSetArgs>),
    /// `datum setup <FIELD> --delete` — delete the spec document.
    Delete { field: String, show: Show },
    /// `datum setup --premade` — the premade examples; `--json` the whole file.
    Premade { show: Show },
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpecSetArgs {
    pub field: String,
    /// The echo's level: `--show json` echoes the spec entry (da-ez40f).
    pub show: Show,
    /// `--from-json <JSON>` — the whole spec body, replacing the existing
    /// one. Spelled `--json` until da-qt6z made that the global
    /// `--show json`; vividn picked the new name.
    pub from_json: Option<String>,
    /// `--verb <occur|start|switch|add>` — what a bare press of the
    /// field means. Required when the spec is being created (da-c8mh).
    pub verb: Option<String>,
    /// `--states a,b,c` — exactly these, in this order (da-f9bky); `''`
    /// clears. A state kept keeps its own, one dropped loses it.
    pub states: Option<Vec<String>>,
    /// `--add-state S` — appended if absent; `--remove-state S` — dropped
    /// with its colour, glyph, description, keys and assigns.
    pub add_states: Vec<String>,
    pub remove_states: Vec<String>,
    /// `--archive-state S` — dropped from the list, keeping what it carries
    /// for its past rows (da-tdpjf).
    pub archive_states: Vec<String>,
    pub color: Option<String>,
    /// Per-state colors in `STATE=COLOR` form. An empty COLOR clears the
    /// entry — the clear convention shared by all `STATE=VALUE` flags here.
    pub state_colors: Vec<String>,
    /// Per-state descriptions in `STATE=TEXT` form (da-zwqk). Mirrors
    /// `state_colors`, including empty-TEXT-clears. Empty by default.
    pub state_descriptions: Vec<String>,
    /// Per-state keys in `STATE=KEY` form (da-cej7q): the flags naming a
    /// state give its whole key list, as `--data-key` gives the field's;
    /// `STATE=` clears the ones before it.
    pub state_keys: Vec<String>,
    /// Per-state assigned keys in `STATE=KEY=VALUE` form (da-ulc0v); an
    /// empty VALUE removes the key.
    pub state_assign: Vec<String>,
    /// `--state-lookup-field <F>` — the field a bare state names a
    /// document of (da-f9jyv). An empty value clears it.
    pub state_lookup_field: Option<String>,
    pub id_template: Option<String>,
    pub description: Option<String>,
    pub track: bool,
    pub ignore: bool,
    /// `track` / `ignore`'s time flags, `-y -q -d -t -z` (da-l0we0): when
    /// the status row it writes says the field began being tracked or
    /// ignored. `setup` takes none; the spec itself is timeless.
    pub time: crate::input::TimeArgs,
    /// `-K`/`--id-key` and `-k`/`--data-key`: a slot added to its list, or
    /// given its new spelling in its place, as `track`'s (da-f9bky).
    pub id_keys: Vec<String>,
    pub data_keys: Vec<String>,
    /// `--remove-key K` — K gone from wherever the field declares it.
    pub remove_keys: Vec<String>,
    /// `--assign KEY=VALUE` / `--id-assign KEY=VALUE` (da-ulc0v): an
    /// assigned key, merged into the spec's map; an empty VALUE removes it.
    pub assign: Vec<String>,
    pub id_assign: Vec<String>,
    /// `--no-autoalias` / `--autoalias`: the spec's `no_autoalias`; `None`
    /// leaves the existing value.
    pub no_autoalias: Option<bool>,
    /// `--key-type KEY=TYPE` (da_xf1obsvv): a declared key's `value_type`;
    /// an empty TYPE clears it.
    pub key_types: Vec<String>,
    /// `--key-order a,b,c`: the slots in this order, any not named after them.
    pub key_order: Option<Vec<String>>,
    /// `--take-word S` / `--leave-word S` (da-wsvvv): state S's word goes
    /// to this field over one set up before it, or no longer does.
    pub take_words: Vec<String>,
    pub leave_words: Vec<String>,
    /// `--y N` — vertical position on the dayview/nowview, fraction
    /// `[0.0, 1.0]`, `''` clearing it to the `md5(field)` hash; `None`
    /// leaves the existing value.
    pub y: Option<Option<f64>>,
    /// `--height N` — row height as a fraction of the dayview's data area,
    /// `''` clearing it to `0.12`; `None` leaves the existing value.
    pub height: Option<Option<f64>>,
    /// `--relative-to F` (da_xf1obsvv): the field its lane is anchored to,
    /// `''` freeing it; `--anchor-pos` and `--anchor-size`, the ratios to
    /// that lane, are 0 and 1 until set.
    pub relative_to: Option<String>,
    pub anchor_pos: Option<f64>,
    pub anchor_size: Option<f64>,
    /// `--anchorable` / `--not-anchorable`: the spec's `anchorable`.
    pub anchorable: Option<bool>,
    /// `--labels SHOW=AT,…`: exactly these labels on its marks.
    pub labels: Option<Vec<String>>,
    /// Stacking order. Higher values render on top; `''` clears it to the
    /// resolved `y`. `None` leaves the existing value.
    pub z_index: Option<Option<f64>>,
    /// `--tags a,b`, `--add-tag T`, `--remove-tag T`: the states' three
    /// operations, on the tags (da-f9bky).
    pub tags: Option<Vec<String>>,
    pub add_tags: Vec<String>,
    pub remove_tags: Vec<String>,
    /// `setup --tag T`, the listing's filter; refused beside a field.
    pub list_tags: Vec<String>,
    /// `--only-listed-keys` / `--any-keys` (da-eqb30): the spec's
    /// `only_listed_keys`; `None` leaves the existing value.
    pub only_listed_keys: Option<bool>,
    /// `--only-listed-states` / `--any-states` (da-eqb30): the spec's
    /// `only_listed_states`; `None` leaves the existing value.
    pub only_listed_states: Option<bool>,
    /// `--remainder <KEY>` (da-eqb30): where the field's leftover words
    /// go, as `-R <KEY>` would send them. An empty value clears it.
    pub remainder: Option<String>,
    /// `-S` / `-C`, as `track`'s (da-zqnt3): with `-R`, either names the
    /// whole route of the leftover words.
    pub string_remainder: bool,
    pub comment_remainder: bool,
    /// `--never-false` / `--allow-false` (da-cwieh): the spec's
    /// `never_false`; `None` leaves the existing value.
    pub never_false: Option<bool>,
    /// `--hide` / `--draw` (da-bbhlp): the spec's `render`, false on every
    /// picture or none; `None` leaves the existing value.
    pub hide: Option<bool>,
    /// `--auto-setup true|false|''` (da-j04cq): a template's
    /// `auto_setup`, `''` clearing it; `None` leaves the existing value.
    pub auto_setup: Option<Option<bool>>,
    /// `--conflict replace|update|merge|refuse|''` (da-wudrc): the spec's
    /// `conflict`, `''` clearing it; `None` leaves the existing value.
    pub conflict: Option<Option<ConflictStrategyArg>>,
    /// `--key-conflict KEY=S` (da-c2nwv): a data key's own strategy over
    /// the field's, `None` clearing it.
    pub key_conflicts: Vec<(String, Option<ConflictStrategyArg>)>,
    /// `--symbol <CHAR>` — what the field's occur dots draw instead of a
    /// circle (da-gzowt). An empty value clears it.
    pub symbol: Option<String>,
    /// `--state-symbol STATE=CHAR`, the `state_colors` shape and clear
    /// convention.
    pub state_symbols: Vec<String>,
    /// `--symbol-by <KEY>` — the data key whose value picks the symbol. An
    /// empty value clears it, map and all.
    pub symbol_by: Option<String>,
    /// `--symbol-map VALUE=CHAR` — one entry of the `--symbol-by` map; an
    /// empty CHAR removes the entry.
    pub symbol_map: Vec<String>,
    /// `--icon <FILE>` — an `.svg` the dayview draws for the field's dots
    /// (da-45wgz), or the `<svg>` itself. An empty value clears it.
    pub icon: Option<String>,
    /// `--symbol-scale <N>` — an occur dot's height, a multiple of the
    /// standard dot's, whatever its lane (da-c05v1, da-ijjjn). Positive;
    /// 1 clears it.
    pub symbol_scale: Option<f64>,
    /// `--symbol-aspect <N>` — the dot's width over its height. Positive;
    /// 1 clears it.
    pub symbol_aspect: Option<f64>,
}

/// `List { names }` prints each alias name a shell alias can take, one a
/// line; `Install` prints the rc-file loop that reads them (a shell alias
/// for every name no command already has); `Uninstall` removes exactly
/// that loop from the rc file.
#[derive(Debug)]
pub enum AliasCommand {
    Show {
        name: String,
    },
    /// `yes`: run in a command's place, as `--yes` confirms, unasked.
    Set {
        name: String,
        expansion: String,
        yes: bool,
    },
    /// `field`: only those that relate to it, or may (`--field`).
    List {
        show: Show,
        names: bool,
        field: Option<String>,
    },
    Remove {
        name: String,
    },
    Install {
        shell: String,
    },
    Uninstall {
        shell: String,
    },
}

// ─── Kit (da-d4t.1) ────────────────────────────────────────────────────────

#[derive(Debug)]
pub enum KitCommand {
    /// `datum kit install <path>` — parse a kit TOML and upsert its field
    /// specs. Existing rows for the same field win unless `--force`.
    Install(KitInstallArgs),
    /// `datum kit export <name> [path]` — serialize the kit's installed
    /// rows back to TOML. None path → stdout.
    Export(KitExportArgs),
    /// `datum kit list` — installed kits + per-kit field counts.
    List,
    /// `datum kit uninstall <name>` — remove every row tagged with this
    /// kit's id; user-declared rows untouched.
    Uninstall(KitUninstallArgs),
    /// `datum kit show <name>` — the kit's installed contents, for reading,
    /// with each index definition that failed to build on this device.
    Show { name: String },
}

#[derive(Debug)]
pub struct KitInstallArgs {
    pub path: String,
    /// When true, conflicting field rows are overwritten and re-tagged
    /// with this kit's id.
    pub force: bool,
    /// When true, auto-approve the index trust prompt (used for
    /// non-interactive shells / CI). Without `--yes`, the dispatcher
    /// prints the proposed indices and reads y/N from stdin.
    pub assume_yes: bool,
    /// Print the kit's name and what it brings, and write nothing — what a
    /// caller asks before it answers the trust prompt itself (the browser).
    pub dry_run: bool,
    /// `--set NAME=VALUE`: the kit's parameters (da-netk8).
    pub set: std::collections::BTreeMap<String, String>,
}

#[derive(Debug)]
pub struct KitExportArgs {
    pub name: String,
    /// Output file. None → write to stdout.
    pub path: Option<String>,
}

#[derive(Debug)]
pub struct KitUninstallArgs {
    pub name: String,
}

// ─── Sync (da-k329q, regrouped da-aam46) ───────────────────────────────────

#[derive(Debug, PartialEq, Eq)]
pub enum SyncCommand {
    /// `datum sync [-v | --verbose]` — sync with every member once, then one
    /// line of status; `verbose` adds each session's route and time, and an
    /// offline member's error (da-a4fxr), and on stderr each step as it comes.
    Now {
        verbose: bool,
    },
    /// `datum sync status [--show-revoked] [--json]` — per member, how this copy
    /// stands with it (da-rcb5m). A revoked member only with `--show-revoked` or
    /// `--json` (da-73gyz).
    Status {
        show: Show,
        show_revoked: bool,
        /// Hidden: datum.day's reads, on every sync, draw grants from `sync
        /// grid` and open no other database for them (da-pofki).
        no_grants: bool,
    },
    /// `datum sync pin <VERSION> | unpin [--admin-key <FILE>]` (da-w8zp5): the
    /// version no member of the chain upgrades past, recorded in the chain;
    /// `None` unpins.
    Pin {
        version: Option<String>,
        admin_key: Option<String>,
    },
    /// `datum sync chain upgrade` (da-w8zp5): ask every member to upgrade to
    /// the newest release now, each fetching and verifying it itself, as far
    /// as the pin.
    Upgrade,
    /// `datum sync pause | resume` (da-wlbyx): this copy's, never synced.
    Pause,
    Resume,
    /// `datum sync relay [<URL> | --unset]` (da-yts41): the iroh relay this
    /// copy connects through, kept in it and never synced; bare, which.
    /// `set` is `Some(None)` for `--unset`.
    Relay {
        set: Option<Option<String>>,
    },
    /// `datum sync chain invite [--reader | --writer] [--fields <F,…> | --kit <KIT>]
    /// [--qr] [--expires <DUR>] [--label <L>] [--admin-key <FILE>]` — an
    /// invite any member can admit, served until redeemed; on a copy in no
    /// chain, it starts an open one (da-6177s). `--reader` admits a reader
    /// (da-9yvb6), `--writer` a writer (da-o5o6m), and a filter either sent
    /// only those fields (da-u81u1).
    /// `--label` names this copy (da-ey3hz), `--user` the person using it
    /// (da-xza37); a first invite on a terminal asks for either not given.
    /// `--for` names another person whose device it admits, as a reader, with
    /// a vault grant of their own (da_31jt4m03).
    Invite {
        person: Option<String>,
        role: SyncRole,
        filter: Option<SyncFilter>,
        qr: bool,
        expires_secs: u64,
        label: Option<String>,
        user: Option<String>,
        admin_key: Option<String>,
    },
    /// `datum sync chain join [<TICKET>] [--label <L>] [--user <U>]` — redeem
    /// an invite (the ticket from stdin when not given) and sync, joining as
    /// `--label` or with none, its label assembled by the chain (da-xijlw),
    /// and as `--user`'s person (da-xza37); on a terminal it asks for either
    /// not given.
    Join {
        ticket: Option<String>,
        label: Option<String>,
        user: Option<String>,
    },
    /// `datum sync chain agent --level full|light|write [--write]
    /// [--any-entry] [--window <DUR>] [--fields <F,…>] [--label <L>]
    /// [--expires <DUR>] [--admin-key <FILE>] [--json]` (da-bdyor): a new
    /// device key, a standing admission for it with the level's role and
    /// filter, and the code that restores a copy of it: `datum-agent:…`.
    Agent {
        label: String,
        /// `full`, `light` or `write`, for its words.
        level: String,
        role: SyncRole,
        filter: Option<SyncFilter>,
        /// It changes any entry of its fields, not only its own (da-10145).
        any_entry: bool,
        expires_secs: Option<u64>,
        admin_key: Option<String>,
        show: Show,
    },
    /// `datum sync restore [<CODE>]` (da-bdyor): a fresh copy of the agent
    /// whose code it is (else `DATUM_AGENT_CODE`), admitted by its standing
    /// admission, synced at its level.
    Restore {
        code: Option<String>,
    },
    /// `datum sync chain leave [--force] [--dry-run]` — leave this copy's
    /// chain, keeping every entry, under a new endpoint key (da-j8c4l), once
    /// a member holds its departure; `--force` leaves telling no one
    /// (da-dsob1). Hidden
    /// `--alone`: the leave `join` makes to join another chain, only of a
    /// copy holding nothing but its own data, keeping its key (da-h7pnc).
    /// `--dry-run` only says whether it may.
    Leave {
        alone: bool,
        dry_run: bool,
        force: bool,
    },
    /// `datum sync chain purge (--data | --all) [--yes] [--admin-key <FILE>]`
    /// (da-qzrj9): every copy drops every entry, op and history; `--all`
    /// dissolves the chain too. Without `--yes` it says who is told when.
    Purge {
        all: bool,
        yes: bool,
        admin_key: Option<String>,
    },
    /// `datum sync chain list [--show-revoked] [--json]` — the chain's admins and
    /// endpoints, a revoked one only with `--show-revoked` or `--json` (da-73gyz).
    Members {
        show: Show,
        show_revoked: bool,
    },
    /// `datum sync chain rename [<WHO>] (<LABEL> | --unset) [--admin-key
    /// <FILE>]` — relabel this copy (no admin needed), or another member
    /// (an admin act in a locked chain); `--unset` (no LABEL) goes back to
    /// the label assembled from what it runs on (da-xijlw). `--user <U>`
    /// (this copy only, LABEL then optional) keeps U as this install's
    /// username and describes this copy by it (da-xza37). datum.day's,
    /// unlisted: `--check` only says whether LABEL is one a member may
    /// carry, before a join (da-uyyyg).
    Rename {
        who: Option<String>,
        /// `None` keeps the label (`--user` alone); `Some(None)` unsets it.
        label: Option<Option<String>>,
        user: Option<String>,
        admin_key: Option<String>,
        check: bool,
    },
    /// `datum sync chain ack [<WHO> | --all]` — acknowledge a notice: a new
    /// endpoint or admin, or (`unlock`) the chain's unlocking. Bare, the one
    /// pending; `--all`, every one pending, each named.
    Ack {
        who: Option<String>,
        all: bool,
    },
    /// `datum sync chain rekey` — a new endpoint key for this copy (da-p79vq).
    Rekey,
    /// `datum sync chain reenter` (da-vcu8a) — a copy a newer datum migrated
    /// past its chain made a copy at this datum's version again: its file
    /// kept whole beside it, the chain refetched, and what it made that no
    /// member held replayed, what this datum cannot hold named. Run before the
    /// database opens, as it will not.
    Reenter,
    /// `datum sync chain expel <WHO> [--unjoin] [--wipe] [--yes]`,
    /// `datum sync chain role <WHO> member|reader|writer [--fields <F,…> | --kit <KIT>]`, `datum sync admin add <KEY>
    /// [--label <L>] [--allow-unproven]`, `datum sync admin remove <WHO> [--allow-unlock]`,
    /// each `[--admin-key <FILE>]` — a signed act on the chain.
    Admin {
        act: SyncAdminAct,
        who: String,
        label: Option<String>,
        admin_key: Option<String>,
        /// `admin remove` of the last admin opens the chain again.
        allow_unlock: bool,
        /// `admin add` of an account key no account signed in here proves
        /// locks an open chain under it with no question (da-dlguk).
        allow_unproven: bool,
    },
    /// `datum sync admin list [--json]` — the chain's admins.
    AdminList {
        show: Show,
    },
    /// Hidden: `datum sync --as <ENDPOINT> <…>` — a `sync` command run as the
    /// copy whose endpoint id that is, the one datum.day's session began as:
    /// on a file whose key is another by now (purged, rekeyed, left its
    /// chain) it fails and writes nothing (da-otz0d).
    As(String, Box<SyncCommand>),
    /// Hidden: `datum sync pipe vector [--provisional]` — this copy's
    /// version vector as JSON; with `--provisional`, a round's request,
    /// `{"vector": …, "provisional": …}`, the seqs it holds only
    /// provisionally beside it, per endpoint as runs (da-x5k3x).
    Vector {
        provisional: bool,
    },
    /// Hidden: `datum sync pipe ops [--since <VECTOR>]` — every op the
    /// vector lacks (all of them without one), one JSON line each.
    /// `--no-overlap` leaves out the one op a pipe adds to catch a shared
    /// key: what a session sends, for datum.day's transport (da-6kpj5).
    /// `--peer <ENDPOINT>`: what a session with that member is sent — a
    /// filtered reader, only its fields (da-u81u1). `--limit <N>`: a
    /// session's round, the N lowest by HLC (da-ymgiv), past the `--skip <N>`
    /// lowest, which another peer brings (da_vyivb6v4). `--asked <RUNS>`:
    /// the seqs the peer holds only provisionally, per endpoint as runs,
    /// whose signed ops go too (da-x5k3x).
    Ops {
        since: Option<String>,
        asked: Option<String>,
        overlap: bool,
        peer: Option<String>,
        skip: usize,
        limit: Option<usize>,
    },
    /// Hidden: `datum sync pipe apply [--json]` — apply op lines from stdin.
    Apply {
        show: Show,
    },
    /// Hidden: `datum sync pipe records` — the chain's records as this copy
    /// holds them, one op line each (da-2u95o).
    Records,
    /// Hidden: `datum sync pipe hold` — hold the chain's records on stdin, a
    /// peer's across a sync floor, refusing any other line (da-52vdj).
    Hold,
    /// Hidden: `datum sync pipe standing --chain <ID>` — sign this copy's
    /// own claim to that chain's standing admission, by the device whose
    /// secret is hex on stdin, and print the proof a dial carries (da-tkbtu).
    Standing {
        chain: String,
    },
    /// Hidden: `datum sync pipe known` — where this copy last saw each copy
    /// it syncs with, one address line each, then this copy's signed word
    /// that it reaches the chain now and the newest held of each other
    /// member, a `presence` line each: datum.day's `known` (da-tvv4j).
    Known,
    /// Hidden: `datum sync pipe verify [--ordered] [--verbose] [--peer
    /// <ENDPOINT>]` — the state hash, summed, or ordered as a copy before
    /// da-9ln3s sends it, and per column of the ordered one; over what this
    /// copy shares with a peer, when either is a filtered reader (da-u81u1).
    Verify {
        ordered: bool,
        verbose: bool,
        peer: Option<String>,
    },
    /// Hidden: `datum sync pipe digest [--peer <ENDPOINT>]` — the state
    /// hash and, by hid, each row's own, as JSON: what a `sync diff`
    /// compares (da-n0ruf).
    Digest {
        peer: Option<String>,
    },
    /// Hidden: `datum sync pipe held [--peer <ENDPOINT>]` — for the hids
    /// on stdin (a JSON array), the row and the ops this copy holds of each.
    Held {
        peer: Option<String>,
    },
    /// `datum sync diff <WHO> [--json]` (da-n0ruf): the entries this copy
    /// and one member hold differently, each with the columns that differ,
    /// both values, and the ops each side holds for it. Changes nothing.
    Diff {
        who: String,
        show: Show,
    },
    /// `datum sync refold [--dry-run] [--json]` (da-n0ruf): write every row
    /// that is not what its ops fold to again from its ops. Signs no op.
    /// `--dry-run` (da-g8wj9) says what each would lose and writes nothing.
    Refold {
        dry_run: bool,
        show: Show,
    },
    /// `datum sync grid [--json]` (da-n0uj1.3): devices × the chains this
    /// install holds, each cell the device's standing in that chain.
    Grid {
        show: Show,
    },
    /// `datum sync chain invite <DEVICE> [--reader | --writer] [--as <NAME>] [--expires
    /// <DUR>] [--admin-key <FILE>]` (da-n0uj1.4, da-p76eu): an invite to this chain,
    /// its ticket sealed to the device in a chain the two share already.
    /// `--as` is the database's name on that device, if not this one's.
    Grant {
        device: String,
        role: SyncRole,
        name: Option<String>,
        expires_secs: u64,
        admin_key: Option<String>,
        /// Hidden (da-n0uj1.7): datum.day's, whose CLI makes no ticket — the
        /// join link its sync worker made for invite `.1`, which `sync
        /// new-invite` wrote here, so no invite is made.
        ticket: Option<(String, String)>,
    },
    /// `datum sync chain invite --like <DB> [--devices <D>,…] [--expires <DUR>]
    /// [--admin-key <FILE>]` (da-n0uj1.5, da-pvax0, da-p76eu): this database takes
    /// `--like`'s devices, an invite each with the role it has there; in no
    /// chain, it starts one whose admins are `--like`'s.
    GrantLike {
        like: String,
        devices: Option<Vec<String>>,
        expires_secs: u64,
        admin_key: Option<String>,
        /// Hidden (da-n0uj1.7): seal no invite, and print those left as
        /// JSON, for datum.day to make each with a ticket of its own.
        defer: bool,
    },
    /// Hidden: `datum sync run` — stay up: serve members and push new ops.
    Run,
    /// `datum sync daemon install | uninstall | status` (da-vd2sn): the
    /// background service that runs `sync daemon run` (hidden) — `sync run`
    /// for every chained database in the data directory.
    Daemon(SyncDaemonAct),
    /// Hidden: `datum sync endpoint-key` — this copy's endpoint secret,
    /// for datum.day's network worker.
    EndpointKey,
    /// Hidden: `datum sync pending-join [--hold <TICKET> --about <JSON>
    /// [--label <L>] [--user <U>] | --refused <WHY> | --gave-way | --clear]`
    /// — this copy's pending join (da-4qpwf), for datum.day's store, which
    /// decodes the ticket (`--about` is what it says of itself, and may
    /// carry the account's `devices` and `vault` of it, da_buol0ko5): kept,
    /// refused for good, given way on once a member was reached (da-6ziyj),
    /// or ended; printed as JSON, its ticket too, or `null`.
    PendingJoin {
        hold: Option<String>,
        about: Option<String>,
        label: Option<String>,
        username: Option<String>,
        refused: Option<String>,
        gave_way: bool,
        clear: bool,
    },
    /// Hidden: `datum sync holds` — how many entries this copy holds, for
    /// datum.day's store: `count`'s, and the flag markers and meta notes it
    /// leaves out (da-lkh1j).
    Holds,
    /// Hidden: `datum sync record-session <ENDPOINT> [--vector <JSON>]
    /// [--verify match|mismatch] [--error <TEXT> [--offline]] [--met <JSON>]
    /// [--presence <JSON>]` — how a session the browser's transport ran ended,
    /// `--offline` when it failed before reaching the peer (da-ueb4p), the
    /// members' addresses the peer passed on (da-fly3f), and their signed
    /// words of when each reached the chain, a list of lines (da_hovcm9gb).
    RecordSession {
        endpoint: String,
        vector: Option<String>,
        verify: Option<bool>,
        error: Option<String>,
        offline: bool,
        met: Option<String>,
        presence: Option<String>,
    },
    /// Hidden: `datum sync handshake <ENDPOINT> --label <L> --addr <JSON>
    /// [--invite <SECRET> --chain <ID> --holds <N>] [--records] [--dialed]` — a
    /// session's handshake as it bears on this copy, for datum.day's
    /// transport (da-6kpj5): `added`, `known`, or the refusal as the error.
    /// `--chain` is the redeemer's own chain, empty for none (da-mepav);
    /// `--holds` its entries, as `datum sync holds` counts them (da-tti3w).
    /// `--dialed` with `--invite`: this copy redeemed it there (da-38eye).
    /// `--datum <BUILD> --schema <N>`: what the peer runs (da-3zqyv), and
    /// `--floor <N>` its sync floor (da-52vdj).
    /// `--records`: the peer's chain records are on stdin, to admit it by
    /// when this copy has not heard it joined (da-2u95o).
    Handshake {
        endpoint: String,
        label: String,
        addr: String,
        invite: Option<String>,
        chain: Option<String>,
        holds: u64,
        version: Option<(String, u32)>,
        floor: Option<u32>,
        records: bool,
        dialed: bool,
    },
    /// Hidden: `datum sync new-invite [--reader | --writer] [--expires <DUR>]
    /// [--admin-key <FILE>]` — write `invite`'s record and print its
    /// secret, expiry and id (its redeemer's `via`), for datum.day's
    /// transport to serve. `--for` as `Invite`'s, its vault grant not asked.
    NewInvite {
        person: Option<String>,
        role: SyncRole,
        filter: Option<SyncFilter>,
        expires_secs: u64,
        admin_key: Option<String>,
    },
    /// Hidden: `datum sync approve <LINK>` — write the chain record an
    /// approve link carries, signed with the approval code on stdin: how
    /// datum.day signs an act with a passkey (da-bjxts).
    Approve {
        link: String,
    },
    /// Hidden: `datum sync account [--invite <CHAIN>]` (da-nf1p4) — the
    /// account key datum.day is signed in to (`DATUM_ACCOUNT`), and with
    /// `--invite` an invite to `CHAIN` that key signed, for this copy to
    /// redeem itself: its secret carries the record, so a member that lacks
    /// it writes it before it admits.
    ///
    /// `--record` (da-rnxp4) prints the account record to publish: the
    /// account's chains this install is in, and those `--with` (the record
    /// a relay held, hex) lists besides, reached by `--relay` when not n0's.
    /// `--read <HEX>` prints the chains a record lists that this install
    /// holds no copy of, each with the database to join it into, and, with
    /// the PRF output, the pkarr names of its pages of devices (da_buol0ko5).
    /// `--devices <JSON>`, `{"chain", "vault", "pages": [HEX]}`, opens those
    /// pages with the PRF output, prints their devices, and keeps them on
    /// this copy's pending join of that chain, for `sync status` to show.
    ///
    /// `--seal <LINK>` (da-mzqs4) prints the `message` a waiting `datum
    /// sync login` takes: the account sealed to the device key its link
    /// names, with its nonce.
    ///
    /// `--approve <LINK>` (da-k04lr) prints the account key's approval
    /// `code` of what an approve link carries. `--record`, `--seal`,
    /// `--invite` and `--approve` sign or seal for the account, so each takes
    /// the PRF output a passkey was just asked for in `DATUM_ACCOUNT`: what a
    /// device keeps of the account signs nothing.
    ///
    /// `--renew` (da-j4e60) does what `sync daemon run` does daily: reads the
    /// record on the pkarr relays (`DATUM_SYNC_PKARR`, else datum's and
    /// n0's, the newest) and, with the PRF output, signs it again and puts
    /// it on each; its `renew` says
    /// what it did, or when the record lapses and how to renew it.
    Account {
        invite: Option<String>,
        record: bool,
        relay: Option<String>,
        with: Option<String>,
        read: Option<String>,
        devices: Option<String>,
        seal: Option<String>,
        approve: Option<String>,
        renew: bool,
    },
    /// `datum sync login` (da-mzqs4): print, and open where it can, a
    /// datum.day link where a passkey signs in, and wait for the account it
    /// sends sealed to this install's device key; keep it, and join the
    /// account's chains, as `label` and `user` where given, else asked on a
    /// terminal as `chain join` asks (da-ec397).
    Login {
        label: Option<String>,
        user: Option<String>,
    },
    /// `datum sync logout`: forget the account `login` kept.
    Logout,
    /// Hidden: `datum sync qr <TEXT>` — `TEXT` as a QR code, SVG: the
    /// ticket datum.day shows to add a device (da-bjxts).
    Qr {
        text: String,
    },
    /// `datum sync vault …` (da-ogywr): the sync vault's store this copy
    /// connected (docs/sync-vault.md §3).
    Vault(SyncVaultAct),
}

#[derive(Debug, PartialEq, Eq)]
pub enum SyncVaultAct {
    /// `datum sync vault [status] [--json]`: the store kept, never its secret.
    Status { show: Show },
    /// `datum sync vault connect <STORE> …`: a grant, kept on this device.
    Connect(VaultConnect),
    /// `datum sync vault disconnect [<STORE> | @<PERSON>] [--everywhere]`: end the grant
    /// at the store, then forget it. `STORE` names one of several vaults
    /// (da_o0iyrnwl), or the other person whose own grant ends (da_31jt4m03);
    /// `--everywhere` ends every device's (da_7qwl86wl).
    Disconnect {
        store: Option<String>,
        everywhere: bool,
    },
    /// Hidden: `datum sync vault keep [--admin-key <FILE>]` — keep the grant
    /// on stdin, JSON, as datum.day connects: the page runs the Allow and the
    /// exchange. In a locked chain with no vault pin yet, the key file signs
    /// the pin (da-jwhg0). A `names_key` the grant carries is refused unless
    /// it is the chain's, and even then reaches the folder only once the
    /// chain seals it to this copy: only the seal says the store the pin
    /// names (da-hftu5).
    Keep { admin_key: Option<String> },
    /// Hidden: `datum sync vault pin [--admin-key <FILE>]` — sign the pin of
    /// a locked chain's vault for the grant kept, as any sync act is signed:
    /// datum.day's `syncAct` approves it with the passkey (da_3jzb5m1x).
    /// Nothing where the chain is open, has its pin, or no grant is kept.
    Pin { admin_key: Option<String> },
    /// Hidden: `datum sync vault forget [--everywhere]` — forget the grant and
    /// print it, for datum.day to revoke, which has the network the CLI lacks
    /// there; `--everywhere`, with every grant of the vault's in `end`.
    Forget { everywhere: bool },
    /// Hidden: `datum sync vault grant` — the grant kept, secret and names
    /// key whole, for datum.day's leader to reach the store with (da-zi3ix).
    /// It writes nothing: `apply` and `push` resolve the names key (da-hftu5).
    Grant,
    /// Hidden: `datum sync vault apply` — datum.day's pull: stdin
    /// `{"listing", "deleted", "got"}`, the store's names and the blobs got; prints the
    /// names it still wants, or pulls (da-zi3ix).
    Apply,
    /// Hidden: `datum sync vault push --stdout` — datum.day's push: stdin as
    /// `apply`'s; prints the bundles to put, the page putting them.
    Push,
    /// Hidden: `datum sync vault failed` — datum.day's exchange failed on
    /// the page's side, stdin why (the store refused the grant): noted as a
    /// native one is, for `sync vault --json` and `sync status` to say.
    Failed,
}

#[derive(Debug, PartialEq, Eq)]
pub enum VaultConnect {
    /// `datum sync vault connect dropbox [--app-key <KEY>]`: Dropbox's
    /// app folder, by PKCE; the app key `--app-key`, `DATUM_DROPBOX_APP_KEY`, or a release build's own.
    Dropbox { app_key: Option<String> },
    /// `datum sync vault connect onedrive [--client-id <ID>]` (da_zvr22xzz):
    /// OneDrive's app folder, by the device code flow; the client id
    /// `--client-id`, `DATUM_ONEDRIVE_CLIENT_ID`, or a release build's own.
    OneDrive { client_id: Option<String> },
    /// `datum sync vault connect s3 --endpoint <URL> --bucket <B> …`
    /// (da-yvq9g): an S3-compatible bucket (docs/sync-vault.md §3.7). The
    /// secret access key is never an argument: `AWS_SECRET_ACCESS_KEY`, else stdin.
    S3 {
        endpoint: String,
        bucket: String,
        region: Option<String>,
        prefix: Option<String>,
        access_key_id: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncDaemonAct {
    Install,
    Uninstall,
    Status,
    Run,
}

/// What a copy is in its sync chain: a member writes and relays, a reader
/// writes nothing, and a writer (da-o5o6m) writes entries as a member does
/// and serves as a reader does, only its own ops. Only a full member relays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncRole {
    Member,
    Reader,
    Writer,
}

impl SyncRole {
    pub fn as_str(self) -> &'static str {
        match self {
            SyncRole::Member => "member",
            SyncRole::Reader => "reader",
            SyncRole::Writer => "writer",
        }
    }

    /// Whether its entry ops are allowed: a member's and a writer's, so a
    /// role added later writes only once it says so.
    pub fn writes(self) -> bool {
        matches!(self, SyncRole::Member | SyncRole::Writer)
    }

    /// Whether it serves what other copies wrote: a member alone. A copy
    /// that does not is the one a filter may be on.
    pub fn relays(self) -> bool {
        self == SyncRole::Member
    }

    /// `member`, `reader` or `writer`.
    pub fn parse(s: &str) -> Option<SyncRole> {
        [SyncRole::Member, SyncRole::Reader, SyncRole::Writer]
            .into_iter()
            .find(|r| r.as_str() == s)
    }
}

/// A filtered reader's or writer's filter: its fields (da-u81u1), every one
/// where none are named; a `window`, in seconds, of the entries sent and the
/// one that set each field's state at its start; and with `specs` every
/// field's spec and every alias whatever else (da-nflkk).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SyncFilter {
    pub fields: Option<SyncFields>,
    pub window_secs: Option<u64>,
    pub specs: bool,
}

/// A filter's fields: named, or a kit's, resolved against the database when
/// the record is written. A writer's may name none (`--fields ''`): it is
/// sent only the chain's records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncFields {
    Named(Vec<String>),
    Kit(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncAdminAct {
    /// `expel <WHO>` writes the chain's `revoke` record, `--unjoin` a `purge`
    /// and `--wipe` an `erase` (da-n0uj1.6), both a `purge` then an `erase`:
    /// the stored types keep their names. Either flag says what it does and
    /// `--yes` does it; `--unjoin --json` is the preview for a program.
    /// `--disconnect-vault` ends every device's access to the vault after it,
    /// and `--keep-vault` leaves it, neither asking nor saying that it stays.
    Expel {
        unjoin: bool,
        wipe: bool,
        yes: bool,
        disconnect_vault: Option<bool>,
        show: Show,
    },
    Role {
        role: SyncRole,
        filter: Option<SyncFilter>,
    },
    AddAdmin,
    RemoveAdmin,
}

// ─── Conflicts (da-ttsm, da-05rkv, da-07594) ──────────────────────────────

#[derive(Debug)]
pub enum ConflictsCommand {
    /// `datum conflicts [list] [--json]` — every entry with conflicts, each
    /// contested key's sides lettered A, B, … in clock order.
    List(ConflictsListArgs),
    /// `datum conflicts resolve <HID> [STRATEGY] [KEY=a|b|VALUE…]` — one
    /// edit that saw every side.
    Resolve(ConflictsResolveArgs),
}

#[derive(Debug, Default)]
pub struct ConflictsListArgs {
    /// `--json` is the value `json`: each entry's `conflicts` as stored.
    pub show: Show,
}

#[derive(Debug)]
pub struct ConflictsResolveArgs {
    /// The entry: a hid prefix or a slug.
    pub hid: String,
    /// `--use-a | --use-b | --prefer-a | --prefer-b | --merge`: what the
    /// keys no pick names become, A the earlier side and B the later.
    /// `None`: they keep what the entry shows.
    pub strategy: Option<crate::combine::Combine>,
    /// `KEY=LETTER` (a side) or `KEY=VALUE` (typed as a data value) picks.
    pub picks: Vec<(String, String)>,
}

// ─── Debug (da-4dvk7) ─────────────────────────────────────────────────────

#[derive(Debug)]
pub enum DebugCommand {
    /// `datum debug conflicts [N]` — N entries (3 by default) each edited
    /// here and by a debug device unseen, and one deleted here as it edited
    /// it: N + 1 sync conflicts.
    Conflicts(usize),
    /// `datum debug ops <HID>` — every op held of an entry.
    Ops(String),
}

// ─── Now / Track / Ignore ─────────────────────────────────────────────────

#[derive(Debug, Default)]
pub struct NowArgs {
    /// `now a,b`: only these fields, whatever state they hold. Empty = all.
    pub fields: Vec<String>,
    /// `-A` / `--all` — include ignored fields. Layer 3 in the
    /// disclosure ladder (da-84cg): everything that exists. Implies
    /// `--tracked` (the ladder is concentric).
    pub show_all: bool,
    /// `-a` / `--tracked` — also surface tracked fields whose current
    /// state is falsy. Layer 2 in the disclosure ladder; default is
    /// layer 1 (active-only). Rebound from `-t` to `-a` in da-tx8j so
    /// the standard `-t TIME` time_args flag can fly here.
    pub show_tracked: bool,
    /// The swept `--show` (da-qt6z). `--show json` — the old `--json` —
    /// emits the `datum_core::db::NowSnapshot` wire schema
    /// instead of the terminal view. Other surfaces (web, wear, voice)
    /// consume this; the schema is versioned via
    /// `datum_core::db::NOW_SCHEMA_ID`.
    pub show: Show,
    /// `--bare` — suppress the trailing terminal nowview band; only show
    /// the active-state list. Useful for piping or scripting.
    pub bare: bool,
    /// Force-disable color in the state list and the nowview band.
    /// Mirrors `NO_COLOR` env var behavior; useful for redirected output.
    pub no_color: bool,
    /// `--context <DUR>` — how much time the band spans (da-apbrm): the
    /// past at now, half either side of a pinned time. None → an hour; a
    /// zero draws no band, as `--bare`.
    pub context: Option<String>,
    /// `-w` / `--watch` — draw again on every change to the database, and
    /// each minute for the clock (da-apbrm).
    pub watch: bool,
    /// `-t/-d/-y/-q/-z` — composed timing concern (da-tx8j). When any
    /// of these are set, `datum now` shows the state-at-that-point
    /// instead of the live wall-clock state, and centres the terminal
    /// nowview band on that point (da-coi0m).
    pub time: TimeArgs,
}

// ─── Meta (da-xn8j) ───────────────────────────────────────────────────────

/// `datum meta` subcommand surface — either add a new note or list
/// the notes already attached to a field.
#[derive(Debug)]
pub enum MetaCommand {
    /// `datum meta <field> <text...>` — append a protocol-change note
    /// to `<field>`. Positional tail joins on spaces.
    Add { field: String, text: String },
    /// `datum meta show <field>` — list every note attached to
    /// `<field>` in `create_time` order.
    Show { field: String },
}

// ─── Flag (da-dnnn) ───────────────────────────────────────────────────────

/// `datum flag <field> [comment]` — drop a review-later marker. The
/// standard time-flag group (`-t`/`-d`/`-y`/`-q`/`-z`) places the
/// flag at a specific moment, including back-dated. The optional
/// comment becomes the flag's payload.
/// `datum finish F[,…] [-F K]… [-k K]… [K=V | V]… [-y/-q/-d/-t/-z]`: the time
/// flags place the FINISHED row, and `-k` slots and the words after the
/// field are its data, as a log's (da_8fg82ovh).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct FinishArgs {
    pub field: String,
    pub show: Show,
    pub time: TimeArgs,
    /// `-k K` / `-k K=` / `-k K=DEFAULT`, in order.
    pub keys: Vec<String>,
    /// `-F K`: a slot whose value appends `__<value>` to the field, as on a
    /// log (da_ozl2v3x6). Its slots come before `-k`'s.
    pub field_keys: Vec<String>,
    /// The words after the field: `K=V`, or a value filling a slot.
    pub data: Vec<String>,
    /// The words after `--`, taken as typed, as a log's (da_b8ct5cp6).
    pub verbatim: Vec<String>,
}

#[derive(Debug, Default)]
pub struct FlagArgs {
    pub field: String,
    /// Optional payload — what the user wants to review. Empty
    /// string when the bare `datum flag <field>` form is used (the
    /// "just look here later" marker).
    pub comment: String,
    /// `-y/-q/-d/-t/-z` — the timing concern. `-T` and `-D` are
    /// intentionally not exposed (a flag without a moment loses its
    /// point).
    pub time: TimeArgs,
}

// ─── Grep / Count / Ids / Dayview / Check ────────────────────────────────

#[derive(Debug, Default)]
pub struct FieldsArgs {
    /// The output level the shared layer swept out of argv (da-qt6z).
    /// `--json` is the value `json`; `Show::None` prints nothing.
    pub show: Show,
    /// Ignored fields join the plain listing: `--include-ignored`, or the
    /// engineering spelling `-A` / `--show all` (da-1lnf). `--show json` is
    /// unaffected — it has always carried every field with its `ignored`
    /// flag, and the widget bar reads that.
    pub include_ignored: bool,
    /// `--sort frecency`: most used first, recent use weighing more, and
    /// each row carries its `frecency` (da-xtkcp). Otherwise alphabetical.
    pub by_frecency: bool,
    /// `--sort recency`: the most recently used first, and each row carries
    /// its `last_used` (da-lw7ue). Otherwise alphabetical.
    pub by_recency: bool,
    /// The fields named: only theirs are listed, one the database knows
    /// nothing of too, where the pictures will draw it (da-gq232).
    pub fields: Vec<String>,
}

#[derive(Debug, Default)]
pub struct StatesArgs {
    /// `a,b`: one listing a field.
    pub fields: Vec<String>,
    /// The output level the shared layer swept out of argv (da-qt6z).
    pub show: Show,
}

#[derive(Debug)]
pub struct GrepArgs {
    pub patterns: Vec<String>,
    /// `-f a,b`. Empty = every field.
    pub fields: Vec<String>,
    /// `-A/--show-all` / `--show` / `-o/--format-string`.
    pub output: OutputArgs,
}

#[derive(Debug, Default)]
pub struct CountArgs {
    /// `a,b`. Empty = every field.
    pub fields: Vec<String>,
    pub group_by: Option<String>,
    pub since: Option<String>,
    /// The output level the shared layer swept out of argv (da-qt6z).
    /// `--json` is the value `json`; `Show::None` prints nothing.
    pub show: Show,
}

/// Which whole calendar period a `--today` / `--week` / `--month` style
/// flag names. The in-progress periods (`Today`, `Week`, `Month`) run
/// from their start to *now*; the closed ones (`LastWeek`, `LastMonth`)
/// are bounded at both ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatsPeriod {
    /// `--today` — this local day so far.
    Today,
    /// `--week` — since the start of this week (see the `week_start` config key).
    Week,
    /// `--last-week` — the whole of the previous week.
    LastWeek,
    /// `--month` — since the first of this month.
    Month,
    /// `--last-month` — the whole of the previous calendar month.
    LastMonth,
}

impl StatsPeriod {
    /// The flag that spells this period, for error messages.
    pub fn flag(self) -> &'static str {
        match self {
            StatsPeriod::Today => "--today",
            StatsPeriod::Week => "--week",
            StatsPeriod::LastWeek => "--last-week",
            StatsPeriod::Month => "--month",
            StatsPeriod::LastMonth => "--last-month",
        }
    }
}

/// A flag that names an end of `stats`' window, in [`StatsArgs::window`]:
/// the later flag wins, end by end (da-4va65). The values are the args'
/// own fields, and this is only which of them came last, but for
/// `--all-time`, which has no field: its entry here is its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatsWindowFlag {
    /// A period flag: both ends.
    Period,
    /// `-d/-y/-t/-q`, composed as one: a date both ends, a moment the start.
    Time,
    /// `--since`: the start.
    Since,
    /// `--until`: the end.
    Until,
    /// `--all-time`: both, the first entry to now.
    AllTime,
}

/// `datum stats <field[:state]> [SLICE] [PERIOD] [-t/-d/-q/-y] [--since T]
/// [--until T] [--json]` — count / total-duration / per-state-ratio
/// rollup over a time slice.
///
/// The selector is a whole field (`activity` → every state) or a single
/// `field:state` (`activity:coding`); left out, the rollup is of every
/// field, ranked by the time it was tracked (da-ptuwr). SLICE is a shorthand whole-period
/// positional — a year (`2026`), a month (`2026-06`), or a day
/// (`2026-06-15`); it is exactly equivalent to the matching
/// `--since`/`--until` pair. Block durations are reconstructed from
/// consecutive `at`s per field (switch-block semantics); a
/// stored `dur` on a block entry is used verbatim instead of the
/// gap-to-next.
#[derive(Debug, Default)]
pub struct StatsArgs {
    /// `field` or `field:state`. None is the whole database: every field,
    /// ranked by tracked time (da-ptuwr).
    pub selector: Option<String>,
    /// The fields of a selector `a,b`, once read against the database: a row
    /// each and a pooled row (da-oqpsp). Empty for one field or none.
    pub pool: Vec<String>,
    /// Shorthand whole-period slice: `YYYY`, `YYYY-MM`, or `YYYY-MM-DD`.
    pub slice: Option<String>,
    /// Inclusive lower bound: an unsigned duration read as "that long
    /// ago" (`1d`, `30m`, `1:30`), a calendar date, or anything `-t`
    /// takes (`now`, `9:15am`, RFC3339, `-30`).
    pub since: Option<String>,
    /// Upper bound, same grammar. A bare `YYYY-MM-DD` covers the whole
    /// named day. Refines the end of whichever start the other flags
    /// name, so `-y --until now` opens up a bounded day.
    pub until: Option<String>,
    /// `--today` / `--week` / `--last-week` / `--month` / `--last-month`.
    pub period: Option<StatsPeriod>,
    /// The window flags in the order typed, each naming the ends it sets;
    /// a later one overwrites an earlier one's. Empty (args built in code):
    /// the order is period, timing flags, `--since`, `--until`.
    pub window: Vec<StatsWindowFlag>,
    /// `-y/-q/-d/-t/-z` — the shared timing flags. A date-only reading
    /// (`-d`, `-y`) names that whole day; anything carrying a clock time
    /// (`-t`, `-q`) is a lower bound, exactly like `--since`.
    pub time: TimeArgs,
    /// `--include-false` — keep the `false` (closed / stopped) state in the
    /// ratio denominator. Off by default: on a real db the closed state is
    /// every gap between blocks and swamps the ratio column (da-icba).
    pub include_false: bool,
    /// `--include-untracked` — keep the untracked states (`null`, the
    /// `IGNORED` sentinel) in the ratio denominator. Off by default, same
    /// reason as [`StatsArgs::include_false`].
    pub include_untracked: bool,
    /// `--group-by client`: the field's rollup split by the client that
    /// wrote it, the key `count --group-by` takes (da-z99wr).
    pub group_by: Option<String>,
    /// `--bin day|week|month`: the window cut into bins, a row each, from
    /// one read of the field (da_7bltkksx).
    pub bin: Option<String>,
    /// Compute every day from the entries, past the per-day cache
    /// (da-n7tp2). No flag sets it: `datum check stats` and the tests do,
    /// to hold the cache to the record.
    pub no_cache: bool,
    /// The output level the shared layer swept out of argv (da-qt6z).
    /// `--json` is the value `json`; `Show::None` prints nothing.
    pub show: Show,
}

#[derive(Debug, Default)]
pub struct IdsArgs {
    /// `a,b`. Empty = every field.
    pub fields: Vec<String>,
    pub limit: Option<usize>,
    pub oldest_first: bool,
    pub since: Option<String>,
    pub slug: bool,
    /// `--ref`: each `_n` and the hid it names, `_1` first (da-kjikt).
    pub refs: bool,
    /// The output level the shared layer swept out of argv (da-qt6z).
    /// `--json` is the value `json`; `Show::None` prints nothing.
    pub show: Show,
}

#[derive(Debug)]
pub enum MigrateCommand {
    Run,
    Status,
    Edit,
}

#[derive(Debug)]
pub struct BackupArgs {
    pub path: String,
    pub overwrite: bool,
    /// `--current`: the live entries alone, no history (da_iewtbe66).
    pub current: bool,
}

/// A scheduled rotation's period when `--auto` names none: thirty minutes
/// (da-tsna7; vividn, 2026-11-04: «--auto without every should default to
/// some sane backup time»).
pub const BACKUP_EVERY_SECS: i64 = 1800;

/// `datum backup --to DIR` (the timer's step), `--list DIR`, and `--dry-run
/// [--to DIR] [--every D] [--slots N] [--span S]` (da-d5cmj, da-tsna7).
#[derive(Debug)]
pub struct BackupRotationArgs {
    pub action: RotationAction,
    /// `--every`, in seconds: the rotation's period, a dry run's alone. The
    /// step reads its own from DIR.
    pub every: Option<i64>,
    /// `--slots N`: the cap on the rotating slots, slot 0 not counted.
    /// `None` lets the slots grow as time passes.
    pub slots: Option<u32>,
    /// `--all` with `--to`: every database datum knows, each into its own
    /// `DIR/<db>/`, instead of the one `--db` names (da-bw7ur).
    pub all: bool,
    /// The output level the shared layer swept out of argv (da-qt6z).
    pub show: Show,
}

/// `datum backup --auto | --no-auto | status` (da-gbac0, da-tsna7).
#[derive(Debug, PartialEq)]
pub enum BackupDaemonAct {
    /// Run the rotation `--to DIR` takes, every D, with N slots at most;
    /// `to: None` is the data directory's `backups/`. One per database and
    /// destination; `all`, one for every database datum knows at each run
    /// (da-bw7ur).
    Install {
        to: Option<String>,
        every: i64,
        slots: Option<u32>,
        all: bool,
    },
    /// Remove the active database's daemon into `to`, or with `None` all of
    /// them; `all`, the daemon of every database's instead.
    Uninstall { to: Option<String>, all: bool },
    /// Every one installed, and how its last run went, and each store
    /// connected.
    Status,
    /// `datum backup connect dropbox | s3 …` (da-9g5w9): a store of this
    /// device's own for backups, apart from the sync vault's: «datum
    /// backup», a Dropbox app of its own, or a bucket. `--to dropbox:` or
    /// `--to s3:` then backs up into it.
    Connect(VaultConnect),
    /// `datum backup disconnect dropbox | s3`: end the grant, and forget it here.
    Disconnect(String),
}

#[derive(Debug, PartialEq)]
pub enum RotationAction {
    /// Take one backup into the rotation kept in this directory, at the
    /// period and cap its index records.
    To(String),
    /// Read the directory's index: its backups, newest first.
    List(String),
    /// `--dry-run` (`--plan`): the timer `--auto` would install into `to`,
    /// and with `span` the slots its rotation holds after `span` seconds and
    /// how far back each reaches. It writes nothing and opens no database.
    Plan {
        span: Option<i64>,
        to: Option<String>,
    },
}

#[derive(Debug)]
pub struct RestoreArgs {
    pub path: String,
    pub force: bool,
    pub dry_run: bool,
    /// `--merge` — add the backup's entries to what is there and delete
    /// nothing. Without it a restore REPLACES (da-5fooh): the live entries
    /// become exactly the backup's, and the rest are tombstoned.
    pub merge: bool,
    /// `--hard` (da-rle8g) — the database becomes exactly the backup:
    /// every entry, tombstone and history row is dropped and the backup's
    /// entries written verbatim. A chained copy refuses it without `--leave`
    /// (da-95y4o) or `--chain` (da-ncmmj).
    pub hard: bool,
    /// `--leave`, with `--hard` — leave this copy's sync chain, telling it
    /// first, as `db purge --leave` does: the ops, chain and endpoint key go
    /// with the rows, and a fresh invite rejoins it.
    pub leave: bool,
    /// `--chain`, with `--hard` (da-ncmmj) — restore EVERY copy in the
    /// chain to the backup: a chain wipe, then the backup's entries signed
    /// after it, as each copy next syncs.
    pub chain: bool,
    /// `--admin-key <FILE>`, with `--chain` — the wipe is an admin act in a
    /// locked chain.
    pub admin_key: Option<String>,
    /// `--approve-link <LINK> --approval-code <CODE>`, with `--chain`
    /// (da-sd7xt) — the wipe order a passkey approved: the link its
    /// `--dry-run --json` named as `approve`, and the code the passkey
    /// gave. Its stdin can be the backup, where the CLI would ask for one.
    pub approval: Option<(String, String)>,
    /// `--yes` / `-y` — replace without asking, on a TTY, even when the
    /// restore deletes entries.
    pub yes: bool,
    /// `--if-unchanged FP` (da-2zqad) — replace only if the live entries
    /// are still the ones a `--dry-run --json` fingerprinted as `FP`, so a
    /// yes to its counts deletes what they counted and no more — a
    /// `--hard`'s drops included (da-h3yb3).
    pub if_unchanged: Option<u64>,
    /// The output level the shared layer swept out of argv (da-qt6z).
    /// `--json` is the value `json`; `Show::None` prints nothing.
    pub show: Show,
}

#[derive(Debug, Default)]
pub struct CheckArgs {
    /// The output level the shared layer swept out of argv (da-qt6z).
    /// `--json` is the value `json`; `Show::None` prints nothing.
    pub show: Show,

    /// Positional list of checker names to run. When empty, every known
    /// checker runs, `db` last (da-gscd8). When non-empty, only the named
    /// checkers run. Known names: see [`KNOWN_CHECKERS`].
    pub checkers: Vec<String>,
    /// `--fix` — rewrite drifted `verb` columns to match `derive_verb`.
    /// For the `aliases` checker, annotates state-name collisions with the
    /// explicit first-set-up-wins resolution (no DB mutation — the
    /// precedence is already deterministic: the spec created first, unless
    /// another takes the word, da-wsvvv).
    pub fix: bool,
    /// `--list` — print the set of known checker names and exit without
    /// running any checks.
    pub list: bool,
}

/// Checker names accepted as `dm check <NAME>...` positionals. Kept in the
/// parse crate so both the parser (typo validation) and the command
/// dispatcher (which-categories-to-run) read from the same source. Local
/// checkers alone: sync's is `datum sync check` (da-pxxbs).
pub const KNOWN_CHECKERS: &[&str] = &[
    "entries",
    "verbs",
    "aliases",
    "slugs",
    "integrity",
    "flags",
    "tz",
    "refs",
    "stats",
    "spool",
    "install",
    "keys",
    "db",
];

/// Render orientation for `datum dayview` and `datum nowview`, named by
/// time-axis direction.
/// Mirrors `datum_layout::dayview::Orientation` so callers don't need a
/// layout dep just to construct args.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DayviewOrientation {
    /// Time runs vertically (top→bottom); days stack horizontally — each
    /// day is a column.
    Vertical,
    /// Time runs horizontally (left→right); days stack vertically. Datum's
    /// original layout and the default per bead da-tbe.
    #[default]
    Horizontal,
}

/// `datum dayview` arguments — port of datum's `dayviewCmdArgs` (TS) plus
/// the orientation knob from bead da-a7f.
///
/// Defaults match the original. `width`, `height`, and `day_height` are
/// `Option` so the command can apply datum's auto-sizing rules at dispatch
/// time (see `dayview.ts` lines 38–78).
#[derive(Debug, Clone)]
pub struct DayviewArgs {
    /// `dayview a,b`: draw only these fields. Empty = all.
    pub fields: Vec<String>,
    /// `--start-date` — inclusive start (ISO `YYYY-MM-DD` or relative
    /// offset like `-3` or `0`). Resolved via `parse_date`.
    pub start_date: Option<String>,
    /// `--end-date`/`-d` — inclusive end. Default: today.
    pub end_date: Option<String>,
    /// `--days`/`-n` — number of days. Default: 1 (when no other dates
    /// are given).
    pub n_days: Option<u32>,
    /// `--width` — total SVG width in pixels. Default: 2000 (horizontal) or
    /// derived from day-stack (vertical).
    pub width: Option<f64>,
    /// `--height` — total SVG height in pixels. None → auto from
    /// `day_height + n_days` (horizontal) or default time extent (vertical).
    pub height: Option<f64>,
    /// `--day-height` — per-day cross-axis extent in pixels. Default: 100.
    pub day_height: Option<f64>,
    /// `--time-axis-height` — time-axis strip thickness. Default: 15.
    pub time_axis_height: f64,
    /// `--label-width` — the date-label column's width in pixels; `0`
    /// draws no date labels and no column, so the bands start at the
    /// margin (da-55ru). None → derived from the label font size.
    pub label_width: Option<f64>,
    /// `--margin` — outer margin. Default: 2.
    pub margin: f64,
    /// `-o`/`--output-file` — output path; extension picks format
    /// (.svg / .html / .png, which needs `rsvg-convert`). None → SVG to stdout.
    pub output_file: Option<String>,
    /// The swept `--show` (da-qt6z). `--show json` — the old `--json` —
    /// emits the layout JSON instead of SVG (test-only / debug hook; not
    /// in datum-TS).
    pub show: Show,
    /// `--watch`/`-w` — redraw on a 5-minute interval (poll loop;
    /// follow-up will swap to DB-change events).
    pub watch: bool,
    /// `--orientation horizontal|vertical` (or shorthand `--horizontal` /
    /// `--vertical`), named by time-axis direction. Defaults to horizontal
    /// per bead da-tbe.
    pub orientation: DayviewOrientation,
    /// `--sample <SPEC-JSON>`, unlisted: datum.day's setup form (da-srrqd).
    /// The spec's field is drawn with that spec in place of its stored one,
    /// and on a day with nothing of it to draw, sample entries in its shape
    /// that no database holds: the JSON's `day` where it has one, in
    /// premade.toml's shapes (da-8l6ol), else at fixed spots in the day.
    pub sample: Option<String>,
    /// `--digests 1,2,5`, unlisted: datum.day's day strip (da-efxk5). With
    /// `--show json`, the SHA-256 of the picture each day that many back
    /// from the end date would get as `--days 1` with the same flags, so
    /// the strip keeps a band whose picture is unchanged and asks for no
    /// other run.
    pub digests: Vec<u32>,
    /// `--pictures 0,3,4`, unlisted, beside `--digests` (da-p5lyt): with
    /// `--show json`, the SVG each day that many back would get as
    /// `--days 1` with the same flags, so the strip asks the bands it needs
    /// in one run rather than one process a day.
    pub pictures: Vec<u32>,
    /// `--context none|now|<DUR>`, unlisted, beside `--sample` (da-jc8ic):
    /// what is drawn around the sample, on one band ending now. `none` the
    /// sample's field alone, sampled, the day before now; `now` every
    /// field's state now across the band, the sample over it; a duration the
    /// band as that long before now, no integrity marks, the field's own
    /// entries in it drawn in place of a sample. With no `--sample`, the
    /// context alone (da-y72v8).
    pub context: Option<String>,
    /// `--data-layer`, unlisted: datum.day's day strip and nowview
    /// (da-0e06p, da-m6i2a). The bands' data alone, for a viewer that draws
    /// its own axis, gridlines and now over a crop of it: no gridlines and
    /// no now-line, a state still running drawn on to its day's end, for
    /// the viewer to cut at its now, and each day one stretch by instant at
    /// a second a unit, whatever `--width`, so any view scales it.
    pub data_layer: bool,
}

impl Default for DayviewArgs {
    fn default() -> Self {
        Self {
            fields: Vec::new(),
            start_date: None,
            end_date: None,
            n_days: None,
            width: None,
            height: None,
            day_height: None,
            time_axis_height: 15.0,
            label_width: None,
            margin: 2.0,
            output_file: None,
            show: Show::Default,
            watch: false,
            orientation: DayviewOrientation::default(),
            sample: None,
            digests: Vec::new(),
            pictures: Vec::new(),
            context: None,
            data_layer: false,
        }
    }
}

/// `datum nowview` arguments. Per bead da-6jy nowview shares dayview's
/// render path scoped to the last `context` minutes; there is no separate
/// "now panel" anymore so `--now-width` was dropped.
#[derive(Debug)]
pub struct NowviewArgs {
    /// `nowview a,b`: draw only these fields. Empty = all.
    pub fields: Vec<String>,
    /// Context duration string ("15m", "1h", "2h") — `--context`, and
    /// `--history` for the same thing. None is the snapshot (da-7q8r):
    /// each field's state, no time band, as `0` spells explicitly.
    pub history: Option<String>,
    /// `--labels` — name each field's state beside its lane, in a gutter
    /// to the right of the picture (da-7q8r), in its color, with a key of
    /// the occur dots in the window (da-8oksz). The gutter comes out of a
    /// `--width` (`--height` when vertical) given, so the SVG is that size
    /// (da-us41f). Off by default.
    pub labels: bool,
    /// `--overlay`, unlisted: datum.day's nowview (da-0e06p). The picture
    /// with no data and no database opened — its axis, ticks, gridlines,
    /// now-line and the labels under its now strip, and the strip's place
    /// as an empty `.now-strip` — for the page to lay a crop of the
    /// dayview's data layer under.
    pub overlay: bool,
    /// `--axis-now`, unlisted: datum.day's nowview at a relative pill
    /// (da-tglm6). The relative axis counts from now, not from `-t`.
    pub axis_now: bool,
    /// `--axis-step <DUR>`, unlisted: datum.day's nowview at a step its
    /// ladder picked (da_z5mvgzxx). The relative axis's majors are this far
    /// apart, where their labels have room.
    pub axis_step: Option<String>,
    /// `--surround <DUR>` — draw this much more time either side of the
    /// window (before it only, when it ends at now), past the SVG's own
    /// box, for a viewer that pans or zooms without asking again
    /// (da-61nm8).
    pub surround: Option<String>,
    /// `--ahead <DUR>` — draw this much time on past now as well, behind
    /// the now line, for a viewer that slides the picture along with the
    /// clock instead of asking again (da-hklaz): what is open stays open to
    /// there, and what is logged for later is drawn. A window ending at
    /// now only.
    pub ahead: Option<String>,
    /// `-t/-d/-q/-y`, the shared time flags, name the instant the now
    /// section is about instead of now (da-zccjs), and centre the window on
    /// it instead of ending it at now; `-z` only reframes them (da-5flt).
    /// Resolved at each render, so `--watch` follows the clock.
    pub time: TimeArgs,
    /// `--center <TIME>` — centre the window here instead, any `-t` value,
    /// the instant's section standing where the instant is, or pinned to
    /// the edge it lies beyond (da-zccjs).
    pub center: Option<String>,
    /// SVG width in pixels. None → scale from `history` (datum behavior).
    pub width: Option<f64>,
    /// SVG height in pixels. None → 300 horizontal, and the history-scaled
    /// default `width` takes vertical, where time runs down the page.
    pub height: Option<f64>,
    /// Margin around the plot. Default 2.
    pub margin: f64,
    /// Pixel height of the time-axis strip. Default 15.
    pub time_axis_height: f64,
    /// `--orientation horizontal|vertical` (or `--horizontal` /
    /// `--vertical`), as dayview's (da-78evn).
    pub orientation: DayviewOrientation,
    /// Output file. Extension picks format: .svg / .html / .png, which needs
    /// `rsvg-convert`. None, or `-`, → the SVG on stdout (da-apbrm).
    pub output_file: Option<String>,
    /// The swept `--show` (da-qt6z). `--show json` emits the
    /// current-state panel as JSON instead of rendering; consumed by
    /// external clients (e.g. the Pebble `nowview` watchface) that want
    /// the resolved per-field state + colors without parsing SVG. It
    /// short-circuits before the SVG is drawn.
    pub show: Show,
    /// Watch mode: redraw on DB change (≈500ms) plus a 60s periodic
    /// refresh so the clock keeps advancing on an idle DB.
    pub watch: bool,
}

impl Default for NowviewArgs {
    fn default() -> Self {
        Self {
            fields: Vec::new(),
            history: None,
            labels: false,
            overlay: false,
            axis_now: false,
            axis_step: None,
            surround: None,
            ahead: None,
            time: TimeArgs::default(),
            center: None,
            width: None,
            height: None,
            margin: 2.0,
            orientation: DayviewOrientation::default(),
            // As tall as its digits need, at dayview's size (da-a2cxp).
            time_axis_height: 15.0,
            output_file: None,
            show: Show::Default,
            watch: false,
        }
    }
}

/// Output format for `datum view <name>`. `Auto` resolves at dispatch
/// time: pretty when stdout is a TTY, tsv when piped (matching the
/// slice 4 bead's "pretty when tty, tsv when piped" rule).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewFormat {
    #[default]
    Auto,
    Pretty,
    Tsv,
    Csv,
    Json,
}

/// `datum view <name>` arguments.
#[derive(Debug, Default)]
pub struct ViewArgs {
    /// View name, looked up as the entry `view:<name>` (da-fwwtn).
    pub name: String,
    /// `--format pretty|tsv|csv|json`. Defaults to [`ViewFormat::Auto`].
    pub format: ViewFormat,
    /// `--watch` — re-render on every external DB write (SQLite
    /// `data_version` poll, ~500ms latency) until interrupted.
    pub watch: bool,
    /// `--list` — print the set of installed view names and exit. Mirrors
    /// `datum check --list` (da-79vv: discoverability gap — view names
    /// otherwise live only inside kit TOML).
    pub list: bool,
    /// `datum sql <QUERY>` (da_i4hv6ky9): this SQL instead of a named view,
    /// `-` for stdin's, through the same read-only guards.
    pub sql: Option<String>,
}
