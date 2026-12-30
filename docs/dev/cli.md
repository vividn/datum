# CLI conventions

How a line of `datum` is read, and what every command does alike. Its rules hold as `AGENTS.md`'s do. Change it in the same commit as the behavior it describes.

## Time flags (datum-compatible)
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
  (`-D at=18:30` is the whole day), and one naming a day is the whole day
  (`at=2026-01-05` is `-t 2026-01-05`; vividn, 2026-12-28, da_tz9b1sq2), and
  a clock beside a day is a time on it (`-d 2026-01-05 at=10:00 dur=30m`); on
  `update` its anchor is the entry's time, and a day is its midnight. Its `±`
  is kept as `-t`'s is, and a log's `-q` and `-t ±N` shift it as they do a `-t`
  (`-q at=02:30` is 02:25; da_1gnq4u12)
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
- `TZ` (`host_iana_tz_name`, da-4nsb5): a tzdb name or a tzfile's path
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
  row `start_time=10:00 dur=5` writes; an `at=` is one more `-t` to it, so
  `at=2026-01-01 dur=+3d` ends 2026-01-04, as `-D -t 2026-01-01T18:30
  dur=+3d` does; with neither, from now), redundant beside `start_time=`
  (da_tz9b1sq2), refused beside `end_time=` or `-T` (da-1ekos)
  A full-day time (`-y`, `-d`, `-D`, a `-t` or `at=` naming a day) takes a
  duration in whole days alone (`outside -D 3d`); `start walk -y 13:00`, `24h`
  or `1d2h` is refused saying so (da-s6ech), and so is a zero, `0` or `0d`,
  which is no whole day (vividn, 2026-12-28, da_tz9b1sq2)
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
  STATE`, `end -t E -l=STATE`); with `dur=0` it is a moment at E, a duration
  like any other (vividn, 2026-12-28, da_tz9b1sq2). Never combined with `-t`;
  nothing of the keys stays in `data`

## The command comes first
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

## An array of fields is one atomic command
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

## A write over several entries is whole or nothing
`retime`, `update` (so `merge`, `rekey` and `comment`) and `delete` over a comma list, a
wildcard or a filter change every entry or none (da_hs79znw9): one transaction,
rolled back on the first refusal, which names the entry and says «nothing was
changed». An id that names nothing refuses the rest too, under `--dry-run` as
well. `--atomic` says this default; `--all-or-nothing`, its old name, is accepted.
`--no-atomic` (or `--nonatomic`) steps each entry on its own (da_6oz35fuh): what
succeeds is written and echoed, as one step of `undo`, each failure is named on
stderr, and the exit is 1 if any failed. The later of the two typed holds.
Written together, a `retime`'s rows go in an order where none lands on the old time
of one still to move; under `--no-atomic` they go as selected. `undo` takes a command that
only edited rows back last written first (da_b9tk7q08).
`revert` of several entries and `reparse` of several are whole or nothing too, with no
flag (da_2rufdleg). A `revert`'s entry waits for another of the list to leave its place, so
the list's order never matters. A line `reparse` can no longer parse is reported and
passed over, no refusal.

## `undo` and `revert`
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

## A field name may be the start of one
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

## Alias system (built-in, not shell aliases)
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

- `alias list --field F` lists every alias that relates to F, and `--json` gives each its `fields`, a list
  (da_xd6shjmp): the expansion goes through `expand_into_sides` and the parser, and
  `commands/alias_fields.rs` says which words of each command are fields. A new command that names a
  field gets an arm there. What only the run can tell (a `$1` or `%key%` field, `-F`, `_LAST`, a query, a script, a
  kit command, a line the parser refuses) is `unresolved` with its reason, and `--field` lists it, never drops it.

## `--dry-run` writes nothing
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

## A command asks one way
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
