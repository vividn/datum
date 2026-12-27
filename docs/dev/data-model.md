# The data model

What an entry stores, and how its time and its zone are read. Its rules hold as `AGENTS.md`'s do. Change it in the same commit as the behavior it describes.

## Entry fields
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
- a zone's rules are those of the tz database built into datum (jiff-tzdb), native and wasm alike, never the
  system's: two copies must agree on an entry's offset, and Debian's zoneinfo has other offsets before 1970 and
  lacks old names (da-vc7skfsz). New rules come by bumping jiff-tzdb; the test pinning its IANA version says what else to do
- in code a time is `DatumTime` (`time/datum_time.rs`), jiff's `ZonedDateTime`: its offset is the zone's at its instant,
  and `at_utc` moves it. An unknown zone is a fixed one with no IANA name, so `+00:00` is not `UTC`. A row that says what no
  `ZonedDateTime` does (an unresolvable name, an offset not its zone's, `UTC+2`, 9999-12-31, a leap second) is kept as it
  says it, and written back so (da_egrllck9)
- a day and a wall clock without a zone are jiff's `civil` types (`DatumTime::civil()`), whose years end at 9999 and
  -9999: a date in text is written with `ymd`, and moved with `add_days` (da_728nr2qe)
- the zone lookup, the timeline and the builder take jiff's `Timestamp`, which ends at 9999-12-30T22:00Z: a typed time on a
  day past 9999-12-29 is refused (`TimeBuilder::in_range`), and so is a stored one shifted there (`DatumTime::shifted`)
  or a start or end computed there (`DatumTime::end_after`), on a log, an `update`, an `edit` or a `retime` (`Entry::check_start`). `DatumTime::utc()` is an
  `Instant` (`time/instant.rs`), which says a stored row exactly, 9999-12-31 and a `:60` too; `timestamp()` is the same
  instant as jiff's, or its edge (da_0ng6xz40, da_pkcwt3bx). No command's public shape names an `Instant`: what one
  returns is a `DatumTime` or a `Timestamp`
- every crate's instants but datum-parse's are jiff's `Timestamp`, but their text is never jiff's: a column, a hash and a
  signed op are spelled by `time/rfc3339.rs` (`+00:00`, a fraction of 3, 6 or 9 digits; `Z` in JSON, through `serde_utc`),
  and jiff's own serde is off so none slips by. Move one taken from a row with `TimestampExt::plus`, which stops at the
  calendar's edge where `+` panics. An entry's own `at` is written from `DatumTime::utc()`, so a row past the edge keeps its
  text (da_94y037ie)
- in code a duration is `Dur` over jiff's `SignedDuration`, a day in it 24 h, and is stored as ISO text. `P1D` is written alike
  beside a clock time and a full day, so the time says which: `DatumTime::plus` and `since` count a full day's whole days
  in its zone's calendar (23 or 25 h across a DST change) and anything else as elapsed. An entry's start is
  `leading_edge_utc`, never `at` less `as_seconds`; `dur_seconds` and what is printed say a day as 24 h (da_6usip6rs)
- What a person types and reads calls the time `at` (da-o5bww): `at=` and `at_uncertainty=` on a line (`occur_time=` still read), `%at%` in a template (`%occur_time%` and `%occurTime%` still read), `at`, `at_tz`, `at_offset` and `at_uncertainty` in `get`, `edit`, `history`, `why` and `conflicts`. The column, the Rust names, a backup's lines and new ops say it too (da-95avu, schema 76, a sync floor): an op signed before says `occur_time`, and `Op::parse` reads it as `at`, as a spooled line and an old snapshot or backup are read. `entries` keeps `occur_time`, `occur_time_offset`, `occur_time_tz` and `occur_time_uncertainty` as untyped virtual columns, the one named exception, because a kit view's SQL is an entry in a signed op and so can never be rewritten; nothing in datum reads them. So `at` is no data key: refused on a new write, and one already held (an import, another copy) is named by `datum check` (`reserved_data_key`) and `db v2import`, and kept.
- `create_time` / `modify_time` / `client_id`: when the entry was logged and when it was last
  written, both now whatever `-t`, `-y` or `-d` make of `at` (`entry_times.rs`). An `update` or a
  `delete` moves `modify_time` alone. Now is `now_timestamp()`, the person's time, which `script --now`
  sets; an op's HLC, and all that another machine or a later run judges, is `system_timestamp()`, the
  machine's, which it does not (da_e1mj03mz).

## Time model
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

## The `timezone` field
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

## Migration from original datum

The original datum uses CouchDB JSON documents. Backup format:
```json
{ "backupTime": "...", "docs": [...CouchDB docs...] }
```
Each doc has `data.field`, `data.occurTime`, `data.state`, `data.dur`, `meta.createTime`.
A doc with no `data` wrapper has them at its top level, `meta` beside them or not (v2's `DataOnlyDocument`, da-rwcha);
with no time of any kind it slugs on its `_id`.
Migration: `datum db v2import --from backup.json`
