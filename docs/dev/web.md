# datum.day, the web app

How the page is built; [web-conventions.md](../web-conventions.md) holds the numbered conventions. Its rules hold as `AGENTS.md`'s do. Change it in the same commit as the behavior it describes.

## The page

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

### Svelte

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

### The CLI is the runner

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
  release moves no label. A time led past now is drawn from its first frame:
  a picture centred on now is kept drawn on standby (`beyond`, `show`), its
  relative axis slid to count from that time (`recount`), until datum's own
  lands (da_1ut3ql37). A picture on now is slid to the clock, so an instant drawn on it takes that slide (`placeOf`,
  `#lib/hover.ts`), and collect's preview goes with the time chosen at once, before its dry run answers
  (`#lib/preview.ts`, da_rls053ol). A gesture writes the picture once a frame
  (da_hxrff953): two fingers' moves are one scale (`pinch`), only marks near
  the window are scaled back (`scaleBack`), and labels are all read, then
  written (`hideEach`); `web/scripts/measure-nowview.mjs` says what each
  gesture costs. The strip draws its rows from the same layers, scaled to the band
  (`bandOf`), held outside both widgets by date in `#lib/dayLayers.ts`
  (da-m6i2a), so neither asks for a day the other drew, and the nowview asks
  the days ahead of today its picture reaches too (da_3kjjz39t); a day the clock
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

### The bottom bar

- The bottom bar is the page's command line AND its status line
  and the SEAM between the dashboard and the history, read as a terminal
  is: an OUTPUT section over an INPUT section on the foot of the page,
  `--output-height` (one strip entry tall, its four lines at the strip's
  smaller `--output-font`, and one line more where the page has room,
  da-7xp82) and
  `--input-height` (3.25rem) on the shell. The input is one row — the mark,
  the clock with seconds at every width, which is the time pill once a time is chosen (`TimeBubble.svelte`, `onClock`,
  da_utq2we9i), a drag of which draws an axis of notches in its row's place with the time over it
  (`TickAxis.svelte`, `#lib/ticks.ts`, da_ml33pn1s: logarithmic, to both edges of a phone's screen and as far on a wide one, 60 notches each way by minutes and 30 by any other step) and from now, or from a relative time still settling, by minutes and up to 30, sets a relative time, `-t -12m`, that
  a minute later is the instant it stood for (`since`, `SETTLE_MS`, `#lib/cursor.ts`, da_xrp4pjsc), and a tap on which always opens the time menu, or closes it, a mantle clock over
  the time controls whose every change is the time at once, with a month's days of its own (a date picked keeps the time chosen, `toDay` in `#lib/when.ts`, da_vlk3aa3y) and, while a time and a length are set, ⇄, the same span from its other end (`TimePicker.svelte`, drawn in their row, `pickTime` in `#lib/cursor.ts`,
  da_zceqyelw), a yellow now button while a time is chosen, which clears it, the same button as the clock's and hidden while the clock is open (`NowButton.svelte`), the dur bubble, which is the length and `-m`
  (`DurBubble.svelte`, da_soo21fn6), dragged on an axis of its own (`lengthAxis`, da_1j47wl8w: logarithmic to the left, 20 even minutes to the right), both left out of the line (`bubbled`), and on a phone with the ISO date in a
  section of their own over the input (`TimeRow.svelte`, da_wf1dkjjt), where a tap on the date chooses its whole day,
  a second opens the time menu on its month (`turned`, `#lib/cursor.ts`), and a drag goes a day a notch, left into the past (`dragDay`), the clock
  naming the day (`dayWord`, da_zkz52765), the box with its other
  pills, which stand to the RIGHT of the box, going
  off the screen's right edge and coming back on the box's own sideways
  scroll (text and pills are ONE strip in one scrollport, `.field` and
  `.run` in Prompt.svelte). A chosen field is no pill there but the row's first section, flush left and its full height
  with a pointed end, its state the second at 90%, round, and its keys boxes after them, solid where required
  (`Segments.svelte`, da_ljl0j4av; an open field in Collect heads its rows with the same two at 80%, da_37iind1m); words typed before it stand before it, so the bar as shown is what runs. While an
  entry is selected the field is a filter chip in the strip under the bar (`LastStrip.svelte`), on a wide screen before
  the box; the output is the last command's result as one
  section per document (`+N` opens a modal when they do not fit), each
  command as wide as its documents and each document's time on a line under
  its field and state, cut where the CLI's `info_time` says (da-7xp82). A command's
  printed text there (a table, `sync status`) is a chunk a document's size, its first lines cut by a `…`
  that opens the whole in a sheet (`RawChunk.svelte`, da_hrii1g0k); an error keeps its last lines. The row's
  items are centered in the whole input section, and folded a command
  answers in the tab at its far left, «ACTION time field state», up to 80% of
  the bar, a shared action or time said once, the field and state cut first
  (`#lib/tabWord.ts`, da_u6ng35af), «recent» with none on a wide screen, each action in the color the CLI paints the
  tag (`Outcome::hex`, carried as `action_color` on `--show json`), fading, or
  a `FAILED` or a red `ERROR!` that opens the output on a tap. ON A PHONE that tab is in a plain strip in the output's shade, a row of the shell's between the input
  and the tabs (`LastStrip.svelte`, da_wf1dkjjt), the command's undo right after it (`undoable`, `undoNewest`, layout/engine.ts),
  kept through a command the page ran itself that changed nothing, a game's `track` say, which the history alone shows (`idle`, `#lib/cliStore.ts`, da_3xysxjrt),
  both at its right end, where a new one sweeps in as the line that ran sweeps out (`sweep`, `#lib/bar.ts`, da_s9g93cv5), both fading, and then the row is empty. The ROUGH PATCH, whose swipe turns the root tabs (`.swipe-strip`, PaneFrame.svelte), is the gap
  between the widgets and the time controls, 29px on a phone (24 on one up to 700px tall; da_su5inevc, da_k8vmb16m); a swipe is what it started on's. A flick up on the bar or on that strip opens the output
  section, and down closes it; the `❯` that did is gone (da_dkv7xpp7). On a phone the open output lies over the time controls, the input and
  the strip exactly (`--output-reach` in `routes/+layout.svelte`), and a pull past it uncovers them on the way to the full screen (`foot`, `#lib/log.ts`). No command widget opens over it (da_l7mntrg4):
  the commands for the entries selected are a row under their cards in Collect (`ENTRY_COMMANDS`, `#lib/commands.ts`). OVER the bar is the history, oldest first and the
  newest nearest the input (`#lib/BarLog.svelte`), its rows scrolling as
  a terminal's do. The CLI widget (`cli`; the `repl` kind until da-mwp4m,
  which a stored layout still opens as it) is that history as a pane, and
  a root tab that is the CLI alone (`/cli`, `/repl`) draws no output
  section at all: the widget is the output there, under a ‹ Back to the tab
  it was opened from (`goBack`, `layout/shell.ts`, da_l58dtmsw).
  On that tab a finished word of the line is drawn as its pill, or its key's box (`marksOf`, `#lib/wordPills.ts`, da_3p53aqmd):
  a drawing over `text`, which is what runs, and none of `pills`, so it narrows no pane. Its switch is on the tab and in Settings, this device's.
- Under the CLI widget's scrollback is the command palette (`#lib/CommandPalette.svelte`, da_4il7f19w), opened by its
  button or Ctrl+K alone and closed by a run, never by itself; the ‹ Back gives way to its own while it is open:
  `datum --help`'s commands under its headings, a command's subcommands and what can stand next on the line, and its flags, a level at a time. A pick writes the bar's own line,
  and the palette reads back off it what is chosen. It lists no command of its own: they are `help --json`'s
  (`options`: every flag a command's page names, `crates/datum-parse/src/help/options.rs`), and what comes next is
  `datum __complete`'s.

### The root tabs

- The root tabs are a bar of destinations (`#lib/layout/RootBar.svelte`, da_ny50xf4t): at a phone's foot,
  under the input bar, a rail down a wide screen's left. The tabs are ONE ordered list, on
  PAGES a swipe, a dot or PageUp/PageDown turns (da_3bm7lfg2); a page shows (da_i6mpb36b): `BAR_TABS`, six, all level at a phone's foot, the database's name (Brand.svelte)
  at the left under them and the pages' dots and arrows in the middle of its row (da_wf1dkjjt), and down the rail as many as fit, the name at its foot and the clock and the dur bubble before the input bar's box (da_3ly03xq7).
  A swipe's pages follow the finger side by side, and a lift goes on at its speed: past half the bar, where its momentum would carry it, is the next page, else it springs back (`off`, da_929e0508).
  A sideways drag in a layout turns its tab (`layout/PaneFrame.svelte`), but a scroller under the finger pans to its edge first, and one from selected text only selects (da_7uxf3xht).
  A resize changes only how many. In the middle of the page shown, whichever it is, stands the one TEMPORARY tab (`Tab.temp`, da_t8tn2xum), smaller
  and dotted: whatever opens a layout from elsewhere opens it there (`swapIn`, shell.ts), in place of the one before it. It closes
  20 s after it is left, a hand sweeping once round behind it (`.sweep`, da_q7v3vjf7; back on it, the sweep is off), or at a reload, and dropped among the others by a hold and a drag it is one of them (`placeTab`). A tab dragged to the first or last place and held there 600 ms turns to the page that way, if there is one, and goes along (`turnWith`, da_h0gdlb52). The last entry, after the last tab on whatever page that falls, is a «+» (da_18rftrrl): a pick from its chooser is a tab in that place, and the
  «+» slides one on, turning the page with it when that one is full. With no temporary tab, a «⋯» in the middle, its place as wide so no other tab moves, opens the
  chooser, a grid of tiles across the screen: every layout (no single widget, which Change Widget's chooser has) and «+ New layout», as a tap on the temporary tab in front does; a tab's «Choose layout»
  swaps that tab. A pick of one on the bar goes to its tab. It reads nothing as it opens: the saves and kits' layouts are held (`savesHeld`, chooser.ts), read again after a write to a `layout` or a `kit` (da_txwrkvpt). While one of the others is dragged the middle is a ✕ (`.closer`), a temporary tab's size and under the dragged one, and let go on it that tab closes (da_rdhya8ik), judged along the bar alone: at any height over a phone's bar, any distance beside the rail (da_o1priim9), but the last one and in modify mode. Over it the dragged tab is see-through and the bar stands as after the close, the next page's first tab come on (`gone`, da_863v18k2). Under 368px each tab is its icon.
  A tab's inline style is `seat(place)` alone, the place a fraction while it is dragged or slides aside: `reorder.ts` rewrites the whole of it each frame, so nothing else goes in a tab's `style` (da_zakusoko). A place is a tab's width, and the middle is part of one, so a tab past it stands at `stand(p)`.
  While a place's slide is under way (`underway`, `shell.ts`), a tap on the tab in front goes back to it once the slide lands, and opens no menu (da_b8q7f0ix).
  While an on-screen keyboard is up (`keyboardUp` in `routes/+layout.svelte`) a phone has none of the bar, and keeps the time controls over the input (da_qk7ed55i).
  The brand's ▴ swaps the tabs for the device's databases in the same places, each its name in its `colorOf` accent,
  the last «⋯» every database with whose each is and `new database`; the brand again brings the tabs back
  (`DbPicker.svelte`, `picking` in `#lib/dbPool.ts`, da_mrpfl0fl). Over the page a top bar: «datum [beta]» over its version, «? help», and status on the right.
  A layout's `icon` and `input: false` (no control panel: time controls, input bar and output all gone, with their room; Home, the fields list, and a person's «Input bar» switch) are root keys, saved as `tall` is.
  A screen gives the bar a role with `role` (`#lib/bar.ts`): its placeholder, and Enter its own; Fields' list, on a tab with the bar turned on, reads its `text` as its filter (da_8yxtotzd), and else has a line of its own.
  A field's own page on the fields tab shows the control panel again (`hidesPanel`, `layout/tree.ts`, da_3lfcvrct).
  A root tab behind one with `input: false` that shows the bar is drawn already short of it (TabBody's `barred`),
  so it comes in front without a jump, and the bar slides up 200ms (`leaving` in `routes/+layout.svelte`, da_fnhwvum4).

### The scrollback

- EACH COMMAND IS A ROW of the scrollback, the full width, in the CLI widget and the bar's log alike
  (CliScrollback's `lines` is the log's foot), and THE ENTRIES ONE COMMAND WROTE STAND SIDE BY SIDE in it
  (`columnsIn`, `#lib/scrollback.ts`, da-5iyo, da_oiyj7dr9): as many abreast as fit at the width an entry's
  lines WANT (180px, measured), and never fewer than two wherever two clear what an entry NEEDS (135px,
  measured against the width it starts being cut at), so a 390px phone gets two. The CLI cuts nothing to pay for
  it: a line too long for its column wraps (`.doc.all` in Doc.svelte), as there is the vertical room the bar's
  fixed band has not. A command whose answer is the CLI's own printed text — a drawn day, an error — wraps, but a table's
  (`isTable`, `#lib/echo.ts`), which keeps its columns and scrolls sideways
  (da_lldual1t). Each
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

### The bar's three states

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
  the one handle (da-pnxug), a wide screen's, is a tab at the far left (da_yzp8l5zj), reaching up into the
  swipe strip, closed or at the row, which opens the row or closes it (da-d4tqt, da-k5kwu, da-sz4f6), a swipe
  across it the strip's, up or down the bar's (da_u6ng35af), and on the box PageUp goes closed →
  row → full and PageDown back. HOW FAR OPEN the bar is, is ONE number of
  pixels (`reveal` in `#lib/log.ts`) that the output and the log are sized from — the
  page itself never scrolls; the NOTCH is `--output-height`, the CEILING the
  top of the page. A release glides by `speed * TAU` (`rest` in
  `#lib/detent.ts`, no fling threshold) and rests in a state: one within
  `DETENT` (24px) of shut, the notch or the ceiling takes it, a coast never crosses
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

### The database: its name, its files, offline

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
  pays ~1 ms an OPFS call, and a command made hundreds (da-o3sns). What it writes is held until SQLite syncs
  the file, and what follows on is then one write (`buffered`): Firefox pays ~0.3 ms a call whatever its size,
  and SQLite writes a journal in three calls a page (da_1s22oxyu). The SQLite header's change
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
  It stays until the bar is ready, an upgrade named until then, and at any time says «Another
  datum.day tab or window is using your data» while another tab has held
  the files' lock past a second (da-89kom): the one wait with no deadline,
  which a tab the phone froze mid-burst could make forever (suspected,
  not reproduced).
- «↑ new» (`upgrade.ts`) reloads onto the deployed build once the commands
  out to the CLI have answered. Meanwhile its button is a spinning circle, and
  its name and title say what it waits for (da_g9b2e90u). It cuts a sync
  session between two CLI processes, and the session resumes after the reload;
  a pane's refresh and the bar's own reads are not waited for (da_prs82rwd).
- No Background Sync: the service worker caches the shell and syncs nothing.
  A push runs in the page's workers, so a tab closed before it ends sends
  nothing until the page opens again (da-2w0md measured it, and says what a
  service worker could and could not do here)

### The layout tree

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
  (TabBody's `still`), as are the other tabs, which only drag, and the «⋯». A pane of several tabs has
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
  widget, where a new field is made in the list's place (`newField`, da_pv312ken: the presets and manual setup, then
  its Basics, written by the kind chosen; the setup form is gone, and a stored `setup`, `track` or `field` tab or kind opens as it), `collect`, that page, and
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

### The tail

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
  Each listing picks its own header offset, so the merged table keeps the
  first one until the screen is replaced, and draws a row's `tz_cell`
  wherever it differs (da_blhur6rg).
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

### Shared looks and behaviors

- A field's spec edited on its page (its basics and sections, da_b6sqpx7k) is held and written as ONE
  `setup F` with a flag per thing changed (`changeArgv`, `track.ts`, da_xf1obsvv) when its page is left or the app
  hidden, never on a timer, and held in localStorage until then (`hold`/`flush`/`recover`, `layout/basics.ts`): a
  visit's edits are one undo, a reload loses none, and one taken back writes nothing. Held a field each, one the CLI
  refuses stays, tried again at the next load and shown in its form (`heldEdit`), until it is written or taken back.
  A control the pages gain needs
  its `setup` flag there.
- Each of those pages has its own versions at its foot (`FieldVersions.svelte`, da_4v2q53wd): a view over the one spec's
  `history`, of what touched a key the page shows, marked «also changes data» where it touched another page's. Which
  pages show a key is `SHOWN_ON` (`fieldPages.ts`), where every key `FieldSpec` gains goes; a revert there writes back
  the page's keys alone through `changeArgv`, so the key needs its flag, and a way to clear it, too.
- A widget's commands for what is selected draw no write action while `readOnly` (`#lib/readonly.ts`, this
  copy a sync reader) is not known `false`: not disabled, absent (vividn, 2026-12-15). One store, read once a database.
- On a fine pointer, a printable key typed outside a text entry, a dialog and modify mode focuses the input
  bar in the window's capture phase (`typeToBar`, PromptBar.svelte, da_sq96wcz1), so the key lands there: a one-key
  shortcut elsewhere never sees it, and needs a text entry, a dialog or an exception there.
- A command button is one look: `button.command.round` in `app.css` with `CommandsWidget.svelte`'s exported `face`
  snippet, the commands widget's and Collect's field actions and entry commands alike (da_gmuc22iu); a new one uses both.
- Undo's mark is `UndoIcon.svelte` (its drawing in `undoIcon.ts`) wherever undo is drawn, `redo` mirrored, never a `↶` glyph; a press on a command's
  undo goes through `stepButton` (`layout/engine.ts`), so its box and that strip's undo are busy or refused together (da_l19cs81q).
- WebKit takes an SVG text's `transform-box: fill-box` to start at 0,0, not where the text stands: scale a text about its own
  x and y, set as its `transform-origin` (`anchorTexts`, `#lib/dayLayers.ts`, da_4qoeqwys).
- A press that places or scrubs a time snaps to `pxStep` (`#lib/nowpoint.ts`): a minute, or the coarsest of 30, 15, 5, 1 s
  no wider than `STEP_PX` (8 px mouse, 16 touch), and a span's length to the same step, or the start pill drifts (da_ev2qhpep).
- A run spends the very pill objects it took (`clearUnlockedPills`, `#lib/bar.ts`), so a pill standing in the bar is never
  mapped to a copy as the page refreshes: what follows the listing, its color, is read as it is drawn (`Pill.svelte`, da_vv2pt60n).
- A field's symbol is one look: `#lib/Mark.svelte` with `FieldButton`'s `glyph` and `stripes`, a change's ▨ drawn
  striped in its states' colors (da_1ktj8m9m); a new place that shows a field's symbol uses it.
- A field's color drawn as a word, icon or line on the page goes through `fieldInk`, and what stands on a fill of it takes
  `inkOn` (`#lib/ansi.ts`), every pill's words too: a stored color may be as dark as the page (da_bcxqqszq, da_iqee9uu7).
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

### The day, as it was lived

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

## Developing it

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
