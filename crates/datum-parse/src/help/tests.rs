//! Snapshot tests asserting the structured renderer produces output
//! byte-identical to the previous hand-written help text.
//!
//! The expected strings here are lifted verbatim from the pre-refactor
//! `help.rs`. Any structural change to the renderer that touches a
//! per-command `body_override`, the top-level layout, or the `tail`
//! flag table will trip these.

use super::{command_help, render_json, top_level_help, usage_flags};

// ---------------------------------------------------------------------------
// Top-level — fully structurally rendered.
// ---------------------------------------------------------------------------

const EXPECTED_TOP_LEVEL: &str = "\
datum — personal data tracker

USAGE:
  datum [--db NAME_OR_PATH] <command> [args]

EXAMPLES:
  datum moment coffee                 a coffee, now
  datum change mood happy             mood is happy from now on
  datum tail                          the last ten entries
  datum now                           each field's state now

LOGGING:
  moment   A point in time (alias: occur)
  allday   A value for a whole day
  on       Turn a field on, until an off (alias: start)
  off      Turn a field off (alias: end, stop)
  change   Put a field in a new state (alias: switch)
  record   An untimed entry, by a key (alias: add, card)
  remark   Untimed words on a field, by its create time (alias: note)
  track    Track a field in the now view
  ignore   Ignore a field in the now view
  attend   End a field's ignoring
  finish   Finish a field for good: no entry after it
  flag     Mark a field for review (lightweight 'come back to this')

MUTATE:
  edit      Open an entry in the configured editor
  update    Replace keys on an existing entry
  comment   Add a comment to an existing entry
  merge     Merge values into an entry, collecting a key's into a list
  rekey     Rename an entry's data keys, in place
  retime    Move an entry's time, its `at` (alias: rt)
  rename    Give a field another name, its entries and spec with it
  script    Run a script of command lines, stopping at the first that fails
  readline  Run a command on each line typed, the line as its last word
  delete    Delete an entry (alias: del)
  undo      Undo the last command, all of it
  redo      Redo the last undone command (the inverse of undo)
  revert    Step entries back, or take back a field's last command

READ:
  tail     Show recent entries
  head     Show oldest entries
  get      Print entries by id or slug
  grep     Regex search over entry JSON content
  history  Show the full modification trail for an entry
  why      Explain the intent behind an entry

RENDER:
  dayview  Render a multi-day timeline as SVG/PNG/HTML
  nowview  Draw each field's state now, and the time before it, as an SVG
  now      Show the current state of tracked fields + terminal nowview band

ADMIN:
  setup        Set up a field: its kind, states and look (alias: spec)
  alias        Manage aliases
  check        Run database consistency checks
  backup       Back up a database: one file, or a rotation on a schedule
  import       Import entries from JSONL or CSV rows, every row or none
  export       Print entries as the JSONL rows `import` reads
  db           DB-lifecycle (info, purge, backup, restore, migrate, v2import, config, rename, ops)
  config       Show or manage user configuration
  completions  Shell tab completion: print, install or remove the script
  install      Set datum up: tab completion, the sync daemon, backups and upgrades
  uninstall    Undo `datum install`, remove the binary, keep your record
  upgrade      Replace this datum with the newest release
  meta         Attach or list protocol-change notes on a field
  kit          Install / export / list field-spec kits (TOML bundles)
  reparse      Replay an entry's stored raw_input through the current parser

VIEWS / SYNC:
  count      Count entries (optionally filtered/grouped/since-bounded)
  stats      Count, total duration, and per-state ratio over a time slice
  ids        List entry ids (newest-first by default)
  fields     List every field: its spec and the states it was logged with
  states     A field's declared and logged states, with counts and last use
  sync       Sync with the other copies in this database's sync chain
  conflicts  Triage sync conflicts (see `datum check` for integrity findings)
  view       Execute a named SELECT view and render the rows
  sql        Run one read-only SELECT against the database and render the rows

GLOBAL OPTIONS:
  --db <NAME_OR_PATH>        Override the active DB
  --color <WHEN>             auto|always|never; see `datum help color`
  --show <MODE>              default|none|minimal|standard|format|all|json
  --json                     Shorthand for --show json
  -A, --show-all             Shorthand for --show all
  -o, --format-string <FMT>  %field%-templated output string
  -h, --help                 Show this help
  -V, --version              Show version

Run `datum <command> --help` for per-command flag detail.
Environment variables datum reads: `datum help env`.
With no subcommand, `datum` drops into an interactive REPL (inherits `--db`);
off a terminal, it runs its stdin as `datum script -`.
";

#[test]
fn snapshot_top_level_help() {
    let actual = top_level_help();
    assert_eq!(
        actual, EXPECTED_TOP_LEVEL,
        "top-level help drifted from snapshot"
    );
}

// ---------------------------------------------------------------------------
// `tail` — structurally rendered (no body_override). The bead names
// this as the canonical structural-render snapshot.
// ---------------------------------------------------------------------------

const EXPECTED_TAIL: &str = "\
datum tail — show recent entries

Tail shows the latest entries, newest at the bottom: the quickest way to
check what you just logged.

  datum tail                          the last ten entries
  datum tail coffee -n 30             the last thirty coffees
  datum tail -w                       keeps watching as entries arrive

The columns are for reading and change between versions. A script asks
for `--json`.

USAGE:
  datum tail [FIELD]

OPTIONS:
  -n, --limit <N>       Number of entries (default 10)
  -m, --metric <M>      hybrid|at|create|modify
  -r, --reverse         Invert ordering
      --oldest-first    The oldest entries, not the newest (as `datum head`)
      --column <NAME>   A data key as an extra column (repeatable)
  -d, --date <VAL>      Date override (offset, YYYY-MM-DD, sunday, apr29)
  -t, --time <VAL>      Upper-bound time
  -y, --yesterday       Go back 1 day (stackable: -yy=2 days, ...)
  -q, --quick           Go back 5 min (stackable: -qq=10 min, ...)
  -z, --timezone <TZ>   Timezone (IANA or UTC offset)
  -w, --watch [INT]     Live scrollable view; stream entries (poll 1s)
      --table           Legacy columnar view (default: info-line)
      --show-meta       (alias: --show-all-metadata)  Include spec/layout/alias/view/command/index entries (hidden by default)
      --above <ID>      Only the entries listed above this one
      --below <ID>      Only the entries listed below this one
      --since <TIME>    Lower-bound time (as `datum count --since`)
      --state <STATE>   Only entries in this state; `a,b` or repeated is any of them
      --width <N>       Fit each line to N columns, 0 unlimited (default: the terminal's; piped, unlimited)
      --iso-times       Every time and date in full ISO 8601, with its offset, nothing relative

OUTPUT:
      --show <MODE>     default|none|format|json
      --json            Shorthand for --show json
";

#[test]
fn snapshot_tail_help() {
    let actual = command_help("tail");
    assert_eq!(actual, EXPECTED_TAIL, "tail --help drifted from snapshot");
}

// ---------------------------------------------------------------------------
// Spot-checks for the bead's "look the same as before" list.
// ---------------------------------------------------------------------------

// Full snapshot of `datum add --help` — this is the structurally-rendered
// log verb, exercising LOG_FLAGS through the table renderer. The expected
// string is byte-identical to the legacy `log_help("add")` output.
const EXPECTED_ADD: &str = "\
datum record — an untimed entry, by a key (alias: add, card)

USAGE:
  datum record <FIELD> <ID> [KEY=VALUE]...
  datum record <FIELD> -K <KEY> [KEY=VALUE]...
  datum record <FIELD> --id <VALUE>

OPTIONS:
  -K, --slug-key <S>    ...or derive the id from this key (K / K= / K=val)
      --id <TEMPLATE>   ...or a part of it, in order with -K (e.g. %uid%)
  common logging options: `datum help logging`
    including -I/-R/-S/-C for values with spaces

OUTPUT:
      --show <MODE>     default|none|minimal|standard|format|all|json
      --json            Shorthand for --show json
";

#[test]
fn snapshot_add_help() {
    let actual = command_help("record");
    assert_eq!(
        actual, EXPECTED_ADD,
        "datum record --help drifted from snapshot"
    );
}

// da-r17h: `note` is the timeless sibling of `add` — same LOG_FLAGS table,
// distinct header/usage. The header reflects the auto-create_time-id contract.
#[test]
fn snapshot_note_help() {
    // da-r17h: `note` is the timeless sibling of `add` — same LOG_FLAGS
    // table, distinct header/usage. da-ce7n3 folded the shared wall onto
    // `datum help logging`, so what is left on the page IS the difference:
    // `add` keeps the two flags that give it an id, `note` keeps none and
    // says in its USAGE where the bare words go.
    let expected = "\
datum remark — untimed words on a field, by its create time (alias: note)

USAGE:
  datum remark <FIELD> [WORD | KEY=VALUE]...
      the WORDs join into data.comment \u{2014} no quotes, no -C
      a time (-t, -d, -q, -y) makes it a timed entry, at that time

OPTIONS:
  common logging options: `datum help logging`

OUTPUT:
      --show <MODE>     default|none|minimal|standard|format|all|json
      --json            Shorthand for --show json
";
    assert_eq!(
        command_help("remark"),
        expected,
        "datum remark --help drifted from snapshot"
    );
}

// ---------------------------------------------------------------------------
// Help-vs-parser drift guard (da-uk4t).
//
// The log verbs' `--help` flag table (`LOG_FLAGS`) is authored separately
// from the parser registry (`log_args_registry`). They drifted: working
// flags like `-D/--full-day`, `-R/--remainder`, and the output group never
// appeared in `occur --help`. This test binds the two so they cannot
// silently diverge again — every flag the parser accepts must be documented
// (with a matching value form), and the help table may not document a flag
// the parser rejects.
// ---------------------------------------------------------------------------

#[test]
fn log_help_matches_parser_registry() {
    use crate::help::commands::find_command;
    use crate::help::spec::FlagSpec;
    use crate::input::ValueMode;
    use crate::parse::log_args_registry;
    use std::collections::HashMap;

    // Flags the parser knows about but `--help` intentionally omits.
    // `--dryrun` is a pure spelling-alias of `--dry-run`. `--dur` is a
    // tombstone: da-azqq removed the flag, and the registry keeps a
    // rejecting spec only so the failure names the two surviving
    // spellings instead of a bare "unknown flag" (see
    // `input/duration_args.rs` and `datum-cli/tests/dur_flag_removed.rs`).
    // Documenting a flag that always errors would be worse than hiding it.
    const PARSER_ONLY: &[&str] = &["dryrun", "dur"];

    // Identity key: the short letter (`-y`) when present, else the long name
    // (`dur`). Short-first so a row carrying both keys the same way on
    // either side.
    fn help_key(f: &FlagSpec) -> String {
        match f.short {
            Some(c) => format!("-{c}"),
            None => f.long.to_string(),
        }
    }
    fn parser_key(short: Option<char>, long: Option<&str>) -> String {
        match short {
            Some(c) => format!("-{c}"),
            None => long
                .expect("parser flag has neither short nor long")
                .to_string(),
        }
    }

    let help_flags = find_command("occur").expect("occur command spec").0.flags;
    let help: HashMap<String, &FlagSpec> = help_flags.iter().map(|f| (help_key(f), f)).collect();

    let registry = log_args_registry();
    let mut parser_keys = std::collections::HashSet::new();
    for spec in &registry {
        let key = parser_key(spec.short, spec.long);
        if PARSER_ONLY.contains(&key.as_str()) {
            continue;
        }
        parser_keys.insert(key.clone());

        let f = help.get(&key).unwrap_or_else(|| {
            panic!(
                "parser accepts `{key}` on the log verbs but LOG_FLAGS \
                 (help/commands.rs) omits it — `datum occur --help` hides it"
            )
        });
        let takes_value = spec.value_mode != ValueMode::None;
        assert_eq!(
            f.takes_value, takes_value,
            "`{key}`: help takes_value={} but parser value_mode={:?}",
            f.takes_value, spec.value_mode
        );
        let optional = spec.value_mode == ValueMode::OptionalAttached;
        assert_eq!(
            f.value_optional, optional,
            "`{key}`: help value_optional={} but parser value_mode={:?}",
            f.value_optional, spec.value_mode
        );
    }

    for f in help_flags {
        let key = help_key(f);
        assert!(
            parser_keys.contains(&key),
            "LOG_FLAGS documents `{key}` but the parser registry has no such flag"
        );
    }
}

// The global flags have no registry to compare against: `--db`, `--show`,
// `--json`, `-h` and `-V` are read by hand in `parse_tail` and the `--show`
// sweep, `-A` and `-o` by the output family. So the parser is asked: each
// spelling, bare, in front of a subcommand and at the end of a writer's
// line. Where it is recognised at all, a flag that takes a value fails
// naming the missing value. The alias walk reads `takes_value` from this
// table (da-tckse), so a wrong row there is a wrong walk (da-pkt4r).
#[test]
fn global_flags_take_a_value_as_the_parser_does() {
    use crate::help::GLOBAL_FLAGS;
    use crate::parse::parse_argv;

    for f in GLOBAL_FLAGS {
        let long = format!("--{}", f.long);
        let short = f.short.map(|c| format!("-{c}"));
        for flag in std::iter::once(&long).chain(short.as_ref()) {
            let outcomes: Vec<String> = [vec!["datum", flag], vec!["datum", "occur", "x", flag]]
                .iter()
                .map(|argv| {
                    let argv: Vec<String> = argv.iter().map(|s| s.to_string()).collect();
                    parse_argv(&argv).map_or_else(|e| e.to_string(), |_| "parsed".into())
                })
                .filter(|e| !e.contains("unexpected flag"))
                .collect();
            assert!(
                !outcomes.is_empty(),
                "GLOBAL_FLAGS documents `{flag}` but the parser takes it nowhere"
            );
            let takes_value = outcomes
                .iter()
                .any(|e| e.contains("requires a value") || e.contains("missing value"));
            assert_eq!(
                f.takes_value, takes_value,
                "`{flag}`: GLOBAL_FLAGS says takes_value={} but the parser says {outcomes:?}",
                f.takes_value
            );
        }
    }
}

#[test]
fn snapshot_end_alias_substitutes_verb() {
    // `datum end --help` (alias of `stop`) renders with `end` in both the
    // header and the USAGE line, matching the legacy `log_help("end")`.
    //
    // The USAGE carries the second line da-azqq added: with `--dur` gone,
    // the trailing duration is the only spelling on this verb and the help
    // has to say which side of `-t` it falls. da-zwct settled that side:
    // `-t` is the block's END and the duration is the span that preceded
    // it (da-vq0z fixed the words).
    let expected = "\
datum end — turn a field off (also: off, stop)

Off turns off what an `on` of the same field turned on.

  datum off work                      work ends now
  datum off work -t 17:30             work ended at 17:30

A length on off is the BREAK, not the work: `datum off work 12m -t
14:12` is a break from 14:00 to 14:12.

USAGE:
  datum end <FIELD> [VALUE | KEY=VALUE]... [DUR]
    DUR (or dur=DUR) runs BACK from the entry's time:
    `datum end work 12m -t 14:12` is a break from 14:00 to 14:12

OPTIONS:
      --if-changed      change/on/off: write nothing if already in this state
  -l, --last-state <V>  The state being left; `datum check` flags a mismatch
  -L, --ensure-last-state <V>  As -l, but write nothing unless the field is in V
  common logging options: `datum help logging`
    including -I/-R/-S/-C for values with spaces

OUTPUT:
      --show <MODE>     default|none|minimal|standard|format|all|json
      --json            Shorthand for --show json
";
    assert_eq!(command_help("end"), expected);
}

#[test]
fn on_help_calls_its_trailing_word_a_length() {
    // The glossary's word for a period's span is «length» (da_1p6bwrxt).
    let s = command_help("on");
    assert!(
        s.contains("datum on <FIELD> [VALUE | KEY=VALUE]... [LENGTH]\n"),
        "{s}"
    );
    assert!(s.contains("LENGTH (or dur=LENGTH) runs BACK"), "{s}");
    assert!(!s.contains("DUR"), "{s}");
}

#[test]
fn snapshot_sync_help_starts_with_header() {
    let s = command_help("sync");
    assert!(
        s.starts_with("datum sync — sync with the other copies in this database's sync chain\n")
    );
}

// ---------------------------------------------------------------------------
// Alias dispatch — the legacy command_help routed `end` → log_help("end")
// which echoed the verb back into the header. Preserve that.
// ---------------------------------------------------------------------------

#[test]
fn alias_end_renders_with_input_name() {
    let s = command_help("end");
    assert!(
        s.starts_with("datum end — turn a field off (also: off, stop)\n"),
        "expected `datum end — …` header, got: {}",
        &s[..s.find('\n').unwrap_or(s.len())]
    );
}

#[test]
fn canonical_stop_names_its_alias() {
    // Under its own name the page names the alias; only under the alias
    // does the suffix turn to name the canonical command (da-5jsqx).
    let s = command_help("off");
    assert!(s.starts_with("datum off — turn a field off (alias: end, stop)\n"));
}

#[test]
fn web_names_page_the_command_they_name() {
    // The old names (da-zz6en, da-gpz6m): each is the page of the command
    // it stands for, under its own name, saying which.
    for (name, title, usage) in [
        (
            "start",
            "turn a field on, until an off (also: on)",
            "datum start <FIELD>",
        ),
        (
            "stop",
            "turn a field off (also: off, end)",
            "datum stop <FIELD>",
        ),
        (
            "card",
            "an untimed entry, by a key (also: record, add)",
            "datum card <FIELD>",
        ),
    ] {
        let s = command_help(name);
        assert!(s.starts_with(&format!("datum {name} — {title}\n")), "{s}");
        assert!(s.contains(&format!("\n  {usage} ")), "{s}");
    }
    // `switch` and `note` page the command they name under its own name, as
    // `occur` does `moment`.
    for (old, page) in [("switch", "change"), ("note", "remark")] {
        let s = command_help(old);
        assert!(s.starts_with(&format!("datum {page} — ")), "{s}");
    }
}

#[test]
fn alias_del_renders_with_canonical_name() {
    // `delete_help` historically ignored the alias and always emitted
    // `datum delete — …`. Preserve that behaviour.
    let s = command_help("del");
    assert!(
        s.starts_with("datum delete — delete an entry (alias: del)\n"),
        "expected canonical `datum delete — …` header, got: {}",
        &s[..s.find('\n').unwrap_or(s.len())]
    );
}

#[test]
fn alias_rt_renders_with_canonical_name() {
    let s = command_help("rt");
    assert!(s.starts_with("datum retime — move an entry's time, its `at` (alias: rt)\n"));
}

// ---------------------------------------------------------------------------
// Unknown commands fall back to top-level, saying they are unknown
// (da-3odno): a miss is told apart from `datum help` itself.
// ---------------------------------------------------------------------------

#[test]
fn unknown_command_falls_back_to_top_level() {
    let s = command_help("not-a-real-command");
    assert_eq!(
        s,
        format!(
            "datum help: no command, topic or alias named 'not-a-real-command'\n\n{EXPECTED_TOP_LEVEL}"
        )
    );
}

// ---------------------------------------------------------------------------
// Markdown render — sanity check, not byte-identity.
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Multi-entry alias documentation — surfaces in --help, markdown, and roff.
// ---------------------------------------------------------------------------

#[test]
fn alias_help_documents_comma_trigger() {
    let s = command_help("alias");
    assert!(
        s.contains("ATOMIC MULTI-ENTRY ALIASES"),
        "alias --help should document multi-entry aliases"
    );
    assert!(
        s.contains("whitespace-bounded `,`"),
        "alias --help should explain the whitespace-bounded comma trigger"
    );
}

#[test]
fn alias_help_documents_k_trichotomy() {
    let s = command_help("alias");
    assert!(s.contains("-k key       required"));
    assert!(s.contains("-k key=      optional"));
    assert!(s.contains("-k key=val   defaulted"));
}

#[test]
fn alias_help_documents_f_trichotomy() {
    let s = command_help("alias");
    assert!(s.contains("FIELD SLOT FORMS (-F)"));
    assert!(s.contains("-F key         required"));
    assert!(s.contains("-F key=        optional"));
    assert!(s.contains("-F key=val     defaulted"));
    assert!(s.contains("appended to the field\n  with `__` and builds its name only"));
    assert!(s.contains("`%-key%`, which did\n  this in a field template, is retired"));
}

#[test]
fn alias_help_documents_double_dash_semantics() {
    let s = command_help("alias");
    assert!(
        s.contains("`--` SEMANTICS"),
        "alias --help should have a `--` semantics section"
    );
    assert!(s.contains("implicit at the end of every"));
    assert!(s.contains("does not propagate past the alias boundary"));
}

#[test]
fn alias_help_documents_last_after_multi() {
    let s = command_help("alias");
    assert!(s.contains("`_LAST`"));
    assert!(s.contains("every row of an atomic group"));
}

#[test]
fn log_flag_summaries_document_k_trichotomy() {
    // The three -k / -K forms are on `datum help logging` now, which is
    // where every logging verb's page sends the reader (da-ce7n3).
    let s = command_help("logging");
    assert!(
        s.contains("K req, K= opt, K=val default"),
        "the logging topic should expose the -k trichotomy in the flag summary"
    );
    assert!(
        s.contains("Slug-contributing id-key (same K / K= / K=val forms)"),
        "the logging topic should expose the -K trichotomy in the flag summary"
    );
}

// ---------------------------------------------------------------------------
// The shared logging wall, written out once (da-ce7n3).
//
// The six logging verbs were 38-40 lines each, of which about thirty were
// byte-identical — so the lines that told them apart were buried in the
// middle of the wall. `man git` points at its shared option sets instead
// of reprinting them; these tests hold the six to that shape.
// ---------------------------------------------------------------------------

/// Every logging verb's page is short, carries the pointer, and does NOT
/// reprint the wall. `-R/--remainder` stands in for the wall here: it is a
/// shared flag no verb makes particular, so a page that shows it has
/// un-folded.
#[test]
fn logging_pages_point_at_the_topic_instead_of_reprinting_the_wall() {
    for verb in ["add", "note", "occur", "start", "stop", "switch"] {
        let page = command_help(verb);
        assert!(
            page.contains("  common logging options: `datum help logging`\n"),
            "`datum help {verb}` should send the reader to the topic page:\n{page}"
        );
        // What is behind the pointer that a reader would miss (da-wxan9):
        // the binders for a value with spaces. `note`'s USAGE says where
        // its words go, and it has no -C.
        assert_eq!(
            page.contains(
                "  common logging options: `datum help logging`\n    \
                 including -I/-R/-S/-C for values with spaces\n"
            ),
            verb != "note",
            "`datum help {verb}` and the binders behind its pointer:\n{page}"
        );
        assert!(
            !page.contains("--remainder <KEY>"),
            "`datum help {verb}` still reprints the shared wall:\n{page}"
        );
        // From USAGE on: the intro above it is the page's guide (da-efruz).
        // `end`'s 15 is its own flags: `--if-changed`, `-l`, `-L` (da-ovnf9).
        let lines = page[page.find("USAGE:").unwrap()..].lines().count();
        assert!(
            lines <= 15,
            "`datum help {verb}` is {lines} lines; the wall is meant to be gone"
        );
    }
}

/// The wall itself is on the topic page, whole — every flag of LOG_FLAGS,
/// and the one exception a shared set always has.
#[test]
fn the_logging_topic_carries_the_whole_wall() {
    let page = command_help("logging");
    assert!(page.starts_with("datum help logging — "));
    let occur = super::commands::find_command("occur").unwrap().0;
    for flag in occur.flags {
        assert!(
            page.contains(flag.summary),
            "`datum help logging` is missing `{}`:\n{page}",
            flag.summary
        );
    }
    assert!(
        page.contains("`remark` is the exception"),
        "the topic has to name the one command the shared set is not true for:\n{page}"
    );
}

/// The binary says which variables it reads, from the table the README's
/// is generated from, so the two cannot differ (da-bread).
#[test]
fn the_env_topic_lists_every_variable() {
    let page = command_help("env");
    assert!(page.starts_with("datum help env — "), "{page}");
    for v in super::ENV_VARS {
        assert!(
            page.lines()
                .any(|l| l.starts_with(&format!("  {} ", v.name)) && l.ends_with(v.summary)),
            "`datum help env` is missing {}:\n{page}",
            v.name
        );
    }
}

/// `stats --week` says its week opens on `week_start` and sends the reader
/// to `datum help config`, which has to say how to set it (da-6szdc): the
/// file, the precedence, and every key with its variable, from [`ENV_VARS`].
#[test]
fn config_help_says_how_to_set_a_key() {
    let stats = command_help("stats");
    assert!(
        stats.contains("`week_start`: `datum help config`"),
        "{stats}"
    );
    let page = command_help("config");
    for needle in [
        "datumrc.toml",
        "its environment variable,\nthe key in datumrc.toml, the default",
        "week_start = \"sunday\"",
        "datum help env",
    ] {
        assert!(page.contains(needle), "missing {needle:?}:\n{page}");
    }
    let keyed: Vec<_> = super::ENV_VARS
        .iter()
        .filter(|v| !v.key.is_empty())
        .collect();
    assert!(keyed.iter().any(|v| v.key == "week_start"));
    for v in keyed {
        assert!(
            page.lines().any(|l| {
                let w: Vec<&str> = l.split_whitespace().collect();
                w.len() > 2 && w[0] == v.key && w[1] == v.name && l.ends_with(v.summary)
            }),
            "`datum config --help` is missing {}:\n{page}",
            v.key
        );
    }
}

/// The fold is a RENDERING choice: the machine readers still get the whole
/// flag set, so the web's command bar does not lose `-t` on `occur`.
#[test]
fn folding_the_wall_does_not_shrink_the_grammar() {
    let table: serde_json::Value = serde_json::from_str(&render_json()).unwrap();
    let occur = table
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "moment")
        .unwrap();
    let longs: Vec<&str> = occur["flags"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["long"].as_str())
        .collect();
    for expected in ["remainder", "comment-remainder", "time", "conflict"] {
        assert!(
            longs.contains(&expected),
            "`datum help --json` lost `--{expected}` from occur when the page folded"
        );
    }
}

/// A word that is neither a command nor a topic still falls back to the
/// top-level page — the topic table is a new arm, not a new failure mode.
#[test]
fn a_topic_name_is_not_a_command_name() {
    assert!(super::commands::find_command("logging").is_none());
    assert!(super::commands::find_topic("logging").is_some());
    assert!(super::commands::find_topic("occur").is_none());
}

#[test]
fn markdown_alias_includes_multi_entry_description() {
    let md = super::render::render_markdown(Some("alias"));
    assert!(md.contains("multi-of-multi flattens"));
    assert!(md.contains("`-k key`"));
    assert!(md.contains("`_LAST`"));
}

#[test]
fn roff_alias_includes_multi_entry_description() {
    let r = super::render::render_roff(Some("alias"));
    assert!(r.contains(".SH DESCRIPTION\n"));
    assert!(r.contains("multi\\-of\\-multi flattens"));
    // Hyphens in `-k`/`-K` must render as escaped roff hyphens.
    assert!(r.contains("\\-k key"));
}

#[test]
fn markdown_top_level_has_headings() {
    let md = super::render::render_markdown(None);
    assert!(md.contains("# datum"));
    assert!(md.contains("## LOGGING"));
    assert!(md.contains("## VIEWS / SYNC"));
    assert!(md.contains("## Global Options"));
}

#[test]
fn markdown_command_has_usage() {
    let md = super::render::render_markdown(Some("tail"));
    assert!(md.contains("# `datum tail`"));
    assert!(md.contains("## Usage"));
    assert!(md.contains("datum tail [FIELD]"));
}

// ---------------------------------------------------------------------------
// Roff (man-page) renderer.
// ---------------------------------------------------------------------------

#[test]
fn roff_top_level_has_expected_sections() {
    let r = super::render::render_roff(None);
    assert!(r.starts_with(".TH \"DATUM\" \"1\""));
    assert!(r.contains(".SH NAME\ndatum \\- personal data tracker\n"));
    assert!(r.contains(".SH SYNOPSIS\n"));
    assert!(r.contains(".SH DESCRIPTION\n"));
    assert!(r.contains(".SH COMMANDS\n"));
    assert!(r.contains(".SS LOGGING\n"));
    assert!(r.contains(".SS VIEWS / SYNC\n"));
    assert!(r.contains(".SH GLOBAL OPTIONS\n"));
    assert!(r.contains(".SH SEE ALSO\n"));
    // Cross-reference uses the per-command form `datum-tail(1)`.
    assert!(r.contains(".BR datum\\-tail (1)"));
}

#[test]
fn roff_per_command_has_expected_sections() {
    let r = super::render::render_roff(Some("tail"));
    assert!(r.starts_with(".TH \"DATUM-TAIL\" \"1\""));
    assert!(r.contains(".SH NAME\ndatum\\-tail \\- show recent entries\n"));
    assert!(r.contains(".SH SYNOPSIS\n"));
    assert!(r.contains("datum tail [FIELD]"));
    assert!(r.contains(".SH OPTIONS\n"));
    assert!(r.contains(".SH SEE ALSO\n.BR datum (1)\n"));
    // Flag entries render as .TP / .B lines.
    assert!(r.contains(".TP\n.B \\-n, \\-\\-limit <N>\n"));
    assert!(r.contains("Number of entries (default 10)"));
}

/// A body_override command's man page carries every line its `--help`
/// prints above OUTPUT, config's KEYS too: its USAGE as the synopsis, its
/// other headings as sections (da-nvpnh).
#[test]
fn roff_carries_every_line_of_a_body_override() {
    use super::render::{heading, render_help_text, render_roff, roff_escape};
    for spec in super::COMMANDS.iter().filter(|c| c.body_override.is_some()) {
        let help = render_help_text(Some(spec.name));
        let (_, help) = help.split_once('\n').unwrap();
        let (help, _) = help.rsplit_once("\nOUTPUT:\n").unwrap();
        let r = render_roff(Some(spec.name));
        for line in help.lines() {
            let want = match heading(line) {
                Some("USAGE") => ".SH SYNOPSIS\n".to_string(),
                Some(h) => format!(".SH {}\n", roff_escape(h)),
                None if line.trim().is_empty() => continue,
                None => roff_escape(line.trim()),
            };
            assert!(r.contains(&want), "datum-{}(1) lacks {line:?}", spec.name);
        }
    }
}

/// The top-level man page carries every line `datum --help` prints above
/// the command catalog: USAGE as the synopsis, EXAMPLES as its own section
/// in one `.nf` run so the two columns stay aligned (da-ztoid).
#[test]
fn roff_top_level_carries_every_line_above_the_catalog() {
    use super::render::{heading, render_help_text, render_roff, roff_escape};
    let help = render_help_text(None);
    let (_, help) = help.split_once('\n').unwrap();
    let catalog = format!("\n{}:\n", super::Category::order()[0].label());
    let (help, _) = help.split_once(&catalog).unwrap();
    let r = render_roff(None);
    let mut section = "";
    for line in help.lines() {
        let want = match heading(line) {
            Some("USAGE") => ".SH SYNOPSIS\n".to_string(),
            Some(h) => format!(".SH {}\n", roff_escape(h)),
            None if line.trim().is_empty() => continue,
            // The synopsis sets `datum` bold on a line of its own.
            None if section == "USAGE" => roff_escape(line.trim().split_once(' ').unwrap().1),
            None => roff_escape(line.trim_start()),
        };
        if let Some(h) = heading(line) {
            section = h;
        }
        assert!(r.contains(&want), "datum(1) lacks {line:?}");
    }
    let examples = super::commands::TOP_LEVEL_EXAMPLES;
    let block = examples.lines().map(|l| roff_escape(l.trim_start()) + "\n");
    let block = format!(".SH EXAMPLES\n.nf\n{}.fi\n", block.collect::<String>());
    assert!(r.contains(&block), "datum(1) lacks {block:?}");
}

#[test]
fn markdown_top_level_carries_the_examples() {
    let md = super::render::render_markdown(None);
    let block = format!(
        "## Examples\n\n```\n{}```\n",
        super::commands::TOP_LEVEL_EXAMPLES
    );
    assert!(md.contains(&block));
}

#[test]
fn roff_unknown_command_falls_back_to_top_level() {
    let r = super::render::render_roff(Some("not-a-real-command"));
    assert!(r.starts_with(".TH \"DATUM\" \"1\""));
}

#[test]
fn roff_escapes_hyphens_and_backslashes() {
    // The synopsis line for the top-level page contains `--db`, which
    // must render as `\-\-db` so that `man -l` produces a copy-pasteable
    // ASCII hyphen.
    let r = super::render::render_roff(None);
    assert!(r.contains("\\-\\-db"));
    // No raw double-hyphen sequences leaked through.
    assert!(!r.contains("--db"));
}

// ---------------------------------------------------------------------------
// Commands migrated off `body_override` to generated OPTIONS (da-btkq).
// These snapshots are the regression guard the migration buys: a flag
// added to one of these FlagSpec tables now forces a diff here.
// ---------------------------------------------------------------------------

const EXPECTED_HEAD: &str = "\
datum head — show oldest entries

USAGE:
  datum head [FIELD,...]

OPTIONS:
  -n, --limit <N>   Number of entries (default 10)
      --width <N>   Fit each line to N columns, 0 unlimited (default: the terminal's; piped, unlimited)
      --iso-times   Every time and date in full ISO 8601, with its offset, nothing relative

OUTPUT:
      --show <MODE>  default|none|format|json
      --json         Shorthand for --show json
";

#[test]
fn snapshot_head_help() {
    assert_eq!(command_help("head"), EXPECTED_HEAD);
}

const EXPECTED_UPDATE: &str = "\
datum update — replace keys on an existing entry

USAGE:
  datum update <ID_OR_SLUG[,ID_OR_SLUG]...> [VALUE | KEY=VALUE]...

ARGS:
  <ID_OR_SLUG>             Several ids are joined with commas (`a1b2,c3d4`): a word after a space is a VALUE, read by the field's own line: a change's state, its keys, then a length (`update mood:_ calm 30`)

OPTIONS:
      --strategy <S>       update|merge|rekey, or a combine: useNew drops the keys not given, useOld changes nothing; preferNew|preferOld|append keep every key, with the new value, the old, or both
  -C, --comment-remainder  The words after the id → one appended comment; after `--`, as typed
      --id <TEMPLATE>      Re-id the entry (a template, as on insert); keeps its hid
      --id-delimiter <S>   Delimiter between empty segments
  -k, --key <KV>           Extra key=value (repeatable)
  -c, --comment <T>        Append a comment to data.comment (repeatable)
      --dry-run            Show what would change
      --atomic             The default: one failed id changes nothing
      --no-atomic          Change the entries that can be; name each that fails, and exit 1

OUTPUT:
      --show <MODE>        default|none|minimal|standard|format|all|json
      --json               Shorthand for --show json
";

#[test]
fn snapshot_update_help() {
    assert_eq!(command_help("update"), EXPECTED_UPDATE);
}

#[test]
fn merge_and_rekey_share_update_options() {
    // All three share UPDATE_FLAGS; only the header + USAGE differ.
    let options = "OPTIONS:\n      --strategy <S>       update|merge|rekey, or a combine: useNew drops the keys not given, useOld changes nothing; preferNew|preferOld|append keep every key, with the new value, the old, or both\n";
    assert!(
        command_help("merge").contains(options),
        "merge should render generated OPTIONS"
    );
    assert!(
        command_help("rekey").contains(options),
        "rekey should render generated OPTIONS"
    );
}

#[test]
fn rekey_help_says_it_renames_data_keys_in_place() {
    let help = command_help("rekey");
    assert!(
        help.starts_with(
            "datum rekey — rename an entry's data keys, in place\n\nUSAGE:\n  datum rekey <ID_OR_SLUG[,ID_OR_SLUG]...> <OLD=NEW>...\n\nARGS:\n  <OLD=NEW>                Move OLD's value to the key NEW. The id template is read again, so the slug follows: a template key renamed away empties its part of the id\n\nOPTIONS:\n"
        ),
        "{help}"
    );
}

#[test]
fn rename_help_names_the_merged_side_as_conflicts_list_does() {
    let help = command_help("rename");
    assert!(
        help.contains("the side it came from reading `rename`"),
        "{help}"
    );
}

const EXPECTED_COUNT: &str = "\
datum count — count entries (optionally filtered/grouped/since-bounded)

USAGE:
  datum count [FIELD,...] [--group-by KEY] [--since TIME]

OPTIONS:
      --group-by <KEY>  state|verb|field|client
      --since <TIME>    Duration ago (1d, 30m; H:MM[:SS] too: 9:00 is 9 h ago), YYYY-MM-DD, or any other -t time (9am)

OUTPUT:
      --show <MODE>     default|none|json
      --json            Shorthand for --show json
";

#[test]
fn snapshot_count_help() {
    assert_eq!(command_help("count"), EXPECTED_COUNT);
}

#[test]
fn bound_help_says_a_bare_clock_time_is_a_duration() {
    for command in ["count", "stats", "retime"] {
        let help = command_help(command);
        assert!(help.contains("H:MM[:SS] too: 9:00 is 9 h ago"), "{help}");
    }
}

const EXPECTED_IDS: &str = "\
datum ids — list entry ids (newest-first by default)

USAGE:
  datum ids [FIELD,...] [-n N] [--oldest-first] [--since TIME] [--slug]
  datum ids --ref [-n N]

OPTIONS:
  -n, --limit <N>     Cap the number of ids returned
      --oldest-first  Return oldest-first instead of newest-first
      --since <TIME>  Same grammar as `datum count --since`
      --slug          Print slugs instead of short hids
      --ref           Each `_n` and the hid it names, `_1` first

OUTPUT:
      --show <MODE>   default|none|json
      --json          Shorthand for --show json
";

#[test]
fn snapshot_ids_help() {
    assert_eq!(command_help("ids"), EXPECTED_IDS);
}

/// da-5flt: the grammar the web reads says nowview takes `-t` and the other
/// time flags, so its commands bar offers nowview under a time pill.
#[test]
fn json_nowview_takes_the_time_flags() {
    let table: serde_json::Value = serde_json::from_str(&render_json()).unwrap();
    let nowview = table
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "nowview")
        .unwrap();
    let shorts: Vec<_> = nowview["flags"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["short"].as_str())
        .collect();
    assert_eq!(shorts, ["t", "d", "q", "y", "z"]);
}

/// da-78evn: nowview's pivot is documented where its flags are.
#[test]
fn nowview_help_documents_the_orientation() {
    let help = command_help("nowview");
    assert!(help.contains("--orientation <O>"), "{help}");
    assert!(help.contains("--vertical"), "{help}");
}

/// da-803mk: `help --json` names `db`'s subcommands outright, so the web's
/// commands widget drills into them instead of parsing usage lines — and
/// says `db` alone runs (`db info`, da-demfi) as `sync` alone does.
#[test]
fn help_json_lists_db_subcommands() {
    let table: serde_json::Value = serde_json::from_str(&render_json()).unwrap();
    let entry = |name: &str| {
        table
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == name)
            .unwrap()
            .clone()
    };
    let db = entry("db");
    let names: Vec<_> = db["subcommands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "info",
            "purge",
            "backup",
            "restore",
            "migrate",
            "v2import",
            "config",
            "attachment",
            "rename",
            "ops"
        ]
    );
    assert_eq!(db["subcommands"][2]["usage"].as_array().unwrap().len(), 5);
    // `datum db` alone is `datum db info` (da-demfi), and `info` is no
    // command of its own.
    assert_eq!(db["bare"], true);
    assert!(!table
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["name"] == "info"));
    assert_eq!(entry("sync")["bare"], true);
    assert_eq!(entry("conflicts")["bare"], true);
    assert_eq!(entry("moment")["subcommands"], serde_json::json!([]));
}

/// A flag in `help --json` says what it does and whether a value follows
/// it, so the web's flag list explains `-t` and opens a keyboard for it
/// without a copy of either (da-st2xl). `value_optional` says a bare flag
/// takes no word after it, which the web's field slot must know to place a
/// field past one (da-e9e5g); `-L` takes its word, as v2's did (da-n86g3).
#[test]
fn help_json_flags_carry_help_and_takes_value() {
    let table: serde_json::Value = serde_json::from_str(&render_json()).unwrap();
    let occur = table
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "moment")
        .unwrap();
    let flag = |short: &str| {
        occur["flags"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["short"] == short)
            .unwrap()
            .clone()
    };
    assert_eq!(flag("t")["takes_value"], true);
    assert_eq!(
        flag("t")["help"],
        "Time override (offset, HH:MM, 9:15am, a date, or both)"
    );
    assert_eq!(flag("q")["takes_value"], false);
    assert_eq!(flag("t")["value_optional"], false);
    assert_eq!(flag("L")["takes_value"], true);
    assert_eq!(flag("L")["value_optional"], false);
    assert_eq!(
        flag("q")["help"],
        "Go back 5 min (stackable: -qq=10 min, ...)"
    );
}

/// The listing is the parser's: every subcommand it names is one the parser
/// dispatches, its usage lines are its parent's, and a command whose parser
/// names its subcommands when none is given names exactly these.
#[test]
fn help_json_subcommands_are_the_parsers() {
    let parse = |argv: &[&str]| {
        let argv: Vec<String> = ["datum"]
            .iter()
            .chain(argv)
            .map(|s| s.to_string())
            .collect();
        crate::parse_argv(&argv).err().map(|e| e.to_string())
    };
    let mut named = 0;
    for c in super::commands::COMMANDS {
        let names: Vec<_> = c.subcommands.iter().map(|s| s.name).collect();
        for s in c.subcommands {
            for line in s.usage {
                assert!(
                    c.usage.contains(line),
                    "`{line}` is not a usage line of {}",
                    c.name
                );
            }
            let err = parse(&[c.name, s.name]).unwrap_or_default();
            assert!(
                !err.contains("unknown") && !err.contains("unexpected positional"),
                "`datum {} {}` is not a subcommand the parser knows: {err}",
                c.name,
                s.name
            );
        }
        let err = parse(&[c.name]).unwrap_or_default();
        if let Some((_, set)) = err.split_once(&format!("missing {} subcommand (", c.name)) {
            let set: Vec<_> = set.trim_end_matches(')').split('|').collect();
            assert_eq!(names, set, "{}'s subcommands", c.name);
            named += 1;
        }
    }
    assert_eq!(
        named, 4,
        "alias, kit, config and completions name their set; db alone is `db info`"
    );
}

// ---------------------------------------------------------------------------
// `datum help time`, held to the parser (da-6yqu9).
// ---------------------------------------------------------------------------

/// The page's flag table is the time parser's flag set, in both directions:
/// a flag the parser gains without a line here fails, and so does a line
/// for a flag it no longer has.
#[test]
fn time_page_flags_are_the_parsers() {
    let topic = super::commands::find_topic("time").expect("`datum help time`");
    let mut page: Vec<_> = topic.flags.iter().map(|f| (f.short, f.long)).collect();
    let mut parser: Vec<_> = crate::input::time_args::FLAG_SPECS
        .iter()
        .map(|f| (f.short, f.long.unwrap_or("")))
        .collect();
    page.sort();
    parser.sort();
    assert_eq!(page, parser);
}

/// The time args of `datum occur ping <argv>`, built against a fixed now.
fn build_time_args(argv: &str) -> crate::Result<crate::input::time_args::TimeFromArgs> {
    let crate::Cli {
        command: crate::Command::Occur(args),
        ..
    } = crate::parse_argv_string(&format!("occur ping {argv}"))?
    else {
        panic!("`occur ping {argv}` is not an occur");
    };
    // A word the time flags left over (an unquoted `-t 9:15 am`) would
    // parse as the entry's state, not as time.
    assert!(args.rest.is_empty(), "`{argv}` leaves {:?} over", args.rest);
    let now = crate::DatumTime::from_utc_and_tz(
        "2020-05-10T15:25:30Z".parse::<jiff::Timestamp>().unwrap(),
        "America/Chicago",
    )?;
    args.time.build(&now)
}

/// Every example on the page goes through the real parser, so the page
/// cannot promise a form the parser does not take. A few non-forms are
/// held to failing, so the check is not vacuous.
#[test]
fn every_time_page_example_parses() {
    let topic = super::commands::find_topic("time").expect("`datum help time`");
    let mut n = 0;
    for group in topic.forms {
        for f in group.forms {
            let parsed = if group.durations {
                crate::time::parse_duration(f.example).map(drop)
            } else {
                build_time_args(f.example).map(drop)
            };
            assert!(
                parsed.is_ok(),
                "`{}` on `datum help time`: {parsed:?}",
                f.example
            );
            n += 1;
        }
    }
    assert!(n > 40, "only {n} examples on the page");
    for bad in [
        "-t 9/28",
        "-d 9/28",
        "-t '3 days ago at 10'",
        "-t 25:00",
        "-y -t -6",
        "-d sunday -q",
    ] {
        assert!(build_time_args(bad).is_err(), "`{bad}` parsed");
    }
    assert!(crate::time::parse_duration("an hour").is_err());
}

/// da-6yo9m: the DATES heading says what its forms make — alone, a
/// date-only entry, as `-D` does (original datum's `timeArgs.test.ts`); with
/// a `-t` time, that time on that day. It said «at the current time of day».
#[test]
fn time_page_dates_are_date_only() {
    let topic = super::commands::find_topic("time").expect("`datum help time`");
    let dates = topic
        .forms
        .iter()
        .find(|g| g.heading.starts_with("DATES"))
        .expect("a DATES group");
    assert!(dates.heading.contains("date-only"), "{}", dates.heading);
    for f in dates.forms {
        let built = build_time_args(f.example).unwrap();
        assert!(built.only_date, "`{}` is not date-only", f.example);
        let timed = build_time_args(&format!("{} -t 10:00", f.example)).unwrap();
        assert!(!timed.only_date, "`{} -t 10:00` is date-only", f.example);
    }
}

/// da-2bb7z: a subcommand's `--help` is its own page — its usage lines and
/// what the parent's page says of it — where it was the parent's whole page,
/// byte for byte; and each purge names the other.
#[test]
fn subcommand_help_is_its_own_page() {
    let parse = |line: &str| {
        let argv: Vec<String> = std::iter::once("datum")
            .chain(line.split(' '))
            .map(String::from)
            .collect();
        let e = crate::parse_argv(&argv).unwrap_err();
        super::special_output(&e, "", None).unwrap()
    };
    let purge = parse("db purge --leave --help");
    assert_ne!(purge, command_help("db"));
    assert_eq!(purge, parse("help db purge"));
    assert!(purge.starts_with("datum db purge\n\nUSAGE:\n"), "{purge}");
    assert!(
        purge.contains("Purge leaves nothing of this copy"),
        "{purge}"
    );
    assert!(purge.contains("`datum sync chain purge --data`"), "{purge}");
    assert!(!purge.contains("Backup dumps"), "{purge}");

    let chain = parse("sync chain purge --help");
    assert_eq!(chain, parse("help sync chain purge"));
    assert!(chain.contains("  purge       Every copy drops"), "{chain}");
    assert!(chain.contains("`datum db purge --chain`"), "{chain}");
    assert!(!chain.contains("  unjoin"), "{chain}");

    // `expel`'s page says how far each form goes, and the old verbs have none (da-zfss8).
    let expel = parse("sync chain expel --help");
    for form in ["--unjoin  Also", "--wipe    Also", "Both flags together"] {
        assert!(expel.contains(form), "{form}: {expel}");
    }
    assert!(!parse("sync --help").contains("  wipe  "));

    // `invite`'s page is all three forms, each usage and how they differ
    // (da-pvax0, da-p76eu); `chain copy` and `sync grant` are gone from every page.
    let invite = parse("sync chain invite --like home --help");
    assert_eq!(invite, parse("help sync chain invite"));
    assert_eq!(invite, parse("sync chain invite 9ae6 --help"));
    for usage in [
        "invite [--reader | --writer]",
        "invite <DEVICE>",
        "invite --like <DB>",
    ] {
        assert!(invite.contains(usage), "{invite}");
    }
    for said in [
        "Serves until redeemed",
        "It returns at once",
        "default --expires 7d",
        "--expires 7d",
        "--like <DB> invites another database's",
        "`?db=<name>` before its `#`",
    ] {
        assert!(invite.contains(said), "{invite}");
    }
    assert!(!command_help("sync").contains("chain copy"));
    assert!(!command_help("sync").contains("sync grant"));

    // `status` is the top-level row; the daemon's is under `daemon`.
    assert!(parse("sync status -h").contains("Per member"));
    assert!(parse("sync daemon status -h").contains("whether it is installed"));
    // A word that names no subcommand stops the path.
    assert_eq!(parse("occur coffee --help"), command_help("occur"));
    // The renderer reads a page name as the parser does.
    assert_eq!(command_help("db nope"), command_help("db"));
    assert_eq!(command_help("db purge --leave"), purge);
}

/// da-rnv1z: help asked for on a mistyped subcommand — `--help` after it, or
/// `help` before it — is the plain form's error, «expected …» and all, and
/// not the group's page; a word that is no subcommand of a command without
/// any still has that command's page.
#[test]
fn help_on_a_mistyped_subcommand_says_it_is_unknown() {
    let argv = |line: &str| -> Vec<String> {
        std::iter::once("datum")
            .chain(line.split(' '))
            .map(String::from)
            .collect()
    };
    let err = |line: &str| crate::parse_argv(&argv(line)).unwrap_err().to_string();
    for (plain, asked) in [
        (
            "sync chain conect x",
            ["sync chain conect x --help", "help sync chain conect x"],
        ),
        (
            "sync admin frob",
            ["sync admin frob -h", "help sync admin frob"],
        ),
        ("sync frob", ["sync frob --help", "help sync frob"]),
        ("db frob", ["db frob --help", "help db frob"]),
        ("alias frob", ["alias frob --help", "help alias frob"]),
        ("kit frob", ["kit frob --help", "help kit frob"]),
        ("config frob", ["config frob --help", "help config frob"]),
    ] {
        let want = err(plain);
        assert!(want.contains("subcommand: '"), "{plain}: {want}");
        for line in asked {
            let e = crate::parse_argv(&argv(line)).unwrap_err();
            assert!(super::special_output(&e, "", None).is_none(), "{line}");
            assert_eq!(e.to_string(), want, "{line}");
        }
    }
    assert!(err("sync chain conect --help").contains("(expected invite|join|"));
    // A real subcommand missing its arguments is still its page.
    let page = |line: &str| {
        let e = crate::parse_argv(&argv(line)).unwrap_err();
        super::special_output(&e, "", None).unwrap()
    };
    assert_eq!(
        page("sync chain join --help"),
        command_help("sync chain join")
    );
    assert_eq!(page("help sync chain"), command_help("sync chain"));
    assert_eq!(page("occur coffee --help"), command_help("occur"));
}

/// The help names neither `connect`, which `join` replaced, nor `sync run`,
/// a hidden command (da-ka4iw; vividn, 2026-10-30: «don't mention run»).
#[test]
fn no_page_names_connect_or_sync_run() {
    for name in every_page() {
        let page = command_help(&name);
        let words: Vec<&str> = page
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect();
        assert!(!words.windows(2).any(|w| w == ["sync", "run"]), "{name}");
        // `sync vault connect <STORE>` is the vault's (da-ogywr, da-yvq9g),
        // and `backup connect <STORE>` the backups' (da-9g5w9): the word
        // stands before a store and nowhere else.
        let vault = |i: usize| {
            (i > 0 && words[i - 1] == "vault")
                || matches!(words.get(i + 1), Some(&"s3" | &"dropbox" | &"onedrive"))
        };
        let stray =
            (0..words.len()).find(|&i| matches!(words[i], "connect" | "Connect") && !vault(i));
        assert!(
            stray.is_none(),
            "{name}: {:?}",
            stray.map(|i| &words[i.saturating_sub(3)..i + 2])
        );
    }
    assert!(command_help("sync").contains("sync chain join"));
}

/// The vault's section says it syncs and how a second copy joins it: by the
/// person's grant, which the chain carries with the names key (da-cu8dl,
/// da-jwhg0, da_7qwl86wl), and what ends it for every device.
#[test]
fn sync_vault_says_it_syncs_and_how_a_copy_joins() {
    let page = command_help("sync");
    assert!(!page.contains("nothing syncs"), "{page}");
    let vault = &page[page.find("\nvault —").expect("a vault section")..];
    for said in [
        "the sync daemon exchanges with it",
        "bare `datum sync` once, after its sessions",
        "One device runs `sync vault connect`, once",
        "sealed to each other device and agent",
        "nothing is pasted",
        "datum.day keeps a grant its page made the same\n              way, refusing a names key that is not the chain's",
        "--everywhere ends\n              the access of every device and agent",
    ] {
        assert!(vault.contains(said), "{said:?} in {vault}");
    }
}

/// Every subcommand's page carries its usage lines and something its
/// parent says of it, or at least the way to the parent's page.
#[test]
fn every_subcommand_page_has_its_usage() {
    for cmd in super::COMMANDS {
        for sub in cmd.subcommands {
            let page = command_help(&super::page_name(cmd.name, &[sub.name]));
            assert!(
                page.starts_with(&format!("datum {} {}\n", cmd.name, sub.name)),
                "{page}"
            );
            for u in sub.usage {
                assert!(page.contains(u), "{} {}: {u}\n{page}", cmd.name, sub.name);
            }
            assert!(
                page.ends_with(&format!("datum help {}\n", cmd.name)),
                "{page}"
            );
        }
    }
}

/// da-1c76j, da-kiznh: every usage line of a subcommand is on its command's
/// page too, and its own `--help` shows what that page says of it, not only
/// its usage and the way to the page.
#[test]
fn every_subcommand_usage_is_on_its_page_and_said_of() {
    for cmd in super::COMMANDS {
        let whole = command_help(cmd.name);
        for sub in cmd.subcommands {
            for u in sub.usage {
                assert!(whole.contains(u), "`datum help {}` lacks {u}", cmd.name);
                let rest = u.strip_prefix(&format!("datum {} ", cmd.name)).unwrap();
                let mut words: Vec<&str> = rest
                    .split(' ')
                    .take_while(|w| {
                        !w.starts_with('-')
                            && w.chars()
                                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
                    })
                    .collect();
                if words.is_empty() {
                    words.push(sub.name);
                }
                let page = command_help(&super::page_name(cmd.name, &words));
                // Its name, USAGE, what the page says of it, the way back.
                assert!(page.split("\n\n").count() > 3, "{u}:\n{page}");
            }
        }
    }
}

/// da-l7ppx: a group's «unknown … subcommand» error expects the words its
/// usage lines give after it, both ways: a word only the error names is
/// undocumented, one only the usage names is withheld from the person who
/// mistyped it. A group's lines are its subcommand's own where it names one
/// (`sync vault connect`, vault's), else its command's (`sync`, `backup
/// connect`). Hidden words are in neither.
#[test]
fn every_group_expects_the_words_its_usage_gives() {
    use std::collections::BTreeSet;
    const ODD: &str = "zzzz";
    let refusal = |line: &str| -> Option<String> {
        let argv: Vec<String> = std::iter::once("datum")
            .chain(line.split(' '))
            .map(String::from)
            .collect();
        match crate::parse_argv(&argv) {
            Err(crate::ParseError::InvalidArg(m)) => Some(m),
            _ => None,
        }
    };
    let expected = |group: &str| -> Option<BTreeSet<String>> {
        let m = refusal(&format!("{group} {ODD}"))?;
        let head = format!("unknown {group} subcommand: '{ODD}' (expected ");
        let set = m.strip_prefix(&head)?.strip_suffix(')')?;
        Some(set.split('|').map(String::from).collect())
    };
    // `backup connect` no walk reaches: `backup <word>` is a file.
    const MUST: [&str; 7] = [
        "sync",
        "sync vault",
        "sync vault connect",
        "sync chain",
        "sync admin",
        "sync daemon",
        "backup connect",
    ];
    let mut groups: Vec<String> = MUST.map(String::from).to_vec();
    for cmd in super::COMMANDS {
        groups.push(cmd.name.into());
        groups.extend(
            cmd.subcommands
                .iter()
                .map(|s| format!("{} {}", cmd.name, s.name)),
        );
    }
    // The words an entry's own usage lines put directly after `datum {group}`,
    // and whether one puts a placeholder there (`datum meta <FIELD> …`).
    let usage_gives = |group: &str| -> (BTreeSet<String>, bool) {
        let mut words = group.split(' ');
        let (cmd, _) = super::find_command(words.next().unwrap()).unwrap();
        let usage = match words
            .next()
            .and_then(|w| cmd.subcommands.iter().find(|s| s.name == w))
        {
            Some(sub) => sub.usage,
            None => cmd.usage,
        };
        let rests: Vec<&str> = usage
            .iter()
            .filter_map(|u| u.strip_prefix(&format!("datum {group} ")))
            .collect();
        let placeholder = rests.iter().any(|rest| {
            let first = rest.split(' ').next().unwrap_or_default();
            let name = first
                .trim_start_matches(['[', '<'])
                .trim_end_matches([']', '>', '.']);
            name.chars().any(|c| c.is_ascii_uppercase())
                && name
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_' || c == '-')
        });
        let words = rests
            .iter()
            .flat_map(|rest| {
                // A leading choice is each of its words: `<zsh|bash|fish>`,
                // `[run | status | edit]`; one that begins with a flag is
                // that flag's values (`[--shell zsh|bash|fish]`), none.
                let first = match rest.chars().next() {
                    Some('[') => rest[1..].split(']').next(),
                    Some('<') => rest[1..].split('>').next(),
                    _ => rest.split(' ').next(),
                }
                .filter(|f| !f.starts_with('-'));
                first
                    .unwrap_or_default()
                    .split('|')
                    .map(|w| w.trim().trim_matches(['[', ']', '(', ')']))
                    .filter(|w| {
                        !w.is_empty()
                            && !w.starts_with('-')
                            && w.chars()
                                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
                    })
                    .map(String::from)
                    .collect::<Vec<_>>()
            })
            .collect();
        (words, placeholder)
    };
    // da-bq7l1: an entry that names no set is sorted: it takes the word as an
    // argument, it is a leaf (its usage gives no next word), or its refusal
    // names one of the words its usage gives. Any other is a failure.
    let (mut argument, mut leaf, mut names) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    let mut unsorted = BTreeSet::new();
    let mut checked = Vec::new();
    while let Some(group) = groups.pop() {
        let (given, placeholder) = usage_gives(&group);
        let Some(mut said) = expected(&group) else {
            // da-rerr2: a group that refuses its word names what it takes.
            let argv: Vec<String> = std::iter::once("datum")
                .chain(group.split(' '))
                .chain([ODD])
                .map(String::from)
                .collect();
            let m = match crate::parse_argv(&argv) {
                Ok(_) => None,
                Err(crate::ParseError::InvalidArg(m)) => Some(m),
                Err(e) => Some(e.to_string()),
            };
            let unread = m
                .as_deref()
                .is_some_and(|m| m.contains(&format!(" subcommand: '{ODD}'")));
            assert!(!unread, "`datum {group} {ODD}` names no set: {m:?}");
            match m {
                _ if placeholder => argument.insert(group),
                None => argument.insert(group),
                Some(_) if given.is_empty() => leaf.insert(group),
                Some(m) if given.iter().any(|w| m.contains(w.as_str())) => names.insert(group),
                Some(m) => unsorted.insert(format!("`datum {group} {ODD}` ({given:?}): {m}")),
            };
            continue;
        };
        if checked.contains(&group) {
            continue;
        }
        // An expected word is one the parser takes, wherever it routes it.
        for w in &said {
            let m = refusal(&format!("{group} {w} {ODD}")).unwrap_or_default();
            let unknown = format!("unknown {group} subcommand: '{w}'");
            assert!(!m.starts_with(&unknown), "`datum {group}` expects {w}: {m}");
        }
        groups.extend(said.iter().map(|w| format!("{group} {w}")));
        said.remove("help");
        assert_eq!(
            said, given,
            "`datum {group} {ODD}` expects ≠ its usage lines"
        );
        checked.push(group);
    }
    for group in MUST {
        assert!(
            checked.iter().any(|g| g == group),
            "{group} unchecked: {checked:?}"
        );
    }
    assert!(
        unsorted.is_empty(),
        "names no set and is no leaf: {unsorted:#?}"
    );
    // Each kind is met, so the sort is read and not skipped whole.
    for (kind, set) in [
        ("argument", &argument),
        ("leaf", &leaf),
        ("names a set", &names),
    ] {
        assert!(!set.is_empty(), "no entry sorted as {kind}");
    }
}

/// da-fdu1l: help says «color», never «colour» — on every page, the
/// top level, each command, subcommand and topic, and `help --json`.
#[test]
fn no_help_page_says_colour() {
    let mut pages = vec![top_level_help(), render_json()];
    for cmd in super::COMMANDS {
        pages.push(command_help(cmd.name));
        for sub in cmd.subcommands {
            pages.push(command_help(&super::page_name(cmd.name, &[sub.name])));
        }
    }
    for topic in super::TOPICS {
        pages.push(command_help(topic.name));
    }
    assert!(pages.iter().any(|p| p.contains("--state-color")));
    for page in pages {
        assert!(!page.to_lowercase().contains("colour"), "{page}");
    }
}

// ---------------------------------------------------------------------------
// Intros, and a page as JSON (da-efruz).
// ---------------------------------------------------------------------------

/// The pages a newcomer reaches first: the topics and guides, then the verbs
/// and the commands met next.
const NEWCOMER_PAGES: &[&str] = &[
    "logging", "time", "setup", "alias", "sync", "db", "stats", "track", "moment", "occur",
    "start", "stop", "now", "switch", "tail", "undo", "allday",
];

fn page_json(name: &str) -> serde_json::Value {
    serde_json::from_str(&super::render_page_json(&command_help(name))).unwrap()
}

/// Every page `datum help` answers to: each command, subcommand and topic.
fn every_page() -> Vec<String> {
    let commands = super::COMMANDS.iter().flat_map(|c| {
        std::iter::once(c.name.to_string()).chain(
            c.subcommands
                .iter()
                .map(|s| format!("{} {}", c.name, s.name)),
        )
    });
    commands
        .chain(super::TOPICS.iter().map(|t| t.name.to_string()))
        .collect()
}

#[test]
fn newcomer_pages_open_with_an_intro() {
    for name in NEWCOMER_PAGES {
        let intro = page_json(name)["intro"].as_str().unwrap().to_string();
        assert!(
            intro.lines().count() >= 2,
            "`datum help {name}` opens with no intro"
        );
        for line in intro.lines() {
            assert!(line.chars().count() <= 76, "`datum help {name}`: {line}");
        }
    }
}

/// Each example line of an intro, `datum …` up to its comment column,
/// parses as the CLI reads it.
#[test]
fn every_intro_example_parses() {
    let intros = super::COMMANDS.iter().map(|c| c.intro);
    let intros = intros.chain([super::commands::TOP_LEVEL_EXAMPLES]);
    let mut n = 0;
    for intro in intros.chain(super::TOPICS.iter().map(|t| t.intro)) {
        for line in intro.lines().filter(|l| l.starts_with("  ")) {
            let Some(at) = line.find("datum ").filter(|&i| !line[..i].ends_with('`')) else {
                continue;
            };
            let example = line[at..].split("  ").next().unwrap();
            // An alias the line before defines: the parser alone has no aliases.
            if example.starts_with("datum cof5") {
                continue;
            }
            let argv = crate::alias::expand::shell_split(example);
            let parsed = crate::parse_argv(&argv);
            assert!(parsed.is_ok(), "`{example}`: {parsed:?}");
            n += 1;
        }
    }
    assert!(n >= 25, "only {n} examples");
}

/// A page as JSON is the text page cut at its headings: nothing is lost
/// or moved, and nothing to be read is folded away, on every page.
#[test]
fn a_page_as_json_holds_every_line_of_the_text_page_in_order() {
    for name in every_page() {
        let text = command_help(&name);
        let page = page_json(&name);
        let mut lines = vec![page["title"].as_str().unwrap().to_string()];
        lines.extend(page["intro"].as_str().unwrap().lines().map(String::from));
        for s in page["sections"].as_array().unwrap() {
            let heading = s["heading"].as_str().unwrap();
            if !heading.is_empty() {
                lines.push(format!("{heading}:"));
            }
            let text = s["text"].as_str().unwrap();
            // A fold holds only its indented rows: prose at the margin is
            // read, so a section that folds it away hides it (PR #792).
            if s["reference"] == true {
                let prose = text.lines().find(|l| !l.is_empty() && !l.starts_with(' '));
                assert!(prose.is_none(), "`datum help {name}` folds away {prose:?}");
            }
            lines.extend(text.lines().map(String::from));
        }
        let unblank = |l: &String| !l.trim().is_empty();
        let want: Vec<String> = text.lines().map(String::from).filter(unblank).collect();
        let got: Vec<String> = lines.into_iter().filter(unblank).collect();
        assert_eq!(got, want, "`datum help {name} --json` is not its page");
    }
}

#[test]
fn a_page_as_json_leads_with_its_intro_and_marks_its_reference_sections() {
    let heads = |name: &str| -> Vec<(String, bool)> {
        let page = page_json(name);
        let sections = page["sections"].as_array().unwrap().iter();
        sections
            .map(|s| {
                let heading = s["heading"].as_str().unwrap().to_string();
                (heading, s["reference"].as_bool().unwrap())
            })
            .collect()
    };
    let h = |s: &str, r: bool| (s.to_string(), r);
    let moment = page_json("moment");
    assert_eq!(
        moment["title"],
        "datum moment — a point in time (alias: occur)"
    );
    assert_eq!(page_json("occur"), moment, "its alias opens the page");
    assert!(moment["intro"].as_str().unwrap().starts_with("A moment is"));
    assert_eq!(
        heads("moment"),
        [h("USAGE", true), h("OPTIONS", true), h("OUTPUT", true)]
    );
    // Prose at the margin after USAGE's lines is read, not folded away.
    assert_eq!(
        heads("undo"),
        [h("USAGE", true), h("", false), h("OUTPUT", true)]
    );
    let time = heads("time");
    assert_eq!(time[0], h("OPTIONS", true));
    assert!(time.contains(&h("TIME OF DAY (today)", false)), "{time:?}");
    // `datum help --json` is still the whole command table.
    assert!(render_json().starts_with("[{"));
}

/// A page fitted to a width (da-nt53d): no line wider than it, every word
/// of the page still there in order, and a page that already fits left
/// byte for byte.
#[test]
fn every_page_fits_any_width() {
    let ink = |s: &str| s.split_whitespace().collect::<String>();
    let pages = every_page().into_iter().map(|p| command_help(&p));
    for page in pages.chain([top_level_help()]) {
        let widest = page.lines().map(|l| l.chars().count()).max().unwrap();
        assert_eq!(super::fit(&page, widest), page);
        for width in [1, 5, 20, 30, 40, 43, 60] {
            let fitted = super::fit(&page, width);
            for line in fitted.lines() {
                let most = width.max(16);
                assert!(line.chars().count() <= most, "at {width}: {line:?}");
            }
            assert_eq!(ink(&fitted), ink(&page), "at {width}, a word went");
        }
    }
}

/// A table keeps its columns where it has room for them: each row's
/// description starts where it did, and wraps under itself.
#[test]
fn a_fitted_table_still_lines_up() {
    let page = command_help("logging");
    let fitted = super::fit(&page, 43);
    for (flag, says) in [
        ("-y, --yesterday", "Go back 1"),
        ("-q, --quick", "Go back 5"),
    ] {
        let line = fitted.lines().find(|l| l.contains(flag)).unwrap();
        assert_eq!(line.find(says), Some(24), "{line}");
    }
    let quick = fitted.lines().skip_while(|l| !l.contains("--quick"));
    let under: Vec<&str> = quick
        .skip(1)
        .take_while(|l| l.starts_with(&" ".repeat(24)))
        .collect();
    assert!(
        !under.is_empty(),
        "--quick's description wraps under its column"
    );
}

/// `datum --help tail` is `datum help tail`, as `--man tail` is tail's man
/// page: nothing swaps the command in front of the flag (da-z5vek).
#[test]
fn help_before_a_command_is_that_commands_page() {
    let argv = |w: &[&str]| {
        [&["datum"], w]
            .concat()
            .iter()
            .map(|s| s.to_string())
            .collect::<Vec<_>>()
    };
    for flag in ["--help", "-h"] {
        for page in [&["tail"][..], &["sync", "chain"]] {
            let typed = crate::parse_argv(&argv(&[&[flag], page].concat()));
            let help = crate::parse_argv(&argv(&[&["help"], page].concat()));
            assert_eq!(format!("{typed:?}"), format!("{help:?}"), "{flag} {page:?}");
        }
    }
}

/// Every flag a command's page documents by its long name, the parser takes
/// on that command's line (da-gdhvs: `head`'s page said `-n, --limit`, and
/// the tail parser it runs had no `--limit`). A subcommand's flags are fed
/// after the subcommand. Only "unexpected flag" fails: a missing argument or
/// a bad value means the flag was recognised.
#[test]
fn every_documented_flag_is_the_parsers() {
    use crate::parse::parse_argv;

    let lines = super::COMMANDS.iter().flat_map(|c| {
        std::iter::once((c.name, None, c.flags)).chain(
            c.subcommands
                .iter()
                .map(|s| (c.name, Some(s.name), s.flags)),
        )
    });
    let (mut tried, mut refused) = (0, vec![]);
    for (cmd, sub, flags) in lines {
        for f in flags.iter().filter(|f| !f.long.is_empty()) {
            let long = format!("--{}", f.long);
            let mut argv = vec!["datum", cmd];
            argv.extend(sub);
            argv.push(&long);
            if f.takes_value && !f.value_optional {
                argv.push("1");
            }
            argv.push("x");
            let argv: Vec<String> = argv.iter().map(|s| s.to_string()).collect();
            tried += 1;
            if let Err(e) = parse_argv(&argv) {
                if e.to_string().contains(&format!("unexpected flag: {long}")) {
                    refused.push(argv.join(" "));
                }
            }
        }
    }
    assert!(tried > 200, "only {tried} documented flags tried");
    assert!(
        refused.is_empty(),
        "documented, but the parser refuses: {refused:#?}"
    );
}

#[test]
fn comment_help_names_the_update_it_stands_for() {
    let help = command_help("comment");
    assert!(
        help.contains("shorthand for\n`datum update <id> --strategy append -C looks fine`"),
        "{help}"
    );
    assert!(!help.contains("--strategy <S>"), "{help}");
}

/// The view pages' numeric defaults are the args' own, so the help cannot
/// drift from them again (da-11ob3: nowview's said 15 while it drew 22).
#[test]
fn view_help_defaults_are_the_args_defaults() {
    use crate::cli::{DayviewArgs, NowviewArgs};
    fn said(cmd: &str, flag: &str) -> f64 {
        let help = command_help(cmd);
        let line = help
            .lines()
            .find(|l| l.trim_start().starts_with(flag))
            .unwrap_or_else(|| panic!("{cmd} --help has no {flag}"));
        let n = line.split("default").nth(1).expect(line);
        n.trim_start_matches([':', ' '])
            .trim_end_matches(')')
            .parse()
            .expect(line)
    }
    let (day, now) = (DayviewArgs::default(), NowviewArgs::default());
    assert_eq!(said("dayview", "--time-axis-height"), day.time_axis_height);
    assert_eq!(said("dayview", "--margin"), day.margin);
    assert_eq!(said("nowview", "--time-axis-height"), now.time_axis_height);
    assert_eq!(said("nowview", "--margin"), now.margin);
}

#[test]
fn check_help_names_every_known_checker() {
    // Help's list is written by hand; `--list` prints KNOWN_CHECKERS. `spool`
    // was missing from help for a month (da-uy86p).
    let help = command_help("check");
    let list = help
        .split_once("Known names:\n")
        .and_then(|(_, rest)| rest.split_once("\nOPTIONS:"))
        .expect("check --help has a Known names list")
        .0;
    let named: Vec<&str> = list
        .lines()
        .filter_map(|l| l.strip_prefix(&" ".repeat(19)))
        .filter(|l| !l.starts_with(' '))
        .filter_map(|l| l.split_whitespace().next())
        .collect();
    assert_eq!(named, crate::cli::KNOWN_CHECKERS);
}

/// An entry whose description wraps (a term, then lines indented to its
/// description's column) wraps within 80 columns, so no line of it runs
/// past its neighbors (da-ac3s4). A one-line row is a table's, and free.
#[test]
fn every_wrapped_entry_fits_80_columns() {
    let indent = |l: &str| l.len() - l.trim_start().len();
    // Where a row's description starts: past the first gap of two spaces.
    let column = |l: &str| {
        let t = l.trim_start();
        t.find("  ")
            .map(|g| indent(l) + g + t[g..].len() - t[g..].trim_start().len())
    };
    let (mut wrapped, mut wide) = (0, Vec::new());
    for name in every_page() {
        let page = command_help(&name);
        let lines: Vec<&str> = page.lines().collect();
        let mut i = 0;
        while i < lines.len() {
            let Some(col) = column(lines[i]) else {
                i += 1;
                continue;
            };
            let mut j = i + 1;
            while j < lines.len() && !lines[j].trim().is_empty() && indent(lines[j]) == col {
                j += 1;
            }
            if j > i + 1 {
                wrapped += 1;
                let over = lines[i..j].iter().filter(|l| l.chars().count() > 80);
                wide.extend(over.map(|l| format!("`datum help {name}`: {l}")));
            }
            i = j;
        }
    }
    assert!(wrapped > 100, "only {wrapped} wrapped entries found");
    assert!(wide.is_empty(), "past 80 columns:\n{}", wide.join("\n"));
}

/// `help --json` lists the commands `datum --help` does, in its order, under
/// its headings, each with every flag its usage names (da_4il7f19w).
#[test]
fn json_lists_what_the_top_level_page_lists() {
    let table: serde_json::Value = serde_json::from_str(&render_json()).unwrap();
    let (mut rows, mut heading) = (Vec::new(), "");
    for c in table.as_array().unwrap() {
        let category = c["category"].as_str().unwrap();
        if category != heading {
            heading = category;
            rows.push(format!("{heading}:"));
        }
        rows.push(format!(
            "{} {}",
            c["name"].as_str().unwrap(),
            c["summary"].as_str().unwrap()
        ));
        let subs = c["subcommands"].as_array().unwrap();
        // A parent's usage lines are its subcommands'.
        let pages = if subs.is_empty() {
            vec![c]
        } else {
            subs.iter().collect()
        };
        for page in pages {
            let options = page["options"].as_array().unwrap();
            for u in page["usage"].as_array().unwrap() {
                for flag in usage_flags(&[u.as_str().unwrap()]) {
                    let name = flag.trim_start_matches('-');
                    let named = |o: &serde_json::Value| o["long"] == name || o["short"] == name;
                    assert!(
                        options.iter().any(named),
                        "{} leaves out {flag}",
                        page["name"]
                    );
                }
            }
        }
    }
    let page = top_level_help();
    let listed: Vec<String> = page
        .lines()
        .skip_while(|l| *l != "LOGGING:")
        .take_while(|l| *l != "GLOBAL OPTIONS:")
        .filter(|l| !l.is_empty())
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect();
    assert_eq!(rows, listed);
}

/// Every flag a usage line names is said on its page and in the palette
/// (da_epnc4u2t), in a row or in a sentence of its prose: `datum sync`'s and
/// `db`'s pages say most of theirs so. Not on the page itself: a log command's,
/// which are in `datum help logging`, and `[-y / -q / -d / -t / -z]`, which are
/// in `datum help time`.
#[test]
fn every_usage_flag_is_said() {
    let mut bare = Vec::new();
    let table: serde_json::Value = serde_json::from_str(&render_json()).unwrap();
    for c in table.as_array().unwrap() {
        for p in std::iter::once(c).chain(c["subcommands"].as_array().unwrap()) {
            for o in p["options"].as_array().unwrap() {
                if o["help"] == "" {
                    bare.push(format!("palette, {} {}: {o}", c["name"], p["name"]));
                }
            }
        }
    }
    for c in super::COMMANDS.iter().filter(|c| c.shared_flags.is_none()) {
        for o in super::options(&[], &command_help(c.name), c.usage, "") {
            let time = o.long.is_empty() && matches!(o.short, Some('y' | 'q' | 'd' | 't' | 'z'));
            if o.help.is_empty() && !time {
                bare.push(format!("datum help {}: {o:?}", c.name));
            }
        }
    }
    assert!(bare.is_empty(), "no word of:\n{}", bare.join("\n"));
}
