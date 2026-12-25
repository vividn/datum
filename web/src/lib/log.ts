// How far the bar is OPEN (da-ckw3), as one number of pixels.
//
// vividn, 2026-09-18, on the first build: "when output section is closed,
// swiping or dragging up a bit should snap to the single output bar open,
// similarly swiping or dragging down when output section is open should
// close it again, similar to hitting ^ toggle. You should be able to open
// the REPL section as far as you want, not to full screen, for example just
// to see a few rows without it filling the whole screen. Swiping up and down
// should change the height of this open REPL until it fills the whole screen
// and then it start scrolling. […] Make sure there is smooth acceleration.
// It is jarring if it suddenly changes speed at various, though it should be
// snappy at the one output section open, like a nice notch."
//
// So the bar is not two states with a scroll between them any more. It is
// ONE CONTINUOUS NUMBER — `reveal`, in px — and everything is a slice of it:
//
//   reveal          0 ─────────── OUT ──────────────────────── CEILING
//   the output      opening 0→OUT  gone past it (`lifted`)
//   the log                        the whole bar, OUT → CEILING
//   the dashboard   the rest of the page, shrinking as those two grow
//
// `OUT` is the output section's own height, so the point where the output
// has just finished opening is a place on the line — the NOTCH. Where a
// release comes to rest on the line is #lib/detent.ts.
//
// THE BAR OPENS UPWARD (da-mwp4m). vividn, 2026-10-27: «keep the input bar
// on the bottom, and put the output/return bar above it again». So the input
// row stays at the foot of the page and what the number opens is ABOVE it:
// the output section first, then the log over that, growing up into the
// dashboard until the dashboard is gone at the ceiling. The line stops
// there. The log scrolls on its own, like a terminal's history, newest at
// the bottom next to the input.
//
// AND THE BAR RESTS IN THREE STATES (da-0b2vy, #lib/detent.ts): CLOSED at 0,
// the SINGLE ROW at the notch, and FULLSCREEN at the ceiling. vividn,
// 2026-10-27: «Entries animate and flow to be vertically chronological, like
// it looks like in a cli … each command get's it's own line».
//
// THE STRIP GIVES WAY AS SOON AS THE BAR IS PAST THE NOTCH (`lifted`,
// da-6lqa6), not once it reaches the ceiling: the output section is 0 and
// the log takes its room, so the newest command is the log's last line, the
// whole width next to the input, and the commands that were side by side in
// the strip FLOW to their lines above it (`flow`), where the log's top edge
// hides them until the pull reveals them. vividn, 2026-10-29: «even if you
// only pull up a little bit, the most recent entry should expand to fill the
// bottom and the preceding entries should go up and hide behind the app to
// be revealed as you pull up more». It used to wait for the ceiling, so the
// commands moved only after the glide had arrived.
//
// THE PAGE STILL NEVER SCROLLS. `routes/+layout.svelte` sizes three boxes
// from this one number; nothing here moves a scrollport, so a gesture that
// does not start on the bar still cannot move the page. That was the bead's
// rule and it is unchanged.

import { tick } from 'svelte';
import { derived, get, writable } from 'svelte/store';
import { rest } from './detent.js';
import { tuningNow } from './tuning.js';

/** How long a settle takes when nothing threw it — see `glide`. */
const SETTLE_MS = 220;

/**
 * A glide that was thrown is never quicker than this, nor slower than that.
 *
 * The slow end is a SWIPE'S, not a free glide's (da-6lqa6). vividn,
 * 2026-10-29: «With a swipe this should happen all in 200-250 ms or so».
 * Every glide ends at a state now (#lib/detent.ts), and the one that
 * leaves at the finger's speed — `3 * distance / speed` — took up to
 * `3 * TAU`, 960ms, from the row to the full screen after an ordinary
 * swipe. Capped at 200, so with the frame it waits for it is in by 250,
 * a slow release leaves a little faster than the finger went, which is
 * the snap he asked for; `TAU` still says where it goes.
 */
const GLIDE_MIN_MS = 140;
const GLIDE_MAX_MS = 200;

const reduced = (): boolean =>
	typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;

/**
 * The two MEASURED numbers: the output section's height and how far the bar
 * opens before the log's own pane takes over.
 *
 * Stores and not plain `let`s, because the three heights below are derived
 * from them as well as from `reveal` — and a Svelte `derived` recomputes
 * only when one of its own inputs changes. Read off a closed-over `let`,
 * `out` could change (a rotation, a `--output-height` a stylesheet moved)
 * and `shown` would go on publishing the height it had until the next time
 * a finger moved the bar (canary on PR #46). A number equal to the one
 * before it does not notify, so re-measuring could not have poked them
 * either.
 */
const outH = writable(0);
const ceilingH = writable(0);
/** How far under the input's top the open output stands: a phone's covers the input and the strip under it (`--output-reach`, da_dkv7xpp7). */
const reachH = writable(0);

/** The same two as plain numbers, for the imperative side of this file. */
const out = (): number => get(outH);

/** How far open the bar is, in px: 0 shut, `OUT` the output alone, more is log. */
export const reveal = writable(0);

/**
 * Whether this page draws no output section at all: a root tab that is the
 * CLI widget alone (`/cli`, `/repl`). vividn, 2026-10-27: «the output bar is
 * then completely gone on this full screen widget, since it basically
 * becomes the output section». Every height below is 0 while it is.
 */
export const outputless = writable(false);

/** How far the bar itself is open, as far as the ceiling and no further. */
const opened = derived([reveal, ceilingH, outputless], ([r, c, none]) => (none ? 0 : Math.min(r, c)));

/** FULLSCREEN: the bar at the ceiling, the history to the top of the page. */
export const full = derived([opened, outH, ceilingH], ([r, o, c]) => c > o && r >= c - 0.5);

/** Past the notch: the strip has given way and the log is the whole bar. */
export const lifted = derived([opened, outH], ([r, o]) => o > 0 && r > o + 0.5);

/** The output section's height right now — it opens as the first `OUT` px, and is gone past them. */
export const shown = derived([opened, outH, lifted], ([r, o, l]) => (l ? 0 : Math.min(r, o)));

/**
 * How far under the input's top the output or the log stands right now: the
 * output's whole reach up to the notch, and none at the ceiling, so a pull
 * past the notch uncovers the input as it goes.
 */
export const foot = derived([opened, outH, ceilingH, reachH], ([r, o, c, h]) => (r > o && c > o ? (h * (c - r)) / (c - o) : h));

/**
 * The log's height right now: nothing up to the notch, and past it from its
 * foot to the bar's top. `r` is measured from the open output's foot, `h`
 * under the input's top, so the bar's top is `r - h` over the input's top, and
 * the log's own foot is `f` under it. Just past the notch `f` is `h`, and the
 * height is `r`; at the ceiling `f` is 0 and it is `r - h`, the input
 * uncovered. A wide screen's `h` is 0, so there it is `r` throughout.
 */
export const logHeight = derived([opened, lifted, foot, reachH], ([r, l, f, h]) => (l ? r - h + f : 0));

/** The output section is open, all of it. */
export const output = derived([opened, outH], ([r, o]) => r >= o - 0.5 && o > 0);

/** The log is showing at all: the bar's button reads Close CLI and Escape closes. */
export const inLog = derived(logHeight, (h) => h > 0.5);

/**
 * Whether the log has been asked for yet.
 *
 * The scrollback over the bar costs a render per command, and until the
 * bar has opened PAST THE NOTCH nobody has ever seen it. So the CLI up
 * there mounts the first time it does (`put`) — a drag, a wheel or a
 * key — and stays.
 */
export const armed = writable(false);

const arm = (): void => {
	// A page with no output section has no log to mount: the widget is the
	// output there, and a gesture on its bar must not pay for a second
	// scrollback nobody can open (canary-qwen on #1256).
	if (!get(outputless)) armed.set(true);
};

/** The notch, in px: where the output has just finished opening. */
export const notch = (): number => out();

/** As far as the bar opens: the dashboard gone, the log up to the top. */
const maxReveal = (): number => get(ceilingH);

/** Where the bar is now, in px. */
export const at = (): number => get(reveal);

/**
 * `+layout.svelte` hands over the page's box.
 *
 * What is measured here is the output section's height and the page's, both
 * of which are CSS's to decide (`--output-height` on the shell) and neither
 * of which this file should hard-code. Re-measured whenever the box changes,
 * because a rotation changes what "as far as it opens" means.
 */
export function attach(el: HTMLElement): () => void {
	const probe = document.createElement('div');
	probe.style.cssText = 'position:absolute;visibility:hidden;height:var(--output-height);width:var(--output-reach)';
	let opening = __DATUM_TEST_LEVERS__ && testOpen();
	const remeasure = (): void => {
		el.append(probe);
		const { height, width: reach } = probe.getBoundingClientRect();
		probe.remove();
		// The notch MOVES with the page (`--output-height` is a share of it,
		// da-mwp4m), and so does the ceiling: the bar keeps its STATE, rather
		// than being left part-way at the old numbers.
		const state = get(full) ? 'full' : get(output) ? 'row' : null;
		outH.set(height);
		const bar = el.querySelector('.prompt-bar');
		const rule = bar ? parseFloat(getComputedStyle(bar).borderTopWidth) || 0 : 0;
		// The input row's own box, read from the DOM. It used to be the bar's
		// height less what is open, which is the same number by arithmetic and
		// one more thing that has to be true at the moment it is read (canary
		// on PR #46). The box knows its own height.
		const input = bar?.querySelector('.section.input')?.getBoundingClientRect().height ?? 0;
		// The page's box holds a phone's strip under the input too, as its padding (routes/+layout.svelte).
		const under = parseFloat(getComputedStyle(el).paddingBottom) || 0;
		reachH.set(reach);
		ceilingH.set(Math.max(height, el.clientHeight - under - input - rule + reach));
		if (state) reveal.set(state === 'full' ? maxReveal() : height);
		// Open, under a test's lever, for the suites about what the output shows (da-zl2xa).
		else if (opening && height > 0) reveal.set(height);
		if (height > 0) opening = false;
	};
	remeasure();
	// Closed at every load (da_u6ng35af): vividn, 2026-12-14, «Let's make closed by default».
	const observer = new ResizeObserver(remeasure);
	observer.observe(el);
	// Every observer this makes is disconnected by the teardown of the same
	// call. There is no module-level handle to the element on purpose —
	// nothing here reads one, and a second `attach` before the first's
	// teardown would then be the only way to leak an observer (canary on
	// PR #46, twice; the variable it named was written and never read).
	return () => observer.disconnect();
}

const testOpen = (): boolean => {
	try {
		return localStorage.getItem('datum.test.barOpen') === '1';
	} catch {
		return false;
	}
};

/**
 * Set the bar, and when that moves it past the notch or back under it, let
 * the commands FLOW to where they are drawn now.
 *
 * Measured here because here is the one moment both places are known: the
 * store has changed and the page has not yet (Svelte draws on a microtask),
 * so what is on screen is still where each command WAS. After the draw, each
 * one drawn again — in the log or in the strip, by its `data-ran` — plays
 * the move back from there (FLIP). Under `prefers-reduced-motion` the bar
 * changes state with no flow.
 */
function put(px: number): void {
	if (px > out() + 0.5) arm();
	const was = get(lifted);
	reveal.set(px);
	if (get(lifted) === was || reduced()) return;
	// A close that flowed as it began (`lower`) arrives with every command
	// already where the strip draws it: the flow below finds nothing to move.
	if (was) land();
	// A finger held at the notch can cross it back and forth by a pixel: one
	// flow while the last still plays, and the crossings in between jump.
	const now = performance.now();
	if (now - flowed < FLOW_MS) return;
	flowed = now;
	flow(was);
}

/** How long the commands take to flow to their new places, in ms: inside a swipe's 250. */
const FLOW_MS = 200;
/** When the last flow began. */
let flowed = -Infinity;

/** Each command on screen, by when it ran: the strip's over the log's when both draw it. */
function places(boxes = '.log, .prompt-bar .roll'): Map<string, DOMRect> {
	const seen = new Map<string, DOMRect>();
	for (const box of document.querySelectorAll(boxes)) {
		const frame = box.getBoundingClientRect();
		for (const el of box.querySelectorAll<HTMLElement>('[data-ran]')) {
			const at = el.getBoundingClientRect();
			if (at.bottom > frame.top && at.top < frame.bottom && at.right > frame.left && at.left < frame.right)
				seen.set(el.dataset.ran!, at);
		}
	}
	return seen;
}

/**
 * A close under way (da-jzvrp): the strip is laid out, unseen, where it will
 * rest (PromptBar.svelte), and the log stands on its foot as it shrinks
 * (BarLog.svelte), so each command can flow to the strip as the close begins.
 */
export const lowering = writable(false);
/** The flows a close began, taken off once the strip is drawn. */
let lowered: Animation[] = [];

/**
 * The open played backward (da-jzvrp). vividn, 2026-11-06: «The closing
 * animation is not as nice. It should basically just be the reverse. Also
 * as fast, and having the entires then reanimate themselves in a horizontal
 * line». The open flows as it begins, since it crosses the notch at its first
 * pixel; a close crosses it only as it arrives, when the log is a sliver. So
 * a glide down to the notch flows at its start instead: each command the log
 * shows goes from its line to its place in the strip, over FLOW_MS, while the
 * log's edge falls over the rest, as it rose over them.
 */
function lower(): void {
	lowering.set(true);
	flowed = performance.now();
	void tick().then(() => {
		if (!get(lowering)) return;
		const strip = places('.prompt-bar .roll');
		const log = places('.log');
		for (const el of document.querySelectorAll<HTMLElement>('.log [data-ran]')) {
			const from = log.get(el.dataset.ran!);
			const to = strip.get(el.dataset.ran!);
			if (!from || !to) continue;
			const dx = to.left - from.left;
			const dy = to.bottom - from.bottom;
			lowered.push(
				el.animate([{ transform: 'none' }, { transform: `translate(${dx}px, ${dy}px)` }], {
					duration: FLOW_MS,
					easing: 'ease-out',
					fill: 'forwards'
				})
			);
		}
	});
}

/** The close is over, arrived or stopped: the log's commands go back to their lines. */
function land(): void {
	if (!get(lowering)) return;
	lowering.set(false);
	for (const flow of lowered) flow.cancel();
	lowered = [];
}

function flow(wasLifted: boolean): void {
	const before = places();
	// Back under the notch, the log's copy of a command still in the strip
	// would otherwise claim it: the strip is where the eye follows it to.
	const into = wasLifted ? '.prompt-bar .roll [data-ran], .log [data-ran]' : '.log [data-ran]';
	void tick().then(() => {
		for (const el of document.querySelectorAll<HTMLElement>(into)) {
			const was = before.get(el.dataset.ran!);
			if (!was) continue;
			const now = el.getBoundingClientRect();
			// Foot to foot: a command stands on its foot in both places.
			const dx = was.left - now.left;
			const dy = was.bottom - now.bottom;
			if (Math.abs(dx) + Math.abs(dy) < 1) continue;
			el.animate([{ transform: `translate(${dx}px, ${dy}px)` }, { transform: 'none' }], {
				duration: FLOW_MS,
				easing: 'ease-out'
			});
		}
	});
}

/** Follow a finger: no animation, no snapping — the bar is under it. */
export function moveTo(px: number): void {
	// A page with no output section has no bar to move, and a gesture there
	// must not write the fold every other page opens with.
	if (get(outputless)) return;
	stop();
	// The finger is placing the bar itself, so wherever a glide was aiming is
	// no longer where this gesture is going.
	aim = null;
	put(Math.max(0, Math.min(maxReveal(), px)));
}

/**
 * Come to rest after a gesture that went `up` (or did not), at `speed`.
 *
 * All of the rule is `#lib/detent.ts` — momentum at any speed, a notch and
 * a ceiling that catch, a direction that decides below the notch, and a
 * coast that snags at a threshold it came from above. What is left here is
 * the two numbers the table needs and the curve that carries the bar there.
 */
export function settle(up: boolean, speed = 0): void {
	glide(rest(get(reveal), speed, up, out(), get(ceilingH), tuningNow()), speed);
}

/** PageUp on the box (da-pnxug): closed opens the row, the row goes full; `closeLog` is PageDown. */
export const raise = (): void => glide(get(output) ? maxReveal() : out());

/** The bar's Open CLI (da_cbk4t21n): the whole history, as a swipe up to the top. */
export const openLog = (): void => glide(maxReveal());

/** Open at least as far as the output — a tap on a failure's `ERROR`. */
export const openOutput = (): void => {
	if (get(reveal) < out()) glide(out());
};

/** Shut the log but leave the output where the `^` last put it. */
export const closeLog = (): void => glide(get(reveal) > out() ? out() : 0);

/** Shut it all: a press outside the bar (da_u6ng35af), «when you click off of it, it closes again». */
export const shut = (): void => glide(0);

let frame = 0;
/**
 * Where the glide in flight was going, or null when none is.
 *
 * A press stops a glide — a finger wins over an animation — and then owes the
 * bar an ending. That ending is THIS, not "shut": an interrupted glide was
 * already on its way somewhere the reader asked for, and a tap that lands
 * during it is not a request to go back. `resume` used to settle as a release
 * with no speed, which below the notch means 0 — so a tap on the box inside
 * the 220ms after tapping ERROR closed the output that tap had just opened
 * (canary on PR #46).
 */
let aim: number | null = null;

/**
 * When the last glide is scheduled to arrive, on `performance.now()`'s clock.
 *
 * The motion the app schedules, which `tests/barswipe.test.mjs` holds to
 * vividn's 250ms instead of the clock a loaded machine draws it by (da-rubmm).
 */
export const glideEnds = writable(0);

/** Whether a settle is in flight — a press that stops one owes it an end. */
export const moving = (): boolean => frame !== 0;

/** Send a stopped glide on to where it was going. Nothing, if none was. */
export function resume(): void {
	if (aim !== null) glide(aim);
}

/** Stop any settle in flight, so a finger always wins over an animation. */
export function stop(): void {
	if (frame) cancelAnimationFrame(frame);
	frame = 0;
	land();
}

/**
 * Animate to `target` on one curve, start to finish.
 *
 * vividn: "It is jarring if it suddenly changes speed". So every settle is one
 * ease-out — the speed falls away smoothly and never steps — and a new one
 * cancels the old rather than fighting it.
 *
 * `speed` is how fast the finger was going when it let go, in px/ms, and it
 * sets the DURATION so that the curve leaves at that same speed: an ease-out
 * cubic starts at 3·distance/duration, so duration = 3·distance/speed is the
 * one that carries on from where the finger stopped instead of restarting
 * the motion. Clamped at both ends — see `GLIDE_MAX_MS`.
 */
function glide(target: number, speed = 0): void {
	if (get(outputless)) return;
	stop();
	const from = get(reveal);
	const to = Math.max(0, Math.min(maxReveal(), target));
	const ms =
		reduced() || from === to
			? 0
			: speed
				? Math.min(GLIDE_MAX_MS, Math.max(GLIDE_MIN_MS, (3 * Math.abs(to - from)) / Math.abs(speed)))
				: SETTLE_MS;
	const started = performance.now();
	glideEnds.set(started + ms);
	if (!ms) {
		aim = null;
		return put(to);
	}
	aim = to;
	if (get(lifted) && to <= out() + 0.5) lower();
	const step = (now: number): void => {
		// A frame's stamp is when the frame began, which can be before
		// `started`: under 0 the curve runs backwards, below where it began.
		const t = Math.min(1, Math.max(0, now - started) / ms);
		// ease-out cubic: fastest at the start, arriving without a stop.
		put(from + (to - from) * (1 - (1 - t) ** 3));
		if (t < 1) {
			frame = requestAnimationFrame(step);
		} else {
			frame = 0;
			aim = null;
			land();
		}
	};
	frame = requestAnimationFrame(step);
}
