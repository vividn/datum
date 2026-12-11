# daydumb: a guide for contributors and coding agents

## What this is

**daydumb** is a personal life-data tracker. The CLI command is `datum`.
Inspired by https://github.com/vividn/datum (a 10-year personal project by the author).

Core purpose: let users manually log data about their own lives and review it as visualized timelines and statistics. The act of logging forces mindfulness. The visualization is "data as art."

## Repo layout

```
crates/
  datum-core/         # Rust library: data model, SQLite, field specs
  datum-parse/        # Pure: argv + time parsing, verb truth table, entry identity
  datum-cli/          # `datum` binary: clap CLI, commands, output formatting
  datum-commands/     # Command-layer crate: typed + string APIs, dispatched by datum-cli
  datum-layout/       # Pure: dayview/nowview geometry + SVG render
  datum-parity/       # Cross-runtime parity tests against the original datum (vividn/datum, TypeScript)
  datum-sync/         # Easy Sync natively: the wire crate over `Db`, `sync run`, the QR
  datum-sync-wire/    # Easy Sync's session protocol and iroh endpoint over a `Store` trait; also wasm32-unknown-unknown (datum.day's sync worker)
  datum-test-util/    # Shared harness for tests that mutate process-global state (env vars, TZ)
web/            # SvelteKit PWA: static, the real CLI as WASI on OPFS, offline-capable
                # its conventions — the seam, the beat, the panes, the tests: docs/web-conventions.md
```

(Flutter/Android/Wear OS clients are planned but the directories don't
exist yet; legacy datum migration logic lives in
`crates/datum-core/src/migrations/` and `commands/db/import.rs`, not
a top-level `migrations/` folder.)

## Core principles (never violate these)

1. **CLI startup must be near-instantaneous** — the original datum (Node.js) took ~1s which is unacceptable. Rust gives us <5ms. Never add synchronous overhead to the hot path (logging an entry).
2. **Local first** — all data stored on device. Network only for sync.
3. **End-to-end sync** — copies sync peer to peer (Easy Sync, over iroh), and a relay only forwards traffic it cannot read. Never put decryption logic on a relay.
4. **Flexible data model** — both freeform and schema-defined data must work without friction.
5. **American spelling** in everything that lands in the repo: user-facing text, docs, help, error messages, commit messages, new code and comments — color, center, gray, behavior, practice (verb and noun), license (noun), canceled, organize, recognize, favorite (vividn, 2026-10-22). Input stays tolerant: `--colour` is read as `--color`, and `grey` is a color name.

## Vocabulary

datum's data words, defined here and in `docs/concepts.md` (one table, kept the same in both), and
nowhere else. They hold in what a person reads (the interface, docs, the tutorial, what is drawn) and
in the code, its comments and how we talk about it (vividn, 2026-11-04: «Particuarly in user facing
things--interface, docs, tutorial, renders--but also in the data structures, codebase, comments and how
we talk to each other»). Code that has not moved to a word yet says the old one until its sweep lands.

| concept | the word | command | echo | old words (kept as aliases where typed) |
|---|---|---|---|---|
| what a field's entries are | **field kind** | `setup <field> --kind <k>`, `--as <k>` | | shape, verb, `--verb` |
| a point in time | **moment** | `moment` | MOMENT | occur, occurrence, point |
| a state turned on or off | **on/off** | `on`, `off` | ON/OFF | start, end, stop, state |
| a stretch with a length | **period** | none: `on <field> <length>` makes one | PERIOD | block, span |
| one state among several | **change** | `change` | CHANGE | switch, states |
| an untimed, keyed entry | **record** | `record` | RECORD | add, card |
| a value for a whole day | **all day** | `allday` | ALLDAY | |
| untimed data on a timed field, not a field kind | **remark** | `remark` | REMARK | note |
| what an entry holds: a field's state, a moment's quantity | **state** | | | value |
| one written row of data | **entry** | | | record (noun), row, doc |
| writing one | **log** | | | record (verb), write, enter |

The command you type is the word the echo prints; a period alone has no command of its own.
A full-day entry (`-D`, a date and no clock) echoes ALLDAY whatever its kind, and a run of whole
days (`-D 3d`) PERIOD. An entry logged after now echoes FUTURE, whatever its kind (da-85b0d).
The old words still run, as aliases (`occur`, `start`, `stop`, `end`, `switch`, `add`, `card`, `note`,
`--verb`), and a spec still stores `occur`, `start`, `switch` or `add`, shown as its kind, until the
data moves (da-gpz6m).
An update's before-and-after is its **diff**, in its echo and in `--show json`, since `change` is
a command. A command waiting for its field, in datum.day's bar, is a **pending command**.

In code a field kind is `FieldKind`, never a bare `kind`: a layout's `kind` is a widget's. A remark is
no field kind: it adds untimed data to a field that is otherwise timed. Every other «verb» goes too.

## Data model fundamentals

### Entry fields
- `id` (`hid`): internal, prefix-addressable, sortable. **Primary key and the durable identity, local and cross-device** — sync merges key on it and never rewrite it.
- `slug`: `field:2024-03-16T09:15Z` (human reference, datum-compatible). Derived from field + at, so `retime` rewrites it — **mutable, not an identity**.
- `content_hash`: SHA-256 dedup key
- `field`: what is being tracked (e.g. "coffee", "mood", "project", "word")
- `verb`: the STORED classification, derived from state + dur — `point` | `switch` | `block` | `block-switch` | `point-switch` (`crates/datum-parse/src/verb.rs`). The words a person types — `moment` (its alias `occur`), `start`, `stop`/`end`, `switch`, `note`, `add` — are the COMMANDS; they set the state and the duration the verb is derived from.
- `state`: the primary JSON value (the state for a switch, the quantity for a moment). **There is no `value` field** — `state` is the canonical name, and a `value` appearing in new code is a bug, not a synonym.
- `following_state`: the trailing-edge state of a switch-style verb; meaningful only alongside a `dur`.
- `data`: arbitrarily nested JSON. (Not `extra_data`.) Nothing infers a unit: `weight=75.2kg` stores the string `"75.2kg"`.
  `update` replaces its top-level keys; `merge` is datum's: a key both hold collects both values
  into one list without duplicates (`item=apple`, `merge … item=pear` → `["apple","pear"]`).
  The deep merge where the new value wins is `update --strategy preferNew` (da-scdm3).
  `key+=x` / `key-=x` (or a slot `-k key+`) add to a key's list and take out of it (da-p9gf5):
  beside `key=` on the line, that value; otherwise the field's record where the entry lands,
  the value read kept as `extra_metadata.asserted_base`. `datum check keys` replays the history
  as an add-wins set (a removal takes out only the adds its create op's `deps` saw, `record.rs`),
  and `--fix` writes its value as a note on the field.
  A value may copy from that record where the entry lands (da-3se7a): `was=%::title%`, `%::%` the
  key's own (`blocked_by=%::% blocked_by+=x`), the plain value stored, never the template;
  a key the record lacks refuses unless `%?::key%`.
  datum has no units anywhere, in specs, subfields or entries.
  The only planned form is a typed value (`u://`/`unit://`), not built.
- `at` + `dur`: the one instant and the span it covers — see the time model below. There are no `time_start` / `time_end` columns.
- the zone travels with the time (`at_tz`): an IANA name, e.g. "America/Chicago"
- What a person types and reads calls the time `at` (da-o5bww): `at=` and `at_uncertainty=` on a line (`occur_time=` still read), `%at%` in a template (`%occur_time%` and `%occurTime%` still read), `at`, `at_tz`, `at_offset` and `at_uncertainty` in `get`, `edit`, `history`, `why` and `conflicts`. The column, the Rust names, a backup's lines and new ops say it too (da-95avu, schema 76, a sync floor): an op signed before says `occur_time`, and `Op::parse` reads it as `at`, as a spooled line and an old snapshot or backup are read. `entries` keeps `occur_time`, `occur_time_offset`, `occur_time_tz` and `occur_time_uncertainty` as untyped virtual columns, the one named exception, because a kit view's SQL is an entry in a signed op and so can never be rewritten; nothing in datum reads them. So `at` is no data key: refused on a new write, and one already held (an import, another copy) is named by `datum check` (`reserved_data_key`) and `db v2import`, and kept.
- `create_time` / `modify_time` / `client_id`

### Time model
All four combinations are valid as INPUT:
- `time_start` only — open/ongoing event
- `time_start` + `time_end` — complete block, dur derived
- `time_start` + a duration — end derived
- `time_end` + a duration — start derived

What the row actually stores is `at` + `dur`, and `at` is
the block's END: the duration is the span that PRECEDES it (matching the original datum's `durationBlocks` view). So a `(start, end)`
pair lands as `at = end`, and a bare `start` with no end — an
open block — is the one shape whose `at` is its leading edge,
because it has no other instant to store.

### `stats`' per-day cache
`stats` reads a window's whole closed days from `stats_cache` (one row per
field, local day and state) and computes only its partial edges and today
live (`commands/stats/cache.rs`), so all time costs what a day does. A
field's periods line stays one read of the year it reaches back, which is
cheaper than its nine windows' cached days and edges; the cache serves a
field's window only when it starts before that year. It is
local and derived: never synced, wiped when its stamp (`_meta`
`stats_cache`: version, host zone, schema version) differs, refilled from
the first day a write reached. Triggers on `entries` record that day for
every write path, and a row that changes the database's zone forgets every
field from it, since it moves their midnights. The tables, triggers and the
index they read are `db/stats_cache.sql`, laid down by the v55→v56 migration
and after `schema.sql` at every open; a later migration that drops or
rebuilds an `entries` column they name must drop them first. An open lays
that DDL, every file in `EVERY_OPEN_SQL` (`db/mod.rs`), only where `_meta` `laid`
does not say this build laid it on this schema with the schema objects now there,
so a migration or a dropped trigger is laid again by the next open (da-4qq8v). A span's seconds are `floor(end) − floor(start)`, which adds up
exactly across midnights. `datum check stats` recomputes cached days and says how many: from scratch a
random sample, then only the days around the rows written since its last run and those it found differing
(da-6jzmr), so a check with nothing written recomputes none.

`stats a,b` is a row per field and the pooled rows (`compute_pooled`, da-oqpsp,
vividn, 2026-11-01: «each of the intersections independently, plus the union»):
a row for each combination that ran together, the time all of it ran whatever else
did too, so `a & b` holds `a & b & c`'s, then the union, «any of these», with the
sum beside it and the counts added. No per-state ratio, since one field's state is
not another's. It reads each named field's history whole: the cache holds totals,
with no spans to cut. A sweep gives the set running in each stretch, so only the
subsets of a set that ran cost anything, up to 16 fields at once (`MOST_AT_ONCE`).

### `dayview --digests` keeps what it hashed
datum.day's day strip checks the days on screen after every write by
`dayview --data-layer --digests` (da-efxk5). A past day's data layer is hashed
once and kept (`dayview_kept`, keyed by the build, the host zone and the day's
flags), and a check answers each day no write has reached since from it,
drawing nothing and writing nothing (da-7z5i9). Triggers on `entries` and
`integrity_warnings` mark each write's field and earliest instant, its leading
edge, in `dayview_kept_dirty` (`db/dayview_kept.sql`, in `EVERY_OPEN_SQL`). A
write reaches a day when that edge is at or before the day's end, or, for a
field whose block runs past the day's midnight, before the row that ends it
(`data-to`; two days on where none has yet); a zone change two days on; a spec
every day. The check that keeps a day writes, which datum.day hears as a
change. A `--digests` or `--pictures` run prints those keys alone: the strip's
geometry is a run of its own. Local and derived, never synced, gone with a
purge.

### `check` keeps what it found
`datum check` keeps each checker's findings and the change it read through
(`check_kept`), and triggers on `entries` and `ops` name every row a write
touches, with its field and time, old and new (`check_changes`, both in
`db/check_kept.sql`, the v73→v74 migration, laid at every open too). So a second run reads again only
the rows a checker found and those changed since (`commands/check/kept.rs`,
da-3zq6g): `integrity` each changed field from where its state before the
change began (`repeats_from`, da-rryi4), `tz`'s neighbors the stretches
around what changed, `sync` the rows and the rows they supersede. From
scratch, `integrity` reads the walk's rows, not the table again. SQLite's
`integrity_check`, which reads every page and every index against its table and
grows with the file, is `check db`'s (`check/db.rs`, da-gscd8): bare `datum check`
runs it last, after every other checker, each saying on a terminal's stderr as it
starts (`Progress`, never on a pipe). An index missing rows, which `quick_check`
cannot see and a query reading through it skips, is `db_index`, and `--fix` runs
`REINDEX` on it (da-8gztv). Each backup step, on a timer, runs the cheaper
`quick_check` first, writing no backup of a file it finds malformed; the last
result of either, in `_meta` `check_db`, is what `datum db info` shows.
A field's changed spec reads that field's rows again; a template's spec, a
kit, a chain record, another schema or id delimiter, or `--fix` runs from
scratch, and a checker's changed rule runs that checker's (`RULES` in
`kept.rs`, not the build, so an upgrade that changes no checker reads nothing
again; `the_rules_are_fingerprinted` fails on a change to a checker's code
until its rule is bumped or the change recorded as none, da-v2jay). So does a mark another stamp's prune passed (da-tuhig), or the log's cap (da-4a3cv): a trigger holds
`check_changes` to 32,768 rows and a chunk with no check ever run, about where
reading the log costs what reading everything does. Local and derived, never synced; a migration
that rebuilds `entries` or `ops` drops the triggers, and the next open lays
them again. `check_second_run.rs` holds a second run to reading no table
whole. Alone, `datum check` sums each checker up (its findings where five or
fewer); `datum check <name>` lists every one, `tz` with the entries around
each. `entries` names the base battery. Its checkers are this copy's own:
sync's is `datum sync check [--fix]` (below), which bare `check` does not run
(da-pxxbs; vividn, 2026-12-01: «"check" should be local checks only»).

### A command costs the same however many fields there are
A command reads the specs of the fields it shows and no others: a renderer
gets `registry_of` / `registry_for` its entries (`commands/helpers.rs`), and
`Db::load_registry`, which parses every spec, is for the commands that list
every field. The word a command starts with is looked up by name: a field's
own word is its spec's, read by the field's name, and a state's word is read
through `spec_states` (`db/spec_states.sql`), each listed state by the `spec`
row listing it, kept by triggers on `entries` like the stats cache, local and
derived; no spec stores an alias list (da-oklbf), and `<field>e` is no word
unless the person's alias makes it. A migration that rebuilds `entries`
refills it (`fill_spec_states`), and `datum check aliases` says so where one
did not, `--fix` refilling it (da-ppkv6). `state_read_scaling.rs` holds both to it in VM
steps (da-ulu8f).
A state two fields list changes the one whose spec was created first, by the
spec row's `create_time` and then its hid, which every copy holds alike, never
by rowid, which is the copy's own; a time no one can read goes last. A spec
writers alone created counts as set up no earlier than the writer's admission
(`set_up_floors` in `db/sync/writer.rs`), since a writer dates its create, its
HLC too, as it likes; and a writer's edit of another's entry that changes its
`create_time` is refused. A spec's `takes_words` (`setup F --take-word S`)
gives S to that field instead, and a writer's op changing it is refused
(`retakes`; da-wsvvv; vividn, 2026-12-02: «changing it is a member's act, never
a co-writer's»). Left by design: a writer may still date its spec anywhere
after its admission, so a member's spec set up between the two can lose the
word to it; `datum check aliases` lists every shared word, and a member's
`--take-word` gives it back.
A spec may be on a field TEMPLATE (`setup 'issue__%hid:8%' …`, a kit's
`[[field]]`, da-38obu): it covers every field whose name parses against it
(`datum_parse::field_template`; `%hid:8%` is eight characters of `[0-9a-z]`),
which then gets no spec row at its first log. A covered field's own spec
stores only the keys it sets differently, and they override the template's
key by key (`setup F` names the template and them). The longer literal text
wins between two templates, and `setup` refuses one tying another. The
templates are read by their own index, `entries_spec_templates`.
A template's `auto_setup = false` (`setup T --auto-setup false`, a kit's key)
refuses a log naming a field it covers that has no entries and no spec of its
own, unless the line says `--setup` (da-j04cq): a template covering the name
is not the field existing. Only a template takes the key.
The database's own `auto_setup` (`datum db config auto_setup false`, da-w6pp2)
does the same for every field, and a template's key, `true` or `false`, wins
over it for the fields it covers. It is an entry, `setting:auto_setup` of the
meta field `setting` (`db/definition.rs`), so every copy of the db is strict
(vividn, 2026-10-26: «yes it should sync»).

### The `timezone` field
A field named `timezone` is reserved in every database, with no kit and no
install (da-yw6o2, `datum_core::timezone_field`): an ordinary switch, not in
`META_FIELDS`, whose word `timezone` is `switch timezone` whatever an alias or a
spec says, and which `auto_setup = false` does not close. A state is an IANA zone
(`iana_zone`, `-z`'s parser, no fixed offset) or `IGNORED`; another is refused
offering the nearest real ones, on a log and on an `update` or `edit` that
changes the state. A row from before the rule (a v2 import) stays as it is, and `check tz`
says `timezone_state_not_a_zone`. Its own entry is in the zone it names, the line
saying `field=timezone` or `_` or not: `-t` and a fall-back night's question read
that zone's clock, a `-z` naming another is refused, on `retime` too, and an offset
on `-t` keeps its instant in the zone named, as a new time from `retime`, `update`
or `edit` does (da-h8k9q). It changes no
other entry. Its band defaults to very thin at the top of the day, over every
lane, in dayview and nowview alike (`PresentationSpec::resolve_position`), until
its spec places it; `fields` hides it `IGNORED` as any field, says `never_false`,
so its picker draws no `end`, and says the `zone` it holds, which datum.day's Settings place's «Track timezone» (the gear's «Settings») reads: opt in, a click
logs the device's zone, the next logs `IGNORED`.

Where it holds a zone, an entry is in the field's zone at its instant, past or
present (da-mvt5i): `-yy -t 8` two days ago in Lisbon is 8:00 in Lisbon. `-z` and
an offset win, and the entries around it decide where the field claims nothing.
A reader's flags are read the same (`lived_zone`, da-s3773): `tail` (and `head`),
`nowview` and `stats` (da-x0w1k) name the instant `occur` would log at, so `tail
-yyyt 3` stops at 3:00 of the zone that day was lived in, and `stats -yyyt 3`
starts there.
Which zone depends on the instant it gives, so each stretch reads the flags, and
an `at=` key on them (da-87wvg), in its own zone
(`Declared::reading_itself`, `commands/follow_zone.rs`); the hour
a move west repeats goes to the stretch being begun, and an hour a move east
skipped keeps the clock typed, in the zone held at its reading in the host's,
which `check tz` names.

A log at about now (15 minutes) on a device in another zone, by name and a tzdb
spelling being the zone (`same_zone`), moves the field by `datum db config
timezone_follow`: `ask`, the default, a question through `commands/question.rs`,
or `auto`, the switch logged with no question, its echo beside the entry's. Yes
logs the device's zone, which the entry takes. No keeps the stored zone and is
kept in `_meta` `zone_declined` for this pair until the two agree or another
pair comes. Only a person moves it, a terminal or the page: a pipe's stdin is
the script's, so nothing reads it, prompts or logs, under `auto` too. A multi
line's sides write together and do not ask. A dry run asks and writes nothing:
`auto` says the switch on stderr and previews the entry in the device's zone,
`ask` previews it in the stored one (da-8vwd6). datum.day asks as it loads too
(hidden `follow-zone`, `followZone` in `engine.ts`).

`datum check tz` warns, `tz_off_declared`, of an entry whose zone is not the one
the field holds at its instant (da-wpgrm). It compares names: Berlin and Paris
differ, though their rules agree, and a spelling is one zone (`same_zone`, tzdb's
sections of old names for one place, so `Asia/Calcutta` is `Asia/Kolkata` while
`Europe/Stockholm`, merged with Berlin for sharing its clock, is not Berlin).
Where the field holds no zone it claims nothing. A changed `timezone` row makes
`tz`'s next run read every entry, as it reaches rows that did not change.
`--fix` relabels each to that zone, its offset the zone's at the instant, which
stays (da-0phyk): a retime stating the zone, so it syncs and the check is one
`undo`. It leaves `tz`'s other findings: which of an offset and its zone is
right is a person's call, a name nothing resolves gives nothing to relabel to,
and the neighbours declare nothing.

### The spool: a write is never lost to the lock
A command that changes entries (every one but sync's, `db`'s, `config`'s and
`kit`'s, whose indices are DDL no op carries)
and can't take the write lock in 750 ms — a migration, a long sync apply,
another command holds it — runs unchanged on a SNAPSHOT of the database in
memory (`db/spool.rs`, da-9q3fr), with the changes already queued landed in
it first. It prints what it would write with QUEUED as the action word, and
the ops it signed, its resolved effect (the entry a log makes, which entry an
undo takes back, a retime's new time), go as one fsynced JSON line to
`<db>.spool` before it exits 0. A command that may ask its person (`edit`,
an `update` or `retime` of `_LAST` by default) runs on the snapshot from the
start, whatever the lock, and its line lands at once when it can: what the
person answered is about the entry they saw, and nothing is run twice. The
next command that opens the database,
and a sync daemon's tick, land the lines in order, one transaction each:
every op signed again as this copy's next with the `deps` it was made with,
so a change that landed meanwhile meets it under the fold's conflict rules
as a late op from another copy would, and an undo or redo moves the undo
stack as it did on the snapshot. `_meta` `spool_drained` names the last
line committed, so a drain run twice writes nothing more. A REPL line
spools as a command does. A line that fails to land for any reason but the
lock holds every later one behind it: `datum check spool` (in the default
battery, and `sync status`) names it an error, with when it was queued and
why, and `--fix` sets it aside to `<db>.spool.rejected` (da-3j6g7). A line
that does not read never blocks one after it (da-29om3): a torn last line
(a crash mid-append) is set aside to `<db>.spool.torn`, any other to
`<db>.spool.rejected`, with a warning, and an append starts on a fresh line
(so a torn line an append has followed is no longer last: `.rejected`).
Native only: the browser's database is one process's at a time.

### A reader writes nothing
A command `reads()` names (`crates/datum-cli/src/lib.rs`), run by a process
that cannot write the database or its directory, opens it read-only
(`Db::open_to_read`, da-uxfj3): no migration, so a schema other than this
datum's is refused naming both; no spool drain or spool lock; `stats` computes
every day live and stores none; nothing is made beside the file. A writer's
`-wal` and `-shm` both there and readable, it reads through them; one alone is
waited out for 100 ms, a writer opening or closing the file (da-tmahu), and then,
or either unreadable, is refused as the writer's. Neither there, it opens
`immutable`, and a change to the file's length or mtime while it read fails the
command (`Db::changed_while_read`) and ends a watch: the output streamed, so it
is reported rather than read again. The owner's reads open as a write does.

## CLI conventions

### Time flags (datum-compatible)
- `-y` / `-yy` / `-yyy` = 1/2/3 days ago (stackable)
- `-q` / `-qq` / `-qqqq` = 5/10/20 min ago (stackable, 5 min each)
- `-d -1` = yesterday, `-d +1` = tomorrow (day offset)
- `-t -8` = 8 min ago, `-t +5` = 5 min ahead (minute offset)
- `-t 1513` = 15:13 today, `-t 9:15am` = natural time
- `-d yesterday` / `today` / `tomorrow`; `-d sunday` = the most recent
  Sunday, `-d sunday+` = the coming one (trailing `+`/`-` forces the
  direction, and applies to `apr29`-style dates too)
- `-t` accepts anything `-d` does — day words, weekdays, `2024-03-16` —
  so a caller holding "either a time or a date" needs only one flag
- `-t` also takes any date it accepts, then any time of day it accepts,
  joined by a space or `T` (`'2026-09-28 10:00'`, `'yesterday 10am'`,
  `2026-09-28T10`), and ISO with an offset (`…T10:00+02:00`).
  `datum help time` lists every form, and a test parses each example on it
- the flags compose in one order however they are typed, v2's: `-t` (a
  clock, then its `±N`), `-q`, `-d`, `-y`. So `-t 10:15 -q` is 10:10,
  `-d 2010-09-01 -y` is August 31, and `-d` names the day whatever a shift
  crossed. One composer for every command, `TimeBuilder`, which
  `TimeArgs::builder` reads the flags into; a clock a DST night skipped comes
  out at the change, one it repeated at its first reading
  (`crates/datum-parse/tests/time_flag_grid.rs`)
- a relative time (`-q`, `-t ±N`) beside a named day (`-d` of any form, `-y`,
  a `-t` that names one) needs a clock, and without one is refused wherever
  the anchor is now (`TimeBuilder::shift_needs_clock`): shift then day and
  day then shift part at midnight and at DST. `-y -t 18:30 -t -6` is 18:24
  yesterday. `retime`'s flags read from now as a log's do; its positional T,
  and its flags under `-r`, anchor on the entry's own time, a clock, and take
  them (da-1f9d5).
  A relative `at=` on a log is one more `-t ±N` to the rule
  (`-y at=-6` is refused), and `-D` wins over the key as over `-t`
  (`-D at=18:30` is the whole day); on `update` its anchor is the
  entry's time
- with no `-z`, a log at a past instant is placed as if `-z` named the zone
  the entries around it agree on (`agreed_zone`: most of the three nearest on
  each side, the same zone on both, so a move names nothing) where that is not
  the host's; the log says so in one line and the entry carries
  `extra_metadata.tz_from = "neighbours"` (da-h8dvi). An `at=` key is one
  more `-t` to it, and to the `timezone` field's zone, beside `-T` too
  (da-htxn7). An offset on `-t` is believed. `datum check tz` warns of the converse, `tz_off_neighbours`: a run
  of one or two entries whose neighbours agree on another zone, or whose run
  just before and those after do (a row just after a move, da-rtbzh) — a spike,
  where a move is a step — only where the `timezone` field holds no zone,
  `tz_off_declared` saying what is off where it holds one (da-oljxo)
- `TZ` is read as chrono reads it (`host_iana_tz_name`, da-4nsb5): a tzdb name or a tzfile's path
  is the zone; a POSIX form no name spells (`UTC-5`, POSIX's sign, so +05:00; `<+22>-22`; a rule with
  its dates) is its offset now, fixed, with no zone name; empty is UTC. One that cannot be read
  takes the host's zone and says so once on stderr, and the log goes on
- a log whose flags name a wall time a fall-back night repeats (`-d
  2026-10-25 -t 02:30` in Europe/Berlin) asks which (da-6i7l1): a terminal
  lists both full spellings, `-t 2026-10-25T02:30:00+02:00` and `…+01:00`,
  and stores the one picked; datum.day asks with a button each, and a pipe
  with no answer is unanswered (exit 12) naming both, nothing written (see
  «A command asks one way» below). The
  answer is `TimeArgs::later`, which every build of the line reads. A
  `retime` is asked the same of the time it builds from the first entry it
  makes one of, before it writes, and the answer is every entry's
  (da-z3fzv). A `*_time` key's value (`at=`, `wake_time=`, a pair's `start_time=`)
  on a log or an `update` is asked about the same way, spelled as the key
  (da-job98): the data coercion refuses it with `ParseError::RepeatedTime`
  unless `DataArgs::later` answers its key, and `log_core::asking` asks and
  parses again; a line naming two is two questions, which the page answers
  in order on one stdin. `reparse` answers each with the reading the row
  holds, the first where it holds neither (da-1ppce)
- a duration is a trailing positional (`datum end work 30m`) or `dur=30m`
  (`1:30`, `2h`, ISO `PT30M` all work). It says how long the thing LASTED,
  so the block ENDS at the entry's time and the span precedes it —
  `datum start posture 4` means posture was happening for the past four
  minutes, and `-t 1400` with `30m` is 13:30–14:00 (the original
  datum's `durationBlocks` view). There is no `--dur` flag. It was
  removed because the three spellings disagreed about which side of
  `-t` the block fell on; `crates/datum-cli/tests/dur_flag_removed.rs`
  keeps it gone, and the two survivors now agree with the reference.
  A `+` runs it forward instead (`-t 10:00 dur=+5` is 10:00–10:05, the
  row `start_time=10:00 dur=5` writes; with no `-t`, from now), refused
  beside `end_time=` or `-T` (da-1ekos)
  A full-day time (`-y`, `-d`, `-D`, a `-t` naming a day) takes a duration
  in whole days alone (`outside -D 3d`); `start walk -y 13:00`, `24h` or
  `1d2h` is refused saying so (da-s6ech)
- `-l V` / `--last-state V` records the state being left
  (`user_asserted_last_state`, `tail -A`; `datum check` flags a mismatch).
  `-L V` / `--ensure-last-state V` is the claim: nothing is written, exit
  non-zero naming the state found, unless the field holds V just before the
  entry and nothing has changed it since — read in the insert's own
  transaction, so of racing claims on one database one lands, and never
  spooled. Two synced copies can each grant one (da-ovnf9). v2's `-L`
  recorded: record with `-l`
- `start_time=` / `end_time=` on `add`/`note`/`start`/`switch`/`moment` are
  lifted onto `at`/`dur`, parsed exactly as `-t` is: the
  pair is the block between them, `start_time=S` + a duration ends at
  `S + dur`, `end_time=E` alone on `start` becomes `end -t E` (on `switch
  STATE`, `end -t E -l=STATE`). Never combined with `-t`; nothing of the
  keys stays in `data`

### The command comes first
- A line is `datum <command> <field> …`: `datum switch mood happy`. There is
  no other order and no swap; a word that is not a command is an alias or
  an error (`datum zzz tail` is «unknown subcommand: 'zzz'»).
- A field's own word is its ALIAS (`mood` → `switch mood`, made by its
  spec), so `datum mood happy` logs and `datum mood tail` is that alias's
  line given the word `tail`, never `datum tail mood`.
- Trailing verbs, v2's `changeDatumCommand` (`dataArgs.ts`): on a log line,
  `moment` (`occur`) / `start` / `end` (`stop`) / `switch` in the `dur=` slot, or
  leading the words no slot or remainder takes, change the command and the
  words after it are read again as the new command's. So with `bed` →
  `start sleep`, `datum bed end` ends sleep; `datum moment coffee start`
  starts coffee; `datum mood happy end` ends mood with `-l happy`. A
  remainder keeps the word as text (`datum note jot the end of it`).
  `handle_log_data_args` in `datum-parse`'s `input/data_args`, the alias
  walk in `alias/regions.rs`, and `change_command` in `log_core.rs` (da-z5vek)
- Trailing commands: after an alias, any other command in the same place
  runs on the alias's fields, its state the filter where the command takes
  one, the rest of its data ignored (`command_side` in `alias/regions.rs`,
  da-90pv8). Slots fill first, so a state wins: with `envi` → `switch
  environment` and `outside` → `envi outside`, `datum envi tail` switches to
  «tail», `datum outside tail` is `tail environment:outside`, `datum envi .
  tail` is `tail environment`. `.` takes a slot's default (a switch's state
  true, a start's dur none), and `...` is a `.` for every slot left
  (`datum practice ... tail`); a dur slot is the exception, no command
  reading as a length (`datum bed tail`). A command on an entry (`get`,
  `history`, `why`, `edit`, `update`, `comment`, `merge`, `rekey`,
  `retime`, `delete`: `ENTRY_COMMANDS`) takes the last entry the word
  selects, `datum outside retime` being `retime environment:outside:_` and
  `coffee get` `get coffee:_` (da-sr76g, da-rv0t0). `update` and `merge`
  read their bare words by the field's own line (`by_layout` in
  `update_core.rs`): `datum outside update inside 4` is `state=inside
  dur=4` on that entry. `datum help alias` says it.

### An array of fields is one atomic command
`moment a,b`, `start`, `stop`, `switch` and `flag` (each by any of its names) take
an array where a field goes (da-p2ro6, `datum_parse::alias::array`). It is that
line's batch, `moment a , moment b` with the rest of the line on each, made once
the regions are flat, so an alias's body or fill may hold one. One instant, one
undo and redo, all or none, a failure naming its field. A fall-back night's `-t`
is asked once. `a,a` is one entry; `switch a,b x,y` gives both `[x,y]`; `a,` and
`a,,b` are refused, so `moment a, b` logs nothing. A name is its alias's field
when the alias names only a field: a bare word, its own word, or this command and
a field; any other alias is a whole command, refused. A bare word bound to a
different key on each field, or to none on a moment, is refused naming them. In
an array, a `stop` with no duration of a field not running is a failure, though
alone it writes. `-u` is refused; `note`, `add` and `setup` take one field.

### `undo` and `revert`
`undo` is the whole last command, always, and `redo` puts it back: an editor's
stack, neither taking a name (da-k5vg1, `commands/undo.rs`, vividn, 2026-11-01). The
naming is `revert`'s, a command like any other: it goes on the stack, so a bare
`undo` takes it back, and it drops what was undone. `revert <hid>[,…]` steps each
entry back to its previous state (`--to-version N` to one of `datum history`'s), so a
second revert puts back what the first took. `revert <field>[,…]` takes back the last
command on the field that is no revert, as far as it wrote the field and its spec, so
a second goes on to the one before (each says what it took on its own action,
`undo_actions.took`, read only while that revert stands); a field with nothing to take
back is named and nothing changes. A whole hid is its entry; a field wins over a hid or slug it only
starts, as in `get`. The action word says what happened, not which command ran: UNDONE
where the document is deleted outright, REVERT for any other change, a restored delete
among them.

### A field name may be the start of one
A name that is no field but starts exactly one names that one, after alias
expansion (da-tldkb, `datum help names`): `datum tail envi` reads
`environment`; one starting several is refused, naming them. Reads resolve
always (`resolve_read_fields` in `cmd.rs`); a write, once `-F` has built
the name, only where it could not create it anyway, which `creation_closed_by`
in `log_core.rs` answers (`Db::creation_closer`: a template with
`auto_setup = false` covering the name, or its literal head `issue__` starting
it, or the database's `auto_setup = false`; no `--setup`), so `moment envi` in an open db still makes `envi`. In an entry's place (`get x`, `get x::state`) a field
wins over a hid, and no field is named as a hid, nor a hid drawn as a field.
A name of five characters or more that starts a hid (`hids_starting`, deleted
entries too, since a co-writer may choose a hid) names both: a write is refused
naming the entries, unless the one it starts is the field's newest, and `get`
lists both (da-p7tgp).

### Alias system (built-in, not shell aliases)
Stored in the DB. Resolved in the CLI pre-pass before clap sees argv.
- `datum alias set vbp "note word srcLang=pt pos=verb"`
- Then `datum vbp correr "to run"` expands to `datum note word srcLang=pt pos=verb correr "to run"`

A command's own short names are not these: they sit in its `aliases` in the
help table (`crates/datum-parse/src/help/commands.rs`) — `occur` for `moment`
(da-cswh8: the word for the shape; `Action::Occur` and stored specs keep the
old one), `rt` for `retime`,
`del` for `delete`, `end` for `stop`, and `spec` for `setup`, which kept the
old name as its alias when it was renamed (da-a4ptr, then da-3ie71: «leave
"spec" as a verb which is aliased to setup»). Do not remove it.

### `--dry-run` writes nothing
Every command that changes something takes `--dry-run` (da-7r1v4). One with a
dry run of its own runs it (the log commands, `update`, `merge`, `rekey`, `delete`, `redo`,
`rename`, `kit install`, `db restore`, `db v2import`, `backup`, `sync chain
leave`, `sync refold`); any other that changes only the database runs whole on
a copy of it in memory (`Db::copy_in_memory`, `dry_run` in `datum-cli`), every
action word DRYRUN, and the copy is dropped: no row, no op, no file, a database
not there yet included. One that only reads refuses it, «nothing to dry-run:
<cmd> writes nothing», and one that writes outside the database (a shell's rc,
a timer, the network) says it has none. On a line of several commands it is
the whole line's: each side runs on the one copy.

### A command asks one way
A question is `commands/question.rs` (da-jytnl): yes/no with a default, named
choices, or a name to type. A terminal is prompted. A pipe's line is the answer
(for a typed name only under the env below, which `yes |` alone must not
satisfy); with none, or 5 s of
silence from a pipe left open, it takes the default, or is `Unanswered`, exit
12, where there is no safe one. Under `DATUM_NO_DEFAULT_ANSWER=1` no default is
taken: the question is one `DATUM_ASK=<json>` line on stderr, and `asking` in
`web/src/lib/dbio.ts` shows it as a dialog and runs the line again with every
answer so far on stdin, so a command that asks needs no page code.
It asks before its transaction opens, so a person reading holds no lock.
`asks()` in `datum-cli` names the commands that ask about an entry they found
and so run on a snapshot from the start (`ask_first`); a command that asks only
sometimes, a log, stays out of it and pays nothing when it does not ask.

## Sync architecture

The relay sync is deleted; p2p «Easy Sync» replaced it. Its core is in
`crates/datum-core/src/db/sync.rs`: every entry change emits a signed op beside
its `history::record` (endpoint key in `sync_local`, HLC, the change's own `raw`
line, its key-level `effect`, its `origin`: user, host, installation, program,
version and the `DATUM_SCRIPT` name, each where known, which `datum history`
shows, da-zjc9w), its `author` (`user@host`: `getuid()`'s passwd name and the
host name, no env override, none in a browser; `entry_history.author` names it
for each change, the op's on a copy applying it and NULL for an op without one,
and `entries.author` the latest, kept by a trigger and read by no fold or row
hash, da-zpc98; a writer's, which only its signer vouches for, as `writer
<label> <endpoint id head> (says <user@host>)`, its `origin` so in `datum
history`, da-e0az1, whose `--json` carries the whole id, `writer_endpoint`,
da-hk4ws), and an entry's row is the FOLD of its ops in HLC order, so
the same ops in any order give the same row.

### Conflicts and restored rows

Its conflicts are part of the fold (da-05rkv): the `conflicts` column names each
key two ops set without seeing each other's (and a delete against an edit made
without seeing it), derived from the ops alone, so every copy holding them
agrees; an edit that saw every side — `datum conflicts resolve` — settles it on
each copy it reaches. A key's sides are lettered A, B, … in the column's order,
the fold's, so the letters are every copy's (da-07594): `resolve` takes
`KEY=a|b|<value>` picks, and for the keys not picked one of `--use-a | --use-b |
--prefer-a | --prefer-b | --merge` (`datum_parse::combine` over A and B,
`deleted` a key like any other); with no strategy named they keep what the entry
shows, so a bare `resolve` settles and changes no data. Two copies' creates of
one field at one instant are ONE entry in every arrival order (da-vkeg0): a
create's `deps` name all its copy held, as a slug's move's do, so it joins an
entry that had its slug for a stretch whose end it never saw, begun by an op
that never saw it (da-8mh8i), and a retime of either row moves the one entry —
a conflict only when both did.

`db restore --merge` is a sync from a copy frozen at the backup (da-4ldvb): a
backup's entry whose slug or state's instant a live one holds gets a row with a
hid of its own and a `restore` op, the one kind that saw nothing, so the fold
merges the two and derives their conflict, its side's device `backup`. Its
`deps` name all its copy held, as a create's do, though not as seen: every copy
applies it after them, under the entry it went under there (da-oeeus). Two rules are a restored row's
alone: it takes the identity from no row that was not restored, so the live
entry keeps its hid, and as a tombstone it is no part of the entry it went under
— which is `undo` of the restore, exactly, on every copy.

`rename OLD NEW --merge` (da-icna7) brings in an entry that lands on one of NEW's
and differs the same way: a `restore` row with a new hid, its old row deleted
naming it, since `superseded_by` stands once set and a row moved in by an edit
could not be undone out. Its side's device reads `backup`.

`rename FIELD --state OLD NEW` (da-zbkqb, `db/rename_state.rs`) renames one
state of one field in place: every live entry holding it — its state, a list's
member, an object's `id`, `following_state`, `-l`'s, an `end -l`'s
`data.last_state` — and the spec's `allowed_states`, `archived` and state-keyed
maps, edited as JSON so a key this build does not read stays; its word
follows. Each row an edit that syncs, the whole one write and one `undo`. NEW
known to the field, a deleted entry's included, takes `--merge`, NEW's spec
keys winning; a `state_lookup_field`'s document keeps its name.

### History and the clock

An entry's history is read from the same ops (`db/sync/versions.rs`, da-s4erq):
a version per op in fold order, a `fork` where a key became contested and a
`join` where an edit settled it, so `datum history`, `why --full` and `revert
--to-version` number the same versions on every copy; `entry_history` is this
copy's undo journal alone. A copy's HLC passes only the ops it has applied, and
a received op more than five minutes ahead of its clock (`MAX_CLOCK_AHEAD`) is
held until the clock catches up, its device named by `sync status`.

### The transport

The hidden `datum sync pipe vector / ops / apply / verify` move ops as JSON
lines over a pipe. The transport is iroh (`crates/datum-sync`, behind
datum-commands' `net` feature, so the CLI's wasm build has no iroh): the iroh
endpoint key IS the db's endpoint key, copies join a sync chain with one-time
invites (`sync chain invite` / `join`; the invite is a datum.day join link,
`/sync/join#<ticket>`, which `join`, a browser and the page's prompt bar all
redeem, so a browser can join a chain as well as start one), only members are
served (`sync_peers` is just where they were last seen), and bare `sync` / the
hidden `sync run` swap vectors and ops until neither moves, with every member
this copy has an address for.

A connection outlives its session (da-3jcth): two copies whose handshakes say
`keeps` run the next session with each other, dialed or served, on a new stream
of it, so a write's push pays no connect; it closes once idle 90 s (three of
datum.day's 30-s pulls), and one that died costs a failed stream, then a fresh
connect. A dial still connecting when a session the peer dialed leaves one
kept runs on that one, closing its own as busy (da-qv0do). `sync run` and
`sync -v` say «on the connection kept».

`DATUM_SYNC_BIND=<ip:port>` binds one address with no relay or discovery (the
tests), `DATUM_SYNC_RELAY=<url>` one relay and nothing else.
`sync relay <URL>` sets that relay for one copy, under the variable: kept in its
`_meta`, never synced, and read by datum.day's endpoint from `sync status --json`'s
`relay`, which its settings sheet sets (da-yts41).

### A session: handshake, rounds, verify

Each copy says what it runs in the handshake — `datum` (the build) and `schema`
on `Hello` and `Welcome`, defaulted so a copy one version back still reads them
— and the other records it (`sync_peers.datum` / `schema`, in `sync chain
list`). A copy behind a member's schema syncs on and warns to upgrade, once per
new version on stderr and for as long as it lasts in `sync status` and `datum
check` (da-3zqyv). A migration that changes the shape of what syncs raises the
SYNC FLOOR instead (`SYNC_FLOORS` in `migrations/mod.rs`, da-ryhmi): each side
says its floor in its handshake, and no entry op crosses it either way; the
copy below is told «update datum to sync with <member>: it needs schema N, this
copy runs M», and what it wrote waits, unsent, until it updates. Membership
crosses (da-52vdj, vividn: «Membership can cross the floor even if ops
cannot»): two copies whose handshakes say `crosses` run the store's handshake,
so an invite is redeemed and the peer recorded with its schema and floor
(`sync_peers.floor`), then swap the chain's records alone (`members` in the
wire crate) and hold what they lack (`Db::sync_hold_records`, which drops any
line that is no record), waiting on the entry ops before them. The session is
no sync: its report carries the floor's words (`Report::floor`), recorded as
its error, so `sync status` says who must update and `datum sync` fails, while a
`join` joins. The chain a copy serves and shows (`Chain::served`: `chain list`,
`status`, `grid`) reads those waiting records, and a copy joining reads them
too, so a joiner is a member at once; a member shown a dialer's records keeps
them, so a third copy hears of the joiner in its first session with it, before
any entry op. `sync grid` marks a member across a floor on its cell (`apart`:
which must update, the two schemas, the floor; `Db::sync_floors_apart`). A
dialer that does not say `crosses` is still refused before the handshake; an
acceptor that does not (a copy from before floors, which welcomes into a sync)
is sent nothing once welcomed and closed: the joiner records where it joins
through, and finishes there once that copy updates
(`DATUM_SYNC_TEST_BEFORE_FLOORS` plays it in the tests). A joiner whose
admission only waits writes no `describe` until the chain applies.

A round carries at most 8,192 ops, the lowest by HLC so each applies whole, and
applies before the next is sent; rounds go on while full, so a big catch-up
finishes in one session and one cut short loses a round (da-ymgiv).
A round arrives whole before it applies, so a copy whose store yields, datum.day,
asks for 256 ops first and then twice the last while one lands within 8 s
(`Ask.round`, where both handshakes say `sizes`), and its chunks double only while
one lands within 2 s (`LANDS`), never shrinking: a page open a few seconds keeps
what it applied (da-vvwzl). A copy before it sends whole rounds.
Two members in a session with one copy at once read its vector before either
applies, and send it the same round: a copy that applied a full round it mostly
held already sends `end` for its next vector, and that session ends there, the
other carrying the catch-up (da-3l8ay, a handshake's `ends` says a copy reads it).
A copy holding seqs only provisionally (stubs a sender's `purged` word filled, their
HLC empty, and a purge floor's seqs past what is settled) names them beside its vector in each round's request, per endpoint as runs,
and a peer holding the signed op at one sends it whatever the vector says; one holding
only a stub sends nothing (da-x5k3x, `Db::sync_provisional`). It goes where both
handshakes say `asks`: a copy before it is sent the vector alone and sends by vector.
A request names at most 4,096 runs, taken round-robin across endpoints, each one's lowest
first, so an endpoint's never-filling stubs delay only its own later ones (da-h0tit), and
a sender refuses one naming more whole, in words (`MOST_ASKED`, da-f3ee1).

A session ends by comparing state hashes: `verify ok`, `verify MISMATCH` when
they differ over the same ops, and with one copy ahead of the other — a reader
holding what a member lacks, which it never relays — «not verified: R is N
changes ahead of this copy», `pending` in `sync status` and no error (da-t3ey2);
a copy whose vector moved between the last round and its hash (a write, another
session) sends `moved <hash>`, and both say «not verified: X changed as it
verified», never a MISMATCH (da-o2arv). The hash is the sum, mod 2^256, of
each row's SHA-256 (da-9ln3s), kept as rows change: each row's part is kept
(`sync_row_hashes`, per `row_hash_rule`: the schema and what this build
hashes probe rows to, so a deploy hashing a row as the last did reads none,
da-vpwkw, and up to six real rows hashed again at each verify, every row
read again where one differs, da-g9wph), triggers on `entries` name every row a write
touches (`sync_rows_changed`), and a verify reads those rows again and no
others, so a session that brought 20 ops hashes 20 rows whatever the history.
A sum of hashes binds copies that are not trying to fool each other, and is
not collision-resistant against chosen rows (da-eh3wq): nothing outside one
person's devices attests to it, and an anchor would need a Merkle root,
MuHash, ECMH or LtHash. Two copies verify by it when both handshakes say
`sums`; with a copy before it, both send the ordered hash it knows (`sync
pipe verify --ordered`), kept until an entry changes (`sync_state_hashes`,
da-4be5x). A round reads each endpoint's ops from its `since` on, by the
primary key, and no other op. The entries no op covers, the baselines a
session signs and `sync status` counts as «to send», are kept by triggers in
`sync_uncovered` (da-8hfta), so neither reads every entry; `sync check`'s
`sync_no_op` reads them all, and is its control.

A session that gives up says why as it closes (da-s9rwd): `timed out` or
`failed`, so the other copy reads «closed by peer: timed out (code 0)» and not
«closed by peer: 0»; on a kept connection a reset's code says it, which reads
«the other copy timed out». Either stays a failure on both copies, retried as
any is: the session did not finish, whichever side stopped waiting.

### Who dials whom

Bare `sync` on a copy a `sync run` serves dials nothing itself: it connects to
the run's socket beside the database, `<db>.sync`, and the run dials every
member at once and answers each session's line, so the endpoint key is bound
once and the traffic is not doubled; with no run listening it dials as before
(da-tltjj).

A person waits on that bare `sync`, so either way its dial reaches a member in
5 s or calls it offline (`Asked` in the wire crate, da-75rbi), counting from
when it dials, and it waits for no relay, before the dial or after: its Hello
says the address as far as it has got, and a peer told one naming no relay keeps
the relay it held (`keeping_relay`, da-d750q). A copy before that keeps none
until a dial of a `sync run` tells it again. A kept connection's first reply
takes half of the 5 s. A session
once connected keeps the idle limit's whole minute, and a `sync run`'s own
rounds, `connect` and a grant's join keep the minute for the dial too.

A dial that fails blames this copy's relay only where iroh saw that relay fail:
one still connecting says either side may be off (`unreachable` in the wire
crate, da-2vx8s).

`sync run` tries a member it failed to reach again after a minute, the gap
doubling to half an hour, dials every member when it starts or its address
changes, dials no member it is already in a session with unless `datum sync`
asks, and a failure the peer's row already says writes nothing (da-u1ul1).

Two copies that dial each other at once keep one session: the higher endpoint
id, welcomed by a peer whose own dial it is serving, closes its dial as busy,
which neither side records, and the lower id's carries both ways (da-vj3ly).
A dial past its handshake carries either way, and the peer's dial reaching it
only then is refused as busy (da-mghh3).
Each handshake names its process (`boot`): a dial from a peer's process other
than the one a session this copy holds with it ran in, a page since reloaded,
closes that session and waits it out, never running beside it, where it waited
until the dead connection timed out (da-vvwzl).
A dial a `datum sync` asked for, closed so, waits the served session out and
dials again, so what it prints is its own verify (da-221fe).

Each side says in its handshake where it last saw the chain's members (`known`
on `Hello` and `Welcome`), and the other keeps what it has not itself seen once
the session has synced, so two copies one inviter admitted dial each other
(da-fly3f); a member with no address yet is named as one by `sync` and `sync
status`, with nothing «to send».

### One at a time: the apply gate, BUSY, the write lock

One session applies into a database at a time, in any process (`<db>.applying`,
da-h31wt): another waits its turn sending BUSYs, a copy applying refuses a new
session as busy and pushes to every member once done, and neither side counts
busy, or giving way to a write, as a failure. A `datum sync` dials on while its
own copy applies, its apply waiting its turn, so it says each member's answer
and an offline one reads offline (da-ahivt). datum.day runs one session at a
time, applying or not (da-dwm2y): its CLI runs one process at a time, so a
second session's handshake waited behind the first's verify with nothing sent.
Its dials wait their turn, the member seen or synced last first and one its last try
never reached last (`likeliest` in `#lib/sync.ts`), and the first sync after a load, or one
asked for, reaches each in 5 s, as `datum sync` does (da-612uv); a session served while another is open is
refused as busy, except that a dial short of its handshake, perhaps
connecting to a copy that is offline, gives its turn to the session served
and is closed as busy, to go again at its next (da-gvia0); of two pages
dialing each other the lower endpoint id's dial goes on, as natively, once it
has reached the other: one still connecting gives way, since a `datum sync`
with no daemon serves nothing and was refused at every sync (da-jr2gp). A join
holds its turn, and one refused as busy (two pages each holding a turn refuse
each other) gives up its turn and tries again, jittered, for 30 s (da-tqg19).

A round's apply goes on at the chunk size the session's last round ended at, and
says how far the session is in all, of what the peer's vector holds past this
copy's (da-dwm2y): each round began at 64 ops again, and counted only itself.

The first serve after a bulk import signs its baselines in chunks sized by the
clock, a BUSY after each, so the peer hears from it within its idle timeout
(da-f7mmn).

A transaction datum opens writes who holds the lock — pid, command, since — to
`<db>.writing` until it lets go, so a write that waits out the lock and does not
spool (above) names its holder, and `sync run` logs its own holds past a second
(`DATUM_SYNC_LONG_HOLD_MS`) with the rows each wrote per table (`db/holder.rs`,
da-hyem1).

### Offline, paused, unsent

A session that failed before it reached the member (the transport's
`Failure::Unreachable`) is recorded as such (`sync_peers.last_error_offline`),
and `sync status` calls the member `offline`, with when it was last seen and
none of the words, which `--json`'s `error` still carries; one that reached it
and then failed is `error`, with them (da-ueb4p).

A dial that fails with a relay configured and no home relay chosen says this copy
has reached no relay and may be the one offline (`unreachable` in the wire crate,
da-bwi3a): iroh chooses one only from a net report that reached a relay.

`sync pause` is this copy's alone (`sync_local.paused_at`): its handshake and
pipe refuse, `sync run` and the page's leader push nothing, and datum.day's root
bar says «sync paused» in every tab until a tap resumes it.

A write warns once a day on stderr (`sync_local.warned_at`) when changes made on
this copy have reached no other live member for over a day, by each one's last
known vector (da-u10rl): another device being off is no reason. Only a member
holding everything counts, so a copy whose only others are filtered readers
never warns, as a lone member never does.

### Keys, the chain and its notices

A copy of the file at another path mints its own key (`sync_local.path`, v44);
two copies found signing with one key are refused by name, and `sync chain
rekey` gives one a new key. Two different ops one endpoint signed at one seq
are both kept, the second in `sync_forks`, sent every session, and every copy
holding both refuses that endpoint from the seq on, whichever it got first
(`Chain::forks`, da-nfzam); a `rekey` signs again with the new key what its
copy signed from there on.

`sig_pq` is reserved for an op's post-quantum signature, inside what `sig`
signs (da-mc16v). An endpoint's own `describe` carrying `sig_pq_key`, and
`sig_pq` itself, publishes its post-quantum key: from that record's seq on,
every op and record of its without `sig_pq` is refused on every copy,
whatever its HLC (`Chain::bare`), and the first stands for good. No build
publishes one or verifies `sig_pq` yet (da-32h26). A grant, a vault key and a
login say how they are sealed, `v` (`SEAL_V`): another is refused, saying to
update datum; a vault bundle's other `v` waits for another build.

Membership is the signed chain (`db/sync/chain.rs`), and there is one mechanism:
a chain with no admin is OPEN — any member invites, expels or renames, and
`invite` on a copy in no chain starts one — and the first `admin add` LOCKS it,
after which those acts take an admin key (passkey or key file). A copy starting
a chain while it holds another endpoint's ops — piped in, or its own old key's —
starts afresh as `chain leave` does, and signs every entry again as its own
(da-1flih), so no joiner applies or refuses them by where its apply was cut.

Removing the last admin takes `--allow-unlock` and reopens it; every copy keeps
a notice of the unlock until `sync chain ack unlock`. The chain keeps the admins
it removed (`removed_admins` in `chain list --json`): on a chain with no admin,
datum.day's «Use login key as admin», under Sync's Manage whenever a tab is signed in, asks the
passkey once and adds it where the assertion is the account's and proves the passkey
kept in this browser or one of them (da-eyxgc); where none names its public key, which
an assertion does not say, it adds the account key that assertion is (`admin add
'{"account":…}'`), and it never makes a passkey (da-3y39q). A notice — a new device, a
new admin, an unlock — not yet acknowledged is a ⚠ in datum.day's root bar, in
every tab, for each database a tab is on: its sync leader reads them with its
setup and carries them in its state (da-8fucg). What came before a copy's own
admission is history it joined into, never a notice: it notes nothing until its
admission applies, and stores what came before acknowledged (da_431qgzkr).

A warning is stored once, shown wherever its question is asked, and cleared in
one place (da-nq07y): the notices, a member's newer schema and changes no other
device has for a day (`Db::sync_unsent`) are each read by both `sync status` and
`datum sync check`, whose findings carry their `domain` (`sync`, as `datum
check`'s carry `entries`, `aliases`, `stats`) and are grouped by it; one `ack`
clears a notice from both.

An op the chain refuses is a notice too, never an integrity warning (da-0c2ne):
one `refused:<endpoint>` per device however many ops, gone once the chain admits
it. `integrity_warnings` holds timeline problems alone, and `check` derives each
finding's domain and category from its source (`Source` in `check.rs`), so a
sync finding cannot print as `integrity_*`.
So is an op whose row this copy does not write (a spec it cannot read, an
attachment whose bytes are not its name's, a following state with no duration):
refused alone, the rest of its batch landing, one `unwritten:<endpoint>` naming
why, and tried again once another build runs the copy (`_meta`
`sync_unwritten_by`, da-xjfol). Only the moment's failure aborts the receive, to
be tried again whole: the lock, the disk, memory, the file (`of_the_moment` in
`db/sync.rs`, da-tk8g3).

### Filtered readers

A reader may be FILTERED: its invite's `caps` or a `role` record carries
`fields` (`--fields a,b`, or `--kit K` resolved to that kit's fields) and `of`.
Every member serving it sends only the entries that belong to those fields — an
op's `field`, a spec's being the field it specifies — one line per entry, an
entry that moved in whole, `{"remove": hid}` for one that moved out, and a
`caught_up` mark that answers the `since` it was given; the reader applies with
no gap wait, drops what falls outside, and its vector is its marks
(`sync_caught_up`, v50). `verify` hashes the filtered set on both sides.

A filter may carry a WINDOW and SPECS too (da-nflkk, `--window 1d`, `--specs`;
vividn, 2026-11-11: «set per code, and include the states at the window start as
well»): with no `fields` it is every field's. A window passes an entry whose
time (`at`, else its create time) is at or after its start, back to the hour
(`window_from` in `db/sync/window.rs`, so two copies judging a moment apart agree,
`DATUM_SYNC_TEST_NOW` the tests' clock), and per field the entry that set its
state then (`governing_at`, the oracle `now` reads). It is judged again at each
sync: the reader drops what aged out at every apply, never an entry holding an op
of its own, and a member sends a field's governing entry whole whenever an entry
of that field changed, since a delete can make an older one govern. `--specs`
passes every spec and alias whatever else, and neither is windowed. A windowed
or specs filter's verify sums its rows afresh, reading from the window's start.

A WRITER (da-o5o6m, `--writer`, `role <WHO> writer`; vividn, 2026-11-11: «yes to
writer role, this will also be importnat later for building integrations with
sensors and other streams of data») writes entries (`Chain::allows`) and no
chain record but its own describe and departure (`Chain::acts`), and serves as
a reader does, its own ops alone (`own_alone`): only a full member relays. It
may be filtered as a reader is, and only its filter may name no field
(`--fields ''`): it is sent the chain's records alone, and keeps what it writes.
Its writes are bounded (da-mogvf, vividn, 2026-11-12: «Both limits»,
`db/sync/writer.rs`): only its filter's fields where it names any, a spec of one
of them too (a first log writes its field's spec; the aliases a spec once
carried, which a reader ran as written, are no longer stored or read, so that
bound went with them, da-oklbf),
no alias or other meta entry, and only entries whose create is its own. Every copy's fold refuses the
rest as the chain's refusal, and its own copy refuses them as they are typed.
Its create at the slug of another's entry is one entry with it, and then no
longer its own (da-7piyf, vividn, 2026-12-02: «the merge happens, but you
assume ownership of the data»): its edits of its own row are refused, made
before the merge or after, a member's retime meeting it too, and after either
row moves away. Which rows share a slug is read from the ops held, never from
the rows merged now, so a writer's op names the slug it gives its row.
An agent's code may grant it any entry of its fields (`--any-entry`, da-10145),
its fields still its bound, read from the row its signer saw (`rows`: its `deps`
and its clock, which it writes). So a known limit (da-3g7j5, vividn, 2026-12-02):
where a member moves an entry out of those fields, an edit the agent signs as not
having seen the move is judged by the field it saw and lands, and one setting the
field, dated after the move, moves the entry back. An agent that truly had not
synced the move signs the same op, so no fold can tell them apart. It takes an
any-entry grant and any member's move out of those fields, at any time: the move
need only be claimed unseen, not be concurrent.

### Signing in with a passkey

datum.day signs a tab in to sync with a passkey's WebAuthn PRF output (da-nf1p4,
`signIn` in `web/src/lib/passkey.ts`, salt `chain::ACCOUNT_PRF_SALT`), read from an
assertion, never the create, which an authenticator need not answer. The CLI derives the
account's keys from it (`chain::account_keys`, HKDF-SHA256 with fixed info strings):
`sign`, the Ed25519 account key, and `seal`, for part 2's account record.
A device keeps nothing that signs (da-k04lr, vividn, 2026-11-12: «Passkey per admin
act», reversing da-t1492): `DATUM_ACCOUNT` and the `account` file hold either the PRF
output, which signs, or the kept form `{"key", "seal"}` (`sync account`'s `kept`), which
cannot, the info strings separating `seal` from `sign`. The browser keeps the kept form in
`localStorage` until «Sign out» (`#lib/account.ts`, da-wsx4k, vividn, 2026-11-15: «yes stay
signed in, and add that as the chain's passkey»), so a reload stays signed in, and `run`
sends it to every command; the PRF output it holds only for the act it asked the passkey for
(a sign-in's joins and record, sealing a CLI's login, an approval), never stored. Beside it,
by account key, it keeps the sign-in passkey's public key, which only its create says. What
is stored anything on the origin could have written, so the key is an admin only once this
tab has PROVEN it (`provenPasskey`, in memory): by its create, or an assertion it made since
the tab loaded, the sign-in's or an approval's (`heard`), a locked chain's «Add admin»
checking its approval against the key before the record is written (`syncAct`'s `expect`)
and an open chain's asking one (vremya's review). Proven, the kept form it sends names it as
`passkey`, so a genesis signed in lists the account key and that passkey as its admins, and
«Add admin» signed in registers it, no second credential. A browser the passkey was synced
to finds it among the chains' passkey admins by this tab's sign-in assertion (`recognise`
in `#lib/sync.ts`), never a stored one; one made before offers once, after a sign-in, to
make one passkey for both, which `admin add` of a passkey naming its new `account` gives each of
the old account's chains in one approval. A genesis goes with the chain's first invite as
one approval; `sign_all` signs a locked chain's acts
with the account key only with the PRF output in hand (`account_admin`), and otherwise
stops at the approve link, naming the act and the chain. The page's approval
(`approveAs` in `#lib/passkey.ts`) asks the passkey once with the PRF extension too, and
sends `<account sig>.<WebAuthn code>` (hidden `sync account --approve <LINK>` makes the
first); a code may hold several signatures joined by `.`, and the CLI keeps the one an
admin verifies (`chain::pick_approval`), in `sync approve`, a pasted code and `db restore
--approval-code`. So datum.day's purge and restore dialogs offer the account's chain's
order as one its passkey approves (`pageSigns` in `#lib/dbio.ts`).
A device of the account joins with no invite from anyone: `sync account --invite
<CHAIN>` (hidden) signs an `invite` with the account key and carries it in the secret it
redeems, `<secret>.<base64url record>` (`chain::carry_invite`), and a member's
`sync_admit` writes the carried invite as its own op when it lacks it (the chain takes it
only as an admin's) and then admits. Its secret goes to every member the joiner dials, so
the invite names its `redeemer`, the endpoint that signed in, and every copy refuses an
admit of it for any other, using nothing (da-3bkpl); a member before that admits by the
secret alone, which the fold refuses once it updates. The page builds the ticket
with the members' addresses (`accountJoin` in `#lib/sync.ts`) and joins as any pending
join does (da-4qpwf). Which chains and members: the account record.

The account record (da-rnxp4, `db/sync/account.rs`) is a pkarr packet under the
account key, published to two pkarr relays (da-7rvvleun, `account::pkarr_relays`): datum's
own, `https://pkarr.datum.day/pkarr`, and n0's, `https://dns.iroh.link/pkarr`, each best
effort, one taking it enough; read from both, the newest the account signed winning, so
either down or lapsed loses nothing. `DATUM_SYNC_PKARR` (a test's `datum.pkarrRelay`)
replaces the list: `URL[#days],…`, the days each keeps a packet, 7 where unsaid. One TXT record `_datum`, AES-256-GCM under `seal`, listing each of
the account's chains, its database's name, up to three members' endpoint ids (this copy
first, then the most recently seen; full members alone, since a joiner sends its secret to
each, da-omsdk) and the relay when not n0's. The CLI builds, signs
and opens it (hidden `sync account --record [--relay] [--with <HEX>]` and `--read
<HEX>`), so the account's secret never leaves it; the page only GETs and PUTs the bytes
(`syncAccountRecord` in `#lib/sync.ts`), at sign-in and after each approval: it signs
with the account key, so only while the passkey's answer is in hand (da-k04lr). A relay
keeps a packet a while past the time it was signed at, a year on ours (vividn, 2026-12-09:
«cap it to a year»), 7 days on n0's, and a PUT of the same bytes keeps that time
(iroh-dns-server's `eviction`, measured on n0's relay, da-6vmak), so only signing again
keeps the record: a signed-in tab reads when it lapses on the last relay holding it
(`recordLapses`, no passkey), and within 2 days of that the Sync widget says when, with a button that asks
the passkey once and signs it again; with none on the relay and a chain here whose admins
include the account, it says a device signing in won't find them, the same button
publishing it. Nothing asks unpressed. Natively (da-j4e60), `sync login` signs it again
with the PRF output in hand, and `sync daemon run` daily, as it starts and a day after
(`RENEW_EVERY`), where `DATUM_ACCOUNT` holds a PRF output; a kept form signs nothing, so
there it reads the relay alone, as `sync status` does, saying when the list lapses and that
the passkey renews it (`renew_record` in `commands/sync.rs`, the hidden `sync account --renew`;
the relay by `curl`, as `datum upgrade` fetches). A publish is what this install holds united with what the
record held, so a device with none of its own publishes nothing. A packet's DNS part is
1000 bytes: over it each chain keeps fewer members, down to one, and past one each
(about ten chains) `--record` is refused, naming the most. `--read` lists the chains no
database here holds or is joining, each into a grant's `free_name`. Not yet: the
mainline DHT (a new dependency, da-le3ee), and a record past the limit (da-c7cpm).

Signing out is the account sheet's (`layout/AccountSheet.svelte`, the welcome's and Sync's «Account»,
da_2k5n0l1i): signed out syncs nothing, so both ways out leave each chain the account is an admin of
(`chain leave`), keeping the data or deleting those databases, never one in no such chain; what would be lost
is `sync status --json`'s `unheld`, the entries no other live full member's last vector, nor the vault's, holds.

`datum sync login` (da-mzqs4) signs a CLI in with no browser of its own: it binds an
endpoint under the install's device key on ALPN `datum/login/1` (`bind_login` in the wire
crate), prints and opens where it can a link, `https://datum.day/sync/login#<Login>` (its
address and a one-time nonce, base32 JSON), and waits up to 15 minutes. On any device the
page asks first (the Sync widget's «Sign in a datum CLI?»), signs in, has its CLI seal the
PRF output and the nonce to the device key the link names (hidden `sync account --seal
<LINK>`, `chain::seal_login`, a grant's seal), and sends it over the relay from an endpoint
of the moment (`login` in the wire crate's `web`). The CLI answers every message: one
sealed to another key or naming another nonce is refused, and the page told, and it waits
on. Taken, it reads the account record from the pkarr relay over the same endpoint
(`DATUM_SYNC_PKARR`, else ours and n0's, the newest) and joins each chain it lists as a grant is joined, with
an invite the account signs, and keeps the kept form, never the PRF output, in `account`
in the data directory, beside `device_key`, mode 0600, which `account()` reads when
`DATUM_ACCOUNT` is unset (da-k04lr). A PRF output kept there by an older datum is
rewritten to the kept form whenever it is read, and by `sync daemon run` as it starts,
which `datum upgrade` restarts it to. `datum sync logout` removes the file; `sync status`
names the account (`this.account`).

### Expel, unjoin and purge

The command is `expel`, and its flags say how far it goes (da-zfss8, which cut
`sync chain unjoin` and `wipe`, as da-n0uj1.1 did `revoke` and `revert`, with no
alias); the chain records keep their types, `revoke`, `purge` and `erase`, on every
copy and on the wire. `sync chain expel <WHO>` writes a `revoke`: the device stops
syncing, keeping its copy, and what it wrote stays. An agent's label names its live
copy, the copies its restores retired aside, and its standing admission is revoked
with it; a code no copy has restored yet is its standing admission alone, which a
plain expel revokes (da-vffi4). `--unjoin` (da-ry11c; `chain
purge <WHO>` is refused naming it) previews, and with `--yes` writes a `purge` record:
every copy refuses every op that endpoint signed and folds its entries again
without them — what it made goes, its edits and deletes are undone — and expels
it. There is no unpurge: a fresh invite brings it back (below), though an old
chain's `unpurge` record still folds as it did.

`sync chain expel <WHO> --wipe` (da-n0uj1.6) asks the device to delete its own copy,
then expels it: with `--yes` an `erase` record, an admin act that revokes it at
its HLC (no copy wipes itself: `leave`). Each member that writes dials it while
it is `wiping` (`Db::sync_wiping`), its `Hello` carrying the chain's records,
and a member it dials refuses it with them (`Reply::Wipe`, to a dialer that
`obeys`). The device checks them as any records (`Chain::load_with`) and, once
its own fold holds the order, deletes all it holds as `db purge` does
(`Db::sync_wipe_obey`), saying so (`Why::Wiped`, or `true`); the member that
heard it writes `erased`, a member's message as a grant is, and the grid shows
`wiped`. The limit is said wherever it is ordered: a device that never comes
back is never made to delete anything, and until it obeys it is an expel. It
obeys at the handshake, before any op moves, so what it wrote since it last
synced goes with its copy, and the command says so.
`--unjoin --wipe` is both, a `purge` then an `erase` under one approval (`sign_all`),
every check before the first: what it wrote goes from every other copy, and its own
copy goes when it obeys.
datum.day neither carries an order nor obeys one yet (its store keeps the
wire's defaults).

`sync chain purge --data | --all` (da-qzrj9) is the chain-wide hard purge (`db
purge --chain` is `--data`, parsed to the same command, da-2bb7z), an admin act
any member orders in an open chain: a `wipe` record each copy carries out as it
comes to hold it, offline a year or not — every entry op before it scrubbed to a
stub (`applied` = 3: its endpoint, seq and HLC, so no vector waits on a gap and
no seq is signed twice), every entry, history, undo step, warning and stats
cache row gone — a change spooled before it too, which its drain drops and says
so (da-59hwx), or drained before the order came signs again with the HLC it was
queued at (`queued`), which the wipe compares (da-m6c4j); a build before that
reads `hlc` alone and keeps such an op, so its rows differ from a newer copy's
(`verify MISMATCH`, `sync check` clean on both) until the next wipe, updating or
not (da-371m8); such a build is schema 61 or older, under the sync floor, so no
current copy sends it an entry op, and only one that took the op before the floor
rose holds it (da_aw4ij9p8) — and a sender's `{"purged": …}` line after the order filling the
gaps of a copy behind, below an op it holds of that device or up to the highest seq
a held op of a chain restore's names in its `deps`, an op its order's signer wrote
after it that the chain allows: those name a member's scrubbed ops, and a copy
joining after it held none of them and waited for good (da-vvwzl). What that line fills
is the device's PURGE FLOOR (`purge_floors`, `db/sync/purge_floor.rs`, da-ub1p8), one row however many
seqs: every seq up to it that no row holds was taken, its vector reading the floor as held,
so a copy joining a chain with wipes in its past writes no row a scrubbed op. It is
provisional as a stub is, its seqs asked for and a signed op arriving at one applied or
scrubbed. A member's stubs fold into a settled purge floor, a newcomer's into a provisional one, once every live member's last
vector here is past them (vividn, 2026-12-07: «remove old purges eventually once all non
revoked members are past the purge»), one whose vector it never heard holding them all
back, and the device's highest row stays. `--all` dissolves the chain: the fold takes no record
after it, a copy holding it serves only records and stubs and says «in no sync
chain», and keeps its key and records to pass the order on until an invite or
join starts it afresh.

The ordering copy writes a backup, `<db>.purge-<time>.jsonl.gz`, before it
purges, and every other copy it reaches one of its own, as a restore's does
(below; da-acwey, vividn: «every member keeps one»). A passkey's order is
written by `sync approve` (datum.day's), which writes the backup then, and
datum.day keeps it in OPFS (da-459uh). The order is the approving copy's: an
approve link opened on another device (`/sync/approve`) backs up what that
device holds, and the copy that asked keeps its own as it receives the order.
The CLI's order, approved elsewhere and finished with Enter, keeps the backup
it wrote before asking (da-xc321).

`db restore <B> --hard --chain` (da-ncmmj) is that `--data` order and then the
backup written on the ordering copy as new ops, signed after it, so every copy
holds exactly the backup once it syncs; plain `--hard` on a chained copy is
refused, naming `--chain` and `--leave` (this copy alone). In a locked chain its
order is an admin's to sign, and its stdin can be the backup: so `--dry-run
--json` names the order as `approve`, an approve link, and the run takes it back
signed (`--approve-link`, `--approval-code`), refusing any but this chain's
restore order — datum.day's passkey (da-sd7xt).

Its order says `restore`. Every other copy a restore's or a purge's order
reaches writes what it held first, `<db>.wiped-<the wipe's HLC>.jsonl` beside it
(`keep_what_was_here`, da-uk23v, da-acwey): an entry made offline before the
wipe is dropped as it syncs, and not lost. A `wipe` notice names the file and
`db restore <it> --merge`, which brings it back, until `sync chain ack`, saying
«purged» or «restored to a backup»; datum.day keeps the file in OPFS. A later
wipe leaves an earlier one's file.

### Upgrading together: the pin and the ask

A chain's `pin {version}` record (`datum sync pin <VERSION> | unpin`, an admin
act; da-w8zp5) is the version no member's `datum upgrade` goes past: a plain
one, the daily timer's or a follow, goes as far as the lowest pin of the
install's databases, `--to` past it is refused, and a copy past it stays (a pin
moves no copy back). Another member's pin refuses an upgrade past it, plain or
`--to`, naming the pin and who set it (da-kf328): `--force-upgrade` unpins each
pinned chain, upgrades, and writes each an ask, and `--leave-behind` upgrades
this copy alone, a copy held at the pin told once per build of a member past it
as it follows. The daily timer's unit runs the hidden `upgrade --daily`, which
holds at another member's pin as at this copy's own, exit 0 and a line; any
upgrade writes a unit from before it again with the flag. Its `upgrade {datum}` record (`datum sync chain upgrade`,
a member's message) asks every member to upgrade now. After a bare `sync`, and
in `sync run` as a chain record comes or once a minute, a copy behind the ask's
version, or below a member's sync floor, runs `datum upgrade` itself
(`commands/sync_upgrade.rs`), once per reason (`_meta` `upgrade_tried`); one
`datum install` did not set up warns. `sync status` shows the pin and who has
followed, by the build each member last said in a handshake
(`DATUM_SYNC_TEST_BUILD` says another, the tests'). A build before them holds
both records and refuses them, as any record it cannot read.

### Leaving, joining and rejoining

A copy belongs to one chain — its apply refuses another chain's records
(da-d8ort). `chain leave` leaves it from any chain: its ops, peers and notices
go, its entries stay — signed again as baselines on the next sync — and it takes
a new endpoint key, being a new device now. `db purge` on a chained copy takes
`--leave`, that departure and then the wipe, `--chain` (above), or `--rejoin`
(da-qjxfx), and with none is refused naming the three, as `restore --hard` is
(da-n0zx1). `--rejoin`: the wipe keeps `sync_local`, `sync_peers` and
`sync_notices`, the relaying members become the copies it is joining through,
and `_meta` `sync_rejoin` holds the highest seq its key signed, which `own_head`
counts as signed until its ops are back — so it takes them back and serves a
member's vector without reading itself as a copy sharing its key, and signs
nothing meanwhile. Refused while a change made here has reached no member.

A copy a newer datum migrated past its chain (an upgrade by mistake, the chain
staying behind) comes back by `sync chain reenter`, run by the chain's datum,
never by a down migration (da-vcu8a, vividn, 2026-11-06): those run in tests,
and nothing checks that they keep data. The newer file is kept whole beside
it (`<db>.reentered-from-v<N>-<time>.bak`, its log checkpointed in), a fresh
copy at this datum's schema keeps what `--rejoin` keeps and refetches the
chain, and the ops it signed that no member held, by their last vectors, wait
in its spool, its own deps dropped, to land as this copy's next once its own
are back, as any spooled change does. Until the chain's records are back,
every seq the key signed counts as signed (`sync_rejoin` with `reentry`), so a
member holding more than its vector said is no second copy of the key; then
the mark goes, and a replayed op the refetch brought back itself (its
endpoint, seq and HLC held) lands nothing. What this datum cannot hold (a chain
record, an op kind, an effect, a column or a value it does not read) is
named in what it prints and stays in the backup alone, as do the entries no
op covers yet. That file is never pruned, and a purge removes it as it does
the snapshots. It runs only when asked; the newer-schema refusal of a chained
file names it.

A join is kept, not waited on (da-4qpwf, vividn, 2026-11-10: «It should just add the keys
and be done»): `chain join` checks the copy may join, stores the ticket as the database's
pending join (`_meta` `sync_join`, one per database, the newer replacing the older,
`Db::sync_join_hold`), and tries it once, five seconds an address. A member reached admits
and syncs as before; otherwise, wherever a retry may change it (`join_kept`: none reached,
or a member not holding the invite yet, paused, busy, whatever the order of the ticket's
addresses), it says what a member answered and «Joined: syncing starts when <inviter> or
another device in the chain is online», exits 0, and `sync run`, the daemon (which counts such a
database as chained), a bare `sync` and datum.day's leader (`redeemPending`, at its pull)
redeem it once one answers. The handshake recording the member that admitted it ends it.
A member's refusal no retry changes (used, expired, an invite past its time, the inviter
itself not holding it, `Disowned`; `retries` in the wire crate) is kept on the join and ends its retries, except that «invite already used» after an
attempt gave way once it reached a member (da-gvia0, da-vj3ly), which may have been admitted
before it closed, dials the ticket's addresses plainly first: the mark is the join's `gave_way`
(`Store::mark_gave_way`), so a restart keeps it (da-6ziyj), and `DATUM_SYNC_TEST_GIVE_WAY=1`
gives way once on demand. Refused, `sync status` says «could not
join …: ask <inviter> for a new link». `sync status` and `chain list --json` show it as
`pending_join`, never its ticket; the hidden `sync pending-join` is the page's store for it.
A bare `chain invite` and datum.day's links last 7 days by default.

Redeeming another chain's invite leaves on its own only a copy holding nothing
but its own data (no other live member, no other endpoint's op), keeping its
key.

An expelled device rejoins by a fresh invite to its chain: the `admit` of a listed
endpoint RE-ADMITS it, clearing the revoke, so what it made while out folds in
(da-j8c4l) — and an unjoin too, so an unjoined device rejoins as at a first
connection, every op it made folding back in (da-q4rau).

`chain list` leaves an expelled, unjoined or departed member out and counts it,
and `status` an expelled or unjoined one, a departed one having no row there at
all (`--show-revoked` shows them, `--json` always carries them), as bare `sync`
and datum.day's sync widget do: the chain's record of it stays (da-73gyz).

A first sync carries the inviter's chain records after its history, so a join
cut short (a reload, a lost connection) leaves the joiner in no chain holding
part of it, or none (`sync_peers.redeemed_at`, da-38eye): `sync chain list` /
`status` then name the copy it is JOINING through, which counts as its peer, and
bare `sync` or datum.day's leader resumes there (da-idw54).
Where both handshakes say `leads`, a redeemer is sent the chain's records before
the first round and holds them (`lead` in the wire crate, da_baqj2fba), so its
device list and its own admission show within seconds; each record still applies
only once the ops before it have, so nothing is admitted sooner. Meanwhile
`sync status` says «waiting for a device to admit this one» (`this.admitting`),
and the copy's own `rename` is kept in `_meta` `sync_describe_waits`, written
as its `describe` by the apply that admits it.

### Admission by the dialer's records

A member admitted since the serving copy last synced is no member of the chain
as that copy holds it (da-2u95o). Asked (`Reply::Prove`, to a dialer whose
`Hello` says it `proves`), the dialer sends its chain's records, and is admitted
when they make it a member: folded with the server's own (`Chain::load_with`),
each signed by its endpoint, and two kinds not read: a genesis, and a record of
an endpoint the server holds as revoked, which only that endpoint's clock dates
before its revoke. A member's are not kept, since the session brings every op
the server lacks.

A reader brings none but its own, so its records are kept (da-91wab): they wait
on whatever entry op of the inviter's the server lacks, and the server serves by
the chain they make meanwhile (`Chain::served`: the handshake, a reader's filter
in what it is sent and in the verify, `sync status`), while which ops apply
stays with the records applied. The waiting records it reads are all of them,
one held for its clock (`MAX_CLOCK_AHEAD`) as well as one held for a missing op,
so a member's admission dated far ahead opens a session before it applies and a
held revoke stops one (da-zo8ak): no hole, since a member is trusted to admit.

A dialer still refused is told so by name, with what fixes it: sync the refusing
copy with the copy that invited the other. datum.day's store does the same
through the hidden `sync pipe records` and `sync handshake --records`.

### Grants: a device joins with no ticket carried

`datum --db X sync chain invite <DEVICE> [--reader] [--as <NAME>]` (da-n0uj1.4;
`sync grant` until da-p76eu, no alias) returns at once where a bare `chain
invite` serves until redeemed: it writes an invite in X's chain, as a bare one
does, and its join link in a
`grant {to, eph, sealed}` record of another chain this install shares with the
device (the carrier): sealed to the device's key (X25519 of the Ed25519 keys,
AES-256-GCM, `chain::seal_grant`), so only it opens it, and relayed by every
member, so it waits for a device that is offline (default `--expires 7d`). A
grant is a message, written by any live member that is no reader, unsigned by
an admin even in a locked carrier. The device, after a bare `sync` of the
carrier, whichever session failed (da-ogje9), or on a `sync run` tick that brought a chain record, opens each grant
to it that no live copy of its own came into that chain by (its admission's
`via` is the grant's invite, so an expelled copy, never told, is admitted
again), and runs `chain join` in a
process of its own, the link on stdin, into `--as` or the granter's database
name; where that name holds data or another chain, `<name>-2` and on, never
touching it. An expired grant is said and joins nothing: invite again. `expel`
takes a member's device key prefix too.
A ticket lists the members its maker knew, and `--like` makes each before any
device has joined, so it names the granter alone. So a member admitted by a
grant, once its `sync run` serves that chain, writes its address once in the
carrier (`chain::seal_where`, one more `grant` record, to no device, a build
before it reads nothing of it), keyed by the chain's id alone so no other device
of the carrier reads it, and a device redeeming a grant of that chain dials
those after the ticket's: it joins with the granter off (da-kvp9q). A carrier's
own endpoints cannot admit it: each database has its own key.
datum.day's sync widget draws `sync grid` with a dropdown per cell and
«invite like…» per column (da-n0uj1.7); its CLI makes no ticket, so there a
grant seals the one the sync worker made for an invite `sync new-invite`
wrote (hidden `--ticket`, `--invite`, refused unless the ticket's secret is
that invite's), and `chain invite --like --defer` makes none, printing those
left for the page to make.

A grant not yet taken shows in `sync status` and `sync grid`, words and `--json`,
as far as each copy can read it (da-pofki, `seen` in `sync_grant.rs`). The record
carries it sealed twice, to the device and to the device that wrote it (`own_eph`,
`own_sealed`: no ticket), and its `expires` in the clear: so the receiver and the
granter say what of, whose, since when and until when; any other member of the
carrier says only that a sealed grant is there until `expires`, not what of or
whether it was taken; and none names the chain. Status shows it on the carrier's
database and the granted one, the grid in that chain's column, one no copy here
holds drawn for it (`held: false`), and a sealed one under the grid. The last grant
of a chain to a device speaks for the earlier; the granter knows it taken when its
copy holds the admission. An expired one says so until another replaces it: a
chain record stays for good. `sync status` opens the install's other databases
only when this chain holds a grant or an unused invite, and datum.day's reads,
one a sync, pass the hidden `--no-grants`: its grants are the grid's.

`datum --db X sync chain invite --like SRC [--devices <D>,…]` (da-n0uj1.5,
da-pvax0; `chain copy --from`, then `sync grant --like`, until each was cut, no
alias) is a
grant per device live in SRC's chain (or each `--devices` names), with the role
it has there; a filtered reader is said and left, its fields being SRC's. X in
no chain first starts one whose `genesis` takes SRC's admins, signed by one of
them. X in a chain takes grants only for the devices it lacks, signed by its
own admin (an `--admin-key` of another is refused before anything is written),
and never a second genesis. A passkey approves them ONCE (da-7bjai): the
genesis and every invite are one batch, whose approve link carries each record's
canonical JSON as text; the admin signs the digest of the list of their digests
(`chain::batch`), and each record carries that list as `batch` beside the `sig`,
so the fold takes a record only as the list names it (`approved` in
`chain.rs`). A key file still signs each record. `sync approve` writes a batch
link's records, a genesis first into a database in no chain.

### The command tree

The tree: `sync`, `status`, `grid` (every device against every chain this
install's databases are in, by device key and chain id, read only, da-n0uj1.3),
`pause | resume`, `diff <WHO>`, `refold`, `chain
invite [<DEVICE> | --like <DB>]` (below) `| join | leave | list | rename | expel [--unjoin] [--wipe] | ack | rekey`,
`admin list | add | remove`, `--auto | --no-auto` (`daemon install | uninstall`, da-tsna7), `daemon status` (a systemd
user unit / launchd agent running the hidden `sync daemon run`, which is `sync
run` for every chained db `known_dbs` lists; it and a backup timer name datum by
the link it was run through where one reaches it, so an upgrade that moves the link
and deletes the old version leaves them starting, and `status` says a binary that
is gone or is not this datum (da-tmmzh); only a link no one but this user and root
can change, each link on the way and the directories above owned by them and not
group- or other-writable unless sticky (a group may write that is this user's
alone, with no ACL, da-y30od), and otherwise the file, `status` saying
which and why (da-d1uhd); a copy's first `chain invite` /
`join` keeps a db opened by path in the registry under its absolute path, so
the daemon finds it too (da-zrl7n), and installs it unless
`DATUM_SYNC_NO_DAEMON=1`, and `datum install` and `datum upgrade` restart it onto a new binary; a `join`
installs it as it keeps the join and holds `<db>.joining` locked for its life, so the
daemon leaves that database alone until the `join` ends or is killed, and
then finishes a first sync cut short; an `invite` holds the same lock, so a
joiner is served by the `invite` that shows it and not by the daemon — whose
thread already serving the database steps aside on its next tick, da-8sah2, and a foreground `sync run` unbinds
until it ends, da-x5ynh; the
`invite` serves every member meanwhile, as the daemon would, da-dwm2y — and
a second `join` or `invite` on the database is refused while it is held,
da-apd52; a chained copy with none says so in `sync status`, da-qr7gz).

### Diagnosing a mismatch

A mismatch is diagnosed natively (da-n0ruf, `db/sync/diagnose.rs`). `datum sync
check` (`check`'s sync checker, run by no other, da-pxxbs) reads every row against its ops: an entry
whose applied ops fold to a row this copy lacks (`sync_orphan_ops`, an error:
what `db restore --hard` left before it dropped the ops too, da-95y4o), a row
that is not what its ops fold to (`sync_stale_row`, an error: `derived` as
storage writes it, which derives `verb` and `content_hash` itself, and the
`conflicts` column), each with its columns and both values, an entry whose ops
fold to no row storage takes (`sync_unfoldable`, an error naming it and why,
which the check reads on past), a row merged into another with rows merged into
it (`sync_chained_merge`, an error: a survivor reads its merged rows one step down,
and every merge points a row and what it supersedes at one survivor, da-rglep, so
it is a bug in datum), and in a chain a row no op covers (`sync_no_op`,
a warning: the next sync signs it). `datum sync refold` writes each stale row
again from its ops and signs none, so a correct copy is unchanged; orphans it
leaves as found, and `datum sync check --fix` deletes each (da-53whj): its row
written again from its ops and deleted as `datum delete` does, so the signed
`delete` syncs and every copy, one holding the row included, folds the entry
to the same tombstone. One whose identity a live entry holds (a slug logged
again, as a re-import does) it writes again from its ops and signs nothing
(da-t5kxx): merged with that entry, as every copy holding both holds them, since
a delete would take the live entry too. A refold
stays manual, since a row a write left without its op holds
the newer data and loses it: `--dry-run` names each row it would write, every
column old → new, and writes nothing (da-g8wj9).

A copy does the same when its rows were folded under an older fold rule
(da-sqpjt): `FOLD_RULE` in `db/sync.rs`, stamped in `_meta` `fold_rule` and
bumped by any change to what the same ops fold to, schema change or not —
`the_fold_rule_is_fingerprinted` fails on a change to that code until it is
bumped or recorded as none. A copy on the current rule reads one row. The
refold goes by hid, 256 rows a transaction, each stamping how far it got
(`<rule>:<hid>`), and never before the person's command (da_c0irki57): the CLI
runs two of those chunks after the command has answered, quietly, the next
command going on from the mark (`Db::refold_for_rule`,
`REFOLD_AFTER_A_COMMAND`). A row not yet refolded is what the copy showed before
the upgrade; what compares it with another copy (the state hashes, `sync_digest`,
`datum sync check`) refolds the rest first. A failure is said once, as it is
stamped. A build older than the stamp does not fold back, but each row it writes
lowers the stamp to its rule (a trigger of its connection's, so a daemon or REPL
opened before the newer build stamped too), and the newer build's next command
refolds (da-w13ei). From a numbered stamp it reads only the rows a rule can
reach (`CANDIDATES` in `db/sync/diagnose.rs`: superseded or superseding, more
than one create, a restore, a slug another hid's ops hold), its marks saying so
(`_meta` `fold_rule_narrow`) so a resumed pass stays narrow, and
`the_refold_candidates_are_reviewed` fails on a bump until the bump is read against
them; an unstamped copy reads every row (da-iy7q3ir1).

`datum sync diff <WHO>` asks one member over a second ALPN, `datum/sync-diff/1`,
which `serve` answers after the same handshake and a copy before it refuses:
state hashes, then a hash per row by hid, then for each hid that differs the row
and the ops each side holds (the hidden `sync pipe digest` / `held`, which are
datum.day's store too). It applies nothing on either side and records no
session. The sync tests' `converged` asserts `sync check` clean, so every
scenario that converges is its control.

### The wire crate and datum.day

The session itself is `crates/datum-sync-wire`, generic over a `Store`, and the
handshake's storage side — members, invites, admission — is datum-core's, so
datum.day syncs too: `web/src/lib/sync.worker.ts` runs the wire crate built for
wasm32-unknown-unknown (relay-only iroh) with the CLI as its store (hidden `sync
handshake` / `new-invite` / `endpoint-key` / `record-session`), and
`#lib/sync.ts` elects ONE tab per database to run the endpoint by a Web Lock
(`datum-sync:<db>`), which pushes on every tab's writes (`onAnyChange`).

A session is its copy's only while the file's endpoint key is the one it began
with (da-otz0d): a `db purge --leave`, `chain leave` or `chain rekey` under an
open session makes the file another copy, in no chain, which took the peer's
whole chain at the next round as a copy joining does. So core's `endpoint()`,
where what a session writes learns who this copy is, inside the transaction it
writes in, fails and mints nothing once the key is not the one the session bound
(`Db::sync_session_as`): datum-sync's `bind` binds a native session, and
datum.day's store runs each command as the hidden `sync --as <ENDPOINT> …`.
There too a session's file is at the schema its build writes (da-1tnup): once a
newer datum has migrated it, the session and `sync run` stop naming both
versions, and `sync daemon run` exits, for its unit to start the installed
binary.

`web/tests/sync*.test.mjs` run on a pinned local `iroh-relay`.

## Web app (PWA)

What you watch while you act sits right above what you act with, with
nothing between them, and what you read before acting goes above them both.
vividn, 2026-10-22, of the tutorial: «[nowview] [game] [fields widget]
[explanation] that way, as you're tapping and paying attention to the game,
you also have the nowview close by so that you can see what is happening
there without the explanation in between», and 2026-10-29: «move the title
and description of each game above the nowview». So each game's tab is its
title and what its shape of data is, over a nowview, over the game and the
collect widget with Undo beside it (`withNowview`, `layout/defaults.ts`;
`web/tests/tutorial-phone.test.mjs` holds the order); a new layout or widget is
laid out the same way.

- SvelteKit static adapter — no server-side rendering
- Svelte 5, runes only (`$props`, `$state`, `$derived`, `$effect`, snippets,
  `onclick`, a callback prop for an event): `compilerOptions: { runes: true }`
  in `web/vite.config.ts` (da-ul23i), so the old syntax does not compile
- A component reads no top-level binding before its declaration during init
  (`$effect.pre`, a top-level call, the functions they call): `vite dev` throws
  where a build inlined the constant. `web/tests/initorder.test.mjs` walks each
  script's reads (da-1oi8w); declare the binding higher
- The real `datum` CLI is the only runner: `datum-cli` built for
  wasm32-wasip1, one WASI process per command in `web/src/lib/db.worker.ts`
  (`cli.ts`, `wasiFs.ts`), its SQLite file in OPFS. There is no SQL, parser
  or renderer in TypeScript — every pane, the widget bar (`fields --json`),
  the tail table (`tail --json`'s `columns` and, for its state cell alone,
  that row's three state values), /now (`now --bare`) and the
  gear's «Backups» (`db backup -`, and plans' `db backup --to` into a
  process's `/data/stage`, whose files a `run` hands in and gets back)
  are CLI commands through `run(argv)`. The CLI decides what is drawn, and
  the page may draw what it decided (vividn agreed, 2026-10-26, da-0e06p):
  the day strip's ruler from `axis_ticks`, and the nowview, which lays a
  crop of the day's data layer (`dayview --data-layer`: the day by
  instant, a second a unit, at no box's size) under the CLI's overlay
  (`nowview --overlay`: the picture with no data, no database opened) and
  paints its now strip with the block each lane holds at now
  (`#lib/nowcrop.ts`), so a stretch or a pan asks for the overlay and no
  data. A zoom asks for its window's overlay as it goes, and its rule and
  labels stand in for the stretched ones (`graftAxis`, da-gy4xz), so the
  release moves no label. The strip draws its rows from the same layers, scaled to the band
  (`bandOf`), held outside both widgets by date in `#lib/dayLayers.ts`
  (da-m6i2a), so neither asks for a day the other drew; a day the clock
  changed in is the CLI's own picture of its row, its lanes bent along the
  change. What TypeScript does
  hold is the transport: carrying those files to an S3-compatible bucket
  (`#lib/s3.ts`, SigV4 on WebCrypto, the browser straight to the bucket
  under its CORS), each device under a folder of its own,
  `client-<client id>/`, with its own index, so no two devices write one;
  restore lists every device's folder and the older backups at the top
  (da-help3). A device's tabs take
  backups one run at a time, under the `datum-backups` Web Lock (da-u050c).
  A command a reader runs also carries `--show json` (`echoArgv`
  in `web/src/lib/echo.ts`), so the bottom bar and the CLI widget PLACE the
  CLI's own action echo — action, hid, id, info, data — instead of
  parsing its printed lines; a command with no echo falls back to them.
- The bottom bar is the page's command line AND its status line
  and the SEAM between the dashboard and the history, read as a terminal
  is: an OUTPUT section over an INPUT section on the foot of the page,
  `--output-height` (one strip entry tall, its four lines at the strip's
  smaller `--output-font`, and one line more where the page has room,
  da-7xp82) and
  `--input-height` (2.9rem) on the shell. The input is one row — the mark,
  the clock with seconds at every width, `❯`, the box with its time-cursor
  pills, which stand to the RIGHT of the box and never over the `❯`, going
  off the screen's right edge and coming back on the box's own sideways
  scroll (text and pills are ONE strip in one scrollport, `.field` and
  `.run` in Prompt.svelte); the output is the last command's result as one
  section per document (`+N` opens a modal when they do not fit), each
  command as wide as its documents and each document's time on a line under
  its field and state, cut where the CLI's `info_time` says (da-7xp82). The row's
  items are centered in the whole input section, and folded a command
  answers in the tab at its far right, in six characters (`#lib/tabWord.ts`:
  `UPD,SW`, `UP,S,C`, `U,S,C+`), each action in the color the CLI paints the
  tag (`Outcome::hex`, carried as `action_color` on `--show json`), fading, or
  a `FAILED` or a red `ERROR!` that opens the output on a tap. The `❯` is a button (`commandsOpen` in `#lib/bar.ts`,
  da-xw655): pressed, it turns a quarter, fills, and slides the command
  widget up over the output section at its height, its buttons larger
  circles in one row scrolled sideways (da-qzzox), a swipe or a wheel on them
  theirs and never the bar's (`data-own-gestures` in `#lib/grip.ts`,
  da-m9zo7) nor a tab's (`data-pans="x"`); the `❯` again, Escape,
  a run (`pressWithPills`, the output then showing it) or a choice that
  fills the line takes it away. OVER the bar is the history, oldest first and the
  newest nearest the input (`#lib/BarLog.svelte`), its rows scrolling as
  a terminal's do. The CLI widget (`cli`; the `repl` kind until da-mwp4m,
  which a stored layout still opens as it) is that history as a pane, and
  a root tab that is the CLI alone (`/cli`, `/repl`) draws no output
  section at all: the widget is the output there.
- The root tab bar (`#lib/layout/RootBar.svelte`, da-mt32t) is the top of the screen, over the
  page: from the left the gear, help, the tabs and `+`, and what sync says on the right.
- THE SCROLLBACK STANDS IN COLUMNS (`#lib/scrollback.ts`) in the CLI
  widget; the bar's log is one command a line (CliScrollback's `lines`, da-0b2vy) — the aim:
  "the output of a single entry should be narrow enough to comfortably fit
  2 on mobile side by side". As many entries abreast as fit at the width an
  entry's lines WANT (194px, measured), and never fewer than two wherever
  two clear what an entry NEEDS (160px, measured against the width it
  starts being cut at): a 390px phone gets two, a wider box more, a box
  narrower than two columns the single column it always had. The CLI cuts
  nothing to pay for it — it has the vertical room the bar's fixed band has
  not, so a line too long for its column wraps (`.doc.all` in Doc.svelte);
  a command whose answer is the CLI's own printed text — a table, a drawn
  day, an error — takes a whole row at the width it was printed for. Each
  command is a frame, the command on the frame's top border and the time it
  ran on its bottom one, its undo a `↶` in a gutter at its left (da-hbpkw), and each entry it echoed a frame inside it labelled with its hid
  and, for a CREATE, the shape it stores, for any other action that action's
  word (da-nafql), its time over its field and state over its
  data (`CliEntry.svelte`, `Doc.svelte`, da-hxjrk), on every surface.
  A command stepped back by its `↶` shows the `revert`'s answer in its frame, and
  a `↷` to step it forward. An UNDONE says what it changes (`render/diff.rs`): `−` on every line of a
  create taken back, struck through too, `+` on every line of a delete taken
  back, and an update's arrows reversed, `new ← old`.
  `tests/scrollback.test.mjs` takes both measurements again against the
  built app.
- THE BAR RESTS IN THREE STATES (da-0b2vy): CLOSED, the SINGLE ROW (the
  output strip over the input), and FULLSCREEN, where the log fills the page
  to the top, one command a line, the newest its last line next to the
  input. The strip gives way the moment the bar is past the notch (`lifted`,
  da-6lqa6), not at the ceiling: the newest takes the whole width at the
  log's foot and the commands before it rise behind the dashboard's edge, the
  pull revealing them; crossing the notch either way, the commands on screen
  flow to their new places (FLIP, 200ms), not under
  `prefers-reduced-motion`. A drag
  anywhere on the bar, or a wheel over it, moves a state the way it went;
  the one handle (da-pnxug) is a tab at the far right, reaching up into the
  swipe strip, closed or at the row, which opens the row or closes it (da-d4tqt, da-k5kwu, da-sz4f6), and on the box PageUp goes closed →
  row → full and PageDown back. HOW FAR OPEN the bar is, is ONE number of
  pixels (`reveal` in `#lib/log.ts`) that three boxes are sized from — the
  page itself never scrolls; the NOTCH is `--output-height`, the CEILING the
  top of the page. A release glides by `speed * TAU` (`rest` in
  `#lib/detent.ts`, no fling threshold) and rests in a state: one within
  `DETENT` (24px) of the notch or the ceiling takes it, a coast never crosses
  a state either way — the SNAG, so a throw down from full stops at the row
  and a throw up from closed opens it — and otherwise the gesture's
  direction picks between the two states either side. Every settle is one
  ease-out cubic leaving at the finger's own speed, and a thrown one lasts
  140–200ms, so a swipe is done within 250ms of the lift (vividn,
  2026-10-29: «With a swipe this should happen all in 200-250 ms»); a
  pull to clear starts only on a touch whose first 8px go across, not up or
  down. Every screen starts at
  the row, and the fold is remembered per device. Full, `close history`
  (pinned at the foot of the log), Escape, and at the top of the history a
  wheel up or a finger swiping down that starts there each collapse it to the
  row. NB `touch-action: pan-x` is on `.field` as well as the bar: the
  value resolves only up to the nearest scroll container, so without it the
  browser claims every drag that starts on the box.
- `?db=<name>` names the DATABASE the page runs against (`web/src/lib/database.ts`): the name becomes the CLI's `DATUM_DB` at the
  one seam (`run` in `run.ts`), outside argv so `raw_input` is what was typed
  (da-7xne1), so no caller carries it, and a caller that
  names its own database keeps it — which is what leaves the layout store's
  `--db _internal` alone, layouts being the device's and not the database's.
  Nothing is set at the default, the query is the whole of the state
  (it survives a reload, links and `goto` carry it, nothing is stored), the
  tab is named after it, and `_internal` or a path is refused with a notice.
  The worker persists whatever database a command NAMES — it reads the name
  out of argv and env as the CLI does and opens a handle for `<name>.db` — and the
  cross-tab refresh is keyed by it, on the names `announceChange` already
  carries.
- A burst takes the database files for itself (sync access handles) under
  the `datum-cli-files` Web Lock, so tabs take turns fairly and none is the
  owner. Back-to-back commands share one acquisition: the handles
  and the lock are kept while jobs wait in the worker's queue, and given
  back when it drains or once a burst has held them 250 ms, so a tab beside
  it is never made to wait for the whole burst. What a process reads of a
  `.db` is kept for the next (`cached` in `wasiFs.ts`), across a release
  too while the file's size and change counter are unchanged, and the CLI
  holds SQLite's lock for a connection's life on wasm — a private window
  pays ~1 ms an OPFS call, and a command made hundreds (da-o3sns). The SQLite header's change
  counter (offset 24) decides whether a process wrote, which is what
  `web/src/lib/changes.ts` tells the other tabs. A browser that refuses the
  handles gets a database in memory for the tab, which keeps going back for
  the file and moves its rows and their history across with `db backup -` and `db ops
  export --vouch` / `db restore - --merge` (da-fx82w) (a bare restore REPLACES, tombstoning what the backup lacks).
  SQLite runs in rollback-journal mode under the shim (WASI has no WAL); a
  journal left by a killed process is rolled back by the next one, which
  takes SQLite's `unix-none` VFS: its WASI default, `unix-dotfile`, read a
  connection's own lock as another's and so never saw a journal as hot, and
  a write cut short read as «malformed» for good (da-dfmg8).
- Service Worker caches app shell for offline use — the shell, everything
  `$app/manifest` lists, and Vite's separate worker bundle (the database
  worker and datum-cli.wasm), which that list does not know about and which
  the `datum-worker-precache` plugin in `web/vite.config.ts` enumerates
  instead. `web/tests/offline.test.mjs` reloads the app with the network
  down and logs an entry, so the precache cannot silently lose a file
  again.
- The page never waits on the CLI to draw (da-bhudz): the first command
  after a deploy can be a schema upgrade, a minute on a big history. The
  shell draws the tree it last drew on this database (`loadShell`,
  `draft.ts`) before asking anything, each widget's last output is laid over
  it, at full brightness, until its answer lands: nothing dims while it waits,
  loading, syncing or drawing (da-bqcdi) — the widget mounts once the bar can
  take a command, so the bar's reads queue first (`layout/Stale.svelte`, in a closed
  shadow root so no locator finds it; `ready()` in the tests waits the
  copies out), and `Waiting.svelte` says «Opening your data…» or
  «Upgrading your data…» once the first answer is a second late — the
  upgrade heard by the worker as the pre-migration backup is created,
  which the worker keeps in OPFS beside the database (da-hse93).
  It stays until the bar is ready, and at any time says «Another
  datum.day tab or window is using your data» while another tab has held
  the files' lock past a second (da-89kom): the one wait with no deadline,
  which a tab the phone froze mid-burst could make forever (suspected,
  not reproduced).
- No Background Sync: the service worker caches the shell and syncs nothing.
  A push runs in the page's workers, so a tab closed before it ends sends
  nothing until the page opens again (da-2w0md measured it, and says what a
  service worker could and could not do here)
- The page is a LAYOUT TREE, not a grid (`web/src/lib/layout/`):
  panes hold widgets or splits of panes, each pane has tabs and draggable
  borders, and its bar reads maximize · tabs · edit buttons. No pane wears
  a title (da_vmp1152r). Two MODES (da-vvcxc, `mode.ts`). In normal mode
  nothing moves the tree: no border is a handle, no edit button is drawn,
  and a pane has no menu; a tap on the open tab renames it. LAYOUT MODE is
  entered by a hold let go where it was, or a right click, the menu key or
  Shift+F10, on the OPEN root tab (a hold that moves still reorders,
  `reorder.ts`), and is drawn loud: the page hatched, every outline the
  accent, a big handle in every gap. There every pane draws its edit
  buttons along the top of its frame — Change Widget, Split, Break out, a
  `⋯` holding the whole list (`arranged`: Rename, `Widget options ▸` with
  Reset widget, the widget's OWN OPTIONS and the layout's acts), `+`, `×` —
  and the open tab's name opens Change Widget, Split, Close tab. Nothing
  moves a pane's bar: a stored one on another edge stays there. Its ways out
  are the modified tab's ↺ (left) and ✓ (right), and the same two around
  the input bar's «modify mode» pill (da-00c29): ✓ or Enter applies (the
  draft this device keeps, a reload too, the tab's dot until its Save),
  ↺ or Escape resets. Every widget is `inert` and dimmed meanwhile
  (TabBody's `still`), as are the bar but for its pill and the other
  tabs, the `+` and the gear, which only drag. A pane of several tabs has
  no `×`: its `⋯`'s Close tab closes one (da-k5hu5). ONE MODE AT TWO
  SCOPES (da-k5hu5): a hold on a pane's MAXIMIZE in normal mode — the app's
  one hold, `web/src/lib/hold.ts`, a right click its desktop twin — enters
  the mode at that widget's scope (`editing.pane`): that pane alone is
  unlocked (`fixed` in Layout.svelte) and wears ↺ and ✓ either end of its
  buttons, every other pane's bar and widget, and the root tabs, dimmed and
  inert; the pill, Escape and Enter as at the tab's. A scope whose pane goes
  widens to the tab's. The `contextmenu` is eaten on the maximize alone, so
  a reader still gets the browser's menu over a pane's content, where text
  is selected and copied. One builder, `menu.ts`, one order, two ways to
  draw it — `named` (the root tab's) and `arranged`. The root's `+` is drawn
  in either mode. The maximize is the frame's one mark, 24px (`BIG`), at
  the pane's upper right whatever edge its bar is on, hanging 7.5px out of the
  outline and 16.5px over the content's corner, which `--under-top` tells a
  widget to keep its own controls clear of; a pane of several tabs has a row
  of its own on its bar's edge instead, its tabs sharing the width, ruled
  apart. `chromeOf` counts either.
  A WIDGET OPTION IS SESSION STATE (`session.ts` + `options.ts`):
  the kind declares it in the registry, the menu draws it inline — a
  switch is a `menuitemcheckbox` that turns over without closing the menu,
  a choice a submenu of words — and setting it changes what THIS TAB shows
  and never the layout. So does a widget moving a setting of its own
  (nowview's − / +, the strip's handle): `Layout.svelte`'s `on:change`
  goes to the session too. The one writer to the tree from the widget's
  side is «Save options with layout», which only appears when something
  is held and which the reader has to choose — so «a widget's own
  controls never modify the layout» is true by construction rather than
  by a guard. The
  overlay is the DIFFERENCE from the tree, keyed by layout + tab + widget,
  pruned when a tab closes or its widget is changed, and kept across a
  reload on this device's `localStorage`, never synced (da-ray91);
  `Reset widget` drops it along with writing the kind's defaults.
  The contract is `types.ts`; the pure operations and the canon (no
  single-child split, no empty pane, ratios sum to 1) are `tree.ts` (`tests/tree.test.mjs`, node); the
  widget kinds and their components,
  floors and settings are `registry.ts`; today's page as data is
  `defaults.ts` (a desktop and a phone tree), which a first visit opens as
  the third of four root tabs (da-u7vz8, da-uzi5x, `fresh` in `shell.ts`):
  `welcome`, a widget saying what datum is in a line and pointing at the
  tutorial, the docs and the source (short since da-uzyih.19; what it taught
  is the tutorial's Introduction, `Basics.svelte`), `setup`, the setup
  widget (da-rgyq8; `track` and `field` open it), `collect`, that page, and
  `dayview`, the day strip alone; the one live store is
  `current.ts` (`layout` + `apply`), which the header's save/restore
  controls fill from the draft or the saved layout. `engine.ts`
  owns the epoch and routes a widget-bar press through whichever CLI widget is
  mounted. `Pane.svelte` inside a frame renders body-only and hands its
  title slot and alarm up to `PaneFrame.svelte`. Tests find a pane by its
  `data-title`; the old grid's area names live on as classes of the cells.
  A saved layout lives in one of TWO stores (`store.ts`): the
  person's own in `_internal`, and whatever a `[[layout]]` block in a kit
  installed into the DATA db — an ordinary `layout` entry carrying its
  `kit_id`, so it syncs to every device of that database. A listing says
  which (`builtin` | `user` | `kit:<name>`); a save shadows a kit's or a
  built-in's name, `Reset layout` goes back to the kit's tree, and
  `designedFor` decides which of two same-named layouts wins on THIS
  device and orders the chooser — it never hides one. Which device this
  is, `mobile` or `desktop`, is decided ONCE, by the screen it first opens
  on, and kept in `localStorage` (`device` in `shell.ts`, da-lsjs9): a
  phone turned on its side keeps its trees, and «Reset default layouts»
  decides again.
  A KIT SHIPS WIDGETS TOO (da-gh37k): a `[[widget]]` is a `command` that
  only reads (`WIDGET_READS`, or a kit command that runs a view) and a
  `row_action` that only logs (`WIDGET_ACTIONS`), refused at install
  otherwise, and no code; kept in the kit's own `kit:<name>` entry, so
  only the database it is installed in offers it (Change Widget, the `kit`
  kind, `KitWidget.svelte`). It draws the command's `--json` rows from
  their `row_cells` in their `row_color` and `row_background`, and a tap runs the row action,
  each `{column}` that row's value.
  A kit COMMAND may be a `script` (da-et0lm): datum command lines run in
  order in its database, each `{arg}` filled from its `args` (a missing
  one refuses before any runs; one no arg names refuses the install), a
  `readline` line reading until Ctrl-D, the first line refused stopping
  it, named by number and text. Never a shell, and native only yet
  (`kit_script` in `repl.rs`).
  A NEW DEFAULT IS OFFERED, ONCE (da-cr0w2): a change to what a first
  visit opens is a sentence appended to `NEW_DEFAULTS` (`defaults.ts`), and
  a device that started before it is asked at boot (`offerDefaults`,
  `shell.ts`) — the sentence, then «Use the new layout», which is «Reset
  default layouts», or «Keep mine». Either is remembered per device; a
  first visit starts on the newest and is never asked.
- The tail pane is `tail -w` (`web/src/lib/TailTable.svelte`):
  its box decides the row count (`tail -n <n>`, n from a hidden probe
  row's height, never from the drawn table, and never under `tail`'s own
  10: a shorter pane scrolls, pinned at the newest, and agrees
  with the CLI widget's `tail`; nothing is asked until the box is taller than
  the header), scrolling to the top pages
  the rows above in (`tail -n <page> --above <oldest row's hid>`, the
  CLI's bound in the listing's own order, `at ?? create_time`,
  so a timeless row pages in at its create time, da-mhcla, da-2vgj1;
  capped at 300 rows) with the
  reader's row anchored, and a write while scrolled up keeps the place
  and shows `↓ new`. `web/tests/tailwatch.test.mjs` holds it to that.
  It follows the page's selection (da-lqz3j): an entry or an instant not
  held is listed around (`tail --above` / `-t`, then `head --below`) and
  centered, an instant with a white dotted line over the first row after
  it, and the rows under a listing short of the live end page in as the
  reader scrolls down; a range narrows it, `--since` and `-t`, as the field
  pill does; cleared, it goes back to the live end
  (`web/tests/tailfollow.test.mjs`).
  Its STATE cell is the one cell not taken whole from `columns` (`web/src/lib/StateCell.svelte`), and the reason is NOT that the page
  renders it differently — it renders it the SAME. A state transition is
  THREE values in the row — `previous_state`, `state`, `following_state` —
  which on a terminal are the `[LEAD][body][TRAIL]` trio, and the row now
  carries all three PAINTED: `previous_state_cell`, `state_body`,
  `following_state_cell`, which concatenate to the `columns` cell byte for
  byte. The page draws those three in order and adds only what a terminal
  cannot — the state's name on HOVER, and a box it can select. The author's rule:
  "The previous and following states should just have the colors, not the
  full text — just like the CLI. Really mirror the CLI here. The
  rerendering in the web is just for some niceities and being able to
  select." An earlier take drew the edges as WORDS and cost the column its
  alignment (a transitioning row's chip sat 70px right of one that did
  not); a color block is ONE CHARACTER WIDE whatever it stands for, so the
  raggedness has nowhere to come from. ⛔ `white-space: pre` on the edge is
  load-bearing: the CLI's slot is a painted SPACE, and a lone space in a
  `<td>` collapses to zero width with its background set and nothing drawn.
  `web/tests/statecell.test.mjs`.
- The chart widget (`layout/ChartWidget.svelte`, `#lib/chart.ts`, da-xv7ti)
  draws one key of the fields chosen over time, from `tail F --json` a
  field: a number key as a series a field, points and a line of their mean
  per day, week or month; any other key its values counted per bucket,
  stacked, a bar a field. Its fields and keys are `offered` options
  (`layout/types.ts`): choices read as the menu is built from what the
  widget has read (`offers`, `layout/options.ts`), a field set's words
  switches that keep the submenu open. Time is the lived wall clock, as
  below.
- A day is drawn in LOCAL TIME AS IT WAS LIVED (da-1v9gp), the author's
  rule: "if you see 10am somewhere it actually meant it was 10am when it
  was experienced regardless if your timezone, location, or dst has changed
  meanwhile." `dayview` cuts a day on the wall clock of `db.zone_timeline`
  (the zone its entries were logged in, the host's only with none), into
  one `DayviewSpan` per UTC offset (`day_spans`, `commands/dayview.rs`), on
  an axis that is always 00:00 to 24:00. A forward jump leaves clock times
  no span covers, a hatched `.dead-zone`; a backward one lays two spans
  over the same clock times, and the layout gives each a lane
  (`RenderedSpan::lane`), which blocks narrow into as `<path>`s. Each end
  inside the day is labelled `UTC+n`. The SVG is one `g.day-data` per span,
  each a straight axis, so `timeAt` (`#lib/hover.ts`) reads a press against
  the span it is over (`stretchAt`), and each says its clock, `data-offset`
  in seconds east of UTC, which the hover tip tells a mark's time by and
  not the browser's (da-3ctgr). `web/tests/dayjump.test.mjs`.
- The dayview strip is a stack of days, not one band: today is at the
  bottom — the last band of the scroller, or pinned under it by the
  widget's «today frozen at the bottom» option, which is off by default
  and has no button in the pane (da-2hd21) — and a quarter of yesterday
  shows over it, past a 3px seam, with the `+` on today's top. The days
  before it are stacked above, as many
  as the strip's box SHOWS (the height comes from the container,
  the day height is a `dayHeight` prop with a `change` event, and the
  strip keeps nothing in `localStorage`) — but the stack HOLDS a fortnight
  at least, however short the box, which is the past the reader scrolls
  back through (the two numbers were one, so the whole scroll
  range was the single partly-revealed day and the strip moved 38px and
  stopped), a picture of one day per band through the seam: the day's
  data layer scaled to the band (`#lib/dayLayers.ts`, da-m6i2a), the days
  it lacks asked in one `dayview --data-layer --pictures` run with the
  nowview's (da-p5lyt), a scroll up a fortnight beyond the top with them,
  and the geometry beside them. Every band is drawn at the same width and
  day height, so the hour gridlines, the strip's own, land on every band;
  a day the clock changed in is the CLI's own picture of it (`bandArgv` in
  `web/src/lib/panes.ts`). When the band above
  today is not the day before it, a jagged `<button>` between them scrolls
  yesterday back down. A change re-draws today alone: each earlier day on
  screen is checked by one `dayview --data-layer --digests` run, the
  SHA-256 of each day's layer, and asked for again only when its held layer
  differs (da-efxk5). Each finished day's layer is kept past a reload too, in
  IndexedDB (`#lib/heldDays.ts`) by database and date, a month of days:
  a reload draws the earlier days from
  there and asks for today, and the same digest check redraws a kept day
  only once it is on screen and its picture changed, a newer datum's
  drawing included (da-crq76).

## Migration from original datum

The original datum uses CouchDB JSON documents. Backup format:
```json
{ "backupTime": "...", "docs": [...CouchDB docs...] }
```
Each doc has `data.field`, `data.occurTime`, `data.state`, `data.dur`, `meta.createTime`.
A doc with no `data` wrapper has them at its top level, `meta` beside them or not (v2's `DataOnlyDocument`, da-rwcha);
with no time of any kind it slugs on its `_id`.
Migration: `datum db v2import --from backup.json`

## Running tests

```bash
cargo test              # all crates
cargo test -p datum-core
cargo test -p datum-cli
```

Add tests for new behavior.

A test logs at a day other than today: `cargo test` refuses `-t 10:00`, `-d today -t 10` and
`start_time=9am` (`DATUM_TEST_REFUSE_BARE_CLOCK` in `.cargo/config.toml`, da-5kpsw), since today's clock
lies ahead of now or behind it by the hour CI runs at, and an entry ahead echoes FUTURE. Write `-y -t
10:00`; a test whose clock is the point sets the variable to `0` and holds the hour itself (`future_echo.rs`).

## Integration branches

Work too big for one PR, many beads under one epic that should land on staging together, is built on a branch of
its own, `integration/<name>`, so it can move fast, and lands on staging in one PR at the end, squashed. The first was the
tutorial (epic da-uzyih, `integration/tutorial`), landed by #1616 and retired on 2026-11-06; no branch is open now, and
the rules below are for the next one. vividn, 2026-10-22:
«shorten the turn around time for integration branch work … we'll do one big PR at the end to merge the integration
branch into staging later, that will go through a deeper check», and «I want this integration procedure to be
generally applicable in the future, not just for this tutorial development».

- **The permit.** A branch is opened by one small PR into staging adding its entry to
  `.forgejo/integration-branches.toml`: the branch, its epic, the web tests its work reaches, and its default review
  level. The file is under `.forgejo/`, so the PR is vividn's to approve, and that approval is the permit:
  `.forgejo/CODEOWNERS` requests his review on any PR changing `.forgejo/` or `.github/`, and staging's rule blocks
  the merge while that request is open, however many other approvals the PR has
  (vividn, 2026-10-22: «like an integration permit or something … it requires approval from me to establish a new
  integration section»). The crane or the mayor then cuts the branch from staging; `integration/*` takes no direct
  pushes from anyone else. When the branch has landed, a second PR removes its entry.
- **CI, in four layers**, all from staging's ci.yml, which every branch inherits when it is cut:
  1. A PR into a listed branch runs the shared light job: the CLI's build, the wasm module, fmt, clippy,
     svelte-check, the Rust tests its diff reaches (the test map), and the web tests its entry lists. Minutes, not
     the web suite's forty.
  2. A sync (the crane's merge of green staging, on `sync/integration/<branch>-<sha>`) runs the same job on the merged
     tree before it lands, with no Rust tests; a push to the branch, the sync landing too, runs it with them.
  3. Each night `integration-nightly.yml` (05:20 UTC) dispatches ci.yml's full job at every listed branch's tip,
     holding nothing; vremya reads the runs and files a red as a bead under the epic.
  4. The final PR into staging runs staging's CI as any PR does.
- Each bead under the epic carries a review level, a label set when it is filed (vividn, 2026-10-22: «for certain
  issues/beads you could flag if they needed a certain amount of reviews»). The default follows what it touches,
  and whoever files it, or vividn, may raise it. A PR whose bead carries no label is treated as `review/canary`:
  - `review/light`, the default for the branch's own files: the PR merges on the branch's CI. `integration/*` needs
    no approval. Its workflow files are NOT protected there (a protected file refuses every push that changes it,
    the crane's syncs of staging included), so a bead that changes `.forgejo/` or `.github/` on the branch is
    `review/hero` and goes to vividn by convention: the `integration/*` rule asks for no approval, so nothing on
    the forge holds such a PR there.
  - `review/canary`, for a change that reaches shared code (app code outside the branch's own files, a crate): the
    PR waits for the canaries' round, and only a fault they find holds it.
  - `review/hero`, for data, sync, storage, security, or whatever vividn marks: vremya approves before it merges.
- The canaries review every PR into the branch, `review/light` too, without holding the merge: their verdict may
  arrive after it («canaries should run anyway, even if the branch gets merged so that future nits can be beaded»).
  vremya also reads what lands, in batches. A fault found after the merge becomes a bead that must close before
  the final PR. A nit becomes a bead under the epic naming its files, and is done by the next bead that touches
  them («scooped into other issues to avoid slowing things down», vividn). A fault is a finding that, left in,
  makes the branch wrong to use (wrong behaviour, lost or corrupted data, a broken build or test, a security
  hole); style, naming, wording and «a better way to do it» are nits.
- Two beads that change the same files get a dependency between them, so their PRs don't collide.
- The crane merges green staging into the branch, a merge commit pushed with no PR, so the final merge has little
  to reconcile. It lands once the light job is green on it; a red is fixed on the branch first, and a conflict goes to
  a can as a bead.
  Until the crane's sync is confirmed live, a sync is by hand: a PR from `sync/staging-into-<branch>-<sha>`,
  carrying a bead under the epic, of green staging only (the last commit whose push CI passed), merged as a merge
  commit, never a squash.
- The final PR, from the branch into staging, gets the deep check: staging's CI as any PR there (the Rust tests
  its change can reach, by the test map) and the full suites when it lands, the canaries, vremya's full gate over
  the whole diff, and a read of the entire branch.
- **It lands as one squash commit**, never a merge (vividn, 2026-11-04: «integration branches should land as squash
  commits to avoid this dance next time»): #1616 merged `integration/tutorial`, putting its 180 commits into
  staging's history and its version height from 2503 to 2684, and staging was rewritten before main took it. Its
  beads closed as each PR merged into the branch, so a squash loses none. A sync INTO a branch stays a merge commit, since
  the branch must carry staging's history, and so does the crane's repair of a staging diverged from main.

## Pre-submit

Before opening a PR, run the gate:

```bash
bash scripts/mq-check.sh
```

A can's gate runs six web files at nice 10, whatever the caller pinned, and adds a
line to `$TMPDIR/datum-gates.log`. So run the gate, `--full` if you need the whole
suite, rather than `pnpm test` with `DATUM_TEST_CONCURRENCY` pinned, which that log
never sees.

It runs what CI would run for this PR, by the same selections (da-678rb), and
prints which tests and why, so a PR description can say so. For Rust: `cargo
xtask check lint`, then `scripts/check-changed.sh --no-tests` (`cargo fmt
--check`, then clippy, build and doc tests scoped to the crates you touched plus
their workspace dependents, on a workspace-root config change or when the
closure is most of the workspace the whole of them), then the tests `cargo xtask
testmap select` picks. For `web/`: `pnpm run check`, then the files `node
web/scripts/testmap.mjs select` picks, through `DATUM_TEST_ONLY`. A PR into an
integration branch (its fork point is on one the permit lists) runs that entry's
`web_tests`, as `CI (integration)` does, with the PR's own edited test files. For
docs alone, nothing.

Where the selection says the whole suite (a stale map, a shared file, CI itself),
or picks more web files than `MAX_LOCAL_WEB_FILES` in the script, a can runs the
PR's own new and edited tests, prints the reason, and passes: CI runs the rest
and is the verdict, and the box is shared. Whatever the selection, a change under
`web/tests/` runs the rules over every test file's source first (`READS_TESTS` in
`web/scripts/testmap.mjs`: `wait-caps`, `testmap-pure`), with plain `node --test`, no
build, about 2 s (da-riuti). `--full` (or `MQ_FULL=1`) runs the
closure's whole crates and the whole web suite, as the refinery's verdict always
does (`*/alchemiter`); `--dry-run` prints what would run and runs no check. Do not
run `cargo test --workspace` or `scripts/check.sh` for a localized change. CI on a PR runs the Rust tests
its change can reach by per-test coverage (`cargo xtask testmap select`
against the `testmap` branch's map of a staging commit, da-fnt3v) — for
`README.md`, a `docs/*.md` or `web/static/agents.md`, the tests that read the docs (`DOC_READERS`,
da-1nqv4), which docs alone run nowhere else, and for a file the release key is quoted in the test
that reads it (`RELEASE_KEY_QUOTES`, da-mc8b1) — and
everything when the change is a manifest, a build script, CI, a non-Rust
file under `crates/` or the map is missing or stale; the job log names each
test or the reason. Staging runs the full workspace, and that is the safety
net for what a scoped run cannot reach.

A PR's web tests are the NARROW rule's (da-6akb0qt1; vividn, 2026-12-10: «staging can catch the full run a lot more
gracefully»): the test files it adds or edits (0 hops), those naming a changed `web/src/` or `tests/support/` file
by an import or a path (1 hop) or naming a module that imports it (2 hops; vividn, 2026-12-10, two of twelve
staging reds were two hops out), those reading src/ or the build as data, and the lists and rules above; three
hops or more is staging's. `select` prints each file's hops. A `Web-Tests: all` commit trailer, or the
`web-tests/all` label as of the PR's next run, selects by the map instead, below.
By the map, a `web/src/` file selects by its changed lines (the skip rule, da-9msgc, measured in shadow by da-17v3h on the
`testmap-shadow` branch): a line selects the tests that ran the innermost function around it, the file's whole set
outside every function, and nothing for a comment or an insert of definitions alone at a module's top level (da-wps2i). `select` names each
file it skipped; staging's full web run catches what it misses.

A PR's CI runs no web suite for a change under `crates/` (da-q587o): one that
changes only `crates/`, docs and markdown runs none and only checks that the
CLI still compiles for datum.day (`node web/scripts/build-cli-wasm.mjs
--check`), and one that also changes `web/` runs the web tests its `web/`
change selects. A change under `crates/datum-core/src/migrations/` also runs
the web tests that upgrade a file (`UPGRADE_TESTS` in `web/scripts/testmap.mjs`,
da-ako1r), as a schema bump reaches every browser's next open, and one to
datum.day's sync store (`crates/datum-sync-wire/src/`, core's `db/sync*`, the
`sync` commands) the web tests that start a relay (`SYNC_TESTS`, a list a
test holds to every file calling `startRelay(`, da-33tn8). Staging's full
run is what tests any other crate change against datum.day. So a change under `crates/` that alters what a command prints or
accepts — its `--json` shape, its text, a flag, an error — looks for that
command's callers in `web/src` (`git grep -n '<command>' web/src`), runs the
web test files that reach them (`DATUM_TEST_ONLY=<a file listing
tests/<file>.test.mjs, one a line> pnpm test`), and changes the web too where
it reads the old shape.

## Dependencies

A new or changed dependency waits for vividn (da-jks33; vividn, 2026-10-31: «Adding a dependency should be a
carefully deliberated event»). `.forgejo/workflows/dependencies.yml` runs `scripts/lockfile-check.py` over
`Cargo.lock` and `web/pnpm-lock.yaml` against the PR's merge base. Any third-party package added, or changed in
version, source or checksum, puts `review/steward` on the PR and names them in a comment, and the merge gate then
waits for his APPROVED at the head. Where every one is a patch bump from the same registry that a published advisory
names affected at the old version and patched at the new (RustSec's advisory-db, the npm registry's advisories), the
label is `review/hero` instead, the comment naming each advisory; any failure fetching or reading them holds for him
(da-ftorw; vividn, 2026-11-19: «Yes advisory-driven patch bumps can skip my click»). A patch bump no advisory names
rides with one that does when that one's new lock entry depends on it, as url 2.5.9 requires form_urlencoded 1.2.3
(da-qv5so, vividn, 2026-11-30), and a PR held out of the lane says which line in its job's log. A removal asks nothing. A `git` source in `Cargo.lock` is red, approved or not.
Holding a PR through that label is the gate's, not the forge's: a merge that does not go through `ct pr merge` is
held only by staging's own rule. A label left after the dependency has gone from the PR is taken off by hand.
`review/steward` is not exclusive on the forge, so it and `review/hero` stand together; the job fails if that
setting is lost (da-6125t).

`minimumReleaseAge` in `web/pnpm-workspace.yaml` is a week. pnpm 11.4 refuses a version younger than that on `add`,
picks the newest old enough for a range, and fails any install, `--frozen-lockfile` too, on a lockfile that names
one. An urgent fix goes in `minimumReleaseAgeExclude`, which vividn approves as that file is his. The pinned cargo
(1.97.1) has no such delay, nor has stable (1.99.1): `registry.global-min-publish-age` arrives in Rust 1.100
(da-6wsr6). CI's cargo builds run `--locked`; `scripts/mq-check.sh` and `check.sh` are local and do not.

## Building

```bash
cargo build --release -p datum-cli   # produces target/release/datum
```

Test a branch's datum only through `just sandbox` (`eval "$(just sandbox)"`, then `d …`), or with HOME itself
scratch. Never run a branch build against the default db, yours or anyone's: it migrates what it opens.

Never type a literal invisible, control or non-ASCII space character (no-break space, zero-width space, ESC…):
write it as an escape. mq-check refuses the literal, and the cannery hard-pauses some.

### Signed releases and rotating the key

Each push to main publishes the prebuilt binaries with a SHA256SUMS signed
by minisign (`.github/workflows/release.yml`, the secret key in the GitHub
`release` environment). `release/minisign.pub` is the public half, built
into every datum by `include_str!`, and `datum upgrade` refuses a release
that key did not sign, trusting no line of SHA256SUMS before (da-0b55k).
Each binary goes up under its build's name, `datum-<arch>-<os>-<sha7>`, with
the signature as `SHA256SUMS-<sha7>.minisig`, and SHA256SUMS, which names them,
last (`release/publish.sh`, da-mzhau): install.sh and `datum upgrade` take the
name from it and check that build's signature, so a run cut short, or a cache
serving the previous SHA256SUMS, leaves every install on the previous build. The fixed names go up after it, for a datum from
before build names to upgrade by.
The signature's trusted comment, which minisign signs too, is the build's
`datum --version` line, and a plain `datum upgrade`, the daily one and `datum
check`'s update check take a release only when that version is newer than
their own, saying «up to date» otherwise: a stale cache, or an older signed
release served as the latest, downgrades nothing, and `--to` installs an older
one by name (da-izpys).
A binary trusts only the key it was built with, so a new key ships in a
release still signed by the old one: change `release/minisign.pub` (and
its copies in `web/static/install.sh`, `README.md` and
`web/static/agents.md`, which a test holds to it) in one commit while the
old secret still signs, and switch the secret, made with `minisign -G -W`
(no password: the job cannot type one), only once that release is out. A binary that skips it refuses every later
release, and is reinstalled with install.sh. A test build may trust a
throwaway key (`DATUM_TEST_RELEASE_KEY`, read only under datum-commands'
`test-util` feature); a release build has no such door.

A release is KEPT, by version, at each build that raises the sync floor and
the build before it (da-ec8y8): `release/kept-tags.sh` names them,
`.forgejo/workflows/kept-releases.yml` tags each `v3.<minor>.<height>` on the forge
(never moving a tag), and the mirror's tag runs `release.yml` into a release
of that tag, never pruned, and `deploy.yml` into datum.day at
`/v/3.<minor>.<height>/` (`DATUM_BASE`), whose service worker keeps a cache of its
own. `datum upgrade --to 3.<minor>.<height>` installs one, verified as the latest is
and refused unless it prints that version. Each floor raises the minor
version (`Cargo.toml`'s minor is `SYNC_FLOORS.len()`, a test holds it), the
patch staying the commit height. Where the minor moves, the build before is
also tagged `v3.<minor>`, its minor's last, so `datum upgrade --to 3.<minor>`
reads that release, or the latest while that minor is the current one.

## Web app dev

```bash
cd web && pnpm install && pnpm run dev   # localhost:5173
pnpm test                              # the seam suite (builds first)
pnpm run test:fixtures                 # recapture the CLI-parity fixtures
```

The browser runs `datum-cli` itself, compiled to wasm32-wasip1 by
`pnpm run build:cli-wasm` (pinned wasi-sdk and binaryen, fetched into
`target/toolchains/`) and loaded through the WASI shim vendored in `web/src/lib/vendor/`. What
the page supplies is what a shell would: argv, stdin, `TZ`, a client id,
`FORCE_COLOR=1` (there is no tty), and `HOME`/`DATUM_DB` inside the
preopened `/data`. The module is NOT committed: a binary cannot
merge, and every CLI merge conflicted every other open CLI PR on it. A
push to main whose crates no `wasm` commit has yet builds one onto the `wasm`
branch (`.forgejo/workflows/wasm.yml`) — `datum-cli.wasm` plus `SOURCE`, the
main sha it is for; it commits only what it built, never what it fetched — and `web/scripts/ensure-wasm.mjs`, the `predev`,
`prebuild`, `precheck` and `precheck:watch` of `web/`, puts one in `web/src/lib/wasm/` like a build product
in `target/`: it keeps the one there if its crates are this tree's, fetches
the `wasm` branch's if this tree's crates are the merge-base's with
`origin/main`, and builds otherwise, printing which and why. The branch is a
cache for dev and CI: nothing checks its bytes, so deploy, on the push to
main, always builds from its own checkout (`ensure-wasm.mjs --no-fetch`,
da-8gps3). It lives under `src/`
rather than `static/` so the app reaches it as a `?url` import and Vite
emits it content-hashed under `/_app/immutable/`: a runtime artifact must
not have a stable name, because the service worker serves precached names
cache-first and `deploy.sh` marks hashed assets `immutable` for a year, and
together those handed a returning browser the previous deploy's module to
run the current deploy's JavaScript against. `deploy.sh
--check-dist <dir>` is that rule on its own.

Reusing a module built elsewhere is honest because the build is
byte-reproducible: it remaps the absolute paths rustc and clang bake into
the bytes. The fixtures are still committed, and `build-and-test` re-runs
`pnpm run test:fixtures` and fails on any byte of difference.

A branch cut before the module stopped being committed still carries `datum-cli.wasm`, and rebasing it
conflicts once (modify/delete). The fix is `git rm
web/src/lib/wasm/datum-cli.wasm` — no rebuild; nothing commits the module
any more.

`web/tests` drives the built app in a real browser and asserts through
`run(argv)` — the one seam every region of the app goes through.
`tests/parity.test.mjs` compares what a given argv stores in the browser
against what the native `datum` binary stored for the same argv, and
`tests/stdout.test.mjs` what a script of commands PRINTS, byte for byte
after masking hids and write times. Both are hard assertions: the browser
runs the CLI, so there is nothing for an exemption to excuse. No other test
quotes copy: it checks what the words do, and a refusal for the fact it names
(`docs/web-conventions.md` rule 22, da-cqhk5). Needs a headless browser once: `npx
playwright install --only-shell chromium`.
