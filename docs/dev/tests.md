# Writing and running tests

What a new test must do, CI's jobs, and the traps met before. Its rules hold as `AGENTS.md`'s do. Change it in the same commit as the behavior it describes.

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

A Rust test that compares a wall clock freezes a local time, `freeze_time("2026-09-10T14:00:00")`: with a `Z` it passes in one zone
and is red in another. Run it under `TZ=UTC` and once under another zone (`temporal_keys.rs`, da_2nrtf3zb).

CI is four jobs in `ci.yml`: a gate, then `CI (cargo)` and `CI (web N/M)` side by side, each rerun alone, then
`CI (cargo + web)`, the verdict the merge gate reads. Web is as many legs as the gate counts, a ship
each, on a PR as on staging (the selection's time over a leg's concurrency, a leg each 15 min, at most 4), the
selected files dealt by time (`web/scripts/shard.mjs`, da_3a27yrr8), so no web file may need another's run. Every failed test is retried once in its job; a retry that
passes is green only for a test `scripts/known-flakes.txt` lists (`RETRIED <test> (<issue>)`), and any other stays
red, marked `flaky, unlisted: <test>` (da_bop9hspo).
`CI (cargo)` and `CI (web)` each post `ci/estimate/<job>` after their selection and `ci/actual/<job>` at their end,
always `success`, for the town's board (`web/scripts/ci-estimate.mjs`, da_oslbc4fu): a new test step adds its seconds to
`CI_TESTS` as the others do, or its time is counted as the job's tail. An estimate is scaled by what runs at its own
parallelism took, staging's and PRs' (da_22fpfwpr). The gate posts `ci/estimate/run`, the whole run's
wall time over its legs (`runEstimate`, da_uq1al74i), and each `ci/actual` names its `ship=` (`$SHIP` from the runner's env).
On a PR, a workflow of its own, `fail-before.yml`, runs the tests the PR adds or changes on its parent
(`scripts/fail-before.sh`, da_flrfm50p) and edits one PR comment, maybe after the verdict, which never waits for it
(da_md68211h), naming each that passes there (and each web file's outcome: passes, fails, or not run): a report, never a red, since a correct PR can add a test that
passes before it. The Rust half is one nextest call a test
target: one that does not build there is one line, its tests not judged, and a test whose assertions did not change is
counted, not run (da_o8rhw2lp).

Behind a script's `&`, run datum-cli's tests as `env --default-signal=INT cargo test …`: the shell has such a job ignore SIGINT,
and `script_cmd`'s Ctrl-C test then waits for good.

A datum-cli test spawns the binary through `common::datum()`, never a bare `Command::new`: it sets a scratch HOME,
one per test, and unsets DATUM_DB and the other dirs that would reach the runner's own files
(`every_spawn_has_a_scratch_home`, da_3gbkx9tn). Its `DATUM_SYNC_PKARR` is a dead loopback address, never the real relays:
a test that needs a relay starts `common::pkarr::Relay` and names its `url` (da_pvx4o1wo).

A web test that something draws at once counts animation frames from the press, not ms: one frame's cost is
the runner's, and a loaded CI runner took 107 ms over a first-frame draw (`undo-instant.test.mjs`, da_tfuz42zy).

A control that goes at a finger's lift (`pointerup`) leaves the tap's click to whatever it lay over, a root tab say: call
`swallowTail` (`#lib/hold.ts`) as it goes (da_z5mvgzxx). Where the control goes for good at that lift, its own
`touchend` can stop the click instead: listen by hand and `preventDefault` it (`NowButton.svelte`, da_zceqyelw).

A loaded runner's click may come up `HOLD_MS` (450 ms) after it went down: a press held that long eats its click
only where the hold acted (`reorder.ts`), and a test of a click that must stay one gives it `{ delay: 600 }` (da_ap2uxdt4).

A web test that drags to select text starts the drag on the text itself (`dragged` in `tests/support/syncactions.mjs`):
one starting in a box's padding selected nothing, and one over a button presses it, so a label's unselectability is
read as Ctrl+A reads it (`taken`, da_m8g7devf).

A web test's press that now and then misses: log what it hit (`document.elementFromPoint`) before suspecting that the target
moved. Home's flying name took a tab's press in 11 of 11 misses traced, the tab's box still each time (da_oo1afv0f).

The root tab in front is a `PaneMenu`, whose tap opens its menu, and only the others call `activate()` (`RootBar.svelte`): test a tap on it
by clicking the tab, since `shell.activate()` skips the menu (da_b8q7f0ix).

A web test that asks whether a command ran reads the bar's receipt, `window.datum.bar.last()?.ranAt`, never a count of the
output's `.prompt-bar .group`: a press outside the bar glides the output shut, and its groups go with it (da_j4ryvtb0).

A web test's `click()` scrolls to what it clicks first, so it passes on a control scrolled out of sight: where a person must see it,
assert its box is on the screen before the click (`fieldbasics.test.mjs`, da_4w7f0v9y).

A web test's `locator.count()` waits for nothing: wait for one element drawn as late as those it counts, or `until` the
count, first (`fieldbasics.test.mjs`, da_of9w066u).

A web test's `getByRole` skips what is `aria-hidden` or `display: none`, never what is only `inert`: a box kept on screen
inert for a slide out is found beside its successor, so the app marks it `aria-hidden` too (the leaving bar, da_j2a70qai).

The bar's output strip runs newest first from its right end, `direction: rtl` (da_s9g93cv5): in a web test the newest is
`.group:first-child`, the older commands mount behind it, on the left, and `scrollLeft` is 0 at the newest, negative before it.

A web test that answers a read through `setRunner` after a reload loses to a widget that asks it as it mounts: `readOnly`
(`sync status`) is asked once a database, and Collect asks on mount. Boot on a `desk` without that widget (da_mn7qoa2c).

A web test pinch-zooms with CDP's `Emulation.setPageScaleFactor` (Chromium only), and a touch's points stay CSS px: zoomed, the
browser pans the view under a drag and the point under the finger hardly moves until the view meets its edge, so drag
toward the edge it rests at (`layout-swipe.test.mjs`, da_qy7a92jo).
In some local runs a drag right there went back to `about:blank` behind the app, not to a missed tab: send CDP's
`Page.resetNavigationHistory` first, and there is nothing to go back to (da_38m2uxnf).

A web test that scrolls after a real touch panned the box waits for the pan's `scrollend` first, armed before the `touchEnd`:
the coast after the lift goes on through a `scrollTo`, and moves the box off it again (`bar-strip.test.mjs`, da_z6vu8t64).

A datum-cli test that needs Dropbox runs datum-sync's fake in process (`datum_sync::vault::dropbox::fake::Fake`, the
`test-util` feature), each copy pointed at it by `DATUM_DROPBOX_API` and `DATUM_DROPBOX_CONTENT`.

A web test that goes back or navigates itself (`page.goBack()`) after closing a modal awaits `window.datum.history.settled()` first: the
modal's own back may still be on its way. Opening a root tab needs no wait: the app puts a late back right (da_ugb0n3c9). A back is done once `landed` has read it from `page.state`,
which SvelteKit sets a task or more after the popstate, never at the popstate itself: a push between the two is the entry it lands
on (`back.ts`, da_mepfza39).

Chromium fires a dialog's `close` with the next animation frame, not as a task: a wait for it takes a `requestAnimationFrame`,
then a task, never a lone `setTimeout(0)` (`settled` in `back.ts`, da_t7rxc5mj).

A web test served at `AT_DATUM_DAY` (a passkey's) reaches the loopback sync relay only once its context grants
`local-network-access` to that origin: Chromium's Local Network Access refuses a public origin's request to 127.0.0.1,
which the page reads as «reached no relay» (`synclogin.test.mjs`, da_xn25dqg6).

A web test that opens on a first visit's tabs takes `home: ON_COLLECT` (`support/app.mjs`), read from the app's `FIRST_TABS`
(`layout/firstTabs.ts`), and on the day strip as a tab of its own `ON_DAYVIEW`: never a list of tab names of its own (da_0ccbux5q).
It takes `withApp` for that: `sharedApp`'s `solo`, `room` and `fresh` close every root tab but `main`, whatever `home:` named (da_rls053ol).

A web test that needs the page's tick (`tenSeconds`, `minute`) after `app.clock.forward` dispatches `visibilitychange` on `document`: the
tick's timer is a real one, up to 10 s later, unless the app is opened with `holdTimers` (`forward` in `nowfollow.test.mjs`, da_xrp4pjsc).

What a build variable gates is tested in `kept-build.test.mjs`, which already serves a second real build, with no levers and no Dropbox
key. Enter by `/v/<version>/` and the bar: a deep link there falls back to the root's build (da_ojulvumx).

A web test that keeps the database worker's queue busy asks with a new argv each time: `run.ts` answers a pane read
already out, or kept from before, on the main thread, and the worker never sees it (`syncfirefox.test.mjs`, da_cnxxgkab).

One web test file, in `web/`: `only=$(mktemp) && echo tests/<file>.test.mjs > $only && DATUM_TEST_ONLY=$only pnpm test`. `pnpm test`
takes no file argument, and plain `node --test` skips the test-levers check, the reaper and the flake list (da_lcbjl0lf).

A Rust test that compares a spawned `datum`'s whole stderr passes on a laptop and fails in CI, which sets `RUST_BACKTRACE=1`: a
backtrace follows the error. Read its first line, use `contains`, or spawn with `.env_remove("RUST_BACKTRACE")` (da_6oz35fuh).

«Is this red mine?», of a web test: `scripts/base-test.sh tests/<file>.test.mjs [xN] [--staging]` runs it N times at the merge
base (or staging's tip) and N at HEAD, each in a clean worktree, and shows both columns with the box's load (da_qtffywgm).
A side whose lockfile or crates are not the checkout's gets its own offline install or wasm module, which can take minutes
to build (da_4srdtncx).

Install the browsers with `pnpm exec playwright install` in `web/`, never `npx`: npx's newer Playwright fetches other
builds and removes the pinned ones as unused.

A Firefox web test skips, and its file passes, where Firefox is not installed (`# skipped`, `support/firefox.mjs`): a local pass says
nothing of Firefox until that count is 0, and a bug of no one engine gets a Chromium leg beside it (da_t1l3aj6d).

A web test that orders two tabs' commands by the `datum-cli-files` queue holds the other tab's worker's messages back
(`holdable`, `dbrename.test.mjs`): a count of pending requests cannot say whose one is, and a pane's read queued first takes
the tab's command ahead with it (da_04fcsje7).

A web test that saves a layout and then opens the root bar's «⋯» waits for `app.idle()` first: the chooser draws, whole, the list
held as it opens, which a save has read again behind it (`savesHeld`, da_txwrkvpt).

A web test reading the stored root state (`datum.layout.root.v1`) compares the keys it is about (`names`, `active`), never the
whole object: pages' `placed` broke three files that did (da_eej2y9mh).

A web test's `app.idle()` holds between a resize and the redraw it owes: a pane asks for its new size up to `THROTTLE_MS` (250 ms) under a
border's drag, `SETTLE_MS` (150 ms) otherwise, after it sees it (`resizing.ts`). Wait for the picture of the box as laid out now first
(`caughtUp`, `nowview-resize.test.mjs`, da_rpal631v).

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

A test of several sync peers bounds the ops or bytes sent, not only that the copies converge: a catch-up sent several times over
converges too (`sent_in`, `sync_net/catch_up.rs`, da_vyivb6v4).
`a_big_import_reaches_a_slow_copy_without_sending_it_many_times` sends more or less by how the box's timing cuts its sessions, and its bound
moves with them: one pass or one red says little. Run it several times beside its base with `--nocapture`, and compare what each
run was sent with that run's own bound (da_54x0fjo2).

A test step in ci.yml's `cargo` and `web` jobs runs its suite under `scripts/first-red.mjs` with `RED_TOKEN` (which it keeps from the
tests): at the first `not ok` or nextest `FAIL` it posts `ci/first-red` on the head, naming the test, while the run goes
on, and the green verdict job takes it back (da_pko55211). A new suite step does the same; a new output format is a line in its parser and its test, `xtask/tests/first_red.rs`.

nextest's reports (a profile's `junit.xml`) land in the workspace root's `target/nextest/<profile>/`, whatever
`CARGO_TARGET_DIR` says: `scripts/testmap-build.sh` read them from under its own target dir, and copied nothing (da_m9rwipbq).
