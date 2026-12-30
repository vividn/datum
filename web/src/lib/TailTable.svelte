<!--
	`datum tail` as a real table.

	The one pane whose content is a grid, not a block. On a terminal datum
	draws its table by padding every cell to a column width it measured
	against `$COLUMNS`; a browser has no column count, and a pane showing
	that padded text scrolled sideways over spaces while its own columns
	sat unused (da-6ec2).

	So the geometry — and only the geometry — moves to the browser. The
	cells come from `datum tail --json`'s `columns`, which is
	`table_columns_with` in crates/datum-commands/src/render/mod.rs — the
	same cell-building `format_table_with` pads: the same columns in the
	same order, the same `_n` ordinals, the same colours, each cell painted
	with the CLI's own ANSI and rendered through `ansiSpans` exactly as a
	line of the CLI widget's output is. Nothing about what a cell SAYS is decided here.
	The header words are the CLI's too, always whole: the CLI's `f` and `s`
	shrinks save a terminal's columns, which a pane does not count (da-qrc6).

	Newest at the bottom, as `datum tail` prints.

	How many rows, and which, is `tail -w`'s answer (da-lan0): the pane's
	height decides the count — `n = ⌊(box − header) / row⌋`, exactly what
	fits and nothing else (da-qrc6, overriding da-zfkx's floor of ten), so
	a taller pane shows more of the past, a short one fewer, and no gap at
	rest; a box too short for one row shows the header alone. The listing
	is `tail -n <n + a page>`: the screen, and a page above it already
	held, so the first scroll up moves at once (da-gtk48, vividn: "tail
	should already have more loaded from the very beginning and then
	scrolling should feel completely natural"). The header is pinned
	(a sticky `thead`) as `tail -w` pins it, so it is there at every scroll
	position. Scrolling up asks for the page above it long before the
	reader gets there — while all but a screen of the last page is still
	above them — and asks for several screens at once (da-j6frl, vividn: "rows should load long before you get
	to them"), `tail -n <size> --above <oldest shown>` (the CLI's own bound,
	that row's place in the listing, so two rows at one instant page in
	like any others, da-mhcla), prepended with the reader's
	place kept. The reader scrolls on
	through what is held while it is in flight. A write lands as the epoch bump does
	today: pinned at the bottom the newest page simply replaces the screen;
	scrolled up, the place is kept and a quiet `↓ new` at the foot says
	something landed below. A page the reader pulled in is scrolled up
	until they come back to the bottom, even where it leaves their row at
	the live end (da-nkkjb). The table holds at most `CAP` rows — past it,
	the far end goes, and the newest rows with it: scrolling down pages them
	back in as it does under a jump, and `↓ new`, shown whenever the live end
	is not held, brings it back in one press (da-r88ur).

	Two things it does NOT decide: the rows (every one is the CLI's), and
	the row height. That is measured off a hidden one-line probe table in
	the pane's own font, so the count is right before the first listing is
	asked for and the table's own height never feeds back into it (a
	ResizeObserver on the table would). A row whose state wraps is taller
	than one line, so a pane full of long states overflows and scrolls —
	never a gap.

	A FIELD PILL on the bar narrows the listing to that field (da-8810n,
	vividn: "tail widget too") — `tail <field>`, its own first positional, and
	the rows on screen are dropped when it changes, because they are another
	field's. Its STATE PILL narrows it to the entries in that state, an
	array to those in any of its states (`--state`, da-w48r3).

	And the columns, when the pane is too narrow for all of them: `hid`
	goes first, then `_n` (da-kk0d) — the two a row is also reached by
	(a tap on it), and the two that broke `field` and `state` mid-word on
	a phone. Too narrow is measured, not written down: a second hidden
	probe draws the screen's rows at their narrowest with words whole, and
	the widest set of columns whose widths the box holds is the one drawn.
	The probe draws every column whichever are shown, so what it says never
	depends on the decision; and only the screen's rows, as the listing
	last replaced it, so a page landing never takes a column away
	(da-gtk48: an older row too wide for the box took `hid` mid-scroll).

	The columns' WIDTHS are the rows on screen's too, and only theirs
	(da-kg026, vividn: «the tail widget should resize it's columns a bit
	more aggresively depending on what's visible not what is loaded. right
	now there is a large wasted space on the tail almost always visible
	because entries 100 lines up start having hid and day markers»): read off
	the same probe, each column at what the screen needs, the state column
	the rest. They are held (`hold`) while rows land and while the reader
	scrolls, and measured again from the rows in the body's view once the
	scroll settles (`settle`) — a row far above never widens anything until
	it is scrolled to, and a settle only narrows or widens, never drops a
	column. The scroll a settle makes putting the place back settles nothing
	again: it may move a row in or out of view, and sizing by that would
	swing between two widths at rest (da-9v4kx).

	And no word is broken across lines (da-kg026, vividn: «my "environment"
	field is almost always with an awkward line break in it: "environmen /
	t" that looks bad. prefer truncation if there is not enough space on one
	line»). A field's name, like the ref and the time, is one line, cut with
	an ellipsis where its column is short, its whole text on hover; where the
	box cannot hold every column at what the screen needs, the field's column
	gives way first, down to its header word. A state wraps between its
	words, and a word too long for its cell is cut the same way.

	And it FOLLOWS THE SELECTION (da-lqz3j, vividn: "if you have a piece of
	data selected, the tail should jump to that piece of data to show
	surrounding data, similarly, if you select a time, the tail should jump
	to that time, show a white dotted line where the selected time is in the
	data. if you select a range of times, then only show the data that
	appears within that range in the tail"). An entry or an instant not held
	is listed around — a page above it (`tail --above` / `-t`) and a page
	below (`head --below`) — and scrolled to the middle of the pane; one held
	is scrolled to only when it is off screen, so a tap on a row moves
	nothing. The instant is a white dotted line over the first row after it.
	Below a listing that does not reach the live end, scrolling down pages
	in the rows under it as scrolling up does those above. A range is a
	filter like the field pill's, `--since` and `-t`. Cleared, a tail the
	selection moved goes back to the live end.

	And when its body changes HEIGHT — the keyboard opening, a pane resized
	(da-vcdil, vividn: «if it's at "now", it should generally keep now
	visible … if there is a selected time visible … it should resize around
	the selected time») — a body at the end stays at the end, the selected
	time's line on screen stays at the same share of the body's height, and
	otherwise the row in the middle stays in the middle (`resized`).

	Down its right edge, under the pane's maximize, a column of four buttons
	(da_1xef1n3k, da_kxl8p21r, vividn), an off one struck through and none lit:
	the FILTER, whether the field pill (and its state pill) narrows it, which
	with no pill opens the fields to pick one; the TARGET, whether the
	selection moves it (an entry, an instant, a range); the time it lists by,
	«at» (`hybrid`), modify or create (`-m`), whose stamp the time column
	shows, each tap the next; and NOW, yellow with an arrow toward now while
	now is off the screen, inverted and disabled at it. The first three are the
	pane's setting, said with `onchange`. With entries selected, their commands
	(#lib/entryActs.ts) take the four's place. The column is what keeps the
	maximize off the table, so the header is the body's top line.
-->
<script lang="ts">
	import { onDestroy, tick, untrack } from 'svelte';
	import { prefersReducedMotion } from 'svelte/motion';
	import { ansiSpans, type AnsiSpan } from './ansi.js';
	import AnsiText from './AnsiText.svelte';
	import StateCell from './StateCell.svelte';
	import EntrySheet from './EntrySheet.svelte';
	import { entryActs } from './entryActs.js';
	import { fieldPill, select, selected, selectHeld, setFieldPill, statePill } from './bar.js';
	import { fields, gone } from './layout/engine.js';
	import { knowReadOnly, readOnly } from './readonly.js';
	import { act } from './act.js';
	import { ICONS } from './layout/icons.js';
	import { cursor, reach, timeArg, type Cursor } from './cursor.js';
	import { now } from './clock.js';
	import { HOLD_MS, swallowTail } from './hold.js';
	import { pressTraveled } from './inspect.js';
	import { isSelected, same } from './selection.js';
	import { carried } from './layout/Stale.svelte';
	import { tapped } from './tap.js';
	import type { PaneBox } from './panes.js';
	import { runKey } from './run.js';
	import { TAIL_METRICS, tailListing, type TailColumn, type TailRow } from './tail.js';

	interface Props {
		/** Any change re-reads the listing. The pane bumps it after each run. */
		epoch?: number;
		/** Shown when the listing is empty. */
		empty?: string;
		/** The pane's content box, once measured (`CliPane.svelte`'s `box`). */
		box?: PaneBox | null;
		/** The pane's scrolling body: where the reader is, and what is pinned. */
		scroller?: HTMLElement | undefined;
		/** The field pill narrows the listing (da_1xef1n3k). */
		filter?: boolean;
		/** The selection moves the listing. */
		follow?: boolean;
		/** The time it lists by: `at` (hybrid), `modify` or `create`. */
		metric?: string;
		/** A button pressed: the settings it moved. */
		onchange?: (moved: Record<string, unknown>) => void;
	}

	let {
		epoch = 0,
		empty = '',
		box = null,
		scroller = undefined,
		filter = true,
		follow: following = true,
		metric = 'at',
		onchange = undefined
	}: Props = $props();

	/** Most rows the table holds. Past it, the rows paged in replace the far end. */
	const CAP = 300;
	/** Most rows of a page drawn in one task. */
	const DRAW = 25;

	/**
	 * Rows the page above asks for, with `n` on screen: four screens, at
	 * least 100. A page costs about the same whatever its size (a second
	 * at five years, da-j6frl), so a bigger one brings rows faster than a
	 * steady scroll uses them. It is asked for once the reader has scrolled
	 * a screen up from where the last one landed — all but a screen of a
	 * page still above them — and never so big that the cap would cut the
	 * reader's own screen when it lands: the page, the lead above the
	 * reader (a page less a screen) and their screen are two pages, which
	 * fit in `CAP` with a screen to spare. A pane so tall that a page is
	 * only a screen has no lead, and asks at the top as it did.
	 */
	const pageSize = (n: number) => Math.max(n, Math.min(Math.max(100, 4 * n), Math.floor((CAP - n) / 2)));

	/** One row as laid out: the CLI's cells by column key, and the row itself. */
	interface Shown {
		hid: string;
		time: string | null;
		cells: Record<string, string>;
		/** The cells painted, once: the same spans are not painted again (da-j6frl). */
		spans: Record<string, AnsiSpan[]>;
		/** What `tail --json` said: the `state` cell is drawn from it (da-fknn8). */
		row: TailRow;
	}

	/** The CLI's column order, for a table merged from more than one listing. */
	const STOCK = ['ref', 'tz', 'time', 'field', 'state', 'dur'];
	const rank = (key: string) => (STOCK.includes(key) ? STOCK.indexOf(key) : STOCK.length);
	/** The columns a narrow pane gives up, in the order it gives them up. */
	const SACRIFICE = ['ref'];
	/** The columns that give way first where the box is short (da-kg026), in order: the field, then the time, then any other. */
	const GIVES = ['field', 'time'];
	const gives = (key: string) => (GIVES.includes(key) ? GIVES.indexOf(key) : GIVES.length);

	/** The columns the listings held came with (`adopt`). */
	let adopted: string[] = $state([]);
	let headers: Record<string, string> = $state({});
	/** Oldest first, newest at the bottom. */
	let rows = $state.raw<Shown[]>([]);
	/** The columns adopted, and `tz` where a merge left a row off the header's offset that its own listing's header had. */
	const keys = $derived(
		[...adopted, ...(!adopted.includes('tz') && rows.some(offHeader) ? ['tz'] : [])].sort((a, b) => rank(a) - rank(b))
	);
	/** The rows of the screen as last replaced: what the width probe decides the columns by (da-gtk48). */
	let probed = $state.raw<Shown[]>([]);
	/** The columns' widths, held while rows arrive, and the box width they were measured in; null lays them out afresh. */
	let widths = $state.raw<Record<string, number> | null>(null);
	let widthsIn = $state(0);
	let error = $state('');
	/** How many reads have been started, and the newest one on screen. */
	let started = 0;
	let shown = $state(-1);

	let thead: HTMLTableSectionElement | undefined = $state();
	let tbody: HTMLTableSectionElement | undefined = $state();
	/** The probe: a header row and a one-line row, hidden, to measure by. */
	let probeHead: HTMLTableSectionElement | undefined = $state();
	let probeRows: HTMLTableSectionElement | undefined = $state();
	/** The width probe: every column, every held row, words whole. */
	let probeWide: HTMLDivElement | undefined = $state();
	/** How many of `SACRIFICE` are not drawn; and the fewest the box and epoch allow. */
	let dropped = $state(0);
	let least = $state(0);
	const cols = $derived(keys.filter((key) => !SACRIFICE.slice(0, dropped).includes(key)));
	/** Where the widget itself last scrolled to: the event that reports it is not the reader's. */
	let own: number | null = null;
	/** Where a settle put the place back: the event that reports it settles nothing again. */
	let quiet: number | null = null;
	/** Where the body was at its last scroll event, or where the widget has put it since: below it now is the reader going up. */
	let last = 0;

	/**
	 * The field the listing is narrowed to — the bar's field pill (da-8810n)
	 * — or null for every field. Read inside `refresh` and `page`, so both
	 * the screen and the pages above it are of the same field.
	 */
	let field: string | null = null;
	/** The bar's state pill (da-w48r3), which narrows the listing to the entries in it. */
	let inState: string | null = null;
	/** The range selected (da-lqz3j), which narrows the listing as the field does. */
	let range: { since: string; until?: string } | null = null;
	/** The time listed by, as `-m` says it; null for `hybrid`. */
	let by: 'modify' | 'create' | null = null;
	/** Every listing's bounds: the field, its state, the range and the metric. */
	const bounds = () => ({
		...(field ? { field } : {}),
		...(inState !== null ? { state: inState } : {}),
		...range,
		...(by ? { metric: by } : {})
	});
	/** The newest row held is the listing's newest: false below a jump, until paging down reaches it. */
	let live = $state(true);
	/** The selection moved the tail, so clearing it gives the live end back. */
	let jumped = false;
	/** What the tail last followed: a hid, `@<ms>` for an instant, or '' for nothing. */
	let followed = '';

	/** The page above came back with nothing new: the listing's beginning. */
	let exhausted = $state(false);
	/** Bumped whenever the screen is replaced, so a page in flight for the old one is dropped. */
	let generation = 0;
	/** A page is in flight or still drawing (`page`); the rows are `aria-busy`. */
	let paging = $state(false);
	/** The generation whose page above a landing is still drawing (`refresh`); no page is asked over it, and the rows are `aria-busy`. */
	let laying = $state(-1);
	/**
	 * The reader asked for the past: a page is in flight or landed, and
	 * the screen is scrolled up until they come back down to the bottom
	 * (da-nkkjb). Not `nearBottom()`: a screen that fitted its box exactly
	 * keeps the reader's row at the live end after a page, and a refresh
	 * reading that as pinned replaced the page they had just asked for.
	 */
	let away = false;
	/** Room a kept place needed past the slack, until the screen is replaced. */
	let extra = $state(0);

	/**
	 * The count the screen, as drawn, settled on, when the probe's is not
	 * it: a narrow pane wraps the header's words and the cells that may
	 * break, and a wrapped line is a line the one-line probe did not count.
	 * Which rows are shown decides the columns, and so what wraps, so the
	 * count is found by drawing: `fits`, the most rows drawn that all fit,
	 * and `over`, the fewest that did not, close in on it, so it cannot
	 * swing between two. Tried afresh from the probe's count when the box
	 * or the epoch changes. And the room the last fresh screen left under
	 * its rows — kept across an epoch, since that screen is still shown.
	 */
	const unsettled = { n: null as number | null, fits: 0, over: Infinity };
	let drawn = $state.raw({ box: null as PaneBox | null, epoch: -1, ...unsettled });
	$effect.pre(() => {
		if (box !== drawn.box) {
			drawn = { box, epoch, ...unsettled };
			least = 0;
		}
	});
	$effect.pre(() => {
		if (epoch !== drawn.epoch) {
			drawn = { ...drawn, epoch, ...unsettled };
			least = 0;
		}
	});

	/** The count the box holds. Null until measured, or while the pane is hidden. */
	const fit = $derived(measure(box, probeHead, probeRows));
	const n = $derived(fit ? (drawn.n ?? fit.n) : null);
	/**
	 * A row's place in the listing, the CLI's order: by time — a timeless
	 * row's is the stamp it was created at (da-2vgj1) — then by slug.
	 */
	const at = (row: Shown) => (row.time === null ? -Infinity : Date.parse(row.time));
	const above = (a: Shown, b: Shown) => at(a) < at(b) || (at(a) === at(b) && a.row.slug < b.row.slug);
	const nearBottom = () =>
		!scroller || scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight <= 2;
	const visible = $derived(n === 0 ? [] : rows);
	/** The row the selected instant's line is over (da-lqz3j); past the last, under it; -1 for none. */
	const line = $derived($cursor && !$cursor.span ? lineOver(visible, +$cursor.at, exhausted, live) : -1);
	/** The row now's yellow line is over (da-cizxo); past the last, under it; -1 when now is not among the rows held. */
	const nowAt = $derived(lineOver(visible, +$now, exhausted, live));
	$effect(() => {
		void nowAt;
		void visible;
		void height;
		void slack;
		void $selected;
		untrack(see);
	});

	/**
	 * Where the body rests by default, at height `h` (da-cizxo, vividn: «if
	 * there are entries in the future, show up to 3 future entries and then
	 * 2.5 entries if there are more than 3»): now's line with the rows after
	 * it under it, at the bottom while they are three or fewer, and with
	 * more, the third cut through its middle, so the rest are plainly there
	 * to scroll to — the past above. Never so far down that the line goes
	 * under the header. Null when now is not among the rows held.
	 */
	function homeTop(h: number): number | null {
		const trs = tbody?.rows;
		if (!scroller || !trs?.length || nowAt < 0) return null;
		// Where the body's scrolled content starts, on screen.
		const base = scroller.getBoundingClientRect().top + scroller.clientTop - scroller.scrollTop;
		const y = nowY(trs) - base;
		const third = trs.length - nowAt > 3 ? trs[nowAt + 2].getBoundingClientRect() : null;
		const end = third ? (third.top + third.bottom) / 2 - base : scroller.scrollHeight;
		return Math.max(0, Math.min(end - h, y - covered(), scroller.scrollHeight - h));
	}

	/**
	 * How far down the body's view the header covers: the strip the pane's
	 * title lies over (`--under-top`, the body's padding, which the sticky
	 * header stands under, da-ly53l) and the header.
	 */
	const covered = () =>
		scroller && thead ? thead.getBoundingClientRect().bottom - scroller.getBoundingClientRect().top - scroller.clientTop : 0;

	/** Now's line on screen: the top of the row it is over, or the bottom of the last. Only while `nowAt >= 0`, as both callers check. */
	const nowY = (trs: HTMLCollectionOf<HTMLTableRowElement>) =>
		nowAt < trs.length ? trs[nowAt].getBoundingClientRect().top : trs[trs.length - 1].getBoundingClientRect().bottom;

	/** To the default view; false when now is not among the rows held. */
	function home(): boolean {
		const top = scroller ? homeTop(scroller.clientHeight) : null;
		if (top !== null) scrollTo(top);
		return top !== null;
	}

	/** At the default view: where a write replaces the screen, as at the bottom it did. */
	function atHome(): boolean {
		const top = scroller ? homeTop(scroller.clientHeight) : null;
		return !scroller || (top !== null && Math.abs(scroller.scrollTop - top) <= 2);
	}

	let tools: HTMLDivElement | undefined = $state();
	/** Which way now's line is from the reader's view, '' while it is in it: the now button's arrow. */
	let nowOff = $state<'' | '↑' | '↓'>('');
	/** Now's line, down from the button column's top, where it meets the now button at the column's foot; null where it is over it. */
	let join = $state<number | null>(null);
	/** The room over rows too few to fill the body: they stand at its bottom (vividn, 2026-12-24). */
	let slack = $state(0);

	function see(): void {
		nowOff = off();
		const trs = tbody?.rows;
		const col = tools?.firstElementChild?.getBoundingClientRect();
		if (!scroller || !trs?.length || !thead || !col) return void ([slack, join] = [0, null]);
		const held = trs[trs.length - 1].getBoundingClientRect().bottom - trs[0].getBoundingClientRect().top;
		slack = Math.max(0, Math.floor(scroller.clientHeight - thead.getBoundingClientRect().height - held));
		const home = tools?.querySelector('.home')?.getBoundingClientRect();
		const y = nowAt < 0 || nowOff ? -Infinity : nowY(trs) - (nowAt === trs.length ? 1 : 0);
		join = home && y >= home.top ? y - col.top : null;
	}

	function off(): '' | '↑' | '↓' {
		const trs = tbody?.rows;
		if (!scroller || !trs?.length || !visible.length) return '';
		// Now is not among the rows held: every row held is after it and the
		// older ones are not held, or every one is before it and the newer not.
		if (nowAt < 0) return at(visible[0]) > +$now ? '↑' : '↓';
		const y = nowY(trs);
		const top = scroller.getBoundingClientRect().top + scroller.clientTop;
		return y < top + covered() - 1 ? '↑' : y > top + scroller.clientHeight + 1 ? '↓' : '';
	}
	/**
	 * The last listing asked for, and what it asked with. A resize that
	 * leaves the count alone asks the same `tail -n`, whose answer only an
	 * epoch or a field can change: it reuses this one, in flight or landed,
	 * rather than re-run it — 1.3 s in the one queue on five years of data
	 * (da-4glsf).
	 */
	let asked: { with: string; listing: ReturnType<typeof tailListing> } | null = null;
	/** This table in the worker's queue: its newer listing drops its older, unstarted one. */
	const key = runKey();

	/** A scroll comes to rest this long after its last event, unless a finger is still down. */
	const SETTLE_MS = 150;
	let settling: ReturnType<typeof setTimeout> | undefined;
	let touching = false;
	const later = () => {
		clearTimeout(settling);
		settling = setTimeout(settle, SETTLE_MS);
	};

	// A box that holds no row still asks for one: its columns are the
	// header. A new box lays the listing out again at the same count: its
	// width rewraps — but asks the CLI only if the count changed (da-4glsf).
	$effect.pre(() => {
		const count = n, at = epoch;
		if (count !== null && box) untrack(() => void refresh(Math.max(1, count), at));
	});

	/** Where `t` falls among `shown`, or -1 when it is past an end that is not the listing's. */
	function lineOver(shown: Shown[], t: number, first: boolean, last: boolean): number {
		const k = shown.filter((row) => at(row) <= t).length;
		return (k === 0 && !first) || (k === shown.length && !last) ? -1 : k;
	}

	/**
	 * A new field or state is a new listing: the rows held are another's, so
	 * they go, and the next `refresh` takes the pinned branch and asks
	 * afresh. The counts that were settled against the old rows go with
	 * them — a narrowed listing wraps differently and is measured again.
	 */
	$effect.pre(() => {
		const next = filter ? $fieldPill : null, held = filter ? $statePill : null;
		const within = following ? rangeOf($cursor) : null;
		const order = metric === 'modify' || metric === 'create' ? metric : null;
		untrack(() => narrow(next, held, within, order));
	});

	/**
	 * A selection with a length, as the CLI's bounds: dated, so `--since`
	 * never reads a clock time as a duration ago, and open at the top when
	 * it ends at now, so what is logged meanwhile is in it. One `ahead` runs from it.
	 */
	function rangeOf(c: Cursor | null): typeof range {
		if (!c?.span) return null;
		const dated = (at: Date) => timeArg(at, new Date(0));
		const far = +c.at + reach(c);
		return { since: dated(new Date(Math.min(+c.at, far))), ...(c.rel === 0 && !c.ahead ? {} : { until: dated(new Date(Math.max(+c.at, far))) }) };
	}

	function narrow(next: string | null, held: string | null, within: typeof range, order: typeof by): void {
		if (next === field && held === inState && order === by && JSON.stringify(within) === JSON.stringify(range)) return;
		by = order;
		field = next;
		inState = held;
		range = within;
		live = true;
		jumped = false;
		rows = [];
		probed = [];
		exhausted = false;
		away = false;
		extra = 0;
		least = 0;
		generation++;
		drawn = { box, epoch, ...unsettled };
		if (n !== null) void refresh(Math.max(1, n), epoch, true);
	}

	/**
	 * How many rows `box` holds: the header row, then rows of the one-line
	 * row's height — all alike, since no border is shared between the
	 * header and the first (the rule under the header is a shadow, so it
	 * stays pinned with it). What is left under them is not drawn: the
	 * listing holds a page above the screen, so at rest the last row ends
	 * at the body's bottom edge and the oldest on screen is cut at the
	 * header (da-cizxo, vividn: «there is an extra line of space at the
	 * bottom of the tail widget. let's remove it»).
	 *
	 * A box no taller than the header — the observer's first report, before
	 * layout, or a pane on a tab not shown — is not a size: nothing is asked
	 * for until a real one arrives.
	 */
	function measure(
		box: PaneBox | null,
		head: HTMLTableSectionElement | undefined,
		rows: HTMLTableSectionElement | undefined
	): { n: number; row: number } | null {
		if (!box || !head || !rows) return null;
		const headPx = head.getBoundingClientRect().height;
		const row = rows.getBoundingClientRect().height;
		if (row <= 0 || box.height <= headPx) return null;
		const n = Math.floor((box.height - headPx) / row);
		return { n, row };
	}

	/**
	 * Measure a fresh screen of `asked` rows as drawn: how many fit under
	 * the header, newest up. Fewer than are shown, and the count comes
	 * down to them; all of them with a line's room to spare, and it goes
	 * up by what the room holds — never past a count that did not fit.
	 */
	function redraw(of: number, asked: number): void {
		if (!box || !fit || !thead || !tbody || of !== drawn.epoch) return;
		// The screen is the newest `asked`; the rows above it are history.
		const shown = Math.min(tbody.rows.length, asked);
		let room = box.height - thead.getBoundingClientRect().height;
		let fits = 0;
		for (const tr of [...tbody.rows].slice(-shown).reverse()) {
			const h = tr.getBoundingClientRect().height;
			if (h > room + 0.5) break;
			room -= h;
			fits++;
		}
		let { n, over } = drawn;
		if (fits < shown) {
			over = Math.min(over, shown);
			n = Math.max(drawn.fits, fits);
		} else if (shown === asked) {
			// Every row the log had to give is here: room for more is more.
			n = Math.max(shown, Math.min(over - 1, shown + Math.floor(room / fit.row)));
		}
		const most = fits === shown ? Math.max(drawn.fits, shown) : drawn.fits;
		drawn = { ...drawn, n, over, fits: most };
	}

	/**
	 * Decide the columns from the width probe, as drawn: the fewest of
	 * `SACRIFICE` given up for the rest to fit the box — and, while the
	 * box and the epoch stand, never fewer than already were, so paging in
	 * or asking for more rows cannot bring a column back to crowd them. A
	 * change forgets the counts that did not fit: the rows rewrap.
	 */
	async function decide(): Promise<void> {
		await tick();
		const cells = probeWide?.firstElementChild?.children;
		if (!box || !cells?.length) return;
		const width: Record<string, number> = {};
		const pad: Record<string, number> = {};
		for (const cell of cells) {
			const key = (cell as HTMLElement).dataset.key ?? '';
			width[key] = cell.getBoundingClientRect().width;
			pad[key] = parseFloat(getComputedStyle(cell).paddingRight);
		}
		// A probe not laid out — the pane on a tab not shown — measures nothing.
		if (Object.values(width).some((w) => w <= 0)) return;
		// The last column drawn has no right padding; in the probe it may not be last.
		const needs = (set: string[]) =>
			set.reduce((sum, key) => sum + width[key], 0) - (set.length ? pad[set[set.length - 1]] : 0);
		let fits = least;
		while (fits < SACRIFICE.length) {
			const set = keys.filter((key) => !SACRIFICE.slice(0, fits).includes(key));
			if (needs(set) <= box.width + 0.5) break;
			fits++;
		}
		least = fits;
		if (fits === dropped) return;
		dropped = fits;
		drawn = { ...drawn, fits: 0, over: Infinity };
		await tick();
	}

	/**
	 * Lay the columns out at what the width probe's rows — the screen's —
	 * need, and hold them there, so rows landing above the reader lay out in
	 * them and no column moves under them (da-gtk48). Measured `again` when
	 * the screen is replaced or the scroll settles (da-kg026), and when the
	 * box's width changed. Each column but the state is as wide as its
	 * widest cell on screen, words whole; the state takes the rest, and is
	 * owed its longest word, up to a third of the box. Where the box cannot
	 * pay that, the field gives way first, then the time, then the rest,
	 * each down to its header word: their words are cut, never broken.
	 */
	async function hold(again: boolean): Promise<void> {
		if (!again && widths && box?.width === widthsIn) return;
		await tick();
		const cells = probeWide?.firstElementChild?.children;
		if (!box || !cells?.length) return;
		const need: Record<string, number> = {};
		const floor: Record<string, number> = {};
		for (const cell of cells as HTMLCollectionOf<HTMLElement>) {
			const key = cell.dataset.key ?? '';
			const words = document.createRange();
			words.selectNodeContents(cell);
			// Whole pixels: a cell clipped at a fraction shifts the row's dotted marks inside it (da-c3oqn).
			need[key] = Math.ceil(cell.getBoundingClientRect().width);
			const style = getComputedStyle(cell);
			floor[key] = words.getBoundingClientRect().width + parseFloat(style.paddingLeft) + parseFloat(style.paddingRight);
		}
		// A probe not laid out — the pane on a tab not shown — measures nothing.
		if (Object.values(need).some((w) => w <= 0)) return;
		const owed = cols.includes('state') ? Math.min(need.state, box.width / 3) : 0;
		let over = cols.reduce((sum, key) => sum + (key === 'state' ? owed : need[key]), 0) - box.width;
		const yields = cols.filter((key) => key !== 'state').sort((a, b) => gives(a) - gives(b));
		for (const key of yields) {
			if (over <= 0) break;
			const cut = Math.min(over, Math.max(0, need[key] - floor[key]));
			need[key] -= cut;
			over -= cut;
		}
		widths = need;
		widthsIn = box.width;
		await tick();
	}

	/** The rows in the body's view, under the header: what the columns are sized by (da-kg026). */
	function onScreen(): Shown[] {
		const trs = tbody?.rows;
		if (!scroller || !trs) return [];
		const r = scroller.getBoundingClientRect();
		const top = r.top + scroller.clientTop + covered();
		const bottom = r.top + scroller.clientTop + scroller.clientHeight;
		return visible.filter((_, i) => {
			const b = trs[i]?.getBoundingClientRect();
			return !!b && b.bottom > top + 0.5 && b.top < bottom - 0.5;
		});
	}

	/**
	 * The scroll has settled: the columns are sized again by the rows now on
	 * screen, the reader kept where they are. Not while rows are landing or
	 * a finger holds the body: their scroll events bring it back.
	 */
	async function settle(): Promise<void> {
		if (touching || paging || laying !== -1) return later();
		const seen = onScreen();
		if (!seen.length || (seen.length === probed.length && seen.every((row, i) => row === probed[i]))) return;
		hear();
		const homed = atHome(), a = anchor(), was = scroller?.scrollTop;
		probed = seen;
		await hold(true);
		if (homed) {
			await tick();
			home();
		} else await keep(a);
		// Putting the place back moves a row in or out of view, and sizing by
		// it again would swing between two widths for good (da-9v4kx). A
		// place that did not move raises no event to be quiet about.
		quiet = scroller?.scrollTop !== was ? own : null;
	}

	/**
	 * Scroll to `top` as the widget, not the reader: the event it raises is
	 * told apart by where it landed. And `last` is there from now, not from
	 * that event: a reader who scrolls on before the frame is out shares the
	 * one event with it, and up from where the widget put them is up
	 * (da-gaiko). `now ↓` / `now ↑` are read from the new place here, not
	 * at that event: rows drawn above before it was moved read the old place
	 * as now's line pushed off the bottom (da-g8g5r).
	 */
	function scrollTo(top: number): void {
		if (!scroller) return;
		scroller.scrollTop = top;
		own = last = scroller.scrollTop;
		see();
	}

	/** A cell a row has no listing's word for: `keys` is every listing's columns. */
	const BLANK = ansiSpans('');

	/** Whether the row's offset is not the one the header names, whichever listing the row came from (da_blhur6rg). */
	function offHeader(row: Shown): boolean {
		return !(headers.time ?? '').startsWith(row.cells.tz);
	}
	const spansOf = (row: Shown, key: string) => (key === 'tz' && !offHeader(row) ? BLANK : (row.spans[key] ?? BLANK));

	function toShown(table: { rows: TailRow[]; columns: TailColumn[] }): Shown[] {
		return table.rows.map((row, i) => {
			const cells = Object.fromEntries(table.columns.map((column) => [column.key, column.cells[i] ?? '']));
			cells.tz = row.tz_cell;
			const spans = Object.fromEntries(Object.entries(cells).map(([key, cell]) => [key, ansiSpans(cell)]));
			return { hid: row.hid, time: row.time, cells, spans, row };
		}).filter(stands);
	}

	/** Not taken away by the last write: a listing read before it still has the row. */
	function stands(row: Shown): boolean {
		return !isSelected($gone, row.hid);
	}

	/** How long the rows around a deleted one take to close over it. */
	const CLOSE_MS = 150;

	/**
	 * A deleted row goes with the echo that says so, and those around it close over it (da_s9g93cv5), vividn,
	 * 2026-12-29: «It should immediately disappear from tail (or have a very quick selection animation where the entries
	 * around it collapse it)». The cells move and not the rows, whose places the scroll is read from.
	 */
	$effect.pre(() => {
		if ($gone.length) untrack(() => void close());
	});
	async function close(): Promise<void> {
		const next = rows.filter(stands);
		if (!tbody || !scroller || next.length === rows.length) return;
		const { top, bottom, height } = scroller.getBoundingClientRect();
		const were = new Map([...tbody.rows].map((tr) => [tr.dataset.hid, tr.getBoundingClientRect().top]));
		const homed = atHome(), a = anchor((hid) => next.some((row) => row.hid === hid));
		rows = next;
		await tick();
		if (!homed || !home()) await keep(a);
		await tick();
		if (prefersReducedMotion.current || !tbody) return;
		for (const tr of tbody.rows) {
			const now = tr.getBoundingClientRect().top;
			const by = (were.get(tr.dataset.hid) ?? now) - now;
			if (by && now > top - height && now < bottom)
				for (const cell of tr.cells) cell.animate({ transform: [`translateY(${by}px)`, 'none'] }, { duration: CLOSE_MS, easing: 'ease-out' });
		}
	}

	/**
	 * Take a listing's columns on: new keys join, the time's header keeps
	 * the first offset it named until the screen is replaced, so a page in
	 * another zone relabels no row on screen (da_blhur6rg), and the CLI's shrink of a word (`f` for `field`, `s` for
	 * `state`, printed when no row is wide) is the whole word.
	 *
	 * There is no `action` column to skip any more (da-ftg8p): the CLI's
	 * own table stopped conjuring one for a TRACK document, for the reason
	 * this pane used to filter it out — a column that came and went with
	 * the row count made the count chase its own width (n rows show it, it
	 * takes six characters from the state column, the rows wrap taller,
	 * fewer fit, it leaves, round again). The declaration still reads as
	 * itself: its state cell is `ATTENDED`.
	 */
	function adopt(columns: TailColumn[], replace: boolean): void {
		if (replace) {
			adopted = [];
			headers = {};
		}
		for (const column of columns) {
			if ((headers[column.key] ?? column.key) === column.key)
				headers[column.key] = column.key.startsWith(column.header) ? column.key : column.header;
			if (!adopted.includes(column.key)) adopted.push(column.key);
		}
	}

	/** The first row on screen and where it is, to put it back there after a change. */
	function anchor(stays: (hid: string) => boolean = () => true): { hid: string; y: number } | null {
		if (!scroller || !tbody) return null;
		const top = scroller.getBoundingClientRect().top;
		for (const tr of tbody.rows) {
			const rect = tr.getBoundingClientRect();
			if (rect.bottom > top && stays(tr.dataset.hid ?? '')) return { hid: tr.dataset.hid ?? '', y: rect.top - top };
		}
		return null;
	}

	async function keep(a: ReturnType<typeof anchor>): Promise<void> {
		await tick();
		if (!a || !scroller || !tbody) return;
		const tr = tbody.querySelector<HTMLTableRowElement>(`tr[data-hid="${a.hid}"]`);
		if (!tr) return;
		const y = tr.getBoundingClientRect().top - scroller.getBoundingClientRect().top;
		const top = scroller.scrollTop + (y - a.y);
		// The slack is measured and the box floored, so a page above can
		// leave the scroller a pixel or two short of the place; lengthen
		// it, not clamp.
		const short = top - (scroller.scrollHeight - scroller.clientHeight);
		if (short > 0) {
			extra += Math.ceil(short);
			await tick();
		}
		scrollTo(top);
	}

	async function refresh(count: number, _epoch: number, force = false): Promise<void> {
		const started_at = ++started;
		const ask = JSON.stringify([count, _epoch, bounds()]);
		// The screen and a page above it (da-gtk48): the first scroll up moves at once.
		if (force || asked?.with !== ask)
			asked = { with: ask, listing: tailListing({ count: count + pageSize(count), ...bounds() }, key) };
		const mine = asked;
		let table: { rows: TailRow[]; columns: TailColumn[] };
		try {
			const listing = await mine.listing;
			// Dropped unrun for a newer listing, which draws.
			if (!listing) return;
			table = listing;
		} catch (e) {
			// A failed listing is asked for again, not remembered.
			if (asked === mine) asked = null;
			if (started_at < shown) return;
			shown = started_at;
			error = e instanceof Error ? e.message : String(e);
			return;
		}
		// Two refreshes can be in flight at once and finish out of order;
		// the loser must not paint the older listing over the newer one.
		// Last started wins, not last to return.
		if (started_at < shown) return;
		shown = started_at;
		error = '';
		// A write can land anywhere — older than the first row, too — so
		// the start of the log is known again only by asking: the next
		// pull at the top.
		const start = exhausted;
		exhausted = false;
		const page = toShown(table);
		if (force || rows.length === 0 || (!paging && !away && atHome())) {
			// Pinned: the screen is the CLI's newest page and nothing else.
			const of = ++generation;
			away = jumped = false;
			live = true;
			extra = 0;
			// The screen first, two rows over it so the oldest is cut at the
			// header as at rest, and the page above after the paint, as a page
			// scrolled to is (da-9f6ob): a hundred rows drawn and laid out at
			// once were most of the flush every write's or pill's listing
			// landed in. Whole where now's line is above the screen.
			const cut = page.length - count - 2;
			// The row the reader left at the top of the last visit's copy: the page drawn whole, and that row put back (da-hbq03).
			const left = scroller && carried(scroller)?.row;
			const back = left && page.some((row) => row.hid === left.hid) ? left : null;
			const older = !back && cut > 0 && at(page[cut]) <= +$now ? page.slice(0, cut) : [];
			rows = page.slice(older.length);
			// From here: a page asked above the screen meanwhile would be these rows, laid twice.
			if (older.length) laying = of;
			try {
				probed = page.slice(-count);
				adopt(table.columns, true);
				await decide();
				await hold(true);
				// The screen as drawn can change the room under it; pinned is
				// pinned under that room, not the one before it.
				redraw(_epoch, count);
				await tick();
				// More rows after now than the listing holds: the rows around now instead.
				if (nowAt < 0 && visible.length && at(visible[0]) > +$now) {
					if (!(await around(`@${+$now}`))) return;
					// Short of the live end, and still the default view.
					away = false;
					await tick();
				}
				if (back) return keep(back);
				if (!home() && scroller) scrollTo(scroller.scrollHeight);
				if (!older.length) return;
				await new Promise((resolve) => requestAnimationFrame(() => setTimeout(resolve)));
				await lay(older, false, () => of === generation && started_at === shown, true);
			} finally {
				// Every way out, a throw too: busy rows that never clear would hang a reader.
				if (laying === of) laying = -1;
			}
		} else {
			// Scrolled up: keep the place. The page is the truth for the
			// span it covers — a row of ours inside that span but not in
			// it was deleted or retimed — and what we hold above the span
			// stays. A page that does not reach down to our newest row
			// is not contiguous (more than a page landed, or the far end
			// was let go at the cap): leave the screen, the rows held
			// short of the live end, and `now ↓` says so.
			// The rows held around the screen, a page either side, are read
			// again too, and are the truth for the span they cover
			// (da_sy28q5fz): a write to a row in the past shows at once.
			// A page that came back short is the whole log: nothing held is kept
			// beside it, the oldest row too, which no read below it covers (da_o5zmcg4e).
			const of = generation;
			const size = pageSize(count);
			const whole = page.length < count + size;
			const ai = Math.max(0, rows.findIndex((row) => row.hid === anchor()?.hid));
			const lo = Math.max(start ? 0 : 1, ai - size);
			const want = Math.min(rows.length, ai + count + size) - lo;
			const screen = new Set(rows.slice(ai, ai + count).map((row) => row.hid));
			const from = lo > 0 ? rows[lo - 1] : null;
			const near =
				want > 0 && !whole
					? await tailListing({ count: want, head: true, ...(from ? { below: from.hid } : {}), ...bounds() }).catch(
							() => null
						)
					: null;
			if (of !== generation || started_at !== shown) return;
			let next = whole ? [] : rows;
			// Placed by the row it was asked below, not by its index: a page
			// above may have landed meanwhile. A row let go at the cap meanwhile leaves the answer unplaced.
			const cut = from ? next.findIndex((row) => row.hid === from.hid) + 1 : 0;
			if (near && cut >= (from ? 1 : 0)) {
				const got = toShown(near), inGot = new Set(got.map((row) => row.hid)), last = got.at(-1);
				const through = near.rows.length === want && last;
				next = [
					...next.slice(0, cut).filter((row) => !inGot.has(row.hid)),
					...got,
					...(through ? next.slice(cut).filter((row) => !inGot.has(row.hid) && above(last, row)) : [])
				];
				if (!through) live = true;
				adopt(near.columns, false);
			}
			const newest = next[next.length - 1];
			const first = page[0];
			if (first && (!newest || !above(newest, first))) {
				const inPage = new Set(page.map((row) => row.hid));
				next = [...next.filter((row) => !inPage.has(row.hid) && above(row, first)), ...page];
				// Past the cap, the end away from the screen goes.
				const seen = next.findIndex((row) => screen.has(row.hid));
				if (next.length > CAP && seen >= 0 && seen + count < CAP) [next, live] = [next.slice(0, CAP), false];
				else if (next.length > CAP) next = next.slice(next.length - CAP);
				adopt(table.columns, false);
			} else if (first) live = false;
			// The place is kept by a row still there: one deleted gives it to the row under it.
			const stays = new Set(next.map((row) => row.hid));
			hear();
			const a = anchor((hid) => stays.has(hid));
			rows = next;
			await decide();
			await hold(false);
			await keep(a);
			// What is on screen may be other rows now: the columns follow them, settled.
			later();
		}
	}

	/**
	 * The page above the oldest row on screen, prepended with the place
	 * kept — or, `down`, the page below the newest, under a listing that
	 * does not reach the live end (da-lqz3j).
	 */
	async function page(down = false): Promise<void> {
		if (paging || laying === generation || (down ? live : exhausted) || !n || rows.length === 0) return;
		paging = true;
		const of = generation;
		const size = pageSize(n);
		try {
			const table = await tailListing({
				count: size,
				...(down ? { head: true, below: rows[rows.length - 1].hid } : { above: rows[0].hid }),
				...bounds()
			});
			if (of !== generation) return;
			if (down && table.rows.length < size) live = true;
			// Found at the bottom already: no scroll event is coming to say so.
			if (down && live && nearBottom()) away = false;
			// A row retimed since it was listed can come back above itself.
			const held = new Set(rows.map((row) => row.hid));
			const fresh = toShown(table).filter((row) => !held.has(row.hid));
			if (fresh.length === 0) return void (down || (exhausted = true));
			away = true;
			adopt(table.columns, false);
			await lay(fresh, down, () => of === generation);
		} catch {
			// A page that failed is a page not shown; the table stands.
		} finally {
			paging = false;
		}
	}

	/**
	 * Rows `fresh` drawn above those held, or `down` below them, `DRAW` a
	 * task, the nearest first, so no one frame waits on a whole page
	 * (da-j6frl), while `still()` says they are still wanted. The place is
	 * the one before the first, so a scroll offset's rounding is not
	 * carried on — unless the body was resized meanwhile, which chose a
	 * place of its own (da-vcdil), or the reader scrolled it, whose place
	 * that is (da-8822s). `homing`: a reader at the default view is kept
	 * there.
	 */
	async function lay(fresh: Shown[], down: boolean, still: () => boolean, homing = false): Promise<void> {
		let a = anchor(), sized = resizes, put = scroller?.scrollTop;
		for (let done = 0; done < fresh.length; done += DRAW) {
			if (!still()) return;
			if (sized !== resizes || scroller?.scrollTop !== put) [a, sized] = [anchor(), resizes];
			const homed = homing && atHome();
			const end = fresh.length - done;
			rows = down
				? [...rows, ...fresh.slice(done, done + DRAW)]
				: [...fresh.slice(Math.max(0, end - DRAW), end), ...rows];
			if (rows.length > CAP && down) {
				rows = rows.slice(rows.length - CAP);
				exhausted = false;
			} else if (rows.length > CAP) {
				rows = rows.slice(0, CAP);
				live = false;
			}
			await hold(false);
			if (homed) {
				await tick();
				home();
				a = anchor();
			} else await keep(a);
			put = scroller?.scrollTop;
			if (done + DRAW < fresh.length) await new Promise((resolve) => setTimeout(resolve));
		}
	}

	/** `now ↓` / `now ↑`: back to the live end, fresh, and the default view. */
	function jump(): void {
		if (n !== null) void refresh(Math.max(1, n), epoch, true);
	}

	/**
	 * Follow the selection (da-lqz3j): an instant with no length, or the
	 * entry selected last. A range is `narrow`'s, and leaves both alone.
	 */
	$effect.pre(() => {
		const c = $cursor, hids = $selected;
		if (n !== null && following) untrack(() => follow(c, hids));
	});

	function follow(c: Cursor | null, hids: string[]): void {
		const to = c ? (c.span ? '' : `@${+c.at}`) : (hids.at(-1) ?? '');
		if (to === followed) return;
		followed = to;
		if (to) void goTo(to);
		else if (jumped && !c?.span) jump();
	}

	/**
	 * In place of the rows held, those around `to` — a hid, or `@<ms>` for an
	 * instant: a page above it and a page below. False when they did not land.
	 */
	async function around(to: string): Promise<boolean> {
		if (!n) return false;
		const t = to.startsWith('@') ? +to.slice(1) : null;
		// A listing or page in flight is for the screen this replaces.
		const mine = (shown = ++started);
		const of = ++generation;
		const size = pageSize(n);
		try {
			const above = await tailListing({
				count: size,
				...(t === null ? { above: to } : { until: timeArg(new Date(t), new Date(0)) }),
				...bounds()
			});
			const last = above.rows.at(-1)?.hid;
			// For an entry, itself and a page under it.
			const count = size + (t === null ? 1 : 0);
			const below = await tailListing({ count, head: true, ...(last ? { below: last } : {}), ...bounds() });
			if (of !== generation || mine !== shown) return false;
			error = '';
			rows = [...toShown(above), ...toShown(below)];
			probed = rows;
			live = below.rows.length < count;
			away = !live;
			exhausted = above.rows.length < size;
			extra = 0;
			adopt(above.columns, true);
			adopt(below.columns, false);
			await decide();
			await hold(true);
			return true;
		} catch {
			// A selection the CLI cannot list around moves nothing.
			return false;
		}
	}

	async function goTo(to: string): Promise<void> {
		const t = to.startsWith('@') ? +to.slice(1) : null;
		const newest = rows[rows.length - 1];
		// An instant is held when it falls among the rows held: after the
		// oldest, and before the newest — or anywhere after it, when the
		// newest held is the listing's newest. Then its line is between two
		// held rows (or under the last), whatever field they are.
		const held =
			t === null
				? rows.some((row) => same(row.hid, to))
				: !!newest && at(rows[0]) <= t && (live || t <= at(newest));
		if (!held && !(await around(to))) return;
		await tick();
		// An instant is the two rows either side of its line.
		const i = t === null ? rows.findIndex((row) => same(row.hid, to)) : lineOver(rows, t, true, true);
		if (reveal(t === null ? i : i - 1, i, !held) || !held) jumped = true;
	}

	/**
	 * Scroll rows `from` to `to` to the middle of the pane — unless they are
	 * on screen already and it is not `fresh` — and say whether it did.
	 */
	function reveal(from: number, to: number, fresh: boolean): boolean {
		const trs = tbody?.rows;
		const a = trs?.[Math.max(0, from)];
		const b = trs?.[Math.min(to, trs.length - 1)];
		if (!a || !b || !scroller) return false;
		const box = scroller.getBoundingClientRect();
		const [y0, y1] = [a.getBoundingClientRect().top, b.getBoundingClientRect().bottom];
		const top = box.top + scroller.clientTop + covered();
		if (!fresh && y0 >= top - 0.5 && y1 <= box.bottom + 0.5) return false;
		scrollTo(scroller.scrollTop + y0 - top - (box.bottom - top - (y1 - y0)) / 2);
		return true;
	}

	// The reader's scrolling, on the pane's body. Up to within a page of
	// the top, less a screen, the page above; at home, nothing is away. A table that fits exactly
	// cannot be scrolled at all, so a wheel or a finger pulling down at the
	// top asks the same way.
	/** The body's height as last observed, and how many times it has changed. */
	let height = $state(0);
	let resizes = 0;
	let sizes: ResizeObserver | undefined;

	let attached: HTMLElement | undefined;
	$effect.pre(() => {
		const el = scroller;
		untrack(() => attach(el));
	});

	function attach(el: HTMLElement | undefined): void {
		if (el === attached) return;
		detach();
		attached = el;
		if (!el) return;
		el.addEventListener('scroll', onScroll, { passive: true });
		el.addEventListener('wheel', onWheel, { passive: true });
		el.addEventListener('touchstart', onTouchStart, { passive: true });
		el.addEventListener('touchmove', onTouchMove, { passive: true });
		el.addEventListener('touchend', onLift, { passive: true });
		el.addEventListener('touchcancel', onLift, { passive: true });
		height = el.clientHeight;
		(sizes ??= new ResizeObserver(resized)).observe(el);
	}

	function detach(): void {
		if (!attached) return;
		attached.removeEventListener('scroll', onScroll);
		attached.removeEventListener('wheel', onWheel);
		attached.removeEventListener('touchstart', onTouchStart);
		attached.removeEventListener('touchmove', onTouchMove);
		attached.removeEventListener('touchend', onLift);
		attached.removeEventListener('touchcancel', onLift);
		sizes?.unobserve(attached);
		attached = undefined;
	}

	/**
	 * The body's height changed (da-vcdil): the browser keeps `scrollTop`,
	 * so the top rows stay and a shrink comes off the newest. Put the place
	 * back by where it was — `last`, since a growth's clamp is not heard yet
	 * — in the old height: at the end, the end; else a point of the content
	 * at the same share of the height, the selected time's line when it was
	 * on screen and the middle otherwise. A hidden body (0) keeps nothing.
	 */
	function resized(): void {
		if (!scroller) return;
		const was = height;
		height = scroller.clientHeight;
		if (!was || !height || was === height) return;
		resizes++;
		// At the default view, the default view.
		const top = homeTop(was);
		if (top !== null && Math.abs(last - top) <= 2) return void home();
		let share = 0.5;
		const tr = tbody?.querySelector<HTMLTableRowElement>('tr.line, tr.line-under');
		if (tr) {
			const r = tr.getBoundingClientRect();
			const y = (tr.classList.contains('line') ? r.top : r.bottom) - scroller.getBoundingClientRect().top + scroller.scrollTop;
			if (y >= last && y <= last + was) share = (y - last) / was;
		}
		scrollTo(last + share * (was - height));
	}

	/**
	 * Hear a reader's scroll whose event is still to come, before the widget
	 * puts a place back: the one event the two share reads as the widget's,
	 * and the page above it was never asked for (da_xx4g1ifb).
	 */
	function hear(): void {
		if (scroller && scroller.scrollTop !== last) onScroll();
	}

	function onScroll(): void {
		if (!scroller) return;
		const top = scroller.scrollTop;
		const up = top < last;
		last = top;
		see();
		// Fewer rows than before clamp the scroll on their own, and a
		// clamp is a scroll event too — so a scroll of ours is known by
		// where it landed, and a scroll that cannot be a reader's, in a
		// body with nothing to scroll, is nobody's.
		const mine = own !== null && top === own;
		if (!mine || top !== quiet) later();
		own = quiet = null;
		if (mine) return;
		if ((nearBottom() && live) || atHome()) away = false;
		const lead = n && fit ? (pageSize(n) - n) * fit.row : 0;
		if (up && top <= lead && scroller.scrollHeight > scroller.clientHeight + 1) void page();
		if (!up && !live && scroller.scrollHeight - top - scroller.clientHeight <= lead) void page(true);
	}

	// At an end already, the wheel or a finger raises no scroll event: a
	// page asked for there while another was in flight is asked again.
	function onWheel(e: WheelEvent): void {
		if (e.deltaY < 0 && scroller && scroller.scrollTop <= 0) void page();
		if (e.deltaY > 0 && nearBottom()) void page(true);
		wheelStretch(e);
	}

	// The stop at either end (da-c3oqn, vividn, 2026-11-05: «add a little
	// elastic effect like in other places in the app»): past the newest row
	// at the live end, or past the first once it is the log's start, the
	// rows give with resistance, as the nowview's stop at now does, and
	// spring back. Short of either, scrolling pages rows in as ever.
	/** The most the rows give, however far the drag goes past the end. */
	const STRETCH_PX = 48;
	/** How far the rows are moved past an end, in px: down past the start, up (negative) past the newest. */
	let stretched = $state(0);
	/** Whether a finger holds the stretch: the rows follow it at once, and spring back at the lift. */
	let dragging = $state(false);
	/** `over` px of drag past an end, as far as the rows go for it. */
	const resist = (over: number) => over / (1 + Math.abs(over) / STRETCH_PX);
	/** Whether the rows can give `way`: 1 down, past the log's start; -1 up, past the newest row. */
	const atEnd = (way: number) =>
		!!scroller && (way > 0 ? exhausted && scroller.scrollTop <= 0 : live && nearBottom());

	/** The wheel's drag past an end so far, and the pause after which the rows spring back. */
	let wheeled = 0;
	let wheelRest: ReturnType<typeof setTimeout> | undefined;
	function wheelStretch(e: WheelEvent): void {
		const over = wheeled - e.deltaY * (e.deltaMode === 1 ? 16 : 1);
		const way = Math.sign(over);
		clearTimeout(wheelRest);
		if (!way || way * wheeled < 0 || !atEnd(way)) return void (wheeled = stretched = 0);
		wheeled = over;
		stretched = resist(over);
		wheelRest = setTimeout(() => (wheeled = stretched = 0), 120);
	}

	/** Where the finger was as the stretch began, the way it pulls, and where it was last. */
	let pullY: number | null = null;
	let pullWay = 0;
	let fingerY = 0;
	function touchStretch(y: number): void {
		const dy = y - fingerY;
		if (pullY === null && dy && atEnd(Math.sign(dy))) {
			pullY = fingerY;
			pullWay = Math.sign(dy);
		}
		fingerY = y;
		if (pullY === null) return;
		const over = y - pullY;
		if (over * pullWay <= 0) return onTouchEnd();
		dragging = true;
		stretched = resist(over);
	}
	function onTouchEnd(): void {
		pullY = null;
		dragging = false;
		stretched = 0;
	}

	/** The finger is off the body: the stretch springs back, and the scroll can settle. */
	function onLift(e: TouchEvent): void {
		touching = e.touches.length > 0;
		onTouchEnd();
		later();
	}

	let touchY: number | null = null;
	function onTouchStart(e: TouchEvent): void {
		touching = true;
		touchY = e.touches[0]?.clientY ?? null;
		fingerY = touchY ?? 0;
	}
	function onTouchMove(e: TouchEvent): void {
		const y = e.touches[0]?.clientY;
		if (y !== undefined) touchStretch(y);
		if (touchY === null || y === undefined || !scroller) return;
		if (y - touchY > 24 && scroller.scrollTop <= 0) {
			touchY = null;
			void page();
		} else if (touchY - y > 24 && nearBottom()) {
			touchY = null;
			void page(true);
		}
	}

	/**
	 * A finger held on a row (da-x19yo) selects its entry and locks the hid
	 * pill (`selectHeld`), and the click its lift leaves is swallowed. A
	 * finger's alone: a mouse held on a row is selecting its text, and
	 * ctrl/cmd+click toggles. A press that traveled — a scroll — holds
	 * nothing, and taps nothing either (da-xg1vi).
	 *
	 * Its own timer and not the `holds` action (#lib/hold.ts), whose length
	 * it shares: that action also takes a right click and shift+click, where
	 * a row's mouse belongs to its text, and knows no `pressTraveled`.
	 */
	let holding: ReturnType<typeof setTimeout> | undefined;
	let held = $state(false);
	const unpress = () => clearTimeout(holding);
	function press(e: PointerEvent, hid: string): void {
		unpress();
		held = false;
		if (e.pointerType === 'mouse' || !e.isPrimary) return;
		holding = setTimeout(() => {
			if (pressTraveled()) return;
			held = true;
			swallowTail();
			selectHeld(hid);
		}, HOLD_MS);
	}

	onDestroy(detach);
	onDestroy(unpress);
	onDestroy(() => clearTimeout(settling));

	/** Off is the same icon struck through, in the same color: nothing lights up (vividn, 2026-12-14). */
	const SLASH = 'M3 3l18 18';
	/** The fields to pick a pill from, open beside the column. */
	let picking = $state(false);
	/** The time listed by, and the one a tap lists by next (da_kxl8p21r). */
	const metricAt = $derived(Math.max(0, TAIL_METRICS.findIndex((m) => m.value === metric)));
	const nextMetric = $derived(TAIL_METRICS[(metricAt + 1) % TAIL_METRICS.length]);

	/** The entry modal (da_0ruluai2), its entries held so a selection cleared under it leaves it open. */
	let entryOpen = $state(false);
	let entryHids = $state.raw<string[]>([]);
	let entryTab = $state<'view' | 'update'>('view');
	const acts = $derived(entryActs($selected, $readOnly, (tab) => ((entryHids = $selected), (entryTab = tab), (entryOpen = true))));
	$effect(() => void ($selected.length && knowReadOnly()));

	/** A cell cut short says its whole text on hover (da-kg026). */
	function titled(e: Event): void {
		const td = (e.target as Element | null)?.closest?.('td');
		if (!td) return;
		if (td.scrollWidth > td.clientWidth + 0.5) td.title = td.textContent?.trim() ?? '';
		else td.removeAttribute('title');
	}
</script>

<!-- The probe: what a header row and a one-line row measure in this pane.
     Hidden, and a `tfoot` rather than a head and a body, so that nothing
     that reads the table — `thead th`, `tbody tr`, the body's text — sees
     it: it is a ruler, not a row. -->
<table class="probe tail-probe" aria-hidden="true">
	<tfoot bind:this={probeHead}><tr><th>&nbsp;</th></tr></tfoot>
	<tfoot bind:this={probeRows}><tr><td>&nbsp;</td></tr></tfoot>
</table>
<!-- The width probe: each column at its narrowest with no word broken,
     so a cell's width here is what its column needs. Laid out as a table,
     but no `table`, `tr` or `td`: nothing that looks for the table's cells
     finds its words twice. -->
<div class="probe wide" aria-hidden="true" bind:this={probeWide}>
	<div class="tr">
		{#each keys as key (key)}
			<div class="cell {key}" data-key={key}><AnsiText spans={ansiSpans(headers[key] ?? key)} /></div>
		{/each}
	</div>
	{#each probed as row (row.hid)}
		<div class="tr">
			{#each keys as key (key)}
				<div class="cell {key}">
					{#if key === 'state'}<StateCell row={row.row} painted={row.cells.state ?? ''} />{:else}<AnsiText
							spans={spansOf(row, key)}
						/>{/if}
				</div>
			{/each}
		</div>
	{/each}
</div>
<!-- The column (da_1xef1n3k): no height of its own, stuck to the body's top,
     beside the table in the room the body's padding keeps for it. -->
<div class="tools" bind:this={tools} style:--body="{height}px">
	<div class="column" class:joined={join !== null} style:--join="{join}px">
		{#if $selected.length}
			{#each acts as a (a.key)}
				<button type="button" class="tool" use:act={a.key === 'delete' ? 'run' : 'open'} data-command={a.key} aria-label={a.key} title={a.key} onclick={a.run}
					><svg viewBox="0 0 16 16" class="small" aria-hidden="true"><path d={a.icon} /></svg></button
				>
			{/each}
		{:else}
			<button
				type="button"
				class="tool"
				aria-pressed={$fieldPill ? filter : undefined}
				aria-label={$fieldPill ? 'filter by the field pill' : 'pick a field to filter by'}
				title={$fieldPill ? (filter ? `only ${$fieldPill}: tap for every field` : `every field: tap for only ${$fieldPill}`) : 'pick a field'}
				onclick={() => ($fieldPill ? onchange?.({ filter: !filter }) : (picking = !picking))}
				><svg viewBox="0 0 24 24" aria-hidden="true"><path d={ICONS.filter} />{#if $fieldPill && !filter}<path d={SLASH} />{/if}</svg></button
			>
			<button
				type="button"
				class="tool"
				aria-pressed={following}
				aria-label="follow the selection"
				title={following ? 'the selection moves the tail: tap to stop' : 'the selection leaves the tail: tap to follow it'}
				onclick={() => onchange?.({ follow: !following })}
				><svg viewBox="0 0 24 24" aria-hidden="true"><path d={ICONS.target} />{#if !following}<path d={SLASH} />{/if}</svg></button
			>
			<button
				type="button"
				class="tool"
				aria-label="time: {TAIL_METRICS[metricAt].label}"
				title="listed by {TAIL_METRICS[metricAt].label}: tap for {nextMetric.label}"
				onclick={() => onchange?.({ metric: nextMetric.value })}
				>{#if metricAt}<span>{metric[0]}</span><small>{metric}</small>{:else}at{/if}</button
			>
			<!-- Yellow is now, and the arrow points to it (vividn, 2026-12-24); at now it is the now line's own dashes, dimmed: it does nothing there. -->
			<button type="button" class="tool home" disabled={!nowOff} title={nowOff ? 'back to now' : 'at now'} onclick={jump}>now{nowOff && ` ${nowOff}`}</button>
		{/if}
	</div>
	{#if picking}
		<div class="menu" role="menu" aria-label="pick a field">
			{#each $fields.filter((f) => !f.ignored) as f (f.field)}
				<button type="button" role="menuitem" style:color={f.color} onclick={() => ((picking = false), setFieldPill(f.field, f.color), filter || onchange?.({ filter: true }))}
					>{f.field}</button
				>
			{:else}
				<p class="quiet">no fields yet</p>
			{/each}
		</div>
	{/if}
</div>
{#if entryOpen && entryHids.length}<EntrySheet hids={entryHids} bind:open={entryOpen} writes={$readOnly === false} start={entryTab} />{/if}
<!-- The menu closes on Escape, and on a press anywhere outside the column and it. -->
<svelte:window
	onkeydown={(e) => e.key === 'Escape' && (picking = false)}
	onpointerdown={(e) => picking && !tools?.contains(e.target as Node) && (picking = false)}
/>
{#if shown < 0}
	<p class="quiet">…</p>
{:else if error}
	<p class="error">{error}</p>
{:else if rows.length === 0}
	<p class="quiet empty">{empty}</p>
{:else}
	<table class="selectable" class:held={widths !== null} style:width={widths ? `${widthsIn}px` : null} data-keeps-place>
		<colgroup>
			{#each cols as key (key)}
				<col style:width={widths && key !== 'state' ? `${widths[key]}px` : null} />
			{/each}
		</colgroup>
		<thead bind:this={thead}>
			<tr>
				{#each cols as key (key)}
					<th class={key} data-key={key}
						><AnsiText spans={ansiSpans(headers[key] ?? key)} /></th
					>
				{/each}
			</tr>
		</thead>
		<tbody
			bind:this={tbody}
			aria-busy={paging || laying !== -1}
			onpointerover={titled}
			class:springs={!dragging}
			style:--slack="{slack}px"
			style:transform={stretched ? `translateY(${stretched}px)` : null}
		>
			{#each visible as row, i (row.hid)}
				<!-- A tap selects the entry, as its hid pill (da-r13j), and a
				     finger held on it locks the pill too (da-x19yo). The
				     rows are not focusable, so there is no keyboard selection. -->
				<tr
					data-hid={row.hid}
					class:selected={isSelected($selected, row.hid)}
					class:line={i === line}
					class:line-under={line === visible.length && i === line - 1}
					class:now={i === nowAt}
					class:now-under={nowAt === visible.length && i === nowAt - 1}
					onmousedown={(e) => e.shiftKey && e.preventDefault()}
					onclick={(e) =>
						tapped(e) && !pressTraveled() && select(row.hid, e, visible.map((r) => r.hid))}
					onpointerdown={(e) => press(e, row.hid)}
					onpointerup={unpress}
					onpointercancel={unpress}
					onpointerleave={unpress}
					oncontextmenu={(e) => held && e.preventDefault()}
					class:start={exhausted && i === 0}
					title={exhausted && i === 0 ? 'the start of the log' : undefined}
				>
					{#each cols as key (key)}
						<td class={key} data-key={key}
							>{#if key === 'state'}<StateCell
									row={row.row}
									painted={row.cells.state ?? ''}
								/>{:else}<AnsiText spans={spansOf(row, key)} />{/if}</td
						>
					{/each}
				</tr>
			{/each}
		</tbody>
	</table>
	<div class="slack" style:height="{extra}px"></div>
{/if}

<style>
	/* A selected entry (da-r13j): the accent the hid pill is filled with,
	   under the row's marks. */
	tr.selected {
		--row-ground: color-mix(in srgb, var(--accent) 22%, transparent);
	}

	tbody tr {
		cursor: pointer;
	}

	/* A finger held on a row is the multi-select (da-x19yo), never the
	   phone's own text selection: one left standing reads as a drag
	   (`tapped`), and the taps after the hold would add nothing. */
	@media (pointer: coarse) {
		tbody tr {
			-webkit-user-select: none;
			user-select: none;
			-webkit-touch-callout: none;
		}
	}

	table {
		/* Fill the pane and never exceed it: the cells that can wrap do,
		   and the pane does not scroll sideways at any width. */
		width: 100%;
		border-collapse: collapse;
		font: inherit;
		text-align: left;
	}

	/* At the widths `hold` measured, the table's own too: a row landing does
	   not move a column, and nor does a box the pane has not settled on yet
	   (`settle`, 150 ms and more): at 100% the state column took what the
	   held ones left of the new width, none, its cells wrapped, and the rows
	   above the reader grew before `refresh` read their place (da-lesn1). */
	table.held {
		table-layout: fixed;
	}

	.probe {
		position: absolute;
		top: 0;
		left: 0;
		width: auto;
		visibility: hidden;
		pointer-events: none;
	}

	/* At its narrowest: 1px wide, the columns at their min-content, and a
	   word of `field` or `state` one unbreakable run. */
	.wide {
		display: table;
		width: 1px;
	}

	.wide .tr {
		display: table-row;
	}

	.wide .cell {
		display: table-cell;
		padding: 0.1em 0.4em 0.1em 0;
	}

	.wide .cell:last-child {
		padding-right: 0;
	}

	/* Pinned, as `tail -w` pins its header, at the body's top: the
	   maximize lies over the button column beside it (da_1xef1n3k). */
	thead {
		position: sticky;
		top: 0;
		/* Labels, not data: the table's `.selectable` is for its rows, and a
		   drag across them carries no column name (da_hnb1qvs5). */
		-webkit-user-select: none;
		user-select: none;
		-webkit-touch-callout: none;
	}

	th {
		font-weight: normal;
		/* On the pane's ground, so the rows under it do not show through. */
		background: var(--ground);
		/* The CLI's header is plain text over the columns; a rule under it
		   does the work the terminal's blank line does. A shadow, not a
		   border: a collapsed border stays with the table, not the header. */
		/* Not `--rule`: one hair off it (#2a2a44 against #2a2a4a), and the
		   two are not the same pixel. Making them one is a visual change,
		   which this is not. */
		box-shadow: inset 0 -1px 0 #2a2a44;
		padding-bottom: calc(0.15em + 1px);
		/* One line, whatever the rows hold (da-1o33i): `.field`'s
		   `overflow-wrap: anywhere` let a long state squeeze the column to a
		   character and the header to three lines, its height following the
		   rows as they paged in and out. */
		white-space: nowrap;
	}

	th,
	td {
		padding: 0.1em 0.4em 0.1em 0;
		vertical-align: baseline;
	}

	th:last-child,
	td:last-child {
		padding-right: 0;
	}

	/* The columns a terminal keeps on one line, kept on one line: a clock
	   broken across two rows is unreadable, and the handles (`_3`, the
	   short hid) are things you type back verbatim. */
	.tz,
	.time,
	.dur,
	._n,
	.hid {
		white-space: nowrap;
		width: 1px; /* shrink-to-fit; the state column takes the slack. */
	}

	/* Right-aligned, as the terminal right-aligns them on the clock. */
	.time,
	.dur {
		text-align: right;
	}

	/* An uncertain time is `HH:MM:± `, the ± in its seconds' place, and the
	   space after it is what keeps its clock over the others (da-dj8v0). */
	.time {
		white-space: pre;
	}

	/* No word broken across lines (da-kg026): a cell too short for its
	   text is cut with an ellipsis, and a field's name is one line, as the
	   ref and the time are. A long state wraps between its words inside its
	   own cell rather than pushing the table past the pane. */
	td {
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.field {
		white-space: nowrap;
	}

	/* The marks over a row are dotted lines drawn as its background, so no
	   row grows and the count is untouched; one each, so two on one row are
	   both drawn. The row's and not each cell's (da-c3oqn): a pattern a cell
	   started again at each cell's edge, and the dots broke where a cell was
	   no whole number of periods wide. */
	tbody tr {
		background: var(--now-mark, none), var(--line-mark, none), var(--start-mark, none) var(--row-ground, transparent);
	}

	/* Paged up to the log's first row: a dotted edge over it. */
	.start {
		--start-mark: linear-gradient(to right, var(--quiet) 50%, transparent 0) top / 6px 1px repeat-x;
	}

	/* The selected instant (da-lqz3j): the pictures' white dotted line. */
	.line {
		--line-mark: linear-gradient(to right, #fff 50%, transparent 0) top / 6px 1px repeat-x;
	}

	.line-under {
		--line-mark: linear-gradient(to right, #fff 50%, transparent 0) bottom / 6px 1px repeat-x;
	}

	/* Now (da-cizxo): the nowview's now yellow, dotted, its dots in the
	   white line's gaps where the two meet. */
	.now {
		--now-mark: linear-gradient(to right, #ffcc00 50%, transparent 0) 3px 0 / 6px 1px repeat-x;
	}

	/* A pixel up from the row's foot: the last row can end a fraction past its scroll box, which clips it. */
	.now-under {
		--now-mark: linear-gradient(to right, #ffcc00 50%, transparent 0) 3px calc(100% - 1px) / 6px 1px repeat-x;
	}

	/* Too few rows for the body stand at its bottom. */
	tbody::before {
		content: '';
		display: table-row;
		height: var(--slack);
	}

	/* Past an end of the log (da-c3oqn): the rows give, and spring back. */
	tbody.springs {
		transition: transform 200ms cubic-bezier(0.215, 0.61, 0.355, 1);
	}

	@media (prefers-reduced-motion: reduce) {
		tbody.springs {
			transition: none;
		}
	}

	/* The last row ends at the body's bottom edge (da-cizxo): its padding
	   under the rows goes too, and over them, so the header is the body's
	   top line (da_1xef1n3k); the right keeps the button column's room,
	   under the maximize, which so lies over no column of the table. */
	:global(.body:has(> table.tail-probe)) {
		--tools: 2.75rem;
		padding-top: 0;
		padding-bottom: 0;
		padding-right: calc(var(--tools) + 0.4rem);
	}

	/* A pane too narrow to spare a tap's width keeps the old column (da_x3z7ji82). */
	@container pane (width < 14rem) {
		:global(.body:has(> table.tail-probe)) {
			--tools: 1.4rem;
		}
	}

	/* The column: no height in the flow, stuck to the body's top, and drawn
	   in the padding at its right, under the maximize's corner. */
	.tools {
		position: sticky;
		top: 0;
		height: 0;
		z-index: 2;
	}

	.column {
		position: absolute;
		left: calc(100% + 0.3rem);
		top: var(--under-top, 0px);
		width: var(--tools);
		/* The body's height under the maximize, the four sharing it (da_eabc9xz9). */
		height: calc(var(--body) - var(--under-top, 0px));
		display: grid;
		grid-template-rows: repeat(4, minmax(0, 1fr));
		container: tools / size;
		gap: 4px;
	}

	/* The now line, on from the rows into the now button's outline. */
	.column.joined::before {
		content: '';
		position: absolute;
		right: 100%;
		top: var(--join);
		width: 0.3rem;
		height: 1px;
		background: linear-gradient(to right, #ffcc00 50%, transparent 0) 3px 0 / 6px 1px repeat-x;
	}

	.tool {
		width: var(--tools);
		/* No floor: four of one would outgrow a short body and scroll it past its rows (da_x3z7ji82). */
		min-height: 0;
		/* Nor may a word taller than its button scroll it: the first row went under the header at 360x640 (da_p13zqo43). */
		overflow: clip;
		padding: 2px;
		display: grid;
		place-items: center;
		align-content: center;
		border: 1px solid var(--rule);
		border-radius: 4px;
		background: var(--ground);
		color: var(--ink-bright);
		font: inherit;
		font-size: min(0.9rem, var(--tools) / 2);
		line-height: 1;
		cursor: pointer;
	}

	.tool svg {
		width: min(1.5rem, 100%);
		height: min(1.5rem, 100%);
		fill: none;
		stroke: currentColor;
		stroke-width: 2;
		stroke-linecap: round;
		stroke-linejoin: round;
	}

	.tool svg.small {
		stroke-width: 1.4;
	}

	.tool small {
		font-size: min(0.7rem, var(--tools) / 4);
	}

	/* In its own row, so the other three landing (`readOnly` known) put no delete under a finger on it. */
	.tool[data-command='view'] {
		grid-row: 3;
	}

	.tool:global([data-act='run']) {
		border: 3px double var(--error);
		color: var(--error);
	}

	/* An icon in a narrow column has no room for an opener's `›`. */
	.tool:global([data-act='open'])::after {
		content: none;
	}

	/* Now off the screen: filled with the now yellow, as the nowview's «now»
	   button (`.nowview-now`); at now, the now line's dashes around it, dim. */
	.tool.home {
		border-color: #ffcc00;
		background: #ffcc00;
		color: #000000;
		font-weight: 600;
	}

	.tool.home:disabled {
		border-style: dashed;
		background: none;
		color: #ffcc00;
		opacity: 0.6;
		cursor: default;
	}

	/* A button with room for one line, or no width for a word: the letter alone, and `now ↓` on that line. */
	@container tools (height < 9rem) or (width < 2rem) {
		.tool small {
			display: none;
		}

		.tool.home {
			font-size: calc(var(--tools) / 4);
			white-space: nowrap;
		}
	}

	/* A choice: beside the column, over the table's right. */
	.menu {
		position: absolute;
		right: 0;
		top: var(--under-top, 0px);
		max-height: 12rem;
		overflow: auto;
		display: flex;
		flex-direction: column;
		padding: 2px;
		border: 1px solid var(--rule);
		border-radius: 4px;
		background: var(--ground);
	}

	.menu button {
		padding: 2px 8px;
		border: none;
		background: none;
		color: var(--ink);
		font: inherit;
		text-align: left;
		white-space: nowrap;
		cursor: pointer;
	}

	/* Room a kept place needs past the end: under a page, what the
	   reader's row needs to stay put. */
	.slack {
		width: 100%;
	}

	.quiet {
		margin: 0;
		color: var(--quiet);
		font-style: italic;
	}

	/* An empty listing says what the widget is for, in the middle of it
	   both ways and larger (vividn, 2026-12-06, da-k6kz5): of the content
	   box, so not short of the maximize as a top line is, which it never
	   lies under (da_0a91rrny). */
	p.quiet.empty {
		padding-inline-end: 0;
		display: flex;
		align-items: center;
		justify-content: center;
		height: 100%;
		text-align: center;
		font-size: 1.2em;
	}

	.error {
		margin: 0;
		color: var(--error);
	}
</style>
