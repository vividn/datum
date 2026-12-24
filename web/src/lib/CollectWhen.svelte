<!--
	Collect's time and duration section (da-us1n1), open a column between the
	now strip and the rows, at rest, beside a field's view and beside the
	entries selected alike, so a time chosen goes beside the hid pill for
	`retime` (da-awikb). vividn,
	2026-11-05: «two sections: (time) (-1m) (-5m) ---- (dur) (1m) (5m).
	clicking time or dur gives you more advanced options … these more
	advanced options appear by expanding out this section to reveal more
	options, you can drag it closed again», and «clicking -1m, -5m, 1m or 5m
	doesn't expand the section either, it changes the dur or time button to
	be the time or dur pill, and keeps summing up».

	Its time and length are the page's selection (#lib/cursor.ts), so `−1m`
	and `5m` move the very pills the nowview makes and draws, and a × on the
	bar goes through the cursor's reconciler. Each pill here says its sum
	(`−6m`, `6m`) and drags sideways to nudge it (da-axrdv), a minute for
	every few pixels and faster the further it goes. Neither wears a ×, nor
	do their options hold a `clear`: the clock is the × (below, da-t5n4h).

	The advanced options are what the cursor alone cannot say quickly:
	`time`, a clock face to set or a time to type as `-t` reads it (`9:15am`,
	`yesterday 10am`, TimePicker.svelte), resolved by the CLI's own parser
	with no database (`nowview --overlay --json`), `yesterday` a day back,
	`date` the browser's date picker at the same clock, and `-D` the whole
	day, a pill of its own beside the time, which names the day, taken by a
	command that lists `--full-day`; a length typed, read by the same CLI as
	`dur=` reads one (`--context`: `1.5h` is 90 minutes, `1h30` refused), and
	`moment`, a moment with no length, `-m`, its own pill as the length's
	other face. A moment field open has no length to give, so the dur half is
	off beside it. Each of those buttons, once it has said something, is the
	bar's pill in its place (da-m4w0s, vividn, 2026-12-04): `-y` taking a `y`
	a tap, the time chosen however it was, the date, `-m` that a tap takes
	off; a tap on the time's or the date's reopens its picker, and the ×
	beside it clears it. Fully open, they stand on the column's rows.

	At rest it is a clock alone, on the boundary between the strip and the
	rows (da-s2hht), and a tap on the clock opens it into its column, the
	clock then standing between its halves (vividn,
	2026-11-06: «hide it by default. But a little clock button in the middle
	between the fields section and the now section, clicking it toggles
	whether this time panel is open»); whether it is open is the session's,
	as collect's zoom is. `time` and `dur` wear a triangle inside each end
	(da-t5n4h, vividn, 2026-12-04: «move the arrows inside the button so that
	the button is self contained»), and drag sideways with no pill yet too: `time` from now,
	`dur` from no length («add a little triangle arrow to the time and dur
	buttons so that you know you can drag them. Allow dragging them left and
	right, even when there is nothing yet selected»). `dur` dragged left is a
	length ending at the time, as `dur=5m`, and past none to the right one
	running forward from it, `+5m`, as `dur=+5m` (da-vvo03, vividn,
	2026-11-09: «then we can start allowing dragging dur to the right nicely»).

	Around the clock (da-34v9m, vividn, 2026-12-01): `time` and `dur` are dim
	words over and under it, out of their buttons, which wear a grip (|||)
	beside their triangles; the time's half mirrors the dur's about it,
	`−5m −1m time ⏲ dur 1m 5m`, in a column the time's over the clock and the
	dur's under it, scrolling under it where the column is taller than the
	section (da-z8dmg). The clock drags sideways, the column opening under the
	finger and its buttons coming as it widens, then the options. Fully open,
	by that drag or a tap on `time` or `dur`, both parts' options stand out
	beside it, the time's over the dur's, each toward its button. With a time
	or length chosen the clock is filled and its hands turn into a × (da-t5n4h,
	vividn, 2026-12-04: «This mirrors the behavior of the > button in the input
	bar»): a tap clears both, and closes the section if it was closed when
	they were chosen; a drag still opens and closes it. A time the now view
	picks opens it. In a column the halves pack toward the clock at any
	height, every button one width.

	A line runs on each side of it open, between it and the strip and between
	it and the rows, and closed one line between the strip and the rows, the
	clock on it (da-qjq60, vividn, 2026-11-07: «put another one separating the
	time section from the now section. When the time section is closed also
	put that line between the fields section and the now section, and put the
	clock button directly on that line»). It opens and closes over the rows'
	own glide, so its edge and the rows move together.
-->
<script module lang="ts">
	import { get } from 'svelte/store';
	import { pills, selected } from './bar.js';
	import { cursor, pointAt, pointed, type Cursor } from './cursor.js';
	import { HOLD_MS } from './hold.js';
	import { CLICK_SLOP } from './inspect.js';

	const MINUTE = 60_000;

	export const MOMENT_ID = 'moment';
	/**
	 * The rows' glide (CollectWidget's `.spot.shelf.glide`), which the section
	 * opens and closes over: one name, `--glide` in both components' CSS.
	 */
	export const GLIDE_MS = 300;
	export const ALLDAY_ID = 'allday';

	/** `-m`, a moment with no length, on the bar or off it. */
	export function setMoment(on: boolean): void {
		pills.update((all) => [...all.filter((p) => p.id !== MOMENT_ID), ...(on ? [{ id: MOMENT_ID, kind: 'moment', text: '-m' }] : [])]);
	}

	/** `-D`, the whole day the time names, on the bar or off it. */
	function setAllday(on: boolean): void {
		pills.update((all) => [...all.filter((p) => p.id !== ALLDAY_ID), ...(on ? [{ id: ALLDAY_ID, kind: 'allday', text: '-D' }] : [])]);
	}

	/**
	 * What made a time once this section has moved it: a range keeps it, its
	 * spelling, and an instant is no longer the dayview's click, which alone
	 * the nowview centres on (da-nwf1h).
	 */
	const moved = (c: Cursor) => (c.span ? c.from : undefined);
	/** A selection's length, which way it runs included. */
	const lengthOf = (c: Cursor | null) => ({ span: c?.span, ahead: c?.ahead });
	/** Point at `at`, keeping the length. */
	export const pointTo = (at: Date) => pointAt({ at, step: 1, ...lengthOf(get(cursor)) });

	const pad = (n: number) => String(n).padStart(2, '0');
	/** The browser's own date picker, of the hidden date input `box`, on `at`'s day. */
	export function showDate(box: HTMLInputElement, at: Date): void {
		box.value = `${at.getFullYear()}-${pad(at.getMonth() + 1)}-${pad(at.getDate())}`;
		try {
			box.showPicker();
		} catch {
			// No picker to show (a browser before it, or no user activation): the box itself, typed into, which a reader is told of by its label.
			box.focus();
		}
	}
	/** The day `box` says at `at`'s clock, or nothing when it is empty. */
	export function dayOf(box: HTMLInputElement, at: Date): Date | null {
		const [y, m, d] = box.value.split('-').map(Number);
		if (!y) return null;
		const next = new Date(at);
		next.setFullYear(y, m - 1, d);
		return next;
	}
	/** Where a selection is, without its length. */
	const where = (c: Cursor) => (c.rel !== undefined ? { rel: c.rel, from: moved(c) } : { at: c.at, step: 1, from: moved(c) });

	/** `−1m`, `−5m`: that much earlier, summing. */
	export function earlier(by: number) {
		const c = get(cursor);
		if (c && c.rel === undefined) return pointAt({ at: new Date(+c.at - by * MINUTE), step: 1, ...lengthOf(c), from: moved(c) });
		pointAt({ rel: (c?.rel ?? 0) + by, ...lengthOf(c), from: c?.from });
	}
	/** `1m`, `5m`: that much longer, summing, in place of `-m`. */
	export function longer(by: number) {
		setMoment(false);
		const c = get(cursor);
		pointAt({ ...(c ? where(c) : { rel: 0 }), span: (c?.span ?? 0) + by, ahead: c?.ahead });
	}
	/** Px of drag for the first minute. */
	const JOG_PX = 6;
	/** The minutes a drag of `dx` px is: a minute for every few pixels, faster the further it goes (da-axrdv). */
	export const jogBy = (dx: number) => Math.sign(dx) * Math.round((Math.abs(dx) / JOG_PX) ** 1.4);
	/**
	 * A time or length dragged `by` minutes from where it was when the drag began (`was`, a time from now with
	 * nothing chosen): collect's nudgers and the field page's (da_27n2qu6u). To the minute, or to the second
	 * with `step`, the minutes a step is, under one or from a time chosen, which may have its seconds.
	 */
	export function nudge(kind: 'time' | 'dur', c: Cursor, by: number, step = 1): void {
		// An entry selected, a time from now or none stays a shift, `-r -t ±N`: retime moves it from its own time (da_gtrprfpc).
		if (kind === 'time' && c.rel !== undefined && get(selected).length) return pointAt({ rel: c.rel - by, ...lengthOf(c), from: c.from });
		// `pointAt`'s step is the seconds it rounds to, not the drag's minutes.
		if (kind === 'time') return pointAt({ at: new Date(+c.at + by * MINUTE), step: step < 1 || c.rel === undefined ? 1 : 60, ...lengthOf(c), from: moved(c) });
		setMoment(false);
		// One axis through none: left a length back from the time, right one forward from it.
		const axis = (c.ahead ? -1 : 1) * (c.span ?? 0) - by;
		pointAt({ ...where(c), span: Math.abs(axis), ahead: axis < 0 });
	}

	/**
	 * A nudger pressed: dragged, it moves the time or the length, `step` minutes at a time (one); a tap with no drag
	 * calls `tapped`, and a hold with none `held` (the retime widget's, the clock's). A whole `day` chosen, the drag
	 * makes it a time on that day: left, back from its end; right, forward from its start (da_5ysq837x).
	 * With `drag`, the px dragged go to it alone (the date bubble's days).
	 */
	export function jog(which: 'time' | 'dur', down: PointerEvent, { tapped, held, step = 1, day, drag }: { tapped?: () => void; held?: () => void; step?: number; day?: Date | null; drag?: (dx: number) => void } = {}): void {
		const was = get(pointed) ?? { at: new Date(), rel: 0 };
		let moved = false;
		const timer = held && setTimeout(() => (off(), held()), HOLD_MS);
		const move = (e: PointerEvent) => {
			const dx = e.clientX - down.clientX;
			if (e.pointerId !== down.pointerId || (!moved && Math.abs(dx) < CLICK_SLOP)) return;
			moved = true;
			clearTimeout(timer);
			if (drag) return drag(dx);
			if (!day) return nudge(which, was, jogBy(dx) * step, step);
			const [start, end] = [0, 1].map((n) => +new Date(day.getFullYear(), day.getMonth(), day.getDate() + n));
			const at = (dx < 0 ? end : start) + jogBy(dx) * step * MINUTE;
			setAllday(false);
			pointAt({ at: new Date(Math.min(Math.max(at, start), end - MINUTE)) });
		};
		const off = () => {
			clearTimeout(timer);
			removeEventListener('pointermove', move);
			removeEventListener('pointerup', end);
			removeEventListener('pointercancel', end);
		};
		const end = (e: PointerEvent) => {
			if (e.pointerId !== down.pointerId) return;
			off();
			if (!moved && e.type === 'pointerup') tapped?.();
		};
		addEventListener('pointermove', move);
		addEventListener('pointerup', end);
		addEventListener('pointercancel', end);
	}
</script>

<script lang="ts">
	import { untrack } from 'svelte';
	import { prefersReducedMotion } from 'svelte/motion';
	import LengthArrow from './LengthArrow.svelte';
	import PillChip from './Pill.svelte';
	import { act } from './act.js';
	import { now } from './clock.js';
	import { run } from './run.js';
	import { lengthReadArgv, type Reads } from './calls.js';
	import { SPAN_ID, lengthArg, pickTime, pillSections } from './cursor.js';

	let {
		disabled = false,
		/** Which edge the strip stands at: the section opens away from it. */
		side = 'left',
		/** How far from that edge the section stands: the strip's width. */
		offset = 0,
		/** The section's own width, for a field's view and the cards to stand past it. */
		width = $bindable(0),
		/** Where its far line ends past the strip's edge, for the rows to stand a margin past it (da-tpcw9): 0 closed. */
		reach = $bindable(0),
		/** No length to give: a moment field is open, so the dur half is off (vividn, 11-03 16:07). */
		noLength = false,
		/** Open, or a clock alone (da-iunoo): the session's, as collect's zoom is. */
		shown = false,
		/** The clock tapped: whether it is open now, for the session to keep. */
		onshown,
		/** Opened with its options out beside the column: the field page's (da_27n2qu6u). */
		wide = false
	}: { disabled?: boolean; side?: 'left' | 'right'; offset?: number; width?: number; reach?: number; noLength?: boolean; shown?: boolean; onshown?: (shown: boolean) => void; wide?: boolean } = $props();
	const lengthOff = $derived(disabled || noLength);

	/**
	 * Open: the setting, until the clock is tapped (a widget with no session to
	 * keep it, the tutorial's, keeps it here). A `$derived` assigned to holds
	 * the value assigned until `shown` changes (overridable deriveds, added in
	 * Svelte 5.25; this is 5.57).
	 */
	let expanded = $derived(shown);
	/** Tapped once: from then it opens and closes over time, as it does not when it first draws. */
	let toggled = $state(false);
	function setShown(to: boolean) {
		toggled = true;
		if (!to) full = false;
		if (to === expanded) return;
		expanded = to;
		onshown?.(expanded);
	}
	const toggleShown = () => ((openedFor = false), setShown(!expanded));

	/**
	 * The column's height, a little over its buttons' packed (da-3bm9x: 211px
	 * measured; a phone's collect tab is 233px). A shorter section scrolls the
	 * column under its clock (da-z8dmg: an iPhone SE's is 164px), and in a
	 * pane one row of buttons tall (the desktop's) it is a row, `time −1m −5m
	 * | dur 1m 5m`, from a little over its 104px.
	 */
	const COLUMN_PX = 216;
	const ROW_PX = 112;
	/** Under the clock's words' height, a row hides them. */
	const WORDS_PX = 48;
	let tall = $state(COLUMN_PX);
	/**
	 * One column, its options a second and a third column beside it as it is
	 * widened (da-3bm9x, vividn, 2026-12-02: «on larger widths the extra
	 * buttons for the time and dur sections can then fill in the space», «3
	 * columns even»), inside the section, not over the rows.
	 */
	const columned = $derived(tall >= ROW_PX);
	/** The open column, scrolled: off its middle, the clock on its gap goes with it. */
	let reveal = $state<HTMLElement>();
	let shift = $state(0);
	const middle = (e: HTMLElement) => (e.scrollHeight - e.clientHeight) / 2;
	const scrolled = () => reveal && (shift = reveal.scrollTop - middle(reveal));
	// Opened, closed or another height, the column at its middle, its gap on the clock.
	$effect(() => {
		void [tall, expanded];
		if (reveal) reveal.scrollTop = middle(reveal);
	});

	/** Its two lines, one on each edge. */
	const LINES_PX = 2;
	/**
	 * The near line lies on the strip's own border, over its picture, which
	 * covers that border where it draws: one line, as wide as the far one.
	 */
	const ON_STRIP_PX = 1;
	/** The clock's size, as `.clock`'s. */
	const CLOCK_PX = 24;
	/** The column's width open, which the section's grows to. */
	let natural = $state(0);
	/** Each half's height, its two steps and their gaps past its handle: the options' row by the clock is as tall as the handle (da-m4w0s). */
	let halfT = $state(0);
	let halfD = $state(0);
	const STEPS_PX = 2 * 24 + 2 * 3;
	/** The options' own width, out beside the column: what a drag of the clock opens past the column. */
	let optionsWidth = $state(0);
	const OPTIONS_PX = 140;
	const OPTIONS_DRAG_PX = 120;
	/** Fully open: the time's and the dur's options out beside the column, each by its own button. */
	let full = $state(untrack(() => wide));
	/** The options' buttons, as wide as both parts' (a grid's column): columned, the second column. */
	let quickW = $state(0);
	/** The options' padding and their columns' gap, as `.columned .options`'s. */
	const QUICK_PAD_PX = 6;
	const COLS_GAP_PX = 8;
	/** Columned and fully open: two columns, or three. */
	let cols = $state(3);
	/** Past the first column, the width the options take open as `n` columns. */
	const extra = (n: number) => (n > 2 ? optionsWidth : Math.min(optionsWidth, QUICK_PAD_PX + quickW + COLS_GAP_PX / 2));
	/** The clock being dragged (da-34v9m): the column's width shown, and the options' past it. */
	let drag = $state<{ w: number; more: number } | null>(null);
	/** The first column's width shown: the clock stands in its middle. */
	const first = $derived(drag ? drag.w : expanded ? natural : 0);
	/** The section's width: columned, its options' too, which otherwise stand out over the rows. */
	const across = $derived(first + (!columned ? 0 : drag ? drag.more : expanded && full ? extra(cols) : 0));
	// What stands past it stands past where it is going, gliding as it does; closed, past the clock's far half, or the line.
	$effect(() => {
		reach = across ? across + LINES_PX - ON_STRIP_PX : 0;
		width = across ? reach : CLOCK_PX / 2;
	});
	/** The halves stay while the section closes over them. */
	const closing = (_: Element) => ({ duration: prefersReducedMotion.current ? 0 : GLIDE_MS });
	/**
	 * Mid-drag, a button shows once the column is open far enough for its
	 * place from the clock (`rank`: 0 time and dur, 1 a minute, 2 five): a
	 * quarter of its width for the first, three quarters for the last.
	 */
	const seen = (rank: number) => !drag || (natural > 2 * CLOCK_PX && drag.w >= (natural * (rank + 1)) / 4);

	/** The options laid out: drawn, or columned and ready for a drag to draw them. */
	const laid = $derived(columned ? expanded || !!drag : (expanded && full) || (!!drag && drag.more > 0));
	/** Some of them drawn. */
	const drawn = $derived(drag ? drag.more > 0 : expanded && full);
	/** Columned, the third column out of sight. */
	const third = $derived(columned && !drag && !(full && cols > 2));

	const timePill = $derived($pills.find((p) => p.kind === 'time') ?? null);
	const allday = $derived($pills.some((p) => p.id === ALLDAY_ID));
	const moment = $derived($pills.some((p) => p.id === MOMENT_ID));
	const span = $derived($pills.some((p) => p.id === SPAN_ID) ? ($cursor?.span ?? null) : null);

	/**
	 * What the time pill says: the sum back from now, or the clock it names, with `-D` after. Not the day:
	 * that is the `-y` or date pill's, and the bar's, and here it grew the pill a line (da-kjnbj).
	 */
	const timeLabel = $derived.by(() => {
		const c = $pointed;
		const time = !timePill || !c ? null : c.rel === undefined ? pillSections(c.at).at(-1)!.text : Number.isInteger(c.rel) ? `−${lengthArg(c.rel)}` : timePill.text;
		return [time, allday ? '-D' : null].filter(Boolean).join(' ') || null;
	});
	const ahead = $derived(!!span && !!$cursor?.ahead);
	const durLabel = $derived(moment ? '−m' : span ? `${ahead ? '+' : ''}${lengthArg(span)}` : null);
	/** A clock's seconds may go to a line of their own, inside the pill (vividn, 2026-12-04: «if you have a time with seconds it bleeds out of the time nudger»). */
	const breakable = (label: string) => label.replace(/(\d\d:\d\d)(:\d\d)/g, '$1\u200b$2');
	/** A time or a length chosen: the clock is filled, its hands an ×, and a tap clears both. */
	const chosen = $derived(!!timeLabel || !!durLabel);

	/** Whether the section was closed when the time or length was first chosen, for the clock's × to close it again. */
	let reclose = false;
	let wasChosen = false;
	/** Opened by the now view's selection, which counts as closed when it was chosen. */
	let openedFor = false;
	let lastCursor = get(cursor);
	// vividn, 2026-12-01: «if you select a time via clicking on an axis in the nowview, open the time section
	// automatically so that the time is shown there as well». A selection the now view made, new since this drew.
	$effect(() => {
		const [c, now] = [$cursor, chosen];
		untrack(() => {
			if (c !== lastCursor && c?.from === 'nowview' && !expanded) (setShown(true), (openedFor = true));
			// Another view chose the time: the day is no longer the yesterday button's to say.
			if (c !== lastCursor && c?.from) dayBy = null;
			lastCursor = c;
			if (now && !wasChosen) reclose = openedFor || !expanded;
			if (now) openedFor = false;
			wasChosen = now;
		});
	});

	/** No length: `-m`'s other face. */
	function clearDur() {
		setMoment(false);
		const c = get(cursor);
		if (c) pointAt(where(c));
	}
	/** The clock as its ×: no time and no length, and closed again if it was closed when they were chosen. */
	function clearAll() {
		setAllday(false);
		setMoment(false);
		pointAt(null);
		if (reclose) setShown(false);
	}

	/** The instant pointed at, or now. */
	const pointedAt = () => get(pointed)?.at ?? new Date();

	// ---- the advanced options ------------------------------------------

	let typedDur = $state('');
	let badDur = $state(false);

	/**
	 * The options' buttons turn into the bar's pills once they have said
	 * something (da-m4w0s, vividn, 2026-12-04): `yesterday` a `-y` that takes
	 * a `y` a tap, `time` the clock chosen however it was, `date` the day,
	 * `moment` `-m`. A tap on a pill does its button's work again, its × clears.
	 */
	const DAY = 24 * 60 * MINUTE;
	const midnight = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
	/** Days the time is back from today: 0 with none. */
	const daysBack = $derived($pointed && timePill ? Math.round((midnight($now) - midnight($pointed.at)) / DAY) : 0);
	/** Which button said the day: `-y`'s pill is the yesterday button's, any other day the date's. */
	let dayBy = $state<'y' | null>(null);
	const MONTHS = ['jan', 'feb', 'mar', 'apr', 'may', 'jun', 'jul', 'aug', 'sep', 'oct', 'nov', 'dec'];
	/** The date as the bar's pill says one other than the days `-y` counts: `dec3`, `2025-12-03` another year. */
	const dateText = (d: Date) => (d.getFullYear() === $now.getFullYear() ? `${MONTHS[d.getMonth()]}${d.getDate()}` : `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`);
	/** As many `y`s as a week: further back the day is the date pill's, which stays a pill's width. */
	const MOST_YS = 7;
	const yPill = $derived(dayBy === 'y' && daysBack >= 1 && daysBack <= MOST_YS ? { id: 'when-y', kind: 'time', text: `-${'y'.repeat(daysBack)}` } : null);
	const datePill = $derived(daysBack !== 0 && !yPill && $pointed ? { id: 'when-date', kind: 'time', text: dateText($pointed.at) } : null);
	/** The time as the bar's pill says it: its clock, or `-t -6` back from now. */
	const clockPill = $derived.by(() => {
		const c = $pointed;
		if (!c || !timePill) return null;
		return { id: 'when-time', kind: 'time', text: c.rel === undefined ? pillSections(c.at).at(-1)!.text : timePill.text };
	});
	const momentPill = $derived($pills.find((p) => p.id === MOMENT_ID) ?? null);
	// No time, no day said.
	$effect(() => {
		if (!timePill) untrack(() => (dayBy = null));
	});

	/** `-y`: a day back, at the same clock. */
	function dayBack() {
		const at = new Date(pointedAt());
		at.setDate(at.getDate() - 1);
		pointTo(at);
		dayBy = 'y';
	}
	/** The day's pill's ×: today, at the same clock. */
	function today() {
		dayBy = null;
		const c = get(pointed);
		if (!c) return;
		const at = new Date(c.at);
		const t = get(now);
		at.setFullYear(t.getFullYear(), t.getMonth(), t.getDate());
		pointTo(at);
	}
	/** The time's pill's ×: no time, the length kept, ending now. */
	function clearTime() {
		dayBy = null;
		const c = get(cursor);
		pointAt(c?.span ? { rel: 0, span: c.span, ahead: c.ahead } : null);
	}

	/** The date picker, the browser's own, under the `date` button. */
	let dateInput = $state<HTMLInputElement>();
	const pickDate = () => dateInput && showDate(dateInput, pointedAt());
	/** `-d`: that date, at the same clock. */
	function onDate(e: Event & { currentTarget: HTMLInputElement }) {
		const at = dayOf(e.currentTarget, pointedAt());
		if (!at) return;
		dayBy = null;
		pointTo(at);
	}

	/** A length typed: whatever a duration reads as, as the CLI reads it (the same parser as `dur=`). */
	async function typeDur() {
		const said = typedDur.trim();
		if (!said) return;
		const got = await run(lengthReadArgv(said));
		let minutes = 0;
		try {
			minutes = got.code === 0 ? Math.round((JSON.parse(got.stdout) as Reads['lengthReadArgv']).history_minutes ?? 0) : 0;
		} catch {
			// Not an answer: the box says so.
		}
		badDur = minutes <= 0;
		if (badDur) return;
		setMoment(false);
		const c = get(cursor);
		// Typed, a length ends at the time, as an unsigned `dur=` does, whichever way a drag left it;
		// `+5m` runs forward from it, as `dur=+5m` does (da-klpoj). The reader drops the sign, so it is read here.
		pointAt({ ...(c ? where(c) : { rel: 0 }), span: minutes, ahead: said.startsWith('+') });
		typedDur = '';
	}
	function toggleMoment() {
		if (!moment) clearDur();
		setMoment(!moment);
	}

	/** A tap on `time` or `dur`, or its pill: the section fully open, or back to its column. */
	const toggle = () => ((cols = 3), (full = !full));

	// ---- a drag closes the options --------------------------------------

	/** How far a drag toward the strip closes them. */
	const CLOSE_PX = 40;
	/**
	 * A press on the options, followed on the window until it lifts wherever
	 * it lifts: a drag that leaves them is still the drag, and a lift outside
	 * them still ends it, so no later move with no button down closes them.
	 */
	function closeDown(down: PointerEvent) {
		const move = (e: PointerEvent) => {
			if (e.pointerId !== down.pointerId) return;
			if ((down.clientX - e.clientX) * (side === 'right' ? -1 : 1) > CLOSE_PX) (full = false), end();
		};
		const end = () => (removeEventListener('pointermove', move), removeEventListener('pointerup', end), removeEventListener('pointercancel', end));
		addEventListener('pointermove', move);
		addEventListener('pointerup', end);
		addEventListener('pointercancel', end);
	}

	// ---- a pill DRAGGED (da-axrdv) --------------------------------------

	let jog: { kind: 'time' | 'dur'; x: number; was: Cursor; moved: boolean } | null = null;
	/**
	 * The next click is the drag's own: set by a drag's lift, taken by that
	 * click, and cleared by the next press, so a click a busy device delays is
	 * still the drag's, never a tap (da-fp5e5). A keyboard's click (`detail`
	 * 0) is a tap whatever is set: a drag lifted off the button has none.
	 */
	let jogged = false;
	const own = (e: MouseEvent, was: boolean) => was && e.detail > 0;
	/**
	 * A press on `time` or `dur`, or its pill, followed on the window until it
	 * lifts, as the options' drag is: the word it began on is a pill after its
	 * first move, another element, so a capture on it ended with it and the
	 * lift went elsewhere, leaving a drag a later hover moved (canary on #1792).
	 */
	function jogDown(kind: 'time' | 'dur', down: PointerEvent) {
		jogged = false;
		if (kind === 'dur' ? lengthOff : disabled) return;
		// Nothing chosen yet: a time from now, a length from none.
		const was = get(pointed) ?? { at: new Date(), rel: 0 };
		jog = { kind, x: down.clientX, was, moved: false };
		const move = (e: PointerEvent) => e.pointerId === down.pointerId && jogMove(e);
		const end = (e: PointerEvent) => {
			if (e.pointerId !== down.pointerId) return;
			jogUp();
			removeEventListener('pointermove', move);
			removeEventListener('pointerup', end);
			removeEventListener('pointercancel', end);
		};
		addEventListener('pointermove', move);
		addEventListener('pointerup', end);
		addEventListener('pointercancel', end);
	}
	function jogMove(e: PointerEvent) {
		if (!jog) return;
		const dx = e.clientX - jog.x;
		if (!jog.moved && Math.abs(dx) < CLICK_SLOP) return;
		jog.moved = true;
		nudge(jog.kind, jog.was, jogBy(dx));
	}
	function jogUp() {
		jogged = !!jog?.moved;
		jog = null;
	}
	const tapped = (e: MouseEvent) => (own(e, jogged) ? (jogged = false) : toggle());

	// ---- the clock DRAGGED (da-34v9m) -----------------------------------

	/**
	 * vividn, 2026-12-01: «the clock button should be draggable left and
	 * right, as the time section get's bigger start showing more of the
	 * time/dur buttons». The clock stands in the column's middle, so it stays
	 * under the finger while the column opens (its width twice the drag),
	 * then the options open past it as it goes on; let go, it rests closed,
	 * at its column, or fully open, by how far it went.
	 */
	let clockDragged = false;
	function clockDown(down: PointerEvent) {
		clockDragged = false;
		const half = () => natural / 2;
		const past = () => optionsWidth || OPTIONS_PX;
		// The options open over at most OPTIONS_DRAG_PX of the finger, so a desktop's wide ones close within the screen;
		// columned, as far as the finger goes, the section's edge going with it.
		const travel = () => (columned ? past() : Math.min(past(), OPTIONS_DRAG_PX));
		const from = expanded ? half() + (!full ? 0 : columned ? extra(cols) : travel()) : 0;
		const way = side === 'right' ? -1 : 1;
		let at = from;
		const move = (e: PointerEvent) => {
			if (e.pointerId !== down.pointerId) return;
			const dx = (e.clientX - down.clientX) * way;
			if (!drag && Math.abs(dx) < CLICK_SLOP) return;
			at = Math.max(0, Math.min(from + dx, half() + travel()));
			drag = { w: Math.min(2 * at, natural), more: (Math.max(0, at - half()) * past()) / travel() };
		};
		const end = (e: PointerEvent) => {
			if (e.pointerId !== down.pointerId) return;
			removeEventListener('pointermove', move);
			removeEventListener('pointerup', end);
			removeEventListener('pointercancel', end);
			// A cancel is not a lift: the drag is dropped and the section stays open or closed as it was before the press.
			// Settling here, as a lift does, closed a finger's slide-open a few pixels in (da-t5n4h).
			if (e.type === 'pointercancel') return void (drag = null);
			if (!drag) return;
			clockDragged = true;
			toggled = true;
			const w = drag.w + drag.more;
			drag = null;
			if (columned) {
				// Columned, it rests at the width nearest: closed, one column, two or three.
				const stops = [0, natural, natural + extra(2), natural + extra(3)];
				const n = stops.reduce((best, s, i) => (Math.abs(s - w) < Math.abs(stops[best] - w) ? i : best), 0);
				setShown(n > 0);
				full = n > 1;
				if (full) cols = n;
				return;
			}
			// Its column half out opens it, its options a third out open them too.
			setShown(at >= half() / 2);
			full = at > half() + travel() / 3;
		};
		addEventListener('pointermove', move);
		addEventListener('pointerup', end);
		addEventListener('pointercancel', end);
	}
	/** A tap: the × clears, the clock opens or closes (vividn, 2026-12-04: «This mirrors the behavior of the > button in the input bar»). */
	const clockTapped = (e: MouseEvent) => (own(e, clockDragged) ? (clockDragged = false) : chosen ? clearAll() : toggleShown());

	/**
	 * Escape takes the options in, before anything under them: heard on the
	 * window's capture, ahead of every bubbling listener there, so a field's
	 * view (CollectWidget's Escape is Back) keeps the key for the next press.
	 */
	function onKey(e: KeyboardEvent) {
		if (e.key !== 'Escape' || e.defaultPrevented || !full || $pickTime) return;
		e.preventDefault();
		full = false;
	}
</script>

<svelte:window onkeydowncapture={onKey} />

<!-- A triangle inside each end of the button (da-t5n4h, vividn, 2026-12-04: «move the arrows inside the button so that the button is self contained»): it drags sideways. -->
{#snippet drags(at: 'left' | 'right')}<svg class="drags" data-drags={at} viewBox="0 0 4 8" aria-hidden="true" focusable="false"><path d={at === 'left' ? 'M0 4 4 0.8v6.4z' : 'M4 4 0 0.8v6.4z'} /></svg>{/snippet}

{#snippet clock()}
	<button
		class="clock"
		class:chosen
		data-when-clock
		data-when-clear={chosen || undefined}
		data-pans="x"
		use:act={chosen ? 'arm' : 'show'}
		aria-expanded={expanded}
		aria-label={chosen ? 'clear the time and the length' : expanded ? 'hide the time and duration' : 'time and duration'}
		title={chosen ? 'clear the time and the length' : expanded ? 'hide the time and duration' : 'time and duration'}
		onpointerdown={clockDown}
		onclick={clockTapped}
		><!-- Each hand a stroke through the middle, dashed to the hand: chosen, both run whole and turn into the × (da-t5n4h). --><svg
			viewBox="0 0 16 16"
			aria-hidden="true"
			focusable="false"><circle cx="8" cy="8" r="6.5" /><path class="hand minute" d="M8 3.5v9" /><path class="hand hour" d="M8 3.5v9" /></svg
		></button
	>
	<!-- Its words by the clock, out of the buttons: the time's over it, the dur's under it. -->
	{#if expanded || drag}{#each ['time', 'dur'] as kind (kind)}<span class="said-by {kind}" class:hid={!seen(0)} data-when-label={kind} aria-hidden="true">{kind}</span>{/each}{/if}
{/snippet}

{#snippet part(kind: 'time' | 'dur', label: string | null)}
	{#if label === null}
		<button
			class="word"
			class:hid={!seen(0)}
			use:act={'show'}
			class:out={full}
			data-part={kind}
			data-pans="x"
			disabled={kind === 'dur' ? lengthOff : disabled}
			aria-label={kind}
			aria-expanded={full}
			onpointerdown={(e) => jogDown(kind, e)}
			onclick={tapped}
			>{@render drags('left')}<svg class="grip" data-grip viewBox="0 0 7 8" aria-hidden="true" focusable="false"><path d="M1 1v6M3.5 1v6M6 1v6" /></svg>{@render drags('right')}</button
		>
	{:else}
		<span class="pill" class:out={full} class:hid={!seen(0)} data-pill={kind}>
			<button
				class="said"
				use:act={'show'}
				data-part={kind}
				data-pans="x"
				{disabled}
				aria-label="{kind} {label}"
				aria-expanded={full}
				onpointerdown={(e) => jogDown(kind, e)}
				onclick={tapped}
				>{@render drags('left')}<span class="text">{#if kind === 'dur' && span}<LengthArrow {ahead} />{/if}<span>{breakable(label)}</span></span>{@render drags('right')}</button
			>
		</span>
	{/if}
{/snippet}

<!-- Its presses are drags of its own, never the browser's: a selection running past it (a drag over it
     from a press its buttons missed) took a press on the time as a drag of that selection, and the jog
     was cancelled before its first move (da-w4rrn). -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
	class="when"
	class:right={side === 'right'}
	class:closed={!across}
	class:chosen
	class:columned
	class:row={!columned}
	class:low={tall < WORDS_PX}
	bind:clientHeight={tall}
	style:left={side === 'left' ? `${offset - ON_STRIP_PX}px` : null}
	style:right={side === 'right' ? `${offset - ON_STRIP_PX}px` : null}
	style:width="{across + LINES_PX}px"
	style:--first="{first}px"
	style:--column="{COLUMN_PX}px"
	style:--shift="{shift}px"
	style:--handle-t="{Math.max(24, halfT - STEPS_PX)}px"
	style:--handle-d="{Math.max(24, halfD - STEPS_PX)}px"
	class:glides={toggled && !drag}
	style:--glide="{GLIDE_MS}ms"
	data-when
	ondragstart={(e) => e.preventDefault()}
>
	{@render clock()}
	<!-- At its open width, centered and cut to the section's as it opens and closes; the clock stands in its gap. -->
	<div class="reveal" style:width="{first}px" bind:this={reveal} onscroll={scrolled}>
		<div class="column" bind:offsetWidth={natural}>
			{#if expanded || drag}
				<!-- The time's half mirrors the dur's about the clock: each button nearest it, what adds to it going out. -->
				<div class="half time" out:closing bind:offsetHeight={halfT}>
					<button class="step" class:hid={!seen(2)} use:act={'arm'} data-earlier="5" {disabled} title="five minutes earlier" onclick={() => earlier(5)}>−5m</button>
					<button class="step" class:hid={!seen(1)} use:act={'arm'} data-earlier="1" {disabled} title="a minute earlier" onclick={() => earlier(1)}>−1m</button>
					{@render part('time', timeLabel)}
				</div>
				<i class="gap"></i>
				<div class="half dur" out:closing bind:offsetHeight={halfD}>
					{@render part('dur', durLabel)}
					<button class="step" class:hid={!seen(1)} use:act={'arm'} data-longer="1" disabled={lengthOff} title="a minute longer" onclick={() => longer(1)}>1m</button>
					<button class="step" class:hid={!seen(2)} use:act={'arm'} data-longer="5" disabled={lengthOff} title="five minutes longer" onclick={() => longer(5)}>5m</button>
				</div>
			{/if}
		</div>
	</div>
	{#if laid}
		<!-- svelte-ignore a11y_no_static_element_interactions -->
		<div
			class="more"
			data-when-more={drawn ? (lengthOff ? 'time' : 'time dur') : undefined}
			inert={!drawn}
			onpointerdown={closeDown}
			style:width={drag ? `${drag.more}px` : columned ? `${expanded && full ? extra(cols) : 0}px` : null}
		>
			<!--
				Each part's options by its own button, the time's over the dur's (da-34v9m), not in the middle;
				columned, their buttons a second column and what is typed a third (da-3bm9x).
			-->
			<div class="options" bind:offsetWidth={optionsWidth}>
				<div class="opts time" data-more="time">
					<div class="typed" data-col="3" inert={third}>
						{#if clockPill}<PillChip pill={clockPill} {disabled} opens={() => pickTime.set(true)} closes={clearTime} />{:else}<button
								data-pick-time
								use:act={'show'}
								{disabled}
								title="a time, on a clock or typed"
								onclick={() => pickTime.set(true)}>time</button
							>{/if}
						<span class="dated">
							{#if datePill}<PillChip pill={datePill} {disabled} opens={pickDate} closes={today} />{:else}<button data-pick-date use:act={'show'} {disabled} title="a date, the same clock" onclick={pickDate}>date</button>{/if}
							<input type="date" data-date tabindex="-1" aria-label="date" bind:this={dateInput} {disabled} onchange={onDate} />
						</span>
					</div>
					<div class="pair" data-col="2" bind:offsetWidth={quickW}>
						{#if yPill}<PillChip pill={yPill} {disabled} opens={dayBack} closes={today} />{:else}<button
								data-yesterday
								use:act={'arm'}
								{disabled}
								title="a day back, the same clock"
								onclick={dayBack}>yesterday</button
							>{/if}
						<button data-allday use:act={'arm'} class:on={allday} aria-pressed={allday} {disabled} title="the whole day, no clock" onclick={() => setAllday(!allday)}>-D</button>
					</div>
				</div>
				{#if !lengthOff}
					<div class="opts dur" data-more="dur">
						<div class="typed" data-col="3" inert={third}>
							<form onsubmit={(e) => (e.preventDefault(), void typeDur())}>
								<label>dur <input data-type-dur spellcheck="false" autocapitalize="none" autocomplete="off" autocorrect="off" bind:value={typedDur} aria-invalid={badDur || undefined} oninput={() => (badDur = false)} placeholder="1h30m" {disabled} /></label>
							</form>
						</div>
						<div class="pair" data-col="2">
							{#if momentPill}<PillChip pill={momentPill} {disabled} closes={toggleMoment} />{:else}<button data-moment use:act={'arm'} {disabled} title="a moment, no length" onclick={toggleMoment}>moment</button>{/if}
						</div>
					</div>
				{/if}
			</div>
		</div>
	{/if}
</div>

<style>
	/*
	 * A line on each edge (da-qjq60): open, between it and the strip and
	 * between it and the rows; closed, it is two lines' width on the strip's
	 * edge, the far line gone, and the clock stands on the one left.
	 */
	.when {
		position: absolute;
		top: 0;
		bottom: 0;
		z-index: 3;
		background: var(--ground);
		border: 1px solid var(--rule);
		border-block: none;
		/* The clock's place: the first column's middle, the options standing past it. */
		--at: calc(var(--first) / 2);
	}

	.when.right {
		--at: calc(100% - var(--first) / 2);
	}

	.when.closed {
		border-right-color: transparent;
	}

	.when.right.closed {
		border-right-color: var(--rule);
		border-left-color: transparent;
	}

	.when.glides {
		transition:
			width var(--glide) ease-out,
			border-color var(--glide) ease-out;
	}

	/* The open column, at its own width and cut to the first column's. */
	.reveal {
		position: absolute;
		top: 0;
		bottom: 0;
		left: 0;
		display: flex;
		justify-content: center;
		overflow: hidden;
	}

	.right .reveal {
		left: auto;
		right: 0;
	}

	/*
	 * Spaced so no two buttons meet (vividn, 11-06: «space out the buttons a
	 * little more in this time section. right now they overlap some»). The
	 * halves are as tall (as wide, in a row) as each other, so the clock's gap
	 * is in the middle.
	 */
	.column {
		flex: none;
		display: grid;
		grid-template-rows: 1fr auto 1fr;
		place-items: center;
		gap: 0.6rem;
		width: max-content;
		height: 100%;
		padding: 0.3rem 0.15rem;
		font-size: 0.75rem;
		/* Every button's width in a column, its triangles inside it (da-t5n4h). */
		--knob: 3.4rem;
	}

	.half {
		display: flex;
		flex-direction: column;
		align-items: center;
		width: var(--knob);
		gap: 0.4rem;
	}

	/*
	 * Packed toward the clock, whatever the section's height (vividn,
	 * 2026-12-04: «move the three buttons in towards the middle a bit more
	 * too, so that they can all fit on smaller screen heights»).
	 */
	.half.time {
		align-self: end;
		justify-content: flex-end;
	}

	.half.dur {
		align-self: start;
		justify-content: flex-start;
	}

	.columned .column {
		gap: 0;
		padding-block: 2px;
	}

	.columned .half {
		gap: 3px;
	}

	/* One width and one height (vividn, 2026-12-04: «consistent look and button/pill sizes are important here»). */
	.columned .half > * {
		width: 100%;
		box-sizing: border-box;
		min-height: 24px;
	}

	/* Shorter than the column, it scrolls, with no bar to move it off the clock's line. */
	.columned .reveal {
		overflow: hidden auto;
		scrollbar-width: none;
	}

	/* Safari's, which reads no `scrollbar-width`. */
	.columned .reveal::-webkit-scrollbar {
		display: none;
	}

	.columned .column {
		height: max(100%, var(--column));
	}

	/* The clock and its words over and under it. */
	.gap {
		width: 24px;
		height: 56px;
	}

	/* Too short for a column: a row. */
	.row .column {
		grid-template-rows: none;
		grid-template-columns: 1fr auto 1fr;
		grid-auto-flow: column;
		padding: 0.3rem;
	}

	.row .gap {
		height: 24px;
	}

	.row .column {
		padding: 0 0.3rem;
	}

	.row .half {
		width: auto;
		flex-direction: row;
		gap: 0.4rem;
	}

	/* Each half toward the clock, so the time's mirrors the dur's. */
	.row .half.time {
		align-self: center;
		justify-self: end;
	}

	.row .half.dur {
		align-self: center;
		justify-self: start;
	}

	/* Mid-drag, a button out of reach yet. */
	.hid {
		opacity: 0;
		pointer-events: none;
	}

	.step,
	.word,
	.pill,
	.said-by {
		transition: opacity 120ms ease-out;
	}

	/*
	 * In the middle of the section, so closed it is ON the strip's edge
	 * (vividn, 11-06: «put it right on the boundary line between the now
	 * section and the fields section»), the rows standing clear of its far
	 * half, and open in the gap between the halves.
	 */
	.clock {
		position: absolute;
		z-index: 2;
		left: var(--at);
		top: calc(50% - var(--shift));
		translate: -50% -50%;
		display: grid;
		place-items: center;
		width: 24px;
		height: 24px;
		padding: 0;
		/* An accent outline open or closed (vividn, 2026-12-04: «Give the lock button an accent outline even when closed»). */
		border: 1px solid var(--accent);
		border-radius: 999px;
		background: var(--ground);
		color: var(--muted);
		/* Dragged sideways by a finger too: no pan of the browser's, which cancelled the drag (da-t5n4h). */
		touch-action: none;
		transition:
			background-color 200ms ease-out,
			color 200ms ease-out;
	}

	.clock[aria-expanded='true'] {
		color: var(--ink-bright);
	}

	/* A time or a length chosen: filled, its hands an ×. */
	.clock.chosen {
		background: var(--accent);
		color: var(--ground);
	}

	/*
	 * Each hand a stroke through the middle, 9 long, dashed to the hand it
	 * is: the minute hand up, the hour hand toward four. Chosen, both run
	 * their whole length and turn to the diagonals, the face going: the ×
	 * (vividn, 2026-12-04: «make a nice animation where the clock hands turn
	 * into an x for polish»).
	 */
	.clock .hand {
		transform-origin: 8px 8px;
		stroke-dasharray: 3.8 20;
		stroke-dashoffset: -0.7;
		transition:
			transform 200ms ease-out,
			stroke-dasharray 200ms ease-out,
			stroke-dashoffset 200ms ease-out;
	}

	.clock .hand.hour {
		transform: rotate(122deg);
		stroke-dasharray: 3.05 20;
		stroke-dashoffset: -1.45;
	}

	.clock circle {
		transition: opacity 200ms ease-out;
	}

	.clock.chosen .hand {
		stroke-dasharray: 9 20;
		stroke-dashoffset: 0;
		transform: rotate(45deg);
	}

	.clock.chosen .hand.hour {
		transform: rotate(135deg);
	}

	.clock.chosen circle {
		opacity: 0;
	}

	@media (prefers-reduced-motion: reduce) {
		.when.glides,
		.clock,
		.clock .hand,
		.clock circle {
			transition: none;
		}
	}

	/* `time` over the clock and `dur` under it (vividn, 2026-12-01: «in dim text above and below the clock button»; 2026-12-04: «a little bit further out from the clock button, they can also be a bit brighter»). */
	.said-by {
		position: absolute;
		z-index: 1;
		left: var(--at);
		translate: -50% 0;
		font-size: 0.6rem;
		line-height: 1;
		font-style: italic;
		color: var(--ink);
		opacity: 0.75;
		pointer-events: none;
	}

	.said-by.time {
		bottom: calc(50% + 16px + var(--shift));
	}

	.said-by.dur {
		top: calc(50% + 16px - var(--shift));
	}

	.low .said-by {
		display: none;
	}

	/* `|||`: it drags sideways (vividn, 2026-12-01). */
	.grip {
		width: 0.8em;
		height: 0.9em;
		fill: none;
		stroke: currentColor;
		stroke-width: 1;
		stroke-linecap: round;
	}

	.clock svg {
		width: 14px;
		height: 14px;
		fill: none;
		stroke: currentColor;
		stroke-width: 1.5;
		stroke-linecap: round;
	}

	/* A triangle inside each end: it drags sideways. */
	.drags {
		flex: none;
		width: 0.3em;
		height: 0.5em;
		fill: var(--muted);
		opacity: 0.8;
	}

	/* A row is as narrow as its words: a phone's short pane has the rows to fit beside it. */
	.row :is(.step, .word) {
		min-width: 0;
		padding: 0.15rem 0.35rem;
	}

	/* As wide as `−5m` each, so the time's half is as wide as the dur's and mirrors it. */
	.row .step {
		min-width: 2.2rem;
	}

	.row .word {
		min-width: 2.6rem;
	}


	button {
		font: inherit;
		cursor: pointer;
	}

	/* Every button a finger's 24px at least. */
	button {
		min-height: 24px;
	}

	.step,
	.word {
		border: 1px solid var(--rule);
		background: none;
		color: var(--ink);
		min-width: 2.4rem;
		padding: 0.12rem 0.3rem;
		border-radius: 999px;
	}

	.word {
		display: inline-flex;
		align-items: center;
		justify-content: space-between;
		color: var(--muted);
		/* Held and dragged sideways, as its pill is. */
		touch-action: none;
	}

	.out {
		box-shadow: 0 0 0 2px var(--ink-bright);
	}

	/* The sum as a pill, its triangles inside its ends. */
	.pill {
		display: flex;
		box-sizing: border-box;
		min-height: 24px;
		border: 1.5px solid var(--accent);
		border-radius: 0.6rem;
		font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
	}

	.pill .said {
		flex: 1;
		min-width: 0;
		display: flex;
		align-items: center;
		justify-content: space-between;
		background: none;
		border: none;
		color: var(--ink-bright);
		min-height: 0;
		padding: 0.1rem 0.15rem;
		/* Held and dragged sideways. */
		touch-action: none;
	}

	/* Its arrow and words between its triangles, the words wrapping inside it where they must, never past it. */
	.pill .text {
		flex: 0 1 auto;
		min-width: 0;
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 0.1em;
		text-align: center;
	}

	.pill .text > span {
		min-width: 0;
		overflow-wrap: anywhere;
	}

	/* A smaller arrow, so `+15m` stands on one line (vividn, 2026-12-04: «make the dur arrow on the duration nudger a little smaller»). */
	.pill .said :global(.length-arrow) {
		width: 0.7em;
		height: 0.55em;
	}

	/* The advanced options, out beside the column, over the rows; mid-drag, cut to how far it is open. */
	.more {
		position: absolute;
		top: 0;
		bottom: 0;
		left: var(--first);
		overflow: hidden auto;
		background: var(--ground);
		border-right: 1px solid var(--rule);
		font-size: 0.8rem;
		/* A sideways drag closes it, so it is the page's to read. */
		touch-action: pan-y;
	}

	/* The time's over the dur's, each toward the clock as its button is. */
	.options {
		width: 8.2rem;
		min-height: 100%;
		box-sizing: border-box;
		display: grid;
		grid-template-rows: 1fr 1fr;
		gap: 0.8rem;
		padding: 0.4rem;
	}

	.opts {
		display: flex;
		flex-direction: column;
		gap: 0.4rem;
	}

	.opts.time {
		align-self: end;
	}

	.opts.dur {
		align-self: start;
	}

	/* Its own column only columned: otherwise `-t`, the buttons, then `-d`. */
	.typed {
		display: contents;
	}

	.opts > .pair {
		order: 1;
	}

	.dated {
		order: 2;
		position: relative;
		display: flex;
	}

	.dated > :first-child {
		flex: 1;
	}

	/* The browser's own date picker, opened by the `date` button or its pill, and anchored under them. */
	.dated input[type='date'] {
		position: absolute;
		inset: 0;
		width: 100%;
		height: 100%;
		padding: 0;
		border: none;
		opacity: 0;
		pointer-events: none;
	}

	/* The bar's pills, at this section's size: a slot tall, their text the buttons'. */
	.more {
		--input-font: 1em;
	}

	.more :global(.pill) {
		box-sizing: border-box;
		min-height: 24px;
		justify-content: space-between;
	}

	.more :global(.pill > button) {
		align-self: stretch;
	}

	/*
	 * Columned, inside the section and cut to its width: the buttons the
	 * second column and what is typed the third, the time's over the dur's.
	 */
	.columned .more {
		border: none;
		overflow: hidden;
	}

	.right.columned .more {
		display: flex;
		justify-content: flex-end;
	}

	/*
	 * Row for row with the column's buttons (da-m4w0s, vividn, 2026-12-04:
	 * «when fully open, align the extra buttons with the existing buttons in
	 * the small open of the time section»): as tall as the column, apart by
	 * the clock's band as its halves are, and scrolled with it where the
	 * section is shorter.
	 */
	.columned .more {
		display: flex;
		align-items: center;
		font-size: 0.75rem;
	}

	.columned .options {
		flex: none;
		width: max-content;
		height: max(100%, var(--column));
		column-gap: 8px;
		row-gap: 56px;
		padding: 2px 6px;
		translate: 0 calc(-1 * var(--shift));
	}

	.columned .opts {
		display: contents;
	}

	.columned .more :is(.typed, .pair) {
		display: flex;
		flex-direction: column;
		align-items: stretch;
		gap: 3px;
	}

	.columned :is(.typed, .pair) {
		grid-column: 2;
	}

	/* The row by the clock as tall as the handle beside it, which a long time wraps: the rows past it stay the column's. */
	.columned .opts.time > * > :last-child {
		min-height: var(--handle-t);
	}

	.columned .opts.dur > * > :first-child {
		min-height: var(--handle-d);
	}

	/* What the date slot holds fills it, as the other slots' buttons do. */
	.columned .more .dated {
		align-items: stretch;
	}

	/* Each one slot of the column's: 24px, a button or a pill alike. */
	.columned :is(.typed, .pair) > * {
		box-sizing: border-box;
		min-height: 24px;
		display: flex;
		align-items: center;
		justify-content: center;
	}

	.columned .pair,
	.right.columned .typed {
		grid-column: 1;
	}

	.right.columned .pair {
		grid-column: 2;
	}

	.columned .opts.time > * {
		grid-row: 1;
		align-self: end;
	}

	.columned .opts.dur > * {
		grid-row: 2;
		align-self: start;
	}

	/* Narrow enough for three columns on a phone's collect tab. */
	.columned .more input {
		width: 4.6rem;
		height: 24px;
		box-sizing: border-box;
		flex: none;
	}


	/* A row: the time's options on one line, the dur's on the next. */
	.row .options {
		width: max-content;
		grid-template-rows: auto auto;
		align-content: center;
		gap: 2px;
		padding: 0 0.4rem;
	}

	.row .opts {
		flex-direction: row;
		align-items: center;
		align-self: auto;
	}

	.row .more input {
		width: 5rem;
		flex: none;
	}

	.right .more {
		left: auto;
		right: var(--first);
		border-right: none;
		border-left: 1px solid var(--rule);
	}

	.more label {
		display: flex;
		align-items: center;
		gap: 0.3rem;
	}

	/* In the page's colors, as the rest of collect is (vividn, 11-06: «really jarringly off, lots of white»). */
	.more input {
		background: var(--raised);
		color: var(--ink);
		border: 1px solid var(--rule);
		color-scheme: dark;
	}

	.more input {
		min-width: 0;
		flex: 1;
		font: inherit;
		border-radius: 0.3rem;
		padding: 0.15rem 0.3rem;
	}

	.more input::placeholder {
		color: var(--quiet);
	}

	.more input:focus {
		outline: 1px solid var(--accent);
		outline-offset: -1px;
	}

	.more input[aria-invalid] {
		outline: 1px solid var(--warn);
	}

	.more .pair {
		display: flex;
		gap: 0.4rem;
	}

	/* Drawn as the column's buttons are (vividn, 2026-12-04: «consistent look and button/pill sizes are important here»). */
	.more :is(.typed, .pair, .dated) > button {
		background: none;
		color: var(--ink);
		border: 1px solid var(--rule);
		border-radius: 999px;
		padding: 0.12rem 0.4rem;
		white-space: nowrap;
	}

	/* Off, with nothing to clear or the widget disabled: the page's faintest ink. */
	.more :is(.typed, .pair, .dated) > button:disabled {
		color: var(--quiet);
		cursor: default;
	}

	.more .pair button.on {
		border-color: var(--accent);
		color: var(--ink-bright);
	}
</style>
