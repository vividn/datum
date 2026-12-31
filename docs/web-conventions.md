# web/ conventions — how datum.day is built

What the code already does, written down so the next pane, widget or test keeps it.
Every claim here was read off `web/src` on 2026-09-12, and §1, §2, §4 and §9 were driven
against it again on 2026-09-22 (da-hm8p1); the rest still carry the older date. Where a
convention is decided but not yet everywhere, it says so and names the bead. If you change one
of these, change this file in the same commit — a convention nobody can read is a convention
nobody keeps.

**State a rule as a PREDICATE, never as a closed list of files** (da-hm8p1). The predicate is
usually already written, with its mechanism and its bead, in the module it governs — so cite
that module and let the names below be examples. A list has to be remembered to be obeyed, and
what is remembered drifts: §1, §2 and §9 were each rewritten from a roster into their rule
after their rosters went wrong, §9's in both directions at once. §4 is the counter-example and
the reason to believe this: *“the argv that runs is the argv that is echoed”* is one reactive
binding in `FieldBasics.svelte` read by both the save and the check for unsaved edits, so no second array
exists for the doc to be out of date about. Where a rule can be made structural, that beats
writing it down.

## The seam: the CLI is the app

1. **Every read and every write is a datum command.** `run(argv, stdin?)` (`#lib/run.ts`) is the
   one door; behind it `db.ts` → `db.worker.ts` → `cli.ts` runs the real CLI as one WASI process
   per command against the SQLite file on OPFS.
   **No TypeScript reads or writes a database's CONTENTS.** The CLI is the only thing that does;
   the TypeScript around it only hands it the files — `cli.ts` takes a sync access handle on every
   file SQLite will touch and `wasiFs.ts` maps those handles onto the preopened directory the
   process runs against, with `storageState.ts` asking the browser whether it may keep them.
   The MECHANISM is the lock, and it is what makes this a predicate rather than a roster: a running
   command holds those handles, so contending with them is the failure (da-dvzx). Whatever takes no
   lock is fine. `databases.ts` is the worked example — it lists the pool from the PAGE and by NAME
   only, and its own header says why: *“a directory listing takes no lock, where reading a file's
   contents would contend with the sync access handle a running command is holding. Nothing here
   opens, creates or writes anything.”*
   ⚠ *This line read “only `cli.ts` opens OPFS” until 2026-09-22, which is a closed list and made
   `databases.ts` — correct code, with its reason written in it — look like a violation. Ask the
   predicate, not the list.*
   If a pane needs something the CLI cannot say yet, the change belongs in the CLI.
2. **`localStorage` is for what belongs to this device and this device only, and never
   entries.** That is the whole rule, and a new key earns its place by being able to say that
   sentence about itself — not by joining the list below, which will go stale. Two modules
   already say it in their own words: `log.ts` and `tuning.ts` each annotate their key *“never
   synced: it is a screen's”*, which is the predicate, written twice, in the code.
   The keys, as examples (driven 2026-09-22 — ten files mention `localStorage`, seven really call
   it): the layout draft, this device's open root tabs and its per-layout locks
   (`layout/draft.ts`, da-wpgy, da-0a5o, da-gshh); the custom pane's command line
   (`CustomPane.svelte`); the CLI widget's scrollback (`cliStore.ts`); the client id (`clientId.ts`);
   how far the output bar is open (`OUTPUT_KEY`, `log.ts`); the bar's feel — TAU and DETENT,
   which only a real thumb on a real phone can judge (`TUNING_KEY`, `tuning.ts`, da-o2wm8); and
   the bar's LOCKED pills (`PILLS_KEY`, `bar.ts`, da-1py00), which say the sentence too — a lock
   is a thing a person does to THIS screen, and the pill it holds is an argument, never an entry.
   `layout/current.ts`, `layout/shell.ts` and `layout/registry.ts` name it in prose only.
   `+layout.svelte` keeps one flag in `sessionStorage` — the same rule one scope tighter: a
   tab's, not a device's — and the page's upgrade leaves the unsent line there for the load after
   it (`keepLine`, `bar.ts`, da-3ok3j).
   A factory reset leaves none of it, in any open tab: `latchAll` (`db.ts`, da_pbub977r) stops
   `setItem`, IndexedDB's `open` and the CLI worker before the stores are cleared, so a module that
   saves on a timer or on `pagehide` needs no latch of its own.
   «Sign out and clear this device» leaves none of what is kept BY one of the databases it clears
   (`forgetAll`, `db.ts`, da_g9ye1pyb) and keeps the rest, layouts and settings: a new store keyed by
   database is added to `forgetKept` there.
   ⚠ *A closed list rots at BOTH ends, and this one had done both by the time it was read again.
   `log.ts` and `tuning.ts` were missing, and they are the rule's best statements of itself. And
   “the widget picker's last choice” was never real: no key for it exists today, and none existed
   at `4719c3a4` — the commit that wrote this line — either. An omission reads as a violation and
   an invention reads as a rule; neither end announces itself.*
3. **One beat.** After a command that CHANGED a database, `engine.ran(result)` bumps `epoch` and
   rebuilds the collect widget; every pane takes `export let epoch` and re-reads. Changed is the
   worker's change counters (`result.changed`), so a read costs no pane a run (da-fprk0). A write in another tab arrives through
   `changes.ts` and joins the same beat — COALESCED (da-s3pt): while one such refresh is
   outstanding, a burst next door marks one more after it rather than one each, so the handler
   passed to `onExternalChange` must be the whole refresh and must be awaitable. Do not invent a
   second refresh path, and do not try to decide which verbs write — `changed` is by effect, and a
   list of verbs would drift from the CLI's.
   The one beat BESIDE it is the minute clock (da-r61i, `minute` in `#lib/clock.ts`): nowview and
   dayview are pictures of NOW — an open block's elapsed duration, the now-line — and a pane runs
   its command once, so they stood still between writes. One timer for the app (a `readable`,
   started by its first subscriber), on the wall-clock minute rather than 60 s from load, stopped
   while the document is hidden and ticking once on return if the minute turned. It is NOT the
   epoch: a pane folds the tick into its own request only when `dependsOnNow(argv)`
   (`#lib/panes.ts`) says the command reads the clock — `now`, `nowview`, `dayview`, unless pinned
   with an absolute `-t` or `--end-date` — and the day strip re-draws today's band and the geometry beside
   it. nowview's snapshot alone runs on `tenSeconds` instead, the same timer at ten seconds (da-fprk0);
   a nowview with a window is drawn `--ahead` of now and slid along with the clock by its widget, and
   is not re-run by any tick (da-hklaz). The tail is not re-run and the collect widget is not rebuilt. A test that counts a drawn
   pane's runs over a stretch of real time therefore pins the clock (`clock:` in `withApp`): a
   fixed `Date.now()` never turns a minute, or ten seconds.
4. **The argv that runs is the argv that is echoed.** A widget composes an argv and dispatches it;
   the prompt shows THAT argv. Nothing rebuilds a display string from a press — a
   reconstruction can drift from the command, and the echo is how a person learns the CLI.
   It is the argv the CALLER asked for, not `result.argv`: the web appends flags of its own on
   the way through (`--width`, `--show json`, below), and those are the web's plumbing, not a
   command to teach (da-xfa4).
   It is shown BESIDE the prompt and never as the input's value (`bar.ghost`, da-jprg): a box
   that fills itself reads as text the reader typed and may edit. A line the reader really did
   type is cleared on Enter and does not come back at all. It appears AT THE PRESS, not when the
   command lands (da-jrozq): it is the feedback that a press happened, and it stands until
   the command answers (da_s9g93cv5).
5. **The bar's pills go after the verb** (`engine.pressWithPills`): the CLI takes no flag before
   its verb, so a time cursor lands on a chip press exactly as on a typed line. They are drawn
   as pills BESIDE the ghost rather than as words in it, and a press spends its unlocked ones —
   since only a success spends them, as it answers: in the one frame the output says it and a
   deleted row leaves the tail, the line as it ran, ghost and pills, sweeps out to the right
   (`sweep` in `bar.ts`, da_s9g93cv5). What is awaited between the answer and that is drawn as a state.
   **A LOCKED pill survives a reload** and an unlocked one does not (da-1py00, `PILLS_KEY` in
   `bar.ts`): the lock already meant "this one stays across presses", and this is that one scope
   wider. It is §2's `localStorage` and NOT the layout — a widget option reaches the layout only
   on ask (da-vhwq). Restoring the PILL is the whole mechanism: every reader that narrows —
   stats, tail, the pictures' halo — derives from the one `pills` store, so a restored pill
   filters exactly as a minted one by construction. Pills another module OWNS are still that
   module's: `cursor.ts` reconciles its `time` and `dur` pills against the cursor on the same
   load, so bar.ts needs no list of which kinds may come back.
6. **The web asks every command it runs for its echo as data** — `--show json` appended the way
   `fitArgv` appends `--width` (`echoArgv` in `#lib/echo.ts`, at `CliScrollback.runArgv` and
   `engine.alone`). The bottom bar and the CLI widget then PLACE the CLI's own strings — action, hid,
   id, info (the action is the terminal header's own word: a new entry's shape, MOMENT, PERIOD,
   ON/OFF, CHANGE, ALLDAY or RECORD, a note's REMARK, da-p01v9, and a redone flag's FLAG or meta note's META, or FUTURE for one after now, da-85b0d, any other action's its own, da-nafql;
   a new entry's document says `created`), and its `data` items one to a row
   under the lines, or in the bar's fixed band `data_inline`, the terminal's own join, on one line
   — and compose none of them. The document carries the CLI's
   own COLORS too (da-yu9s): `field` and `state` as logged, `field_color` and `state_color` as
   `fields --json` resolves them, and `info_segments` — `info` split into `{text, color}` runs,
   which is what `Doc.svelte` paints the line from, and `info_time`, the time the line starts
   with, where every surface cuts it to put the time on a line under the field and state (da-7xp82,
   da-hxjrk). `get`'s adds `time`, `dur_seconds`, `previous_state`, `following_state` and the
   `_color` of each, as `tail --json` has them, which the bar's entry pill is drawn from (`entries`, `#lib/bar.ts`,
   da_z5tzbnl4). The web
   never looks for the field inside `info` (`switch mood mood` names it twice) and never derives
   a color of its own.
   `NO_ECHO` in that file is the
   denylist of commands with no action echo: it is a denylist because an argv whose first word
   is not a command (`mood happy`, `vbp correr`: an alias) is a write under another name and must get
   the flag, and `tests/echo.test.mjs` holds the list to what the CLI actually does. A stdout
   with no document in it falls back to the lines the CLI printed.

6b. **Where the page composes a cell, it composes the CLI's own parts — never its own**
   (da-fknn8, `#lib/StateCell.svelte`). The tail's STATE cell is the one cell not taken whole
   from `tail --json`'s `columns`: a state transition is three values in the row —
   `previous_state`, `state`, `following_state` — and on a terminal the two edges are ONE
   PAINTED SPACE each, which is a compact encoding on a character grid and padding in a browser.
   So the page draws the edges as WORDS, in the CLI's own hexes, around `state_body` — the
   painted chip WITHOUT those slots, so nothing is drawn twice — and it decides only the
   GEOMETRY: whether an edge is worth its width, and how many characters of it the column can
   hold. Every judgement about what a cell SAYS stays in Rust, including whether the state moved
   at all (`state_repeat`, which is set-aware and which a value comparison here would get wrong).

   ⚑ **And the strong form of the rule, from vividn on da-fknn8**: *"Really mirror the CLI here.
   The rerendering in the web is just for some niceities and being able to select."* So the page
   adds NO glyph of its own — an earlier take put a `›` between the edges and the body, arguing
   that adjacency is the separator on a character grid and a browser has neither the grid nor the
   flush adjacency. That argument was good and the ruling was better: draw what the CLI draws, and
   let the additions be things a terminal CANNOT do — a hover carrying a value, a selectable box.
   Where the two could differ, the CLI's shape wins. ⛔ That is also why the tail's state cell asks
   for the CLI's painted SLOTS (`previous_state_cell` / `following_state_cell`) rather than a hex
   and a rule: every shape the terminal has — a parallel set's diagonally split `◢◤`, an ended field's
   unpainted space, the `∅`, the repeated-state `!` — arrives already resolved, so no browser
   re-derives one and none of them can drift.

## Panes that render at their own size

7. A pane that asks the CLI for a picture at its own width **measures its box through
   `settle`** (`layout/resizing.ts`) — a border drag resizes every frame, and one render per
   frame is jitter — **guards its runs so the last STARTED wins** (not the last to return), and
   **re-reads on `epoch`**. `CliPane`, `DayStrip`, `TailTable` and `Stats` each keep this rule;
   they are not one abstraction, and three similar things is not a reason to make one.

## Modules

8. **Every module opens with a sentence saying what it is, and why it is the way it is.**
   **28 of 28 `.svelte` files and 40 of 40 `.ts` files do** — re-counted 2026-09-12 11:2x, and
   the three this line used to name as the gap (`changes.ts`, `clientId.ts`, `types.ts`) have
   all been filled since. ⚠ *Count it accepting every comment syntax these files use: a `.svelte`
   module's purpose sentence usually sits inside its `<script>` as a `/* */`, not as an `<!-- -->`
   before it. A first pass looking only for `<!--` reported a file short and named `AnsiText.svelte`,
   which in fact opens with eleven lines of exactly this.*
9. **Pure logic lives beside its markup, in a `.ts` a test can call without a browser.** The
   `.svelte` file holds the markup and the wiring. What decides whether a module qualifies is
   not its name on a list but whether the function a test wants reaches the DOM or the seam:
   `fileargv.ts` states the predicate about itself — *“Pure and import-free, so node tests it as
   it is”* — and it is the sentence to write at the top of the next one.
   Which modules the suite imports into node is whatever a node-side test imports from
   `../src/lib/`; this section keeps no roster of them, because its last one was wrong in both
   directions and its next was stale within a week.
   A module reaching a `.svelte` import or `$app/environment` is no obstacle:
   `tests/support/libhook.mjs` stubs the first out, gives the second `browser = false` — the
   honest value in node — and rewrites `./x.js` under `src/lib/` to the source's `x.ts`, which is how
   `registry.ts` is node-testable at all, and how `cursor.ts`, `tail.ts` and `bar.ts` became so
   (da-mgxdt; `tests/cursor-pure.test.mjs`).
   ⚠ *Importing is not the predicate.* With `$app` stubbed, 63 of the 66 tracked `.ts` under
   `src/lib/` load in node (2026-09-28; the three that do not are `cli.ts` and `db.worker.ts`, which
   instantiate the wasm, and `sample.ts`, which imports a `.toml`) — `run.ts` and `dbio.ts`
   among them. Loading says nothing about whether the function a test wants reaches the DOM or
   the seam, which is why da-mgxdt did not add a snapshot of which modules load: it would record
   nearly everything and certify nothing.
   `dbio.ts` is the one that loads and is still not callable, and that is the module doing its
   job rather than breaking the rule: *“the browser's file dialog IS the command's stdin and a download IS its
   stdout”*. The dependence is isolated to `pick()`, a NON-exported helper that builds an
   `<input type="file">` — with `$app` stubbed, `fileCommand(['tail'])` returns `null` with no DOM
   at all, while `fileCommand(['db','restore','-'])` throws `document is not defined`. So the
   pure half already lives where this rule says it should, in `fileargv.ts`, and
   `tests/dbio.test.mjs` imports THAT from node while driving `dbio.ts` only through chromium and
   webkit, awaiting a real `filechooser`. Extracting the callable part and leaving the browser
   part where it belongs is the convention kept, not broken.
10. **One widget kind, one name.** A kind's id in `registry.ts` is a saved-layout key and cannot
   change without a migration; the title, the file names and the tests all read as the thing the
   reader sees. (`collect` is `CollectWidget.svelte` and `layout/CollectPane.svelte` since da-luqce;
   its id is `widgetbar` still, and a comment on the id says so.)
   The migration, when a kind GOES, is `RETIRED_KINDS` in `layout/shell.ts` — the id maps to the
   kind that took its work over, applied where layouts are read (`inline`) so a stored layout opens
   as the new kind rather than as an untitled empty pane, and is written back out by `extract`.
   `input` was its first arm (→ `repl`, da-22vg) and the input widget came back under that very
   id (da-3zon), so a layout saved with one opens as one again — which is what a kind's id being a
   saved-layout key BUYS, and not only what it costs. `repl` → `cli` is one (da-mwp4m: the REPL
   was renamed the CLI), and `/repl` an alias of `/cli`.
   A kind renamed BEFORE anyone has saved a layout naming it needs no arm at all — it is a plain
   rename, no migration, no alias, nothing to carry (`command` → `custom`, da-zqop, 2026-09-15,
   which freed `command` for the commands widget that took it, da-ltux); after that first saved
   layout it needs one.
   **A kind only one DATABASE offers says so with `db` on the kind** (da-o2wm8): the chooser lists
   `pickableIn(currentDb())`, that kind is out of `PICKABLE` and so out of `PICKABLE ⊆ BUILTIN` —
   the built-ins are every database's, and a gated kind's one-widget layout is the one its OWN
   database carries as a kit layout (`installKitLayout`, `layout/store.ts`), which `widgetInto`
   reaches exactly as it reaches a built-in. The gate is the database and not a build flag, so the
   widget reaches the deployed site, where the question it answers can be asked. And because a
   saved layout is the DEVICE's and opens in every database, the WIDGET says where it lives when it
   is drawn anywhere else — an empty pane and a crash are the two answers a reader cannot act on.
   The DEBUG kinds share ONE shipped layout, `debug` (da-6ecm5): each is a `debugKind` line in the
   registry drawn by `DebugPane.svelte`, which holds the gate once, and a new kind goes into
   `DEBUG_LAYOUT_TREE`. A database carrying an older shipped tree gets the current one at boot.
   **A DEBUG widget's tests live in `tests/debug*.test.mjs`, and CI skips them** (da-s2g46). They
   are for getting the widget right at first, not for locking its behavior in — vividn, 2026-09-24:
   "they are not important in userland". With `CI` set, `web/scripts/test.mjs` leaves those files
   out and names them (`test: skipped under CI (DEBUG widgets): …`), so a skip never reads as a
   pass; locally, or with `DATUM_TEST_DEBUG=1`, they run.
   **The double-outline sweep is staging-only** (da-v7y8x, vividn 2026-10-19: «staging only»): the
   tests in `tests/support/taps.mjs` that tap every button and every layer, 151 s over the six
   `act-taps-*` files. `ci.yml` sets `DATUM_TEST_PR=1` on a pull_request run, and they are skipped
   there by name (`# SKIP staging-only: …`), whatever the test map selects; a push to staging or
   main, a dispatch and a `ci/**` bisect run them, and so does a local run. A red on staging is
   reverted within the hour, as for anything else there. The rest of each file runs on a PR.

## Looks

11. **Colors come from the palette, not from a literal** (da-a2xl). `:root` in `app.css` names
    fourteen roles — `--page`, `--ground`, `--tint`, `--rule`, `--accent`, `--accent-bright`,
    `--muted`, `--quiet`, `--ink`, `--ink-bright`, `--alarm`, `--error`, `--warn`, `--track` — each with a
    line saying what it is FOR, which is the contract: while a color keeps doing that job,
    changing it is one line. 178 literals across 22 files became those tokens. What is left is
    left on purpose and says so where it stands: a one-off tint no role names (invent a token
    when a second place wants it, not before), a shadow, the beta mark's amber, a color handed
    to an SVG attribute or parsed as hex from TypeScript — `var()` reaches neither —
    and `ansi.ts`'s sixteen, which are a terminal's slots and not this app's looks.
12. **A control a finger can hit is at least 24px** (`reachable.test.mjs` holds every button that opens a
    menu — a pane's `⋯` and the root bar's active tab (da-9vtw, da-wjob) — every badge beside
    one (the `+`, the maximize, and the `×` that closes the pane — da-efr4i),
    every submenu icon and every root-bar button to it). `.control` in `app.css` is the rule set that
    makes one — the box, the 6px radius, the pane ground, the 1px rule, the muted ink — and
    `.control.badge` the square of them, sized by `--badge` (a pane's bar row, a fingertip's
    24px under a coarse pointer).
    24 is a FLOOR, not a value (da-kc5cr): the day strip's grip and freeze are 26 on either
    pointer, because a strip control floats inside a drawn picture with no neighbour to reach
    over. A pane badge cannot follow it: it is centered on its pane's outline and hangs half its
    box into the 8px gap between panes (`BORDER`), so on a mouse it is `--row`'s 16, the largest
    that reaches the neighbour by nothing, and grows to 24 only where a finger needs it — the
    4px it then reaches over is a box nobody sees. THE BOX AND
    THE DRAWING ARE TWO TOKENS (da-wyofs): `--badge` is the box a pointer lands on and nothing
    else, and a pane frame's `--mark` is what is DRAWN inside it — one value under either
    pointer, because the app should not look like two apps. They were one token, so every ask
    that tuned the drawing moved the hit area, and every ask that tuned the hit area moved the
    drawing on the pointer nobody was looking at: a phone came to draw the maximize's glyph at
    double a cursor's, and a title 8px taller than its own words that lay over the pane above.
    A test about a drawn size reads `--mark` and RUNS UNDER BOTH POINTERS — `pointer: coarse` is
    a property of the browser context, not of the viewport, so resizing a desktop app to a
    phone's screen leaves the media query untouched. A component keeps only what is its own. It is global because
    svelte scopes a component's CSS, and for the same reason a hover stays LOCAL wherever
    another local rule has to lose to it: a scoped selector carries svelte's hash twice, so
    `.tab[aria-selected]` outweighs anything `app.css` can say.

## Tests

13. **Drive the app the way a person does**: type into a prompt (`app.submit`) and read what the
    panes show — 15 test files do. The console runs commands the way the page does:
    `window.datum.run` / `runLine` go through `engine.press`, so they are echoed, receipted and
    followed by a refresh, exactly as typing is (da-6918 — a silent `run` cost a false bug
    report on 2026-09-11). `runQuiet` / `runQuietLine` are the exception and say so: the seam
    alone, nothing on the page moves, which is what the harness's `app.run` binds to so that a
    test can seed and read without disturbing what it is about to assert. `$fields` (kinds, state
    colors) stays as it was too: call `app.redraw()` after seeding when what you read is drawn from it (da_klr7u6jb).
14. **Never assert a delta** ("more rows than before"): assert the thing itself — the count, the
    position, the text. A delta-blind probe cannot see output identical to what was there.
15. **A browser leg whose browser cannot be launched is skipped with its reason**, never failed:
    CI installs chromium's headless shell only, and a file whose every leg is skipped fails
    loudly rather than passing having examined nothing.
16. **Wait for the thing, not for a second.** No fixed sleeps: poll the condition with a
    deadline, so a slow machine does not turn a real assertion into a flake. **A wait's cap is a
    hang-stop, not a speed assertion** — it is there so a condition that will never come true
    reports itself instead of sitting until the runner's 300 s per-file budget expires. The suite
    has ONE tier: **30 s**, which is playwright's own default. So a playwright wait writes no
    `timeout:` at all, and the one hand-rolled poller (`tests/support/until.mjs`) defaults to the
    same number. A shorter cap asserts speed by accident and fails a test that had a hundred
    seconds left: nine sites at 2 s and 5 s were the whole of the suite's flake surface under load
    — seven failures across four runs, every one a short wait expiring, not one assertion (da-5t8q,
    da-eznx). If a test really does mean "and quickly", it says so in an assertion that names the
    number, never in a wait's cap: `ghost.test.mjs` is the worked example — it stamps the clock
    before the keystroke, waits with no cap at all, and asserts the ELAPSED 400 ms, so a loaded
    box fails on a sentence instead of a bare `TimeoutError`.
    So: **a cap is ≥ 30 s, OR the awaited event is OPTIONAL and the wait's rejection is caught and
    discarded** — a bounded observation window rather than a hang-stop. It is the DISCARD that
    makes it one, never the error's class: `layout-floors.test.mjs`'s `waitForRedraw` catches a
    playwright `TimeoutError` and rethrows anything else, while `fieldsorder.test.mjs` waits on
    the hand-rolled poller — which throws a plain `Error` and so can never name a `TimeoutError`
    — for something it asserts does NOT happen, and empties the rejection into `.then`'s second
    argument. Both are the second shape, and that includes `until`'s cap, which is POSITIONAL
    (`until(read, ok, ms)`) and so has no `timeout:` to read.
    Those two shapes are the whole rule, and `tests/wait-caps.test.mjs` holds the
    suite's source to them. Naming the second one is what makes the rule checkable: as it stood
    it forbade every `timeout:` including the correct one, so it could not be mechanised and was
    not enforced — and a bare 5 s cap rode into `daystrip.test.mjs` three days after the cleanup
    that removed nine of them, and sat there for a week (da-q0se9).
17. **A test that seeds a time must say which day it means.** A bare `-t 0930` is "today at
    09:30" against whatever clock the app is holding, so before 10:00 local the same seed
    lands in the *future*: `datum now` answers that nothing is current and every pane that
    draws a current state draws none. Tests that skipped this passed every afternoon and
    failed every night, and the failure was twice charged to innocent branches (da-ldct).
    So **every app is held** (da-ydao): `withApp` holds `Date` — the page's and the worker's
    the CLI runs in — at `HELD_AT`, today at 15:00, unless the test names another instant
    (`clock: todayAt(9)`); `clock: null` is the wall clock. ONLY `Date`: frames, timers and
    `performance.now()` stay the browser's, because Playwright's fake clock turns
    `requestAnimationFrame` into a timer (PR 27: 14 of 80 wheel reads unmoved), and a held
    `Date` never turns a minute, so no tick can land inside a test. `app.clock` is the one way
    to move time — `set(ms)`, `forward(ms)`, `at()`, both sides of the seam — and
    `holdTimers: true` hands the page's timers to Playwright for a test that DRIVES time (the
    minute tick, a fade), where frames are timers too and a test waits on the thing. A real
    duration under a held `Date` is `performance.now()`; a wall-clock instant is
    `performance.timeOrigin + performance.now()`.
18. **A defect that only shows across a MOUNT needs a test that remounts — and asserts
    twice.** Some state is per-mount while the thing it describes is persisted, so a
    single-session test cannot see the bug at all. `CustomPane`'s write guard is *learned,
    not declared* — `CliPane` discovers that a command writes by running it and seeing
    `changed` — while the command line lives in `localStorage`: the command survived a reload
    and the knowledge about it did not, so every mount re-learned by writing once, and a user
    got one unrequested entry per refresh. **A test that applied the command and asserted one
    row passed on the broken code.** What catches it: reload and count again; count the
    **store** (`entries`), never the pane's text, because the pane redraws either way and
    cannot tell a re-run from a redraw; assert a fresh field is **0 before anything**, or every
    number in the test is meaningless; and loop **two** reloads, because one cannot distinguish
    "runs once more" from "runs once per mount" (da-v36y — 1→2→3→4 across three reloads on
    `d8d7724`, 1→1→1→1 after the fix, and the new test confirmed to FAIL on the old components:
    *reload 1 ran `occur kettle` again, 2 !== 1*).
19. **Locate a control by its identity, not by a label that tracks state.** This app's
    aria-labels move with state, so a selector written from one state times out in another.
    The pane menu is "menu of the *active tab's* title pane", so `menu of the repl pane`
    disappears the moment that pane shows another tab — use
    `section[data-pane="repl"] button[aria-label^="menu of the"]`, since the identity does not
    move. The root bar's restore ICON read **"restore a version"** when the layout was clean
    and **"restore layout"** when it was dirty; da-wjob took that row away — the act is
    `Restore layout` in the root menu now, one label in both states, marked when the layout is
    modified. The lesson stands wherever a label still tracks state. And the menu labels carry a **trailing space**
    (`"Add tab "`, `"Close pane "`, `"Add widget "`), so an anchored text regex can never
    match, while `getByRole('button', …)` misses a `<button role="menuitem">` because an
    explicit `role` overrides the implicit one — ask for the role the element **declares**, by
    accessible name. Three timeouts and one false conclusion came from this on 2026-09-12/13:
    a failed anchor on `/^add widget$/i` produced the belief "the button is `+`", which then
    sat in working knowledge for a day and sent a later session hunting the wrong control.

20. **A test file is the unit of a run.** Each file gets its own Chromium and its own
    `before(startApp)`, so files are what CI splits across runners: `web/scripts/test.mjs
    --shard N/M` (or `DATUM_TEST_SHARD=N/M`) deals the selected `tests/*.test.mjs` into M
    shards by `durations.json`, longest first, each to the shard with the least time so far, and
    prints every shard's files; CI's web job runs as many as the gate counts by the same times,
    up to four, a ship each (da-buqa, da_3a27yrr8). Two things follow: **no file
    may depend on another file having run** — shard 2 does not see shard 1's database — and a
    file that grows past the per-file budget (300 s since 2026-09-16, `--test-timeout` in
    `test.mjs`, one number for every workflow) is still its own loud failure, not something a
    bigger runner hides.

21. **An app boot is the unit of cost; don't buy one you are not going to look at.** Measured
    on the 24-core build box (da-x6ea): `withApp` on the **day page is 2.4–2.8 s** — 0.13 s of
    context, page and navigation, ~0.9 s to the seam being ready (worker, wasm compile, OPFS,
    schema) and 1.1–1.3 s for the frame's six panes, the day strip alone being one `dayview`
    process per band it holds. On the **one-pane `cli` layout it is 1.65 s**, and
    `page.setViewportSize()` is **10 ms**. So a file is, to a first approximation, its number
    of `withApp`s times one of those two numbers, and the three ways to spend less are:
    - **`{ query: 'cli' }`** for a test the day page is only scenery for. The bottom bar is
      drawn by `+layout.svelte` above whatever tree is in front, so it is the same bar on every
      page; a test that reads the seam, the input or the banner does not need the frame behind it.
      A test that reads a pane, the collect widget or the strip does, and says so. The CLI alone
      draws NO output section (da-mwp4m), so a test of the bar's output opens `prepare: withBar`
      (`tests/support/layout.mjs`), the CLI beside one static pane.
    - **`atEachScreen(t, page, screens, body)`** (`tests/support/app.mjs`) for a size matrix: a
      subtest per screen — so the report still names the size that failed — against ONE app,
      resized, two animation frames apart so the ResizeObservers have run.
    - **`seedLines(app, lines)`** (same file) for seeding: every writing `submit` bumps the frame's
      epoch and re-runs every pane, so N lines through the CLI widget bought N whole redraws when
      only the last one is ever looked at. `seedLines` sends all but the last through the quiet
      door and the last through the bar.

    And a fixed sleep is worth reading against what it is waiting for: the in-memory fallback
    goes back for the files at 2 s and doubles (2, 6, 14 s after it gave up), so an outage
    scripted to end at 8 s is a coin toss between the 6 s try and the 14 s one — 5 s sits
    between two tries and asks the same question in half the time.

22. **A test never pins prose.** Copy is edited freely, by vividn above all, and a test that
    quotes it word for word fails on every edit while checking nothing a person relies on
    (vividn, 2026-10-28: «seems like tests that quote word for word are kind of useless. Goes
    against good testing policy», da-cqhk5). So a test checks what the copy DOES: a control is
    there and acts, a link goes where it says, an element is present and in its order, a
    message appears where and when it should and goes when it should. Where a sentence carries
    a fact, the test checks the fact: a refusal or error a person acts on is checked for what it
    names (the field, the flag, the database, the count, the time) and for its effect — nothing
    written, the confirm disabled — never for its sentence. Two things are not prose and stay:
    a rule behind a word, a decision about vocabulary, held as a rule (`welcome.test`'s «Track»
    only as a verb, da-rgyq8), and a control's accessible name used to FIND it (rule 19). The
    CLI's output compared against the native CLI's (`stdout.test`, `parity.test`) quotes
    nothing either: both sides are the same code. A wording change that keeps the meaning
    turns no test red.

## Interaction

What a tap will do has to be readable BEFORE the tap. vividn, 2026-09-25: «put double outlines
around any command or button that immediately causes an effect», and «hooking up a button to
do something automatically gives it a double line». Read off `web/src` on 2026-09-25. Where a
rule is decided but not yet everywhere, it names the bead.

22. **The outline says what a tap does.** DOUBLE: the tap acts at once (it writes or runs).
    SINGLE: it arms, opens, or fills the line without running. NONE: display. The outline is
    DERIVED from the same answer the press itself takes, never chosen by hand: `fires()` for
    the commands widget and `pressKind()` for the collect widget, both in `commands.ts`, so a
    button cannot act without looking as if it does. An ignored field that runs keeps its
    dashes and doubles them (da-nmna0). A button says its kind through one door, `use:act`
    (`#lib/act.ts`, held by `act-guard.test.mjs`); a menu item says it as its `Item`'s `act`
    (`menu.ts`), so «Save layout», which writes at once, is double and «Reset default
    layouts», which opens a confirm, is not (da-kk0vr). Tap-everything tests hold double ⇔ the
    tap wrote or ran: on the page (`act-taps-desktop`, `act-taps-phone`, da-y0ocz, and `act-taps-commands` for the
    commands widget, which no shipped tree holds since da-mwp4m, da-0o5z9) and in every
    sheet, dialog and menu a tap opens from it (`act-taps-dialogs*`, da-juku7).
    And a tap that OPENS a modal, a sheet, a confirm or a place (rule 33) — or the browser's own
    prompt or file picker — wears a trailing chevron `›`, and nothing else does (da-vteda; vividn:
    «yes I like the chevron much better» than the `…` such a label ended in, which is gone). It
    is the kind `open`, drawn once in `app.css`; a list or a form that takes a widget's place, or
    `< Back`, is `show` and wears none. The same tap-everything tests hold chevron ⇔ a modal opened.
    Except a `+` face — the root bar's `+`, a pane's `+`, the fields' `+` and its trailing
    `+`: it says `open` and wears none, the `+` saying it already (da-pmmgm; vividn: «that looks
    rather ugly, I would make an exception for the + button»). The tests read a `+` face off the
    button's text. A `+N` chip is a count, not a `+` face, and keeps its `›`.
    And except the main clock, which opens the time menu and with no time chosen wears none
    (da_xjd6ngg4; vividn: «let's remove the > on the main clock when nothing is selected. even
    though it opens something. The > just looks kind of off»). With one chosen, its `‹ ›` says it drags.
    «Save a backup file» keeps its `›` where a browser has no save picker and downloads
    instead: the chevron says the tap hands the reader to the browser to put the file
    somewhere, which the download does too (its prompt or its panel), and the page cannot
    know which a browser will show.
23. **Tap acts, hold refines.** A hold is `hold.ts`'s `holds` (`HOLD_MS`), never a timer of a
    component's own. A field held becomes a field pill, and a command held shows its flags
    (da-st2xl).
24. **What is loaded narrows what is offered.** Pills filter the commands by what each
    command's grammar can take (`commandsUnder`, from `datum help --json`). A loaded field
    filters the verbs by `verbFits`, the same predicate `fieldsUnder` filters fields by, so the
    two lists cannot disagree. Only ARGUMENT pills narrow anything: a field pill beside a
    selected hid is CONTEXT, which narrows the panes and no command (`roleOf` / `argumentsOf`,
    da-tu30m). A log command takes that field all the same, since it writes a new entry; a state
    pill goes only with its field (`withPills`, da_rj11gztd).
25. **Everything passes through the command line.** A tap composes a visible argv, and the echo
    shows what ran. A composed line finishes without a phone's keyboard, through the Send
    button (da-1pzwl).
26. **Drill down, then back.** A multi-state switch opens its states in the fields' place, round
    `end` at the widget's centre (da-7q3ka, da-vg8vr), and a command with subcommands opens those
    (da-803mk). Back returns (the switch's is a small icon in the top left corner), and so does
    Escape.
27. **Escape peels one layer, innermost first:** Help armed (stopped in the capture phase,
    `help.ts`), then an open dialog, a menu or a state list, the log, and last the input
    (unlocked pills, then locked pills, then the text: `peel` in `bar.ts`). The precedence is ONE
    comment, `PromptBar.svelte`'s `onKey`. Every handler that takes the key marks it with
    `preventDefault`, and the input peels only if none did.
28. **Help explains anything tappable.** Every widget kind carries its `guide` in its registry
    entry (da-oefd0): what it is for, then every feature in the page's words, each option by its
    label, which `guides-pure.test.mjs` holds it to. The general help is the page's guide
    (`#lib/guides.ts`), `datum help` one line down. A command's help is the CLI's own, and a
    flag's comes with da-st2xl.
29. **The current choice is SOLID and bold, the other choices a tint, and actions hollow**
    (on trial in da-7q3ka's state ring). Not a dot, which reads as an occur dot. Not an
    underline, which reads as a link. Not a border, because rule 22 owns those. Not a size,
    because that moves what the thumb has learned.
30. **Logging the current state again is a record, not a duplicate.** A tap on the state a
    field is already in logs it again: that's someone confirming it after a forgotten record
    (vividn, 2026-09-25: «it happens all the time»). Never suppress it.
31. **A gesture hears its lift wherever the pointer lifts** (da-ukyq4). A `pointerup` goes to the
    element under the pointer, or to the one capturing it, so a lift away from the element that
    heard the press need not reach it, and a gesture that missed its lift stays pressed: a finger
    still counted down (da-yn6my), a drag still set under the mouse's one id (#1769's close drag).
    Each gesture takes one of three idioms, and clears on `pointercancel` as on `pointerup`:
    - a ONE-POINTER DRAG calls `setPointerCapture` at its press, so its lift comes to it wherever
      the pointer goes: the jog in `CollectWidget.svelte` (`jogDown`), `Layout.svelte`'s split
      borders (`down`), `PaneFrame.svelte`'s bar handle (`grabBar`);
    - a TRACKER OF SEVERAL POINTERS (a pinch's map, a two-finger guard) adds a pointer on the
      element's `pointerdown` and removes it on the WINDOW's `pointerup` and `pointercancel`:
      `CollectWidget.svelte`'s `untapped`, `zooming` and the rows' `fingers`, and
      `Placement.svelte`'s drag;
    - a HOLD TIMER clears on the element's `pointerleave` too, since a lift elsewhere left it
      first: `TailTable.svelte`'s row (`press`, `unpress`).

    `pointer-lift.test.mjs` holds every `onpointerup=` in `web/src` to one of the three, and to
    an `onpointercancel=` beside it, from the source, and an action's `pointerup` on an element
    (`node.addEventListener`, `grip.ts`, `hold.ts`) the same way (da-c4u45).
32. **What waits holds an item's id, never its index.** When a change lets a list reorder that
    before only grew, look for code that keeps a position in it across a wait or an animation (a
    timer, a transition, an `await`), and keep the item's id instead. The bar's slide saved its
    target tab's index; once a swap into the slot could reorder the tabs mid-glide, the wrong tab
    came to the front, and the bar was reverted (da_i6mpb36b). Found and fixed by duas
    (195924242, on staging in 18d5c3699): `slide` in `PaneFrame.svelte` lands by id.

## Places and questions

33. **A modal asks; a place is a widget** (da-6du3o; vividn, 2026-09-29: «Every modal is also a
    widget that can be put into a layout or as its own tab»). A QUESTION — `Confirm`, `Ask`, the
    passkey prompt — blocks until it is answered, and nobody pins one in a layout, so it stays a
    modal. A PLACE — Sync, Help (da-z955f), Backups (da-ea5q2), the field editor (da-hbrfg) and
    Conflicts (da-6cutb, which a typed `conflicts` opens too) — is a widget kind in `layout/registry.ts`, and `openPlace(kind)` (`layout/shell.ts`) is the one way
    to reach it. It brings forward the root tab already holding that kind. Failing that, the host
    is the screen's (da-jozgv; vividn: «I think this is good on mobile, but the experience on
    desktop is not great … I would still have it be a modal on desktop»). On a DESKTOP the widget
    opens in `layout/PlaceModal.svelte`, a `#lib/Sheet.svelte` sized for a widget, whose head
    carries `Open as tab` beside the ×. On a PHONE (`max-width: PHONE_WIDTH`, what picks `mobile`)
    and after `Open as tab`, it is the bar's temporary tab (da_t8tn2xum), between the middle two,
    slid onto (a fade under `prefers-reduced-motion`): it takes the place of the one before it, closes
    20 s after it is left, and stays where it is dropped among the tabs. Either host pushes one history entry, so the browser's back closes the modal
    and leaves the tab, and `Open as tab`
    hands the modal's entry on rather than pushing a second. The body is the kind's own
    component in both, so there is one widget and one set of tests, and the same place dropped
    into a pane is just the widget. A place's tab tests run on a phone viewport.
    A place takes no parameter: where a field is made and edited is the ONE `fieldlist` widget
    (da_pv312ken), and which field it is on is a store every copy of it draws: the bar's field pill
    for one there is, `newField` (`#lib/fieldWidget.ts`) for one not made yet,
    so `openField` says «this field» and then opens or focuses the place. No dialog asks «which
    kind?» — the CLI's refusal opens the same place on the new field's Basics, its name filled in.

    Every control that opens a place, a sheet or a modal wears rule 22's `›` (da-jozgv), a `+`
    face excepted. The
    sweep of 2026-09-29 found three without it: the commands widget's `Sync` (it was `show`), and
    the documents' `+N` chips in the bar and the CLI widget (`Docs.svelte`, `Doc.svelte`). The menus,
    the gear and the pane badges already said `open`, which the tap walks hold. The walks cannot
    reach a chip that appears only under an answer, so `act-guard.test.mjs` also holds, from the
    source, every button whose tap calls `openPlace(` or opens a Sheet (`open = true`) to
    `use:act={'open'}`. A control that ACTS and then asks (a delete's Confirm) is not an opener
    and wears none.
