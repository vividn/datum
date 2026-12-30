<!--
	The nowview widget (da-pcis): datum's nowview picture through a CliPane,
	and a small white diamond HANDLE on its relative time axis
	(da-tglm6, vividn on #1445: «move them to the middle of the axis … small
	white diamonds, 2:1 ratio»), which replaced the labels that were handles
	(da-57vj4, da-b9glf); the clock's axis has none (da_z5mvgzxx). Tap or hold it and big numbers open off to its left
	(its right where the screen has no room), turned by a mouse wheel or a
	swipe, smoothly and the way the finger goes, a flick coasting on to a step
	(da-ux1h8): the ladder's steps (down to 30s, halving past 5m through
	the 2m and 1m a game needs, up to 6h). Each is a PRESET (`preset`,
	da_z5mvgzxx): a tap on one makes the window reach five of it back from now,
	the diamond on its tick a fifth of the way, whatever the window was, and
	closes them, and so does the lift of a swipe that opened them from the
	diamond; a swipe once they are open leaves them open (da-k7ddx). The
	picture follows a swipe number by number (`followPick`), a wheel's turn not.
	Opened on a window that is no preset, they hold one entry more, «current»,
	in its place among them: back on it, the window is as it was.
	A drag along the axis moves the handle's time under the finger, smoothly, the axis's labels those
	of the window it would land on. Never to the snapshot of each
	field's state, which is `showHistory` turned off in the widget's menu
	(da-hklaz). The window is the widget's setting, handed out with
	`onchange` — and since da-vhwq that lands in THIS SESSION, not the tree:
	a step under a LOCKED layout used to move `history` in the tree and light
	the layout's dot, which is the defect that bead was written against.
	«Save options with layout» is what hands the window to the layout, and
	only when the reader chooses it.

	The snapshot draws no axis, so it has no handle: nothing lies over its
	chips, and the way out of it is the menu's «show history».

	THE PICTURE FLOWS (da-hklaz). vividn: «it should already have all future
	and past data loaded, so it's just a matter of shifting it over (could
	this even be done in realtime without second jitters)?» So on now the
	picture is drawn a window's worth AHEAD of now as well (`--ahead`), its
	lanes and its whole-minute marks in `.flow` groups clipped at the now
	line, and this slides those groups along with the clock (`flow`) — a
	device pixel at a time where a second moves them a unit or more, less
	often where it does not. datum is asked again on a write, as ever, and
	once half of what it drew ahead is spent; never per tick
	(`dependsOnNow`, #lib/panes.ts).
	Every instant read off the band below is read as the picture is drawn
	NOW, slid by `slid`.

	OFF NOW THE CLOCK RUNS ON TOO (da-8vge4). A window a hand moved is asked
	at an instant, so datum is not asked again as the minutes pass, and its
	relative labels, counted from the now it drew at, used to stand still.
	With no pill the window stands in absolute time and the relative axis
	slides on with the clock (`drift`); a relative pill holds that axis and
	itself, and the window and its data move on with it (`pinned`).

	THE BAND IS A PLACE YOU POINT INTO (da-rskp). Its gestures live over a
	pane that swipes between tabs and a page that scrolls, so the state
	machine is written down in `#lib/nowpoint.ts` and this component only
	runs it. vividn's table, 2026-10-22 (da-xg1vi), the dayview's too:

	  tap on a mark           → INSPECT: the entry behind it, as an hid pill
	  tap it again            → UNSELECTS it (vividn, 10-28, da-fzdkc)
	  double tap, anywhere    → a SELECTION there; what was selected stays
	  tap on ground           → a SELECTION where it fell; the window does not move
	  touch a time axis       → SCRUB: the time under the finger, following it
	    and drag                to the lift, and no pan till near the far
	                            end (`sweep`); on a label, that label's time
	                            until it travels (da-tglm6)
	  drag sideways           → PAN in time; the selection does not move,
	                            and never past now (da-v8gzq): a finger's
	                            flick coasts on after the lift
	  long press, then drag   → SCRUB, as on a time axis: the selection follows
	                            the finger to the lift, of the window's kind
	  long press, then LIFT   → the same SELECTION, a mark or not
	  right click             → the same selection, on a desk
	  double tap, the second  → a RANGE, from where it went down to where it is
	    held and dragged
	  shift+drag (desktop)    → the same range; a long press with a mouse is
	                            nobody's habit (MY reading, not vividn's words)
	  double tap in the NOW   → a duration ending NOW — the sentence «I have been
	    region, then drag left  doing this for the last N minutes»
	  two fingers / ctrl+wheel→ the window's LENGTH (da-5goc), about the fingers
	                            or, panned off now, the pointer (da-3zpdx,
	                            da-89vsn), untouched here

	vividn, 2026-12-01 (da-w6yft): «long press and drag should scrub the
	selected time rather than creating a selected duration. To select a
	duration, let's do double tap and drag instead», and of this view «yeah,
	let's have the same behavior on nowview»: the rows of the long press and
	the double tap above are his since then.

	«Swiping left/right must not select time», so the duration ending now
	waits for the double tap like every other range, and «for quickly
	selecting a time, a user can touch in the time axis, so that won't slow
	them down» — which is what let a plain tap on a mark mean the ENTRY,
	where until da-xg1vi it meant time and the inspect was a double tap.

	The long press does not COMMIT (da-pzzoz): the `.hold-mark` below — a ring
	closing over the wait, and a dashed stem through the band once it is up
	— is the sign a thumb gets that the press registered. The feedback is
	owed, not optional.

	An inspect, wherever it is made, floats a TOOLTIP over the mark: the
	field, the state and the two instants (vividn's «bare info»). Not the
	comment — a mark does not carry one, and see #lib/inspect.ts.

	THE TWO AXES (da-b9glf). The CLI writes the clock over the band (right of
	it when time runs down), each time a solid line through it as on the
	dayview, at a step the zoom chooses; and the times relative to the
	instant under it (left of it), each a dotted line, reading `t-5m` when
	that instant is a selected one. A selection is ONE
	pill, absolute (`-t 14:07`) or relative (`-t -7`), by how it was made:

	  scrub the clock's axis  → absolute, stopping on a dot or a state change
	                            it passes within a few px (`SCRUB_SNAP_PX`)
	  scrub the relative one  → relative, not snapped, which is the point
	  tap near an axis mark   → that mark, absolute for a clock time and
	                            relative for a relative one (`SNAP_PX`)
	  long press near a dot   → its instant, absolute; and so a right click
	    or a state change

	A tap snapped to nothing still means what the window is: on now
	RELATIVE, the white line staying where it fell as the minutes pass
	(`#lib/cursor.ts`); panned away absolute, `-t HH:MM`, the one the dayview
	has always made (vividn, 17:01: «off-now, yes use absolute time»).

	A click on the DAYVIEW still centres this window on the instant, which
	is what it has always done; any other time, a click in a nowview or
	collect's drag, leaves the window where it shows it, so in now mode now
	stays at the right edge (da-nwf1h, vividn, 2026-11-06). A time swept
	back, a scrub's here too, takes the window with it, centered, once a tenth
	of the window from its far end, and forward again until now (`sweep`).
	A click in a nowview marks its selection `from: 'nowview'`. `data-points="own"` is the
	other half of that: it tells the `picture` action to leave the band's
	clicks alone, the same idiom as `data-pans`.

	The pills the selection makes are drawn TWICE — in the bottom bar, as
	every pill is, and here on the AXIS each belongs to, beside the instant
	it names (vividn: «let's show the pills in the margin of the nowview»,
	then da-b9glf: the margin row went, «at smaller heights the pill row
	takes up an enormous amount of room, and looks weird all empty like
	that»). One store, two views, `Pill.svelte` for both. Here a tap on one
	dismisses it, and a drag from it scrubs its axis (da-tglm6), so a scrub
	is not lost where a pill stands.

	THE NOW SECTION is the CLI's strip of each field's current state, and it
	belongs to now (da-dv45l, vividn: «it is no longer pinned on the side,
	but rather it just disappears when panning around»): at the timeline's
	end on now, an eighth of the picture, and off now standing at now on the
	timeline, moving off with it, gone once now is out of the window. A time
	pill draws no section (vividn: «For selected times, don't display the
	outset block, just have the nowview as it would be with a dashed line and
	continuous in time around it»): the CLI is handed the pill as `-t` and
	the window's middle as `--center`, draws a dashed line at it (hidden here:
	the page draws the selection's, da_hf4buxul) and, from an absolute pill, counts the ticks — and so the handle — from it; from a
	relative one they stay on now (`--axis-now`, da-tglm6). The pill sits over
	the line. A tap here moves the line and not the window: one on now stops
	where it is for as long as the pill lasts. A handle's stretch scales about
	an absolute pill's instant, or now, or the window's right edge once now
	is past it (da-2x9eq) or the pill stands under the diamond, which a pill
	never moves (da-5whsm); a pinch, about the fingers (da-3zpdx). A press on
	the axis just out of the diamond that goes along it is the diamond's.
	vividn: «any time the view is panned off the default, the "now" label
	under the now section becomes a filled in yellow button with black now
	written on it. Clicking that button restores the default.» So off now
	the yellow «now →» is a BUTTON the size of the section and in its place
	at the window's end, whichever way now lies (its arrow points there), so
	nothing beside it moves as one becomes the other (da_cnywesj8, vividn,
	2026-12-24: «just turn it into a button of the same size … so it doesn't
	jump around as much»), which takes the window back AND the time-based
	pills away with it — and keeps the window's length: «stretching should
	always leave now where it is», and a stretch alone does not leave now.
	It is there from the frame a drag, a coast or a pinch takes the band off
	now, and goes in the frame one brings it back (da-y6jzs); and the picture
	on now is kept drawn meanwhile (CliPane's `standby`), so a press, mid-coast
	or with a run out, shows it at once and asks for nothing.
	On now with a pill it is a small «reset» over the «now» under the strip. `← selection` appears when a
	selection exists that the window does not contain (vividn's second
	«maybe»).

	The band takes sideways motion of its own, so it says so with
	`data-pans="x"` (da-kcmp): a one-finger drag across it is never a swipe
	between the pane's tabs, whatever the pane it is in.

	The handle, the buttons and the axis pills are the WIDGET's, not the
	picture's: a redraw replaces the picture, never them — it only re-places
	them against the new picture's geometry.

	THE NOW SECTION IS COLLECT'S NOW STRIP (da-d6vzq, vividn, 2026-11-05: «the
	now section in the nowview should behave the same way as this section, so
	wipes on changing states, moment dots flowing in from the right. It should
	be as responsive too»): NowStrip.svelte, mounted over the overlay's
	`.now-strip` (`mountStrip`), the last half second of today's layer, a new
	state wiping in from the right and a dot crossing it, and a tap's mark
	from collect drawn at once (`taps`, #lib/nowStrip.ts) until this widget's
	own layer holds it. The CLI's `.now-chunk`s stay as what a press finds,
	drawn clear. A dot of the history younger than the strip waits, hidden,
	for the strip's to reach the now-line (`holdBack`), where it stands whole
	over the edge (#lib/nowcrop.ts).

	The band carries its own `data-mode` — `press` between gestures, then
	`hold`, `pan`, `scrub`, `range` or `now` — so someone driving it by hand can see
	in devtools which gesture the machine took.
-->
<script lang="ts">
	import { mount, onDestroy, onMount, tick, unmount, untrack } from 'svelte';
	import { on } from 'svelte/events';
	import CliPane from '#lib/CliPane.svelte';
	import NowStrip from '#lib/NowStrip.svelte';
	import { STRIP_MS, centred, isoMs, taps, unheld, type Mark } from '#lib/nowStrip.ts';
	import Pill from '#lib/Pill.svelte';
	import { get } from 'svelte/store';
	import { pills, removePill, selected, toggleLockPill } from '#lib/bar.ts';
	import { entrySpanArgv } from '#lib/calls.ts';
	import { cursor, SPAN_ID, pointAt, pointed, reach as farFrom, timeArgAt, type Cursor } from '#lib/cursor.ts';
	import { preview } from '#lib/preview.ts';
	import { DOUBLE_MS, drawPointed, inspectMark, instantOn, msPerPx, outlineSelected, secondTap, takeBackTap, timeAxis } from '#lib/hover.ts';
	import { markOf, pressSpent } from '#lib/inspect.ts';
	import { MAX_SPEED, speedOver, tracked, type Sample } from '#lib/grip.ts';
	import { swallowTail } from '#lib/hold.ts';
	import { advance, LONG_MS, pxStep, SLOP_PX, SNAP_PX, snapTo, tapStep, undecided, type Mode, type Press } from '#lib/nowpoint.ts';
	import { clockSecondsLabel, minute, now as clockNow } from '#lib/clock.ts';
	import { compose, graftAxis } from '#lib/nowcrop.ts';
	import { historyArg, ladderAround, NOWVIEW_HISTORY, NOWVIEW_STEPS, nowviewSpec, PRESET, presetStep, stepMinutes, SURROUND, zoomHistory } from '#lib/panes.ts';
	import { anchorTexts, dateBack, layers, spanDates, standIn, type Layer } from '#lib/dayLayers.ts';
	import { run } from '#lib/run.ts';
	import { carried } from './Stale.svelte';

	interface Props {
		/** How far back the window reaches: a step of NOWVIEW_STEPS, or any length a handle's drag left it at. */
		history?: string;
		/** The instant the window is centred on (`--center`); none is now. */
		at?: string | undefined;
		/**
		 * Time runs down the page (da-78evn). Every gesture below is measured
		 * ALONG the time axis, which the picture itself says (`axis.y`); this
		 * asks for the picture, and turns the chrome around it.
		 */
		vertical?: boolean;
		epoch?: number;
		/** Whether the window reaches back at all: off is the snapshot (da-hklaz). */
		showHistory?: boolean;
		/** Each field's state named in a gutter past the band (da-us41f): the CLI's whole picture, no layer. */
		labels?: boolean;
		/** The history a pinch or a handle moved the window to. */
		onchange?: (history: string) => void;
	}

	let {
		history: given = NOWVIEW_HISTORY,
		at = undefined,
		vertical = false,
		epoch = 0,
		showHistory = true,
		labels = false,
		onchange
	}: Props = $props();

	// A second of slack either side: a range that ends AT now sits on the
	// window's own edge, and rounding must not read that as «off it». Up
	// here, above everything that reads it.
	const EDGE_MS = 1000;

	/**
	 * What the page draws over the picture that `place` reads nothing of (#lib/hover.ts); the selection it does read, for
	 * the pills. And a gesture's rule, whose `place` `rule` runs where one is owed: here, each step of a drag laid the
	 * picture out three times more (da_4qoeqwys).
	 */
	const OVERLAYS = '.preview, .logged, .live-axis';

	// The coast's (da-v8gzq), up here too: how far the picture is drawn is sized by it.
	/** How fast a coast slows: its speed falls by e in this many ms, as a phone's list does. */
	const GLIDE_MS = 325;
	/** How far the fastest coast travels, in px: the fastest flick a lift reads (#lib/grip.ts) times how fast it slows (`aheadOf`). */
	const COAST_PX = MAX_SPEED * GLIDE_MS;
	/** How far a narrow band's surround reaches either side at most: a week. */
	const REACH_MS = 7 * 86_400_000;

	/**
	 * Where the window is centred, and WHY — `null` is on now.
	 *
	 * The why is the difference between the two ways a window leaves now.
	 * `sel` means it is following the page's selection: a click on the
	 * dayview put it there, and clearing that selection brings it home. `pan`
	 * means a hand moved it, and then nothing brings it home but «now» —
	 * the minute tick and a write re-draw it in place (da-rskp).
	 *
	 * It carries the `-t` VALUE the CLI is handed rather than an instant,
	 * because a hand-written tree's `at` may be any time flag the CLI reads
	 * — `09:00` — and not an ISO stamp. Where the window IS in time is read
	 * off the picture (`axis`), never off this.
	 *
	 * Seeded from that `at`, as a pan: nothing in the app writes the prop,
	 * and a tree that names an instant means it.
	 */
	let centre = $state.raw<{ arg: string; by: 'sel' | 'pan' } | null>(untrack(() => (at ? { arg: at, by: 'pan' } : null)));

	/** The window kept, as `historyArg` words it: one saved as `60m` is `1h`. */
	const kept = $derived(stepMinutes(given) > 0 ? historyArg(stepMinutes(given)) : given);

	/**
	 * The window: the one kept, or longer while collect's preview reaches
	 * back past it from now (da-axrdv, vividn: «The nowview could even zoom
	 * out as necessary if duration goes beyond its scope»), with a fifth of
	 * it to spare. A window a hand moved off now keeps its length, and the
	 * snapshot stays one.
	 */
	const history = $derived.by(() => {
		const p = $preview;
		// A snapshot has no window to widen, and draws no preview.
		const reach = p && !centre && showHistory && stepMinutes(kept) > 0 ? ((Date.now() - p.at + (p.dur ?? 0) * 1000) / 60_000) * 1.25 : 0;
		return reach > stepMinutes(kept) ? historyArg(Math.ceil(reach)) : kept;
	});
	/** The window in minutes; a history datum would not read is the default's. */
	const minutes = $derived(stepMinutes(history) > 0 ? stepMinutes(history) : stepMinutes(NOWVIEW_HISTORY));
	/** `-t`'s spelling of `m` minutes before now, to the second: `-15`, `-22m30s`, `-20s`. */
	const backArg = (m: number) => {
		const s = Math.round(m * 60);
		const [whole, sec] = [Math.floor(s / 60), s % 60];
		return sec ? `-${whole ? `${whole}m` : ''}${sec}s` : `-${whole}`;
	};
	/** The window's middle as the CLI is handed it (`--center`); none is on now. */
	const middle = $derived(centre?.arg);
	/**
	 * The instant the now section is about (da-zccjs): the time pill's, when
	 * there is one; none is now. vividn: «when a time pill is selected, the
	 * "now" part of the nowview should show the state at that exact
	 * instant». A range is about its end; one ending now (`rel: 0`) is about
	 * now.
	 */
	const pill = $derived($pointed && $pointed.rel !== 0 ? $pointed : null);
	/**
	 * The pill as the CLI's `-t`. A relative one's is counted from the minute,
	 * not the second its gridline is, so the CLI's line at it is not shown
	 * (`.instant-line`, below); it moves on with the minute (`pointed`), and
	 * so is asked for again with it.
	 */
	const pillArg = $derived(pill?.at.toISOString());
	/**
	 * The pill the relative axis counts from: an absolute one's. vividn,
	 * 2026-10-30: «when a relative time pill is chosen, don't update the
	 * relative time axis to be relative to that pill, it should still stay
	 * relative to now».
	 */
	const counted = $derived(pill?.rel === undefined ? pill : null);
	/** The step a press snaps to: the window's (`tapStep`), finer where a minute is drawn wide (`pxStep`). */
	const grain = () => Math.min(tapStep(minutes), axis ? pxStep(Math.abs(msPerPx(axis))) : 60);

	/**
	 * The `--center` the picture on screen was asked for — the window's
	 * middle, never the pill's instant, which is `-t` (da-zccjs) — and the
	 * window's only until a pan moves it inside what that picture drew (da-61nm8):
	 * the picture is drawn a window's worth past its box either side, and
	 * a pan that stays in it slides the picture along (`rest`) and asks
	 * datum for nothing. Everything else that moves the window asks.
	 */
	let askedFor = $state<string | undefined>();
	/** The band's length along time, in px: see `measure`. */
	let bandPx = $state(Infinity);
	/**
	 * How many windows the picture is drawn either side (da-vnfr3): SURROUND,
	 * or three of the longest coast where a window is too short for that to
	 * hold them — a window being the band, less the now strip's share — so a
	 * picture asked where a pan lets go holds the next drag and its coast
	 * either way (`holds`). Never past REACH_MS for that: each day it reaches
	 * is a day of data asked, and a 12h window on a 100px band wanted 49
	 * windows, 25 days either side. Nor SURROUND's past it, a part of a
	 * window if need be: a zoom has no cap (da-wd6h5), and eight windows of
	 * a month either side were 510 days of data for 30 on screen.
	 */
	const surroundOf = (minutes: number) => {
		const reachable = REACH_MS / (minutes * 60_000);
		const coast = Math.ceil((3 * COAST_PX) / (0.868 * bandPx));
		return Math.min(Math.max(SURROUND, coast), reachable < SURROUND ? reachable : Math.floor(reachable));
	};
	const surround = $derived(surroundOf(minutes));
	/** The ladder's last pick, and the window it made: one with time after now is longer than the step's PRESET. */
	let picked = $state.raw<{ history: string; step: string } | null>(null);
	/** The step a window of `history` is ruled at: the pick that made it, or whose preset it is. */
	const stepOf = (history: string) => (picked?.history === history ? picked.step : presetStep(history));
	// A window on now with a pill is centred half its length back from now,
	// relative too: it is not drawn ahead, there being an instant to draw.
	const spec = $derived(
		nowviewSpec(
			showHistory ? history : '0',
			askedFor ?? (pillArg ? backArg(minutes / 2) : undefined),
			vertical,
			pillArg,
			labels,
			surround,
			!!pill && !counted,
			stepOf(history)
		)
	);

	/**
	 * The numbers open on the handle: the entry they opened on, and its place across
	 * and down the widget's box as the press in hand found it (`seat`), so the
	 * redraw a step asks for neither closes nor moves them under a finger.
	 * `pick` is how many a swipe has turned them.
	 */
	let wheel = $state.raw<{
		minutes: number;
		text: string;
		/** Opened on a window that is no step's preset: its entry is the window as it was, which picking it gives back. */
		current: boolean;
		x: number;
		y: number;
		pick: number;
	} | null>(null);
	const laddered = $derived(!!wheel);

	/**
	 * The picture centred on now, its axes ruled either side of it, kept drawn
	 * for a time past now to be shown on in its first frame (`lead`,
	 * da_1ut3ql37): the one on now stops at now, and what is past it was blank
	 * until datum answered. Counted from now as a time (`-t`), so its relative
	 * axis reads as that time's will, once slid to it (`recount`). Its strip
	 * stands at its now, so it is drawn again as the minute turns, which a
	 * hidden page's does not.
	 */
	const beyond = $derived(nowviewSpec(history, 'now', vertical, 'now', false, surround, false, stepOf(history)));

	/**
	 * The picture on now, kept drawn while the window is anywhere else
	 * (da-y6jzs, vividn: «this data should always be ready to go»): run again
	 * as often as the one on now is (`refills`), so «now» shows it at once.
	 * Not while the ladder is open: a step it turns to is one run.
	 */
	const standby = $derived(
		showHistory && !laddered
			? [
					{
						spec: nowviewSpec(history, undefined, vertical, undefined, labels, surround, false, stepOf(history)),
						every: minutes * 30_000,
						epoch: labels ? epoch : 0
					},
					...(labels ? [] : [{ spec: beyond, every: minutes * 30_000, epoch: $minute }])
				]
			: []
	);
	let pane: ReturnType<typeof CliPane> | undefined;

	// Above `ask`, which the cursor's subscription below calls as the
	// component is set up, and which reads the picture on screen.
	let el: HTMLDivElement | undefined;

	const svgEl = () => el?.querySelector<SVGSVGElement>('svg.svg') ?? null;

	/**
	 * The clock over the now strip, to the second (da-slzde, da-un684): a
	 * picture on now is asked for again only once what it drew ahead is half
	 * spent, so datum's word in it goes stale. The zone is the one the page
	 * hands datum.
	 */
	const clockTime = $derived(clockSecondsLabel($clockNow));
	function tellTime(): void {
		// Into its text node: a new node, as `textContent` makes, is a
		// `childList` change, which the picture's observer answers with a
		// `place` each second, off the slide's pixel steps.
		const text = svgEl()?.querySelector('.now-clock')?.firstChild;
		if (text instanceof Text && text.data !== clockTime) text.data = clockTime;
	}
	$effect(() => {
		void clockTime;
		untrack(tellTime);
	});

	/**
	 * The picture on screen when another window was asked for: it stays
	 * where it was slid until datum's answer replaces it, so a pan that asks
	 * on its release does not throw it back first (da-6csum).
	 */
	let stale: Element | null = null;

	/** Ask for the picture of the window about `to`, the window's own by default; `null` is now. */
	function ask(to: string | null = centre?.arg ?? null): void {
		const was = askedFor;
		askedFor = to ?? undefined;
		// The same window asked again before its picture came (a lift's ask,
		// then its rest's, da-vnfr3) leaves the one on screen stale.
		if (askedFor !== was) stale = svgEl();
		else if (stale !== svgEl()) stale = null;
		// The picture on screen may already be this one, slid: slid back.
		void tick().then(place);
	}

	// A new step or orientation is a new picture, of where the window is.
	// Below `ask` and what it reads: an effect made as the component is set
	// up runs where it stands.
	$effect.pre(() => {
		void [history, vertical, showHistory, labels];
		untrack(() => {
			measure();
			ask();
		});
	});

	/**
	 * Measure the band for `surround`: as it is mounted, before the pane first
	 * asks, and wherever a new picture is asked anyway — never on a resize
	 * alone, which would be a picture per frame of a border's drag (da-jgrn).
	 */
	function measure(): void {
		const box = el?.getBoundingClientRect();
		if (box) bandPx = (vertical ? box.height : box.width) || Infinity;
	}

	/** The axis a drag along the band travels, for the pane's tab swipe. */
	const pans = $derived(vertical ? 'y' : 'x');
	/** Whether the window has left now — and so whether a tap makes an absolute pill. */
	const offNow = $derived(!!middle);
	/**
	 * Whether the window shows time past now (da-nv4g5): a tap or a scrub there
	 * names it, as one before now does. One ending at now names none past it.
	 */
	const showsAhead = () => offNow && windowAbout(middleOf(middle))[1] > Date.now() + EDGE_MS;

	/** Back to now, and the time-based pills — and so the selection — with it: the «now» button, and the «reset» one at a pill. */
	function toNow(): void {
		// Whatever is in hand stops where it is, and nothing of it is committed (da-y6jzs).
		cancelAnimationFrame(coasting);
		coasting = 0;
		cancelAnimationFrame(flying);
		flying = 0;
		inFlight = false;
		arriving = null;
		back = flew = null;
		clearTimeout(settle);
		ungrip();
		drop();
		zoom = null;
		waited = null;
		reach = null;
		leading = 0;
		caughtUp();
		centre = null;
		ask();
		pointAt(null);
	}

	/**
	 * The window onto the selection the reader cannot see.
	 *
	 * `sel`, not `pan`: the window is there BECAUSE of the selection, so
	 * clearing the selection brings it home — the same bargain a click on
	 * the dayview strikes.
	 */
	function toSelection(): void {
		const p = $pointed;
		if (p) centre = { arg: p.at.toISOString(), by: 'sel' };
		ask();
	}

	// ── the picture's geometry ──────────────────────────────────────────

	/**
	 * The picture's time axis on screen, as the last redraw left it.
	 *
	 * Cached rather than read per event: a gesture asks for it on every
	 * move, and it changes only when the picture is replaced or the box
	 * resized — which is exactly when `place` runs.
	 */
	let axis: ReturnType<typeof timeAxis> = null;

	/** Along the axis, whichever way it runs. */
	const along = (x: number, y: number) => (axis?.y ? y : x);

	/**
	 * The window's two ends along the axis, on screen: the picture's own box,
	 * as its holder lays it out — the drawing past it is the surroundings,
	 * and a transform moves the drawing, never the holder.
	 */
	function ends(): [number, number] {
		const r = svgEl()?.closest('.picture')?.getBoundingClientRect();
		if (!r) return [NaN, NaN];
		return axis?.y ? [r.top, r.bottom] : [r.left, r.right];
	}

	/** The history's two ends: the window's, short of the «now» button where it stands (da_cy1fdh4d). None is read before there is a picture. */
	function historyEnds(): [number, number] {
		const [lo, hi] = ends();
		return Number.isNaN(lo) ? [lo, hi] : [lo + taken[0], hi - taken[1]];
	}

	/** How far the picture is slid along its axis at rest, in px: see `askedFor`. */
	let rest = $state(0);

	/**
	 * The window's middle in TIME — the instant it is centred on, or half
	 * of it back from now — and the window about a middle. Never read off
	 * the band's box, which holds the now strip as well as the window: at
	 * the window's end, its start or at now inside it (da-6csum), so the
	 * box's middle is the window's only where the strip happens to balance.
	 * NaN for a hand-written `at` that is no instant the page can read.
	 */
	const middleOf = (at: string | undefined) =>
		at ? (timeArgAt(at)?.getTime() ?? Date.parse(at)) : nowMs() - minutes * 30_000;
	const windowAbout = (middle: number): [number, number] => [middle - minutes * 30_000, middle + minutes * 30_000];

	/**
	 * Every stretch of the picture's axis on screen, as `axis` is read: a
	 * strip standing inside the window cuts it in two at its instant
	 * (da-9g3bf, da-zccjs), the time after it drawn a strip further on.
	 */
	let stretches: NonNullable<ReturnType<typeof timeAxis>>[] = [];

	/** The stretch a point `pos` along the axis is over, or the nearest: a point on the strip is its instant. */
	function stretchAt(pos: number): typeof axis {
		const off = (a: NonNullable<ReturnType<typeof timeAxis>>) => Math.max(a.lo - pos, pos - a.hi);
		return stretches.length > 1 ? stretches.reduce((a, b) => (off(b) < off(a) ? b : a)) : axis;
	}

	/** The instant `pos` px along the axis is, by the picture's own geometry, as it is slid now. */
	function instantAlong(pos: number): number {
		const a = stretchAt(pos);
		if (!a) return NaN;
		const at = instantOn(a, pos);
		// A point on a strip standing inside the window is its instant, whichever
		// stretch it is nearer: read on from that stretch, its far half read
		// minutes before now (da-tglm6).
		return (stretches.length > 1 ? Math.max(a.from, Math.min(a.to, at)) : at) + slid;
	}

	/** The instant a point on screen is, by the picture's own geometry, as it is slid now. */
	const instantAt = (x: number, y: number) => instantAlong(along(x, y));

	/**
	 * The window's own idea of NOW: while it is on now, the now-line's
	 * instant, as far on as the picture has flowed; the clock's in a picture
	 * that does not flow, the one of a pill's section (da-zccjs).
	 */
	const nowMs = () => (offNow || !drawn ? Date.now() : drawn.now + slid);

	/**
	 * The instants the whole picture on screen is drawn between: past the
	 * window either side (`--surround`), and across a now strip that cuts it
	 * into two stretches (da-9g3bf), which `axis`, one stretch, stops at.
	 */
	let spanned: [number, number] = [NaN, NaN];

	/** Where the picture on screen starts drawing. */
	const drawnFrom = () => (Number.isFinite(spanned[0]) ? spanned[0] : (axis?.from ?? NaN));
	/** The instant the picture on screen stops drawing what is known: its now, drawn ahead. */
	const drawnTo = () => drawn?.now ?? (Number.isFinite(spanned[1]) ? spanned[1] : (axis?.to ?? NaN));

	// ── the data (da-0e06p) ────────────────────────────────────────────

	/**
	 * The days the picture crops, by date, as the CLI drew their data layer
	 * (#lib/dayLayers.ts, da-m6i2a): the days the overlay on screen reaches,
	 * asked again after a write, from the store the day strip draws from
	 * too, so neither asks for a day the other holds. One of an older epoch
	 * stands in, mapped by its instants, until the new one lands, and one that
	 * failed is said over the band.
	 */
	let layer = $state.raw<{ days: Map<string, Layer>; failed: Map<string, Layer> }>({ days: new Map(), failed: new Map() });
	/** The epoch today's layer held was asked at: a tap's mark it holds is its own (`unheld`). */
	let todayAsked = $state(-1);
	/** The days last asked, and at which epoch. */
	let wanted = '';
	/** The instants a picture asked for a coast's end will draw, until it does: their days are asked with it (da-vnfr3). */
	let reach: [number, number] | null = null;

	/**
	 * Ask for the days of data the overlay `svg` reaches, and the picture asked
	 * for reaches, that `layer` does not hold: each day either draws, however
	 * far back, and today, which holds the now strip's states — and the days
	 * the picture on now draws, wherever the window is, so the standby's are
	 * held when «now» shows it (da-y6jzs). While the ladder is open, the days
	 * its longest preset shows instead: asked once, as it opens, so a turn finds
	 * each picture's data held.
	 */
	function needLayer(svg: SVGSVGElement): void {
		if (labels || !svg.querySelector('[data-lo]')) return;
		const from = Math.min(drawnFrom(), reach?.[0] ?? Infinity);
		const to = Math.max(Number.isFinite(spanned[1]) ? spanned[1] : drawnTo(), reach?.[1] ?? -Infinity);
		if (!Number.isFinite(from)) return;
		const home = spanDates(Date.now() - (surround + 1) * minutes * 60_000, Date.now() + minutes * 60_000);
		const turn = wheel && PRESET * Math.max(wheel.minutes, stepMinutes(NOWVIEW_STEPS.at(-1)!)) * 60_000;
		const dates = turn ? [...new Set([...spanDates(instantMs() - turn, instantMs() + turn), dateBack(0)])] : [...new Set([...spanDates(from, to), ...home])];
		const key = `${vertical} ${epoch} ${dates.join(' ')}`;
		const asking = epoch;
		if (key === wanted) return;
		wanted = key;
		// A day not held is what the store has of it until its answer lands:
		// after a reload, its kept picture, today's included (da-8xy6u).
		for (const date of dates)
			if (!layer.days.has(date))
				void standIn(date, vertical).then((day) => {
					if (!day || key !== wanted || layer.days.has(date) || layer.failed.has(date)) return;
					layer = { days: new Map([...layer.days, [date, day]]), failed: layer.failed };
				});
		for (const [i, asked] of layers(dates, epoch, vertical).entries())
			void asked.then((day) => {
				// A day held as it is leaves the picture alone: a recompose is a redraw.
				if (key !== wanted || (layer.days.get(dates[i]) === day && !layer.failed.has(dates[i]))) return;
				const [days, failed] = [layer.days, layer.failed].map((of) => new Map([...of].filter(([date]) => wheel || dates.includes(date))));
				if (day.error) failed.set(dates[i], day);
				else {
					days.set(dates[i], day);
					failed.delete(dates[i]);
					if (dates[i] === dateBack(0)) todayAsked = asking;
				}
				layer = { days, failed };
			});
	}

	// A write asks for the data again, whether or not the overlay it also
	// asks for comes back any different; and the ladder's days as it opens, the window's as it closes.
	$effect(() => {
		void [epoch, laddered];
		untrack(() => {
			const svg = svgEl();
			if (svg) needLayer(svg);
		});
	});

	/** The argv each picture was laid out for, sized: one landing under a finger waits for the lift (#lib/hover.ts), and is not the one on screen till then. */
	const argvOf = new WeakMap<Element, string[]>();
	/** The last one laid out for: that of a picture handed on as text (the snapshot), or drawn as a copy. */
	let composed: string[] = [];
	/** The argv of the picture on screen: a picture of `spec` is the one asked for. */
	const drewFor = () => argvOf.get(svgEl()!) ?? composed;
	const current = () => {
		const drew = drewFor();
		return spec.argv.every((word, i) => drew[i] === word);
	};

	/**
	 * The overlay on screen and when it came, which is when datum counted its
	 * relative axis from now: its ticks stand a little off the instants
	 * `[data-lo]` maps (about the plot's margin), so that instant is not read
	 * off them (`drift`). A recompose of the same overlay, for new data, keeps it.
	 */
	let overlayAt = { overlay: '', at: NaN };
	/** The overlay datum drew, with the days' data laid under it: its strip is now's (da-dv45l). */
	const crop = (overlay: string, argv: string[]) => {
		if (overlay !== overlayAt.overlay) overlayAt = { overlay, at: Date.now() };
		const svg = compose(overlay, labels ? [] : [...layer.days.values(), ...layer.failed.values()], Date.now());
		composed = argv;
		if (typeof svg !== 'string') argvOf.set(svg, argv);
		return svg;
	};

	/**
	 * The gesture in hand: what the band is scaled by, about which x, and the
	 * scale the fingers or the wheel made, which `scale` shows as the window
	 * it would ask for. `held`, the window it asked for, once it is let go:
	 * the picture stays scaled, exactly as it was under the fingers, until
	 * datum's picture of that window replaces it (da-ygpto).
	 *
	 * A pinch scales about the fingers, and a ctrl+wheel on a window
	 * panned off now about the pointer (da-3zpdx, vividn: «if my fingers are on the time of two different
	 * occur dots moving the two fingers should track with the occur dots
	 * regardless if panning or zooming»): `at` is the instant under them
	 * where they landed, and `shift` how far the band is slid since, so
	 * the instant stays under their middle and, by the scale, each finger's
	 * under it. A handle's drag has neither, nor a ctrl+wheel on now
	 * (da-89vsn): it scales about the anchor, or about the window's right
	 * edge, `at` the instant there, once now is past it (da-2x9eq).
	 */
	let zoom = $state.raw<{ origin: number; scale: number; raw: number; held?: string; at?: number; shift?: number; clicked?: { x: number; y: number } } | null>(null);
	/**
	 * A resize's stretch (da-0zd8t): the pane's box along time over the
	 * picture's, until the picture drawn for the box lands. vividn, 2026-12-02:
	 * «when resizing nowview, the axis labels stretch instead of staying the
	 * same size». So the band is scaled as a gesture scales it, along time
	 * alone, about the picture's start, and a label, a dot and the strip at now
	 * keep their size; never the whole picture to its box, as CliOutput's
	 * `.stretch` scales any other picture.
	 */
	let fit = $state(1);
	/** What the band is scaled by along time: the gesture's scale, by the resize's. */
	const stretch = $derived((zoom?.scale ?? 1) * fit);
	/**
	 * Whether the window is ahead of now because the selection is (da-nv4g5,
	 * vividn, 2026-12-01: «It should slide over into the future as you're
	 * sliding the time adjuster (and then slide back if you cancel or move
	 * the selected time over»): it goes with that time, and home with it (1).
	 * Or behind it, on a time swept past its far edge (-1, `sweep`); 0 is neither.
	 */
	let leading: -1 | 0 | 1 = 0;
	/** The frame a follow of the pills waits on, while it flies (`go`): it asks for no rule. */
	let flying = 0;
	/** Whether it flies, as the band says (`data-flying`), for a hand driving it to wait on. */
	let inFlight = $state(false);

	// ── the flow ───────────────────────────────────────────────────────

	/**
	 * The picture on screen, when it is drawn ahead to be slid: the instant
	 * its now-line is, how many ms one of its user units is worth, how many
	 * CSS px a unit is on screen, and how far ahead of its now it draws.
	 * Read off its own attributes — the day's axis (`data-from` … `data-hi`)
	 * and the now-line's `data-now` — and its screen scale.
	 */
	let drawn: { now: number; msPerUnit: number; pxPerUnit: number; ahead: number } | null = null;
	/** How far the `.flow` groups are slid, in ms of the picture's time: 0 whenever `drawn` is null. */
	let slid = 0;
	/** The picture `refills` last asked to be replaced, by its now. */
	let refilled = NaN;
	/** Bumped to ask datum for the picture again: what it drew ahead is half spent. */
	let refills = $state(0);
	let wait: ReturnType<typeof setTimeout> | undefined;
	let flowing = 0;
	/**
	 * Slide again in `ms`: steps near a frame apart each on a frame, as a timer
	 * alone drew two in one and none in the next (da_hxrff953); slower ones on
	 * the timer, a frame more at each being a beat that falls behind the clock.
	 */
	function flowIn(ms: number): void {
		wait = setTimeout(ms < 250 ? () => (flowing = requestAnimationFrame(flow)) : flow, ms);
	}

	function readDrawn(svg: SVGSVGElement | null): typeof drawn {
		const day = svg?.querySelector('.flow') && svg.querySelector('[data-lo]');
		const line = svg?.querySelector('.current-time-line');
		if (!day || !line) return null;
		const num = (el: Element, name: string) => Number(el.getAttribute(name));
		const [from, to] = ['data-from', 'data-to'].map((a) => Date.parse(day.getAttribute(a) ?? ''));
		const [lo, hi, at] = [num(day, 'data-lo'), num(day, 'data-hi'), num(line, 'data-now')];
		const msPerUnit = (to - from) / (hi - lo);
		if (!(msPerUnit > 0) || !Number.isFinite(at)) return null;
		const now = from + (at - lo) * msPerUnit;
		const ctm = svg!.getScreenCTM();
		const pxPerUnit = Math.abs((vertical ? ctm?.d : ctm?.a) ?? 0) || 1;
		return { now, msPerUnit, pxPerUnit, ahead: to - now };
	}

	/**
	 * Slide the `.flow` groups to the clock, and come back when the clock
	 * has moved them again: where a second moves them a unit or more, once
	 * they have moved a device pixel, and never sooner than a frame
	 * (da-k2088: on every frame, a 2m window on a phone moved an eighth of
	 * one and restyled 60 times a second); a quarter of a unit's worth later
	 * where it does not — a 12h window moves a pixel in a couple of minutes.
	 * Off now, or on a picture not drawn ahead, nothing slides. The
	 * transform is set on the groups themselves: a custom property on the
	 * band restyled everything under it.
	 */
	function flow(): void {
		clearTimeout(wait);
		cancelAnimationFrame(flowing);
		// A gesture let go of holds its picture as it was slid: a pinch that
		// took the window off now must not slide the data back under it. So
		// nothing here runs, the reset off now included, until `place` lets
		// the hold go as the picture of its window lands, and calls this again.
		if (zoom?.held) return;
		const groups = el?.querySelectorAll<SVGElement>('.nowview-band svg.svg .flow') ?? [];
		if (!drawn || offNow) {
			for (const g of groups) g.style.removeProperty('transform');
			if (slid) drawPointed(el);
			slid = 0;
			const next = drift();
			clearFar();
			if (next !== undefined) flowIn(next);
			return;
		}
		slid = Math.max(0, Date.now() - drawn.now);
		const by = `${vertical ? 'translateY' : 'translateX'}(${-slid / drawn.msPerUnit}px)`;
		for (const g of groups) g.style.transform = by;
		outlineSelected(el);
		clearFar();
		if (slid > drawn.ahead / 2 && refilled !== drawn.now) {
			refilled = drawn.now;
			refills += 1;
		}
		const pixel = drawn.msPerUnit / (drawn.pxPerUnit * devicePixelRatio);
		flowIn(drawn.msPerUnit < 1000 ? pixel : Math.min(drawn.msPerUnit / 4, 1000));
	}

	/**
	 * Off now with no pill the window stands in absolute time and the clock
	 * moves on (da-8vge4, vividn, 2026-12-01: «The relative time axis should
	 * be slowly drifting»): the relative axis — its ticks, labels and dotted
	 * lines, which datum counted from its now as it drew — slides on by the
	 * time since, so each stands where its words say, and the picture is asked
	 * again a minute on, or half a window for a shorter one. A pill holds it:
	 * an absolute one's axis counts from the pill, and a relative one moves
	 * the window with it (`pinned`). How long until it moves a device pixel;
	 * none where it does not slide.
	 */
	function drift(): number | undefined {
		const svg = svgEl();
		const marks = svg?.querySelectorAll<SVGElement>(':scope > .plot > :is(.tick, .tick-label, .gridline)') ?? [];
		const day = svg?.querySelector<SVGElement>('[data-lo]');
		const ms = day ? (Date.parse(day.dataset.to ?? '') - Date.parse(day.dataset.from ?? '')) / (Number(day.dataset.hi) - Number(day.dataset.lo)) : NaN;
		if (svg && ms > 0 && leading && counted && !zoom) return void recount(svg, marks, ms);
		if (!svg || !(ms > 0 && ms < Infinity) || !offNow || pill || zoom || !Number.isFinite(overlayAt.at)) {
			for (const m of marks) m.style.removeProperty('transform');
			return undefined;
		}
		const since = Date.now() - overlayAt.at;
		for (const m of marks) m.style.transform = `${vertical ? 'translateY' : 'translateX'}(${since / ms}px)`;
		clearCut();
		if (since > Math.min(minutes * 30_000, 60_000) && refilled !== overlayAt.at) {
			refilled = overlayAt.at;
			refills += 1;
		}
		const ctm = svg.getScreenCTM();
		const pixel = ms / ((Math.abs((vertical ? ctm?.d : ctm?.a) ?? 0) || 1) * devicePixelRatio);
		return ms < 1000 ? pixel : Math.min(ms / 4, 1000);
	}

	/**
	 * The relative axis of a picture counted from another time than the one
	 * leading the window past now, slid to count from it, `ms` a unit: each mark
	 * where datum's next picture rules it, a now strip's width further on once
	 * past the strip (da_1ut3ql37).
	 */
	function recount(svg: SVGSVGElement, marks: Iterable<SVGElement>, ms: number): void {
		const word = drewWith('-t');
		const by = word ? (+counted!.at - (word === 'now' ? drewNow() : Date.parse(word))) / ms : 0;
		const [one, two] = [...svg.querySelectorAll<SVGElement>('[data-lo]')].map((g) => g.dataset);
		const [end, on] = [Number(one.hi), Number(two?.lo ?? one.hi)];
		for (const m of marks) {
			const at = Number(m.getAttribute(vertical ? 'y1' : 'x1') ?? m.getAttribute(vertical ? 'y' : 'x')) + marginOf(svg);
			const strip = at <= end && at + by > end ? on - end : at >= on && at + by < on ? end - on : 0;
			m.style.transform = `${vertical ? 'translateY' : 'translateX'}(${by + strip}px)`;
		}
	}

	// Leaving now stops the slide, and the window is placed on the picture
	// as any pan's is (`restFor`); coming back starts it. A trigger on
	// `offNow` alone: `place` starts the loop on each picture it reads, and
	// the loop then schedules itself for as long as there is one to slide.
	$effect.pre(() => {
		void offNow;
		untrack(flow);
	});

	/**
	 * A relative pill off now holds the window at its distance from now
	 * (da-8vge4, vividn: «If you have a relative time pill selected, then the
	 * relative time axis should become fixed in place and instead the absolute
	 * time (and data) should slowly drift»): as the pill moves on with the
	 * minute (`pointed`), the window moves on with it. Its going leaves the
	 * window where it stands.
	 */
	let pinned: { rel: number; at: number } | null = null;
	$effect.pre(() => {
		const p = pill;
		untrack(() => {
			const was = pinned;
			pinned = p?.rel === undefined ? null : { rel: p.rel, at: +p.at };
			const middle = centre && middleOf(centre.arg);
			if (!was || !pinned || was.rel !== pinned.rel || pinned.at === was.at || zoom || !centre || !Number.isFinite(middle)) return;
			centre = { ...centre, arg: new Date(middle! + pinned.at - was.at).toISOString() };
			ask();
		});
	});

	// ── the now section (da-d6vzq) ─────────────────────────────────────

	/** What the now section's strip draws: today's layer, the taps it does not hold, the slot's size. */
	const stripProps = $state<{ doc: Document | null | undefined; pending: Mark[]; width: number; height: number; vertical: boolean; prefix: string }>({
		doc: null,
		pending: [],
		width: 0,
		height: 0,
		vertical: false,
		prefix: 'nowstrip-'
	});
	$effect(() => {
		void $minute;
		stripProps.doc = layer.days.get(dateBack(0))?.doc();
		stripProps.pending = unheld($taps, todayAsked);
		stripProps.vertical = vertical;
	});
	/** The strip on screen, and the group of the picture it is mounted in. */
	let strip: { host: SVGGElement; app: Record<string, unknown> } | null = null;

	/** Mount the strip over the now section of a picture this widget composed, once a picture. */
	function mountStrip(svg: SVGSVGElement | null): void {
		const slot = svg?.querySelector('.at-now rect.now-strip');
		if (strip && strip.host.previousElementSibling === slot) return;
		if (strip) void unmount(strip.app);
		strip = null;
		if (!slot) return;
		const host = document.createElementNS('http://www.w3.org/2000/svg', 'g');
		host.setAttribute('class', 'now-live');
		host.setAttribute('transform', `translate(${slot.getAttribute('x')} ${slot.getAttribute('y')})`);
		slot.after(host);
		[stripProps.width, stripProps.height] = ['width', 'height'].map((n) => Number(slot.getAttribute(n)));
		strip = { host, app: mount(NowStrip, { target: host, props: stripProps }) };
	}

	let unhide: ReturnType<typeof setTimeout> | undefined;
	/** Hide each dot of the history the strip still draws, until the strip's reaches the now-line. */
	function holdBack(svg: SVGSVGElement | null): void {
		clearTimeout(unhide);
		const now = Date.now();
		let next = Infinity;
		for (const dot of svg?.querySelectorAll<SVGElement>('.point-bg[data-at]') ?? []) {
			const age = now - Date.parse(dot.dataset.at ?? '');
			// A strip whose now stands at its middle shows a dot half as long (da-gifvw).
			const shows = $centred ? STRIP_MS / 2 : STRIP_MS;
			const wait = strip && !offNow && age >= 0 && age < shows ? shows - age : 0;
			const symbol = dot.nextElementSibling as SVGElement | null;
			for (const el of [dot, symbol?.matches('.point-bg') ? null : symbol]) if (el) el.style.visibility = wait ? 'hidden' : '';
			if (wait) next = Math.min(next, wait);
		}
		if (next < Infinity) unhide = setTimeout(() => holdBack(svgEl()), next);
	}

	/**
	 * The gridlines' positions along the axis, as the CLI ruled them.
	 *
	 * Which minutes a picture marks is the picture's to say — a 30-minute
	 * window rules five-minute steps, a 12-hour one rules hours — so a
	 * press snaps to what is DRAWN and never to a number computed here.
	 */
	function gridlines(of = '.gridline'): number[] {
		const svg = svgEl();
		// A clock time still to come is drawn ahead, behind the clip at the now-line.
		const now = drawn ? drawn.now + slid : Infinity;
		const shown = (l: Element) => !(Date.parse(l.getAttribute('data-at') ?? '') - now > 1);
		return [...(svg?.querySelectorAll(of) ?? [])].filter(shown).map((l) => {
			const r = l.getBoundingClientRect();
			return axis?.y ? r.top + r.height / 2 : r.left + r.width / 2;
		});
	}

	/**
	 * How wide the NOW region is for a finger: the strip at and beyond the
	 * now-line, plus this much of the band before it.
	 *
	 * 24px is a fingertip's half-width. The strip the CLI draws right of the
	 * now-line is the current states' (`.now-chunk`) and is only as wide as
	 * the clock label under it — around 30px in a wide pane and less in a
	 * narrow one — so aiming at the strip alone would be aiming at a target
	 * too small to hit. A window not on now has no now region at all.
	 */
	const NOW_PX = 24;

	function inNowRegion(x: number, y: number): boolean {
		const svg = svgEl();
		const line = svg?.querySelector('.current-time-line');
		const r = line?.getBoundingClientRect();
		if (!r) return false;
		// A now-line drawn in the surroundings is off the window, which then has no now region.
		const at = along(r.left + r.width / 2, r.top + r.height / 2);
		const [lo, hi] = ends();
		if (!(at >= lo - 1 && at <= hi + 1)) return false;
		return along(x, y) >= at - NOW_PX;
	}

	// ── the one-pointer gestures ───────────────────────────────────────

	/** The press in hand, and what it has become. */
	let press: Press | null = null;
	let mode: Mode = $state('press');
	/** Where the pointer is, for the timer that has no event of its own. */
	let last = { x: 0, y: 0 };
	/** Whether the press has lasted long enough to be a range. */
	let long = false;
	/** When the press went down, by its event's stamp, which a move's is read against. */
	let pressedAt = 0;
	/** How far the band is dragged while a pan is in hand, in px. */
	let panned = $state(0);
	let held: ReturnType<typeof setTimeout> | undefined;
	/**
	 * What the press went down ON, for the tap that may inspect it
	 * (da-pzzoz). The element and not the id: a picture is redrawn under a
	 * finger by the minute tick, so the id is read at the LIFT — off the
	 * element under the pointer then, which `finish` is handed.
	 */
	let onMark: Element | null = null;
	/**
	 * Where the wait is DRAWN, in px across the widget's box, while a press
	 * is still undecided.
	 *
	 * The long press used to commit to a range, and the bar dropping at that
	 * moment was how a thumb learned the press had registered (da-rskp). It
	 * does not commit any more — a still long press is a time and a
	 * travelling one a range — so the feedback it took with it is owed back,
	 * and this is it: a ring that closes over the wait, and a dashed stem
	 * through the band once the wait is up, which is the shape the range's
	 * own line has. Nothing is selected while it shows: it says only that
	 * the finger has been heard.
	 */
	let waiting = $state.raw<{ x: number; y: number } | null>(null);

	/**
	 * Which TIME AXIS a point is on, if either (da-b9glf): the relative one
	 * — its line and the ticks and labels beyond it, below the plot or, when
	 * time runs down, left of it — or the clock's, across the bands from it.
	 */
	function axisAt(x: number, y: number, reach = 2): 'rel' | 'abs' | null {
		const svg = svgEl();
		const [rel, abs] = ['path.axis', 'path.clock-axis'].map((s) => svg?.querySelector(s)?.getBoundingClientRect());
		if (!axis) return null;
		if (rel && (axis.y ? x <= rel.right + reach : y >= rel.top - reach)) return 'rel';
		if (abs && (axis.y ? x >= abs.left - reach : y <= abs.bottom + reach)) return 'abs';
		return null;
	}

	/** Where an instant is along the axis on screen, as the picture is slid now: `instantAlong` turned round. */
	function posOf(ms: number): number {
		const t = ms - slid;
		const a = stretches.find((s) => s.from <= t && t <= s.to) ?? axis;
		return a ? a.lo + (t - a.from) / msPerPx(a) : NaN;
	}

	/**
	 * The instant of the occur dot or the state change nearest `pos` along
	 * the axis, within `px`, or null (da-b9glf): a dot's time, and each end
	 * of a block before now — one still running ends at no change.
	 */
	function dataNear(pos: number, px: number): number | null {
		const svg = svgEl();
		if (!svg || !axis) return null;
		const at = (el: Element, name: string) => Date.parse(el.getAttribute(name) ?? '');
		const instants = [
			...[...svg.querySelectorAll('[data-field][data-at]')].map((d) => at(d, 'data-at')),
			...[...svg.querySelectorAll('rect.block')].flatMap((b) => [at(b, 'data-from'), at(b, 'data-to')])
		].filter((t) => t < nowMs() - EDGE_MS);
		let best: number | null = null;
		let off = px;
		for (const t of instants) {
			const d = Math.abs(posOf(t) - pos);
			if (d <= off) [best, off] = [t, d];
		}
		return best;
	}

	/** How near a scrub of the clock axis passes a dot or a state change to stop on it: a few px, not a magnet. */
	const SCRUB_SNAP_PX = 4;
	/** How far into the band a press takes an axis, unless it lands on a mark: its strip is only 18px, and a finger that missed it panned (da-tglm6). */
	const AXIS_REACH_PX = 8;
	/** Which axis the scrub in hand is of. */
	let scrubbing: 'rel' | 'abs' = 'rel';
	/**
	 * What a scrub's press landed on, until it travels: a label, whose time
	 * is selected and stays so however the finger shakes, or the id of a pill,
	 * which a still lift dismisses, or unlocks, a hold locks, and which selects nothing meanwhile.
	 */
	let landedOn: { pill?: string } | null = null;
	/** The pill the press in hand is on, as `onPillDown` hands it to `begin`. */
	let pillDown: string | undefined;
	/** Whether the press in hand went down on the «now» button: a drag or a pinch from it is the band's, and still, it is the button's click. */
	let onHome = false;
	/**
	 * The press on the handle's axis just out of the diamond, which may be its (da-5whsm,
	 * vividn: «if you click immediately below it and start dragging left and
	 * right, you probably want to be grabbing the white diamond and rescaling
	 * rather than scrubbing the time pill»).
	 */
	let underHandle: PointerEvent | null = null;
	/** How far across the axis from the diamond's middle a press is still under it. */
	const BESIDE_PX = 24;
	/**
	 * The time pill a scrub of the OTHER axis gives a LENGTH to: its instant
	 * in ms, and its `rel` where it is relative. An absolute pill takes one
	 * from the relative axis (da-f4sto, vividn: «when an absolute time is
	 * selected and you press in the relative time axis it adds a dur
	 * automatically»), a relative one from the clock's (da-vfxgp, «rel first
	 * then abs -> hmmm spawn a dur pill down on the rel axis I suppose?»), a
	 * press on the length's own pill from either. Set by a press before it,
	 * and kept for the scrub, so the time stays and the span runs from the
	 * finger to it, a duration ending at its time.
	 */
	let lengthTo: { at: number; rel?: number } | null = null;
	/** Whether the scrub in hand moves the selected time, traveled: the window follows it past the far edge (`sweep`). */
	let sweeping = false;
	/**
	 * The band's axis as it stood when the window began to follow the scrub in
	 * hand: the finger names its times by it to the lift, run on past its end,
	 * or the band moving under the finger would move the time it moves for.
	 */
	let ruler: { axis: NonNullable<ReturnType<typeof timeAxis>>; slid: number } | null = null;
	/** When an axis last made a selection by a press: the pill it leaves under the finger, a double tap's second is not a tap on it. */
	let axisPressed = -Infinity;

	/**
	 * The selection a label under a point of the axis `on` names, if one is
	 * within a fingertip of it along the axis (da-tglm6, vividn: «if you tap
	 * on an axis label it always puts a selection time right there»): a clock
	 * label's time from its mark, a relative one's by its words from the
	 * instant they count from, the selection or now.
	 */
	function labelAt(x: number, y: number, on: 'rel' | 'abs') {
		const pos = along(x, y);
		let near: SVGElement | null = null;
		let off = SLOP_PX;
		for (const l of svgEl()?.querySelectorAll<SVGElement>(on === 'abs' ? '.clock-label' : '.tick-label') ?? []) {
			if (l.style.visibility === 'hidden' || !l.textContent) continue;
			const r = l.getBoundingClientRect();
			const [a, b] = axis?.y ? [r.top, r.bottom] : [r.left, r.right];
			const d = Math.max(a - pos, pos - b, 0);
			if (d <= off && (d < off || !near)) [near, off] = [l, d];
		}
		if (!near) return null;
		if (on === 'abs') {
			const at = Date.parse(near.previousElementSibling?.getAttribute('data-at') ?? '');
			return Number.isNaN(at) ? null : lengthTo ? lengthOf(at) : exact(at);
		}
		const word = /^t?([-+])(.+)$/.exec(near.textContent ?? '');
		const by = word ? stepMinutes(word[2]) * (word[1] === '-' ? -1 : 1) : NaN;
		const at = instantMs() + by * 60_000;
		// As a scrub's: a label at the pill or past it leaves the pill and no length.
		if (lengthTo && !Number.isNaN(at)) return lengthOf(at);
		return Number.isNaN(at) || (at >= nowMs() && !showsAhead()) ? null : { rel: (nowMs() - at) / 60_000, from: 'nowview' as const };
	}

	/**
	 * The time a scrub at a point names: the clock's, stopping on what it
	 * passes, or the relative axis's. In a window ending at now, from now on
	 * it names none, on either axis, as a selection at now is none: the
	 * clock's used to run on into the future under the finger (da-tglm6). A
	 * window showing the future names it (da-nv4g5).
	 */
	function scrubAt(x: number, y: number) {
		const at = ruler ? instantOn(ruler.axis, along(x, y)) + ruler.slid : instantAt(x, y);
		if (lengthTo) return lengthOf(at);
		if (at >= nowMs() - EDGE_MS && !showsAhead()) return null;
		if (scrubbing === 'rel') return selection(at, undefined, 'rel');
		const near = dataNear(ruler ? posOf(at) : along(x, y), SCRUB_SNAP_PX);
		return near === null ? selection(at, undefined, 'abs') : exact(near);
	}

	function begin(event: PointerEvent): void {
		if (event.button > 0) return;
		caughtUp();
		onHome = !!(event.target as Element | null)?.closest('.nowview-now');
		press = {
			x: event.clientX,
			y: event.clientY,
			inNow: inNowRegion(event.clientX, event.clientY),
			atOnce: event.shiftKey,
			twice: !onHome && secondTap(event)
		};
		// A time axis SCRUBS (da-xg1vi, vividn: «if you touch in the time
		// axis and drag around, in this case, do not pan but rather be able to
		// precisely choose a time»): the time under the finger at once, and
		// wherever it goes until the lift. The clock's is absolute and stops
		// a few px either side of a dot or a state change; the relative one's
		// is relative and not snapped, which is the point (da-b9glf).
		const on = onHome ? null : pillDown ? (pillDown === SPAN_ID || $pointed?.rel !== undefined ? 'rel' : 'abs') : axisAt(press.x, press.y, markOf(event.target) ? 2 : AXIS_REACH_PX);
		if (on) {
			mode = 'scrub';
			scrubbing = on;
			waiting = null;
			// A press later than the pill waits on a length running forward
			// (vividn 11-03: «we will need to handle the dur_forward
			// discussion»): it makes a time of its axis's kind, as with none.
			const other = pillDown === SPAN_ID || (on === 'rel' ? !!counted : pill?.rel !== undefined);
			lengthTo = pill && other && instantAt(press.x, press.y) < +pill.at ? { at: +pill.at, rel: pill.rel } : null;
			if (pillDown) {
				landedOn = { pill: pillDown };
				// Held still it locks, and its lift is then no tap (da_vnwsjf0c).
				clearTimeout(held);
				held = setTimeout(() => {
					if (!landedOn?.pill) return;
					toggleLockPill(landedOn.pill);
					landedOn = {};
				}, LONG_MS);
				return;
			}
			// Just out of its diamond, the press waits: along the axis it is the
			// handle's drag, and a still lift the time (da-5whsm).
			const h = on === 'rel' ? handle : null;
			const [hx, hy] = h ? [boxAt.x + h.x, boxAt.y + h.y] : [NaN, NaN];
			if (h && Math.abs(along(press.x - hx, press.y - hy)) <= HANDLE_PX / 2 && Math.abs(along(press.y - hy, press.x - hx)) <= BESIDE_PX) {
				underHandle = event;
				return void (landedOn = {});
			}
			const label = labelAt(press.x, press.y, on);
			landedOn = label && {};
			axisPressed = event.timeStamp;
			return pointAt(label ?? scrubAt(press.x, press.y));
		}
		mode = 'press';
		long = false;
		pressedAt = event.timeStamp;
		onMark = markOf(event.target);
		last = { x: event.clientX, y: event.clientY };
		if (onHome) return void (waiting = null);
		const home = el?.getBoundingClientRect();
		waiting = home ? { x: event.clientX - home.x, y: event.clientY - home.y } : null;
		clearTimeout(held);
		held = setTimeout(() => {
			long = true;
			step(last.x, last.y);
		}, LONG_MS);
	}

	/** A press the pinch took over, or a cancel: nothing of it happens. */
	function drop(): void {
		clearTimeout(held);
		press = null;
		onMark = null;
		waiting = null;
		landedOn = null;
		underHandle = null;
		lengthTo = null;
		sweeping = false;
		ruler = null;
		mode = 'press';
		long = false;
		panned = 0;
		track = [];
		caught = false;
	}

	/** Run the machine to where the pointer is now, at `t` (its event's own time), and do what the mode does. */
	function step(x: number, y: number, t = performance.now()): void {
		if (!press || !axis) return;
		if (mode === 'scrub') {
			const still = Math.hypot(x - press.x, y - press.y) <= SLOP_PX;
			if (landedOn && still) return;
			landedOn = null;
			sweeping ||= !still && !lengthTo && leading < 1;
			return pointAt(scrubAt(x, y));
		}
		const was = mode;
		// The machine reads «sideways» as «along time»: hand it the axes
		// turned when time runs down.
		mode = axis.y
			? advance(mode, { ...press, x: press.y, y: press.x }, y, x, long)
			: advance(mode, press, x, y, long);
		// The wait's mark belongs to a press that is still undecided; a
		// gesture that has committed draws its own thing.
		if (mode !== 'press' && mode !== 'hold') waiting = null;
		// A long press that travels SCRUBS (da-w6yft), as a time axis does: of
		// the window's own kind, relative on now and absolute off it.
		if (mode === 'scrub') {
			scrubbing = offNow ? 'abs' : 'rel';
			sweeping = leading < 1;
			return pointAt(scrubAt(x, y));
		}
		// A double tap's duration: the selection before its first tap is back (da-fzdkc).
		if (press.twice && was !== mode && (mode === 'range' || mode === 'now')) takeBackTap();
		if (mode === 'range' && was !== 'range') pointAt(selection(instantAt(press.x, press.y)));
		if (mode === 'pan') {
			raw = along(x, y) - along(press.x, press.y);
			track = tracked(track, raw, t);
			panned = stopAtNow(raw);
		}
		if (mode === 'range') range(instantAt(press.x, press.y), instantAt(x, y));
		if (mode === 'now') pointAt({ rel: 0, span: stepped(nowMs() - instantAt(x, y)), from: 'nowview' });
	}

	/**
	 * The selection an instant in this window is: absolute (`abs`) or
	 * RELATIVE (`rel`), by the axis that made it (da-b9glf); where none did,
	 * relative while the window is on now — so a `-q` stays on its gridline
	 * and the entry is logged that long before the Enter — and absolute once
	 * it is not. Either is to the window's own step (`tapStep`): seconds on a
	 * window of a few minutes, whole minutes from 30 up.
	 */
	const selection = (ms: number, span?: number, kind: 'abs' | 'rel' = offNow ? 'abs' : 'rel') =>
		kind === 'abs'
			? { at: new Date(ms), step: grain(), span, from: 'nowview' as const }
			: { rel: Math.max(showsAhead() ? -Infinity : 0, (Math.round((nowMs() - ms) / 1000 / grain()) * grain()) / 60), span, from: 'nowview' as const };
	/** `lengthTo`'s pill, as it was, with the span back from it to `ms` in the window's step: none from it on. */
	const lengthOf = (ms: number) => {
		const { at, rel } = lengthTo!;
		const span = (Math.max(0, Math.round((at - ms) / 1000 / grain())) * grain()) / 60;
		return rel === undefined ? { at: new Date(at), step: 1, span, from: 'nowview' as const } : { rel, span, from: 'nowview' as const };
	};
	/** An instant a mark or a clock time names, absolute and to the second: what a snap lands on. */
	const exact = (ms: number) => ({ at: new Date(ms), step: 1, from: 'nowview' as const });

	/** A range between two instants: it ENDS at the later, because a duration runs back. */
	function range(a: number, b: number): void {
		const [from, to] = a <= b ? [a, b] : [b, a];
		pointAt(selection(to, stepped(to - from)));
	}

	/** A length of `ms` in minutes, to the step a press snaps to. */
	const stepped = (ms: number) => (Math.round(ms / 1000 / grain()) * grain()) / 60;

	/**
	 * A tap: the selection lands where it fell, and the window is left alone
	 * — on a mark of either axis within a finger's reach (`SNAP_PX`),
	 * absolute for a clock time, relative for a relative one (da-b9glf).
	 */
	function tap(x: number, y: number): void {
		if (!axis) return;
		const pos = along(x, y);
		// The window's own kind first, which a mark of the other standing on it does not displace.
		// Not the ruler's zero, the pill it counts from: a double tap's second would make its first's time relative (da_geof2jrh).
		const zero = counted ? posOf(+counted.at) : NaN;
		const [rel, abs] = [gridlines().filter((p) => !(Math.abs(p - zero) < 1)), gridlines('.clock-mark')];
		const p = snapTo(pos, offNow ? [...abs, ...rel] : [...rel, ...abs]);
		const at = instantAlong(p);
		const kind = p === pos ? undefined : (offNow ? abs.includes(p) : !rel.includes(p)) ? 'abs' : 'rel';
		pointAt(kind === 'abs' ? exact(at) : selection(at, undefined, kind));
	}

	/** A long press let go where it was, or a right click: on a dot or a state change within reach, its instant; else a tap's (da-b9glf). */
	function holdAt(x: number, y: number): void {
		const at = axis ? dataNear(along(x, y), SNAP_PX) : null;
		if (at === null) return tap(x, y);
		pointAt(exact(at));
	}

	/**
	 * The window the pan has dragged it to: the drag moves the content, so
	 * the span moves the other way. The picture stays where the finger left
	 * it, and datum is asked for another only when the window has left what
	 * this one drew (da-61nm8). The now strip stands at now on the timeline,
	 * and slides with it (da-dv45l).
	 */
	function commitPan(): void {
		if (!axis) return drop();
		// As far on as now, the window is on now again: it flows with the clock.
		const home = panned <= nowPan() + 0.5;
		const [lo, hi] = windowAt(panned);
		centre = home ? null : { arg: new Date((lo + hi) / 2).toISOString(), by: 'pan' };
		rest += panned;
		panned = 0;
		if (home || !holds(lo, hi)) ask();
		else void tick().then(place);
	}

	/** The window the band slid `pan` px from where it rests shows. */
	function windowAt(pan: number): number[] {
		const was = middleOf(middle);
		return Number.isFinite(was) ? windowAbout(was - pan * msPerPx(axis!)) : ends().map((p) => instantOn(axis!, p - pan) + slid);
	}

	/**
	 * Whether the picture on screen holds the window `lo` … `hi` and a drag
	 * and the longest coast past it either way, short of now (da-vnfr3): a
	 * pan that leaves less is asked for again where it lets go, ahead of the
	 * hand.
	 */
	function holds(lo: number, hi: number): boolean {
		const coast = 2 * COAST_PX * msPerPx(axis!);
		const end = Number.isFinite(spanned[1]) ? spanned[1] : drawnTo();
		return lo - coast >= drawnFrom() - EDGE_MS && Math.min(hi + coast, Date.now()) <= end + EDGE_MS;
	}

	// ── the stop at now, and the coast (da-v8gzq) ──────────────────────
	//
	// vividn, 2026-10-27: «let's stop letting you pan into the future on
	// nowview, it should just elastically stop at now» and «maybe add some
	// acceleration so that you can pan with velocity/inertia».

	/** How far past now a pan goes at most, in px: it resists the whole way, and springs back. */
	const STRETCH_PX = 48;

	/** The pan's slide in px as the finger alone would make it, and its last moves, for the speed a lift carries. */
	let raw = 0;
	let track: Sample[] = [];
	/** The frame a coast or a spring back waits on, while one runs. */
	let coasting = 0;
	/** Whether the press in hand stopped a coast: then a still lift is no tap. */
	let caught = false;

	/** The pan, in px, that puts the window on now. */
	const nowPan = () => (axis ? (middleOf(middle) - middleOf(undefined)) / msPerPx(axis) : -Infinity);

	/**
	 * Whether the band on SCREEN is off now (da-y6jzs): at rest, the window;
	 * mid-drag, mid-coast or mid-pinch, the slide on it, as its lift would
	 * commit it — so the button is there in the frame now leaves.
	 */
	const slidOff = $derived(
		zoom && !zoom.held && zoom.at !== undefined ? !scaledHome(zoom) : panned && axis ? panned > nowPan() + 0.5 : offNow
	);
	/**
	 * Which end of the band now is off, where the «now» button stands: the far
	 * one from the frame now leaves it, the near one once a window ahead of now
	 * starts after it (da_cy1fdh4d). `null` on now, and `ahead` with now still on
	 * screen in a window ahead. A pan in hand is only ever off now into the past.
	 */
	const homeSide = $derived.by(() => {
		void [$minute, view];
		if (!slidOff) return null;
		// As on screen: behind by the glide (`trail`), and scaled about the anchor.
		const shown = middleOf(middle) + lag;
		if (panned || !(shown > middleOf(undefined))) return 'far';
		const [at, from] = [instantMs(), windowAbout(shown)[0]];
		return at - (at - from) / (zoom && !zoom.held ? zoom.scale : 1) > Date.now() ? 'near' : 'ahead';
	});
	/** Whether a button home shows: «now» off now, «reset» at a pill (da-zccjs). */
	const homeward = $derived(homeSide ? homeSide !== 'ahead' : !!pill);
	const homeWord = $derived(
		homeSide === 'near' ? (vertical ? '↑ now' : '← now') : homeSide ? `now ${vertical ? '↓' : '→'}` : 'reset'
	);

	/** The band's slide for `raw` px: the finger's as far as now, and ever less of it past now. */
	function stopAtNow(raw: number): number {
		const limit = nowPan();
		if (!(raw < limit)) return raw;
		const over = limit - raw;
		return limit - over / (1 + over / STRETCH_PX);
	}

	/**
	 * Let the pan go at speed `v`: it coasts on, slowing, and past now brakes
	 * hard and eases back to it. The window is committed once, where it comes
	 * to rest; until then only the band's slide moves.
	 */
	function glide(v: number): void {
		let then = performance.now();
		const settled = () => Math.abs(v) < 0.02 && raw >= nowPan() - 0.5;
		aheadOf(raw >= nowPan() ? raw + v * GLIDE_MS : raw);
		const frame = (t: number) => {
			const dt = Math.min(t - then, 64);
			then = t;
			const limit = nowPan();
			if (raw < limit) {
				v *= Math.exp(-dt / 40);
				raw = limit + (raw - limit) * Math.exp(-dt / 80) + v * dt;
			} else {
				v *= Math.exp(-dt / GLIDE_MS);
				raw += v * dt;
			}
			if (settled()) return land();
			panned = stopAtNow(raw);
			coasting = requestAnimationFrame(frame);
		};
		if (settled()) return land();
		panned = stopAtNow(raw);
		coasting = requestAnimationFrame(frame);
	}

	/**
	 * Ask at the lift for the picture of where a coast of the band to `pan`
	 * px comes to rest, which a speed slowing by e every GLIDE_MS reaches at
	 * that speed times it, and for the days it draws (da-vnfr3): it lands as
	 * the coast runs, drawn about its whole path. One that ends on now asks
	 * for the picture on now; one the picture on screen holds, for nothing.
	 */
	function aheadOf(pan: number): void {
		if (!axis) return;
		if (pan <= nowPan() + 0.5) return askedFor === undefined ? undefined : ask(null);
		const [lo, hi] = windowAt(pan);
		if (holds(lo, hi)) return;
		const half = (surround * minutes + minutes / 2) * 60_000;
		const mid = (lo + hi) / 2;
		reach = [mid - half, mid + half];
		const svg = svgEl();
		if (svg) needLayer(svg);
		ask(new Date(mid).toISOString());
	}

	/** The window slid to start at `at`, as a pan let go there would be. */
	function panTo(at: number): void {
		raw = (instantAlong(ends()[0]) - at) / msPerPx(axis!);
		land();
	}

	/** The coast stopped, where it is — or at now, from past it: the window it left the band at. */
	function land(): void {
		cancelAnimationFrame(coasting);
		coasting = 0;
		raw = Math.max(raw, nowPan());
		panned = raw;
		commitPan();
	}

	/** The instant a stretch is about and the relative axis counts from, in ms: an absolute pill's, where the dashed line is, or now. */
	const instantMs = () => (counted ? +counted.at : Date.now());

	function finish(event: PointerEvent): void {
		if (!press) return;
		const still = Math.hypot(event.clientX - press.x, event.clientY - press.y) <= SLOP_PX;
		if (landedOn?.pill && still && event.timeStamp - axisPressed > DOUBLE_MS)
			($pills.find((p) => p.id === landedOn?.pill)?.locked ? toggleLockPill : removePill)(landedOn.pill);
		// The click a drag off the button leaves is not a press of it.
		if (onHome && !(still && undecided(mode))) swallowTail();
		// Still, a press under a diamond is the time it would have been at once.
		if (underHandle) {
			if (still) {
				axisPressed = event.timeStamp;
				pointAt(labelAt(press.x, press.y, scrubbing) ?? scrubAt(press.x, press.y));
			}
			return drop();
		}
		// A flick coasts on, a finger's or a mouse's (da-w57do); one held still first stops where it is let go.
		if (mode === 'pan') {
			// Read as the bar's and collect's are, over the time before the LIFT (da-4gwp5):
			// a finger at rest sends no moves. The input's own time, not the handler's (da-couf7).
			const v = speedOver(track, raw, event.timeStamp);
			drop();
			return glide(v);
		}
		// A still lift is a TAP (da-xg1vi): the entry under it, or the time
		// where there is none. A still LONG one is the time wherever it
		// lands. One that traveled is a scroll the browser took, and points
		// nowhere. One that stopped a coast was only that.
		if (!onHome && !caught && !pressSpent() && still && undecided(mode)) {
			picking = true;
			const entry = mode === 'press' && inspectMark(markOf(event.target) ?? onMark, event, svgEl());
			picking = false;
			if (!entry) (mode === 'hold' ? holdAt : tap)(press.x, press.y);
		}
		drop();
	}

	/** A right click is the time, as a long tap is (da-xg1vi): «long tap / right click → select a time». */
	function onContextMenu(event: MouseEvent): void {
		if (pressSpent() || !axis) return;
		event.preventDefault();
		const { clientX: x, clientY: y } = event;
		// A zoom let go of is not what `axis` maps: read once its picture lands (`place`), as fingers wait for it (da_unyvw0u1).
		if (zoom?.held) zoom = { ...zoom, clicked: { x, y } };
		else holdAt(x, y);
	}

	// ── the zoom ───────────────────────────────────────────────────────

	// `zoom`, the gesture in hand, is declared above the flow, which reads it.

	/**
	 * The scale that shows the window a raw scale leaves: to the second, as
	 * `--history` reads it, however short or long (da-wd6h5) — so the picture
	 * under the fingers is the picture of the window the release asks for.
	 */
	const shows = (raw: number, to = (m: number) => historyArg(m)) => minutes / stepMinutes(to(minutes / raw));

	/**
	 * The gesture stretches TIME, never a mark (da-6fdaf): a dot, a glyph
	 * or a label is scaled back by the CSS below, and a multi-state block's
	 * stripes here, on the pattern's own transform, as the day strip's are
	 * (da-hmtoq, DayStrip.svelte — WebKit draws a CSS `transform` on a
	 * pattern without it). On each step of the gesture, and on each picture
	 * `place` reads: a ctrl+wheel holds no press, so a picture may land
	 * under it (one under a finger waits for the lift, #lib/hover.ts).
	 * About the instant its block starts (`data-origin`, #lib/nowcrop.ts):
	 * scaled back about the day's 0, the stripes slid across the block as
	 * the scale changed (da-rdiph).
	 */
	function unstretch(): void {
		const back = 1 / stretch;
		// Not the strip's own copies, `compose`'s `…-strip` and `mountStrip`'s `nowstrip-…`: the strip is scaled back whole, below.
		for (const pattern of el?.querySelectorAll<SVGPatternElement>('.nowview-band svg.svg pattern:not([id$="-strip"], [id^="nowstrip-"])') ?? []) {
			const at = Number(pattern.getAttribute('data-origin') ?? 0);
			pattern.dataset.drawn ??= pattern.getAttribute('patternTransform') ?? '';
			pattern.setAttribute(
				'patternTransform',
				`translate(${vertical ? `0 ${at}` : `${at} 0`}) scale(${vertical ? `1 ${back}` : `${back} 1`}) ${pattern.dataset.drawn}`
			);
		}
		if (stretch !== 1) anchorTexts(el?.querySelector('.nowview-band'));
		scaleBack();
		// And the strip at now, with its line and its word, about now (`compose`).
		for (const g of el?.querySelectorAll<SVGGElement>('.nowview-band svg.svg .at-now') ?? []) {
			const at = Number(g.getAttribute('data-anchor'));
			g.setAttribute('transform', vertical ? `translate(0 ${at}) scale(1 ${back}) translate(0 ${-at})` : `translate(${at} 0) scale(${back} 1) translate(${-at} 0)`);
		}
	}

	/**
	 * How far the window a follow past now moved the band still has to go,
	 * in ms of its time (da-8d5rq, vividn, 2026-12-03: «can we make the
	 * animation smoother in the nowview, when you pan into a future time …
	 * Right now it's quite jumpy»): a step of collect's slider moves the
	 * window whole minutes at once, its first past now half a window, and
	 * the band glides after it a frame at a time. In time, so a picture
	 * landing meanwhile takes it where the one before it was.
	 */
	let lag = $state(0);
	const lagPx = $derived(lag && axis ? -lag / msPerPx(axis) : 0);

	/**
	 * The band's slide, in px along time: the pan at rest, the finger's, a
	 * pinch's shift. Written straight on the box the picture is held in
	 * (`.slide`, #lib/hover.ts), and never as a custom property on the band,
	 * which every mark under it inherits: each step of a pan restyled the
	 * whole picture (da-uovtn). Nor on the svg, whose texts a move of its
	 * own lays out again.
	 */
	const slideBy = $derived(rest + panned + (zoom ? shiftOf(zoom) : 0) + lagPx);

	/** The picture whose marks are scaled back, and where each stood along it, unstretched. */
	let scaled: SVGSVGElement | null = null;
	const places = new WeakMap<SVGElement, number>();
	$effect.pre(() => {
		void [stretch, vertical, zoom];
		untrack(unstretch);
	});

	/**
	 * Each mark scaled back about its own anchor, so only its place moves
	 * (da-6fdaf): only those in the window or one either side of it, by where
	 * they stood as the gesture began. The picture is drawn many windows past
	 * its box, and a scale every mark inherits restyled all of it at each step,
	 * four fifths of the step's work (da_hxrff953).
	 */
	function scaleBack(): void {
		const svg = svgEl();
		if (stretch === 1 && !scaled) return;
		const marks = svg?.querySelectorAll<SVGElement>(':is(circle, text, use, polygon, rect.point-bg, line):not(defs *, .at-now *)') ?? [];
		if (!svg || stretch === 1) {
			for (const m of marks) m.style.removeProperty('scale');
			scaled = null;
			return;
		}
		const long = Number(svg.getAttribute(vertical ? 'height' : 'width'));
		const centreOf = (e: Element): [number, number] => {
			const r = e.getBoundingClientRect();
			return vertical ? [r.top + r.height / 2, r.height] : [r.left + r.width / 2, r.width];
		};
		if (scaled !== svg) {
			const [at, drawn] = centreOf(svg);
			for (const m of marks) places.set(m, long / 2 + ((centreOf(m)[0] - at) * long) / drawn);
			scaled = svg;
		}
		const origin = zoom?.origin ?? 0;
		for (const m of marks) {
			// One a gesture's rule laid in since has no place read, and is near. One gone out keeps its last scale, unseen: the step that brings it back writes it.
			const at = slideBy + origin + ((places.get(m) ?? origin) - origin) * stretch;
			if (!places.has(m) || (at > -long && at < 2 * long)) m.style.scale = vertical ? `1 ${1 / stretch}` : `${1 / stretch} 1`;
		}
	}

	/**
	 * Where the anchor is drawn, in px across the picture's own box.
	 *
	 * The anchor is the pill's instant, where its dashed line is (da-zccjs,
	 * da-dv45l), or now — read off the stretch holding it, as the strip cuts
	 * the axis at now — and past the window's edge when the window does not
	 * hold it. On now it is the picture's own now (`drawn.now`, its
	 * `data-now`), as it stands before the flow slides the data to the
	 * clock: the instant, and not the yellow line, which datum draws a gap
	 * past it — anchored on the line, a stretch put each instant a gap
	 * times the scale off where datum's picture of the window then drew it
	 * (da-ygpto). The snapshot draws no axis, and its anchor is the right
	 * edge.
	 */
	function anchorX(svg: SVGSVGElement): number {
		return xOf(svg, offNow || pill || !drawn ? instantMs() : drawn.now);
	}

	/** Where the instant `at` is drawn, in px across the picture's own box: the right edge where no stretch holds it. */
	function xOf(svg: SVGSVGElement, at: number): number {
		const box = svg.getBoundingClientRect();
		const start = axis?.y ? box.y : box.x;
		const own = timeAxis(svg, at);
		return own ? own.lo + (at - own.from) / msPerPx(own) - start : ends()[1] - start;
	}

	/**
	 * Begin a gesture over the picture, if there is one to scale and none let
	 * go of is waiting for its picture: about the anchor, or about `pos`
	 * along the axis on screen, with the band already slid `by` there (a pan
	 * the first finger began).
	 */
	/**
	 * How far the fingers or the wheel have slid the band, held so the window
	 * they leave reaches no further on than now (da-v8gzq): past it, the
	 * gesture scales about now instead. The window's middle is `commit`'s.
	 */
	function shiftOf(z: NonNullable<typeof zoom>): number {
		const shift = z.shift ?? 0;
		// On a picture of another window than `minutes`, only a window on now still reads it: the terms that differ cancel.
		if (z.at === undefined || !axis || (waited && offNow)) return shift;
		const home = nowMs() - (minutes / z.scale) * 30_000;
		return Math.max(shift, (middleOf(middle) - z.at - (home - z.at) * z.scale) / msPerPx(axis));
	}

	/** Whether a pinch or a wheel about the pointer, let go of now, leaves the window on now: `commit`'s say. */
	function scaledHome(z: NonNullable<typeof zoom>): boolean {
		const shift = shiftOf(z);
		return historyArg(minutes / z.scale) === history ? shift <= nowPan() + 0.5 : shift > (z.shift ?? 0);
	}

	function start(pos?: number, by = 0): boolean {
		const svg = svgEl();
		if (!svg || zoom?.held) return false;
		// As the release measures: a pane maximized or resized since the last ask holds a band of another
		// length, and `landingArgv` would ask for another `--surround`, so other labels, than it lands on.
		measure();
		const box = svg.getBoundingClientRect();
		zoom =
			pos === undefined || !axis
				? { origin: anchorX(svg), scale: 1, raw: 1 }
				: { origin: pos - (axis.y ? box.y : box.x), scale: 1, raw: 1, at: instantAlong(pos - by), shift: by };
		return true;
	}

	/**
	 * End the gesture: ask for the window on screen, and hold the picture as
	 * it is until datum's picture of it lands (`place`). vividn: «there
	 * should never be a difference between what is seen while still holding
	 * your finger down and then when you release».
	 */
	function commit(): void {
		if (!zoom || zoom.held) return;
		const { next, centre: to, about } = landing(zoom);
		// The same window: the fingers moved it and no more, a pan.
		if (next === history) {
			const shift = shiftOf(zoom);
			zoom = null;
			if (!about) return;
			panned = shift;
			return commitPan();
		}
		centre = to;
		zoom = { ...zoom, held: next };
		onchange?.(next);
	}

	/**
	 * The window a gesture let go of now asks for: its step, where it is
	 * centred (`centre`), and whether it was scaled about the fingers or the
	 * pointer rather than the anchor.
	 */
	function landing(z: NonNullable<typeof zoom>): { next: string; centre: typeof centre; about: boolean } {
		const next = historyArg(minutes / z.scale);
		const was = middleOf(middle);
		if (z.at === undefined || !axis || !Number.isFinite(was)) return { next, centre: rescaled(next), about: false };
		// The window whose instant `at` stands where the fingers left it: the
		// middle as far from it as before, over the scale, less the slide —
		// `shift` in screen px, turned to ms by the picture's own axis at rest.
		const middleAt = z.at + (was - z.at - shiftOf(z) * msPerPx(axis)) / z.scale;
		return { next, centre: scaledHome(z) ? null : { arg: new Date(middleAt).toISOString(), by: 'pan' }, about: true };
	}

	/**
	 * `centre` once the window is rescaled to `next` about the section's instant
	 * (da-zccjs, vividn: «when the view is panned away, scale about where the
	 * "now" would actually be, not the center of the window»): its middle
	 * moves so the instant keeps its place. A window on now with no pill ends
	 * at now, and keeps ending there; one with a pill leaves now for as long
	 * as the pill lasts, as a dayview's click moves it (`sel`).
	 */
	function rescaled(next: string): typeof centre {
		const [at, was] = [instantMs(), middleOf(middle)];
		if (!(centre || pill) || !Number.isFinite(was)) return centre;
		const by = stepMinutes(next) / minutes;
		return { by: centre?.by ?? 'sel', arg: new Date(at + (was - at) * by).toISOString() };
	}

	// ── two fingers ────────────────────────────────────────────────────

	/** The fingers down on the picture, by pointer id. */
	const fingers = new Map<number, { x: number; y: number }>();
	/** How far apart they were along the axis when the pinch began, and where their middle was. */
	let apart = 0;
	let middleFrom = 0;
	/**
	 * What fingers that landed while a gesture let go of waits for its picture
	 * have done (da-vollq, vividn: «You should be able to keep zooming in/out
	 * as much as you like»): a scale `raw` about `at` along the axis, slid `by`,
	 * which datum's picture carries on from as it lands (`carry`). It can land
	 * only at a lift (#lib/hover.ts), so meanwhile the picture let go of
	 * follows them, from `scale`, `shift` and `anchor`, where it stood and
	 * where on screen its origin was. One finger is a slide: `raw` stays 1.
	 */
	let waited: { at: number; raw: number; by: number; scale: number; shift: number; anchor: number } | null = null;

	/**
	 * Two fingers along the axis: how far apart, never under a fingertip
	 * (`NOW_PX`), so two fingers side by side across it scale by nothing
	 * wild — and their middle. One finger is both.
	 */
	const pair = () => {
		const [a, b = a] = [...fingers.values()].map((f) => along(f.x, f.y));
		return { spread: Math.max(Math.abs(a - b), NOW_PX), mid: (a + b) / 2 };
	};

	// The window listens, not the element: a finger that wanders off the
	// picture mid-pinch is still part of the pinch, and the element would
	// stop hearing it. A one-finger drag or a mouse wants the same, so the
	// listeners are armed by the first pointer down of either kind.
	let listening = false;

	function listen(on: boolean): void {
		if (on === listening) return;
		listening = on;
		for (const [type, handler] of [
			['pointermove', onPointerMove],
			['pointerup', onPointerUp],
			['pointercancel', onPointerCancel]
		] as [string, EventListener][]) {
			if (on) window.addEventListener(type, handler);
			else window.removeEventListener(type, handler);
		}
	}

	/**
	 * The frame the fingers' moves wait on (da_hxrff953): each finger's is an
	 * event of its own, and scaling at each set the band twice a frame, the
	 * first time with one finger moved and the other not. Whatever counts the
	 * fingers anew takes what waits first (`pinched`).
	 */
	let pinching = 0;
	function pinch(): void {
		pinching = 0;
		if (zoom?.held && waited) return waitedMove(zoom, waited);
		if (!zoom || zoom.held || fingers.size !== 2) return;
		const { spread, mid } = pair();
		const raw = spread / apart;
		zoom = { ...zoom, raw, scale: shows(raw), shift: (zoom.shift ?? 0) + mid - middleFrom };
		middleFrom = mid;
	}
	function pinched(): void {
		if (!pinching) return;
		cancelAnimationFrame(pinching);
		pinch();
	}

	function onPointerDown(event: PointerEvent): void {
		pinched();
		// A press lands a follow's fly, and stops a coast, where it is.
		arriving?.();
		if (coasting) {
			land();
			caught = true;
		}
		// The first finger down: any finger still counted lost its end (iOS
		// can send no pointerup or pointercancel, its target redrawn away),
		// and would make every one-finger pan from then on a pinch (da-qf0b1).
		if (event.pointerType !== 'mouse' && event.isPrimary && fingers.size) {
			fingers.clear();
			commit();
		}
		// A gesture let go of is still on screen until its picture comes: a
		// mouse waits for it, and fingers go on from it.
		if (zoom?.held && event.pointerType === 'mouse') return;
		listen(true);
		if (event.pointerType === 'mouse') return begin(event);
		fingers.set(event.pointerId, { x: event.clientX, y: event.clientY });
		if (zoom?.held) return waitOn(zoom);
		if (fingers.size === 1) return begin(event);
		// A second finger is a pinch, and the first finger's gesture was
		// never one: whatever it had become is dropped as the scale starts,
		// so nothing of it is committed on the way out — but a pan it began
		// stays where it slid the band, under the fingers.
		if (fingers.size === 2) {
			({ spread: apart, mid: middleFrom } = pair());
			start(middleFrom, panned);
		}
		drop();
	}

	/** A finger landed or left on a picture let go of: the fingers are measured from here. */
	function waitOn(z: NonNullable<typeof zoom>): void {
		({ spread: apart, mid: middleFrom } = pair());
		if (waited) return;
		const box = svgEl()?.getBoundingClientRect();
		const anchor = (box ? (axis?.y ? box.y : box.x) : 0) + z.origin * z.scale;
		waited = { at: middleFrom, raw: 1, by: 0, scale: z.scale, shift: shiftOf(z), anchor };
	}

	/** The fingers moved on a picture let go of: it follows them, and `waited` keeps what they did. */
	function waitedMove(z: NonNullable<typeof zoom>, w: NonNullable<typeof waited>): void {
		const { spread, mid } = pair();
		const by = mid + (w.at + w.by - middleFrom) * (spread / apart) - w.at;
		const raw = w.raw * (spread / apart);
		[apart, middleFrom] = [spread, mid];
		waited = { ...w, raw, by };
		const scale = shows(raw);
		zoom = { ...z, scale: w.scale * scale, shift: w.shift + w.at + by + (w.anchor - w.at) * scale - w.anchor };
	}

	/** The picture came: what the fingers did in the wait is a gesture on it, let go of unless they are still down. */
	function carry({ at, raw, by }: NonNullable<typeof waited>): void {
		const down = fingers.size >= 2;
		if ((!down && raw === 1 && !by) || !start(at)) return;
		zoom = { ...zoom!, raw, scale: shows(raw), shift: by };
		if (!down) return commit();
		const { spread, mid } = pair();
		[apart, middleFrom] = [spread / raw, mid];
	}

	/** A press on a pill on an axis is the band's press, with where it landed said. */
	function onPillDown(event: PointerEvent, id: string): void {
		pillDown = id;
		onPointerDown(event);
		pillDown = undefined;
	}

	function onPointerMove(event: PointerEvent): void {
		if (fingers.has(event.pointerId)) {
			fingers.set(event.pointerId, { x: event.clientX, y: event.clientY });
			if (zoom) pinching ||= requestAnimationFrame(pinch);
		}
		if (!press) return;
		last = { x: event.clientX, y: event.clientY };
		const [dx, dy] = [event.clientX - press.x, event.clientY - press.y];
		if (underHandle && Math.hypot(dx, dy) > SLOP_PX) {
			const down = underHandle;
			underHandle = null;
			// Along the axis it is the handle's, pinning the time under the press; across, the scrub.
			if (handle && Math.abs(along(dx, dy)) >= Math.abs(along(dy, dx))) {
				const from = along(press.x, press.y);
				drop();
				grab(down, handle, from);
				return onGripMove(event);
			}
		}
		// When the finger moved, not when this ran (#lib/nowpoint.ts).
		long = event.timeStamp - pressedAt >= LONG_MS;
		step(event.clientX, event.clientY, event.timeStamp);
	}

	function onPointerUp(event: PointerEvent): void {
		pinched();
		fingers.delete(event.pointerId);
		if (zoom?.held && waited && fingers.size) waitOn(zoom);
		if (zoom && fingers.size < 2) commit();
		else finish(event);
		if (fingers.size === 0 && !press) listen(false);
	}

	function onPointerCancel(event: PointerEvent): void {
		pinched();
		fingers.delete(event.pointerId);
		if (zoom?.held && waited && fingers.size) waitOn(zoom);
		if (zoom && fingers.size < 2) commit();
		else drop();
		if (fingers.size === 0) listen(false);
	}

	/**
	 * `touch-action: pan-y` keeps the browser off a pinch, but a two-finger
	 * drag is still a scroll it may claim — and claiming it sends
	 * `pointercancel` mid-gesture. A gesture of ours along the band is the
	 * same: once it has committed, the move is ours.
	 */
	function onTouchMove(event: TouchEvent): void {
		if (fingers.size >= 2 || mode !== 'press' || waited || grip) event.preventDefault();
	}

	// ── ctrl+wheel ─────────────────────────────────────────────────────

	/**
	 * A notch of the wheel is half a doubling, so one lands on the next
	 * step of the ladder, as a handle's wheel steps the far label. A trackpad
	 * pinch arrives here too, as a shower of small deltas: they accumulate
	 * into one gesture, which the pause at the end of it commits.
	 */
	const NOTCH = 200;
	let settle: ReturnType<typeof setTimeout> | undefined;
	/** What the wheel turned while a gesture let go of waited for its picture: turned once it lands. */
	let owed = 0;

	/**
	 * Where the pointer last turned the wheel, along the axis: what a window
	 * panned off now scales about. On now it scales about now and stays
	 * there, as a handle's stretch does (da-89vsn, vividn: «if the nowview
	 * is reset to now, then I would just change the scaling of the time axis
	 * and leave it on now. If you're panned somewhere else, then zoom on the
	 * mouse cursor»); with a pill up, about the pill, as a handle's stretch
	 * does too, and the window leaves now with it (da-zccjs).
	 */
	let turnedAt = 0;

	function onWheel(event: WheelEvent): void {
		if (!event.ctrlKey) return;
		event.preventDefault();
		arriving?.();
		turnedAt = along(event.clientX, event.clientY);
		if (zoom?.held) owed += event.deltaY;
		else turn(event.deltaY);
	}

	function turn(deltaY: number): void {
		if (!zoom) start(centre ? turnedAt : undefined);
		const held = zoom;
		if (!held) return;
		const raw = held.raw * Math.pow(2, -deltaY / NOTCH);
		zoom = { ...held, raw, scale: shows(raw, (m) => zoomHistory(history, minutes / m)) };
		clearTimeout(settle);
		settle = setTimeout(commit, 120);
	}

	// ── the handle, the pills and the buttons ─────────────────────────

	/** A handle's target along the axis, and how near the anchor its place may come before it takes the window's middle. */
	const HANDLE_PX = 28;

	/**
	 * Below this width the selection's pills and `← sel` do not fit, and the
	 * widget shows the LINES alone.
	 *
	 * The tiny nowview in `mobile` is ~100px wide (measured on the built
	 * app): the old `now →` was 46px there and the shortest time pill —
	 * `-qq`, two sections of nothing — is 54px, so the two together already
	 * overflowed it, and a pill near the instant it names has no room to be
	 * near anything. 200px fit `now →` beside a `-t 14:30` pill with a third
	 * of the band still legible. vividn agreed, 17:01.
	 *
	 * The «now» button that replaced `now →` is NOT behind this (da-6csum):
	 * it is the only way home, and it stands where datum wrote «now», which
	 * a strip too narrow for the word does not have.
	 */
	const TINY_PX = 200;

	/** Whether this nowview is wide enough for the pills and the buttons. */
	let roomy = $state(true);

	/**
	 * A diamond HANDLE on the relative axis's line (da-tglm6): a fifth of the way
	 * from the anchor back to the window's far end (`PRESET`), whatever the zoom
	 * (da_cnywesj8, vividn, 2026-12-24: «always put the white triangle 1/5 of the
	 * way down the history, even when on a custom zoom»), or of the way back from
	 * the window's end where the anchor is off the window or next to its far end. With no pill the anchor's place is the window's
	 * end, where now is on now, so a pan leaves the diamond put (da-2x9eq), and a
	 * pill keeps it where it stood with none (`bare`, da-5whsm). Its words
	 * (`-15m`, which it does not draw) say the time at the diamond, its
	 * `minutes` how far that is from the anchor, and `x`, `y` where it stands
	 * across and down the widget's box. It belongs to the window and not to
	 * the picture: a pan moves the picture under it, and its time changes
	 * with the next `place`. None when the picture draws no axis — the
	 * snapshot — or the anchor stands at the window's end, nothing to scale
	 * about.
	 */
	type Handle = { text: string; minutes: number; near: boolean; x: number; y: number };
	let handle = $state.raw<Handle | null>(null);
	/** The widget's box on screen, for the numbers, which are drawn `fixed` beside it. */
	let boxAt = $state.raw({ x: 0, y: 0 });

	/**
	 * Hide each clock time still to come, or reaching past the now-line: the
	 * clip there hides only part of it, and the near one peeked in beside
	 * «now» (da-xwe0h). And one the window's far end cuts in two. They slide
	 * with the flow, so this runs at each slide, and the handle is read again
	 * with them.
	 */
	function clearFar(): void {
		// Not before the widget is mounted, as `readHandle`.
		if (!el) return;
		const now = drawn ? drawn.now + slid : Infinity;
		// The section's clock hangs over the history where it is the longer (da_cnywesj8).
		const clock = drawn && el.querySelector('svg.svg .now-clock')?.getBoundingClientRect();
		const [lo, hi] = historyEnds();
		// Off now, one cut by the «now» button.
		const line = Math.min(Number.isFinite(now) ? posOf(now) : homeSide === 'far' ? hi : Infinity, clock ? (axis?.y ? clock.top : clock.left) - 4 : Infinity);
		hideEach('svg.svg .clock-label', (from, to, l) => {
			// Its mark, which datum draws just before it, holds the instant; a
			// millisecond spares `drawn.now`'s rounding.
			const ahead = Date.parse(l.previousElementSibling?.getAttribute('data-at') ?? '') - now > 1;
			return ahead || (from < lo && to > lo) || to > line + 0.5;
		});
		readHandle();
	}

	/** Hide each label of `of` that `gone` says, by where it stands along time: all read, then written, or each write lays the picture out for the next read. */
	function hideEach(of: string, gone: (from: number, to: number, l: Element) => boolean): void {
		const labels = [...(el?.querySelectorAll<SVGElement>(of) ?? [])];
		const hidden = labels.map((l) => {
			const r = l.getBoundingClientRect();
			return (axis?.y ? gone(r.top, r.bottom, l) : gone(r.left, r.right, l)) ? 'hidden' : '';
		});
		labels.forEach((l, i) => l.style.visibility !== hidden[i] && (l.style.visibility = hidden[i]));
	}

	/** A time's distance from its anchor as a handle says it: to the second only under ten minutes. */
	const sayMinutes = (m: number) => {
		const s = Math.round(m * 60);
		return m >= 10 || s < 60 || s % 60 === 0 ? historyArg(m < 10 ? m : Math.round(m)) : `${Math.floor(s / 60)}m${s % 60}s`;
	};

	/** Where the handle stands, from where the window starts: written only when it moved, being read at every slide. */
	let handleAt = 0;
	/** Whether it stands back from the anchor; from the window's end, where not. */
	let handleAnchored = false;
	/**
	 * How far along the window the handle stands with no pill, a share of it:
	 * a pill keeps it there, as now leaving the view does, across a resize
	 * too, the now strip being a fixed share (da-5whsm, vividn: «the white
	 * diamonds in the nowview still shift places if you select a time. They
	 * should stay in the same place»). None from a pick on the ladder until its
	 * picture lands, whose fifth is then the place, pill or not.
	 */
	let bare: number | null = null;
	/** Whether the anchor stands under the handle, which then counts and scales from the window's right edge, as panned past now. */
	let handleNear = false;

	function readHandle(): void {
		// Not before the widget is mounted: the flow's effect runs as it is
		// set up, above where the handle is declared.
		if (!el) return;
		const [svg, home, [lo, hi]] = [svgEl(), el.getBoundingClientRect(), ends()];
		const was = middleOf(middle);
		const far = Number.isFinite(was) ? was - minutes * 30_000 : axis ? instantAlong(lo) : NaN;
		// Back from the window's end, where now is on now, whether or not now
		// is in view (da-2x9eq, vividn: «always keep them where they are when
		// the nowsection is visible»); to a pill's instant, with one.
		const toEnd = !pill && offNow && Number.isFinite(far);
		const endMs = toEnd ? far + minutes * 60_000 : instantMs();
		const start = axis?.y ? home.y : home.x;
		const stays = !!pill && bare !== null;
		// Read at rest: a pan in hand moves the picture under the handle, and not it.
		if (svg && !panned && (bare !== null || current())) {
			const end = (axis?.y ? svg.getBoundingClientRect().y : svg.getBoundingClientRect().x) + (toEnd ? xOf(svg, endMs) : anchorX(svg));
			handleAnchored = end > lo + 2 * HANDLE_PX && end <= hi;
			const from = handleAnchored ? end : end - xOf(svg, endMs) + xOf(svg, far + minutes * 60_000);
			const at = stays ? lo + bare! * (hi - lo) : from - (from - lo - (taken[0] || marginOf(svg))) / PRESET;
			handleAt = at - start;
			handleNear = stays && Math.abs(end - at) < HANDLE_PX;
			if (!stays && hi > lo) bare = (at - lo) / (hi - lo);
		}
		// The time at the diamond, which the handle's words and numbers name.
		const from = handleAnchored ? endMs : far + minutes * 60_000;
		const here = stays ? instantAlong(handleAt + start) : from - (from - far) / PRESET;
		// To the second: the flow's now is a few ms off the clock, and 15.0001m has 15m as a step below it.
		const off = Math.round(((handleNear ? instantAlong(hi) : instantMs()) - here) / 1000) / 60;
		const line = svg && axis && !zoom && Math.abs(off) >= 1 / 60 ? svg.querySelector('path.axis')?.getBoundingClientRect() : undefined;
		const next: Handle | null = line
			? {
					text: `${counted && !handleNear ? 't' : ''}${off < 0 ? '+' : '-'}${sayMinutes(Math.abs(off))}`,
					minutes: Math.abs(off),
					near: handleNear,
					...(axis?.y ? { x: line.right - home.x, y: handleAt } : { x: handleAt, y: line.top - home.y })
				}
			: null;
		const same = next && handle ? next.text === handle.text && Math.abs(next.x - handle.x) <= 0.25 && Math.abs(next.y - handle.y) <= 0.25 : next === handle;
		if (!same) handle = next;
	}
	// A resize's stretch moves the place the handle stands at: read again once
	// it is on screen, or a maximize let go of keeps the handle it read under
	// the stretch (da-gnf3n).
	$effect(() => {
		void fit;
		untrack(clearFar);
	});

	/** The instants at the window's two ends, as the picture on screen draws them. */
	let view = $state.raw<[number, number] | null>(null);

	/**
	 * How far to slide the picture, along its UNMOVED axis, so the window is
	 * where `centre` says when the picture on screen was asked for
	 * elsewhere — after a pan inside it, and at each redraw of it, so an
	 * on-now picture that moves with the clock does not take a panned
	 * window along.
	 */
	function restFor(unmoved: NonNullable<ReturnType<typeof timeAxis>>): number {
		// On now, a picture asked for where a coast is going holds the window at now meanwhile.
		const target = middle === undefined ? Date.now() - minutes * 30_000 : Date.parse(middle);
		if (leading && Number.isFinite(target)) return (drewMiddle() - target) / msPerPx(unmoved);
		if (middle === askedFor || !Number.isFinite(target)) return 0;
		// From the middle of the window the picture was drawn for, at its
		// scale: what a slide moves is time. One at a pill does not flow, and
		// its first stretch ends at its now (da_geof2jrh).
		const drewAbout = askedFor ? Date.parse(askedFor) : (readDrawn(svgEl())?.now ?? unmoved.to) - minutes * 30_000;
		if (Number.isFinite(drewAbout)) return (drewAbout - target) / msPerPx(unmoved);
		const [lo, hi] = ends();
		return (lo + hi) / 2 - (unmoved.lo + (target - unmoved.from) / msPerPx(unmoved));
	}

	/** The word after `flag` in the argv of the picture on screen. */
	const drewWith = (flag: string) => {
		const drew = drewFor();
		return drew.includes(flag) ? drew[drew.indexOf(flag) + 1] : undefined;
	};
	/** The now of the picture on screen: where it flows from, or where its strip cuts its axis. */
	const drewNow = () => readDrawn(svgEl())?.now ?? Date.parse(svgEl()?.querySelector('[data-lo]')?.getAttribute('data-to') ?? '');

	/**
	 * The middle of the window the picture on screen was drawn for, whichever
	 * has been asked for since: a time led past now asks at each step, and
	 * each slides the picture there is (da_1ut3ql37).
	 */
	function drewMiddle(): number {
		const word = drewWith('--center');
		return word === 'now' ? drewNow() : !word || word.startsWith('-') ? drewNow() - minutes * 30_000 : Date.parse(word);
	}

	/**
	 * The picture's axis as it is drawn before any slide or gesture moves it:
	 * the stretch holding the window's middle, where its now strip cuts it in
	 * two (da-6csum) — all of a window the strip is pinned left of — and every
	 * stretch of it. Read together, each taking of the slide off being a layout.
	 */
	function unmovedAxis(svg: SVGSVGElement): [typeof axis, typeof stretches] {
		const starts = new Set([...svg.querySelectorAll('[data-lo]')].map((g) => Date.parse(g.getAttribute('data-from') ?? '')));
		return unmoved(svg, () => [timeAxis(svg, Date.parse(askedFor ?? '')), [...starts].flatMap((at) => timeAxis(svg, at) ?? [])]);
	}

	/** `read` with the picture's own slide taken off it. */
	function unmoved<T>(svg: SVGSVGElement, read: () => T): T {
		const box = svg.closest<HTMLElement>('.slide');
		const [moved, slid] = [svg.style.transform, box?.style.translate];
		svg.style.transform = 'none';
		if (box) box.style.translate = 'none';
		try {
			return read();
		} finally {
			svg.style.transform = moved;
			if (box) box.style.translate = slid!;
		}
	}

	let lagFrame = 0;
	let lagAt = 0;
	/** How fast the band closes on the window: what is left goes by e each LAG_MS, and a slow frame as two of 16 ms, so it leaps no further. */
	const LAG_MS = 60;
	/** The band's slide when the pills were placed, which their drawn marks were slid by: they go the rest of it with the band, a pan's too (da_gemjjxwg). */
	let pillsSlid = $state(0);
	/** Where each pill's own line stood along time when the pills were placed, unclamped: the picture is drawn past the window, and a pill held onto the band for a line beyond it would name a time not shown. */
	let pillsLine = $state.raw<{ time: number | null; dur: number | null }>({ time: null, dur: null });

	/** Leave the band `by` ms more behind the window, to glide after it: a step's move, the lag outstanding going on as it was. At once under `prefers-reduced-motion`. */
	function trail(by: number): void {
		if (!Number.isFinite(by) || !axis || reduced()) return caughtUp();
		lag += by;
		if (lagFrame) return;
		lagAt = performance.now();
		const frame = (t: number) => {
			// A frame's time is when it began, which may be before the step that started the glide: never a negative frame.
			lag *= Math.exp(-Math.max(0, Math.min(t - lagAt, 32)) / LAG_MS);
			lagAt = t;
			// Arrived, under half a pixel off, as `place` counts a slide: what is read off the band where it is drawn (the labels its ends cut, the pills) is read there.
			if (!axis || Math.abs(lag / msPerPx(axis)) < 0.5) return void (caughtUp(), place());
			lagFrame = requestAnimationFrame(frame);
		};
		lagFrame = requestAnimationFrame(frame);
	}

	/** The band on the window: a press, the «now» button or a fly takes it from there. */
	function caughtUp(): void {
		cancelAnimationFrame(lagFrame);
		lagFrame = 0;
		lag = 0;
	}

	function slideTo(): void {
		const by = vertical ? `0 ${slideBy}px` : `${slideBy}px 0`;
		for (const box of el?.querySelectorAll<HTMLElement>('.nowview-band .slide') ?? []) box.style.translate = by;
	}
	$effect(() => {
		void [slideBy, vertical];
		untrack(slideTo);
	});

	/**
	 * Where each of the selection's pills sits, in px across and down the
	 * widget's box: on the axis it belongs to (da-b9glf) — the clock's for an
	 * absolute one, the relative axis's for a relative one — over the mark
	 * the selection was drawn as along time.
	 *
	 * Read off the DRAWN marks (`#lib/hover.ts` puts the arrow at the
	 * selection and the band over the range), so a pill and the line under
	 * it cannot disagree by a pixel — including for a relative selection,
	 * which is placed against the picture's own now-line and not against the
	 * clock.
	 */
	type Spot = { x: number; y: number } | null;
	let spots: { time: Spot; dur: Spot } = $state.raw({ time: null, dur: null });

	/**
	 * Where the picture writes «now» under its now section, in px across
	 * and down the widget's box: off now the button takes its place
	 * (da-6csum), and the words under it are hidden. None when the strip
	 * is too narrow for datum to write them.
	 */
	let nowAt = $state.raw<{ x: number; y: number } | null>(null);
	/** The band's two ends along time across the widget's box, and the «now» button's own size, to hold it inside. */
	let edges = $state.raw<[number, number]>([0, 0]);
	let homeWide = $state(0);
	let homeTall = $state(0);
	/**
	 * The now section's box at the far end of the band and at its near one, in px across and down the widget's, over
	 * the axes' strips too (da_cy1fdh4d): the button's off now (da_cnywesj8). `room` is what it takes of the band
	 * with its gap and the plot's margin. None in a picture with no slot (`labels`).
	 */
	let slot = $state.raw<{ far: number; near: number; long: number; cross: number; wide: number; room: number } | null>(null);
	const slotButton = $derived(!!homeSide && homeward && !!slot);
	/** What the button takes of the band at its near end and its far one: the history keeps the room it has on now. */
	const taken = $derived([homeSide === 'near', homeSide === 'far'].map((on) => (on && slot ? slot.room : 0)));
	/** Where that «now» stands along time while a gesture scales the band, as it is drawn. */
	let scaledAt = $state<number | null>(null);

	// The word goes as the button comes, mid-gesture too (da-y6jzs); and
	// under a scale it is measured where it is drawn, for the button.
	$effect(() => {
		const [hide, z] = [homeward && !slotButton, zoom];
		untrack(() => {
			const word = svgEl()?.querySelector<SVGElement>('.now-label');
			if (word) word.style.visibility = hide ? 'hidden' : '';
			// Only for the button over it: read at every step, it laid the whole picture out (da_hxrff953).
			const [r, home] = z && hide ? [word?.getBoundingClientRect(), el?.getBoundingClientRect()] : [];
			scaledAt = r?.width && home ? (vertical ? r.top + r.height / 2 - home.y : r.left + r.width / 2 - home.x) : null;
		});
	});

	/** The pane's content box, as CliPane measures it to ask for the picture. */
	let paneBox: DOMRectReadOnly | null = null;

	/**
	 * The resize's stretch, from the box and the picture on screen: 1 once the
	 * picture is the box's, which datum writes a float's breadth off it
	 * (`1207.000000000001`), so at rest no mark is scaled (da-syaz8).
	 */
	function fitTo(): void {
		const drawnPx = Number(svgEl()?.getAttribute(vertical ? 'height' : 'width'));
		const boxPx = paneBox && Math.floor(vertical ? paneBox.height : paneBox.width);
		fit = drawnPx > 0 && boxPx && Math.abs(boxPx - drawnPx) >= 0.5 ? boxPx / drawnPx : 1;
	}

	/** How far the plot stands inside the window's ends. */
	const marginOf = (svg: SVGSVGElement) => svg.querySelector<SVGGElement>('.plot')!.transform.baseVal.getItem(0).matrix[vertical ? 'f' : 'e'];

	/** The section's box: its length as datum draws it on now, up to the plot's margin from the band's end, and all of the picture across. */
	function slotOf(svg: SVGSVGElement | null, home: DOMRect): typeof slot {
		const long = Number(svg?.querySelector('.now-slot')?.getAttribute(vertical ? 'height' : 'width'));
		if (!svg || !long) return null;
		const [margin, r] = [marginOf(svg), svg.getBoundingClientRect()];
		return {
			far: edges[1] - margin - long,
			near: edges[0] + margin,
			long,
			cross: vertical ? r.left - home.x : r.top - home.y,
			wide: vertical ? r.width : r.height,
			// Its gap before the history, as datum's `NOW_GAP`.
			room: margin + long + Math.min(6, long / 3)
		};
	}

	function place(): void {
		if (!el) return;
		fitTo();
		tellTime();
		// A new picture takes the slide the one before it had.
		slideTo();
		unstretch();
		const home = el.getBoundingClientRect();
		roomy = home.width >= TINY_PX;
		boxAt = { x: home.x, y: home.y };
		const svg = svgEl();
		// The window a let-go gesture asked for is drawn: the scale goes, in
		// the same frame the picture of it comes. So it does once the window is
		// no longer the one asked for — a reset, or the session forgotten,
		// while it waited — rather than wait for a picture that never comes.
		if (zoom?.held && (!svg || history !== zoom.held || current())) {
			pinched();
			// Of another window than the one clicked in, no time.
			const clicked = history === zoom.held ? zoom.clicked : undefined;
			zoom = null;
			return void tick().then(() => {
				place();
				if (clicked) holdAt(clicked.x, clicked.y);
				const [fingered, turned] = [waited, owed];
				waited = null;
				owed = 0;
				if (fingered) carry(fingered);
				if (zoom?.held) owed = turned;
				else if (turned) turn(turned);
			});
		}
		// Read unmoved, then slid by `rest` alone: a redraw mid-gesture must
		// not cache the gesture's own offset, which `commitPan` adds again.
		const [unmoved, starts] = svg ? unmovedAxis(svg) : [null, []];
		// One that is the window's after all — «now» back onto the picture on now it was slid off — is not.
		const moved = unmoved && (leading || svg !== stale || current()) ? restFor(unmoved) : rest;
		axis = unmoved && { ...unmoved, lo: unmoved.lo + moved, hi: unmoved.hi + moved };
		stretches = starts.map((a) => ({ ...a, lo: a.lo + moved, hi: a.hi + moved }));
		const groups = svg?.querySelectorAll('[data-lo]') ?? [];
		const edge = (el: Element | undefined, name: string) => Date.parse(el?.getAttribute(name) ?? '');
		spanned = [edge(groups[0], 'data-from'), edge(groups[groups.length - 1], 'data-to')];
		if (svg && current()) reach = null;
		if (svg) needLayer(svg);
		// What is read off the picture below is read where it will be drawn.
		if (Math.abs(moved - rest) >= 0.5) {
			rest = moved;
			return void tick().then(place);
		}
		drawn = readDrawn(svg);
		flow();
		// Where the reader panned the last visit's copy to: the window opens there (da-hbq03).
		const left = axis && carried(el)?.at;
		if (left) panTo(left);
		mountStrip(svg);
		holdBack(svg);
		const about = middleOf(middle);
		view = !axis
			? null
			: Number.isFinite(about)
				? windowAbout(about)
				: (ends().map((p) => instantOn(axis!, p) + slid) as [number, number]);
		// The window has left what the picture drew — the clock moved an
		// on-now picture out from under it: a picture of the window, then.
		// Asked once: `ask` makes `askedFor` the window's, and from then on
		// this `place` and every one after it has nothing left to ask for.
		if (view && axis && middle !== askedFor && (view[0] < drawnFrom() - EDGE_MS || view[1] > drawnTo() + EDGE_MS)) ask();
		// Before the early returns below: a snapshot draws no tick labels
		// and leaves by the first of them, and a selection is drawn there
		// too.
		outlineSelected(el);
		const [length, start] = vertical ? ([home.height, home.y] as const) : ([home.width, home.x] as const);
		const centreOf = (selector: string) => {
			const r = el?.querySelector(selector)?.getBoundingClientRect();
			return r ? (vertical ? r.top + r.height / 2 : r.left + r.width / 2) - start : null;
		};
		// The length's pill stands at its far edge, where its dotted line is (da-axrdv).
		const leadOf = (selector: string) => {
			const r = el?.querySelector(selector)?.getBoundingClientRect();
			return r ? (vertical ? r.top : r.left) - start : null;
		};
		// Kept inside the band: a pill centered on a mark at either end of it
		// would otherwise hang half of itself off the widget. The pill's own
		// length is read off the one on screen, so a two-section
		// `-t 2026-09-09T14:30` is held in as firmly as a `-qq`; a pill longer
		// than the band is simply centered.
		const held = (at: number | null, selector: string) => {
			if (at === null) return null;
			const r = el?.querySelector(selector)?.getBoundingClientRect();
			const half = ((vertical ? r?.height : r?.width) ?? 0) / 2;
			// And off the «now» button.
			const [from, to] = historyEnds().map((p, i) => (taken[i] ? p - start : i * length));
			const mid = (from + to) / 2;
			return Math.max(Math.min(from + half, mid), Math.min(Math.max(to - half, mid), at));
		};
		// Across, the middle of its axis's strip: between the picture's edge and the axis's line.
		const [frame, rel, abs] = [svg, svg?.querySelector('path.axis'), svg?.querySelector('path.clock-axis')].map((e) => e?.getBoundingClientRect());
		const relStrip = frame && rel && (vertical ? (frame.left + rel.right) / 2 - home.x : (rel.top + frame.bottom) / 2 - home.y);
		const absStrip = frame && abs && (vertical ? (abs.left + frame.right) / 2 - home.x : (frame.top + abs.bottom) / 2 - home.y);
		const spot = (at: number | null, strip: number | null | undefined): Spot =>
			at === null || strip == null ? null : vertical ? { x: strip, y: at } : { x: at, y: strip };
		// The length is relative, so on the relative axis whatever its time is (da-f4sto).
		pillsSlid = rest + panned + lagPx;
		pillsLine = { time: centreOf('svg.svg .cursor-head'), dur: leadOf('svg.svg .cursor-span') };
		spots = {
			time: spot(held(pillsLine.time, '.nowview-pills .pill.time'), $pointed?.rel !== undefined ? relStrip : absStrip),
			dur: spot(held(pillsLine.dur, '.nowview-pills .pill.dur'), relStrip)
		};
		// The «now» under the strip, or, with none drawn, the axis's row and
		// the side of the window now lies on (da-dv45l).
		const word = svg?.querySelector<SVGElement>('.now-label');
		const row = (word ?? svg?.querySelector<SVGElement>('.tick-label'))?.getBoundingClientRect();
		edges = ends().map((p) => p - (vertical ? home.y : home.x)) as [number, number];
		const beyond = axis && nowMs() < instantAlong((ends()[0] + ends()[1]) / 2) ? -Infinity : Infinity;
		nowAt = row?.width
			? {
					x: vertical ? row.left + row.width / 2 - home.x : word ? row.left + row.width / 2 - home.x : beyond,
					y: vertical && !word ? beyond : row.top + row.height / 2 - home.y
				}
			: null;
		slot = slotOf(svg, home);
		if (word) word.style.visibility = homeward && !slotButton ? 'hidden' : '';
		// A picture landing under a gesture takes its rule too.
		if (zoom && laid?.svg !== svg) rule();
		clearCut();
		clearFar();
	}

	/**
	 * Hide each relative label an end of the history cuts in two, the near one
	 * or the «now» button's: every label stands at its own time, so it cannot move aside. A gesture's rule's
	 * (`graftAxis`) where it has one: as the picture of its window will be.
	 */
	function clearCut(): void {
		if (!el) return;
		const [lo, hi] = historyEnds();
		const far = homeSide === 'far' ? hi : Infinity;
		hideEach(`svg.svg ${svgEl()?.classList.contains('axis-live') ? '.live-axis ' : ''}.tick-label`, (from, to) => (from < lo && to > lo) || (from < far && to > far));
	}

	// ── the rule under a gesture (da-gy4xz) ────────────────────────────
	//
	// vividn, 2026-10-28: «when zooming the nowview, can we correct the time
	// axis labels in realtime? right now after you let go they readjust
	// themselves». A gesture stretches datum's picture, and its gridlines,
	// ticks and labels are still the window's it was drawn for. So the
	// gesture asks datum, one run at a time, for the picture of the window
	// its release would ask for — the overlay opens no database — and lays
	// that picture's rule into the one under the fingers (`graftAxis`): the
	// rule and labels datum draws, which the release then moves none of.

	/** The sized argv the gesture in hand, let go of, would ask for, as words: `null` where it would ask for none. */
	let ruleFor = 'null';
	type Rule = { words: string; svg: string };
	/** Datum's picture of the window last asked for a gesture, by its argv's words. */
	let ruled: Rule | null = null;
	/** Which picture holds which of them. */
	let laid: { svg: Element; show: Rule | null } | null = null;
	let ruling = false;

	/** The sized argv the window a gesture would land on is asked with: as `spec`, once it has. */
	function landingArgv(z: NonNullable<typeof zoom>): string[] | null {
		const { next, centre: to } = landing(z);
		// The size `paneArgv` put on the picture on screen: its last words, from `--width` on.
		const drew = drewFor();
		const size = drew.lastIndexOf('--width');
		if (next === history || !showHistory || size < 0) return null;
		const m = stepMinutes(next);
		const { argv } = nowviewSpec(next, to?.arg ?? (pillArg ? backArg(m / 2) : undefined), vertical, pillArg, labels, surroundOf(m), !!pill && !counted, stepOf(next));
		return [...argv, ...drew.slice(size)];
	}

	$effect(() => {
		const z = zoom;
		untrack(() => {
			if (!z) ruled = null;
			if (!z?.held) ruleFor = z && !flying ? JSON.stringify(landingArgv(z)) : 'null';
			void tick().then(rule);
		});
	});

	/**
	 * Lay the rule of the window the gesture is at into the picture, or take
	 * it out where there is none; and ask datum for it, where it is not the
	 * one held. Let go of, the gesture asks nothing more: datum's picture of
	 * the window is on its way, and the rule laid stays until that window's
	 * own answers, so the release takes no label out and lays no other
	 * step's (da-3gosp).
	 */
	function rule(): void {
		const svg = svgEl();
		const show = !zoom || ruleFor === 'null' ? null : zoom.held && ruled?.words !== ruleFor ? (laid?.show ?? null) : ruled;
		if (svg && (laid?.svg !== svg || laid.show?.words !== show?.words)) {
			const had = svg.classList.contains('axis-live');
			// Where the picture draws an instant's data: slid with the clock, on now.
			graftAxis(svg, show?.svg ?? null, -slid);
			unstretch();
			laid = { svg, show };
			if (had && !zoom) place();
		}
		if (zoom) {
			clearCut();
			clearFar();
		}
		if (!zoom || zoom.held || ruling || ruleFor === 'null' || ruled?.words === ruleFor) return;
		const words = ruleFor;
		ruling = true;
		void run(JSON.parse(words) as string[]).then((answer) => {
			ruling = false;
			if (answer.code === 0 && zoom && !answer.superseded) ruled = { words, svg: answer.stdout };
			rule();
		});
	}

	// ── the handle's numbers and drag (da-57vj4, da-tglm6) ─────────────
	//
	// vividn, on #1418: «the handles can be dragged left and right like
	// currently or when tapped or held (without moving left and right) big
	// numbers appear to its right showing the veritcal powers of two
	// degredations that you can swipe between».
	//
	// A handle pins its time to its PLACE, on the axis, with the anchor
	// (now, or the instant a centred window is about) where it is. A drag
	// along the axis keeps the time and moves the place; a step of the numbers
	// is a preset, its time always a fifth of the way back (`preset`).

	/** How far apart the numbers are, in px: stacked when time runs across, side by side when it runs down. */
	const NOTCH_PX = { x: 34, y: 104 };
	/**
	 * How clear a number is, by how many steps it is from the one picked
	 * (da-x9mzc): the pick and the next either way clear, the rest fading,
	 * so a turn past the third still shows where it is; slowly, so the
	 * fourth is faint but readable (da-n22c5).
	 */
	const FADE = [1, 1, 0.7, 0.5, 0.3];
	/** How many of the numbers show either side of the one picked: as many as fade. */
	const SHOWN = FADE.length - 1;

	let wheelEl: HTMLDivElement | undefined = $state();

	/** A number: what it is called, its words, and how far from the anchor it puts the handle's time, in minutes. */
	type Rung = { step: string; word: string; minutes: number };

	const around = $derived.by((): { up: Rung[]; down: Rung[] } => {
		if (!wheel) return { up: [], down: [] };
		const of = (step: string): Rung => ({ step, word: `${counted ? 't' : ''}-${step}`, minutes: stepMinutes(step) });
		const { up, down } = ladderAround(wheel.minutes);
		return { up: up.map(of), down: down.map(of) };
	});
	/** The rung `k` steps from the one the numbers opened on: up is longer. 0 is it, none where that is the window as it was. */
	const rungAt = (k: number): Rung | undefined =>
		k > 0 ? around.up[k - 1] : k < 0 ? around.down[-k - 1] : wheel && !wheel.current ? { step: historyArg(wheel.minutes), word: wheel.text, minutes: wheel.minutes } : undefined;

	/** A pick on the ladder: no further either way than it has numbers. */
	const clampPick = (pick: number) => Math.max(-around.down.length, Math.min(around.up.length, pick));
	/** How clear a number `d` steps from the pick is, between FADE's steps as the numbers turn. */
	const fadeAt = (d: number) => {
		const i = Math.min(Math.floor(d), SHOWN);
		return i === SHOWN ? FADE[SHOWN] : FADE[i] + (FADE[i + 1] - FADE[i]) * (d - i);
	};
	/** The step nearest a pick part way between two, which a turn settles on and the picture marks picked. */
	const nearest = (pick: number) => clampPick(Math.round(pick));
	/** The numbers as drawn around the pick: how many steps from the handle, the rung, how clear. */
	const notches = $derived.by(() => {
		const pick = wheel?.pick ?? 0;
		const at = Math.round(pick);
		const out: { k: number; rung: Rung; fade: number }[] = [];
		for (let k = at - SHOWN; k <= at + SHOWN; k++) {
			const rung = k ? rungAt(k) : undefined;
			if (rung) out.push({ k, rung, fade: fadeAt(Math.abs(k - pick)) });
		}
		return out;
	});
	/**
	 * Whether the numbers open right of the handle: left of it they would leave
	 * the screen (da-ux1h8). Read again as their words change and as the
	 * widget's box moves (a resize, a turned phone), and once right, right
	 * until they close.
	 */
	let rightward = $state(false);
	const words = $derived(notches.map((n) => n.rung.word).join());
	$effect(() => {
		void [words, boxAt, seat];
		if (!wheelEl || rightward || vertical) return;
		const left = Math.min(...[...wheelEl.querySelectorAll('.notch')].map((n) => n.getBoundingClientRect().left));
		if (left < 0) rightward = true;
	});

	/** `m` minutes in full, `1h12m`: seconds under an hour alone. */
	const exactly = (m: number) => {
		const s = m < 60 ? Math.round(m * 60) : Math.round(m) * 60;
		return [[Math.floor(s / 3600), 'h'], [Math.floor(s / 60) % 60, 'm'], [s % 60, 's']].map(([n, unit]) => (n ? `${n}${unit}` : '')).join('');
	};

	function open(h: Handle): void {
		if (wheel) return;
		glideTo(null);
		rightward = live = false;
		followed = 0;
		asOpened();
		// The ladder's step whose preset the window is, or its own place among them, a fifth of how far back it reaches.
		const reach = (minutes * shareBefore()) / PRESET;
		const step = picked?.history === history ? picked.step : NOWVIEW_STEPS.find((s) => Math.abs(stepMinutes(s) - reach) < 1 / 120);
		wheel = { minutes: step ? stepMinutes(step) : reach, text: `${counted ? 't' : ''}-${step ?? exactly(reach)}`, current: !step, x: h.x, y: h.y, pick: 0 };
	}

	function close(): void {
		if (!grip) wheel = null;
	}

	/** Move the window to `next` about `to`, asking for it where only its middle moved. */
	function moveTo(next: string, to: typeof centre): void {
		centre = to;
		const same = next === given || next === kept;
		if (next !== given) onchange?.(next);
		if (same) ask();
	}

	/** How much of the window is before the instant the axis counts from: all of it, that instant out of it or hard by its far end. */
	function shareBefore(): number {
		const [at, [from, to]] = [instantMs(), windowAbout(middleOf(middle))];
		const share = (at - from) / (to - from);
		return at < to - EDGE_MS && share > 0.1 ? share : 1;
	}

	/** The window as the numbers opened on it, which their own entry gives back as it was (da_z5mvgzxx). */
	let opened = { history: NOWVIEW_HISTORY, centre: null as typeof centre, picked: null as typeof picked, bare: null as number | null };
	const asOpened = () => (opened = { history: given, centre, picked, bare });
	function putBack(): void {
		picked = opened.picked;
		// With no pill the handle's place is read as its picture lands.
		bare = pill ? opened.bare : null;
		moveTo(opened.history, opened.centre);
	}

	/**
	 * A rung's PRESET (da_z5mvgzxx): the window reaching PRESET of it back from
	 * the instant the axis counts from, whatever it was, ruled at the rung, the
	 * handle on its instant. What it shows after that instant keeps its share; an
	 * instant out of the window, or hard by its far end, is the window's end.
	 */
	function preset(rung: Rung | undefined): void {
		if (!rung) return;
		const [at, before] = [instantMs(), shareBefore()];
		const next = historyArg((PRESET * rung.minutes) / before);
		picked = { history: next, step: rung.step };
		bare = null;
		const middleAt = at + (0.5 - before) * stepMinutes(next) * 60_000;
		moveTo(next, before === 1 && !counted ? null : { by: centre?.by ?? 'sel', arg: new Date(middleAt).toISOString() });
	}

	/** The rung the picture shows, as `k`, and whether it follows the numbers: a finger's turn and its coast, never a mouse wheel's. */
	let followed = 0;
	let live = false;
	/** The picture follows the numbers to the one picked: CliPane runs one at a time and the newest next, the last picture staying meanwhile. */
	function followPick(): void {
		if (!wheel || !live || nearest(wheel.pick) === followed) return;
		followed = nearest(wheel.pick);
		if (followed) preset(rungAt(followed));
		else putBack();
	}

	/**
	 * Leaving the numbers closes them, unless the keyboard is on a handle. Heard
	 * on the window as well as the numbers: ones that opened under a still
	 * pointer were never entered, and so are never left.
	 */
	function leave(event: PointerEvent): void {
		if (event.pointerType !== 'mouse' || !wheel || grip) return;
		// Where it went: a move's target, or the element a leave went into.
		const to = event.type === 'pointermove' ? event.target : event.relatedTarget;
		const on = to instanceof Element ? to : null;
		if (on && (wheelEl?.contains(on) || on.closest('.nowview-handles'))) return;
		if (!document.activeElement?.matches('.handle:focus-visible')) close();
	}

	/** Focus leaving a handle or the numbers closes them, unless it went into them or the pointer is on them. */
	function blur(event: FocusEvent): void {
		const to = event.relatedTarget as Node | null;
		if (!(to && wheelEl?.contains(to)) && !wheelEl?.matches(':hover')) close();
	}

	// ── the numbers turn smoothly (da-ux1h8) ──
	//
	// vividn, 2026-11-15: «Make the scrolling smooth rather than notched.
	// Flip direction so that scrolling matches thumb direction, should be
	// able to do momentum scrolling.» The pick runs between the steps as the
	// finger or the wheel moves it, and comes to rest on one.

	/** How fast a wheel's turn eases in, in ms, and how long the wheel is still before the pick settles on a step. */
	const WHEEL_EASE_MS = 50;
	const WHEEL_REST_MS = 120;
	/** The frame the numbers glide on, while they do, the pick it glides to, and the wheel's settle. */
	let turning = $state(0);
	let pickAim = 0;
	let glideTau = GLIDE_MS;
	let wheelRest: ReturnType<typeof setTimeout> | undefined;
	const reduced = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
	/** The fastest a glide goes while it looks still, in px a ms: under a pixel a frame. */
	const STILL_PX_MS = 1 / 16;

	/**
	 * Whether the numbers glide as a person sees: a press then only stops
	 * them (da-k7ddx). A glide's tail runs on for a second and more under a
	 * pixel a frame, and a press there takes its number (da-ihn00, vividn:
	 * «often takes 2-3 clicks to actually select a time. It should be one»).
	 */
	const gliding = () => !!turning && !!wheel && (Math.abs(wheel.pick - pickAim) * notchPx()) / glideTau >= STILL_PX_MS;

	/**
	 * Glide the pick to `to`, its distance falling by e every `tau` ms, so it
	 * leaves at the speed it was let go at when `to` is where that speed coasts
	 * to; at once under reduced motion. `null` stops a glide where it is.
	 */
	function glideTo(to: number | null, tau = GLIDE_MS): void {
		cancelAnimationFrame(turning);
		turning = 0;
		clearTimeout(wheelRest);
		if (to === null || !wheel) return;
		pickAim = to;
		glideTau = tau;
		if (reduced()) {
			wheel = { ...wheel, pick: to };
			return followPick();
		}
		let then = performance.now();
		const frame = (t: number) => {
			if (!wheel) return void (turning = 0);
			const left = (wheel.pick - to) * Math.exp(-Math.max(0, Math.min(t - then, 64)) / tau);
			then = t;
			wheel = { ...wheel, pick: Math.abs(left) < 0.005 ? to : to + left };
			followPick();
			turning = wheel.pick === to ? 0 : requestAnimationFrame(frame);
		};
		turning = requestAnimationFrame(frame);
	}

	/**
	 * A notch of a mouse wheel turns the pick a number, up the longer, as a
	 * swipe does, and the numbers move as a list under that wheel would; a
	 * trackpad's small deltas turn them part way, and the pick settles on the
	 * nearest once the wheel is still. A tap on a number takes it (da-n22c5).
	 */
	function onNumbersWheel(event: WheelEvent): void {
		if (!wheel) return;
		event.preventDefault();
		live = false;
		const to = clampPick((turning ? pickAim : wheel.pick) - event.deltaY / (NOTCH / 2));
		glideTo(to, WHEEL_EASE_MS);
		wheelRest = setTimeout(() => glideTo(nearest(to), WHEEL_EASE_MS), WHEEL_REST_MS);
	}

	/** A number taken: its preset, and the numbers close. */
	function take(rung: Rung | undefined): void {
		preset(rung);
		glideTo(null);
		wheel = null;
	}

	function onWheelKey(event: KeyboardEvent): void {
		if (event.key !== 'ArrowUp' && event.key !== 'ArrowDown') return;
		event.preventDefault();
		const rung = event.key === 'ArrowUp' ? around.up[0] : around.down[0];
		if (!wheel || !rung) return;
		preset(rung);
		// Still open, about it.
		wheel = { ...wheel, minutes: rung.minutes, text: rung.word, current: false, pick: 0 };
		followed = 0;
		asOpened();
	}

	/**
	 * A press on the handle or the numbers, in hand. Undecided until it travels:
	 * the handle's along the axis is the drag, and across it the swipe, and the
	 * axis it travels first decides, once, as the pinch's does; the numbers'
	 * is the swipe either way, the picture following it (`followPick`), which closes
	 * them at the lift only when it opened them. Still, a hold opens the numbers and a tap
	 * turns them over.
	 */
	let grip: {
		id: number;
		x: number;
		y: number;
		/** Where the handle is, and the anchor, along the axis on screen; the handle across it. */
		at: number;
		cross: number;
		anchor: number;
		/** Whether the anchor is the window's right edge, now being past it. */
		edge: boolean;
		/** The handle pressed, none on the numbers. */
		on: Handle | null;
		/** Whether its numbers were open as it was pressed, and where a wheel had turned them. */
		was: boolean;
		turned: number;
		mode: 'press' | 'wheel' | 'scale';
		touch: boolean;
		/** The finger's last moves along the numbers, for the speed its lift coasts them at; whether its press stopped them gliding. */
		track: Sample[];
		caught: boolean;
	} | null = $state(null);
	/** Where the numbers stand: held still under a press, and by the handle, which a step moves, otherwise. */
	const seat = $derived(grip || !handle ? wheel : handle);
	/** Where a dragged handle is drawn, along the axis on screen. */
	let dragged = $state(0);
	let holding: ReturnType<typeof setTimeout> | undefined;

	const across = (dx: number, dy: number) => (vertical ? dx : -dy);
	/** How far apart the numbers are drawn, along the way they turn. */
	const notchPx = () => (vertical ? NOTCH_PX.y : NOTCH_PX.x);

	function grab(event: PointerEvent, h: Handle, from?: number): void {
		const svg = svgEl();
		if (event.button > 0 || !svg || !axis) return;
		event.preventDefault();
		arriving?.();
		const box = svg.getBoundingClientRect();
		const at = from ?? (vertical ? boxAt.y + h.y : boxAt.x + h.x);
		// Panned into the past, a drag scales about the view's right edge, not
		// about a now far past it (da-2x9eq, vividn: «so that when you are
		// panned far in the past they still have a nice zoooming effect»);
		// and so it does about a pill standing under the diamond (da-5whsm).
		const right = ends()[1];
		const edge = h.near || (!counted && (vertical ? box.y : box.x) + anchorX(svg) > right);
		const anchor = edge ? right : (vertical ? box.y : box.x) + anchorX(svg);
		const cross = vertical ? boxAt.x + h.x : boxAt.y + h.y;
		const caught = gliding();
		glideTo(null);
		if (wheel) wheel = { ...wheel, x: h.x, y: h.y };
		grip = { id: event.pointerId, x: event.clientX, y: event.clientY, at, cross, anchor, edge, on: h, was: !!wheel, turned: wheel?.pick ?? 0, mode: 'press', touch: event.pointerType !== 'mouse', track: [], caught };
		dragged = at;
		holding = setTimeout(() => open(h), LONG_MS);
		for (const [type, handler] of GRIP) window.addEventListener(type, handler);
	}

	/** A press on the numbers: a tap takes the number at its lift, and one that travels swipes them. */
	function grabNumbers(event: PointerEvent): void {
		if (event.button > 0 || !wheel) return;
		const caught = gliding();
		glideTo(null);
		if (seat) wheel = { ...wheel, x: seat.x, y: seat.y };
		grip = { id: event.pointerId, x: event.clientX, y: event.clientY, at: 0, cross: 0, anchor: 0, edge: false, on: null, was: true, turned: wheel.pick, mode: 'press', touch: event.pointerType !== 'mouse', track: [], caught };
		for (const [type, handler] of GRIP) window.addEventListener(type, handler);
	}

	function onGripMove(event: PointerEvent): void {
		if (!grip || event.pointerId !== grip.id) return;
		const [dx, dy] = [event.clientX - grip.x, event.clientY - grip.y];
		if (grip.mode === 'press' && Math.hypot(dx, dy) > SLOP_PX) {
			clearTimeout(holding);
			grip.mode = grip.on && Math.abs(vertical ? dy : dx) >= Math.abs(vertical ? dx : dy) ? 'scale' : 'wheel';
			if (grip.mode === 'scale') {
				wheel = null;
				start(grip.edge ? grip.anchor : undefined);
			} else {
				if (grip.on) open(grip.on);
				// Whichever number a finger began on may go as the pick moves.
				if (grip.touch)
					void tick().then(() => {
						if (grip && wheelEl?.isConnected) wheelEl.setPointerCapture(grip.id);
					});
			}
		}
		if (grip.mode === 'scale' && zoom && grip.on) {
			const finger = vertical ? event.clientY : event.clientX;
			// The picture scaled about the anchor so the handle's time is
			// under the finger, to any window (da-wd6h5), with no jump: vividn,
			// on #1445: «make it smooth and continuous». A finger dragged onto
			// or past the anchor (raw <= 0) holds the last.
			const raw = (finger - grip.anchor) / (grip.at - grip.anchor);
			if (raw > 0) {
				zoom = { ...zoom, raw, scale: raw };
				dragged = finger;
			}
		}
		if (grip.mode === 'wheel' && wheel) {
			// The numbers go the way the finger does, as a list under it would.
			wheel = { ...wheel, pick: clampPick(grip.turned - across(dx, dy) / notchPx()) };
			live = true;
			followPick();
			grip.track = tracked(grip.track, -across(event.clientX, event.clientY), event.timeStamp);
		}
	}

	function onGripUp(event: PointerEvent): void {
		if (!grip || event.pointerId !== grip.id) return;
		const was = grip;
		ungrip();
		if (was.mode === 'scale') commit();
		else if (was.mode === 'wheel' && wheel) {
			// Open as it was pressed, they stay open, coasting on at the speed
			// it let go at to the step it slows on, the picture with them, for
			// another swipe or a tap on a number (da-k7ddx, vividn: «you can just
			// scroll through it with a swipe (without selecting anything) so
			// you can explore your options and choose one easily»). A press on
			// the diamond that opened them keeps the step nearest its lift.
			if (!was.was) wheel = null;
			else {
				const v = reduced() ? 0 : speedOver(was.track, -across(event.clientX, event.clientY), event.timeStamp) / notchPx();
				glideTo(nearest(wheel.pick + v * GLIDE_MS));
			}
		} else if (!was.on && wheel) {
			// A tap on a number takes it at its own lift: a browser may send no
			// click for a tap soon after a swipe. One that stopped them gliding
			// only did that, and they settle on the nearest step.
			const on = (event.target as Element | null)?.closest?.<HTMLElement>('.notch');
			if (was.caught || !on) glideTo(nearest(wheel.pick));
			else {
				const k = Number(on.dataset.k ?? 0);
				if (!k && wheel.current && followed) putBack();
				take(rungAt(k));
				// Gone at the lift, it leaves a finger's click to what it lay over: a root tab.
				if (was.touch) swallowTail();
			}
		} else if (was.on && was.mode === 'press') {
			// A tap turns the numbers over; a hold has opened them, and leaves them.
			if (was.was) wheel = null;
			else open(was.on);
		}
	}

	function onGripCancel(event: PointerEvent): void {
		if (!grip || event.pointerId !== grip.id) return;
		const { turned } = grip;
		ungrip();
		zoom = null;
		if (!wheel) return;
		wheel = { ...wheel, pick: nearest(turned) };
		followPick();
	}

	function ungrip(): void {
		clearTimeout(holding);
		grip = null;
		for (const [type, handler] of GRIP) window.removeEventListener(type, handler);
	}

	const GRIP = [
		['pointermove', onGripMove],
		['pointerup', onGripUp],
		['pointercancel', onGripCancel]
	] as [string, EventListener][];

	/** Numbers a finger opened stay until a press lands somewhere else: on a handle, it is the handle's to say. */
	function onOutside(event: PointerEvent): void {
		if (!wheel || grip) return;
		const on = event.target instanceof Element ? event.target : null;
		if (on && (wheelEl?.contains(on) || on.closest('.nowview-handles'))) return;
		wheel = null;
	}

	/** The pills the selection made: the ones drawn on the axis beside their instants. */
	const axisPills = $derived($pills.filter((p) => p.id === 'cursor' || p.id === SPAN_ID));

	// The selected entry's outline, read again as a gesture moves its marks
	// (`outlineSelected`, #lib/hover.ts); `place` and `flow` for the rest.
	$effect(() => {
		void [zoom, rest, panned];
		untrack(() => outlineSelected(el));
	});

	/**
	 * Which way a selection the window does not contain lies.
	 *
	 * Off the cached axis rather than off the drawn marks: a selection
	 * outside the window draws nothing at all, so there would be no mark
	 * to read, and the button has to appear the moment the window leaves it.
	 */
	const away = $derived(
		!view || !$pointed
			? null
			: +$pointed.at < view[0] - EDGE_MS
				? 'left'
				: +$pointed.at > view[1] + EDGE_MS
					? 'right'
					: null
	);

	onMount(() => {
		if (!el) return;
		measure();
		// A redraw, not collect's preview drawn over the picture (OVERLAYS): placing for it laid the whole page out in
		// the flush of a tap on a field and of the way back (da-9f6ob). The now strip's own marks still place: a dot of
		// the history waits for the strip's to leave.
		const ours = (n: Node) => n instanceof Element && n.matches(OVERLAYS);
		const redrawn = new MutationObserver((seen) => {
			if (seen.some((m) => ![...m.addedNodes, ...m.removedNodes].every(ours))) place();
		});
		redrawn.observe(el, { childList: true, subtree: true });
		const resized = new ResizeObserver(place);
		resized.observe(el);
		const boxed = new ResizeObserver(([seen]) => {
			paneBox = seen.contentRect;
			fitTo();
		});
		const body = el.querySelector('.nowview-band .body');
		if (body) boxed.observe(body);
		window.addEventListener('pointerdown', onOutside, true);
		window.addEventListener('pointermove', leave);
		return () => {
			redrawn.disconnect();
			resized.disconnect();
			boxed.disconnect();
			window.removeEventListener('pointerdown', onOutside, true);
			window.removeEventListener('pointermove', leave);
		};
	});

	// ── following the bar's pills (da-2v3mr) ───────────────────────────
	//
	// vividn, 2026-11-06: «when you are entering in time or duration pills,
	// the nowview should automatically pan and zoom (smoothly animated, but
	// quick) so that you can see the time or the full extent of the
	// duration. if the pills are dismissed, then return the previous zoom
	// level and pan position», and «likewise if you add a quickid pill … pan
	// to where that entry was logged. If the entry has a duration also zoom
	// out (if needed) so that you can see the full duration block».
	//
	// A selection made somewhere else, absolute and with no length, centres
	// the window on its instant, as a click on the dayview always has. A time
	// swept back takes the window with it once near its far end (`sweep`), a
	// scrub in this window too. An entry, or a range too long for the window,
	// moves it only where the window does not show it all: to show it, the
	// window's length kept where it fits and on now where the window about it
	// would reach past now. Any other selection made in this window moves
	// nothing. The window
	// from before is kept, and the pills' going returns it — unless a hand
	// moved the window since the follow left it: that is kept, and nothing
	// returns. So: no pill, no `back`; pills up and followed, `back` the
	// window before and `flew` where the follow left it; moved by hand since,
	// `asFlown` false, and their going leaves it. Subscriptions, not effects,
	// since this assigns the window; down here, under everything they read,
	// since a store calls them at once.

	/** The window the pills found, which their going returns to, and the one the follow left. */
	let back: { history: string; centre: typeof centre } | null = null;
	let flew: { history: string; centre: string | null } | null = null;
	/** The span last followed: a selection inside it moves nothing again (a length dropped, the same instant re-pointed). */
	let aimed: [number, number] | null = null;
	/** The instant and length last heard: a time that settles into its instant (da_xrp4pjsc) moves nothing. */
	let heard = '';
	/** The entry last followed, and the read of it in flight. */
	let aimedHid: string | null = null;
	let hidAsked = 0;
	/** The fly's end, while one runs: landed at once by anything that takes the window. */
	let arriving: (() => void) | null = null;
	/** Where that fly goes, but for one returning: a length still being dragged bends it (`lead`). */
	let bound: { history: string; centre: typeof centre } | null = null;
	/** A tap on a mark here selects its entry: that is the reader's own pointing, and moves nothing. */
	let picking = false;
	/** How long a follow's pan and zoom takes. */
	const FLY_MS = 250;

	/** Whether the window is where the follow left it: no hand has moved it since. */
	const asFlown = () => !!flew && flew.history === kept && flew.centre === (centre?.arg ?? null);

	/** Keep the window the pills found. A fly still in the air was moved by no hand: the window before it stays the one to return to. */
	function remember(): void {
		if (!back || (!arriving && !asFlown())) back = { history: kept, centre };
	}

	/** How long a window shows `a` … `b` and a fifth to spare: this one's length where that does. */
	function lengthFor(a: number, b: number): string {
		const need = ((b - a) / 60_000) * 1.25;
		return need > minutes ? (NOWVIEW_STEPS.find((s) => stepMinutes(s) >= need) ?? historyArg(Math.ceil(need))) : kept;
	}

	/**
	 * The window that shows `a` … `b`, or none where this one does: centred
	 * on them, long enough for them and a fifth to spare, on now where that
	 * reaches past now. `exact` centres it on `b` whatever, as a dayview click.
	 */
	function windowFor(a: number, b: number, exact = false): { history: string; centre: typeof centre } | null {
		const [lo, hi] = windowAbout(middleOf(middle));
		if (!exact && a >= lo - EDGE_MS && b <= hi + EDGE_MS) return null;
		const next = lengthFor(a, b);
		const mid = (a + b) / 2;
		if (!exact && mid + stepMinutes(next) * 30_000 >= Date.now()) return { history: next, centre: null };
		return { history: next, centre: { arg: new Date(mid).toISOString(), by: 'sel' } };
	}

	/**
	 * Take the window to `to`, the band scaled and slid there over FLY_MS as a
	 * pinch would be, and held so until datum's picture of it lands; at once
	 * under `prefers-reduced-motion`, or with no picture yet.
	 */
	function go(to: { history: string; centre: typeof centre }, returning = false): void {
		if (!returning) remember();
		leading = 0;
		abandon();
		caughtUp();
		const svg = svgEl();
		const land = () => {
			// The band as the fly left it, if it flew: held, or slid at rest.
			const z = arriving ? zoom : null;
			cancelAnimationFrame(flying);
			flying = 0;
			inFlight = false;
			arriving = null;
			centre = to.centre;
			flew = returning ? null : { history: to.history, centre: to.centre?.arg ?? null };
			if (to.history !== history) {
				if (z) zoom = { ...z, held: to.history };
				return void onchange?.(to.history);
			}
			if (z) {
				rest += z.shift ?? 0;
				zoom = null;
			}
			ask();
			// Placed now, so a press that landed it is read off the band where it landed, under the finger.
			if (z) place();
		};
		if (!svg || !axis || zoom || press || matchMedia('(prefers-reduced-motion: reduce)').matches) return land();
		const was = middleOf(middle);
		const scale = minutes / stepMinutes(to.history);
		const px = msPerPx(axis);
		const shift = () => ((was - (to.centre ? middleOf(to.centre.arg) : nowMs() - stepMinutes(to.history) * 30_000)) * scale) / px;
		const box = svg.getBoundingClientRect();
		const origin = posOf(was) - (axis.y ? box.y : box.x);
		const from = performance.now();
		arriving = land;
		bound = returning ? null : to;
		inFlight = true;
		const frame = (t: number) => {
			// Never a negative frame, as in `trail`: it would scale the band the wrong way first (da_jovfgid4).
			const k = Math.max(0, Math.min(1, (t - from) / FLY_MS));
			const e = 1 - (1 - k) ** 3;
			zoom = { origin, scale: scale ** e, raw: scale ** e, shift: shift() * e };
			if (k < 1) flying = requestAnimationFrame(frame);
			else land();
		};
		flying = requestAnimationFrame(frame);
	}

	/** Drop a fly still in the air, committing nothing of it: what comes next was aimed from the window before it. */
	function abandon(): void {
		if (!arriving) return;
		cancelAnimationFrame(flying);
		flying = 0;
		inFlight = false;
		arriving = null;
		zoom = null;
	}

	/** The pills are gone: the window they found, unless a hand has moved it since; one the selection pointed otherwise goes home. */
	function dismiss(): void {
		if (get(cursor) || get(selected).length) return;
		aimed = null;
		aimedHid = null;
		if (leading > 0 && !asFlown()) {
			abandon();
			back = flew = null;
			return comeHome();
		}
		const slides = leading !== 0;
		leading = 0;
		// A fly still in the air has been moved by no hand: it is dropped, and the window returns.
		const [to, unmoved] = [back, !!arriving || asFlown()];
		abandon();
		back = flew = null;
		if (to && unmoved) return slides && to.history === kept ? trailTo(to.centre) : go(to, true);
		if (to) return void (centre = centre && { ...centre, by: 'pan' });
		centre = centre?.by === 'pan' ? centre : null;
		ask();
	}

	/** Follow the span `a` … `b`, unless it is inside the one last followed. */
	function aim(a: number, b: number, exact = false): void {
		if (aimed && a >= aimed[0] && b <= aimed[1] + 60_000) return;
		aimed = [a, b];
		const to = windowFor(a, b, exact);
		if (to) go(to);
	}

	function follow(c: Cursor | null): void {
		const was = heard;
		heard = c ? `${+c.at} ${farFrom(c)}` : '';
		// A tap on a mark clears the time on its way to the entry: asked once both have settled.
		if (!c) return void queueMicrotask(dismiss);
		// Made in this window, it moves nothing: Enter on a mark there is the mark's drawn start, which may be off the window (da-i7vts).
		// But a scrub here, whose time the window goes back with.
		if (grip || heard === was || (press ? !sweeping : c.from === 'nowview')) return;
		const far = +c.at + farFrom(c);
		const [a, b] = [Math.min(+c.at, far), Math.max(+c.at, far)];
		// Under a press here the window stands while any of it is past now.
		if (b > Date.now()) return press ? undefined : lead(+c.at, a, b);
		if (leading > 0 || (aimed && aimed[1] > Date.now())) comeHome();
		// Only a dayview click centres at once: any other time, collect's among them, moves the window as `sweep` says (da-nwf1h).
		if (c.from === 'daystrip' && !c.span) aim(a, b, true);
		else if ((b - a) * 1.25 > minutes * 60_000) aim(a, b);
		else sweep(+c.at, a, b);
	}

	/** How near the window's far end a time comes before the window goes back with it, a share of the window. */
	const SWEEP_EDGE = 0.1;

	/**
	 * A time going back, `at`, with its length `a` … `b` (da_frlgyamz, vividn,
	 * 2026-12-28: «stay on the "now" part until the selected time is about 90%
	 * of the way to the left, and then after that, just keep the selected time
	 * centered and smoothly pan the nowview as you keep scrubbin backwards»):
	 * the window stands until then, and from there is centered on the time at
	 * each step, the band gliding after it, until that is the window on now. A
	 * length is held in view, the time off the middle where it must be.
	 */
	function sweep(at: number, a: number, b: number): void {
		// A hand moved the window since: it stands where it was left.
		if (leading && !asFlown()) leading = 0;
		const half = minutes * 30_000;
		const [lo, hi] = windowAbout(middleOf(middle));
		if (!leading) {
			// The same instant again, its length dropped or not, a minute on where it is relative.
			if (aimed && a >= aimed[0] && Math.abs(b - aimed[1]) <= 60_000) return;
			if (at >= lo + 2 * half * SWEEP_EDGE && a >= lo - EDGE_MS && b <= hi + EDGE_MS) return void (aimed = [a, b]);
		}
		aimed = [a, b];
		remember();
		abandon();
		const to = Math.max(b - half, Math.min(at, a + half));
		const home = to + half >= Date.now();
		if (press && axis) ruler ??= { axis, slid };
		leading = home ? 0 : -1;
		trailTo(home ? null : { arg: new Date(to).toISOString(), by: 'sel' });
		flew = { history: kept, centre: centre?.arg ?? null };
		// On now as before the pills: nothing to return to.
		if (home && back?.history === kept && !back.centre) back = flew = null;
	}

	/**
	 * A time past now takes the window with it, centred on it as «sel →» puts
	 * it, at every step of collect's slider: the picture on screen slid there
	 * at once, the one drawn past now from the first (`beyond`), and the
	 * window's own asked for. So does a length `a` … `b` running past now
	 * (da_rl9derdn), held in view a tenth of the window from its ends, the
	 * time off the middle where it must be; one too long for the window
	 * lengthens it.
	 */
	function lead(time: number, a: number, b: number): void {
		const next = lengthFor(a, b);
		const reach = stepMinutes(next) * 30_000 * (1 - 2 * SWEEP_EDGE);
		const at = Math.max(b - reach, Math.min(time, a + reach));
		if (next !== kept) {
			const to = { arg: new Date(at).toISOString(), by: 'sel' as const };
			// Started over at each notch, a fly would snap back to where it began.
			if (arriving && bound?.history === next) bound.centre = to;
			else go({ history: next, centre: to });
			return void (aimed = [a, b]);
		}
		// Its going returns the window to now, or to the one an earlier follow found.
		if (!back || (!arriving && !asFlown())) back = { history: kept, centre: null };
		abandon();
		const was = middleOf(middle);
		if (leading < 1) pane?.show(beyond);
		leading = 1;
		aimed = null;
		centre = { arg: new Date(at).toISOString(), by: 'sel' };
		flew = { history: kept, centre: centre.arg };
		trail(was - at);
		ask();
	}

	/** The time and its length are back before now, or gone: the window it led ahead is on now again, unless a hand has moved it since. */
	function comeHome(): void {
		const unmoved = asFlown();
		leading = 0;
		aimed = null;
		abandon();
		if (centre?.by === 'sel') trailTo(null);
		if (unmoved) flew = { history: kept, centre: null };
		if (unmoved && back?.history === kept && !back.centre) back = flew = null;
	}

	/** Center the window on `to`, `null` being now: the picture on screen slid there, the band gliding after it, and the window's own asked for. */
	function trailTo(to: typeof centre): void {
		const was = middleOf(middle);
		centre = to;
		const by = was - middleOf(middle);
		trail(by);
		if (axis) rest += by / msPerPx(axis);
		ask();
	}

	/** Follow the entry selected last, from its time and length as datum reads them. */
	async function followEntry(hids: string[]): Promise<void> {
		const hid = hids.at(-1) ?? null;
		if (hid === aimedHid) return;
		aimedHid = hid;
		const mine = ++hidAsked;
		if (!hid) return void queueMicrotask(dismiss);
		if (picking) return;
		const [at, dur = ''] = (await run(entrySpanArgv(hid))).stdout.split('\n');
		const end = Date.parse(at);
		if (mine !== hidAsked) return;
		// One datum could not read (gone since) is followed again when it is next selected.
		if (!Number.isFinite(end)) return void (aimedHid = null);
		aim(end - isoMs(dur), end);
	}

	onDestroy(cursor.subscribe(follow));
	onDestroy(selected.subscribe((hids) => void followEntry(hids)));

	onDestroy(() => {
		if (strip) void unmount(strip.app);
		clearTimeout(unhide);
		clearTimeout(wait);
		cancelAnimationFrame(flowing);
		cancelAnimationFrame(pinching);
		clearTimeout(settle);
		clearTimeout(held);
		cancelAnimationFrame(coasting);
		cancelAnimationFrame(flying);
		listen(false);
		ungrip();
	});
</script>

<div class="nowview" class:vertical bind:this={el}>
	<!-- The band is pointed into, not a control: its marks take the keyboard. -->
	<!-- svelte-ignore a11y_no_static_element_interactions -->
	<div
		class="nowview-band"
		class:stretched={stretch !== 1}
		style:--zoom={stretch}
		style:--zoom-x="{zoom?.origin ?? 0}px"
		style:--cut={slotButton ? `inset(${(vertical ? [taken[0], 0, taken[1], 0] : [0, taken[1], 0, taken[0]]).join('px ')}px)` : undefined}
		data-pans={pans}
		data-points="own"
		data-slides
		data-keeps-place
		data-mode={mode}
		data-flying={inFlight || undefined}
		onpointerdown={onPointerDown}
		oncontextmenu={onContextMenu}
		{@attach (el) => on(el, 'touchmove', onTouchMove, { passive: false })}
		{@attach (el) => on(el, 'wheel', onWheel, { passive: false })}
	>
		<!-- `refills` rides on the epoch: a bump re-runs the command once
		     half of what was drawn ahead is spent. A write re-runs only the
		     snapshot, the one picture here drawn from data: the overlay has
		     none, and a write asks for the day's data layer (da-0e06p). -->
		<CliPane bind:this={pane} {spec} epoch={(showHistory ? 0 : epoch) + refills} compose={crop} {standby} />
	</div>

	<!-- The wait's mark: a ring that closes over LONG_MS, and a dashed stem
	     through the band once it is up. `pointer-events: none`, so it is a
	     picture of the gesture and never part of it. -->
	{#if waiting && (mode === 'press' || mode === 'hold')}
		<div
			class="hold-mark"
			class:held={mode === 'hold'}
			data-mode={mode}
			aria-hidden="true"
			style:left="{waiting.x}px"
			style:top="{waiting.y}px"
			style:--long="{LONG_MS}ms"
		>
			<span class="stem"></span>
			<span class="ring"></span>
		</div>
	{/if}

	<!-- The selection's pills (da-b9glf), each on its axis over the mark it
	     names. The pill's own words are `inert`, its buttons being the bar's:
	     a press on one is a press on the axis that may be a tap, which dismisses
	     it, or a hold, which locks it (`onPillDown`, da-tglm6). -->
	{#if roomy}
		<div class="nowview-pills" aria-label="selection" data-pans={pans}>
			{#each axisPills as pill (pill.id)}
				{@const at = pill.id === SPAN_ID ? spots.dur : spots.time}
				{@const line = (pill.id === SPAN_ID ? pillsLine.dur : pillsLine.time) ?? NaN}
				{@const by = rest + panned + lagPx - pillsSlid}
				<!-- Its own line out of the window, by a slide or as drawn, takes it away. -->
				{#if at && line + by >= edges[0] + taken[0] - 1 && line + by <= edges[1] - taken[1] + 1}
					<!-- svelte-ignore a11y_no_static_element_interactions -->
					<span class="axis-pill" style:left="{at.x + (vertical ? 0 : by)}px" style:top="{at.y + (vertical ? by : 0)}px" onpointerdown={(e) => onPillDown(e, pill.id)}
						><span inert><Pill {pill} /></span></span
					>
				{/if}
			{/each}
		</div>
	{/if}

	<!-- The handle (da-tglm6), on the relative axis. A tap or a
	     hold opens the numbers beside it; a drag along the axis scales the
	     window about the anchor. -->
	{#if handle && !zoom}
		<div class="nowview-handles" data-pans={pans}>
			<!-- Not keyed: a step moves it, and it keeps the keyboard's focus. -->
			<button
				type="button"
				class="handle"
				data-at={handle.text}
				data-axis="rel"
				aria-label="window handle {handle.text}"
				title="{handle.text}: tap or hold for other times, drag along the axis to scale"
				{@attach (b) => on(b, 'wheel', onNumbersWheel, { passive: false })}
				style:left="{handle.x}px"
				style:top="{handle.y}px"
				onpointerdown={(e) => handle && grab(e, handle)}
				onfocus={(e) => handle && e.currentTarget.matches(':focus-visible') && open(handle)}
				onblur={blur}
				onkeydown={onWheelKey}
			></button>
		</div>
	{/if}

	<!-- The numbers: big, off to the handle's side, longer up (or right when
	     time runs down), the one picked and the next clear and the rest
	     fading. `fixed`, so a pane's edge does not cut them off. -->
	{#if wheel && !zoom}
		<!-- svelte-ignore a11y_no_static_element_interactions -->
		<div
			class="nowview-wheel"
			class:rightward
			data-pans={pans}
			data-turning={turning ? '' : undefined}
			bind:this={wheelEl}
			style:left="{vertical ? Math.max(NOTCH_PX.y / 2, Math.min(innerWidth - NOTCH_PX.y / 2, boxAt.x + (seat ?? wheel).x)) : boxAt.x + (seat ?? wheel).x}px"
			style:top="{boxAt.y + (seat ?? wheel).y}px"
			style:--notch="{vertical ? NOTCH_PX.y : NOTCH_PX.x}px"
			style:--turn="{wheel.pick * (vertical ? NOTCH_PX.y : NOTCH_PX.x)}px"
			style:--beside="{HANDLE_PX / 2}px"
			onpointerdown={grabNumbers}
			{@attach (n) => on(n, 'wheel', onNumbersWheel, { passive: false })}
			onpointerleave={leave}
			onfocusout={blur}
		>
			{#each notches as n (n.k)}
				<button
					type="button"
					class="notch"
					class:picked={n.k === Math.round(wheel.pick)}
					data-step={n.rung.step}
					data-k={n.k}
					tabindex="-1"
					style:--k={n.k}
					style:--fade={n.fade}
					onclick={(e) => e.detail === 0 && take(n.rung)}>{n.rung.word}</button
				>
			{/each}
			<span class="notch held" class:picked={Math.round(wheel.pick) === 0} data-at={wheel.text} style:--k={0} style:--fade={fadeAt(Math.abs(wheel.pick))} aria-hidden="true"
				>{wheel.text}{#if wheel.current}<small>current</small>{/if}</span
			>
		</div>
	{/if}
	{#if grip?.mode === 'scale'}
		<span class="handle dragged" aria-hidden="true" style:left="{vertical ? grip.cross : dragged}px" style:top="{vertical ? dragged : grip.cross}px"></span>
	{/if}

	<!-- Outside the band on purpose: a press on a button is not a press on
	     the picture, and keeping them siblings is what makes that true
	     without a single stopPropagation. They still declare the band's
	     axis, so a drag that starts on one is not a tab swipe either
	     (da-ndzl's test says so of the steps). -->
	{#if slotButton && slot}
		<!-- In the section's place, from the frame a drag, a coast or a pinch takes it off now (da-y6jzs). Over the band, so
		     a drag, a pinch or a wheel on it is the band's (`onHome`). -->
		{@const at = homeSide === 'near' ? slot.near : slot.far}
		<button
			type="button"
			class="nowview-now section"
			data-pans={pans}
			title="back to now, and the time pills away"
			style:left="{vertical ? slot.cross : at}px"
			style:top="{vertical ? at : slot.cross}px"
			style:width="{vertical ? slot.wide : slot.long}px"
			style:height="{vertical ? slot.long : slot.wide}px"
			style:font-size="min(0.7rem, {(vertical ? slot.wide : slot.long) / 2}px)"
			onpointerdown={onPointerDown}
			{@attach (b) => on(b, 'touchmove', onTouchMove, { passive: false })}
			{@attach (b) => on(b, 'wheel', onWheel, { passive: false })}
			onclick={toNow}>{homeWord}</button
		>
	{:else if homeward && nowAt}
		<!-- Over the «now» under the strip, and held inside the window. -->
		{@const at = zoom && scaledAt !== null ? scaledAt : (vertical ? nowAt.y : nowAt.x) + panned}
		{@const half = (vertical ? homeTall : homeWide) / 2}
		{@const held = Math.max(edges[0] + half, Math.min(edges[1] - half, at))}
		<button
			type="button"
			class="nowview-now"
			data-pans={pans}
			title="back to now, and the time pills away"
			style:left="{vertical ? nowAt.x : held}px"
			style:top="{vertical ? held : nowAt.y}px"
			bind:offsetWidth={homeWide}
			bind:offsetHeight={homeTall}
			onclick={toNow}
			>{homeWord}</button
		>
	{/if}
	{#if roomy && away && !zoom}
		<button
			type="button"
			class="nowview-jump {away} selection"
			data-pans={pans}
			style:--near="{taken[0]}px"
			title="the window onto the selection"
			style:--slot="{slot?.long ?? 54}px"
			onclick={toSelection}
			>{vertical ? (away === 'left' ? '↑ sel' : 'sel ↓') : away === 'left' ? '← sel' : 'sel →'}</button
		>
	{/if}

</div>

<style>
	/* The frame's content box, for the pane inside (`display: contents` in a
	   frame) and for the steps, the axis pills and the buttons over it. */
	.nowview {
		position: relative;
		display: flex;
		flex-direction: column;
		flex: 1;
		min-width: 0;
		min-height: 0;
		/* The half-row the frame's own titles hang into the widget (PR #43,
		   measured at 8px on both screens): the clock strip starts under it
		   (da-b9glf), where the margin row's pills sat at its bottom. */
		padding-top: 8px;
		/* A finger still scrolls whatever this pane sits in, and two fingers
		   are the zoom's, not the browser's page zoom. On the WHOLE widget,
		   its top included: sideways is the page's to claim otherwise, and a
		   swipe from there is the pane's tab swipe — which the browser would
		   take first. */
		touch-action: pan-y;
	}

	/* The band is what takes the pointer, and so what declares the axis:
	   a finger still scrolls whatever this pane sits in, and two fingers
	   are the zoom's, not the browser's page zoom. */
	.nowview-band {
		position: relative;
		display: flex;
		flex-direction: column;
		flex: 1;
		min-width: 0;
		min-height: 0;
		/* The picture is drawn past its box either side (`--surround`,
		   da-61nm8): the band is the window onto it. */
		overflow: clip;
	}

	/* And so is the picture's holder: the pane's body scrolls, and a
	   picture slid right would hand it the slide to scroll to. */
	.nowview-band :global(.picture) {
		overflow: clip;
		/* The history's own room beside the «now» button (da_cy1fdh4d). */
		clip-path: var(--cut, none);
	}

	/* The gesture's preview: the band scaled about the anchor or the
	   fingers, which is therefore the one column of it that does not move
	   (but with the fingers), and slid by the pan — and, at rest, by a pan
	   that stayed inside the drawing. Width only — the window is a span of
	   time, and the field rows are not part of it. */
	.nowview-band :global(svg.svg) {
		transform: scaleX(var(--zoom));
		transform-origin: var(--zoom-x) center;
	}
	/* At the size it was drawn, a resize's preview included (`fit`,
	   da-0zd8t): the band stretches it along time, as a gesture does. */
	.nowview .nowview-band :global(.picture svg.svg) {
		width: auto;
		max-width: none;
	}
	/* Slid by its box's `translate` (`slideTo`), on a layer of its own, so a
	   pan moves it and paints nothing, as the day strip's pictures
	   (da-uovtn); from `none` the first step repainted it. */
	.nowview-band :global(.slide) {
		will-change: transform;
		translate: 0 0;
	}

	/* TIME RUNS DOWN (da-78evn): the same widget turned on its side. The
	   band takes the vertical drag, the page keeps the sideways one, and
	   the preview, the wait's stem and the buttons follow the axis. */
	.nowview.vertical {
		touch-action: pan-x;
	}
	.vertical .nowview-band :global(svg.svg) {
		transform: scaleY(var(--zoom));
		transform-origin: center var(--zoom-x);
	}

	/* And a mark keeps its size (da-6fdaf), as on the day strip (da-dqbso):
	   a block is as long as its minutes, and every other mark is scaled
	   back about its own anchor, so only its place moves. Only while a
	   gesture stretches the band: at rest the crop lays each mark out at
	   its size (#lib/nowcrop.ts), and a mark with a transform of its own
	   costs Chrome's compositing update every frame anything on the page
	   changes (da-syaz8). The scale is `scaleBack`'s to write, and `--zoom`
	   ends at the svg, or each step restyles the whole picture. What stands at now is scaled back as one, about
	   now (`unstretch`): the strip, the dash under it, the line and the
	   word keep their size and their place beside now. A text's anchor is
	   its own x and y (`anchorTexts`). */
	.nowview-band :global(svg.svg :is(circle, use, polygon, rect.point-bg, line):not(defs *)) {
		transform-box: fill-box;
		transform-origin: center;
	}
	.nowview-band :global(svg.svg > *) {
		--zoom: 1;
	}
	/* The CLI's own line at the pill: the page draws the selection's (#lib/hover.ts), and a relative pill's stands
	   on its gridline, up to a minute from the CLI's, which showed as a second one (da_hf4buxul). Hidden, not taken
	   out: a test reads where it stands. */
	.nowview-band :global(svg.svg .instant-line) {
		visibility: hidden;
	}
	/* Under a gesture, the rule of the window it is at stands in for the
	   picture's own (`graftAxis`, da-gy4xz). */
	.nowview-band :global(svg.svg.axis-live .plot > :is(.gridline, .tick, .tick-label)) {
		display: none;
	}

	.vertical .hold-mark.held .stem {
		left: -50vw;
		top: -0.75px;
		width: 100vw;
		height: 1.5px;
		background: repeating-linear-gradient(to right, #ffffff 0 3px, transparent 3px 6px);
	}
	.vertical .nowview-jump {
		top: auto;
		left: 50%;
		transform: translateX(-50%);
	}
	.vertical .nowview-jump.left {
		left: 50%;
		top: calc(var(--near) + 4px);
	}
	.vertical .nowview-jump.selection.right {
		right: auto;
		bottom: calc(var(--slot) + 8px);
	}

	/* The selection's pills on their axis (da-b9glf): over the band, centered
	   on the instant along time and on the axis's strip across it. The pill
	   reads at the command line's size where the bar draws it; here it is a
	   label on an axis and takes a smaller one. */
	.nowview-pills {
		position: absolute;
		inset: 0;
		pointer-events: none;
		--input-font: 0.7rem;
		z-index: 3;
	}
	.axis-pill {
		position: absolute;
		transform: translate(-50%, -50%);
		max-width: 100%;
		pointer-events: auto;
		touch-action: none;
		cursor: pointer;
	}

	.nowview-handles {
		position: absolute;
		inset: 0;
		pointer-events: none;
	}
	.nowview-handles .handle {
		pointer-events: auto;
	}

	/* THE HANDLE (da-tglm6): a white diamond on the axis's line, 20 × 10,
	   twice as long along it as across (`::before`), white as datum draws the
	   axis, in a target (the button, HANDLE_PX along) little bigger than it on
	   the axis's side, so a press on the axis just off the diamond still makes
	   a pill, and reaching 20px from the line into the band (`::after`), where
	   a press grabs it (da-6i27j, vividn: «the hit box should extend into the
	   data section a bit more--this way it is easy to add a time pill on the
	   axis side right by it»). vividn, on #1445: «small white diamonds, 2:1
	   ratio … it shouldn't stick out too far». A drag on it is the handle's,
	   never the page's (da-byzc0). */
	.handle {
		position: absolute;
		box-sizing: border-box;
		width: 28px;
		height: 12px;
		transform: translate(-50%, -50%);
		padding: 0;
		border: none;
		background: none;
		cursor: grab;
		touch-action: none;
		z-index: 2;
	}
	.vertical .handle {
		width: 12px;
		height: 28px;
	}
	.handle::before {
		content: '';
		position: absolute;
		inset: 1px 4px;
		background: white;
		clip-path: polygon(50% 0, 100% 50%, 50% 100%, 0 50%);
	}
	.vertical .handle::before {
		inset: 4px 1px;
	}
	/* Toward the band: over the axis or, time running down, right of it. */
	.handle[data-axis]::after {
		content: '';
		position: absolute;
		inset: auto 0 100%;
		height: 14px;
	}
	.vertical .handle[data-axis]::after {
		inset: 0 auto 0 100%;
		width: 14px;
		height: auto;
	}
	.handle:focus-visible {
		outline: 1px solid var(--ink);
	}

	/* The numbers, off to the handle's left and big enough to read past a
	   thumb (vividn: «same ladder, but bigger font and off to the side»; «Open
	   menu on left side of diamond», da-ux1h8), to its right where the
	   screen has no room left of it:
	   stacked up and down it when time runs across, side by side under it
	   when time runs down, and turned by `--turn` as a swipe picks. Each is as
	   tall as they are apart, so the pointer crosses no gap between them. */
	.nowview-wheel {
		position: fixed;
		width: 0;
		height: 0;
		z-index: 12;
		touch-action: none;
	}
	.notch {
		position: absolute;
		right: var(--beside);
		top: 0;
		box-sizing: border-box;
		min-width: 4.5rem;
		height: var(--notch);
		padding: 0 8px;
		transform: translateY(calc(-50% - var(--k) * var(--notch) + var(--turn)));
		display: flex;
		align-items: center;
		justify-content: center;
		border: 1px solid var(--rule);
		background: var(--ground);
		color: var(--ink);
		font: inherit;
		font-size: 22px;
		font-variant-numeric: tabular-nums;
		line-height: 1;
		white-space: nowrap;
		opacity: var(--fade);
		cursor: pointer;
	}
	.rightward .notch {
		right: auto;
		left: var(--beside);
	}
	.vertical .notch {
		right: auto;
		left: 0;
		top: var(--beside);
		min-width: 0;
		width: var(--notch);
		height: 34px;
		padding: 0;
		font-size: 18px;
		transform: translateX(calc(-50% + var(--k) * var(--notch) - var(--turn)));
	}
	.notch.held {
		cursor: default;
		flex-direction: column;
	}
	.notch small {
		font-size: 10px;
		opacity: 0.8;
	}
	.notch:hover,
	.notch.picked {
		opacity: 1;
		border-color: var(--ink);
	}

	/* A handle dragged along the axis: under the finger while the picture
	   scales about the anchor beneath it. */
	.handle.dragged {
		position: fixed;
		pointer-events: none;
		z-index: 12;
	}

	/* The way home (da-6csum): filled, the CLI's now yellow,
	   `NOW_LINE_COLOR`, with black words. */
	.nowview-now {
		position: absolute;
		transform: translate(-50%, -50%);
		padding: 1px 6px;
		border: none;
		border-radius: 4px;
		background: #ffcc00;
		color: #000000;
		font: inherit;
		font-size: 0.7rem;
		font-weight: 600;
		line-height: 1.2;
		white-space: nowrap;
		cursor: pointer;
		z-index: 2;
	}

	/* The section's own box, its words on two lines where it is narrow. */
	.nowview-now.section {
		transform: none;
		padding: 0;
		white-space: normal;
	}

	/* Against the band's edge, on its middle: small, in the page's own ink
	   over its own ground, so it reads as a control and not as a mark of
	   the picture. */
	.nowview-jump {
		position: absolute;
		top: 50%;
		transform: translateY(-50%);
		padding: 2px 6px;
		border: 1px solid var(--rule);
		border-radius: 6px;
		background: var(--ground);
		color: var(--ink);
		font: inherit;
		font-size: 0.7rem;
		line-height: 1.2;
		white-space: nowrap;
		cursor: pointer;
		z-index: 2;
	}

	.nowview-jump.right {
		right: 4px;
	}

	.nowview-jump.left {
		left: calc(var(--near) + 4px);
	}

	/* The selection's button is white-edged, as the selection is; on the
	   right it stands clear of the now section, which owns that edge. */
	.nowview-jump.selection {
		border-color: #ffffff;
	}

	.nowview-jump.selection.right {
		right: calc(var(--slot) + 8px);
	}

	/* THE WAIT'S MARK (da-pzzoz): what the bar dropping at the long press used
	   to say, now that it commits to nothing.

	   A ring that closes over exactly `--long` — it is drawn the instant
	   the finger lands and finishes as the press becomes a HOLD, so the
	   wait is something the thumb can WATCH rather than something it finds
	   out about at the end. Held, the ring fills and a dashed stem runs
	   through the band at the press: the selection's own dashes
	   (#lib/hover.ts), because what a drag from here makes is a range, and
	   the mark should look like the thing it is about to become. */
	.hold-mark {
		position: absolute;
		width: 0;
		height: 0;
		pointer-events: none;
		z-index: 3;
	}

	.hold-mark .ring {
		position: absolute;
		left: -11px;
		top: -11px;
		width: 22px;
		height: 22px;
		box-sizing: border-box;
		border: 1.5px solid #ffffff;
		border-radius: 50%;
		opacity: 0;
		animation: hold-wait var(--long) ease-out forwards;
	}

	@keyframes hold-wait {
		from {
			transform: scale(1.9);
			opacity: 0;
		}
		to {
			transform: scale(1);
			opacity: 0.8;
		}
	}

	.hold-mark.held .ring {
		animation: none;
		opacity: 1;
		background: rgba(255, 255, 255, 0.25);
	}

	/* Only once the wait is up: before that the ring alone is the whole of
	   it, so a plain tap — which lifts long before 400ms — leaves no line
	   across the band behind it. */
	.hold-mark .stem {
		display: none;
	}

	.hold-mark.held .stem {
		display: block;
		position: absolute;
		left: -0.75px;
		top: -50vh;
		width: 1.5px;
		height: 100vh;
		background: repeating-linear-gradient(
			to bottom,
			#ffffff 0 3px,
			transparent 3px 6px
		);
		opacity: 0.8;
	}

	/* A person's own reading of "the wait is up" is the ring; a person who
	   has asked for less motion gets it without the sweep. */
	@media (prefers-reduced-motion: reduce) {
		.hold-mark .ring {
			animation: none;
			opacity: 0.8;
		}
	}
</style>
