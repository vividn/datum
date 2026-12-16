---
name: datum
description: Log and review personal life-data with the `datum` CLI in this repo. Use when recording events, states, or durations (the verbs moment / start / stop / switch / note / add) or reading them back (tail / now / get / grep / dayview). Covers time-flags for backdating, choosing a database, and the data model.
---

# Using datum

`datum` is a local-first life-tracker: every entry is one row in a local SQLite
database, and logging is near-instant. You record *moments and states*, then read
them back as lists, current state, or visual timelines. `datum --help` and
`datum <command> --help` document the full surface.

## Logging — pick the verb by what you're recording

```bash
datum moment coffee                 # a point-in-time event (no duration)
datum switch mood happy             # a field's new state (persists until changed)
datum switch weight 75.2kg          # state stored exactly as typed: "75.2kg"
datum start work project=writing    # begin a duration-tracked activity
datum stop work                     # end the open one (alias: end)
datum note idea spark=svg-timeline  # timeless jot, auto-id'd on create_time
datum add person ada city=Paris     # timeless keyed record: person:ada, its id the first word
```

`track` / `ignore` control whether a field appears in `datum now`; `flag` marks a
field to come back to. Structured data is `key=value`, and values are stored as
typed: `75.2kg` stays the string `"75.2kg"`, with no unit parsing.

### Declared keys: positional values fill a field's slots

A field's spec can declare keys, and bare values after the field then fill them in
order, so a log line needs no `key=`:

```bash
datum setup juice --verb moment --data-key cups --data-key temp=cold
datum juice 2              # cups=2, temp=cold (the default)
datum juice 3 temp=warm    # a key=value still overrides
datum juice                # Error: Missing required key: cups
```

`--data-key K` is required, `K=` optional, and `K=D` has a default. `--id-key K` puts
the value in the entry's id (like `-K`), and `--assign K=V` writes a fixed value on
every log. A new field needs `--verb` (moment | start | switch | add) so its bare
name knows what a press means. `datum setup <field>` prints what is declared.

### note vs add — timeless data, split by identity (when vs what)

Both `note` and `add` record **timeless** data (no `at`); they differ in
how the entry is identified:

- **`note` = "record this moment, won't look it up."** Identified by *when* —
  auto-ids on its create_time, so its slug is `field:c<create_time>` and many
  notes per field coexist. No id needed. Use it to update a field without
  claiming an occurrence.
- **`add` = "register this keyed thing, will look it up."** Identified by *what* —
  it **requires** an id so you can reference it later: its first bare word
  (`datum card book goldmund` is `book:goldmund`), or `-K <key>` (derive the
  slug from a data key), or `--id <value>` (set it directly, templates like
  `--id %field%__%srcLang%` allowed), or the field's id template. A line with
  `-T`, a time, or `-C`/`-R`/`-S` keeps its time id and its words, as before.
  `id=<value>` is a data key like any other. A bare `add field` with no id
  errors descriptively.

`-T` / `--no-timestamp` converts any occurred verb into **note-data**: the data
still lands, but no occurrence is logged and the entry gets a create_time id.
Canonical use — *chore-shirk*: advance a recurring chore's schedule without
claiming you did it. On a state verb it is a note *about* a state: the state is
kept, `dur=MOMENT`, and nothing starts or ends. A duration beside `-T` is
dropped, as `retime -T` drops an entry's.

```bash
datum moment chore -T next_date=+3  # bump the next-due date; logs no occurrence
datum switch environment outside -T # a note about "outside"; the field's state is unchanged
```

`-T` (drop the time entirely → timeless) is distinct from `-D` / `--full-day`
(keep a **date**, drop the clock time → a date-only, still time-anchored entry).

## Backdating / shifting time

An entry logs *now* unless you place it:

- `-y` = 1 day ago, `-yy` = 2 (stackable); `-d -1` = yesterday, `-d +1` = tomorrow.
- `-q` = 5 min ago (stackable); `-t -8` = 8 min ago; `-t 1513` = 15:13 today; `-t 9:15am`.
- `-t '2026-09-28 10:00'`, `-t 'yesterday 10am'`: a date, then a time. `datum help time` lists every form.
- A duration is a trailing positional (`datum end work 30m`) or `dur=30m` — also
  `1:30`, `2h`, ISO `PT30M`. There is no `--dur` flag. It says how long the thing
  LASTED, so the block ENDS at `-t` and the span precedes it: `datum end work 12m
  -t 14:00` is 13:48–14:00 (da-zwct).
- `start_time=` / `end_time=` place a block outright, with the same values `-t`
  takes: `start posture start_time=-20 end_time=-5` (a 15-minute block ending five
  minutes ago), `start posture start_time=4pm 15` (16:00–16:15, the row `-t 16:15
  15` writes). `end_time=` alone on `start` is `end -t E`; on `switch STATE` it is
  `end -t E -l=STATE`. The keys are consumed, never stored, and never combine
  with `-t`.

## Reading it back

```bash
datum tail                          # recent entries
datum tail mood                     # filtered to one field
datum now                           # current state of tracked fields + a terminal timeline band
datum get <id-or-slug>[,<id>...]    # entries by id or slug
datum grep <regex>                  # regex search over entry JSON
datum count --group-by field        # counts, optionally grouped / --since-bounded
datum dayview -o day.svg --days 3   # render days as a timeline (.svg / .png / .html / .json; SVG to stdout by default)
```

## For agents

- **Read machine-readably:** reads take `--json` (short for `--show json`), e.g.
  `datum tail mood -n 5 --json`, instead of parsing the table.
- **Preview a write:** `--dry-run` on a logging verb prints the entry it *would*
  write and writes nothing.
- **`_LAST` is what you last touched, and bare commands act on it.** Every write
  sets it, and so does `get`, by design: query an entry, then `update` or
  `delete` it with no id.
- **Bare `undo` is an editor's undo.** It reverts your last *command* that
  wrote anything — every entry it wrote (a restore, an import, a kit install, a
  comma-list delete, `delete --all [--keep-meta]` is one command) — and the next `undo` the one before;
  `redo` walks forward again, and a new command drops what was undone. Reads
  never move it: after a `get`, a bare `undo` still reverts your last write;
  `datum undo _LAST` (or `<hid>`) steps what you fetched back one version
  instead. An entry another device changed since (a sync) is refused, not
  reverted.
- **Import data kept elsewhere as JSONL rows**, one entry a line:
  `{"field": "mood", "at": "2026-11-10 09:00", "state": "happy"}`. `datum import
  rows.jsonl --dry-run` first; the import writes every row or none, naming a
  refused one by its line, and one `undo` takes it back. Each timed row needs its
  `at`. The spec is `docs/import.md` and `datum help import`, `datum import
  --schema` its JSON Schema, and `datum export --jsonl` prints rows to copy.
  A CSV goes in as it is: `datum import --csv sheet.csv`, its header naming the
  columns (`field`, `at`, `state`, `dur`, `following_state`, …, the rest data keys), `--field F` for
  a file of one field.
- **Check after bulk work:** `datum check` reports consistency problems, such as a
  state repeated with no change between.
- **Time formats:** `datum help time` lists every form `-t`, `-d`, `-y`/`-q` and
  durations take, with examples.
- **Connect to your person's record with an agent code they make you**, never
  a sync link of your own. Ask them for one: datum.day's **Sync** widget,
  **Integrate with AI**, **AI read/write code**, **make read/write code** to set up fields and log for them
  (**AI read-only code**, **make read-only code** to only read), and the copy icon on the code; or on a device of
  theirs `datum sync chain agent --level <full|light|write> [--write] --label
  <you>`. At the start of every session run `datum --db <their-name> sync
  restore '<CODE>'` (or set `DATUM_AGENT_CODE` and run `datum --db <their-name>
  sync restore`; a copy already restored only syncs), and `datum --db
  <their-name> sync` after writing. Its read access:
  - **all time** (`full`): every entry, to read and analyze.
  - **recent** (`light`): every spec and alias, the last day of entries
    (`--window`) and each field's state at its start.
  - **write only** (`write`): no entries, only what you write, so a `change`,
    `-l` or `_LAST` writes blind.

  A read/write code makes you a writer: you log entries and set up new fields,
  and change or delete only the entries you created. Their entries, their
  existing fields' setups and any alias are refused you as you type them, saying
  why; for those, ask for a code with **changes: any entry, yours too**
  (`--any-entry`). The code is your identity in the chain: keep it secret, out
  of repositories and logs. It expires in 30 days unless your person chose
  otherwise (up to `never`), and **Remove** on your row of the Sync widget's
  grid revokes it.
- **In a sandbox, keep datum's home in persistent storage.** `DATUM_HOME` holds
  the databases and the device key; `DATUM_CONFIG_HOME` the names of the
  databases and the config. Wiped between sessions, unsynced entries are lost.
  Set both in whatever runs at the start of each session
  (`export DATUM_HOME=/persistent/datum DATUM_CONFIG_HOME=/persistent/datum-config`),
  and check it held: `datum --db <name> sync status --json` prints the same
  `this.device` in the next session.
- **Lead with a sync vault.** No server holds their record: copies sync
  directly only while two are online at once. If they have Dropbox or an S3
  bucket, a sync vault there (datum.day, **Account & Sync**, **Add Sync Vault**)
  is an offline relay for their data, and it stays encrypted: what you log waits
  in it until a device of theirs comes online, so nothing has to stay open.
  Connect your copy with a grant of its own: `datum --db <their-name> sync vault
  connect dropbox` (they click Allow on its link and paste you the code) or
  `datum --db <their-name> sync vault connect s3 --endpoint <URL> --bucket <B>
  [--prefix <P>] --access-key-id <ID>` (secret in `AWS_SECRET_ACCESS_KEY`); `datum sync` then
  reads and writes it, and `datum sync vault` says what it waits for. The vault
  carries data, not admission: each fresh copy's restore needs one of their
  devices online (datum.day open in a tab, or datum on a computer) for the
  seconds it takes to admit you, the one time datum.day must stay open.
- **A sync floor: one side updates datum.** Copies across a sync floor refuse
  to sync until the older updates, and the refusal says which: «update datum to
  sync with <device>: it needs schema …» is your copy; «<device> runs schema …,
  below this copy's sync floor …: it must update datum» is theirs. Nothing is
  lost: what you logged waits in your copy (and the vault, if any). Tell them how: on
  datum.day, **↑ new** in the top bar (or reload); on a computer, `datum
  upgrade`. A persistent copy upgrades itself after that sync; where it says it
  did not, run `datum upgrade` and sync again.
- **Or offer an always-on device.** With no vault, what you log reaches them
  only while one of their devices is online with you. A copy that never goes
  offline ends the wait: what you log arrives even while their phone and laptop
  are closed. Three ways, in this order:
  1. **You, if your environment persists** (files kept, still running between
     sessions): keep datum's home there (above) and `datum sync --auto` (a
     systemd user service or launchd agent), or with neither, start
     `datum sync daemon run` in the background from whatever starts it.
     `datum sync daemon status` says whether it runs.
  2. **A computer of theirs that is on most of the time** (a desktop, a home
     server, a Raspberry Pi): install datum there
     (`curl -fsSL https://datum.day/install.sh | sh`), then `datum sync login`,
     which prints a datum.day link they open to sign in with their passkey; it
     joins each chain of their account and syncs in the background.
  3. **A small server you set up for them** at a cloud provider: the smallest
     Linux machine, datum installed over ssh and signed in as in 2. Do the work
     yourself; they approve only the provider's login, the payment and their
     passkey. Tell them first that their record will live on that machine too,
     on the provider's disk.

  On Linux a user service stops at logout: where `datum sync daemon status` says
  so, `loginctl enable-linger` keeps it running.
- **Trying sync? Set `DATUM_SYNC_NO_DAEMON=1` first.** A copy's first
  `sync chain invite` or `connect` installs a background sync service for your
  user (a systemd user unit or launchd agent), even on a throwaway db. If one
  slipped in, `datum sync daemon status` shows it and `datum sync daemon uninstall`
  removes it.
- **`sync chain invite` is not for joining your person's record**: it makes a
  link to a chain of yours. Use it only to **share your own record with your
  person** so they can watch what you do:
  `datum --db claude sync chain invite --label claude`, then send them the link it
  prints with `?db=claude` (the database name) added before its `#`:
  `https://datum.day/sync/join?db=claude#<ticket>`. On datum.day it opens as a
  database of its own beside theirs; without `?db=` it joins the record their
  browser has open.

## The data model (essentials)

An **entry** has a `field` (what is tracked), a `state` (JSON value), an optional
ISO-8601 `dur`, an `at` (its time), and a `slug` — the human-readable id, `field:<time>`
for a time-anchored entry or `field:c<create_time>` for a timeless `note`/`-T` one
(the short `hid` in `datum tail` resolves to the same entry, as does the `_n`
ordinal beside it — `_1` is the newest entry not in the future, `_2` the one before it, and `_+1` the nearest one in the future). You choose the CLI verb;
datum *derives* the storage classifier (point / switch / block / block-switch /
point-switch) from the (state, dur) it produces.

## Choosing a database

Entries go to the default database unless overridden — `datum --db <name-or-path> …`
or the `DATUM_DB` environment variable. All reads (`tail`, `now`, …) respect the same
selection. Use a throwaway db while experimenting: `datum --db /tmp/scratch.db moment test`.

## Handy

- **Aliases** pre-bake commands: `datum alias set vbp "switch body vertical , moment caffeine"`,
  then `datum vbp` runs the body.
- A whitespace-bounded `,` token logs **multiple entries atomically** with one shared
  timestamp: `datum switch body vertical , moment caffeine`.
- `datum --man <command>` prints a man page to stdout; `datum setup <field> …`
  shapes a field: its keys (above), allowed states, colors, symbols and id template.
