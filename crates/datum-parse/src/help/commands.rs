//! The `COMMANDS` table — one [`CommandSpec`] per subcommand of `datum`.
//!
//! Layout mirrors the section ordering of `datum --help`:
//! Logging → Mutate → Read → Render → Admin → ViewsSync.
//!
//! # Generated OPTIONS (preferred path for new commands)
//!
//! A command's `OPTIONS:` section should be *generated* from its
//! [`CommandSpec::flags`] table, not hand-written, so that adding a flag
//! forces a `--help` change and the two can never silently drift. To opt
//! in, leave [`CommandSpec::body_override`] unset and populate `flags`:
//! the renderer then builds USAGE (from `usage`) + OPTIONS (via
//! [`crate::help::render::render_options_block`]) structurally. `tail`,
//! `head`, the log verbs, and `update` / `merge` / `rekey` / `count` /
//! `ids` use this path.
//!
//! `body_override` is the legacy escape hatch for commands whose body
//! doesn't fit the plain USAGE + OPTIONS shape. Migrate them as their
//! quirks gain structural support; the ones still on `body_override` are:
//!
//! - **Multi-`USAGE` / subcommand trees** (`setup`, `db`, `conflicts`,
//!   `alias`): several calling shapes and prose sections.
//! - **`sync`**: Easy Sync's tree of groups (da-aam46).
//! - **Narrative bodies with no OPTIONS table** (`now`, `get`, `undo`,
//!   `delete`, `grep`, `why`, `edit`, `history`, `config`,
//!   `track`, `ignore`): nothing to generate.
//! - **Multi-line flag summaries** (`check`): its `--fix` summary wraps
//!   across continuation lines, which `render_flag_table` does not yet
//!   emit.
//! - **Irregular flag layout** (`dayview`, `nowview`): short-after-long
//!   forms like `--end-date <DATE>, -d` need per-flag `left_override`s;
//!   deferred until the table is worth porting wholesale.
//! - **One-off parser, no FlagSpec** (`retime`): its body is a `DEFAULTS`
//!   narrative, not an OPTIONS table.
//!
//! # One summary, both seats
//!
//! [`CommandSpec::summary`] is the ONLY sentence a command gets. The
//! top-level listing capitalizes it; the page is titled with it verbatim.
//! There used to be a second field for the listing line, and every one of
//! them drifted: four verbs were titled "log an entry" while the listing
//! gave each a distinguishing sentence, `rekey` described two different
//! operations in the two places, and `nowview`'s listing line was
//! backwards (da-ce7n3). Write the specific sentence once.
//!
//! # Shared option walls
//!
//! A set of flags several commands share is written out ONCE, on a
//! [`TopicSpec`] page that `datum help <topic>` answers to, and each
//! command points at it through [`CommandSpec::shared_flags`] while
//! keeping whatever is particular to it. See `LOG_SHARED_FLAGS` below.

use super::db_subcommands::DB_SUBCOMMANDS;
use super::setup_flags::SPEC_FLAGS;
use super::spec::{
    ArgSpec, Category, CommandSpec, EnvVarSpec, ExampleSpec, FlagSpec, FormGroup, FormSpec,
    SharedFlags, SubcommandSpec, TopicSpec,
};
use super::status_bodies::{ATTEND_BODY, FINISH_BODY, IGNORE_BODY, TRACK_BODY};
use super::update_flags::{COMMENT_FLAGS, UPDATE_FLAGS};
use super::upgrade_flags::UPGRADE_FLAGS;

const NO_ARGS: &[ArgSpec] = &[];

const UPDATE_ARGS: &[ArgSpec] = &[ArgSpec {
    name: "<ID_OR_SLUG>",
    required: true,
    variadic: false,
    summary: "Several ids are joined with commas (`a1b2,c3d4`): a word after a space is a VALUE, read by the field's own line: a change's state, its keys, then a length (`update mood:_ calm 30`)",
}];
const COMMENT_ARGS: &[ArgSpec] = &[ArgSpec {
    name: "<ID_OR_SLUG>",
    required: true,
    variadic: false,
    summary:
        "Several ids are joined with commas (`a1b2,c3d4`): the words after a space are the comment",
}];
const REKEY_ARGS: &[ArgSpec] = &[ArgSpec {
    name: "<OLD=NEW>",
    required: true,
    variadic: true,
    summary: "Move OLD's value to the key NEW. The id template is read again, so the slug follows: a template key renamed away empties its part of the id",
}];
const FIELDS_ARGS: &[ArgSpec] = &[ArgSpec {
    name: "<FIELD>",
    required: false,
    variadic: true,
    summary: "List only these; a name nothing is logged or declared for still gets a row, at the lane the pictures will draw it",
}];
const NO_EXAMPLES: &[ExampleSpec] = &[];
const NO_FLAGS: &[FlagSpec] = &[];
const NO_SUBCOMMANDS: &[SubcommandSpec] = &[];

/// A subcommand whose flags are written out in its parent's body, as all of
/// today's are.
pub(super) const fn sub(name: &'static str, usage: &'static [&'static str]) -> SubcommandSpec {
    SubcommandSpec {
        name,
        usage,
        flags: NO_FLAGS,
        aliases: &[],
    }
}

// Each command's subcommands, in the order the parser's error names them.
// `help_json_subcommands_are_the_parsers` holds these to the parser.
const ALIAS_SUBCOMMANDS: &[SubcommandSpec] = &[
    sub("show", &["datum alias show <NAME>"]),
    sub("set", &["datum alias set <NAME> <EXPANSION> [--yes]"]),
    sub("list", &["datum alias list [--names | --field <FIELD>]"]),
    sub("remove", &["datum alias remove <NAME>"]),
    sub("install", &["datum alias install <zsh|bash>"]),
    sub("uninstall", &["datum alias uninstall <zsh|bash>"]),
];
const CONFIG_SUBCOMMANDS: &[SubcommandSpec] = &[sub("show", &["datum config show"])];
const COMPLETIONS_SUBCOMMANDS: &[SubcommandSpec] = &[
    sub("zsh", &["datum completions <zsh|bash|fish>"]),
    sub("bash", &["datum completions <zsh|bash|fish>"]),
    sub("fish", &["datum completions <zsh|bash|fish>"]),
    sub(
        "install",
        &["datum completions install [--shell zsh|bash|fish]"],
    ),
    sub(
        "uninstall",
        &["datum completions uninstall [--shell zsh|bash|fish]"],
    ),
];
const COMPLETIONS_FLAGS: &[FlagSpec] = &[FlagSpec {
    short: None,
    long: "shell",
    takes_value: true,
    value_hint: Some("SHELL"),
    value_optional: false,
    summary: "zsh, bash or fish (install/uninstall; default: from $SHELL)",
    long_description: None,
    left_override: None,
}];
const INSTALL_FLAGS: &[FlagSpec] = &[
    FlagSpec {
        short: None,
        long: "shell",
        takes_value: true,
        value_hint: Some("SHELL"),
        value_optional: false,
        summary: "zsh, bash or fish (default: from $SHELL)",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "daemon",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "install the sync daemon though no database syncs yet",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "no-completions",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "leave tab completion alone",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "yes",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "back up every 30m and upgrade daily, unasked",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "no",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "neither, unasked",
        long_description: None,
        left_override: None,
    },
];
const CONFLICTS_SUBCOMMANDS: &[SubcommandSpec] = &[
    sub("list", &["datum conflicts [list] [--json]"]),
    sub("resolve", &["datum conflicts resolve <REF> [--use-a | --use-b | --prefer-a | --prefer-b | --merge] [KEY=a|b|VALUE…]"]),
];
const SYNC_SUBCOMMANDS: &[SubcommandSpec] = &[
    sub("status", &["datum sync status [--show-revoked] [--json]"]),
    sub("grid", &["datum sync grid [--json]"]),
    sub("pause", &["datum sync pause"]),
    sub("resume", &["datum sync resume"]),
    sub("relay", &["datum sync relay [<URL> | --unset]"]),
    sub("login", &["datum sync login [--label <L>] [--user <U>]"]),
    sub("logout", &["datum sync logout"]),
    sub("pin", &["datum sync pin <VERSION> [--admin-key <FILE>]"]),
    sub("unpin", &["datum sync unpin [--admin-key <FILE>]"]),
    sub("diff", &["datum sync diff <WHO> [--json]"]),
    sub("check", &["datum sync check [--fix] [--json]"]),
    sub("refold", &["datum sync refold [--dry-run] [--json]"]),
    sub("restore", &["datum sync restore [<CODE>]"]),
    sub(
        "chain",
        &[
            "datum sync chain invite [--reader | --writer] [--for <PERSON>] [--fields <F,…> | --kit <KIT>] [--window <DUR>] [--specs] [--qr] [--expires <DUR>] [--label <L>] [--user <U>] [--admin-key <FILE>]",
            "datum sync chain invite <DEVICE> [--reader | --writer] [--as <NAME>] [--expires <DUR>] [--admin-key <FILE>]",
            "datum sync chain invite --like <DB> [--devices <D>,…] [--expires <DUR>] [--admin-key <FILE>]",
            "datum sync chain join [<TICKET>] [--label <L>] [--user <U>]",
            "datum sync chain agent --level <full|light|write> [--write] [--any-entry] [--window <DUR>] [--fields <F,…>] [--label <L>] [--expires <DUR>] [--admin-key <FILE>] [--json]",
            "datum sync chain leave [--force]",
            "datum sync chain list [--show-revoked] [--json]",
            "datum sync chain rename [<WHO>] (<LABEL> | --unset) [--admin-key <FILE>]",
            "datum sync chain rename [<LABEL> | --unset] --user <U>",
            "datum sync chain expel <WHO> [--unjoin] [--wipe] [--disconnect-vault | --keep-vault] [--yes] [--json] [--admin-key <FILE>]",
            "datum sync chain purge (--data | --all) [--yes] [--admin-key <FILE>]",
            "datum sync chain role <WHO> <member|reader|writer> [--fields <F,…> | --kit <KIT>] [--window <DUR>] [--specs] [--admin-key <FILE>]",
            "datum sync chain ack [<WHO|unlock> | --all]",
            "datum sync chain rekey",
            "datum sync chain reenter",
            "datum sync chain upgrade",
        ],
    ),
    sub(
        "vault",
        &[
            "datum sync vault [status] [--json]",
            "datum sync vault connect dropbox [--app-key <KEY>]",
            "datum sync vault connect onedrive [--client-id <ID>]",
            "datum sync vault connect s3 --endpoint <URL> --bucket <B> [--prefix <P>] [--region <R>] [--access-key-id <ID>]",
            "datum sync vault disconnect [<STORE> | @<PERSON>] [--everywhere]",
        ],
    ),
    sub(
        "admin",
        &[
            "datum sync admin list [--json]",
            "datum sync admin add <KEYFILE|PASSKEY-JSON> [--label <L>] [--allow-unproven] [--admin-key <FILE>]",
            "datum sync admin remove <KEY|LABEL> [--allow-unlock] [--admin-key <FILE>]",
        ],
    ),
    sub("daemon", &["datum sync daemon status"]),
];
const META_SUBCOMMANDS: &[SubcommandSpec] = &[sub("show", &["datum meta show <FIELD>"])];
const KIT_SUBCOMMANDS: &[SubcommandSpec] = &[
    sub(
        "install",
        &["datum kit install <PATH|-> [--force] [--yes] [--dry-run] [--set NAME=VALUE]..."],
    ),
    sub("export", &["datum kit export <NAME> [PATH]"]),
    SubcommandSpec {
        aliases: &["ls"],
        ..sub("list", &["datum kit list"])
    },
    sub("uninstall", &["datum kit uninstall <NAME>"]),
    sub("show", &["datum kit show <NAME>"]),
];

// ---------------------------------------------------------------------------
// The time arguments (da-6yqu9): one FlagSpec per flag of
// `time_args::FLAG_SPECS`, which every table below and `datum help time`
// render from. A command that reads a value its own way (`tail`'s `-t` is
// an upper bound) keeps the flag and rewords only its summary.
// `time_page_flags_are_the_parsers` holds the set to the parser.
// ---------------------------------------------------------------------------

const YESTERDAY: FlagSpec = FlagSpec {
    short: Some('y'),
    long: "yesterday",
    takes_value: false,
    value_hint: None,
    value_optional: false,
    summary: "Go back 1 day (stackable: -yy=2 days, ...)",
    long_description: None,
    left_override: None,
};
const QUICK: FlagSpec = FlagSpec {
    short: Some('q'),
    long: "quick",
    takes_value: false,
    value_hint: None,
    value_optional: false,
    summary: "Go back 5 min (stackable: -qq=10 min, ...)",
    long_description: None,
    left_override: None,
};
const DATE: FlagSpec = FlagSpec {
    short: Some('d'),
    long: "date",
    takes_value: true,
    value_hint: Some("VAL"),
    value_optional: false,
    summary: "Date override (offset, YYYY-MM-DD, sunday, apr29)",
    long_description: None,
    left_override: None,
};
const TIME: FlagSpec = FlagSpec {
    short: Some('t'),
    long: "time",
    takes_value: true,
    value_hint: Some("VAL"),
    value_optional: false,
    summary: "Time override (offset, HH:MM, 9:15am, a date, or both)",
    long_description: None,
    left_override: None,
};
const TIMEZONE: FlagSpec = FlagSpec {
    short: Some('z'),
    long: "timezone",
    takes_value: true,
    value_hint: Some("TZ"),
    value_optional: false,
    summary: "Timezone (IANA or UTC offset)",
    long_description: None,
    left_override: None,
};
const FULL_DAY: FlagSpec = FlagSpec {
    short: Some('D'),
    long: "full-day",
    takes_value: false,
    value_hint: None,
    value_optional: false,
    summary: "Date-only entry (no clock time), echoed ALLDAY",
    long_description: None,
    left_override: None,
};
const NO_TIMESTAMP: FlagSpec = FlagSpec {
    short: Some('T'),
    long: "no-timestamp",
    takes_value: false,
    value_hint: None,
    value_optional: false,
    summary: "Untimed: no time, so no duration (create_time id)",
    long_description: None,
    left_override: None,
};

/// The whole time-argument group, as `datum help time` lists it.
const TIME_FLAGS: &[FlagSpec] = &[
    YESTERDAY,
    QUICK,
    DATE,
    TIME,
    TIMEZONE,
    FULL_DAY,
    NO_TIMESTAMP,
];

/// The time flags of a command that places one moment (`track`, `ignore`, `attend`,
/// da-l0we0): the group without `-D` and `-T`.
const MOMENT_TIME_FLAGS: &[FlagSpec] = &[YESTERDAY, QUICK, DATE, TIME, TIMEZONE];

// ---------------------------------------------------------------------------
// Logging verbs — they share one flag table and one usage shape.
// ---------------------------------------------------------------------------

const LOG_FLAGS: &[FlagSpec] = &[
    YESTERDAY,
    QUICK,
    DATE,
    TIME,
    TIMEZONE,
    FULL_DAY,
    FlagSpec {
        short: Some('u'),
        long: "undo",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "Undo: delete most recent matching entry",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: Some('k'),
        long: "key",
        takes_value: true,
        value_hint: Some("KEY_SPEC"),
        value_optional: false,
        summary: "Data-only id-key (forms: K req, K= opt, K=val default)",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: Some('K'),
        long: "slug-key",
        takes_value: true,
        value_hint: Some("S"),
        value_optional: false,
        summary: "Slug-contributing id-key (same K / K= / K=val forms)",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: Some('F'),
        long: "field-key",
        takes_value: true,
        value_hint: Some("K"),
        value_optional: false,
        summary: "Field-name key: field__<value>, not stored (same K forms)",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: Some('c'),
        long: "comment",
        takes_value: true,
        value_hint: Some("T"),
        value_optional: false,
        summary: "Append a comment to data.comment (repeatable)",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: Some('R'),
        long: "remainder",
        takes_value: true,
        value_hint: Some("KEY"),
        value_optional: false,
        summary: "Route un-keyed positionals to data key <KEY>",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: Some('S'),
        long: "string-remainder",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "Join remainder positionals into one string (not array); after `--`, as typed",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: Some('C'),
        long: "comment-remainder",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "Remainder positionals → one appended comment; after `--`, words as typed",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: Some('I'),
        long: "string-state",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "Join remainder positionals into the state as one string",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "id",
        takes_value: true,
        value_hint: Some("TEMPLATE"),
        value_optional: false,
        summary: "Slug template (e.g. %field%:%uid%)",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "id-delimiter",
        takes_value: true,
        value_hint: Some("S"),
        value_optional: false,
        summary: "Delimiter to collapse empty segments",
        long_description: Some(
            "Resolution: this flag > DATUM_ID_DELIMITER env > datumrc.toml id_delimiter > \":\".",
        ),
        left_override: None,
    },
    LAST_STATE,
    ENSURE_LAST_STATE,
    FlagSpec {
        short: Some('m'),
        long: "moment",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "Point-in-time state change",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "conflict",
        takes_value: true,
        value_hint: Some("S"),
        value_optional: false,
        summary: "replace|update|merge|refuse|rekey (default: the field's, else update)",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "update",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "Shorthand for --conflict update",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "merge",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "Shorthand for --conflict merge",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: Some('M'),
        long: "no-metadata",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "Zero created_at/modified_at, clear client_id",
        long_description: None,
        left_override: None,
    },
    NO_TIMESTAMP,
    FlagSpec {
        short: None,
        long: "alias",
        takes_value: true,
        value_hint: Some("NAME"),
        value_optional: false,
        summary: "On success, save current invocation as alias <NAME>",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "alias-overwrite",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "Allow --alias to replace an existing alias",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "dry-run",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "Preview the would-be entry without writing",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "setup",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "This write may create the field, where its template or the db says not",
        long_description: Some(
            "A template's spec with `auto_setup` false (`datum setup \
             'issue__%hid:8%' --auto-setup false`) refuses a write naming a \
             field it covers that has no entries and no spec of its own, so a \
             mistyped name creates nothing; `datum db config auto_setup false` \
             does the same for every field. `--setup` says this one is new. \
             Anywhere else it changes nothing.",
        ),
        left_override: None,
    },
    IF_CHANGED,
    FlagSpec {
        short: Some('A'),
        long: "show-all",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "Show full entry detail after writing",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: Some('o'),
        long: "format-string",
        takes_value: true,
        value_hint: Some("FMT"),
        value_optional: false,
        summary: "Render written entry via format string",
        long_description: None,
        left_override: None,
    },
];

// Shared body for all log verbs — parameterized by the verb at lookup time.
// Stored as an associated function below rather than a const because of the verb substitution.

// ---------------------------------------------------------------------------
// Tail flag table (used both as structured render and also matches body).
// ---------------------------------------------------------------------------

/// nowview's time flags (da-5flt): the grammar `help --json` hands the web,
/// which offers nowview under a `-t` pill. The text is `NOWVIEW_BODY`'s.
const NOWVIEW_FLAGS: &[FlagSpec] = &[
    FlagSpec {
        summary: "The instant the now section is about",
        ..TIME
    },
    FlagSpec {
        summary: "Date of the instant",
        ..DATE
    },
    QUICK,
    YESTERDAY,
    FlagSpec {
        summary: "Zone -t and -d are read in",
        ..TIMEZONE
    },
];

/// `--width N` (da-ky7m6), on every page of a command that prints rows.
const WIDTH_FLAG: FlagSpec = FlagSpec {
    short: None,
    long: "width",
    takes_value: true,
    value_hint: Some("N"),
    value_optional: false,
    summary: "Fit each line to N columns, 0 unlimited (default: the terminal's; piped, unlimited)",
    long_description: None,
    left_override: None,
};

/// `--iso-times` (da-9rda8), on the pages of the row lists that print dates.
const ISO_TIMES_FLAG: FlagSpec = FlagSpec {
    short: None,
    long: "iso-times",
    takes_value: false,
    value_hint: None,
    value_optional: false,
    summary: "Every time and date in full ISO 8601, with its offset, nothing relative",
    long_description: None,
    left_override: None,
};

const TAIL_FLAGS: &[FlagSpec] = &[
    FlagSpec {
        short: Some('n'),
        long: "limit",
        takes_value: true,
        value_hint: Some("N"),
        value_optional: false,
        summary: "Number of entries (default 10)",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: Some('m'),
        long: "metric",
        takes_value: true,
        value_hint: Some("M"),
        value_optional: false,
        summary: "hybrid|at|create|modify",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: Some('r'),
        long: "reverse",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "Invert ordering",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "oldest-first",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "The oldest entries, not the newest (as `datum head`)",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "column",
        takes_value: true,
        value_hint: Some("NAME"),
        value_optional: false,
        summary: "A data key as an extra column (repeatable)",
        long_description: None,
        left_override: None,
    },
    DATE,
    FlagSpec {
        summary: "Upper-bound time",
        ..TIME
    },
    YESTERDAY,
    QUICK,
    TIMEZONE,
    FlagSpec {
        short: Some('w'),
        long: "watch",
        takes_value: true,
        value_hint: Some("INT"),
        value_optional: true,
        summary: "Live scrollable view; stream entries (poll 1s)",
        long_description: None,
        left_override: Some("-w, --watch [INT]"),
    },
    FlagSpec {
        short: None,
        long: "table",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "Legacy columnar view (default: info-line)",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "show-meta",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "Include spec/layout/alias/view/command/index entries (hidden by default)",
        long_description: None,
        left_override: Some("    --show-meta       (alias: --show-all-metadata)"),
    },
    FlagSpec {
        short: None,
        long: "above",
        takes_value: true,
        value_hint: Some("ID"),
        value_optional: false,
        summary: "Only the entries listed above this one",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "below",
        takes_value: true,
        value_hint: Some("ID"),
        value_optional: false,
        summary: "Only the entries listed below this one",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "since",
        takes_value: true,
        value_hint: Some("TIME"),
        value_optional: false,
        summary: "Lower-bound time (as `datum count --since`)",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "state",
        takes_value: true,
        value_hint: Some("STATE"),
        value_optional: false,
        summary: "Only entries in this state; `a,b` or repeated is any of them",
        long_description: None,
        left_override: None,
    },
    WIDTH_FLAG,
    ISO_TIMES_FLAG,
];

// ---------------------------------------------------------------------------
// Structurally-rendered flag tables. Commands wired to these leave
// `body_override` unset, so their OPTIONS section is generated from the
// table by `render::render_options_block` — adding a flag here is the
// only edit needed to update the command's `--help`. See the module-level
// "Generated OPTIONS" note below.
// ---------------------------------------------------------------------------

const HEAD_FLAGS: &[FlagSpec] = &[
    FlagSpec {
        short: Some('n'),
        long: "limit",
        takes_value: true,
        value_hint: Some("N"),
        value_optional: false,
        summary: "Number of entries (default 10)",
        long_description: None,
        left_override: None,
    },
    WIDTH_FLAG,
    ISO_TIMES_FLAG,
];

const COUNT_FLAGS: &[FlagSpec] = &[
    FlagSpec {
        short: None,
        long: "group-by",
        takes_value: true,
        value_hint: Some("KEY"),
        value_optional: false,
        summary: "state|verb|field|client",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "since",
        takes_value: true,
        value_hint: Some("TIME"),
        value_optional: false,
        summary: "Duration ago (1d, 30m; H:MM[:SS] too: 9:00 is 9 h ago), YYYY-MM-DD, or any other -t time (9am)",
        long_description: None,
        left_override: None,
    },
];

const STATS_FLAGS: &[FlagSpec] = &[
    FlagSpec {
        short: None,
        long: "since",
        takes_value: true,
        value_hint: Some("TIME"),
        value_optional: false,
        summary: "Inclusive lower bound: duration ago (H:MM[:SS] too: 9:00 is 9 h ago), date, or any other -t time (9am)",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "until",
        takes_value: true,
        value_hint: Some("TIME"),
        value_optional: false,
        summary: "Upper bound; a bare YYYY-MM-DD covers the whole named day",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "group-by",
        takes_value: true,
        value_hint: Some("KEY"),
        value_optional: false,
        summary: "client: one row per client that wrote the field",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "bin",
        takes_value: true,
        value_hint: Some("day|week|month"),
        value_optional: false,
        summary: "A row each day, week or month of the window, from its first",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "today",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "This day so far (midnight to now)",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "week",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "Since the start of this week (`week_start`: `datum help config`)",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "last-week",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "The whole of the previous week",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "month",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "Since the first of this month",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "last-month",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "The whole of the previous calendar month",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "all-time",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "The whole record, first entry to now: a stats with no window",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        summary: "A date names that whole day (unless a later --until)",
        ..DATE
    },
    FlagSpec {
        summary: "A time is a lower bound, like --since",
        ..TIME
    },
    FlagSpec {
        summary: "Zone the period boundaries are read in",
        ..TIMEZONE
    },
    FlagSpec {
        summary: "Go back 1 day (stackable); a whole day",
        ..YESTERDAY
    },
    QUICK,
    FlagSpec {
        short: None,
        long: "include-false",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "Count the off state in the ratio denominator",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "include-untracked",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "Count untracked (null / IGNORED) states in the ratio denominator",
        long_description: None,
        left_override: None,
    },
    WIDTH_FLAG,
];

// `--json` is documented once, in the shared OUTPUT block (da-qt6z).
const FIELDS_FLAGS: &[FlagSpec] = &[
    FlagSpec {
        short: Some('A'),
        long: "include-ignored",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "List ignored fields too (same as `--show all`)",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "sort",
        takes_value: true,
        value_hint: Some("frecency|recency"),
        value_optional: false,
        summary: "frecency: most used first, recent use weighing more (halving per week); recency: last used first",
        long_description: None,
        left_override: None,
    },
    WIDTH_FLAG,
];

const IDS_FLAGS: &[FlagSpec] = &[
    FlagSpec {
        short: Some('n'),
        long: "limit",
        takes_value: true,
        value_hint: Some("N"),
        value_optional: false,
        summary: "Cap the number of ids returned",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "oldest-first",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "Return oldest-first instead of newest-first",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "since",
        takes_value: true,
        value_hint: Some("TIME"),
        value_optional: false,
        summary: "Same grammar as `datum count --since`",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "slug",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "Print slugs instead of short hids",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: None,
        long: "ref",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "Each `_n` and the hid it names, `_1` first",
        long_description: None,
        left_override: None,
    },
];

// ---------------------------------------------------------------------------
// Per-command body_override constants — verbatim copies of the legacy
// hand-authored strings. These guarantee byte-identical output for the
// transition; structured render coverage will expand in follow-up PRs.
// ---------------------------------------------------------------------------

const NOW_INTRO: &str = "\
Now says where things stand: the state each tracked field holds at this
moment, then the last hour drawn as a band below it.

  datum now                           the states, then the band
  datum now --context 3h              the band three hours long
  datum now --bare                    the states alone
  datum now -A                        the off, stateless and ignored too
  datum now mood,work                 these two, whatever they hold

A change field shows its state, an on/off field «on». One that is off is
left out, and so is a moment field, which holds no state and shows in the
band alone; `-A` lists both, dimmed, and the ignored fields. With nothing
to list, now says which emptiness it is: no tracked field, every field
ignored, or no tracked field holding a state now.
";

const NOW_BODY: &str = "USAGE:\n  datum now [FIELD,...] [-A] [--bare] [--context DUR] [-w] [--no-color] [--width N]\n\n  -A           List every field: the off, the stateless (a moment\n               field) and the ignored too, dimmed\n      --bare   Suppress the terminal nowview band; only show the state list\n      --context DUR   How long the band is (default 1h, 0 none; half either side of -t)\n  -w, --watch  Draw again on every change, and each minute\n      --no-color   Disable ANSI color in the nowview band\n      --width N    Fit the list and the band to N columns, 0 for an unlimited\n                   list (default: the terminal's width; piped, the list\n                   unlimited)\n";

const GET_BODY: &str = "USAGE:\n  datum get <ID_OR_SLUG[,ID_OR_SLUG]...> [--pretty]\n  datum get <ID_OR_SLUG>::<NAME>[,<ID_OR_SLUG>::<NAME>]...\n  datum get <ID_OR_SLUG>::<REF>[::<REF>]...::<NAME>\n  datum get <FIELD>::[<KEY>]\n  datum get <FIELD> --backlinks\n\nA comma list prints each entry in the order given (`--pretty` and `--show json`\ntoo). An id that does not resolve is named on stderr after the documents that\ndid, and the command exits 1.\n\n`<id>::<name>` prints one value of the entry alone on stdout, for scripts:\n  datum get di91z::hid       the full 12-char hid\n  datum get di91z::state     the whole state\n  datum get di91z::.title    state.title (the `.key` shorthand of data entry)\n  datum get di91z::priority  a data key\nA name is resolved in this order: an entry column (hid, slug, field, verb,\nstate, dur, following_state, data, at, create_time, modify_time, …)\nalways means the column; `.x.y` walks the state; anything else walks data.\nA string prints bare, an object or array as compact JSON. A missing or null\nvalue exits 1 with a message on stderr; an empty string prints an empty line\nand exits 0. A path splits on `.` as data entry does. `::name` alone reads\n`_LAST`: the entry or entries the last command wrote or printed, a `get`\nincluded. After a command that touched several, `::name` refuses, listing\nthem: name one as `<id>::<name>`. A comma list prints one value per line\nand takes only `<id>::<name>` pieces; `--show` and `--pretty` do not apply.\n\n`::state::<name>` follows the state (or following_state) to the entry it\nrefers to and reads <name> there, in the same order: di91z::state::class\nreads class from issue_state:queued. A state `field:id`, no space at the `:`, is that slug; any\nother refers through the spec's state lookup field. Hops chain\n(`::state::state::x`, at most 8). A data key hops too, when its value is a\nreference: `ref://<slug>`, or a bare slug on a key the spec types `ref` —\ndi91z::needs::title. A value that refers to nothing, an array, a missing\nentry or a loop exits 1 naming it.\n\n`<field>::` prints the field's RECORD as compact JSON: `state`, its state now\n(`datum now`'s, not its newest entry's), and each data key from the latest\nof its entries carrying it, in time order (a timeless entry at its create\ntime). A key set to null is cleared. That is JSON Merge Patch (RFC 7396): a\nlist is replaced whole. `comment` gathers every comment with its entry's\ntime instead, and a null one clears none. `<field>::<key>` prints one key\nof the record, and a name it lacks (hid, at, …) the newest entry's.\nA reference to a record, `ref://<field>::`, hops to that record.\n\n`<field> --backlinks` prints each record that refers to the field's, one a\nline: its field, then the keys holding the reference, comma-separated.\n\nStructured states (objects with `id` and other fields) render as an `{id}`\nchip on the main info line, with sub-fields broken out on a state second\nline below. Parallel states wrap in `[ … ]` with one inner state per line.\nThe per-entry data block follows the same alignment convention — keys are\nright-aligned so their trailing `:` shares a column when the block goes\nmultiline.\n";

const DELETE_BODY: &str = "USAGE:\n  datum delete [ID_OR_SLUG[,ID_OR_SLUG]...] [-c WHY] [--dry-run] [--atomic | --no-atomic]\n                [-A | -o FMT]\n  datum delete --all [--keep-meta] [-c WHY] [--dry-run]\n\nARGS:\n  [ID_OR_SLUG]  QuickId(s) — hid prefix, slug, `_`/`_LAST`, `<field>:_`,\n                slug wildcard. Multiple targets may be comma-batched\n                (`<id>,<id>,...`); resolution is per-token.\n                A field's name is its newest entry, a whole hid\n                still its entry: `delete alcohol`. After an alias\n                it is the newest entry the alias matches, its state\n                the filter: `datum outside delete`.\n                Omitting the arg targets `_LAST`. Nothing refuses on\n                age: past ten minutes delete warns on stderr with\n                the pointer's age and proceeds (`datum undo` is the\n                way back).\n\nOPTIONS:\n  -c, --comment <WHY>\n                    Say why: appends `deleted: <WHY>` to each row's\n                    comments, in the write that deletes it.\n      --dry-run     Print what would be deleted and exit; no DB writes.\n      --atomic      The default: if any of several targets fails, none\n                    is deleted.\n      --no-atomic   Delete the targets that can be; name each that\n                    fails, and exit 1.\n      --all         Delete every entry, specs, aliases, views, commands,\n                    layouts and flags included, as one command: one\n                    bare `datum undo` brings them all back.\n      --keep-meta   With --all, keep what `tail --show-meta` adds:\n                    specs, layouts, aliases, views, commands, indexes,\n                    kits, flags and `datum meta` notes.\n  -A, --show-all    Show the full entry document for each deleted row.\n  -o, --format-string <FMT>\n                    Render each deleted row through datum's format-string DSL.\n                    Neither with --all, which prints one count line.\n\nEXAMPLES:\n  datum delete                    # delete _LAST (warns if > 10 min stale)\n  datum delete activity:_         # delete latest activity row\n  datum delete a1b2,c3d4          # batched\n  datum delete _ -c \"wrong time\"  # delete, saying why\n  datum delete a1b2,c3d4 --dry-run\n                                  # preview only — no DB writes\n  datum delete --all --keep-meta   # every data entry; the setup stays\n";

const UNDO_BODY: &str = "USAGE:\n  datum undo [--skip-changed]\n\nUndo reverts the last command that changed anything, every entry it wrote at\nonce (db restore, db v2import, kit install, retime --field, a comma-list delete\nor update are each one command), and the next undo the command before that: undo\nwalks back, redo walks forward, and a new command drops whatever was undone, as\nin an editor. It takes no name: `datum revert` is what steps one entry or field\nback. Reads never move it, so `get foo; undo` reverts the last write, not foo;\n`_UNDO` names the entries a bare undo reverts next. An entry another copy has\nchanged since (a sync) is not reverted: the undo refuses, names every such entry\nand what to do about each, and changes nothing. `--skip-changed` takes back the\nrest of the command and leaves those entries as the other copy left them, naming\neach; its redo leaves them too. The stack is this copy's own and starts empty on\na database from before it. A `db restore --hard` drops the history undo reads\nand cannot be undone.\n\nUndo never refuses on age. Past ten minutes it names the age on stderr and\nproceeds anyway: `datum redo` is the way forward again.\n\nEach entry it deletes prints as UNDONE and each it changes otherwise as REVERT,\nnaming the command it took back, `(the UPDATE of 09:01:00+1)`: an update as what\nchanged, after the undo ← before it; a create with `−` on every line, struck\nthrough, `gone`; a delete with `+` on every line, `back`.\n";

const REDO_BODY: &str = "USAGE:\n  datum redo [--dry-run]\n\nThe inverse of `datum undo`. It re-applies the oldest command an undo took back,\nevery entry of it the undo took back (not what an `undo --skip-changed` left as\nit was), and the next redo the one after; a command run since an undo drops what\nwas undone, leaving nothing to redo. Redo of an undone create re-creates the\nentry under the same hid; redo of an undone delete deletes it again. It takes no\nname. A re-created entry prints under its verb, as its log did (MOMENT, ON/OFF);\na deleted one as DELETE, an updated one as UPDATE with what changed.\n\nExits 1 with 'nothing to redo' when nothing lies ahead, so\n`undo; redo; redo` moves once, not twice. --dry-run moves nothing: with a\ncommand ahead it prints nothing and exits 0, with none it prints the redo's\nrefusal and exits 1.\n";

const REVERT_BODY: &str = "USAGE:\n  datum revert <ID_OR_SLUG[,ID_OR_SLUG]...> [--to-version N]\n  datum revert <FIELD[,FIELD]...>\n\nWith ID_OR_SLUG (`_LAST` among them) it steps each entry back to its previous\nstate, so a second revert of it puts back what the first took; --to-version N\ngoes to version N as `datum history` numbers them, for one entry. If one of\nseveral is refused, none is reverted.\n\nWith FIELD it takes back the last command on that field, as far as it wrote the\nfield and its spec: after `moment a,b`, `revert a` takes back a's entry and b's\nstands. A second `revert a` goes on to the command before it. `revert a,b` does\nthe last on each; a field with nothing to take back is named and nothing changes,\nand an entry another copy has changed since refuses it, naming the entry. A whole\nhid names its entry, but a field wins over a hid it only starts.\n\nRevert is a command like any other, one however many entries it moves: a bare\n`datum undo` takes it back, `datum redo` restores it, and it drops what was\nundone. Each entry it deletes prints as UNDONE and each it changes otherwise as\nREVERT.\n";

const HISTORY_BODY: &str = "USAGE:\n  datum history <ID_OR_SLUG[,ID_OR_SLUG]...> [--version N | --diff A B]\n\nA comma list prints each entry's trail in turn, each under its own `hid:` line\n(`--show json`: one array of `{hid, versions}`). `--version` and `--diff` number\nONE entry's versions, so with a list they are refused.\n\nThe trail is read from the entry's ops, a version per change, newest first:\nwhen, its kind, the line that wrote it, what it set and unset, and in a sync\nchain the device that made it. Under each, its origin: who signed it\n(`user@host`), the program and its version, the installation, and the\nscript `DATUM_SCRIPT` named; a part the op does not carry is unknown (a\nbrowser knows no user or host), and an op signed before origins says\n`not recorded`. Every copy that holds the same ops prints the\nsame trail. Where two copies set a key without seeing each other, the later\nversion reads `fork KEY:` with each side (value, device, time, version), and\nthe edit that saw them all `join KEY:` with the value it took and whose side\nthat was. `--version N` prints the entry as version N left it, `--diff A B`\nwhat differs between two; `revert ID --to-version N` goes back to one. An\nentry no command has changed since before ops has no trail yet.\n";

const WHY_BODY: &str = "USAGE:\n  datum why <ID_OR_SLUG[,ID_OR_SLUG]...> [--full]\n\nThe line that wrote the entry, the aliases it went through, and the line\nthey expanded to.\n\n  --full  Then the entry's history, newest first: each version with its\n          own line, aliases and expanded line.\n\nA comma list answers for each entry in turn, each under its own `hid:` line.\n";

const EDIT_BODY: &str = "USAGE:\n  datum edit [ID_OR_SLUG]\n\nID_OR_SLUG omitted edits `_LAST`, asking first when it is stale, as `update`\ndoes.\n\nThe editor is $DATUM_EDITOR, else the `editor` key in datumrc.toml, else\n$VISUAL, else $EDITOR, else `vi` — what `datum config show` reports.\nIt is spawned directly, never through a shell, so a value carrying\nflags — `code --wait`, `emacsclient -nw` — still works.\n";

const RETIME_BODY: &str = "USAGE:\n  datum retime [SLUG[,SLUG]...] [T]\n  datum retime [SLUG[,SLUG]...] [-r] [-t T] [-y]... [-q]... [-d D]\n  datum retime [SLUG[,SLUG]...] --offset DUR [--field F] [--after BND] [--before BND]\n  datum retime [SLUG[,SLUG]...] -T\n\nDEFAULTS:\n  SLUG omitted        → `_LAST` (matches update/delete/undo)\n  SLUG a field        → its newest entry, a whole hid still its entry:\n                        `retime alcohol 21:00`. After an alias, the newest\n                        entry the alias matches, its state the filter:\n                        `datum outside retime 8:00`.\n  No time-args        → set to now\n  T                   → any time -t takes (`datum help time`), read from the\n                        entry's OWN time and zone rather than from now:\n                        `retime <id> 1040` is 10:40 on the entry's day, `+5`\n                        five minutes after it, `-1h` an hour before it,\n                        `yesterday` the day before it. An unsigned number is\n                        a clock time, not minutes (`+30` is the shift). In a\n                        comma list each entry is read from its own time.\n                        Alone T takes a sign (`retime +30`): an unsigned\n                        word alone is a SLUG, since a short hid can be digits.\n  -t T, -q, -y, -d D  → read from now, as a log reads them: `-qqq` is 15\n                        minutes ago, `-t 10:40` 10:40 today, `-y -t 9` 9:00\n                        yesterday, `-yD` all of yesterday. A day alone keeps\n                        the entry's clock: `-y` is yesterday at it.\n  -r/--relative       → the time flags as a pure shift of the entry's time:\n                        `-rqqq` moves it 15 minutes earlier, `-r -y` a day\n                        back at its own clock.\n                        Same flag is `--reverse` on tail; namespaces don't collide.\n  --offset DUR        → explicit ISO duration shift (legacy form)\n  -T/--no-timestamp   → take the time away: the entry becomes untimed. A state\n                        stays as a point; a duration or following state goes.\n\nBULK FILTERS (--field/--after/--before select rows instead of _LAST):\n  BND                 → a duration ago (1d, 30m; H:MM[:SS] too: 9:00 is 9 h ago),\n                        a date (2026-06-01, apr29, today, yesterday), or any\n                        other -t time (9am). Both bounds are inclusive, and a\n                        bare date names that day's opening midnight — so\n                        --before 2026-06-01 excludes June 1.\n\nSEVERAL ENTRIES (a comma list or a bulk filter):\n  --atomic            → the default: if one entry fails, none moves\n  --no-atomic         → move the entries that can be; name each that fails,\n                        and exit 1\n";

const SPEC_USAGE: &[&str] = &[
    "datum setup [--tag T]",
    "datum setup <FIELD> [--json]",
    "datum setup <FIELD> [--from-json JSON] [--kind K] [--add-state S]... [--add-tag T]... ... [--track | --ignore]",
    "datum setup <FIELD> --delete",
    "datum setup --premade [--json]",
];
const SPEC_BODY: &str = "USAGE:\n  datum setup [--tag T]\n  datum setup <FIELD> [--json]\n  datum setup <FIELD> [--from-json JSON] [--kind K] [--add-state S]... [--add-tag T]... ... [--track | --ignore]\n  datum setup <FIELD> --delete\n  datum setup --premade [--json]\n\n`datum setup` lists the fields that have a spec (`--tag T`, those tagged T).\n`datum setup mood` prints mood's spec, `--json` as JSON. `datum setup mood`\nwith flags changes it and prints the whole spec again, each line it changed\nmarked `+`, `-` or `~`; a change that changes nothing writes nothing and says\n`no change`. A field with no spec yet needs `--kind`, unless it has a log to\nread it off. `datum setup mood --delete` deletes the spec document;\n`datum rename mood feeling` gives the field, its entries and spec, another name.\n\n`datum setup --premade` lists the premade examples, fields ready to set up,\nby theme: datum.day's catalog. `--json` prints them whole, each with the\nspec it sets up, which `setup F --from-json` takes as it is.\n\nKIND: what a press of the field means (`datum help logging`). `--as K`\nis `--kind K`, and so is the old `--verb`.\n  moment   a point in time                     datum moment coffee\n  on/off   events that start and stop          datum on work\n  change   transition through distinct states  datum change mood happy\n  record   values with no time attached        datum record book -K title Dune\n  allday   single value for an entire day      datum allday steps 8000\n\n  datum setup tea --kind moment\n\nSTATES AND TAGS: each list takes three operations.\n  --add-state S          append S if it is not listed\n  --remove-state S       drop S, with its color, symbol, description, keys\n                         and assigns\n  --archive-state S      drop S from the list and keep all of that, so its\n                         past rows draw as they did; `setup F` shows it\n                         archived, `datum S` refuses saying so, and\n                         `--add-state S` brings it back\n  --states a,b,c         exactly these, in this order: a state kept keeps\n                         its own, one dropped loses it (`''` clears)\n  --add-tag T, --remove-tag T, --tags a,b\n                         the same, for the tags\n  --state-description S=TEXT\n                         what a state means (`S=` clears it)\nRemoving what is not there writes nothing and says so. The names in\nthese lists are split on commas; one a name holds is written `\\,`:\n\n  datum setup mood --add-state meh --state-color meh=yellow\n\nSHARED STATE WORDS: a state is a word of its own (`datum happy`). Where\ntwo fields list it, the word changes the one set up first, on every copy,\nand `datum check aliases` lists it. `--take-word S` gives S's word to this\nfield instead, on every copy it syncs to; `--leave-word S` gives it back.\nA writer in the sync chain may do neither.\n\nCOLOR: a field draws in a color hashed from its name, a state in one\nhashed from its own, until the spec names one.\n  --color C              the field's color: six hex digits (`#` optional),\n                         an ANSI-256 number or a hue name (red, orange,\n                         yellow, lime, green, mint, cyan, azure, blue,\n                         violet, magenta, pink), as a kit's `color`; any\n                         other C is refused. `--color ''` clears it\n  --state-color S=C      a state's own (`S=` clears it)\n\n  datum setup mood --color '#b87333'\n\nSYMBOLS: a moment dot draws a circle unless its field names a symbol — one\ncharacter, drawn in the dot's color in the dayview and in `now`'s band.\n  --symbol CHAR          the field's symbol (`--symbol ''` clears it)\n  --state-symbol S=CHAR  a state's own, over the field's (`S=` clears it)\n  --symbol-by KEY        pick the symbol by a data key's value...\n  --symbol-map V=CHAR    ...one value at a time (`V=` removes it); a\n                         value the map does not name draws `--symbol`\nTheir old names, `--glyph` and the rest, are refused, naming these.\n\n  datum setup coffee --symbol ● --symbol-by size \\\n    --symbol-map small=• --symbol-map large=☕\n\ndraws ☕ for `coffee size=large`, • for `size=small`, ● for anything else.\nThe band gives each slice of time one column, so a symbol two columns wide\nthere (most emoji, like ☕) draws as ● in the band and as itself in the\ndayview.\n\nICONS: `--icon FILE` gives the field's dots an .svg of their own in the\ndayview (`--icon ''` clears it; the `<svg …>` itself is taken for a FILE). One <svg> element with a viewBox, at most\n4 kB, and nothing that runs, styles or links outside it; `fill=\"currentColor\"`\ntakes the dot's color. The band is text and cannot draw it, so there the\ndot draws its symbol — ● unless `--symbol` names one.\n\nKEYS: a declared key is a slot of every log of the field, as if an alias\nhad written it after the line's own `-k`/`-K`. `-k`/`--data-key` adds a\n`-k` one, `-K`/`--id-key` a `-K` one (its value goes into the slug), in the\norder they bind; a key already declared takes its new spelling in its place,\nand `--remove-key K` takes one away (a state's own are `--state-key S=`'s).\n`--key-type K=TYPE` gives a declared key a type (TYPES below; `K=` clears\nit), and `--key-order a,b,c` puts the keys in that order:\n  K        required        -k K\n  K=       optional        -k K=\n  K=D      default D       -k K=D\nAn assigned key takes no positional: `--assign K=V` writes K=V onto every\nlog, `--id-assign K=V` into the slug too, and `--assign K=` removes one.\nPositionals bind in declared order after the field (after the state, for a\nchange), the `-K` ones first as on any line:\n`setup juice --kind moment --data-key cups --data-key temp=cold`\nmakes `datum juice 2` store cups 2, temp cold. A key the line or its\nalias names keeps the line's form. Only an active entry takes them — a moment,\nan on, a record, a change to a named state; never an off, false, null,\nIGNORED or TRACKED. An alias of several sides gives each side its field's\nkeys, and a key two sides declare is one slot.\n\nA state may declare keys of its own, in the same spellings — `--state-key\nS=K` (the flags naming S give its whole list, an `S=` clearing those\nbefore it) — and assign its own with `--state-assign S=K=V`.\nThey join the field's when an entry is in that state, overriding a field\nkey of the same name:\n`setup mood --kind change --states happy,sad --state-key sad=reason`\nmakes `datum sad because` store reason because, and a bare `datum sad`\nrefuse the missing key; `datum happy` does not ask for it.\n\nSIZE: a dot is one standard size, in the dayview and the nowview alike: half\nas tall as a lane with no `--height`, whatever its own lane's height.\n  --symbol-scale N       N times that tall, past its lane's edges where the\n                         lane is thinner (`1` clears it)\n  --symbol-aspect N      N times as wide as it is tall (`1` clears it)\nA dot's alone: a period's size is its lane, and the band draws every dot one\ncolumn wide.\n\nPLACE: a field's lane in the day, in fractions of the day.\n  --y N, --height N      where it is and how tall (`''` clears either)\n  --relative-to F        anchored to F's lane instead (`''` frees it), at\n  --anchor-pos N         its start, over the height of F's lane (0), and\n  --anchor-size N        its height, over the height of F's (1)\n  --anchorable           others may be anchored to this field, in\n                         datum.day; `--not-anchorable` clears it\n\nLABELS: `--labels cups=over,at=under` is what the field's marks print and\nwhere, exactly these (`''` clears): a data key, `field`, `at` (the time) or\n`state`. A dot's stand over, under, before or after it; a bar's\nover-start, over-middle, over-end, the same under-, or inside-start,\ninside-end, outside-start and outside-end.\n\nWORDS: the field's name and its states are words a line may start with\n(`datum coffee`), until `--no-autoalias`; `--autoalias` makes them again.\n\nNEVER OFF: `--never-false` says a change field is always in one of its\nstates, as an environment is: datum.day's ring then leaves a gap where its\n`off` would stand, and it gets no `FIELDe` alias for one. `--allow-false`\nclears it. A field whose states name `false` keeps its `off`.\nWith `--only-listed-states` as well, an `off` or a `change FIELD false` is\nrefused.\n\nHIDDEN: `--hide` keeps the field out of the pictures, the dayview and\nthe nowview, and `setup F` says so. It still logs, and `tail`, `stats` and the\nrest still read it. `--draw` draws it again. On a template it is every field\nthe template covers, and a covered field's own `--draw` or `--hide` wins.\n\nNEW FIELDS: a log naming a field brings it into being, unless the database\nor a template says not. `datum db config auto_setup false` refuses a write\nto a field that has no entries and no spec of its own, in this database and\nevery copy it syncs to, so a mistyped name creates nothing; the line's\n`--setup` creates it. `--auto-setup false` on a template (`setup\n'issue__%hid:8%' --auto-setup false`, or a kit's `auto_setup = false`) does\nthe same for a field it covers, or one beginning with its literal head\n(`issue__`), whatever the database says, and `--auto-setup true` opens the\nfields it covers in a database that is closed; `''` clears it, leaving the\ndatabase's. Only a template takes it. There a write naming\nthe start of one field names that field (`datum help names`).\n\nONLY WHAT IS LISTED: each is off until set, and refused at log time.\n  --only-listed-keys     a data key the spec does not declare is refused\n                         (`datum check` flags old ones); `--any-keys` clears it.\n                         The spec's `--remainder` key counts as declared\n  --only-listed-states   a state the spec does not list is refused (off\n                         stays allowed unless `--never-false`);\n                         `--any-states` clears it\nRequired keys are required either way.\n\nLEFTOVER WORDS: words no slot takes are an error, unless the line says\nwhere they go (`-R KEY`) or the spec does:\n  -R/--remainder KEY     send them to KEY, as `-R KEY` would — e.g.\n                         `--remainder extra_data` (`''` clears it)\n  -S                     with `-R KEY`, joined into one string\n  -C                     kept as one comment instead\nEither names the whole route, replacing the spec's.\n\nCOLLISIONS: a log landing on an entry the field holds (the same id, or the\nsame instant) updates it, unless the spec says how:\n  --conflict update      both entries' keys, the new value where they differ\n  --conflict replace     the new entry's keys alone, and its length or lack\n                         of one: a start replaces a moment\n  --conflict merge       a key both hold differently, the state too, is a\n                         list of both\n  --conflict refuse      nothing is written, exit 11 (`''` clears it: update)\n  --key-conflict K=S     a data key's own, one of the four, over the field's\n                         for K alone (`K=` clears it)\nWith a key's own, refuse refuses a value the two entries hold differently,\none only one holds included, and the keys with their own combine as theirs\nsay. One that changes nothing says NODIFF and exits 0. A line's own\n`--conflict`, `--update` or `--merge` wins over the field's and the keys'.\n\nREFERENCES: a state `field:id`, no space at the `:`, is a full slug on any field.\n  --state-lookup-field F\n                         a bare state names the entry `F:<state>`, so\n                         `setup issue --state-lookup-field issue_state`\n                         makes `change issue queued` refer to\n                         `issue_state:queued` (`''` clears it). One field\n                         name, never a template.\nA data value `ref://<slug>` refers to that entry, on any key; a literal is\n`'\"ref://…\"'` or `str://ref://…`, stored `str://ref://…` and shown without\nthe `str://`. On a key whose subfield `value_type` is `ref` or `ref[]` (`--from-json`,\nor a kit's field spec) a bare slug refers too: `needs=issue:k7f2a`.\n`datum check refs` lists the references that name no live entry.\n\nTRACKED OR IGNORED: `--track` writes an ATTEND row with the spec where the\nfield is ignored, as `datum track` does, and no row anywhere else; `--ignore`\nan IGNORE row for a field not ignored already. One command, so one `undo`\ntakes back the spec and the row together:\n  datum setup coffee --from-json '{\"verb\":\"moment\",\"symbol\":\"☕\"}' --track\n\nTYPES: a subfield's `value_type` parses its value at log time and on `update` or `merge`:\n  number    a point for the decimal, `_` between digits (`1_000.5`); a\n            comma makes a list, so `3,5` is refused (that is `number[]`)\n  bool      `true` or `false`\n  date      any day `-d` takes, stored `2026-10-07`\n  datetime  any `-t` form, stored `2026-10-07T09:00:00`\n  string    kept as typed: `007` and `1e5` are not numbers\n  number[], string[], bool[], ref[]\n            a list, each element parsed as its type or the value\n            refused: a glued comma always splits (`8,8,6`), one value\n            is a one-item list (`8` → [8]), and `[8, 6]`, `[8,]` or\n            `[a,b]` works too; a bracket value that does not read as\n            a list (`[3d,4]`) is refused\n  array     a list of anything\nA key named `…_time`, `…_date`, `…_dur`/`…_duration` or `…_num`/`…_number`\n(`dueDate` too, not `duedate`) is typed by its name; a `…_time` value is an\ninstant, any `-t` form read from the entry's time, stored as v2 stored it:\n`{utc, o, tz}`. A value that does not parse is refused and nothing is written.\nOne another device wrote is merged as it is, and `datum check` lists it, as it\nlists an old value that a type declared later doesn't fit (`reps: 8` under\n`number[]`). `datum update <hid> reps=8` writes that value again, typed. A\n`…_time` value logged before it was an instant, a clock time without its day,\nis listed too: `datum reparse <hid> --fix` reads the day again from the\nentry's line.\n";

const ALIAS_LONG_DESCRIPTION: &str = "Aliases expand argv before the parser sees it, so an alias can stand in for any prefix of a `datum` invocation — command, field, flags, or all three.\n\nA standalone, whitespace-bounded `,` token splits one invocation into N sides that write atomically, at one time unless a side names its own. The trigger works at the top-level CLI, inside alias bodies, and through chains of alias-of-alias (multi-of-multi flattens to N flat sides). The comma must be its own token: `vertical , sit` triggers a multi. Inside a word it joins a list instead — `vertical,sit` is one parallel state, `key=a,b` one list value — and a comma touching one side only (`vertical, sit`) is refused. A side is a log command, `flag` or a command that only reads: any other (`delete`, `update`, `setup` with changes, `undo`) and a log's `-u` write as they run, so a line holding one is refused and nothing is written; `--dry-run` previews it all the same.\n\nKey slot forms (`-k` and `-K` accept the same three shapes): `-k key` is required and errors at call time if unfilled, `-k key=` is optional with no default (silently skipped), `-k key=val` defaults to `val` when no value is supplied. A `-k` or `-K` name declared on multiple sides becomes a shared slot — one call-site value propagates to every declaring side. The `.` token skips a slot on its side; for a shared slot it skips on all sides.\n\n`--` semantics in multi-entry contexts: inside an alias body, flags before `--` scope to their side and flags after `--` apply to all sides. `--` is implicit at the end of every alias body, so call-site flags apply to all sides by default. A `--` inside an alias body does not propagate past the alias boundary.\n\nTime flags at the call site compose with the ones the alias bound: `-q` and a relative `-t` add to whatever time the alias bound — on an alias bound to `-t +5`, `-t +10` writes at +15 — and `-y` and `-d` move the day of a clock it bound; beside a relative time they need one (`datum help time`). A time flag on one side of a `,` is that side's: `moment tea -t 9:00 , change mood calm -t 9:10` writes tea at 9:00 and mood at 9:10, and a side naming no time takes the first timed side's, but a `record` or `remark` naming none stays untimed.\n\nAfter a multi-entry write, `_LAST` refers to every entry written by the most recent invocation, so `rekey _LAST oldkey=newkey` affects every row of the atomic group. A subsequent single-entry write resets `_LAST` to that one row.\n\nAfter an alias's slots are filled, a word naming a command runs that command on the alias's field: a log command logs (`bed off`, with `bed` = `on sleep`, turns sleep off), and any other takes the field as its first word, with the state the alias names as its filter where it takes one (`outside tail`, with `outside` = `change environment outside`, is `tail environment:outside`, and a command on an entry — `get`, `update`, `merge`, `retime`, `delete`, `why` and the like — the last entry it selects: `outside retime` retimes the newest entry in it, as `retime environment:outside:_`, and `coffee get` is `get coffee:_`) and ignoring its other data. `update` and `merge` read their bare words as the field's own line does: `outside update inside 4` makes that entry inside, 4 minutes long, a word past the slots refused. An alias of several fields passes them all. Slots fill first, so a state wins over a command: `envi tail`, with `envi` = `change environment`, changes to «tail», and `envi . tail` is `tail environment`. A duration's slot is the exception: no command reads as a length, so `bed tail` is `tail sleep`. `.` takes a slot's default (a change's state is true, an on's length none, a key its default or nothing, a required key refuses it), and `...` is a `.` for every slot left: `practice ... tail` is `tail session` when `practice` = `moment session -k skill -k dur`.\n\nA line's first word is read by level, and the first level that has it wins: an alias of yours, one named like a command only once you said yes to it running in the command's place (`alias set` asks; `--yes`, or `update alias:NAME shadows=true`, says yes unasked); a built-in command; a kit's alias, so no kit takes `del` from you; a field, as its own command with it (`coffee` is `moment coffee`); a state, its field changed to it (`happy` is `change mood happy`), where two fields list it the one set up first, on every copy, unless `datum setup <field> --take-word <state>` gives it to the other, which a writer in a sync chain may not, though a field or a state named like a flag (`--note`, `-y`; a number such as `-1` is a name) is no word, refused where it is set up and read past where another copy's spec brings one; the start of an entry's hid, 3 characters or more, or a `,` list of them, as `get` on those entries or the command the next word names (`datum d4g,t22,abc del` deletes all three), a start of several entries' hids refused naming them; a word starting a field's name is no hid's, and a new hid starts as no field does. A word no level has is refused as no command, field, state or hid, offering the words near it among the commands, fields, states and aliases (`cofee`: did you mean `coffee`?) and `datum setup <word>` to begin tracking it; only that refusal looks for them, so a word that runs pays nothing for it. `\\word` reads past every alias of its name, as `\\ls` does in a shell: with an alias `tail`, `datum '\\tail'` runs the command, quoted since a shell takes a bare backslash for itself. Inside an alias its own name does the same, so `coffee` = `coffee , moment caffeine mg=100` logs the field coffee and then caffeine; two aliases naming each other are still refused as a cycle. An alias named like a command that no one said yes to, one another copy synced or a backup or an import brought, is read with a kit's, below the command; `datum check aliases` lists every alias that runs in a command's place, what it runs and who its writer says wrote it, and each field, state and alias of yours and each kit command a command takes, as a newer datum may add one, with the form that still reaches it.\n\n`datum alias install zsh >> ~/.zshrc` (or `bash >> ~/.bashrc`) adds a loop to the rc file, which `install` prints and does not write, so a new shell runs each alias, and `moment`, `on`, `off`, `change`, `record`, `remark` and `allday`, by its bare name, making a shell alias only of a name that is not already a command (`find` stays `/usr/bin/find`). The loop reads the names from `datum alias list --names`, so only names, never code, come from datum as a shell starts; `datum alias uninstall zsh` takes the loop out.\n\n`datum alias list --field coffee` lists every alias that relates to a field in any way: one that logs it, alone or among others, and one that runs a command over it, as `tail coffee` does. One whose fields are known only when it runs is listed too, saying why. `--json` gives each alias its `fields`, a list, and `unresolved`, why there may be others.";

const ALIAS_BODY: &str = "USAGE:\n  datum alias show <NAME>\n  datum alias set <NAME> <EXPANSION> [--yes]\n  datum alias list [--names | --field <FIELD>] [--width N]\n  datum alias remove <NAME>\n  datum alias install <zsh|bash>\n  datum alias uninstall <zsh|bash>\n\n  show        Print what <NAME> expands to, and the kit it came from.\n  set         Make <NAME> expand to <EXPANSION>, replacing what it did.\n  list        Every alias, yours and those field specs make; --names\n              prints only the names a shell alias can take, one a line.\n              --field F lists those that relate to F in any way: that\n              log it, alone or among others, or run a command over it.\n              One whose fields are known only when it runs is listed\n              too, saying why. In --json each has its `fields`, a list,\n              and `unresolved`, why there may be others.\n              --width N fits each line to N columns, 0 for unlimited\n              (default: the terminal's width; piped, unlimited).\n  remove      Delete an alias of yours. One a field spec makes is\n              changed in that spec.\n  install     Print the loop that runs your aliases by bare name in a shell.\n  uninstall   Take that loop out of the shell's rc file.\n\nWHICH WORD RUNS:\n  A line's first word is read by level, and the first level that has\n  it wins:\n    1. an alias of yours, one named like a command only once you said\n       yes to it running in the command's place (asked by `alias set`,\n       or `--yes`)\n    2. a built-in command\n    3. a kit's alias, so no kit takes `del` from you\n    4. a field: its own command with it (`coffee` is `moment coffee`)\n    5. a state: its field changed to it (`happy` is `change mood happy`)\n    6. the start of an entry's hid, 3 characters or more, or a `,` list\n       of them: `get` on those entries, or the command the next word\n       names (`datum d4g,t22,abc del`); a start of several entries'\n       hids is refused, naming them. A word starting a field's name is\n       no hid's, and a new hid starts as no field does.\n  A word no level has is refused as no command, field, state or hid,\n  offering the words near it (`cofee`: did you mean `coffee`?) and\n  `datum setup <word>` to begin tracking it.\n  `\\word` reads past every alias of its name, as `\\ls` does in a\n  shell: with an alias `tail`, `datum '\\tail'` runs the command, quoted\n  since a shell takes a bare backslash for itself. Inside an alias its\n  own name does the same, so with\n    datum alias set coffee \"coffee , moment caffeine mg=100\"\n  `datum coffee` logs the field coffee and then caffeine. Two aliases\n  naming each other are still refused as a cycle.\n  An alias named like a command that no one said yes to, one another\n  copy synced or a backup or an import brought, is read with a kit's,\n  below the command. `datum check aliases` lists every alias that runs\n  in a command's place, what it runs and who its writer says wrote it.\n  It lists too each field, state and alias of yours and each kit command\n  a command takes, as a newer datum may add one, with the form that still\n  reaches it (a field `tail`: `datum moment tail`).\n  `datum update alias:NAME shadows=true` sets the mark too, unasked, as\n  `alias set --yes` does; `shadows=false` takes it off.\n\nIN YOUR SHELL:\n    datum alias install zsh >> ~/.zshrc\n    datum alias install bash >> ~/.bashrc\n  `install` prints a loop and writes no file; added to the rc file, it\n  makes a new shell run your aliases, and moment, on, off, change,\n  record, remark and allday, by bare name: `asleep` is `datum\n  asleep`. It makes a shell alias of every name that is not already a command,\n  so `find` stays /usr/bin/find. The names come from `datum alias list --names`, one a\n  line, leaving out any a shell alias cannot take: only names, never\n  code, come from datum as a shell starts. An alias added later is\n  there in the next shell. `--db NAME` prints the loop for that\n  database's aliases; with several added, the first that has the name\n  runs it. `datum alias uninstall zsh` takes the loop out of ~/.zshrc\n  ($ZDOTDIR's).\n\nATOMIC MULTI-ENTRY ALIASES:\n  A standalone, whitespace-bounded `,` token splits one invocation\n  into N sides that all write atomically, at one time unless a\n  side names its own. A side is a log command, `flag` or a command\n  that only reads: any other (`delete`, `update`, `setup` with\n  changes, `undo`) and a log's `-u` write as they run, so a line\n  holding one is refused and nothing is written; `--dry-run`\n  previews it all the same.\n  Works at the top-level CLI, inside alias bodies, and through chains\n  of alias-of-alias (multi-of-multi flattens to N flat sides).\n\n  The comma must be its own token: `vertical , sit` triggers a multi.\n  Inside a word it joins a list instead — `vertical,sit` is one\n  parallel state, `key=a,b` one list value — and a comma touching one\n  side only (`vertical, sit`) is refused.\n\n  Examples:\n    datum change body vertical , change body sit\n        Two same-field changes at one time merge into one\n        body row with state=Parallel([vertical, sit]).\n    datum alias set oov \\\n        \"change environment outside , change body vertical\"\n        Define a multi-entry alias. `datum oov` writes both rows.\n    datum alias set caf5 \"moment caffeine -t +5\"\n        A one-sided alias binding a time.\n\nCALL-SITE TIME FLAGS:\n  Compose with the alias-bound ones: -q and a relative -t add to\n  whatever time the alias bound, and -y / -d move the day of a clock\n  it bound; beside a relative time they need one. An absolute -t\n  replaces the bound clock and keeps the bound offset, either way\n  round.\n\n    datum caf5               caffeine at now + 5 min (the bound time)\n    datum caf5 -t +10        now + 15\n    datum caf5 -t 10:00      10:05\n    datum caf5 -q            now + 5 then 5 back, so now\n    datum caf5 -y -t 10:00   10:05 yesterday\n\n  A time flag on one side of a `,` is that side's, and a side naming\n  no time takes the first timed side's; a `record` or `remark` naming\n  none stays untimed:\n\n    datum moment tea -t 9:00 , change mood calm -t 9:10\n                             tea at 9:00, mood at 9:10\n\nKEY SLOT FORMS (-k / -K):\n  -k key       required (errors at call site if unfilled)\n  -k key=      optional, no default (silently skipped if unfilled)\n  -k key=val   defaulted (auto-filled with `val` when unfilled)\n\n  A `-k` (or `-K`) name declared on multiple sides becomes a shared\n  slot — one call-site value propagates to every declaring side. `.`\n  skips a slot on its side; `.` for a shared slot skips on all sides.\n\nFIELD SLOT FORMS (-F):\n  Same three shapes as `-k`/`-K`: the value is appended to the field\n  with `__` and builds its name only, so `issue -F issue_id` logs\n  `issue__<value>` and stores no issue_id. With istart = \"change issue\n  -F issue_id in_progress -k by\", `datum istart ex7nmrmh jade` changes\n  issue__ex7nmrmh with by=jade. To keep the value as data too, declare\n  a `-k` for it as well. `update <hid> issue_id=…` stores data and moves\n  nothing; `update <hid> field=…` moves the entry. `%-key%`, which did\n  this in a field template, is retired.\n    -F key         required (errors if unfilled)\n    -F key=        optional (the field stays `issue` when unfilled)\n    -F key=val     defaulted (`issue__val` when unfilled)\n\n  Several `-F` append in order: `issue -F a -F b x y` logs\n  `issue__x__y`. Shared across sides by name like `-k`: one\n  call-site value propagates to every declaring side.\n\nAN ENTRY'S NAME FILLED:\n  `update` and `merge` fill the placeholders in the entry they name\n  from the line's keys, as a log fills its field:\n    datum alias set ititle \"update issue__%issue_id%:doc -k issue_id -k title\"\n  makes `datum ititle abcd1234 next` retitle `issue__abcd1234:doc`. A\n  `%key%` with no value is refused by name; `%?key%` may be empty.\n\n`--` SEMANTICS IN MULTI-ENTRY CONTEXTS:\n  Inside an alias body, flags before `--` scope to their side; flags\n  after `--` apply to all sides. `--` is implicit at the end of every\n  alias body, so call-site flags apply to all sides by default. A `--`\n  inside an alias body does not propagate past the alias boundary.\n\nTRAILING COMMANDS:\n  Once an alias's slots are filled, a word naming a command runs that\n  command on the alias's field, and the words after it are its own. A\n  log command logs: with bed = \"on sleep\", `datum bed off` turns sleep\n  off.\n  Any other command takes the field as its first word, and the state\n  the alias names as its filter where it takes one (`tail F:S`, `stats\n  F:S`); the alias's other data it ignores. A command on an entry\n  (`get`, `history`, `why`, `edit`, `update`, `comment`, `merge`,\n  `rekey`, `retime`, `delete`) acts on the last entry the alias\n  selects: in its state `F:S:_`, else the field's newest (`coffee get`\n  is `get coffee:_`). `update` and `merge` read their bare words by\n  the field's own line: a change's state, its keys, then a length,\n  and a word past them is refused, as a log refuses it. An alias of several fields passes them all, as\n  `tail body,eat`; a command that takes none refuses them.\n\n  Slots fill first, so a state wins over a command; a length is the\n  exception, since no command reads as one (`bed tail` is `tail\n  sleep`). With envi = \"change environment\" and outside = \"envi\n  outside\":\n    datum envi tail          changes environment to «tail»\n    datum outside tail       tail environment:outside\n    datum envi . tail        tail environment\n    datum outside retime 8:00\n                             retime environment:outside:_ 8:00\n    datum outside update inside 4\n                             the last outside entry, made inside\n                             and 4 minutes long\n\n  `.` takes a slot's default: a change's state is true, an on's\n  length none, a `-k key=val` val, a `-k key=` nothing, and a\n  required `-k key` refuses it. `...` is a `.` for every slot left, so\n  a long alias reaches its command: with practice = \"moment session -k\n  skill -k dur\", `datum practice ... tail` is `tail session`.\n\n`_LAST` AFTER A MULTI-WRITE:\n  `_LAST` refers to every entry written by the most recent invocation,\n  so `rekey _LAST oldkey=newkey` affects every row of an atomic group.\n  A subsequent single-entry write resets `_LAST` to that one row.\n";

const GREP_BODY: &str = "USAGE:\n  datum grep <PATTERN>... [-f FIELD,...] [-A | -o FMT] [--width N] [--iso-times]\n\nARGS:\n  <PATTERN>...    One or more regex patterns; rows must match EVERY one\n                  (AND semantics). Each pattern is matched against the\n                  entry as `datum edit` shows it (field, state, data, time,\n                  duration, location, …) serialized to JSON, plus its slug.\n                  System fields (hid, content_hash, raw_input, …) are not\n                  searched.\n\nOPTIONS:\n  -f, --field <F,...>  Restrict the search to entries on these fields.\n  -A, --show-all       Show the full entry document (verbose form).\n  -o, --format-string <FMT>\n                       Render each hit through datum's format-string mini-DSL.\n      --width <N>      Fit each line to N columns, 0 for unlimited (default:\n                       the terminal's width; piped, unlimited).\n      --iso-times      Every time and date in full ISO 8601, nothing relative.\n\nEXAMPLES:\n  datum grep coffee                      # any entry mentioning 'coffee'\n  datum grep -f mood happy               # mood rows with state matching 'happy'\n  datum grep -A kg caffeine              # rows matching both, each shown whole\n";

const CHECK_BODY: &str = "USAGE:\n  datum check [CHECKER]... [--fix]\n  datum check --list\n\nARGS:\n  [CHECKER]...   Run only the named checker(s). With no positionals, every\n                 checker runs, `db` last, each saying so on a terminal as it\n                 starts, and a line per checker says how\n                 many problems it found: each, where five or fewer, and\n                 otherwise the first five. Named, a checker lists every\n                 one, `tz` with the entries around each. A second run reads\n                 again only what the last found and what changed since.\n                 Known names:\n                   entries    Content hashes, unknown fields, undeclared or\n                              mistyped data keys, unbuilt kit indices\n                   verbs      Drift between stored verb and derive_verb\n                   aliases    Spec/user alias divergence + state collisions\n                              and words a command takes\n                   slugs      Drift between stored slug and re-derived slug\n                   integrity  Timeline warnings: a second open, a close with no\n                              open, overlapping blocks, a --last-state that\n                              disagrees, an entry after its field's FINISHED\n                   flags      Pending review markers from `datum flag`\n                   tz         Stored UTC offset vs timezone at that instant, and\n                              a zone other than the `timezone` field holds\n                   refs       State and data references naming no live entry\n                   stats      A sample of stats' cached days against the entries\n                   spool      Changes queued while the write lock was held:\n                              one that cannot land, holding every later one\n                              behind it, one still waiting, one set aside\n                   install    What `datum install` set up: tab completion, the\n                              sync daemon running this binary; with\n                              `update_check = true`, a newer release\n                   keys       A key `+=` / `-=` changed whose record the merged\n                              history now gives otherwise\n                   db         SQLite's integrity_check of every page of the file\n                              and every index against its table, which grows\n                              with the file (seconds on a large one), so it runs\n                              last, bare `check` included; each backup step\n                              runs the cheaper quick_check first, and `datum db\n                              info` shows the last result\n\nOPTIONS:\n  --fix          Rewrite drifted `verb` / `slug` columns to match what\n                 the live deriver would produce; annotate alias state\n                 collisions with the explicit first-set-up-wins\n                 resolution; rewrite legacy `content_hash` columns\n                 that disagree with `expected_content_hash`; drop\n                 cached stats days that differ from the entries;\n                 write each drifted key's value as the history gives\n                 it, as a remark on its field; set aside the queued\n                 change that cannot land; relabel each entry whose\n                 zone is not the one the `timezone` field holds at its\n                 instant to that zone, keeping the instant; rebuild\n                 each index that differs from its table (REINDEX).\n  --list         Print the set of known checker names and exit.\n\nThese are this copy's own checks. Sync's, this copy's rows against its\nsync ops and what waits on sync, are `datum sync check [--fix]`.\n  --width N      Fit the entries each checker lists to N columns, 0 for\n                 unlimited (default: the terminal's width; piped, unlimited).\n  --iso-times    Every time and date in those entries in full ISO 8601.\n\nEXAMPLES:\n  datum check                  # every checker, the file's pages last\n  datum check verbs            # only verb-drift\n  datum check aliases --fix    # only alias divergence, annotate collisions\n  datum check integrity flags  # only the queue + review-marker views\n  datum check slugs --fix      # rewrite drifted slug columns in place\n";

const DAYVIEW_BODY: &str = "USAGE:\n  datum dayview [FIELD,...] [OPTIONS]\n\nOPTIONS:\n  --start-date <DATE>      Start date (ISO YYYY-MM-DD or relative offset like -3, 0)\n  --end-date <DATE>, -d    End date (default: today)\n  --days <N>, -n           Number of days (default: 1)\n  --width <N>              SVG width in pixels (default: 2000)\n  --height <N>             Total SVG height (auto from day-height + days when unset)\n  --day-height <N>         Per-day band height (default: 100)\n  --time-axis-height <N>   Bottom time-axis strip height (default: 15)\n  --label-width <N>        Date-label column width (default: from the label\n                           font). 0 draws no date labels — the bands start at\n                           the margin\n  --margin <N>             Outer margin (default: 2)\n  -o, --output-file <PATH> .svg / .png / .html (default: SVG to stdout)\n                           PNG needs rsvg-convert on PATH (librsvg)\n  -w, --watch              Redraw on a 5-minute poll loop\n  --orientation <O>        horizontal (default): time runs left to right and the\n                           days stack as rows. vertical: time runs top to bottom\n                           and the days stand side by side as columns, the way\n                           most calendars draw a week, and perhaps the better\n                           fit on a phone. Pivoted, the size flags pivot with\n                           it: --width spreads the days, --height is the day's\n                           length, --day-height a column's width, the time axis\n                           runs down the left and the date labels across the top\n  --horizontal, --vertical Shorthand for --orientation\n\nA day is drawn on the clock it was lived by: the zone its entries were\nlogged in, whatever zone this machine is in now. Where that clock jumped\nforward (summer time beginning, a flight east) the times it skipped are\nhatched gray. Where it jumped back, the times it repeated fork the day into\na lane for each time they happened, and an entry is drawn in the lane of\nthe offset it was logged at. Each end is labelled with its offset: UTC+2.\n";

const NOWVIEW_BODY: &str = "USAGE:\n  datum nowview [FIELD,...] [OPTIONS]\n\nOPTIONS:\n  --context <DUR>          Context before the instant (e.g. 15m, 1h). Default: 0\n                           — the snapshot: each field's state, no time band\n  --history <DUR>          The same flag, under its older name\n  --labels                 Name each field's state in its color, in a gutter\n                           right of the picture, or below it when vertical,\n                           and key the moment dots in the window there, the\n                           gutter taken from --width (--height when vertical)\n                           when given (off by default)\n  --surround <DUR>         Also draw this much time either side of the window,\n                           outside the SVG's box, for a viewer to pan or zoom\n                           into (before it only when it ends at now)\n  --ahead <DUR>            Also draw this much past now, behind the now line,\n                           for a viewer that slides the picture along with the\n                           clock; with whole-minute marks in a window of 5m or\n                           less (a window ending at now)\n  -t, --time <TIME>        The instant the now section is about instead of now,\n  -d, --date <DATE>        with the window centered on it and its time written\n                           under the section; the time flags as the log\n                           commands take them\n  -q, --quick              (-q = 5 min back, stackable)\n  -y, --yesterday          (a day back, stackable)\n  -z, --timezone <TZ>      The zone -t and -d are read in\n  --center <TIME>          Center the window here instead, any -t value: the\n                           section stands at its instant, or at the edge the\n                           instant lies beyond\n  --width <N>              SVG width in pixels (auto-scales with --context when\n                           unset; 300 when vertical)\n  --height <N>             SVG height in pixels (default 300; auto-scales with\n                           --context when vertical)\n  --orientation <O>        horizontal (default), or vertical: time runs down\n                           the page as a calendar's does, and each field is\n                           a column; --horizontal / --vertical for short\n  --margin <N>             Outer margin (default 2)\n  --time-axis-height <N>   Time-axis strip height (default 15)\n  -o, --output-file <PATH> .svg / .png / .html, or - for stdout (default: SVG to\n                           stdout; the terminal band is `datum now`)\n                           PNG needs rsvg-convert on PATH (librsvg)\n  -w, --watch              Redraw on DB change (60s idle refresh)\n";

const DB_BODY: &str = "USAGE:\n  datum db\n  datum db info [TARGET] [--all]\n  datum db purge [--leave [--force] | --rejoin] [--yes | -y]\n  datum db purge --chain [--yes | -y] [--admin-key <FILE>]\n  datum db backup <PATH | -> [--overwrite] [--current]\n  datum db backup [--to DIR] (--auto | --every DUR) [--slots N] [--all] [--dry-run [--span DUR]]\n  datum db backup [--to DIR] --no-auto [--all]\n  datum db backup --list DIR\n  datum db backup status\n  datum db restore <PATH | -> [--merge | --hard [--leave]] [--force] [--dry-run] [--yes | -y] [--if-unchanged FP]\n  datum db restore <PATH | -> --hard --chain [--dry-run] [--yes | -y] [--admin-key <FILE> | --approve-link <LINK> --approval-code <CODE>]\n  datum db migrate [run | status | edit]\n  datum db v2import [FILE | - | --from FILE] [--dry-run]\n  datum db config [auto_setup [true | false] | icon [NAME] | timezone_follow [ask | auto]]\n  datum db attachment [<HASH>]\n  datum db rename <NEW>\n  datum db ops export [--vouch]\n  datum db ops import [FILE | -]\n\nInfo prints one block per database, as `datum db` alone does: where the\nfile is, its schema version, live and deleted entry counts, the\ntracked/ignored tally that `datum fields` reports one field at a time, the\nlast write, the size on disk, and whether SQLite found the file whole when\n`datum check db` (integrity_check) or a backup step (quick_check) last read\nevery page of it: `file: ✓` and when, `✗`, when and what it said, which fails\nthe command, or not checked yet. The schema row reads the version the file holds: `v<N> ✓\n(current)`, `⚠ (older than current v<N>)`, or `✗ (newer than binary\n(v<N>))`. One that will not open says `✗` and why, and one that is not there\nsays `✗ (missing)`. None of those fails the command.\n\nInfo reads the active database (`--db`, else `$DATUM_DB`, else `db_path` in\ndatumrc.toml, else the default), whose `source` row says which of them named\nit (`flag`, `env`, `toml` or `default`), or TARGET: a registered name, or a\npath — anything containing `/`, starting with `.`, or ending in `.db`. --all reads every database instead: the names\nin the registry (`<config>/datum/dbs.toml`) plus every `*.db` in the data\ndirectory (`$DATUM_HOME`, else `$XDG_DATA_HOME/datum`), one block each, the\nregistry's path winning a name collision.\n\nInfo only READS a TARGET, and every database --all lists: it does not\nmigrate one, so an older one stays as it is until a command opens it with\n`--db`. The active database is the exception — every command, this one\nincluded, brings it to this binary's schema before it runs. It also creates\na missing parent directory for a TARGET path. What it never does is create\nthe database file itself, or add an unknown name to the registry.\n\nInfo says `last write`, the newest live entry's modify time in the host's\nzone, `(none)` when there is no live entry. A row whose read fails prints\n`QUERY ERROR` (red when color is on) and says why on stderr, the rows that\ndid read still print, and the command exits non-zero.\n\nPurge leaves nothing of this copy of the database, as deleting its file\nwould; other copies keep theirs. It drops every table, sync's included: its\nops, its chain and its endpoint key go, so the purged copy is a new one, in\nno chain. A copy in a chain says which it means, or is refused:\n--leave signs its departure and syncs it, as `sync chain leave` does,\nrefusing until a member holds it (--force tells no one); --rejoin keeps its\nendpoint key and where its members were last seen, so it stays a member, and\nrefetches everything from them, its own changes too, writing nothing until\nthey are back. --rejoin is refused while a change made here has reached no\nmember, which the wipe would lose. It rewrites the file, so none of the old\npages are left in it, and removes the pre-migration snapshots beside it,\nnaming each. A backup made with `db backup` is not touched. Without --yes,\nprompts for the database path as confirmation; aborts on mismatch. Non-TTY\nstdin without --yes is rejected.\n\nPurge --chain purges every copy in this copy's sync chain instead,\nand keeps the chain: it is `datum sync chain purge --data` by another name.\nThis copy purges now, after a backup of its entries beside the database,\nand each other member as it next syncs, after a backup of its own. Without --yes it says when each\nmember last synced, then asks for the database's name on a TTY and\nchanges nothing off one. `datum help sync chain purge` says the rest.\n\nbackup — `datum backup` by another name, which `datum help backup` describes:\n  <PATH>      One file of the entries and their history; --current\n              the live entries alone.\n  --auto      A Tower of Hanoi rotation in DIR on a systemd timer, every\n              30m or every --every; --no-auto stops it, and --dry-run\n              says what it would set up.\n  --to DIR    The rotation's folder.\n  --slots N   Keep at most N rotating slots.\n  --span DUR  With --dry-run: the slots held after DUR.\n  --overwrite\n              Replace the file at <PATH> if there is one, else refused.\n  --list      Every index in DIR, newest first.\n  status      Every backup timer installed, and how its last run went.\n\nRestore makes the active database's live entries exactly a backup file's\n(or JSONL on stdin, for `-`), and brings back the history a backup holds\n(`datum help backup`) into a copy in no sync chain: entries the backup lacks are deleted as ordinary deletions, so they\nsync and `undo` can bring them back. On a TTY it asks before deleting, unless\n--yes. --merge only adds the backup's entries and deletes nothing; an entry\nchanged since the backup keeps its live version and counts as skipped, and\none whose slug or state's instant a different live entry holds is merged\ninto it as a sync merges two: the later-created wins a key both have (of\ntwo states at one instant the live one is kept), what they give differently\nis a conflict in `datum conflicts`, on every synced copy, and `undo`\nunmerges. Another copy's `db ops export --vouch` after the backup's entries\nbrings each entry --merge writes new with its history, its ops signed again\nas this copy's, where this install's device key vouched for them; any other\nentry comes in as one create.\n--hard makes the database exactly the backup: every entry, deletion and\nhistory row is dropped, not tombstoned, and the backup's entries written\nas they are, its history too in a copy in no sync chain, so nothing\nbefore the restore can be undone. Its sync ops go\ntoo, so a copy in a sync chain says which it means. --leave leaves the\nchain as purge --leave does, telling it first (`sync chain leave --force`\nbefore it tells no one); a fresh invite rejoins it. --chain restores EVERY\ncopy in the chain to the backup: it orders a chain purge, as `sync chain\npurge --data` does (an admin act in a locked chain: --admin-key, or the\npasskey's approval of the order `--dry-run --json` names as `approve`,\nwhose link and code --approve-link and --approval-code take), then\nwrites the backup here as new changes, which each other copy takes as it\nnext syncs. An entry any copy made before the restore is dropped when it\nsyncs, an offline copy's too; one made after it is kept. --dry-run names\neach member and when it follows. On a TTY it asks for the database's name,\nas purge does; --yes skips that.\n--dry-run makes the writes and rolls them back, so it counts what would be\ninserted, updated, merged and deleted.\n--if-unchanged takes the fingerprint `--dry-run --json` printed and replaces\nonly if the live entries are still the ones it counted, else exits 12 with\nnothing changed.\n\nMigrate applies any pending schema migrations to the active database, bare\nor as `run`, advancing it to the binary's version; `status` lists applied\nand pending steps, and `edit` is reserved for per-entry data migrations (not\nyet implemented). `datum db purge` drops and recreates the schema instead.\n\nV2import ingests a legacy datum CouchDB backup JSON (`{ docs: [...] }`), or\nthat JSON on stdin for `-`, into the active database. --from FILE names\nthe backup's file, as FILE alone does. Idempotent —\nre-importing the same backup is a no-op. It lists each doc it skips, with\nwhy and its `_id`, and ignores CouchDB design docs (`_design/…`), which\nare views. --dry-run makes the writes and rolls them back, so it says what\nthe real run would.\n\nConfig prints the database's own settings, or the one named, and with a\nvalue sets it. Each is an entry (`setting:auto_setup`), so it syncs to every\ncopy of the database, and `undo` and `history` take it as any entry.\n  auto_setup   true until set; false, a write naming a field with no\n               entries and no spec of its own refuses unless `--setup`\n               (`datum help setup`, NEW FIELDS)\n  icon         database until set; the icon datum.day's database menu\n               draws beside the name, one of its own (a name it lacks is\n               drawn as database)\n\nAttachment keeps the image on stdin, its bytes or a `data:` URL of them,\nonce, as the entry named by their SHA-256, and prints `attachment:<hash>`,\nthe target a datum.day text widget draws it by, so it syncs and no viewer\nasks the host it came from; with a hash, prints that image as a `data:` URL.\nAn attachment is a png, jpeg, gif, webp or svg of at most 1 MB.\n\nRename moves the database `--db` names to where `--db NEW` finds it, with\nthe files beside it (its spool and snapshots), and the registry and the\nsync daemon with it: every entry, and its sync chain and endpoint key, so\nthe other copies see the same member. A database at NEW that holds\nanything is refused: `datum --db NEW db purge` empties it first. It waits\nfor the sync daemon to step aside, and refuses while another process has\nthe database open.\n\nops — its sync ops, the history whole, every author and every edit:\n  export      Every op the database holds, one signed JSON line each, after\n              signing a baseline for each entry no op covers yet, as a sync\n              does: a paused copy, or a reader, refuses rather than leave\n              such an entry out. --vouch first prints this install's\n              device key vouching that they are its own, which `db\n              restore --merge` on another of its copies reads.\n  import      Applies an export, FILE or stdin, to a copy in no sync chain,\n              as a sync would: the two then hold the same ops and the same\n              entries, and an op held already is skipped. The chain's own\n              records are held but not applied, so the copy is in no chain;\n              should it join that chain, they apply then. A copy in a chain\n              refuses it, as its chain admitted none of their endpoints:\n              `datum export --jsonl` and `datum import` carry the entries\n              instead, as new changes. --dry-run writes nothing.\n";

/// The KEYS table after it is drawn from [`ENV_VARS`]' `key`s
/// (`render_command`), so it lists what README's table and `datum help env` do.
const CONFIG_BODY: &str = "USAGE:\n  datum config show\n\nShow prints each key's value and where it came from. A key's value is the\nfirst of these that is set: its environment variable,\nthe key in datumrc.toml, the default. Its last line is the file's path\n(DATUM_CONFIG names another file).\n\nTo change a key, write it in that file, a line each:\n\n  week_start = \"sunday\"\n\n";

const INSTALL_BODY: &str = "USAGE:\n  datum install [--shell zsh|bash|fish] [--daemon] [--no-completions] [--yes | --no]\n  datum uninstall\n\nSets this datum up for your user: tab completion for your shell\n(`datum completions install`), and the sync daemon when a database syncs\n(`datum sync --auto`), restarted onto this binary, or with --daemon. Then\nit offers each of the rest in turn, yes by default: backups of every\ndatabase every 30m (`datum backup --auto --all`) and daily upgrades\n(`datum upgrade --auto`), each unasked with no terminal no. --yes or\n--no answers both. --shell names a shell other than $SHELL's, and\n--no-completions leaves tab completion alone. It ends with the line that lets\na shell run your aliases as bare words, for you to add if you want it. Running it again is harmless,\nand after a new binary is put in place it points the daemon at it.\n`datum check` then says when any of it goes missing.\n\n`datum uninstall` undoes it — the daemon, tab completion, the alias loop\nin ~/.zshrc and ~/.bashrc — and removes the binary. It keeps your record:\nthe last lines say where your databases and config are.\n";
const UPGRADE_BODY: &str = "USAGE:\n  datum upgrade [--to <VERSION>]\n  datum upgrade --force-upgrade\n  datum upgrade --leave-behind [--to <VERSION>]\n  datum upgrade status [--to <VERSION>]\n  datum upgrade --auto | --no-auto\n\nDownloads the newest prebuilt datum for this machine, checks that the\nrelease's SHA256SUMS is signed by the release key built into this datum\nand the binary against it (refusing either failing), puts it in place\nof this one in one rename, and restarts the sync daemon if one is installed.\n`status` (or --check) only says whether there is a newer one, and whether\ndaily upgrades are on.\n\n--to 3.<minor>.<height> installs that version instead, older or newer, verified\nthe same way and refused unless it says it is that version. A release is\nkept for each build that raises the sync floor, the schema below which\na copy can no longer sync, and for the build before it, the last that\nsyncs with a copy below it; the minor version counts the floors.\n--to 3.<minor> alone installs that minor's newest build, the last that\nsyncs with it: the latest while it is the current minor, the last\nbuild before the next floor once one has come. An older datum does\nnot open a database a newer one has migrated.\n\nA sync chain's pin (`datum sync pin`) holds every member: an upgrade\ngoes as far as it. Past another member's pin a copy is refused, naming\nthe pin and who set it; --force-upgrade lifts the pin and asks every\nmember to upgrade, as `datum sync chain upgrade` does, and --leave-behind\nupgrades this copy alone, each member held at the pin told so as it\nnext syncs. Under its own pin a copy is held, and `datum sync unpin`\nlets it go; the daily timer's run is held under either, saying so.\n\n--auto upgrades daily: a systemd user timer runs `datum upgrade` once a\nday, a missed day once the machine is on, and --no-auto removes it.\n`datum install` offers it. A datum cargo built is refused, saying why:\n`datum upgrade` moves it onto the release first. With no systemd\n(macOS) it installs nothing and says so.\n\nIt upgrades only the datum `datum install` set up, or one cargo built\nfrom a checkout, which it moves onto the release's builds, saying so:\n`scripts/install.sh` in the checkout puts a checkout build back.\n\ndatum makes no network call of its own unless you sync, upgrade, or turn\non update checks: `update_check = true` in datumrc.toml, and `datum\ncheck` says when a newer release is out.\n";
const COMPLETIONS_BODY: &str = "USAGE:\n  datum completions <zsh|bash|fish>\n  datum completions install [--shell zsh|bash|fish]\n  datum completions uninstall [--shell zsh|bash|fish]\n\nTab completion for commands, subcommands, flags, fields, states, keys and\nrecent entries. `datum install` installs it with the rest of datum.\n\n  install     Write the script where the shell loads it by itself, and say\n              where (default shell: $SHELL). No rc file is edited:\n                fish  ~/.config/fish/completions/datum.fish\n                bash  $XDG_DATA_HOME/bash-completion/completions/datum\n                      (loaded by the bash-completion package)\n                zsh   _datum in the first writable directory on $fpath,\n                      else ~/.local/share/zsh/site-functions, with the one\n                      line to add to ~/.zshrc before compinit\n              Running it again overwrites. When a new shell already\n              completes datum it says so in one line; else start a new\n              shell after.\n    --shell SHELL  zsh, bash or fish (default: from $SHELL)\n  uninstall   Remove that file.\n    --shell SHELL  zsh, bash or fish (default: from $SHELL)\n  zsh|bash|fish\n              Print the script, to source (`source <(datum completions zsh)`)\n              or for a packager to place.\n\nThe script only asks datum for its answers, so it never goes stale:\nupgrading datum changes them without reinstalling. An installed script\nasks the datum that installed it, whatever `datum` names in the shell; a\nprinted one, or one whose datum is gone, asks the datum the shell would\nrun, an alias of that name included. Another name for datum, in zsh:\n`compdef _datum dm`.\n\nTAB still offers only files? Delete zsh's completion cache and start a new\nshell.\n";

const SYNC_BODY: &str = "USAGE:\n  datum sync [-v | --verbose]\n  datum sync status [--show-revoked] [--json]\n  datum sync grid [--json]\n  datum sync pause\n  datum sync resume\n  datum sync relay [<URL> | --unset]\n  datum sync login [--label <L>] [--user <U>]\n  datum sync logout\n  datum sync pin <VERSION> [--admin-key <FILE>]\n  datum sync unpin [--admin-key <FILE>]\n  datum sync diff <WHO> [--json]\n  datum sync check [--fix] [--json]\n  datum sync refold [--dry-run] [--json]\n  datum sync restore [<CODE>]\n  datum sync chain invite [--reader | --writer] [--for <PERSON>] [--fields <F,…> | --kit <KIT>] [--window <DUR>] [--specs] [--qr] [--expires <DUR>] [--label <L>] [--user <U>] [--admin-key <FILE>]\n  datum sync chain invite <DEVICE> [--reader | --writer] [--as <NAME>] [--expires <DUR>] [--admin-key <FILE>]\n  datum sync chain invite --like <DB> [--devices <D>,…] [--expires <DUR>] [--admin-key <FILE>]\n  datum sync chain join [<TICKET>] [--label <L>] [--user <U>]\n  datum sync chain agent --level <full|light|write> [--write] [--any-entry] [--window <DUR>] [--fields <F,…>] [--label <L>] [--expires <DUR>] [--admin-key <FILE>] [--json]\n  datum sync chain leave [--force]\n  datum sync chain list [--show-revoked] [--json]\n  datum sync chain rename [<WHO>] (<LABEL> | --unset) [--admin-key <FILE>]\n  datum sync chain rename [<LABEL> | --unset] --user <U>\n  datum sync chain expel <WHO> [--unjoin] [--wipe] [--disconnect-vault | --keep-vault] [--yes] [--json] [--admin-key <FILE>]\n  datum sync chain purge (--data | --all) [--yes] [--admin-key <FILE>]\n  datum sync chain role <WHO> <member|reader|writer> [--fields <F,…> | --kit <KIT>] [--window <DUR>] [--specs] [--admin-key <FILE>]\n  datum sync chain ack [<WHO|unlock> | --all]\n  datum sync chain rekey\n  datum sync chain reenter\n  datum sync chain upgrade\n  datum sync admin list [--json]\n  datum sync admin add <KEYFILE|PASSKEY-JSON> [--label <L>] [--allow-unproven] [--admin-key <FILE>]\n  datum sync admin remove <KEY|LABEL> [--allow-unlock] [--admin-key <FILE>]\n  datum sync vault [status] [--json]\n  datum sync vault connect dropbox [--app-key <KEY>]\n  datum sync vault connect onedrive [--client-id <ID>]\n  datum sync vault connect s3 --endpoint <URL> --bucket <B> [--prefix <P>] [--region <R>] [--access-key-id <ID>]\n  datum sync vault disconnect [<STORE> | @<PERSON>] [--everywhere]\n  datum sync --auto | --no-auto\n  datum sync daemon status\n\nCopies of a database sync peer to peer, as members of a sync chain: a\nsigned membership log every copy checks, so ops from anyone else are\nrefused: kept, and applied once the chain admits their device. Until then\na notice names the device, in `sync status` and `datum sync check`.\n`datum sync chain invite` starts a chain and invites a device;\n`chain join <TICKET>` joins it. A chain with no admin is open: any\nmember may add, expel or rename devices. `admin add` locks it.\n\n  (bare)      Sync with every member once. It names the members first,\n              then prints a line for each as its session ends: what it\n              sent and got, any conflicts, and whether the two copies'\n              verify hashes agree. A member it could not reach reads\n              «offline», with when it was last seen, and one this copy\n              has no address for yet says so. Then one line of status.\n              -v, --verbose adds how each member was reached (direct or\n              relayed, and the address), how long its dial took, and an offline\n              member's error, and says each step on stderr as it comes.\n              In no chain, it says how to start or join one.\n              While the sync daemon serves this copy,\n              `datum sync` asks it to start a sync right away and prints\n              its sessions instead of opening its own. It exits non-zero\n              when this copy is paused, when any member's session failed,\n              or when no member synced, every one offline or busy. Beside\n              one that synced, an offline member is no failure, nor a busy\n              one, which syncs with this copy once done.\n  status      Per member, how this copy stands with it: synced (the last\n              session verified and nothing is waiting), pending (ops to\n              send), error (the last session failed; why), never (no\n              session yet); what is waiting, and since when. A member\n              this copy has no address for yet says so: it is reached\n              once a member that knows it passes its address on. An open\n              chain says so, and an unlocked one until acknowledged; so\n              does a copy in a chain with no daemon installed. An expelled\n              or unjoined member is hidden and counted: --show-revoked\n              shows it. One that left is not listed here. Signed in, it\n              says when the account's chain list on the relay lapses (7\n              days after a device last signed it) and what renews it: a\n              sync daemon holding the passkey's PRF output in\n              DATUM_ACCOUNT signs it again daily, as `login` does.\n  grid        Every device against every sync chain this install's\n              databases are in: a row a device, by the device key its\n              copies sign with (an older copy, by its endpoint alone), a\n              column a chain, named by the database here that is in it,\n              this one first. Each cell is member, reader, writer, expelled,\n              wiping, said wiped (it said it deleted its copy: no\n              member sees its disk), unjoined, or — (not in that chain, or\n              left it). It reads the chains as this install holds them;\n              --json for a program.\n  pause       Stop syncing this copy: it neither sends nor receives,\n              and says so in `status`. Only this copy is paused.\n  resume      Sync again.\n  relay       The iroh relay this copy connects through: n0's until a\n              URL is set, --unset going back to it. This copy's alone,\n              never synced, and read as its endpoint next binds (a\n              running sync daemon once restarted). Its devices\n              reach it by whichever relay each names in its address.\n  login       Sign this install in to a passkey's account: it prints a\n              datum.day link and a code, and opens the link where it can.\n              Open it here or on a phone, check the page shows the same\n              code, and sign in with the passkey there: the page sends the\n              account to this CLI over the sync relays, sealed to this\n              install's device key. This install joins the account's\n              chains, and keeps in `account` in the data directory,\n              readable by this user alone, what reads them: nothing\n              that signs for the account, so each admin act asks the\n              passkey. `status` names it. Open only a link you printed.\n  logout      Forget the account `login` kept: this install no longer\n              reads the account's chains. A login before 3.2.2899-beta\n              kept the passkey's PRF output, which signs for the account:\n              its old bytes can outlive the file (freed blocks, snapshots,\n              backups), and a `DATUM_ACCOUNT` set to it still signs. If\n              such a device is lost, in each chain of the account add a\n              new passkey as admin, then `admin remove account`.\n  pin         Hold every member of the chain at a version, 3.<minor> (any\n              build of it, its newest the one upgrades go to) or\n              3.<minor>.<height>, recorded in the chain: no member\n              upgrades past it, by `datum upgrade`, its daily timer or a\n              chain's ask, so the chain's sync floor cannot rise above it.\n              A member already past it stays where it is: a pin moves no\n              copy back. `status` shows it. Past another member's pin,\n              `datum upgrade --force-upgrade` lifts it for every member,\n              and `datum upgrade --leave-behind` goes past it alone.\n  unpin       Take the chain's pin away: members upgrade as before.\n  diff        What this copy and one member (a label or an id prefix) hold\n              differently: each entry, the columns that differ with both\n              values, and the ops each side holds for it. It asks the\n              member, which must be up, and changes nothing on either.\n  check       This copy's rows read against its ops, and what waits on\n              sync: an entry with ops and no row, a row that is not what\n              its ops fold to, ops that fold to no row, a row no op covers\n              yet, the chain's notices not yet acknowledged, a member's\n              newer schema, and changes no other device holds after a day.\n              It exits non-zero on an error. --fix deletes each entry\n              with ops and no row as `datum delete` does, so every copy\n              ends with it deleted. Plain `datum check` reads none of it.\n  refold      Write again from its ops every row that is not what its ops\n              fold to, and say what changed; `datum sync check` lists them\n              first. No op is signed, and a correct row is left as it is.\n              A row a write left without its op holds what the refold\n              drops, and nothing offers it back: --dry-run names each row\n              it would write, every column old → new, and writes nothing.\n  restore     Make this database a fresh copy of the agent whose code it\n              is (else DATUM_AGENT_CODE), as an agent that keeps nothing\n              does each time it starts: this install takes the code's\n              device key, a member admits the copy by the agent's standing\n              admission, retiring its copy before, and it syncs at the\n              agent's level. A copy restored already just syncs. An expired\n              or revoked code restores nothing, saying why. Run `datum\n              sync` after writing: what is not synced is lost with the\n              sandbox.\n\nchain — its devices:\n  invite      Bare, a one-time invite (default --expires 7d): any member it\n              reaches admits the redeemer, so this copy need not be up.\n              Serves until redeemed, printing `datum sync chain join\n              <LINK>`, a datum.day join link a browser opens to join too\n              (and a QR code of it with --qr); `?db=<name>` before its `#`\n              opens it on datum.day as the database of that name. The link\n              names this copy, its database and whom it admits (a member,\n              a reader, its fields), for anyone holding it to read. A copy\n              in no chain starts an open one first, itself its first\n              member.\n              --reader admits a reader: it receives every op, and writes\n              nothing — its copy refuses a write, it invites no one, and\n              it relays nothing. --fields coffee,tea (or --kit <KIT>, that\n              kit's fields) admits a filtered reader: every member sends it\n              only those fields' entries, each with its spec, and the\n              chain's records. `status` and `list` say «filtered: n of m\n              fields», so an empty field there reads as not shared.\n              --window 1d sends it, of its fields (every field without\n              --fields), the entries of the last day, judged again at each\n              sync so the oldest leave it, and for each field the entry\n              that set its state when the day began. --specs sends it every\n              field's spec and every alias too, whatever its fields and\n              window: an agent's light copy is `--window 1d --specs`.\n              --writer admits a writer, for an agent or a sensor: it\n              writes entries as a member does, and as a reader serves only\n              its own ops, relaying nothing and inviting no one. Its\n              --fields filter it as a reader's, and --fields '' sends it\n              none: only the chain's records, and it keeps what it writes.\n              Not yet a privacy boundary for a line of several commands:\n              `moment tea , remark diary …` keeps the whole line in each\n              entry it makes, so a tea reader sees the diary's words\n              (da-6956u).\n              --for @bob admits a reader that is another person's device,\n              and asks one Allow for a grant of their own to each sync\n              vault connected here (on S3, a key of theirs that only\n              reads). Their next devices take the same one.\n              --label names this copy, and\n              --user the person using it (see join). A first invite, which\n              starts the chain, asks for either not given on a terminal.\n              With <DEVICE> or --like it works differently: it serves\n              nothing and prints no link. It returns at once, and the\n              invite waits in a chain the two already share.\n              <DEVICE> is a device key from `grid` (or 4+ characters of it,\n              or its label) in another chain this install writes in. An\n              invite is written here, a member's (with --reader a\n              reader's, with --writer a writer's), and its join link,\n              sealed to that device alone, rides in a record of that other\n              chain, which every member relays: it waits for a device that\n              is offline (default --expires 7d). The device joins as it\n              syncs that chain (its sync daemon, or a bare `datum sync`),\n              under --as or this database's name; where a database of that\n              name there holds data or another chain, under <name>-2.\n              Expired, invite again. --like <DB> invites another database's\n              devices, never its data: each device live in <DB>'s chain (or\n              those --devices names) gets such an invite, with the role it\n              has there (default --expires 7d). A database in no chain\n              starts one whose admins are <DB>'s, signed by one of them; one\n              in a chain invites only the devices it lacks, saying so of\n              each it holds, signed by its own admin. The invites ride\n              <DB>'s chain, so this install's copy of <DB> must be a member\n              there. A filtered reader (its fields are <DB>'s) and a member\n              bound to no device key (an older datum's copy) are named and\n              left out.\n  join        Redeem an invite, its join link or the bare ticket (from stdin\n              if not given): this copy joins the chain, and a first sync\n              runs once a member answers. The join is kept, and tried\n              once for a few seconds: with no member online it returns\n              saying so, and the sync daemon or a bare `datum sync`\n              redeem it once one is; `status` says it waits for its\n              first sync, or why a member refused it (a used or expired\n              invite: ask for a new link). It joins as --label, or\n              unlabelled (see rename), and describes its person as --user: a\n              username kept for this install (its data directory) and\n              offered in every later chain; with none kept, the user it runs\n              as. On a terminal it asks for either not given, Enter keeping\n              what it offers; piped, it asks nothing. An expelled copy\n              rejoins its chain by a fresh invite, as a new device would:\n              what each holds, both will. An unjoined one's unjoin goes too:\n              what it made comes back. A copy in another chain is refused,\n              unless it holds only its own data: then it leaves its chain to\n              join.\n  agent       A code for an agent (--label, default agent): a new device\n              key and a standing admission for it, an admin act, which\n              admits each fresh copy of it until it is expelled or\n              --expires: 30d by default, or 60d, 90d, 6mo, 1y, never, or\n              any duration. --level full reads everything (--write: a\n              writer); light reads the last --window (1d) and every spec\n              and alias, an invite's `--window 1d --specs` (--write: a\n              writer of it); write is a writer sent only the chain's\n              records, of --fields alone where given. At full and light,\n              --fields reads those fields alone, and --write writes them\n              alone. An agent that writes changes and deletes only the\n              entries it created, in every chain; --any-entry lets it\n              change and delete any entry of its fields, yours too (for\n              a migration), until it or the device that made it leaves.\n              It prints the code,\n              for `datum sync restore <CODE>` on the agent; anyone with\n              it is the agent until it expires or you remove it. `grid`\n              marks the agent's row, and expelling it revokes the code.\n              An agent is never an admin: every copy refuses an\n              `add_admin` it writes or naming its key, and, in a chain\n              with no admin, any act an admin would sign; `role` makes\n              none a member. A copy in no chain starts an open one\n              first, itself its first member, and says so.\n  leave       Leave this copy's chain, keeping every entry, its own and\n              those it received. It signs its departure, a reader too, and\n              syncs it: every member learns of it through those it reached,\n              and lists it as left. Reaching none, it refuses and stays,\n              writing nothing, until a sync delivers it; --force leaves\n              telling no one. Then it forgets the chain and its peers and\n              takes a new endpoint key: an invite from it starts a new\n              chain, and a join enters another.\n  list        The chain's admins and endpoints: each endpoint's label,\n              role, and the client it runs in, cli or web (one per CLI\n              data directory or browser profile, so one machine may be\n              two). A former member — expelled, unjoined, or one that left\n              — is hidden and counted: --show-revoked lists it. --json for\n              a program, with every one.\n  rename      Relabel this copy, or with <WHO> (a label or an id prefix)\n              another member. --unset takes the label away: an unlabelled\n              member is shown by the least that tells it apart, the same\n              on every copy: its host; <user>@ before it once the chain\n              holds two users; its database's name after it where another\n              member shares its host; a short id where still alike. A new\n              member can make a label grow. --user changes this\n              install's username and describes this copy by it; empty\n              forgets it. Every other chained database here takes it at\n              its next sync.\n  expel       Another device stops syncing this database: its ops from\n              then on are refused while it is out. It keeps its own copy,\n              and what it wrote stays on every copy. A fresh invite admits\n              it again, and what it made while out with it; `list` says\n              when. (`leave` is the same from the device itself.)\n              <WHO> may be a prefix of the device key the member is bound\n              to, as `grid` shows it. It reads nothing new in the sync\n              vault, but can still delete the vault's files until the vault\n              is disconnected, which it asks about: do, unless the device is\n              wiped or in your hands. Another person's own grant (invite\n              --for) ends with the last of their devices, and yours go\n              on. Each flag goes further:\n    --unjoin  Also withdraw everything it ever wrote, on every copy, as\n              if it never joined: the entries it made go, its edits and\n              deletes of others' are undone. Says what it would take\n              (created, edited, deleted, and when; --json for a program).\n              A fresh invite brings it back, its ops with it.\n    --wipe    Also ask it to delete its own copy of this database (not\n              yours: `leave`). Every member that writes carries the order\n              to it as it syncs, and it carries it out when it next\n              reaches one, or one reaches it: it deletes all it holds of\n              this database, as `db purge` does, and is in no chain. A\n              device that never comes back online cannot be made to\n              delete anything: until it obeys, this is an expel, and it\n              keeps what it holds. What it synced stays on every other\n              copy; what it wrote since it last synced goes with its\n              copy. `grid` says wiping, then said wiped, and `list` when it\n              said it deleted its copy: no member can see its disk.\n              Both flags together do both: what it wrote goes from every\n              other copy, and its own is ordered deleted, with the same\n              limit. With either flag and no --yes it asks for the\n              database's name on a TTY and changes nothing off one.\n    --disconnect-vault\n              Also end every device's access to the sync vault, unasked:\n              run `sync vault connect` once more after.\n    --keep-vault\n              Leave the vault connected, unasked.\n  purge       Every copy drops every entry, op and history, each after\n              a backup of its entries beside its database: this one now,\n              each other member as it next syncs with a member holding\n              the order, offline for a year or not, and says where its\n              backup is (`db restore <it> --merge` brings it back) until\n              `chain ack`. A later purge leaves an earlier backup. --data keeps\n              the chain and its members, and what is written afterwards\n              syncs as ever; --all dissolves it too, so every copy is in\n              no chain. An expelled member is never told. Without --yes it\n              says when each member last synced with this copy, then\n              asks for the database's name on a TTY and changes nothing\n              off one. `datum db purge --chain` is --data by another\n              name; its --leave and --rejoin purge this copy only.\n  role        Make a member a reader or a writer, or either a member, from\n              now on. A reader's or writer's --fields/--kit set its\n              filter: widened, it is sent the added fields' history;\n              narrowed, its own software deletes what is left out.\n              --window and --specs set them as invite's do. Without any it\n              is sent all.\n  ack         Acknowledge a new endpoint or admin, a device whose ops were\n              refused, or (`unlock`) the chain's unlocking: each is\n              announced once on stderr, and stays in `datum sync check` and\n              `status` until acknowledged — a refused device until\n              admitted, too. Bare, it takes the one notice pending, or\n              lists them to name one; --all acknowledges every notice\n              pending, each on its own line.\n  rekey       A new endpoint key for this copy, when two copies of one file\n              are found sharing one. Where the two signed different changes\n              at one place, every copy refuses the old key from there on:\n              run it on each copy, and each signs again what it made since.\n              It must join the chain again.\n  reenter     Bring back a copy a newer datum migrated past its chain,\n              run by the chain's datum: it keeps the file whole beside it,\n              refetches the chain under the same key, and replays what the\n              copy made that no member held. A change this datum cannot\n              hold is named, and stays in that backup alone. Opening such\n              a file names it.\n  upgrade     Ask every member to upgrade to the newest release now, floor\n              or no floor, as far as the pin. This copy upgrades first,\n              and the ask syncs as membership does: each member fetches and\n              verifies the release itself, as `datum upgrade` does, as it\n              next syncs. A member built from a checkout, or not set up by\n              `datum install`, says the chain has moved on and upgrades only\n              by hand. Across a sync floor a member does this unasked:\n              one whose member needs a schema it does not run upgrades as\n              far as the pin. `status` shows who has followed.\n\nadmin — the keys that lock the chain:\n  list        The chain's admins.\n  add         Add an admin: a key file (one that does not exist is written\n              there) or a datum.day passkey. The first locks the chain.\n              {\"account\": \"ed25519:<hex>\"} alone is an account's key: it\n              must be the account signed in here, if DATUM_ACCOUNT names one.\n              One no account here proves asks before it locks an open chain,\n              on a terminal; off one, --allow-unproven locks it.\n  remove      Remove an admin. The last one only with --allow-unlock,\n              which opens the chain again; every copy announces it.\n              Names the devices it drops first: those a passkey's\n              removed key admitted, and those they invited.\n\ndaemon — syncing in the background:\n  --auto      `datum sync --auto` (`sync daemon install` its older name):\n              a systemd user service (Linux) or launchd agent (macOS)\n              that keeps every chained database syncing, in one process,\n              and honours `pause`. The first `chain invite` or `chain\n              join` of a copy in no chain installs it and says so;\n              DATUM_SYNC_NO_DAEMON=1 skips that. A join installs it\n              as it is kept: the daemon redeems it once a member is\n              online, and finishes a first sync cut short. `datum\n              install` and `datum upgrade` restart it onto a new binary.\n  --no-auto   Stop the daemon and remove it (`sync daemon uninstall`).\n  status      `datum sync daemon status`: whether it is installed and\n              running, the chained databases it syncs, and whether it\n              stops when you log out (a user service does, unless\n              `loginctl enable-linger`).\n\nvault — the chain's ops, encrypted, for copies not online together:\n              Once one is connected, the sync daemon exchanges with it at\n              once, then each minute, and within half a second of a write\n              here; bare `datum sync` once, after its sessions; and\n              datum.day's Sync as well. `sync status` says when it last\n              pulled and pushed. One device runs `sync vault connect`, once: the\n              chain carries its Dropbox or OneDrive grant, and the vault's names\n              key, sealed to each other device and agent, so nothing is pasted.\n              An S3 key is not shared: each device connects its own. A full\n              member's grant to another Dropbox account, bucket or\n              directory adds a vault, its own key: every exchange pushes to\n              and pulls from each vault this copy keeps a grant to, one\n              failing never stopping the others.\n              A full member's first `vault connect` makes the key; any other copy\n              waits for one. datum.day keeps a grant its page made the same\n              way, refusing a names key that is not the chain's.\n  status      Bare `vault` too: the store this copy connected, and\n              when; --json for a program. It never prints the\n              grant's secret.\n  dropbox     `connect dropbox`: a grant to Dropbox's app folder, for every\n              device of the chain. It prints a link to Dropbox's Allow screen\n              and opens it where it can; sign in to the Dropbox that keeps the\n              vault, click Allow, and paste the code it shows. The app is named\n              by its key: --app-key, else DATUM_DROPBOX_APP_KEY. Where the\n              chain shares a grant that works, that one goes on. A chain with\n              readers asks a second Allow, read-only, for all of them.\n  onedrive    `connect onedrive`: a grant to OneDrive's app folder for every\n              device of the chain, by a device code: it prints a page and a\n              code, and waits while you open the page and sign in there to the\n              OneDrive that keeps the vault. The app is named by its client id:\n              --client-id, else DATUM_ONEDRIVE_CLIENT_ID. The grant renews\n              itself as it is used, and ends once the vault goes unused for 90\n              days. Disconnect forgets it here; removing the app from the\n              Microsoft account's apps (account.live.com/consent/Manage) ends it\n              at Microsoft, every device's grant with it.\n  s3          `connect s3`: an S3-compatible bucket (Amazon S3, Cloudflare\n              R2) as this copy's store: --endpoint, https only (R2's is\n              https://<ACCOUNT_ID>.r2.cloudflarestorage.com), --bucket, and\n              --prefix to keep it under one path of the bucket. --region is\n              auto (R2's) unless the endpoint names an AWS region. The\n              access key id is --access-key-id or AWS_ACCESS_KEY_ID; the\n              secret is AWS_SECRET_ACCESS_KEY, else read from stdin (asked\n              for on a terminal), never an argument. It lists the bucket\n              first and keeps nothing the bucket refuses, in this database\n              on this device alone. Make a key that reaches this bucket\n              alone (an R2 API token for it, an IAM policy on the prefix):\n              every copy given its grant holds the same key.\n  disconnect  Forget the grant here, the other devices going on with it; one no\n              other device holds is ended at Dropbox. With several vaults, name\n              one: a bucket, `dropbox`, `onedrive`, a directory. @bob ends\n              the grant of a person you shared with, alone. The vault's\n              files stay in the app folder. An S3 key is forgotten here and goes\n              on working at the provider: delete it there. --everywhere ends\n              the access of every device and agent, as after a device was\n              lost: expel it first, then disconnect, then run `sync vault\n              connect` once and keep that device on until the others have\n              synced with it. For OneDrive and S3 it says what you do at the\n              provider.\n\nIn a locked chain, expel, purge, role, rename of another\nmember, invite, pin and the admin acts take an admin: without --admin-key they\nprint a datum.day link to approve with the passkey, and read the approval\ncode it shows from stdin.\n\nWherever --expires is read it takes a duration (12h, 7d) or\nmonths and years (6mo, 1.5y: 30 and 365 days), up to 100y.\n\nPer key the op with the later hybrid logical clock wins. Two copies that\nset one key without seeing each other's op leave it contested, and so\ndoes a delete against an edit made without seeing it (the delete stands):\nevery copy holding both shows it in `datum conflicts` and `datum check`,\nuntil an edit that saw both sides settles it.\n";

const CONFLICTS_BODY: &str = "USAGE:\n  datum conflicts [list] [--json]\n  datum conflicts resolve <REF> [--use-a | --use-b | --prefer-a | --prefer-b | --merge] [KEY=a|b|VALUE…]\n\nA conflict is a value two copies of the database set without seeing each\nother's: one key of one entry given two values, or an entry deleted on one\ncopy and edited on another. The entry shows one of them (the later clock's;\na delete stands), and every copy that holds both lists the same sides,\nlettered in clock order: A the earlier, B the later, C a third. The letters\nare the same on every copy.\n\n  list        Every entry with conflicts, each contested key's sides: the\n              letter, the device that set it, when, and the value.\n              --json: each entry's conflicts as they are stored.\n  resolve     One edit that saw every side, so it settles them on every\n              copy it reaches. A pick names a key: KEY=a or KEY=b takes\n              that side's value, KEY=VALUE a new one, typed as any data\n              value (so the text «a» is KEY='\"a\"'); `deleted=a|b|true|false`\n              for an entry deleted on one side. The keys not picked keep\n              what the entry shows, so a bare resolve settles and changes\n              no data; or, when one is named, follow a strategy over A\n              and B, as `update --strategy` combines old and new:\n                --use-a      A's value; a key only B has is unset\n                --use-b      B's value; a key only A has is unset\n                --prefer-a   A's value; a key only one has is kept\n                --prefer-b   B's value; a key only one has is kept\n                --merge      both, as one array without duplicates\n              A strategy is over two sides: a key with more takes a pick.\n              `deleted` follows it as any key does: a delete that is A is\n              kept by --use-a or --prefer-a and undone by --use-b or\n              --prefer-b. --merge refuses it, a delete and an edit being\n              no array: pick `deleted=a` or `deleted=b`.\n\nAn ordinary edit of a contested key settles it too. Integrity findings —\ndouble opens, orphan ends, overlaps, repeated states — are reported by\n`datum check` and resolved by fixing the data.\n";

const FLAG_BODY: &str = "USAGE:\n  datum flag <FIELD> [COMMENT...] [-y / -q / -d / -t / -z]\n\n`datum flag a,b` flags each at one instant, all or none, one `undo`.\n\nAttaches a 'come back to this' marker to <FIELD>. Stored as a Verb::Point\nentry with the comment as its `state` and `extra_metadata = { flag: true }`.\nThe bare form `datum flag <FIELD>` records a marker at now with no comment.\n\n`datum now` and the dayview leave flags out; `datum tail` lists them as it\nlists any row, and `datum check` surfaces them as pending review markers\nuntil one is marked done with `datum update <hid> done=true`, which keeps it\nin the record, or deleted with `datum del <hid>`; editing its comment does\nnot clear it.\n`datum meta` marks its notes the same way, with `meta: true`.\n";

const META_BODY: &str = "USAGE:\n  datum meta <FIELD> <TEXT>...\n  datum meta show <FIELD>\n\nAttach a protocol-change note on <FIELD>. Stored as a Verb::Point entry\nwith the note as its `state` and `extra_metadata = { meta: true }`.\n\nShow lists every note attached to <FIELD> in create_time order.\n\nLike `flag`, a meta note is left out of `now` and the dayview, and `tail`\nlists it as it lists any row. A note is a line of its own: one in a line\nof several is refused.\n";

const KIT_BODY: &str = "USAGE:\n  datum kit install <PATH|-> [--force] [--yes] [--dry-run] [--set NAME=VALUE]...\n  datum kit export <NAME> [PATH]\n  datum kit list (ls) [--width N]\n  datum kit uninstall <NAME>\n  datum kit show <NAME>\n\nA kit is a TOML bundle of field specs, aliases, SQL views, indices,\nlevel-1/2/3 commands, layouts and datum.day widgets: a [[widget]] is a\ncommand that reads, whose `--json` rows it draws, and a row_action that\nlogs, like `moment {field}`, which a tap on a row runs.\n\nA level-3 command is a [[command]] with a `script = \"\"\"…\"\"\"`: datum\ncommand lines run in order, each `{arg}` filled from its `args`, stopping\nat the first line refused. Only the datum CLI runs one yet: datum.day\nrefuses it, saying so.\n\nInstall writes the kit's rows tagged with the kit id, keeping a field's\nown spec unless --force (the bare one a field's first log wrote is the\nkit's to replace). It reads the TOML from stdin when PATH is `-`;\n--dry-run prints what the kit brings and writes nothing; --yes approves\nits indices without asking.\n\nA kit may take parameters, each declared in its [kit.params] table with a\ndefault and a description (`prefix = { default = \"\", description = \"…\" }`),\nand named in its text outside [kit] as `%kit:prefix%`. Install fills each in with its\n--set value, else the one the last install used, else its default, and\nrefuses one with none; the values are kept with the kit.\n\nUninstall drops every row with the kit's id and gives a logged field its\nbare spec back.\n\nExport round-trips the installed rows and the kit's [kit] table back to\nTOML, to stdout when PATH is omitted.\n\nList (`ls`) shows every installed kit, its version, what it installed and its\nparameters' values, fit to `--width N` (0 for unlimited; default the\nterminal's width, piped unlimited). A kit's command fits its table the same way.\n\nShow prints a single kit's version, description, parameters and installed\ncontents, and names each index that would not build on this device.\n";

const SQL_BODY: &str = "USAGE:\n  datum sql <QUERY | -> [--format FMT] [--watch] [--width N] [--iso-times]\n\nARGS:\n  <QUERY>          One SELECT (or WITH … SELECT) statement, quoted; `-`\n                   reads it from stdin.\n\nOPTIONS:\n  -f, --format <FMT>   pretty | tsv | csv | json | auto (default auto).\n  -w, --watch          Re-run the query whenever the database changes.\n  --width <N>          Fit the pretty table to N columns, 0 for unlimited.\n  --iso-times          Leave the pretty table's dates in full ISO 8601.\n\nRuns the query as a view's SQL is run, and only reads, on every database: it\nmust be a single SELECT, it runs under PRAGMA query_only = 1, and SQLite\nrefuses it at prepare if it would write; natively it runs on a connection\nopened read-only, which SQLite keeps from writing too. A change still queued\nin the spool is seen once the next writing command lands it. A write here\nwould skip datum's op log: it would not be signed and would not sync, so the\ncopies would disagree. Change data with datum's own commands. A query that\nruns past a view's time budget is interrupted. local_day(at, offset),\nlocal_today() and dur_seconds(dur) are there as in a view, and `SELECT name\nFROM sqlite_master WHERE type = 'table'` lists the tables.\n\nExample:\n  datum sql \"SELECT field, count(*) AS n FROM entries GROUP BY field\"\n";

const VIEW_BODY: &str = "USAGE:\n  datum view <NAME> [--format FMT] [--watch] [--width N] [--iso-times]\n  datum view --list\n\nARGS:\n  <NAME>           Installed view name (see `datum view --list`).\n\nOPTIONS:\n  -f, --format <FMT>   pretty | tsv | csv | json | auto (default auto).\n  -w, --watch          Re-run the query whenever the database\n                       changes; clear-screen between redraws.\n  --list               Print installed view names and exit.\n  --width <N>          Fit the pretty table to N columns, 0 for unlimited\n                       (default: the terminal's width; piped, unlimited):\n                       numbers, dates, times and ids stay whole, the text\n                       columns are cut with `…`.\n  --iso-times          Leave the pretty table's dates in full ISO 8601, as\n                       tsv and csv print them (a date this year is `Nov 6`).\n\nViews execute under PRAGMA query_only = 1, so a malicious or buggy\nview cannot mutate the DB.\n";

const REPARSE_BODY: &str = "USAGE:\n  datum reparse <REF[,REF]...>... [--fix]\n\nARGS:\n  <REF>...      One or more entries to replay. At least one is required;\n                reparse never walks the entry log implicitly.\n                A field's name is its newest entry, a whole hid\n                still its entry.\n\nOPTIONS:\n  --fix         UPDATE rows where the parser produced a different shape\n                from the persisted columns; bumps `parser_version` and\n                recomputes `content_hash`. Default is dry-run (report only).\n                If one of several is refused, none is fixed.\n\nReplay is hermetic to the alias state at write time — the entry's\nstored `alias_chain` is rehydrated as the resolver, never the live\naliases (da-bkak).\n\nThe line is the one that created the entry, so an entry changed since\n(`update`, `edit`, `retime`, another copy's edit) is not replayed: the\nreplay would undo the change. reparse names the change and leaves the\nentry as it is.\n";

// ---------------------------------------------------------------------------
// Global flags shown in `datum --help` under `GLOBAL OPTIONS:`.
// ---------------------------------------------------------------------------

/// `--color`, in GLOBAL OPTIONS and on `datum help color`.
const COLOR_FLAG: FlagSpec = FlagSpec {
    short: None,
    long: "color",
    takes_value: true,
    value_hint: Some("WHEN"),
    value_optional: false,
    summary: "auto|always|never; see `datum help color`",
    long_description: None,
    left_override: Some("--color <WHEN>"),
};

pub const GLOBAL_FLAGS: &[FlagSpec] = &[
    FlagSpec {
        short: None,
        long: "db",
        takes_value: true,
        value_hint: Some("NAME_OR_PATH"),
        value_optional: false,
        summary: "Override the active DB",
        long_description: None,
        left_override: Some("--db <NAME_OR_PATH>"),
    },
    COLOR_FLAG,
    FlagSpec {
        short: None,
        long: "show",
        takes_value: true,
        value_hint: Some("MODE"),
        value_optional: false,
        summary: "default|none|minimal|standard|format|all|json",
        long_description: None,
        left_override: Some("--show <MODE>"),
    },
    FlagSpec {
        short: None,
        long: "json",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "Shorthand for --show json",
        long_description: None,
        left_override: Some("--json"),
    },
    FlagSpec {
        short: Some('A'),
        long: "show-all",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "Shorthand for --show all",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: Some('o'),
        long: "format-string",
        takes_value: true,
        value_hint: Some("FMT"),
        value_optional: false,
        summary: "%field%-templated output string",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: Some('h'),
        long: "help",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "Show this help",
        long_description: None,
        left_override: None,
    },
    FlagSpec {
        short: Some('V'),
        long: "version",
        takes_value: false,
        value_hint: None,
        value_optional: false,
        summary: "Show version",
        long_description: None,
        left_override: None,
    },
];

/// Column at which global-flag summaries align in `datum --help`.
pub const GLOBAL_FLAGS_COL: usize = 29;

/// Top-level USAGE line (single line under `USAGE:`).
pub const TOP_LEVEL_USAGE: &str = "datum [--db NAME_OR_PATH] <command> [args]";

/// Printed under `EXAMPLES:` after USAGE in `datum --help`: logging a moment
/// and reading it back, in the per-command intros' own form (da-birce).
pub const TOP_LEVEL_EXAMPLES: &str = "  datum moment coffee                 a coffee, now
  datum change mood happy             mood is happy from now on
  datum tail                          the last ten entries
  datum now                           each field's state now
";

/// Footer printed after `GLOBAL OPTIONS:`.
pub const TOP_LEVEL_FOOTER: &str = "Run `datum <command> --help` for per-command flag detail.\n\
     Environment variables datum reads: `datum help env`.\n\
     With no subcommand, `datum` drops into an interactive REPL \
     (inherits `--db`);\n\
     off a terminal, it runs its stdin as `datum script -`.";

// ---------------------------------------------------------------------------
// COMMANDS table — listed in display order for each category.
// ---------------------------------------------------------------------------

/// `note`'s flag table: [`LOG_FLAGS`] without `-C`.
///
/// da-py5w made `-C` implicit on `note` — every bare word after the field
/// joins the comment already — so listing the flag would offer a reader a
/// switch that turns nothing on.
const NOTE_FLAGS: &[FlagSpec] = &drop_short(LOG_FLAGS, 'C');

/// Copy `src` minus the flag whose short form is `short`.
const fn drop_short(src: &[FlagSpec], short: char) -> [FlagSpec; LOG_FLAGS.len() - 1] {
    let mut out = [src[0]; LOG_FLAGS.len() - 1];
    let (mut i, mut j) = (0, 0);
    while i < src.len() {
        match src[i].short {
            Some(c) if c == short => {}
            _ => {
                out[j] = src[i];
                j += 1;
            }
        }
        i += 1;
    }
    out
}

// ---------------------------------------------------------------------------
// The shared logging wall, and what each verb keeps on its own page (da-ce7n3).
//
// `add`, `note`, `moment`, `start`, `stop` and `switch` all take LOG_FLAGS,
// so their `--help` pages were 38-40 lines of which about thirty were
// byte-identical — and the lines that told them apart were buried in the
// middle of that. The wall is written out once, on `datum help logging`;
// each verb's page keeps what is PARTICULAR to it and points there.
// ---------------------------------------------------------------------------

/// The binders the pointer names on every verb but `note`.
const BINDERS: &str = "-I/-R/-S/-C";

/// Nothing particular: the verb is told apart by its USAGE lines.
const LOG_SHARED_FLAGS: SharedFlags = SharedFlags {
    topic: "logging",
    own: &[],
    binders: BINDERS,
};

/// `note` names no binders: its USAGE already says where its words go.
const NOTE_SHARED_FLAGS: SharedFlags = SharedFlags {
    binders: "",
    ..LOG_SHARED_FLAGS
};

/// `--if-changed` (da-hxmtg): the switch family's one flag of its own.
const IF_CHANGED: FlagSpec = FlagSpec {
    short: None,
    long: "if-changed",
    takes_value: false,
    value_hint: None,
    value_optional: false,
    summary: "change/on/off: write nothing if already in this state",
    long_description: Some(
        "Compare with the state the field holds at the entry's time (`-t`, or \
         now). If it is the same JSON value, nothing is written: the entry \
         that set it prints as ISLAST and the exit is 0.",
    ),
    left_override: None,
};

/// `-l` (da-n86g3, lowercase since da-ovnf9): the state being left, a
/// required value as v2's `-L` was.
const LAST_STATE: FlagSpec = FlagSpec {
    short: Some('l'),
    long: "last-state",
    takes_value: true,
    value_hint: Some("V"),
    value_optional: false,
    summary: "The state being left; `datum check` flags a mismatch",
    long_description: Some(
        "Stored as the entry's `user_asserted_last_state` and shown by \
         `tail -A`. On `off` it also turns off what the field has on, and \
         fails when there is nothing on.",
    ),
    left_override: None,
};

/// `-L` (da-ovnf9): `-l` as a claim, which refuses unless it holds.
const ENSURE_LAST_STATE: FlagSpec = FlagSpec {
    short: Some('L'),
    long: "ensure-last-state",
    takes_value: true,
    value_hint: Some("V"),
    value_optional: false,
    summary: "As -l, but write nothing unless the field is in V",
    long_description: Some(
        "Refuses, exit non-zero, naming the state found, unless the field \
         holds V just before the entry (at `-t`, or now). The check and the \
         write are one transaction, so of two writers claiming the same \
         state on one database only one lands; never queued while the \
         database is locked. Synced copies are not one database: two \
         claims made on two copies can both land and meet at the next sync. \
         v2's `-L` recorded; this one refuses — record with `-l`.",
    ),
    left_override: None,
};

/// `start`, `stop` and `switch` keep `--if-changed`, `-l` and `-L` on their own pages.
const SWITCH_SHARED_FLAGS: SharedFlags = SharedFlags {
    topic: "logging",
    own: &[IF_CHANGED, LAST_STATE, ENSURE_LAST_STATE],
    binders: BINDERS,
};

/// `add` is the one verb that REQUIRES an id, so the two flags that give it
/// one stay on its page, worded for `add` rather than for the shared table.
const ADD_SHARED_FLAGS: SharedFlags = SharedFlags {
    topic: "logging",
    own: &[
        FlagSpec {
            short: Some('K'),
            long: "slug-key",
            takes_value: true,
            value_hint: Some("S"),
            value_optional: false,
            summary: "...or derive the id from this key (K / K= / K=val)",
            long_description: None,
            left_override: None,
        },
        FlagSpec {
            short: None,
            long: "id",
            takes_value: true,
            value_hint: Some("TEMPLATE"),
            value_optional: false,
            summary: "...or a part of it, in order with -K (e.g. %uid%)",
            long_description: None,
            left_override: None,
        },
    ],
    binders: BINDERS,
};

/// `datum help logging`'s opening, a newcomer's «Logging an entry» (da-efruz).
const LOGGING_INTRO: &str = "\
An entry is one line: a command, a field, then the field's state or data.
The command says what kind of thing happened:

  moment   a point in time           datum moment coffee
  on       something that lasts      datum on work
  off      ... and its end           datum off work
  change   a new state               datum change mood happy
  record   an untimed entry, keyed   datum record book -K title Dune
  allday   a value for a whole day   datum allday steps 8000
  remark   untimed words on a field  datum remark coffee too strong

A field's kind is moment, on/off, change, record or allday: `setup --kind`
takes those.

An entry is at now unless -t, -d, -q or -y say otherwise; a record or a
remark has no time unless one of them gives it one. Words after the
field need a key (`size=large`) unless the field's spec gives them
one; a remark takes them as its text. After a bare `--` every word is
taken as typed, no flag and no key: `datum moment jot -C -- see
https://example.com/?a=b -t now` stores that sentence as the comment.
A word is KEY=VALUE only where what comes before its first `=` is a
key (letters, digits, `_` and `-`, joined by `.`) and no space follows
the `=`: `a = b`, a sentence or a URL holding `=` is a value. A key
with a space or another symbol is a `-k` slot: `-k 'my key' 3`.

The options below are read by all six. Each command's own page lists only
what is particular to it.
";

/// `datum help <NAME>` pages that are not commands.
pub const TOPICS: &[TopicSpec] = &[
    TopicSpec {
        name: "logging",
        summary: "the options every logging command takes",
        intro: LOGGING_INTRO,
        flags: LOG_FLAGS,
        summary_col: 24,
        forms: &[],
        env: &[],
        outro: "\n`remark` is the exception: it has no -C/--comment-remainder, because it\n\
                always behaves as if -C had been given — every un-keyed word after\n\
                the field joins data.comment.\n\
                \n\
                A key's operators: `blocked_by+=x` adds x to the key's list and\n\
                `blocked_by-=x` takes it out (refused when it is not there; a line's\n\
                removals apply before its additions), as does a slot named\n\
                `blocked_by+` or `blocked_by-` (`-k blocked_by+`). Beside the key on\n\
                the line they change that value: `key=a key+=b` stores `[a, b]`.\n\
                Otherwise they change the field's record (`get <field>::`) as it\n\
                stands where the entry lands, and the entry records the value it\n\
                read as its `asserted_base`. `datum check keys` names a key whose\n\
                record the merged history now gives otherwise, an add winning over a\n\
                removal that never saw it, and `--fix` writes the history's value.\n\
                On `update` and `merge` they change the entry's own value of the key.\n\
                \n\
                A value may copy from that record where the entry lands:\n\
                `was=%::title%` stores the record's title, `%::a.b%` is a path into\n\
                a key, and `%::%` the key's own, so `blocked_by=%::% blocked_by+=x`\n\
                adds to the record's list. A key the record lacks refuses, naming\n\
                it, unless written `%?::key%`, and `\\%` is a literal `%`.\n\
                \n\
                Every form -t, -d and a duration take: `datum help time`.\n",
    },
    TopicSpec {
        name: "names",
        summary: "how a field name is read: itself, or the one field it starts",
        intro: "A field name names that field. A name that is no field but starts exactly\n\
                one names that one, as datum v1 read them: `envi` beside `environment`.\n\
                A name starting several is refused, naming them. An alias is expanded\n\
                first, so the field an alias writes resolves too.\n\
                \n\
                A read takes the field a name starts always: `datum tail envi`, and\n\
                `stats`, `states`, `grep`, `count`, `ids` and `get envi state=home`.\n\
                \n\
                They take a comma list too, each name read so: `datum tail envi,coffee`,\n\
                and `now`, `dayview` and `nowview`. A name from before commas were\n\
                refused, `a,b`, is read whole unless `a` and `b` are both fields.\n\
                \n\
                A write takes it only where it could not create the name anyway: a\n\
                template whose `auto_setup` is false covers the name, or the name\n\
                begins with its literal head (`issue__` of `issue__%hid:8%`), or the\n\
                database's `auto_setup` is false, and the line does not say `--setup`\n\
                (`datum help setup`, NEW FIELDS). So `datum change issue__k7f done`\n\
                changes the one `issue__k7f…`, as does a kit alias building the name\n\
                with `-F`. Elsewhere a write to a new\n\
                name makes it: `datum moment envi` beside `environment` creates `envi`,\n\
                and `datum moment iss` beside `issue__k7f2a9b1` creates `iss`.\n\
                \n\
                In an entry's place a name is a field before it is a hid: `datum get\n\
                envi` lists the field's entries, and `datum get envi::state` its state\n\
                (`datum help get`). No field may be named as an entry's hid, and no\n\
                new entry draws a hid that names a field. A name that starts another\n\
                entry's hid, the five characters datum prints or more, names both: a\n\
                write is refused naming the entries, and `get` lists both.\n",
        flags: &[],
        summary_col: 24,
        forms: &[],
        env: &[],
        outro: "Nothing turns this off: a name that is a field is always read as\n\
                itself, and a script that must read a name only as typed checks first\n\
                that it is a field (`datum fields`).\n",
    },
    TopicSpec {
        name: "time",
        summary: "every form a time, a date or a duration takes",
        intro: "These say when an entry happened. Every command that takes a time reads\n\
                them the same way, and its own page lists which of them it takes.\n",
        flags: TIME_FLAGS,
        summary_col: 24,
        forms: TIME_FORMS,
        env: &[],
        outro: "\nNot taken: slash dates (9/28 is month-first or day-first depending on\n\
                who types it), and words beyond the ones above (\"3 days ago at 10\").\n",
    },
    TopicSpec {
        name: "debug",
        summary: "test situations, made in the current database",
        intro: "`datum debug` is off the command list: it writes made-up data, for\n\
                trying out the CLI and datum.day, into a database of its own\n\
                (`datum --db <scratch> debug …`, ?db=<scratch> on datum.day). It\n\
                refuses one holding an entry it did not make — specs, layouts and\n\
                DEBUG's sample=true entries aside — or in a sync chain.\n\
                \n\
                datum debug conflicts [N]  N entries (3 by default) whose state this\n\
                \x20                          copy and a debug device each edited without\n\
                \x20                          seeing the other's edit, and one more deleted\n\
                \x20                          here while the device edited it: N + 1 sync\n\
                \x20                          conflicts, for `datum conflicts`. The device's\n\
                \x20                          ops go in as a sync's do; a copy holding them\n\
                \x20                          never syncs, nor starts or joins a chain.\n\
                datum debug ops <REF>      every op held of an entry: its HLC, endpoint\n\
                \x20                          and seq, kind, the ops it had seen (deps) and\n\
                \x20                          what it changed. Two ops conflict when neither\n\
                \x20                          saw the other.\n",
        flags: &[],
        summary_col: 24,
        forms: &[],
        env: &[],
        outro: "",
    },
    TopicSpec {
        name: "color",
        summary: "when the output is colored",
        intro: "The first of these that says anything decides. In front of the command:\n",
        flags: &[FlagSpec {
            summary: "always or never outranks the environment; auto leaves it to it",
            ..COLOR_FLAG
        }],
        summary_col: 24,
        forms: &[],
        env: &[],
        outro: "\nThen the environment, as other tools read it:\n\
                \n\
                \x20 NO_COLOR=1          any non-empty value: no color\n\
                \x20 CLICOLOR_FORCE=1    color even through a pipe (not 0 or empty)\n\
                \x20 FORCE_COLOR=1       the same (not 0, false or empty)\n\
                \n\
                Then whether stdout is a terminal: color on one, none in a pipe or file.\n",
    },
    TopicSpec {
        name: "env",
        summary: "the environment variables datum reads",
        intro: "What each variable does when it is set.\n",
        flags: &[],
        summary_col: 24,
        forms: &[],
        env: ENV_VARS,
        outro: "",
    },
];

/// The examples on `datum help time` (da-6yqu9).
/// `every_time_page_example_parses` runs each through the real parser.
const TIME_FORMS: &[FormGroup] = &[
    FormGroup {
        heading: "TIME OF DAY (today)",
        durations: false,
        forms: &[
            FormSpec {
                example: "-t 15:13",
                meaning: "15:13",
            },
            FormSpec {
                example: "-t 1513",
                meaning: "15:13: three or four digits are H:MM",
            },
            FormSpec {
                example: "-t 9",
                meaning: "09:00: one or two digits are an hour",
            },
            FormSpec {
                example: "-t 15:13:45",
                meaning: "with seconds",
            },
            FormSpec {
                example: "-t 153045",
                meaning: "15:30:45: five or six digits add seconds",
            },
            FormSpec {
                example: "-t 9:15am",
                meaning: "09:15",
            },
            FormSpec {
                example: "-t 9:15a",
                meaning: "09:15",
            },
            FormSpec {
                example: "-t '9:15 am'",
                meaning: "09:15",
            },
            FormSpec {
                example: "-t 5pm",
                meaning: "17:00",
            },
            FormSpec {
                example: "-t now",
                meaning: "this moment",
            },
        ],
    },
    FormGroup {
        heading: "RELATIVE (from now: minutes, unless a unit is given)",
        durations: false,
        forms: &[
            FormSpec {
                example: "-t -8",
                meaning: "8 minutes ago",
            },
            FormSpec {
                example: "-t +5",
                meaning: "5 minutes ahead",
            },
            FormSpec {
                example: "-t -1.5h",
                meaning: "an hour and a half ago",
            },
            FormSpec {
                example: "-t -90s",
                meaning: "units: s, m, h, d",
            },
            FormSpec {
                example: "-t 10:00 -t +5",
                meaning: "10:05: a relative -t stacks, as -q does",
            },
            FormSpec {
                example: "-qqq",
                meaning: "15 minutes ago: each q is 5",
            },
        ],
    },
    FormGroup {
        heading: "DATES (alone, a date-only entry, as -D makes; with a -t time, that time on that day)",
        durations: false,
        forms: &[
            FormSpec {
                example: "-d -1",
                meaning: "yesterday: -d counts days, -t minutes",
            },
            FormSpec {
                example: "-d +1",
                meaning: "tomorrow",
            },
            FormSpec {
                example: "-d yesterday",
                meaning: "also today, tomorrow",
            },
            FormSpec {
                example: "-yy",
                meaning: "the day before yesterday: each y is a day",
            },
            FormSpec {
                example: "-d sunday",
                meaning: "the most recent Sunday, today included",
            },
            FormSpec {
                example: "-d sun",
                meaning: "the same",
            },
            FormSpec {
                example: "-d 2026-09-28",
                meaning: "",
            },
            FormSpec {
                example: "-d sep28",
                meaning: "on a log the nearest September 28, within six months; in a query (--since) the last",
            },
            FormSpec {
                example: "-d 'sep 28'",
                meaning: "the same; the month in English or a table's language (okt 3)",
            },
            FormSpec {
                example: "-d sep28-2025",
                meaning: "September 28, 2025",
            },
            FormSpec {
                example: "-d sep28@2025",
                meaning: "the same",
            },
            FormSpec {
                example: "-d sep28,2025",
                meaning: "the same",
            },
            FormSpec {
                example: "-t sunday",
                meaning: "any of these but a number, which -t reads as a time",
            },
        ],
    },
    FormGroup {
        heading: "A DATE AND A TIME (-t)",
        durations: false,
        forms: &[
            FormSpec {
                example: "-t '2026-09-28 10:00'",
                meaning: "any date -t takes, a space, any time of day",
            },
            FormSpec {
                example: "-t 'yesterday 10am'",
                meaning: "",
            },
            FormSpec {
                example: "-t 'sep28 22:30'",
                meaning: "",
            },
            FormSpec {
                example: "-t 2026-09-28T10",
                meaning: "a T joins them as well",
            },
            FormSpec {
                example: "-t 2026-09-28T10:00Z",
                meaning: "ISO 8601 in UTC, with or without seconds",
            },
            FormSpec {
                example: "-t 2026-09-28T10:00+02:00",
                meaning: "ISO 8601 with an offset",
            },
            FormSpec {
                example: "-t 2026-09-28T10:00+0200",
                meaning: "the same",
            },
            FormSpec {
                example: "-t 2026-10-25T02:30+01:00",
                meaning: "a time the clocks went back over: the offset says which, else a log or retime asks",
            },
            FormSpec {
                example: "-d yesterday -t 10:00",
                meaning: "10:00 yesterday: -d and -y move -t's day",
            },
            FormSpec {
                example: "-y -t 9",
                meaning: "09:00 yesterday",
            },
            FormSpec {
                example: "-y -t 18:30 -t -6",
                meaning: "18:24 yesterday: beside a day, -q or a relative -t needs a clock",
            },
        ],
    },
    FormGroup {
        heading: "MARKS (a suffix on -t or -d)",
        durations: false,
        forms: &[
            FormSpec {
                example: "-t 10:00+-5m",
                meaning: "give or take 5 minutes",
            },
            FormSpec {
                example: "-t 10:00±5m",
                meaning: "the same",
            },
            FormSpec {
                example: "-t 3+",
                meaning: "the next 03:00, not today's if it has passed",
            },
            FormSpec {
                example: "-t 18-",
                meaning: "the last 18:00",
            },
            FormSpec {
                example: "-d sunday+",
                meaning: "the coming Sunday",
            },
        ],
    },
    FormGroup {
        heading: "ZONE (what -t and -d are read in; with no -z, a past time takes the zone\n  the entries either side of it agree on, and says so)",
        durations: false,
        forms: &[
            FormSpec {
                example: "-z America/Chicago -t 9",
                meaning: "09:00 in Chicago",
            },
            FormSpec {
                example: "-z UTC",
                meaning: "",
            },
            FormSpec {
                example: "-z +4",
                meaning: "UTC+4: an offset, kept with no zone name",
            },
            FormSpec {
                example: "-z +5:30",
                meaning: "",
            },
            FormSpec {
                example: "-z UTC-7",
                meaning: "",
            },
        ],
    },
    FormGroup {
        heading: "DURATIONS (a trailing argument, or dur=: how long it LASTED, ending at -t)",
        durations: true,
        forms: &[
            FormSpec {
                example: "30",
                meaning: "30 minutes: a bare number is minutes",
            },
            FormSpec {
                example: "30m",
                meaning: "also min, minute(s)",
            },
            FormSpec {
                example: "90s",
                meaning: "also sec, second(s)",
            },
            FormSpec {
                example: "2h",
                meaning: "also hr, hour(s)",
            },
            FormSpec {
                example: "1d",
                meaning: "also day(s)",
            },
            FormSpec {
                example: "1.5h",
                meaning: "an hour and a half",
            },
            FormSpec {
                example: "1h30m",
                meaning: "the same",
            },
            FormSpec {
                example: "1:30",
                meaning: "the same: H:MM",
            },
            FormSpec {
                example: "1:15:30",
                meaning: "H:MM:SS",
            },
            FormSpec {
                example: "PT30M",
                meaning: "ISO 8601",
            },
            FormSpec {
                example: "+30",
                meaning: "30 minutes FORWARD: the period starts at -t, as start_time= does",
            },
        ],
    },
];

/// Look up a [`TopicSpec`] by name.
pub fn find_topic(query: &str) -> Option<&'static TopicSpec> {
    TOPICS.iter().find(|t| t.name == query)
}

// ---------------------------------------------------------------------------
// Environment variables (da-ce7n3).
//
// The README kept this table by hand, which is how `DATUM_ID_DELIMITER`
// went undocumented and `DATUM_EDITOR` was described as `EDITOR`. The
// README's table is generated from here by `cargo xtask readme`, `datum
// help env` prints it (da-bread), and
// `env_table_covers_what_the_config_layer_reads` (datum-cli) fails when
// the config layer reads a variable this table does not name.
// ---------------------------------------------------------------------------

pub const ENV_VARS: &[EnvVarSpec] = &[
    EnvVarSpec {
        name: "DATUM_DB",
        key: "db_path",
        summary: "Path or registry name of the active database (`--db` wins).",
    },
    EnvVarSpec {
        name: "DATUM_HOME",
        key: "",
        summary: "Override the data directory (default: `$XDG_DATA_HOME/datum`, or `~/.local/share/datum`).",
    },
    EnvVarSpec {
        name: "DATUM_CONFIG",
        key: "",
        summary: "Path to a specific `datumrc.toml`.",
    },
    EnvVarSpec {
        name: "DATUM_CONFIG_HOME",
        key: "",
        summary: "Override the directory `datumrc.toml` and `dbs.toml` live in.",
    },
    EnvVarSpec {
        name: "DATUM_CLIENT_ID",
        key: "client_id",
        summary: "Override the per-installation client id stamped on entries.",
    },
    EnvVarSpec {
        name: "DATUM_DEVICE_KEY",
        key: "",
        summary: "This install's device key (hex), in place of `device_key` in the data directory.",
    },
    EnvVarSpec {
        name: "DATUM_USERNAME",
        key: "",
        summary: "The username sync describes this install by, in place of `username` in the data directory.",
    },
    EnvVarSpec {
        name: "DATUM_DEVICE_NAME",
        key: "",
        summary: "The name sync calls this device by until a chain or a join names it.",
    },
    EnvVarSpec {
        name: "DATUM_DEFAULT_FIELD",
        key: "default_field",
        summary: "Field used when one is omitted from the argv.",
    },
    EnvVarSpec {
        name: "DATUM_SCRIPT",
        key: "",
        summary: "Name a scripted run: every change it makes says so in its origin (`datum history`).",
    },
    EnvVarSpec {
        name: "DATUM_EDITOR",
        key: "editor",
        summary: "Editor for `datum edit`. Read FIRST, before toml `editor`, `$VISUAL`, `$EDITOR`.",
    },
    EnvVarSpec {
        name: "DATUM_ID_DELIMITER",
        key: "id_delimiter",
        summary:
            "Delimiter that collapses empty `%key%` segments in a slug template (default `:`).",
    },
    EnvVarSpec {
        name: "DATUM_WEEK_START",
        key: "week_start",
        summary: "Weekday a week opens on (`monday`…`sunday`, or `1`-`7`; default Monday).",
    },
    EnvVarSpec {
        name: "NO_COLOR",
        key: "",
        summary: "Any non-empty value turns color off (`--color always` wins).",
    },
    EnvVarSpec {
        name: "CLICOLOR_FORCE",
        key: "",
        summary: "Color even when stdout is not a terminal; `0` or empty does not (`NO_COLOR` wins).",
    },
    EnvVarSpec {
        name: "FORCE_COLOR",
        key: "",
        summary: "The same as `CLICOLOR_FORCE` (Node's name); `0` or `false` does not force.",
    },
    EnvVarSpec {
        name: "DATUM_SHOW",
        key: "",
        summary: "`--show` for a command that has the rendering, kept out of `raw_input` (a typed `--show` wins).",
    },
    EnvVarSpec {
        name: "DATUM_NO_TIPS",
        key: "",
        summary: "Set to `1` to never print the one-time tab-completion tip.",
    },
    EnvVarSpec {
        name: "DATUM_SYNC_NO_DAEMON",
        key: "",
        summary:
            "Set to `1` so a first `sync chain invite`/`join` does not install the sync daemon.",
    },
    EnvVarSpec {
        name: "DATUM_DB_NOFOLLOW",
        key: "",
        summary: "Set to `1` to refuse a database whose own path is a symbolic link (by default one is followed; a linked directory above it still is). The files datum keeps beside a database (`.writing`, `.spool`, …) are never followed.",
    },
];

/// Worked alias examples, each one run against the binary before it was
/// written down (da-ce7n3). They render into the man page AND into the
/// README's generated alias reference, so there is no hand copy to drift.
const ALIAS_EXAMPLES: &[ExampleSpec] = &[
    ExampleSpec {
        command: "datum alias set vbp \"remark word srcLang=pt pos=verb\"\ndatum vbp correr \"to run\"",
        description: "An alias stands in for any PREFIX of an invocation — command, field, flags, data keys. The call above writes a `word` remark with `srcLang=pt`, `pos=verb` and `comment=[\"correr to run\"]`.",
    },
    ExampleSpec {
        command: "datum change body vertical , change body sit",
        description: "A whitespace-bounded `,` splits one invocation into two sides that write atomically at one `at`. Same field, same instant, so the two merge into ONE `body` row with `state = [vertical, sit]` rather than overwriting each other.",
    },
    ExampleSpec {
        command: "datum alias set oov \"change environment outside , change body vertical\"\ndatum oov",
        description: "The same trigger inside an alias body: `datum oov` writes both rows atomically.",
    },
    ExampleSpec {
        command: "datum alias set caf5 \"moment caffeine -t +5\"\ndatum caf5        # now + 5\ndatum caf5 -t +10 # now + 15\ndatum caf5 -q     # now + 5, then 5 back: now",
        description: "Call-site time flags compose with the alias-bound ones: `-q` and a relative `-t` add to whatever time the alias bound, and `-y` / `-d` move the day of a clock it bound.",
    },
    ExampleSpec {
        command: "datum alias set tail \"tail -n 3\"\ndatum tail       # your alias: the command, three rows\ndatum '\\tail'    # the command itself",
        description: "Your alias is read before a command of its name, and inside it the name is the command again. `\\tail` reads past every alias, as `\\ls` does in a shell.",
    },
];

// ----- Intros (da-efruz) -----
//
// What a newcomer reads first on a command's page, before its usage: what
// the command is for, an example or two, and the one thing people get
// wrong. `datum help time` is the model. Every example here is checked
// against the CLI it describes.

const OCCUR_INTRO: &str = "\
A moment is something that happened at one instant and took no time
worth measuring, such as a coffee, a headache or a sneeze.

  datum moment coffee                 a coffee, now
  datum moment coffee size=large -q   five minutes ago, with data

Words after the field need a key: `datum moment coffee 2` is refused,
`cups=2` is not. Something that lasts is `on` and `off`, or `change`.
";

const ALLDAY_INTRO: &str = "\
An all-day value belongs to a whole day, such as steps, a day's rating or
a daily total.

  datum allday steps 8000             steps today
  datum allday steps 9000 -y          steps yesterday

A day holds one value: logging it again updates it (`--conflict refuse`
to refuse instead). It takes a date, never a time: -d or -y.
";

const START_INTRO: &str = "\
On turns on something that lasts, such as work, sleep or a run. It stays
on until an `off` of the same field turns it off.

  datum on work                       work, from now on
  datum on work 25m                   work for the last 25 minutes

A length reaches BACK, not forward: `datum on work 25m` is a period of
work that began 25 minutes ago and ended now. With -t it ends at -t, so
`datum on work 25m -t 12:30` is work from 12:05 to 12:30.
";

const STOP_INTRO: &str = "\
Off turns off what an `on` of the same field turned on.

  datum off work                      work ends now
  datum off work -t 17:30             work ended at 17:30

A length on off is the BREAK, not the work: `datum off work 12m -t
14:12` is a break from 14:00 to 14:12.
";

const SWITCH_INTRO: &str = "\
Change puts a field in a state, and it stays there until the next change:
a mood, where you are, what you are reading. No off is needed, because
each change ends the state before it.

  datum change mood happy

`datum off mood` turns the field off. With states in its spec (`datum
track mood --kind change --add-state happy`), `datum happy` is enough.

A field can be in several states at once: `datum change issue +=parked`
adds parked to those it is in (`+=a,b` adds both), `-=parked` takes it
out, and `_0` names them in the state changed to.
";

const TAIL_INTRO: &str = "\
Tail shows the latest entries, newest at the bottom: the quickest way to
check what you just logged.

  datum tail                          the last ten entries
  datum tail coffee -n 30             the last thirty coffees
  datum tail -w                       keeps watching as entries arrive

The columns are for reading and change between versions. A script asks
for `--json`.
";

const UNDO_INTRO: &str = "\
Undo takes back the last command that changed anything, every entry it
wrote at once. `datum redo` puts it back. Undo again to go further back,
as in an editor.

  datum undo                          take back the last command
  datum redo                          put it back
  datum revert k7f2a                  step that one entry back a change
  datum revert coffee                 take back the last command on coffee

Looking something up does not count: after `datum tail`, undo still
takes back the last write.
";

const TRACK_INTRO: &str = "\
Track declares a field: what a bare `datum FIELD` does, its color and
its states. It is `datum setup F … --track`, and how a field gets words of
its own.

  datum track coffee --kind moment    `datum coffee` logs a coffee
  datum track mood --kind change --add-state good --add-state bad
                                      `datum good` changes mood to good

A field does not need it to be seen: `datum now` lists every logged field
that holds a state, and `datum now -A` every one. Tracking gives a
field its kind, not its place.
";

const SPEC_INTRO: &str = "\
Setup writes a field down: its kind, its states and their
colors, symbols, and the data keys every log of it carries. `datum
track F …` is `setup F … --track`.

  datum setup mood                     mood's spec, every part of it
  datum setup mood --add-tag mind      change a part; it prints what changed

`--add-state S` adds a state, `--remove-state S` takes one away, and
`--states a,b,c` sets the whole list.
";

const ALIAS_INTRO: &str = "\
An alias is a word of your own that expands into a command. It is kept
in the database, so it syncs to your other devices and is in your
backups.

  datum alias set cof5 \"moment coffee -t -5\"
  datum cof5 size=large               a large coffee five minutes ago

Quote the expansion: it is one argument. Whatever follows the alias
goes on after its expansion.
";

const SYNC_INTRO: &str = "\
Sync keeps the copies of a database on your devices alike: a laptop, a
phone, datum.day in a browser. It is peer to peer and end to end; a relay
only passes along what it cannot read.

  datum sync chain invite             on a device you have: an invite
  datum sync chain join <TICKET>      on the new one: join with it
  datum sync                          sync with every member now

No server holds your data, so two copies sync while both are running.
A computer that has joined keeps syncing in the background on its own
(`datum sync --auto`, which a join turns on).
";

const DB_INTRO: &str = "\
db looks after the database itself: how it is, backups, restores,
upgrades and starting over. Your entries live in one file on this device.

  datum db
  datum backup ~/datum.jsonl.gz
  datum db restore ~/datum.jsonl.gz --merge

A bare `restore` makes the database EXACTLY the backup, deleting what
the backup lacks (undo brings it back); `--merge` only adds.
";

const STATS_INTRO: &str = "\
Stats says how much: how often a field was logged, how long it ran, and
what share of its time each state took, over a slice of time.

  datum stats                         every field, ranked by time
  datum stats work --week             work this week
  datum stats mood:happy --month      how much of the month was happy
  datum stats work,study --week       a row each, then the two together

Fields run in parallel, so two can add up to more than the clock. The
pooled rows give each combination that ran together, the time all of it
ran whatever else did too, so `a & b` holds the time of `a & b & c`; then
the clock time at least one ran, «any of these», with the sum beside it.
They add the counts and take no share of a state: one field's `happy` is
not another's.

  1h30m   60.0%  1×  study
     1h   40.0%  1×  work

    30m       —      work & study
     2h       —  2×  any of these  (2h30m summed)

-t is where the slice STARTS, as --since is; -d names one whole day, as
does a bare date to --since or --until: `--since 2026-10-14 --until
2026-10-20` is those seven days, whole.

The last window flag wins, end by end: a period flag, --all-time and -d
set both ends, --since and -t the start, --until the end. So with the
alias worked=\"stats work --today\", `datum worked --week` is this week,
and `--month --until 2026-10-10` stops at the 10th where `--until
2026-10-10 --month` is the month to now.

A field of moments says how often, its first line:
  coffee  ·  2/day  ·  14 total since 2026-10-14
The rate is the count over the slice, from its start (with none, the
first entry) to its end or now, a day at least, per the shortest of day,
week, month or year that holds one (for time, an hour). A field that
takes time says how long:
  sleep  ·  168h over 14 entries  (52h30m tracked)  ·  7h30m/day
168h is the slice's time in every state; tracked leaves out off, null
and IGNORED, and the rate is the tracked time over the slice, so a day
with none logged counts as none. The next line is the same count or
tracked time over named periods as of the slice's end (7 d: the last
seven days). Then one row a state: its time, its share of the tracked
time (— for one left out), how many entries set it, and its name.
";

pub const COMMANDS: &[CommandSpec] = &[
    // ----- LOGGING -----
    CommandSpec {
        name: "moment",
        aliases: &["occur"],
        category: Category::Logging,
        summary: "a point in time (alias: occur)",
        intro: OCCUR_INTRO,
        long_description: Some(
            "An array of fields (`datum moment a,b`, no spaces) is one moment on \
             each: one instant, the same flags and keys, all written or none, \
             and one `undo` takes them all back.",
        ),
        usage: &["datum moment <FIELD> [VALUE | KEY=VALUE]..."],
        args: NO_ARGS,
        flags: LOG_FLAGS,
        shared_flags: Some(&LOG_SHARED_FLAGS),
        examples: NO_EXAMPLES,
        summary_col: 24,
        body_override: None,
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "allday",
        aliases: &[],
        category: Category::Logging,
        summary: "a value for a whole day",
        intro: ALLDAY_INTRO,
        long_description: Some(
            "The value is the day's alone: unlike a `change`, no later day holds \
             it. A field set up with `--kind allday` logs this way from its own \
             word: `datum steps 8000`.",
        ),
        usage: &["datum allday <FIELD> [VALUE | KEY=VALUE]... [-d DATE | -y]"],
        args: NO_ARGS,
        flags: LOG_FLAGS,
        shared_flags: Some(&LOG_SHARED_FLAGS),
        examples: NO_EXAMPLES,
        summary_col: 24,
        body_override: None,
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "on",
        aliases: &["start"],
        category: Category::Logging,
        summary: "turn a field on, until an off (alias: start)",
        intro: START_INTRO,
        long_description: Some(
            "A trailing length (`datum on work 25m`, or `dur=25m`) makes a \
             period: it ENDS at the entry's time — now, or wherever `-t`/`-d` put \
             it — and the span runs BACK from there. `datum on work 25m -t \
             12:30` is work from 12:05 to 12:30, and `+25m` runs forward \
             from it instead, 12:30 to 12:55.\n\n\
             An array of fields (`datum on a,b`, no spaces) is one on on \
             each: one instant, the same flags and keys, all written or none, \
             and one `undo` takes them all back.",
        ),
        usage: &[
            "datum on <FIELD> [VALUE | KEY=VALUE]... [LENGTH]",
            "  LENGTH (or dur=LENGTH) runs BACK from the entry's time",
        ],
        args: NO_ARGS,
        flags: LOG_FLAGS,
        shared_flags: Some(&SWITCH_SHARED_FLAGS),
        examples: NO_EXAMPLES,
        summary_col: 24,
        body_override: None,
        display_input_name: true,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "off",
        aliases: &["end", "stop"],
        category: Category::Logging,
        summary: "turn a field off (alias: end, stop)",
        intro: STOP_INTRO,
        long_description: Some(
            "A trailing length (`datum off work 12m`, or `dur=12m`) is how long the \
             break ran: `-t` is when it ENDED, and the span runs BACK from \
             there. `off work 12m -t 14:12` is a break from 14:00 to 14:12.\n\n\
             An array of fields (`datum off a,b`, no spaces) turns each off at one \
             instant, all or none: a field in it that is not on writes \
             nothing and is named, though alone it would write its entry. One \
             `undo` takes them all back.",
        ),
        usage: &[
            "datum off <FIELD> [VALUE | KEY=VALUE]... [DUR]",
            "  DUR (or dur=DUR) runs BACK from the entry's time:",
            "  `datum off work 12m -t 14:12` is a break from 14:00 to 14:12",
        ],
        args: NO_ARGS,
        flags: LOG_FLAGS,
        shared_flags: Some(&SWITCH_SHARED_FLAGS),
        examples: NO_EXAMPLES,
        summary_col: 24,
        body_override: None,
        // The legacy log_help echoed back the command the user typed, so
        // `datum end --help` showed `datum end — log an entry`. Preserve
        // that by switching to alias-name rendering when looked up via
        // the alias table.
        display_input_name: true,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "change",
        aliases: &["switch"],
        category: Category::Logging,
        summary: "put a field in a new state (alias: switch)",
        intro: SWITCH_INTRO,
        long_description: Some(
            "`datum change light off` (or `end`, `stop`) turns the field off, \
             as `datum off light` does, and `datum change light on` turns it \
             on, as `datum on light` does; a state named off is \
             `'\"off\"'` or `str://off`, one named on `'\"on\"'` or \
             `str://on`, and `-I` keeps either word as typed. So in a \
             list: `datum change light on,off` is `[true,false]`.\n\n\
             An array of fields (`datum change a,b x`, no spaces) is one change \
             on each, at one instant, all or none, one `undo`: `datum change a,b \
             x,y` puts both in the states x and y.\n\n\
             A field can be in several states at once: `datum change issue \
             queued,parked`. `datum change issue +=parked` adds parked to \
             the states it is in (`+=a,b` adds both), `-=parked` takes it \
             out (refused when it is not in it; none left is off), and `_0` \
             names them in the state changed to: `_0,parked` is \
             `+=parked`. A state beside `+=` or `-=` holds `_0`. The states \
             are those the field is in when the entry lands, a backdated \
             one's at its time, and the entry records them as its `-l`: the \
             states it assumed.\n\n\
             A `:` inside a state is reserved: the state is then a full slug \
             `field:id` naming another entry, whatever field it is logged on \
             — `datum change media book:great_gatsby` refers to the entry \
             `book:great_gatsby`. A state without one refers to an entry \
             only when the field's spec names a `--state-lookup-field` (see \
             `datum help setup`). Nothing is refused at write, since the \
             entry may arrive later by sync; `datum check refs` lists the \
             references that name no live entry.",
        ),
        usage: &["datum change <FIELD> [VALUE | KEY=VALUE]..."],
        args: NO_ARGS,
        flags: LOG_FLAGS,
        shared_flags: Some(&SWITCH_SHARED_FLAGS),
        examples: NO_EXAMPLES,
        summary_col: 24,
        body_override: None,
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "record",
        aliases: &["add", "card"],
        category: Category::Logging,
        summary: "an untimed entry, by a key (alias: add, card)",
        intro: "",
        long_description: Some(
            "An untimed entry identified by *what* it is. `record` requires an id: its first bare word (`datum record book goldmund` is `book:goldmund`), unless a key (-K name), --id <value> or the field's id template names one; see --id %templates% below. Sibling of `remark`, which ids itself on its create_time instead.",
        ),
        usage: &[
            "datum record <FIELD> <ID> [KEY=VALUE]...",
            "datum record <FIELD> -K <KEY> [KEY=VALUE]...",
            "datum record <FIELD> --id <VALUE>",
        ],
        args: NO_ARGS,
        flags: LOG_FLAGS,
        shared_flags: Some(&ADD_SHARED_FLAGS),
        examples: NO_EXAMPLES,
        summary_col: 24,
        body_override: None,
        display_input_name: true,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "remark",
        aliases: &["note"],
        category: Category::Logging,
        summary: "untimed words on a field, by its create time (alias: note)",
        intro: "",
        long_description: Some(
            "Untimed data identified by *when* — it ids itself on its create_time (slug field:<create_time>c), so many remarks per field coexist. \"Write this down, won't look it up.\" Sibling of `record`, which instead requires an explicit id for a keyed entry.\n\nA time (`-t`, `-d`, `-q`, `-y`, `-D` or `at=`) makes it a timed entry: it is stored and listed at that time, which its id carries in place of the create_time.\n\nBare words are the remark: every un-keyed word after the field joins `data.comment`, in order and single-spaced, so `datum remark coffee too strong today` needs no quotes and no `-C` (`remark` always behaves as if `-C` were given). `KEY=VALUE` anywhere in the line is still data, a leading `-` is still a flag, and an explicit `-R <bucket>` still names where the words go instead.\n\n`key+=x` and `key-=x` add to a key's list and take out of it, on this line as on every log line: `datum help logging`.",
        ),
        usage: &[
            "datum remark <FIELD> [WORD | KEY=VALUE]...",
            "    the WORDs join into data.comment — no quotes, no -C",
            "    a time (-t, -d, -q, -y) makes it a timed entry, at that time",
        ],
        args: NO_ARGS,
        flags: NOTE_FLAGS,
        shared_flags: Some(&NOTE_SHARED_FLAGS),
        examples: NO_EXAMPLES,
        summary_col: 24,
        body_override: None,
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    // ----- READ -----
    CommandSpec {
        name: "tail",
        aliases: &[],
        category: Category::Read,
        summary: "show recent entries",
        intro: TAIL_INTRO,
        long_description: Some(
            "Structured-state entries show their id only on the chip line \
             (`{id}`); use `datum get` for the full structure.\n\n\
             The table's columns are a display choice and do change — do not \
             position-parse them from a script. Pass --json for named fields.",
        ),
        usage: &["datum tail [FIELD]"],
        args: NO_ARGS,
        flags: TAIL_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 24,
        // Tail is structurally rendered (no body_override); see
        // render::render_command_structured.
        body_override: None,
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "head",
        aliases: &[],
        category: Category::Read,
        summary: "show oldest entries",
        intro: "",
        long_description: None,
        usage: &["datum head [FIELD,...]"],
        args: NO_ARGS,
        flags: HEAD_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 20,
        body_override: None,
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "get",
        aliases: &[],
        category: Category::Read,
        summary: "print entries by id or slug",
        intro: "",
        long_description: None,
        usage: &["datum get <ID_OR_SLUG[,ID_OR_SLUG]...> [--pretty]"],
        args: NO_ARGS,
        flags: NO_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(GET_BODY),
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "grep",
        aliases: &[],
        category: Category::Read,
        summary: "regex search over entry JSON content",
        intro: "",
        long_description: None,
        usage: &["datum grep <PATTERN>... [-f FIELD,...]"],
        args: NO_ARGS,
        flags: NO_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(GREP_BODY),
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "dayview",
        aliases: &[],
        category: Category::Render,
        summary: "render a multi-day timeline as SVG/PNG/HTML",
        intro: "",
        long_description: None,
        usage: &["datum dayview [FIELD,...] [OPTIONS]"],
        args: NO_ARGS,
        flags: NO_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 27,
        body_override: Some(DAYVIEW_BODY),
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "nowview",
        aliases: &[],
        category: Category::Render,
        summary: "draw each field's state now, and the time before it, as an SVG",
        intro: "",
        long_description: None,
        usage: &["datum nowview [FIELD,...] [OPTIONS]"],
        args: NO_ARGS,
        flags: NOWVIEW_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 27,
        body_override: Some(NOWVIEW_BODY),
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "now",
        aliases: &[],
        category: Category::Render,
        summary: "show the current state of tracked fields + terminal nowview band",
        intro: NOW_INTRO,
        long_description: None,
        usage: &["datum now [FIELD,...] [-A] [--bare] [--context DUR] [-w] [--width N]"],
        args: NO_ARGS,
        flags: NO_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(NOW_BODY),
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "history",
        aliases: &[],
        category: Category::Read,
        summary: "show the full modification trail for an entry",
        intro: "",
        long_description: None,
        usage: &["datum history <ID_OR_SLUG[,ID_OR_SLUG]...> [--version N | --diff A B]"],
        args: NO_ARGS,
        flags: NO_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(HISTORY_BODY),
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "why",
        aliases: &[],
        category: Category::Read,
        summary: "explain the intent behind an entry",
        intro: "",
        long_description: None,
        usage: &["datum why <ID_OR_SLUG[,ID_OR_SLUG]...> [--full]"],
        args: NO_ARGS,
        flags: NO_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(WHY_BODY),
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    // ----- MUTATE -----
    CommandSpec {
        name: "edit",
        aliases: &[],
        category: Category::Mutate,
        summary: "open an entry in the configured editor",
        intro: "",
        long_description: None,
        usage: &["datum edit [ID_OR_SLUG]"],
        args: NO_ARGS,
        flags: NO_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(EDIT_BODY),
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "update",
        aliases: &[],
        category: Category::Mutate,
        summary: "replace keys on an existing entry",
        intro: "",
        long_description: None,
        usage: &["datum update <ID_OR_SLUG[,ID_OR_SLUG]...> [VALUE | KEY=VALUE]..."],
        args: UPDATE_ARGS,
        flags: UPDATE_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 27,
        body_override: None,
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "comment",
        aliases: &[],
        category: Category::Mutate,
        summary: "add a comment to an existing entry",
        intro: "`datum comment <id> looks fine` is shorthand for\n\
                `datum update <id> --strategy append -C looks fine`: the words are one\n\
                comment, appended to the entry's data.comment, and the entry keeps its\n\
                earlier version in its history. Any entry takes one, timed or not.\n\
                A word with `=` in it is a key, as on any line; after a bare `--`\n\
                every word is the comment's, as typed: `datum comment <id> -- see\n\
                https://example.com/?a=b`.\n\
                \n\
                `-c`/`-C` on a logging line is a remark made with the entry; `comment`\n\
                is one made later about an entry that exists.\n",
        long_description: None,
        usage: &["datum comment <ID_OR_SLUG[,ID_OR_SLUG]...> <WORDS>..."],
        args: COMMENT_ARGS,
        flags: COMMENT_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 27,
        body_override: None,
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "merge",
        aliases: &[],
        category: Category::Mutate,
        summary: "merge values into an entry, collecting a key's into a list",
        intro: "",
        long_description: Some(
            "`merge <id> item=pear` merges into the entry's data as datum does: a key only one side holds is kept, an object in both is merged again, and a key both hold with different values collects both into one list, the entry's first, without duplicates. So `item=apple` becomes `[\"apple\",\"pear\"]`, and a second `item=pear` changes nothing. `update --strategy preferNew` merges with the new value winning instead.",
        ),
        usage: &["datum merge <ID_OR_SLUG[,ID_OR_SLUG]...> [VALUE | KEY=VALUE]..."],
        args: NO_ARGS,
        flags: UPDATE_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 27,
        body_override: None,
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "rekey",
        aliases: &[],
        category: Category::Mutate,
        summary: "rename an entry's data keys, in place",
        intro: "",
        long_description: Some(
            "`rekey <id> old=new` moves `old`'s value to the key `new` on the same row: nothing is copied and no row is added. The entry's id template is read again afterwards, so its slug follows: a key renamed to one the template names fills that part of the id, and a template's key renamed away empties it.",
        ),
        usage: &["datum rekey <ID_OR_SLUG[,ID_OR_SLUG]...> <OLD=NEW>..."],
        args: REKEY_ARGS,
        flags: UPDATE_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 27,
        body_override: None,
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "retime",
        aliases: &["rt"],
        category: Category::Mutate,
        summary: "move an entry's time, its `at` (alias: rt)",
        intro: "",
        long_description: None,
        usage: &[
            "datum retime [SLUG[,SLUG]...] [T]",
            "datum retime [SLUG[,SLUG]...] [-r] [-t T] [-y]... [-q]... [-d D]",
            "datum retime [SLUG[,SLUG]...] --offset DUR [--field F] [--after BND] [--before BND]",
        ],
        args: NO_ARGS,
        flags: NO_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(RETIME_BODY),
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    super::rename::RENAME,
    super::script::SCRIPT,
    super::script::READLINE,
    CommandSpec {
        name: "delete",
        aliases: &["del"],
        category: Category::Mutate,
        summary: "delete an entry (alias: del)",
        intro: "",
        long_description: None,
        usage: &[
            "datum delete [ID_OR_SLUG[,ID_OR_SLUG]...] [-c WHY] [--dry-run] [--atomic | --no-atomic]",
            "datum delete --all [--keep-meta] [-c WHY] [--dry-run]",
        ],
        args: NO_ARGS,
        flags: NO_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(DELETE_BODY),
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "undo",
        aliases: &[],
        category: Category::Mutate,
        summary: "undo the last command, all of it",
        intro: UNDO_INTRO,
        long_description: Some(
            "Reverts the last command that changed anything, all of it, and walks \
             back one command per undo; reads never move it. It takes no name: \
             `datum revert` steps one entry or field back. A change synced in from \
             another copy since is refused, never reverted: the refusal names every \
             such entry and what to do about each, and --skip-changed takes back the \
             rest of the command and leaves those as they are. Undo never refuses on \
             age: past ten minutes it warns and proceeds, and `datum redo` is the way \
             forward again.",
        ),
        usage: &["datum undo [--skip-changed]"],
        args: NO_ARGS,
        flags: NO_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(UNDO_BODY),
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "redo",
        aliases: &[],
        category: Category::Mutate,
        summary: "redo the last undone command (the inverse of undo)",
        intro: "",
        long_description: Some(
            "Re-applies the oldest command an undo took back, and walks forward one \
             per redo; a command run since drops them. Redo of an undone create \
             re-creates it under the same hid; redo of an undone delete deletes it \
             again. It takes no name. Exits 1 when there is nothing ahead; --dry-run \
             moves nothing, refusing as the redo would.",
        ),
        usage: &["datum redo [--dry-run]"],
        args: NO_ARGS,
        flags: NO_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(REDO_BODY),
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "revert",
        aliases: &[],
        category: Category::Mutate,
        summary: "step entries back, or take back a field's last command",
        intro: "",
        long_description: Some(
            "Steps each entry named back to its previous state, or to --to-version N \
             of `datum history`, or takes back the last command on each field named. \
             One command on the undo stack: a bare undo takes it back.",
        ),
        usage: &[
            "datum revert <ID_OR_SLUG[,ID_OR_SLUG]...> [--to-version N]",
            "datum revert <FIELD[,FIELD]...>",
        ],
        args: NO_ARGS,
        flags: NO_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(REVERT_BODY),
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    // ----- ADMIN -----
    CommandSpec {
        name: crate::parse::SETUP,
        aliases: &["spec"],
        category: Category::Admin,
        summary: "set up a field: its kind, states and look (alias: spec)",
        intro: SPEC_INTRO,
        long_description: None,
        usage: SPEC_USAGE,
        args: NO_ARGS,
        flags: SPEC_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(SPEC_BODY),
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "alias",
        aliases: &[],
        category: Category::Admin,
        summary: "manage aliases",
        intro: ALIAS_INTRO,
        long_description: Some(ALIAS_LONG_DESCRIPTION),
        usage: &[
            "datum alias show <NAME>",
            "datum alias set <NAME> <EXPANSION> [--yes]",
            "datum alias list [--names | --field <FIELD>]",
            "datum alias remove <NAME>",
            "datum alias install <zsh|bash>",
            "datum alias uninstall <zsh|bash>",
        ],
        args: NO_ARGS,
        flags: NO_FLAGS,
        shared_flags: None,
        examples: ALIAS_EXAMPLES,
        summary_col: 0,
        body_override: Some(ALIAS_BODY),
        display_input_name: false,
        subcommands: ALIAS_SUBCOMMANDS,
    },
    CommandSpec {
        name: "track",
        aliases: &[],
        category: Category::Logging,
        summary: "track a field in the now view",
        intro: TRACK_INTRO,
        long_description: None,
        usage: &["datum track <FIELD>[,<FIELD>...] [SETUP CHANGES] [-y / -q / -d / -t / -z]"],
        args: NO_ARGS,
        flags: MOMENT_TIME_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(TRACK_BODY),
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "ignore",
        aliases: &[],
        category: Category::Logging,
        summary: "ignore a field in the now view",
        intro: "",
        long_description: None,
        usage: &["datum ignore <FIELD>[,<FIELD>...] [SETUP CHANGES] [-y / -q / -d / -t / -z]"],
        args: NO_ARGS,
        flags: MOMENT_TIME_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(IGNORE_BODY),
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "attend",
        aliases: &[],
        category: Category::Logging,
        summary: "end a field's ignoring",
        intro: "",
        long_description: None,
        usage: &["datum attend <FIELD>[,<FIELD>...] [SETUP CHANGES] [-y / -q / -d / -t / -z]"],
        args: NO_ARGS,
        flags: MOMENT_TIME_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(ATTEND_BODY),
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "finish",
        aliases: &[],
        category: Category::Logging,
        summary: "finish a field for good: no entry after it",
        intro: "",
        long_description: None,
        usage: &["datum finish <FIELD>[,<FIELD>...] [-F <KEY>]... [-k <KEY>[=<DEFAULT>]]... [<KEY>=<VALUE> | <VALUE>]... [-y / -q / -d / -t / -z]"],
        args: NO_ARGS,
        flags: MOMENT_TIME_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(FINISH_BODY),
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "check",
        aliases: &[],
        category: Category::Admin,
        summary: "run database consistency checks",
        intro: "",
        long_description: None,
        usage: &["datum check [CHECKER]... [--fix]"],
        args: NO_ARGS,
        flags: NO_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(CHECK_BODY),
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "backup",
        aliases: &[],
        category: Category::Admin,
        summary: "back up a database: one file, or a rotation on a schedule",
        intro: "",
        long_description: None,
        usage: &[
            "datum backup <PATH | -> [--overwrite] [--current]",
            "datum backup [--to DIR] (--auto | --every DUR) [--slots N] [--all] [--dry-run [--span DUR]]",
            "datum backup [--to DIR] --no-auto [--all]",
            "datum backup --list DIR",
            "datum backup status",
            "datum backup connect dropbox [--app-key <KEY>]",
            "datum backup connect s3 --endpoint <URL> --bucket <B> [--prefix <P>] [--region <R>] [--access-key-id <ID>]",
            "datum backup disconnect (dropbox | s3)",
        ],
        args: NO_ARGS,
        flags: NO_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(super::backup::BACKUP_BODY),
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    super::import::IMPORT,
    super::import::EXPORT,
    CommandSpec {
        name: "db",
        aliases: &[],
        category: Category::Admin,
        summary: "DB-lifecycle (info, purge, backup, restore, migrate, v2import, config, rename, ops)",
        intro: DB_INTRO,
        long_description: None,
        usage: &[
            "datum db",
            "datum db info [TARGET] [--all]",
            "datum db purge [--leave [--force] | --rejoin] [--yes | -y]",
            "datum db purge --chain [--yes | -y] [--admin-key <FILE>]",
            "datum db backup <PATH | -> [--overwrite] [--current]",
            "datum db backup [--to DIR] (--auto | --every DUR) [--slots N] [--all] [--dry-run [--span DUR]]",
            "datum db backup [--to DIR] --no-auto [--all]",
            "datum db backup --list DIR",
            "datum db backup status",
            "datum db restore <PATH | -> [--merge | --hard [--leave]] [--force] [--dry-run] [--yes | -y] [--if-unchanged FP]",
            "datum db migrate [run | status | edit]",
            "datum db v2import [FILE | - | --from FILE] [--dry-run]",
            "datum db config [auto_setup [true | false] | icon [NAME] | timezone_follow [ask | auto]]",
            "datum db attachment [<HASH>]",
            "datum db rename <NEW>",
            "datum db ops export [--vouch]",
            "datum db ops import [FILE | -]",
        ],
        args: NO_ARGS,
        flags: NO_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(DB_BODY),
        display_input_name: false,
        subcommands: DB_SUBCOMMANDS,
    },
    CommandSpec {
        name: "config",
        aliases: &[],
        category: Category::Admin,
        summary: "show or manage user configuration",
        intro: "",
        long_description: None,
        usage: &["datum config show"],
        args: NO_ARGS,
        flags: NO_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(CONFIG_BODY),
        display_input_name: false,
        subcommands: CONFIG_SUBCOMMANDS,
    },
    CommandSpec {
        name: "completions",
        aliases: &[],
        category: Category::Admin,
        summary: "shell tab completion: print, install or remove the script",
        intro: "",
        long_description: None,
        usage: &[
            "datum completions <zsh|bash|fish>",
            "datum completions install [--shell zsh|bash|fish]",
            "datum completions uninstall [--shell zsh|bash|fish]",
        ],
        args: NO_ARGS,
        flags: COMPLETIONS_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(COMPLETIONS_BODY),
        display_input_name: false,
        subcommands: COMPLETIONS_SUBCOMMANDS,
    },
    CommandSpec {
        name: "install",
        aliases: &[],
        category: Category::Admin,
        summary: "set datum up: tab completion, the sync daemon, backups and upgrades",
        intro: "",
        long_description: None,
        usage: &["datum install [--shell zsh|bash|fish] [--daemon] [--no-completions] [--yes | --no]"],
        args: NO_ARGS,
        flags: INSTALL_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(INSTALL_BODY),
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "uninstall",
        aliases: &[],
        category: Category::Admin,
        summary: "undo `datum install`, remove the binary, keep your record",
        intro: "",
        long_description: None,
        usage: &["datum uninstall"],
        args: NO_ARGS,
        flags: NO_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(INSTALL_BODY),
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "upgrade",
        aliases: &[],
        category: Category::Admin,
        summary: "replace this datum with the newest release",
        intro: "",
        long_description: None,
        usage: &[
            "datum upgrade [--to <VERSION>]",
            "datum upgrade --force-upgrade",
            "datum upgrade --leave-behind [--to <VERSION>]",
            "datum upgrade status [--to <VERSION>]",
            "datum upgrade --auto | --no-auto",
        ],
        args: NO_ARGS,
        flags: UPGRADE_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(UPGRADE_BODY),
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    // ----- VIEWS / SYNC -----
    CommandSpec {
        name: "count",
        aliases: &[],
        category: Category::ViewsSync,
        summary: "count entries (optionally filtered/grouped/since-bounded)",
        intro: "",
        long_description: None,
        usage: &["datum count [FIELD,...] [--group-by KEY] [--since TIME]"],
        args: NO_ARGS,
        flags: COUNT_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 24,
        body_override: None,
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "stats",
        aliases: &[],
        category: Category::ViewsSync,
        summary: "count, total duration, and per-state ratio over a time slice",
        intro: STATS_INTRO,
        long_description: None,
        usage: &[
            "datum stats  (no FIELD: every field, ranked by tracked time)",
            "datum stats <FIELD[:STATE]> [SLICE] [--since TIME] [--until TIME]",
            "datum stats <FIELD[:STATE]> [--today | --week | --last-week | --month | --last-month | --all-time]",
            "datum stats <FIELD[:STATE]> [-d DATE | -y* | -t TIME | -q*] [--until TIME]",
            "datum stats <FIELD[:STATE]> [--include-false] [--include-untracked]",
            "datum stats <FIELD,FIELD,...> [the same slices]  (a row each, and a pooled row)",
            "datum stats <FIELD> --group-by client",
            "datum stats <FIELD> --bin day|week|month --since TIME [--until TIME]",
            "datum stats [FIELD] --show all  (the table, then its --json line)",
        ],
        args: NO_ARGS,
        flags: STATS_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 24,
        body_override: None,
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "ids",
        aliases: &[],
        category: Category::ViewsSync,
        summary: "list entry ids (newest-first by default)",
        intro: "",
        long_description: None,
        usage: &[
            "datum ids [FIELD,...] [-n N] [--oldest-first] [--since TIME] [--slug]",
            "datum ids --ref [-n N]",
        ],
        args: NO_ARGS,
        flags: IDS_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 22,
        body_override: None,
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "fields",
        aliases: &[],
        category: Category::ViewsSync,
        summary: "list every field: its spec and the states it was logged with",
        intro: "",
        long_description: None,
        usage: &["datum fields [<FIELD,...>...] [--include-ignored | -A] [--sort frecency|recency]"],
        args: FIELDS_ARGS,
        flags: FIELDS_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 25,
        body_override: None,
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "states",
        aliases: &[],
        category: Category::ViewsSync,
        summary: "a field's declared and logged states, with counts and last use",
        intro: "",
        long_description: None,
        usage: &["datum states <FIELD,...> [--json]"],
        args: NO_ARGS,
        flags: &[WIDTH_FLAG],
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 25,
        body_override: None,
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "sync",
        aliases: &[],
        category: Category::ViewsSync,
        summary: "sync with the other copies in this database's sync chain",
        intro: SYNC_INTRO,
        long_description: None,
        usage: &[
            "datum sync [-v | --verbose]",
            "datum sync status [--show-revoked] [--json]",
            "datum sync grid [--json]",
            "datum sync pause",
            "datum sync resume",
            "datum sync relay [<URL> | --unset]",
            "datum sync login [--label <L>] [--user <U>]",
            "datum sync logout",
            "datum sync pin <VERSION> [--admin-key <FILE>]",
            "datum sync unpin [--admin-key <FILE>]",
            "datum sync diff <WHO> [--json]",
            "datum sync check [--fix] [--json]",
            "datum sync refold [--dry-run] [--json]",
            "datum sync restore [<CODE>]",
            "datum sync chain invite [--reader | --writer] [--for <PERSON>] [--fields <F,…> | --kit <KIT>] [--window <DUR>] [--specs] [--qr] [--expires <DUR>] [--label <L>] [--user <U>] [--admin-key <FILE>]",
            "datum sync chain invite <DEVICE> [--reader | --writer] [--as <NAME>] [--expires <DUR>] [--admin-key <FILE>]",
            "datum sync chain invite --like <DB> [--devices <D>,…] [--expires <DUR>] [--admin-key <FILE>]",
            "datum sync chain join [<TICKET>] [--label <L>] [--user <U>]",
            "datum sync chain agent --level <full|light|write> [--write] [--any-entry] [--window <DUR>] [--fields <F,…>] [--label <L>] [--expires <DUR>] [--admin-key <FILE>] [--json]",
            "datum sync chain leave [--force]",
            "datum sync chain list [--show-revoked] [--json]",
            "datum sync chain rename [<WHO>] (<LABEL> | --unset) [--admin-key <FILE>]",
            "datum sync chain rename [<LABEL> | --unset] --user <U>",
            "datum sync chain expel <WHO> [--unjoin] [--wipe] [--disconnect-vault | --keep-vault] [--yes] [--json] [--admin-key <FILE>]",
            "datum sync chain purge (--data | --all) [--yes] [--admin-key <FILE>]",
            "datum sync chain role <WHO> <member|reader|writer> [--fields <F,…> | --kit <KIT>] [--window <DUR>] [--specs] [--admin-key <FILE>]",
            "datum sync chain ack [<WHO|unlock> | --all]",
            "datum sync chain rekey",
            "datum sync chain reenter",
            "datum sync chain upgrade",
            "datum sync admin list [--json]",
            "datum sync admin add <KEYFILE|PASSKEY-JSON> [--label <L>] [--allow-unproven] [--admin-key <FILE>]",
            "datum sync admin remove <KEY|LABEL> [--allow-unlock] [--admin-key <FILE>]",
            "datum sync vault [status] [--json]",
            "datum sync vault connect dropbox [--app-key <KEY>]",
            "datum sync vault connect onedrive [--client-id <ID>]",
            "datum sync vault connect s3 --endpoint <URL> --bucket <B> [--prefix <P>] [--region <R>] [--access-key-id <ID>]",
            "datum sync vault disconnect [<STORE> | @<PERSON>] [--everywhere]",
            "datum sync --auto | --no-auto",
            "datum sync daemon status",
        ],
        args: NO_ARGS,
        flags: NO_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(SYNC_BODY),
        display_input_name: false,
        subcommands: SYNC_SUBCOMMANDS,
    },
    CommandSpec {
        name: "conflicts",
        aliases: &[],
        category: Category::ViewsSync,
        summary: "triage sync conflicts (see `datum check` for integrity findings)",
        intro: "",
        long_description: None,
        usage: &[
            "datum conflicts [list] [--json]",
            "datum conflicts resolve <REF> [--use-a | --use-b | --prefer-a | --prefer-b | --merge] [KEY=a|b|VALUE…]",
        ],
        args: NO_ARGS,
        flags: NO_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(CONFLICTS_BODY),
        display_input_name: false,
        subcommands: CONFLICTS_SUBCOMMANDS,
    },
    CommandSpec {
        name: "flag",
        aliases: &[],
        category: Category::Logging,
        summary: "mark a field for review (lightweight 'come back to this')",
        intro: "",
        long_description: None,
        usage: &["datum flag <FIELD> [COMMENT...]"],
        args: NO_ARGS,
        flags: NO_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(FLAG_BODY),
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "meta",
        aliases: &[],
        category: Category::Admin,
        summary: "attach or list protocol-change notes on a field",
        intro: "",
        long_description: None,
        usage: &[
            "datum meta <FIELD> <TEXT>...",
            "datum meta show <FIELD>",
        ],
        args: NO_ARGS,
        flags: NO_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(META_BODY),
        display_input_name: false,
        subcommands: META_SUBCOMMANDS,
    },
    CommandSpec {
        name: "kit",
        aliases: &[],
        category: Category::Admin,
        summary: "install / export / list field-spec kits (TOML bundles)",
        intro: "",
        long_description: None,
        usage: &[
            "datum kit install <PATH|-> [--force] [--yes] [--dry-run] [--set NAME=VALUE]...",
            "datum kit export <NAME> [PATH]",
            "datum kit list",
            "datum kit uninstall <NAME>",
            "datum kit show <NAME>",
        ],
        args: NO_ARGS,
        flags: NO_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(KIT_BODY),
        display_input_name: false,
        subcommands: KIT_SUBCOMMANDS,
    },
    // View / reparse — both were dispatched by the parser and answered
    // `--help` via the parser's HelpRequested error before having a
    // CommandSpec row; that meant they were invisible to the top-level
    // `datum --help` category listing (the loop walks COMMANDS, not the
    // parser's subcommand match). Adding their rows here surfaces them
    // in the table without changing any behavior.
    CommandSpec {
        name: "view",
        aliases: &[],
        category: Category::ViewsSync,
        summary: "execute a named SELECT view and render the rows",
        intro: "",
        long_description: None,
        usage: &[
            "datum view <NAME> [--format pretty|tsv|csv|json] [--watch] [--width N] [--iso-times]",
            "datum view --list",
        ],
        args: NO_ARGS,
        flags: NO_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(VIEW_BODY),
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "sql",
        aliases: &[],
        category: Category::ViewsSync,
        summary: "run one read-only SELECT against the database and render the rows",
        intro: "",
        long_description: None,
        usage: &["datum sql <QUERY | -> [--format pretty|tsv|csv|json] [--watch] [--width N] [--iso-times]"],
        args: NO_ARGS,
        flags: NO_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(SQL_BODY),
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
    CommandSpec {
        name: "reparse",
        aliases: &[],
        category: Category::Admin,
        summary: "replay an entry's stored raw_input through the current parser",
        intro: "",
        long_description: None,
        usage: &["datum reparse <REF[,REF]...>... [--fix]"],
        args: NO_ARGS,
        flags: NO_FLAGS,
        shared_flags: None,
        examples: NO_EXAMPLES,
        summary_col: 0,
        body_override: Some(REPARSE_BODY),
        display_input_name: false,
        subcommands: NO_SUBCOMMANDS,
    },
];

/// Look up a `CommandSpec` by primary name or alias. Returns `(spec, was_alias)`.
/// A [`page_name`]'s first word is its command: `db purge` finds `db`.
pub fn find_command(query: &str) -> Option<(&'static CommandSpec, bool)> {
    let query = query.split(' ').next().unwrap_or(query);
    for cmd in COMMANDS {
        if cmd.name == query {
            return Some((cmd, false));
        }
        if cmd.aliases.contains(&query) {
            return Some((cmd, true));
        }
    }
    None
}

/// The page `datum CMD WORDS… --help` asks for: CMD, then each of WORDS that
/// names a subcommand of what precedes it — `db purge`, `sync chain purge`
/// (da-2bb7z). The first word that names none ends it: `occur coffee` is
/// `occur`'s page.
pub fn page_name(cmd: &str, words: &[&str]) -> String {
    let mut page = cmd.to_string();
    let Some((spec, _)) = find_command(cmd) else {
        return page;
    };
    let mut path = format!("datum {}", spec.name);
    for (depth, w) in words.iter().enumerate() {
        // An alias reads as its name: `kit ls` is `kit list`'s page.
        let alias = (depth == 0).then(|| spec.subcommands.iter().find(|s| s.named(w)));
        let w = &alias.flatten().map_or(*w, |s| s.name);
        let deeper = format!("{path} {w}");
        let names = |s: &SubcommandSpec| {
            depth == 0 && s.name == *w || s.usage.iter().any(|u| starts_with_words(u, &deeper))
        };
        if w.starts_with('-') || !spec.subcommands.iter().any(names) {
            break;
        }
        page = format!("{page} {w}");
        path = deeper;
    }
    page
}

/// Whether `line` begins with the words of `prefix`, whole.
pub(crate) fn starts_with_words(line: &str, prefix: &str) -> bool {
    line.strip_prefix(prefix)
        .is_some_and(|r| r.is_empty() || r.starts_with(' '))
}
