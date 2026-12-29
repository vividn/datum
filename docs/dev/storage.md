# Storage: caches, checks, the spool

What the database keeps beside its entries, and what a command may cost. Its rules hold as `AGENTS.md`'s do. Change it in the same commit as the behavior it describes.

## `stats`' per-day cache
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

## `dayview --digests` keeps what it hashed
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

## `check` keeps what it found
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
sync's is `datum sync check [--fix]` ([sync-architecture.md](../sync-architecture.md)), which bare `check` does not run
(da-pxxbs; vividn, 2026-12-01: «"check" should be local checks only»).

## A command costs the same however many fields there are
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

## The spool: a write is never lost to the lock
A command that changes entries (every one but sync's, `db`'s, `config`'s and
`kit`'s, whose indices are DDL no op carries)
and can't take the write lock in 750 ms — a migration, a long sync apply,
another command holds it — runs unchanged on a SNAPSHOT of the database in
memory (`db/spool.rs`, da-9q3fr), with the changes already queued landed in
it first. It prints what it would write with QUEUED as the action word, and
the ops it signed, its resolved effect (the entry a log makes, which entry an
undo takes back, a retime's new time), go as one fsynced JSON line to
`<db>.spool` before it exits. One that fails after a write (`--no-atomic`) queues
what it wrote, as an unqueued one keeps it, and exits 1. A command that may ask its person (`edit`,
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

## One migration, one backup
An open that finds an older schema takes `<db>.migrate.lock` (`lock_migration`, `migrations/engine.rs`, da_f4izj1lz),
looks at the version again, backs the file up and migrates, so openers that race wait and take no backup of their own.
The steps run from the version read inside their transaction, so none runs twice even where the lock can't be taken.

## A reader writes nothing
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

## SQL only reads
Raw SQL from outside, a view's or `datum sql`'s, runs through `Db::execute_read_only` alone (`db/view.rs`): a write
there would skip the op log, unsigned and never synced. Add no second guard; a refusal names its guard.

## A backup carries the history
A backup's entry lines are followed by every op the database holds, its history (da_iewtbe66), and
`db restore` applies them as `db ops import` does. Code that reads a backup's lines as entries takes
`--current`, or the header's `entry_count`.

## A migration's snapshot is named once it is whole
`backup_before_migration` fills `<db>.pre-v<from>-to-v<to>-<stamp>.bak.partial` and names it `.bak` only once it is
whole (da_ejexe3io). Retention counts the `.bak` alone. A process killed mid-fill leaves the `.partial`, which each
later migration reports and only a purge removes: one still being filled looks the same.
