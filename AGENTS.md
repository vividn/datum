# daydumb: a guide for contributors and coding agents

**One line per rule. Detail goes beside its code or in `docs/dev/`. Over the cap (20000 bytes), make room; don't raise it.**

**daydumb** is a personal life-data tracker; its command is `datum`. People log data about their own lives by hand and
review it as timelines and statistics: logging is mindfulness, and the picture is «data as art». It follows the
original [datum](https://github.com/vividn/datum) (TypeScript, CouchDB), «v2» here.

## Read before you change

| what you change | read first |
|---|---|
| entries, times, zones, a v2 import | [docs/dev/data-model.md](docs/dev/data-model.md) |
| the db's caches, `check`, the spool, a command's cost, backups | [docs/dev/storage.md](docs/dev/storage.md) |
| commands, flags, aliases, `undo`, questions | [docs/dev/cli.md](docs/dev/cli.md) |
| sync: `crates/datum-sync*/`, `crates/datum-core/src/db/sync/`, the vault | [docs/sync-architecture.md](docs/sync-architecture.md), [docs/sync-vault.md](docs/sync-vault.md) |
| `web/` | [docs/dev/web.md](docs/dev/web.md), [docs/web-conventions.md](docs/web-conventions.md) |
| a test, or a red one | [docs/dev/tests.md](docs/dev/tests.md) |
| CI, the gate, a dependency | [docs/dev/ci.md](docs/dev/ci.md) |
| an `integration/*` branch | [docs/dev/integration-branches.md](docs/dev/integration-branches.md) |
| a release, its key, a sync floor | [docs/dev/releases.md](docs/dev/releases.md) |

Change the doc in the same commit as the behavior it describes.

## Layout

```
crates/
  datum-core/       data model, SQLite, field specs, migrations, sync's ops and fold
  datum-parse/      pure: argv and time parsing, verb truth table, entry identity, help table
  datum-commands/   the commands, as typed and string APIs
  datum-cli/        the `datum` binary over them
  datum-layout/     pure: dayview/nowview geometry and SVG
  datum-parity/     parity tests against v2
  datum-sync/       Easy Sync, natively
  datum-sync-wire/  its protocol over a `Store` trait, also for wasm32-unknown-unknown
  datum-test-util/  harness for tests that change env vars or TZ
web/                datum.day: a static SvelteKit PWA running the real CLI as WASI on OPFS
infra/              the relays' host (pkarr, iroh), declared in OpenTofu
kits/  skills/  release/  scripts/  xtask/
```

## Principles (never violate these)

1. **Startup is near-instantaneous** (<5 ms): add no synchronous work to the path that logs an entry.
2. **Local first**: all data is stored on the device; the network is only for sync.
3. **End-to-end sync**: copies sync peer to peer, and a relay forwards what it cannot read; never put decryption on one.
4. **Flexible data**: freeform and schema-defined data both work without friction.
5. **American spelling** in everything that lands in the repo (color, gray, canceled, license); input stays tolerant (`--colour`).

## Vocabulary

datum's data words, defined here and in [docs/concepts.md](docs/concepts.md) (one table, kept the same in both). Use
them in what a person reads, in code and in comments.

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

- An echo prints the command's word; a full-day entry echoes ALLDAY, a run of whole days PERIOD, one after now FUTURE.
- Old words still run as aliases, and a spec still stores `occur`, `start`, `switch` or `add`: keep both. Code not yet swept says the old word.
- In code a field kind is `FieldKind`, never a bare `kind`, which is a widget's. A remark is no field kind.
- An update's before-and-after is its **diff**, never «change». A command waiting for its field is a **pending command**.

## Data

- `hid` is the primary key and the identity across copies; never rewrite it. `slug` is derived from field and time, and changes.
- `state` is the primary value. There is no `value` field: one in new code is a bug.
- `data` holds the rest, not `extra_data`. `following_state` means something only beside a `dur`.
- `at` is the END of the span `dur` covers; only an open block's `at` is its start. There is no `time_start` or `time_end`.
- Call the time `at`, never `occur_time`: old ops, backups and kit views still say it, so keep reading it.
- `at` is no data key: refuse it on a new write.
- Read now through `DatumTime::now()` or `now_timestamp()`; what another machine or a later run judges reads `system_timestamp()` (`time/clock.rs`).
- A time carries its zone, an IANA name (`at_tz`). Draw a day in local time as it was lived, never in the viewer's zone.
- datum has no units: never add one to a spec, a subfield or an entry, or infer one from a value.
- `timezone` is a reserved field in every database, whose states are IANA zones or `IGNORED`.

## Storage

- A command reads the specs of the fields it shows; only one that lists every field calls `Db::load_registry`.
- A signed op can never be rewritten: `Op::parse` reads its old forms.
- Order rows two copies must agree on by `create_time`, then hid, never by rowid.
- Raw SQL from outside runs through `Db::execute_read_only` alone, since a write there skips the op log; add no second guard.
- A command `reads()` names writes nothing, and must open a file it cannot write.
- Caches (`stats_cache`, `dayview_kept`, `check_kept`, `spec_states`) are local and derived: never sync one.
- A migration that drops or rebuilds a column a cache's trigger names drops the trigger first; one rebuilding `entries` refills `spec_states`.
- DDL laid at every open belongs in `EVERY_OPEN_SQL` (`db/mod.rs`).
- Change a checker's findings and you bump its rule in `RULES` (`check/kept.rs`).
- Bare `datum check` checks this copy alone; sync's checks are `datum sync check`.
- A command that changes entries and can't take the lock is spooled, never lost; a spool line that fails for another reason holds those behind it.
- A backup holds every op after its entries: to read entries alone, take `--current` or the header's `entry_count`.

## Commands

- The command comes first: `datum <command> <field> …`. Add no other order.
- Keep every alias in the help table (`crates/datum-parse/src/help/commands.rs`), `spec` for `setup` among them.
- Compose time flags only through `TimeBuilder`, from `TimeArgs::builder`.
- A duration is a trailing positional or `dur=`, ending at the entry's time; never add a `--dur` flag.
- Never guess at a clock time a fall-back night repeats: ask which.
- A command that changes something takes `--dry-run`, which writes nothing.
- Ask through `commands/question.rs`, before the transaction opens; with no safe default, unanswered exits 12.
- `undo` takes the whole last command and no name; `revert` takes the names.
- Tell errors apart by their `DatumError` variant, never by their message.
- `json!` prints keys sorted: tell a JSON line's kind by parsing it, never by its first characters.
- A change to what a command prints or accepts: `git grep -n '<command>' web/src`, run the web tests that reach it, and change the web too.

## Web

- The CLI is the only runner: every read and write is `run(argv)`. No SQL, parser or renderer in TypeScript.
- The CLI decides what is drawn; if a pane needs what it cannot say, add it to the CLI.
- Ask for a series in one run, never a run a point: each run is a WASI process.
- Svelte 5, runes only. Declare a binding above what reads it during init.
- Never use `transition:` where direction matters: use `in:` and `out:`.
- Write a `:hover` rule plainly, never in `:is()` or `:not()`: the build guards it for touch screens.
- What you watch while you act sits right above what you act with; what you read first goes above both.
- A widget's own controls change its session, never the layout.
- Draw no write action while `readOnly` is not known `false`: absent, not disabled.
- Reuse the one look: `button.command.round` with `face`, `Mark.svelte`, `UndoIcon.svelte` through `stepButton`.
- The page never waits on the CLI to draw, and nothing dims while it waits.
- A code path that applies synced ops calls `announceHere`, or this tab's panes never redraw.
- A runtime artifact's name is content-hashed (`?url` from `src/`), never stable: precached names are served cache-first.
- `datum-cli.wasm` is never committed; `web/scripts/ensure-wasm.mjs` puts one in place.
- A new default layout is a sentence appended to `NEW_DEFAULTS`, offered once.
- `docs/**/*.md` ships in datum.day's bundle: never name a test lever's `localStorage` key there.

## Tests

```bash
cargo build --release -p datum-cli            # target/release/datum
cargo test -p datum-cli                       # one crate; plain `cargo test` is all of them
cd web && pnpm install && pnpm test           # builds, then runs the web suite
cd web && pnpm run test:fixtures              # recapture the CLI-parity fixtures
scripts/base-test.sh tests/<f>.test.mjs x5    # is this web red mine, or the base's too?
```

- Add tests for new behavior.
- Log at a day other than today: `-y -t 10:00`, never a bare `-t 10:00`. A bare `-y` is a full-day entry, so give each its own `-t`.
- A datum-cli test spawns the binary through `common::datum()`, never a bare `Command::new`.
- A web test waits for what it reads: `locator.count()`, a menu's first row and `page.goBack()` wait for nothing.
- A web test counts frames, not ms, and never relies on another file having run.
- Only the parity tests quote copy; any other test checks what the words do.
- A test that reads a doc is listed in `DOC_READERS` (`xtask/src/testmap.rs`, `web/scripts/testmap.mjs`).
- `node web/scripts/test.mjs` tests the build already there: after a `web/src/` edit, run `pnpm test`.
- Run one web run at a time in a worktree.
- No zsh flag expansions (`${(f)…}`, `${(u)…}`) in a command: Claude Code can't tell how the shell reads them, waits at a
  permission prompt for about two minutes, then blocks the command. Use a pipe: `… | sort -u | xargs …`.
- Install browsers in `web/` with `pnpm exec playwright install --only-shell chromium`, never `npx`.
- A retry that passes is green only for a test in `scripts/known-flakes.txt`.

## Before you open a PR

```bash
bash scripts/mq-check.sh          # what CI would run for this PR; --dry-run prints it, --full runs it all
eval "$(just sandbox)"            # then `d …` runs this branch's datum on a scratch HOME
```

- `mq-check.sh` runs your branch as it is, but CI merges it with staging's newest green commit first: when staging has
  moved, merge it before you push, or an API change there is red only in CI.
- Write no `.unit` member or `unit: string` in `web/src`, `crates` or `docs`: `unit_removed.rs` fails on it in CI, and `mq-check.sh`
  runs no Rust test for a web or docs diff. Name it for what it is (`ticks.ts` says `step`), or run `cargo test -p datum-cli --test main unit_removed`.
- Never run a branch's build against the default db, yours or anyone's: it migrates what it opens.
- Don't run `cargo test --workspace` or `scripts/check.sh` for a localized change: staging runs everything.
- Don't run `pnpm test` with `DATUM_TEST_CONCURRENCY` pinned in place of the gate.
- Write an invisible, control or non-ASCII space character as an escape, never literally.
- Want CI's wider web selection? Put `Web-Tests: all` in the commit's last paragraph, or add the
  label `web-tests/all`. Both widen by the test map, or to every web file when the diff touches `crates/`; unasked, a
  crates-only PR (no migration or sync) runs none. Locally: `DATUM_WEB_TESTS=all bash scripts/mq-check.sh`;
  `mq-check.sh --full` runs the whole web suite on every diff.
  `Web-Tests: daystrip, nowpoint` adds those files.
- A new or changed dependency waits for vividn; a `git` source in `Cargo.lock` is always red.
- vividn approves every change under `.forgejo/` or `.github/`.
- No CI job may hold a key that writes the shared cache.
- `integration/*` takes no direct pushes, and lands on staging as one squash commit.

## Releases

- A new release key ships in a release the old key signs: change `release/minisign.pub` and its copies in one commit, and
  switch the secret only once that release is out.
- Never move a kept release's tag.
- A sync floor raises `Cargo.toml`'s minor version (`SYNC_FLOORS.len()`): run `pnpm run test:fixtures` too.
