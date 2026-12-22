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
  the value read kept as `extra_metadata.asserted_base`; on `update`/`merge`, the entry's own (da_ui3toh2l). `datum check keys` replays the history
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
so its picker draws no `end`, and says the `zone` it holds, which datum.day's Settings place's «Track timezone» (the chooser's «settings») reads: opt in, a click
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

### SQL only reads
Raw SQL from outside, a view's or `datum sql`'s, runs through `Db::execute_read_only` alone (`db/view.rs`): a write
there would skip the op log, unsigned and never synced. Add no second guard; a refusal names its guard.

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
A locked chain's admin act from datum.day goes through `syncAct` (`syncView.ts`): run with empty stdin, the
approve link read off stderr, the passkey's code to `sync approve`. A command whose stdin carries data cannot ask so:
give its signing a command of its own, as `sync vault pin` is `keep`'s (da_3jzb5m1x).
`asks()` in `datum-cli` names the commands that ask about an entry they found
and so run on a snapshot from the start (`ask_first`); a command that asks only
sometimes, a log, stays out of it and pays nothing when it does not ask.

### A backup carries the history
A backup's entry lines are followed by every op the database holds, its history (da_iewtbe66), and
`db restore` applies them as `db ops import` does. Code that reads a backup's lines as entries takes
`--current`, or the header's `entry_count`.

## Sync architecture

How Easy Sync is built, peer to peer over iroh — signed ops and their fold, conflicts, the session and
its handshake, the chain and its admins, filtered readers and writers, passkeys and the account record,
expel and purge, grants, joining, diagnosing a mismatch, and datum.day's sync worker — is
[docs/sync-architecture.md](docs/sync-architecture.md). Read it before any change under
`crates/datum-sync-wire/`, `crates/datum-sync/` or `crates/datum-core/src/db/sync/`, or to the vault,
and change it in the same commit as the behavior it describes.
Every `docs/**/*.md` ships in datum.day's bundle (the docs widget), so none names a test lever's
`localStorage` key: `web/tests/prodlevers.test.mjs` fails on one in the production build.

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
- A transition that acts by direction is `in:`/`out:`, never `transition:`, which hands it `'both'`; and an outro
  the block reopens during plays back in on the same elements, so the intro undoes what the outro set; a menu portaled out of a block shut in the same tick it outros stays
  until the outro ends, so shut it a `tick()` first (`slide` and `create` in `layout/DbPicker.svelte`, da_2gz885lm)
- A `:hover` rule is written plainly: the build puts it under `@media (hover: hover)` (`datum-hover-guard`, `web/vite.config.ts`), since a phone
  keeps `:hover` on what a finger last touched. Never write `:is(:hover, …)` or `:not(:hover)`: the whole selector goes under it.
  `app.css`'s `*:hover` alone stays outside: it keeps Chromium from moving a touch to a neighbor (da_h71t52ut)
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
  Settings' «Backups» (`db backup -`, and plans' `db backup --to` into a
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
  its field and state, cut where the CLI's `info_time` says (da-7xp82). A command's
  printed text there (a table, `sync status`) is a chunk a document's size, its first lines cut by a `…`
  that opens the whole in a sheet (`RawChunk.svelte`, da_hrii1g0k); an error keeps its last lines. The row's
  items are centered in the whole input section, and folded a command
  answers in the tab at its far left, «ACTION time field state», up to 80% of
  the bar, a shared action or time said once, the field and state cut first
  (`#lib/tabWord.ts`, da_u6ng35af), «recent» with none, each action in the color the CLI paints the
  tag (`Outcome::hex`, carried as `action_color` on `--show json`), fading, or
  a `FAILED` or a red `ERROR!` that opens the output on a tap. The `❯` is a button that opens the output
  section and shuts it, turning a quarter and filling as far as it is open (da_zyy0ghv5, da_qtkrvhn2). A pill added while the
  output is open, or the setup form's commands, slide the command widget (`commandsOpen` in `#lib/bar.ts`,
  da-xw655) up over the output section at its height, its buttons larger
  circles in one row scrolled sideways (da-qzzox), a swipe or a wheel on them
  theirs and never the bar's (`data-own-gestures` in `#lib/grip.ts`,
  da-m9zo7) nor a tab's (`data-pans="x"`); Escape,
  a run (`pressWithPills`, its answer in the tab), a choice that
  fills the line or the `❯` shutting the output takes it away. OVER the bar is the history, oldest first and the
  newest nearest the input (`#lib/BarLog.svelte`), its rows scrolling as
  a terminal's do. The CLI widget (`cli`; the `repl` kind until da-mwp4m,
  which a stored layout still opens as it) is that history as a pane, and
  a root tab that is the CLI alone (`/cli`, `/repl`) draws no output
  section at all: the widget is the output there.
- The root tabs are a bar of destinations (`#lib/layout/RootBar.svelte`, da_ny50xf4t): at a phone's foot,
  under the input bar, a rail down a wide screen's left. The tabs are ONE ordered list, its first `placed` (shell.ts,
  kept with the list) on PAGES a swipe, a dot or PageUp/PageDown turns, the slot the last page's last place
  (da_3bm7lfg2); a page shows (da_i6mpb36b): `BAR_TABS`, six, at a phone's foot between a flat top line and a curved foot (`--sag`,
  its foot and each tab's cut from `curve` in RootBar.svelte, da_768vsrv1, da_k6s1nekc), the database's name (Brand.svelte) centred under its middle and the clock and ISO date on its top
  line, and down the rail as many as fit, the name at its foot and the clock before the input bar's `❯` (da_3ly03xq7).
  A resize changes only how many. The last place is the slot: its «⋮» at its right edge opens the chooser of every layout not on the bar, the list's past it
  first (no single widget, which Change Widget's chooser has), and «+ New layout», a pick swapping it, the old one
  first past the bar; whatever opens a layout from elsewhere lands there (`swapIn`), and a tab's «Choose layout»
  swaps that tab. A root tab is never closed. Under 368px each tab is its icon.
  A tab's inline style is `seat(place)` alone, the place a fraction while it is dragged or slides aside: `reorder.ts` rewrites the whole of it each frame, so nothing else goes in a tab's `style` (da_zakusoko).
  While an on-screen keyboard is up (`keyboardUp` in `routes/+layout.svelte`) a phone's foot is the clock and the date alone (da_qk7ed55i).
  The brand's ▴ swaps the tabs for the device's databases in the same places, each its name in its `colorOf` accent,
  the last «⋯» every database with whose each is and `new database`; the brand again brings the tabs back
  (`DbPicker.svelte`, `picking` in `#lib/dbPool.ts`, da_mrpfl0fl). Over the page a top bar: «datum [beta]» over its version, «? help», and status on the right.
  A layout's `icon` and `input: false` (no input bar, a person's «Input bar» switch; no built-in hides it) are root keys, saved as `tall` is.
  A screen gives the bar a role with `role` (`#lib/bar.ts`): its placeholder, and Enter its own; Fields' list reads the bar's `text` as its filter (da_8yxtotzd).
  A root tab behind one with `input: false` that shows the bar is drawn already short of it (TabBody's `barred`),
  so it comes in front without a jump, and the bar slides up 200ms (`leaving` in `routes/+layout.svelte`, da_fnhwvum4).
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
  the one handle (da-pnxug) is a tab at the far left (da_yzp8l5zj), reaching up into the
  swipe strip, closed or at the row, which opens the row or closes it (da-d4tqt, da-k5kwu, da-sz4f6), a swipe
  across it the strip's, up or down the bar's (da_u6ng35af), and on the box PageUp goes closed →
  row → full and PageDown back. HOW FAR OPEN the bar is, is ONE number of
  pixels (`reveal` in `#lib/log.ts`) that the output and the log are sized from — the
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
  touch on the strip whose first 8px go across scrolls it, up or down moves
  the bar, within 20° of vertical (`swipeAxis`, `#lib/grip.ts`, da_esg5w8hb); one leaning further does neither. Every load starts closed; the output and the log open OVER the
  dashboard, never shrinking it, and a press outside them closes both
  (da_u6ng35af). On the output section's left end while it or the
  log is open, one column, each half the section's height: Open CLI, which opens
  the log full and reads Close CLI, in the same place, while it is open, over
  «hold to clear», which clears the scrollback once held 4 s (da_cbk4t21n, da_1gl60w6z, da_if7mtkfc); no tap or swipe clears.
  The log's last row alone gives them their column, and stays at its foot as the rows above, as wide as the page, scroll.
  Close CLI, Escape, and at the top of the history a wheel up or a finger
  swiping down that starts there each collapse it to the row. NB `touch-action: pan-x` is on `.field` as well as the bar: the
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
- The Fields tab's open page is the field pill, never a state of its own (da_69ufnlrt). The bar's pills are the URL's `#fragment` (`back.ts`, da_gb8m39zo), read once
  at load: a `pushState`/`replaceState` given `''` drops it, so `back.ts` passes `here()`. At load it only fills
  what storage did not bring back, never a locked pill, so the load writes no storage.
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
  `web/src/lib/changes.ts` tells the other tabs. The tab whose sync wrote is told only by
  `announceHere`: a session's or a vault pull's apply calls it, or its panes never redraw (da_0ln86829).
  A pane's own read may write (a stats cache, a kept day), so `onAnyChange` hears those too: a person's writes here are `ran`'s (da_oygk2b8e).
  A browser that refuses the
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
  and the open tab's name opens Change Widget, Split, Close tab. A pane of
  several tabs' `⋯` puts them at its top or its foot (`Tabs at the bottom`,
  da_2wejs10m); nothing else moves a pane's bar, and a stored left or right one stays. Its ways out
  are its TOOLBAR's (da_ivka0y1y, RootBar.svelte), laid over the input bar
  and, on a phone, the tabs: the layout's icon and name boxes at its left,
  a `⋯` with the rest of its settings, and Save and Cancel while something
  changed, Back alone while nothing has. Save or Enter writes the layout
  (a rename too, under the new name), Cancel, Back or Escape put it back.
  Left of them the save's version: ← lays an earlier one out, Save reading
  Revert, and «Factory default» under it a shipped tree, each written
  nowhere until Save (`showVersion`, da_wvwkgi0q).
  Every widget is `inert` and dimmed meanwhile
  (TabBody's `still`), as are the other tabs and the slot's «…», which only drag. A pane of several tabs has
  no `×`: its `⋯`'s Close tab closes one (da-k5hu5). ONE MODE AT TWO
  SCOPES (da-k5hu5): a hold on a pane's MAXIMIZE in normal mode — the app's
  one hold, `web/src/lib/hold.ts`, a right click its desktop twin — enters
  the mode at that widget's scope (`editing.pane`): that pane alone is
  unlocked (`fixed` in Layout.svelte) and wears ↺ and ✓ either end of its
  buttons, every other pane's bar and widget, and the root tabs, dimmed and
  inert; the input bar shows a «modify mode» pill between ↺ and ✓ too
  (da-00c29): ✓ or Enter applies (the draft this device keeps, the tab's
  dot until its Save), ↺ or Escape resets. A scope whose pane goes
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
  A setting a widget's own buttons move needs no `options` entry: one declared
  there joins every menu `layout-menu` and `widget-tour` list item by item.
  The contract is `types.ts`; the pure operations and the canon (no
  single-child split, no empty pane, ratios sum to 1) are `tree.ts` (`tests/tree.test.mjs`, node); the
  widget kinds and their components,
  floors and settings are `registry.ts`; today's page as data is
  `defaults.ts` (a desktop and a phone tree), which a first visit opens as
  the third of four root tabs (da-u7vz8, da-uzi5x, `fresh` in `shell.ts`):
  `welcome`, a widget saying what datum is in a line and pointing at the
  tutorial, the docs and the source (short since da-uzyih.19; what it taught
  was the tutorial's Introduction, its Home since da_26ge15ui), `fieldlist`, the fields
  widget, where the setup form opens in the list's place (`setupShown`, da_zv4oi7r4: the setup
  tab is gone, and a stored `setup`, `track` or `field` tab or kind opens as it), `collect`, that page, and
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
  `kit_id`, so it syncs to every device of that database. The person's
  own goes to the DATA db too, with no `kit_id`, while its «Synchronize
  changes to this layout» is on, which alone decides it (`homeOf`,
  da_lir27l76): a row in `_internal` is off and shadows it. A listing says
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
  The ENTRY MODAL (`#lib/EntrySheet.svelte`, da_0ruluai2) is the one way to
  view, edit and step back one entry: its edits save as ONE `update` (`key=`
  takes a key out), its History reverts with `revert <hid> --to-version N`,
  and a `writes` of false offers neither.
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
- A field's spec edited away from the setup form (the field page's basics, da_b6sqpx7k) is held whole and written as
  ONE `setup F --from-json` when the edits go quiet or are left, and held in localStorage until then
  (`hold`/`flush`/`recover`, `layout/basics.ts`): a burst of edits is one undo, and a reload loses none.
- A widget's commands for what is selected draw no write action while `readOnly` (`#lib/readonly.ts`, this
  copy a sync reader) is not known `false`: not disabled, absent (vividn, 2026-12-15). One store, read once a database.
- On a fine pointer, a printable key typed outside a text entry, a dialog, the commands and modify mode focuses the input
  bar in the window's capture phase (`typeToBar`, PromptBar.svelte, da_sq96wcz1), so the key lands there: a one-key
  shortcut elsewhere never sees it, and needs a text entry, a dialog or an exception there.
- A command button is one look: `button.command.round` in `app.css` with `CommandsWidget.svelte`'s exported `face`
  snippet, the commands widget's and Collect's field actions alike (da_gmuc22iu); a new one uses both.
- Undo's mark is `UndoIcon.svelte` (its drawing in `undoIcon.ts`) wherever undo is drawn, `redo` mirrored, never a `↶` glyph; a press on a command's
  undo goes through `stepButton` (`layout/engine.ts`), so its box and the bar's undo are busy or refused together (da_l19cs81q).
- WebKit takes an SVG text's `transform-box: fill-box` to start at 0,0, not where the text stands: scale a text about its own
  x and y, set as its `transform-origin` (`anchorTexts`, `#lib/dayLayers.ts`, da_4qoeqwys).
- A press that places or scrubs a time snaps to `pxStep` (`#lib/nowpoint.ts`): a minute, or the coarsest of 30, 15, 5, 1 s
  no wider than `STEP_PX` (8 px mouse, 16 touch), and a span's length to the same step, or the start pill drifts (da_ev2qhpep).
- A run spends the very pill objects it took (`clearUnlockedPills`, `#lib/bar.ts`), so a pill standing in the bar is never
  mapped to a copy as the page refreshes: what follows the listing, its color, is read as it is drawn (`Pill.svelte`, da_vv2pt60n).
- A field's symbol is one look: `#lib/Mark.svelte` with `FieldButton`'s `glyph` and `stripes`, a change's ▨ drawn
  striped in its states' colors (da_1ktj8m9m); a new place that shows a field's symbol uses it.
- A field's color drawn as a word, icon or line on the page goes through `fieldInk`, and what stands on a fill of it takes
  `inkOn` (`#lib/ansi.ts`): a stored color may be as dark as the page (da_bcxqqszq).
- The chart widget (`layout/ChartWidget.svelte`, `#lib/chart.ts`, da-xv7ti)
  draws one key of the fields chosen over time, from `tail F --json` a
  field: a number key as a series a field, points and a line of their mean
  per day, week or month; any other key its values counted per bucket,
  stacked, a bar a field. Its fields and keys are `offered` options
  (`layout/types.ts`): choices read as the menu is built from what the
  widget has read (`offers`, `layout/options.ts`), a field set's words
  switches that keep the submenu open. Time is the lived wall clock, as
  below.
- A widget asks for a series in ONE run, never a run a point: each run is a WASI process, ~20 ms on a desktop
  and several times that on a phone, so the analyze widget's sixty `stats` a bin took 1.3 s where one
  `stats F --bin day --since D --json` takes 0.13 s (da_7bltkksx). Missing a flag for that, add it to the CLI.
- Every tab stays mounted and takes the epoch, a root tab behind a second after the page settles (`lag`,
  Layout.svelte), so a widget whose reads are many (analyze: a `stats` a bin) waits for `tab-shown`, the
  store TabBody.svelte sets, true while its tab and every one around it is in front (da_xz5pu22k).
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
A bare `-y` (no `-t`) is a full-day entry: a second `occur f -y` is the same entry, NODIFF, so give each its own `-t`.

CI is four jobs in `ci.yml`: a gate, then `CI (cargo)` and `CI (web N/M)` side by side, each rerun alone, then
`CI (cargo + web)`, the verdict the merge gate reads. Web is as many legs as the gate counts, a ship
each, on a PR as on staging (the selection's time over a leg's concurrency, a leg each 15 min, at most 4), the
selected files dealt by time (`web/scripts/shard.mjs`, da_3a27yrr8), so no web file may need another's run. Every failed test is retried once in its job; a retry that
passes is green only for a test `scripts/known-flakes.txt` lists (`RETRIED <test> (<issue>)`), and any other stays
red, marked `flaky, unlisted: <test>` (da_bop9hspo).
`CI (cargo)` and `CI (web)` each post `ci/estimate/<job>` after their selection and `ci/actual/<job>` at their end,
always `success`, for the town's board (`web/scripts/ci-estimate.mjs`, da_oslbc4fu): a new test step adds its seconds to
`CI_TESTS` as the others do, or its time is counted as the job's tail. The gate posts `ci/estimate/run`, the whole run's
wall time over its legs (`runEstimate`, da_uq1al74i), and each `ci/actual` names its `ship=` (`$SHIP` from the runner's env).
On a PR, the last step of `CI (cargo)` and of `CI (web)` runs the tests the PR adds or changes on its parent
(`scripts/fail-before.sh`, da_flrfm50p), and the verdict job edits one PR comment naming each that passes there: a
report, never a red, since a correct PR can add a test that passes before it.

Behind a script's `&`, run datum-cli's tests as `env --default-signal=INT cargo test …`: the shell has such a job ignore SIGINT,
and `script_cmd`'s Ctrl-C test then waits for good.

A datum-cli test spawns the binary through `common::datum()`, never a bare `Command::new`: it sets a scratch HOME,
one per test, and unsets DATUM_DB and the other dirs that would reach the runner's own files
(`every_spawn_has_a_scratch_home`, da_3gbkx9tn).

A web test that something draws at once counts animation frames from the press, not ms: one frame's cost is
the runner's, and a loaded CI runner took 107 ms over a first-frame draw (`undo-instant.test.mjs`, da_tfuz42zy).

A control that goes at a finger's lift (`pointerup`) leaves the tap's click to whatever it lay over, a root tab say: call
`swallowTail` (`#lib/hold.ts`) as it goes (da_z5mvgzxx).

A loaded runner's click may come up `HOLD_MS` (450 ms) after it went down: a press held that long eats its click
only where the hold acted (`reorder.ts`), and a test of a click that must stay one gives it `{ delay: 600 }` (da_ap2uxdt4).

A web test that drags to select text starts the drag on the text itself (`dragged` in `tests/support/syncactions.mjs`):
one starting in a box's padding selected nothing, and one over a button presses it, so a label's unselectability is
read as Ctrl+A reads it (`taken`, da_m8g7devf).

A web test that asks whether a command ran reads the bar's receipt, `window.datum.bar.last()?.ranAt`, never a count of the
output's `.prompt-bar .group`: a press outside the bar glides the output shut, and its groups go with it (da_j4ryvtb0).

A web test's `click()` scrolls to what it clicks first, so it passes on a control scrolled out of sight: where a person must see it,
assert its box is on the screen before the click (`fieldbasics.test.mjs`, da_4w7f0v9y).

A web test's `locator.count()` waits for nothing: wait for one element drawn as late as those it counts, or `until` the
count, first (`fieldbasics.test.mjs`, da_of9w066u).

A web test's `getByRole` skips what is `aria-hidden` or `display: none`, never what is only `inert`: a box kept on screen
inert for a slide out is found beside its successor, so the app marks it `aria-hidden` too (the leaving bar, da_j2a70qai).

The bar's output strip runs newest first from its left, by Open CLI and Clear (da_y1ey0y09): in a web test the newest is
`.group:first-child`, and the older commands mount behind it, on the right.

A web test that answers a read through `setRunner` after a reload loses to a widget that asks it as it mounts: `readOnly`
(`sync status`) is asked once a database, and Collect asks on mount. Boot on a `desk` without that widget (da_mn7qoa2c).

A web test pinch-zooms with CDP's `Emulation.setPageScaleFactor` (Chromium only), and a touch's points stay CSS px: zoomed, the
browser pans the view under a drag and the point under the finger hardly moves until the view meets its edge, so drag
toward the edge it rests at (`layout-swipe.test.mjs`, da_qy7a92jo).
In a local run that drag may be Chromium's overscroll back, which lands the page on `about:blank` behind the app, not a
missed tab: log `framenavigated` before reading the tabs (da_38m2uxnf).

A web test that scrolls after a real touch panned the box waits for the pan's `scrollend` first, armed before the `touchEnd`:
the coast after the lift goes on through a `scrollTo`, and moves the box off it again (`bar-strip.test.mjs`, da_z6vu8t64).

A datum-cli test that needs Dropbox runs datum-sync's fake in process (`datum_sync::vault::dropbox::fake::Fake`, the
`test-util` feature), each copy pointed at it by `DATUM_DROPBOX_API` and `DATUM_DROPBOX_CONTENT`.

A web test that goes back or navigates itself (`page.goBack()`) after closing a modal awaits `window.datum.history.settled()` first: the
modal's own back may still be on its way. Opening a root tab needs no wait: the app puts a late back right (da_ugb0n3c9). A back is done once `landed` has read it from `page.state`,
which SvelteKit sets a task or more after the popstate, never at the popstate itself: a push between the two is the entry it lands
on (`back.ts`, da_mepfza39).

A web test served at `AT_DATUM_DAY` (a passkey's) reaches the loopback sync relay only once its context grants
`local-network-access` to that origin: Chromium's Local Network Access refuses a public origin's request to 127.0.0.1,
which the page reads as «reached no relay» (`synclogin.test.mjs`, da_xn25dqg6).

A web test that opens on a first visit's tabs takes `home: ON_COLLECT` (`support/app.mjs`), read from the app's `FIRST_TABS`
(`layout/firstTabs.ts`), and on the day strip as a tab of its own `ON_DAYVIEW`: never a list of tab names of its own (da_0ccbux5q).

A web test that keeps the database worker's queue busy asks with a new argv each time: `run.ts` answers a pane read
already out, or kept from before, on the main thread, and the worker never sees it (`syncfirefox.test.mjs`, da_cnxxgkab).

«Is this red mine?», of a web test: `scripts/base-test.sh tests/<file>.test.mjs [xN] [--staging]` runs it N times at the merge
base (or staging's tip) and N at HEAD, each in a clean worktree, and shows both columns with the box's load (da_qtffywgm).

Install the browsers with `pnpm exec playwright install` in `web/`, never `npx`: npx's newer Playwright fetches other
builds and removes the pinned ones as unused.

A Firefox web test skips, and its file passes, where Firefox is not installed (`# skipped`, `support/firefox.mjs`): a local pass says
nothing of Firefox until that count is 0, and a bug of no one engine gets a Chromium leg beside it (da_t1l3aj6d).

A web test that orders two tabs' commands by the `datum-cli-files` queue holds the other tab's worker's messages back
(`holdable`, `dbrename.test.mjs`): a count of pending requests cannot say whose one is, and a pane's read queued first takes
the tab's command ahead with it (da_04fcsje7).

A web test that reads a menu filled as it opens (the root bar's «…») waits for `[role="menu"]:not([aria-busy="true"])`,
never for a row: a row drawn at once says nothing of the rest (`busy` on PaneMenu, da_xa6xcmlt).

A web test reading the stored root state (`datum.layout.root.v1`) compares the keys it is about (`names`, `active`), never the
whole object: pages' `placed` broke three files that did (da_eej2y9mh).

A web test that measures a widget's box reads `.host[data-widget=…] > section`: the `.host` is `display: contents`, and its
`boundingBox()` is null.

A web test that opens something answered later (a popup's promise, `pickField`) keeps it on the window and returns
nothing, `page.evaluate(() => void (window.__p = …))`: `evaluate` awaits a promise it is handed, and the test hangs.

Where Playwright's WebKit cannot be had, Debian's can: `apt-get download` `webkit2gtk-driver` and what `apt-get -s install` adds, `dpkg-deb -x`
them, and run `WebKitWebDriver` under Xvfb in a `bwrap --ro-overlay` of `/usr`. Its screenshot repaints: grab the display to see what is on screen (da_4qoeqwys).
It keeps a mark's old box when only its `transform-origin` changes under a standing scale: set the origin before the gesture you measure (da_4w6296ma).

A provider's fake that datum-cli's tests share with a crate's own is std and serde_json alone, and the test includes it
by `#[path]` (`sync_net/vault.rs`, OneDrive's Graph fake): no feature or crate carries test code into the binary.

A sync_net test whose served copy prints to stderr after it is up keeps `up()`'s reader: `let (_runs, _says) = up(&a)`.
Dropping it (`_`) closes the pipe, and the server's next `eprintln!` ends its session, «stream finished early» (da_0umsppw4).

A test step in ci.yml's `cargo` and `web` jobs runs its suite under `scripts/first-red.mjs` with `RED_TOKEN` (which it keeps from the
tests): at the first `not ok` or nextest `FAIL` it posts `ci/first-red` on the head, naming the test, while the run goes
on, and the green verdict job takes it back (da_pko55211). A new suite step does the same; a new output format is a line in its parser and its test, `xtask/tests/first_red.rs`.

nextest's reports (a profile's `junit.xml`) land in the workspace root's `target/nextest/<profile>/`, whatever
`CARGO_TARGET_DIR` says: `scripts/testmap-build.sh` read them from under its own target dir, and copied nothing (da_m9rwipbq).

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
`node web/scripts/test.mjs` runs against the build already in `web/build`; `pnpm test` (and the gate) builds first, so
after a `web/src/` edit run one of those, or `DATUM_TEST_LEVERS=1 pnpm run build`, before `test.mjs`, which refuses a
build made without the levers (da_1tt0reyh).
The preview the tests open serves `web/.svelte-kit/output`, not `web/build`: a build swapped or edited by hand in `web/build` tests nothing (da_h71t52ut).
Run one web run at a time in a worktree: the gate and a `pnpm test` beside it both build into
`web/.svelte-kit/output`, and each fails the other's build.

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

CI's compile cache (sccache), cargo registry and pnpm store are read-only to every job, push or PR: a
writer outside the runners fills them from staging and main tips, and no job ever holds a key that
writes (`scripts/ci-cache.sh`, da_3ix3uldz). A cargo step added to ci.yml hits only what that script's
`build` compiles too.

A PR's web tests are the NARROW rule's (da-6akb0qt1; vividn, 2026-12-10: «staging can catch the full run a lot more
gracefully»): the test files it adds or edits (0 hops), those naming a changed `web/src/` or `tests/support/` file
by an import or a path (1 hop) or naming a module that imports it (2 hops; vividn, 2026-12-10, two of twelve
staging reds were two hops out), those reading src/ or the build as data, the whole-page tests for any `web/src/`
change, and those reading the whole build for a `docs/` one too (`WHOLE_PAGE`: every word a page draws, every
file a build emits, which no import shows, da_0m700k3c), and the lists and rules above; three
hops or more is staging's. A changed file with no reader at either is named in the PR's fail-before comment with the map's
count of the tests reaching it, for a reviewer to ask for them (da_g6wye27f). `select` prints each file's hops. A `Web-Tests: all` commit trailer, or the
`web-tests/all` label, selects by the map instead, below: adding the label runs the PR's current head again, with no
push, once the run in progress ends, and any other label runs nothing (da_0lu14yf9).
The trailer is git's only in the message's last paragraph, beside `Co-Authored-By`: a line above a blank line is body
text, and the narrow rule runs (#2582).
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
test holds to every file calling `startRelay(`, da-33tn8) and those that run a
chain command without one (`CHAIN_TESTS`, held to every file `CHAINS` matches:
`sync chain`, a seeded `_chain.sql`, a support helper running one; da_mctc0zn5). Staging's full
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

A caller that tells one error from another matches a `DatumError` variant, never a message's prefix: a wrapper
that rewords the text turns it into another error with no compiler complaint (`ChainRefused`, da_fiqu2r53).

`json!` and `serde_json::Value` print their keys sorted (no `preserve_order` here): tell a JSON line's kind by
parsing it and reading a key, never by the text it starts with.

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
patch staying the commit height. The web fixtures name the minor they were captured
with (`capturedWith`): a floor runs `pnpm run test:fixtures` too, or CI is red. Where the minor moves, the build before is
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
the person's username and device name (`DATUM_USERNAME`, `DATUM_DEVICE_NAME`, from
`localStorage`, which a chain's name for the copy overrides), `FORCE_COLOR=1` (there is no tty), and `HOME`/`DATUM_DB` inside the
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
(`docs/web-conventions.md` rule 22, da-cqhk5). A widget's `.host` is classed by its TITLE (`titleOf`) and
`data-widget` names its kind: find one titled like another kind (`fieldlist`, titled fields) by
`.host[data-widget="<kind>"]`. Needs a headless browser once, in `web/`:
`pnpm exec playwright install --only-shell chromium`.
