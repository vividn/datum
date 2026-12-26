<!--
	The layout engine's renderer: one pane, recursively.

	A pane is a `PaneFrame` (bar, tabs, menu) around its active tab. The
	tab holds a widget — drawn by the kind's registered component — or a
	split, whose children are this component again, laid along the split's
	direction with a draggable BORDER between each pair.

	Borders: pointer events with capture, so a fast drag does not lose the
	border; `touch-action: none` on the border only, so a finger dragging
	it is not a scroll. While the border is held the split re-lays out
	with CSS alone — the ratios being dragged are a preview (`dragged`) on the
	cells' `--ratio`, and the tree is not written — and the drop applies
	them once. Every CLI pane re-runs a WASI process per size it is shown
	at, so the panes are told a drag is on (`resizing`, layout/resizing.ts)
	and keep their last picture, scaled, until the drop (da-jgrn). The
	keyboard has the border too: it is focusable, `role="separator"` with
	the ratio as its value, and the arrows along the split's axis move it
	by 2%.

	Locked is NORMAL MODE (da-vvcxc): outside layout mode (`mode.ts`) the
	flag is threaded down as a prop from the root, and under it every
	border is `static` (no handle, no keyboard) and every frame draws no
	`+` and no `×`. In layout mode every border is a handle, drawn big in
	the gap so it reads as one (vividn: «prominent handles in the gaps
	between panes»), and every frame's outline is drawn in the accent.

	Floors: a child's cell is never narrower or shorter than its frame
	(`floorOf` over `chromeOf`: a widget pane's outline and the inside
	half of its title's row, a tabbed holder's row of tabs and the
	half-row its children's titles hang into under it, and nothing
	for a holder with one tab, which draws no bar at all — each on the
	edge the bar is on, so a left-hand title adds width and no height,
	da-13bc) — the kinds have no floor of their own (da-zh2o), so a pane
	drags down to its frame and a split too small for even that overflows
	to the root's scroll rather than hiding one.
	The root's own split takes a second floor, `legible`: every kind's
	legible box laid out as the tree lays it (the same `floorOf`, with the
	registry's `legibleOfKind`), so a screen too small for the panes
	scrolls the page instead of squeezing them. A squeezed pane still
	counts in that sum and a closed one does not: to fit a phone without
	scrolling, close a pane; to give a sibling a pane's room, squeeze it.
	Snaps: a kind may name content sizes (`snapsOfKind` — the strip's is
	one whole day); a drag whose preview comes within `SNAP_PX` of one,
	on either side of the border, lands on it, and past that carries on.
	The arrows do not snap. Every pane takes the share of the split its
	ratio gives it — none sizes itself to its content (da-mbz2), so a
	widget with more in it than its box holds scrolls inside it.

	A root tab TALLER THAN THE SCREEN (`Tab.tall`, da-py6pl) is that many
	screens tall, and the page scrolls. There a border between panes one
	above the other takes no height from the pane below it: the pane above
	grows by the drag, everything below moves down, and the layout grows
	with it — each column split on the way up to the root gives the
	dragged pane's cell the pixels, and the root tab's `tall` the screens.
	The layout's foot is a border too, which grows its last pane; the
	arrows on either push by `NUDGE` of a screen the same way; and a
	drag held at the bottom of the screen keeps growing and scrolling
	(`HOLD_PX_PER_S`). The drag previews every split it moves through
	`dragged`, shared by every pane of the tree, and the drop writes them
	all at once.
-->
<script lang="ts" module>
	import { writable } from 'svelte/store';
	/** The drag in hand: the ratios it shows, by split, and a tall root's screens. */
	const dragged = writable<{ ratios: Record<string, number[]>; tall?: number } | null>(null);
</script>

<script lang="ts">
	import { flushSync, untrack } from 'svelte';
	import Layout from './Layout.svelte';
	import Pane from '#lib/Pane.svelte';
	import { act } from '#lib/act.ts';
	import { failure } from '#lib/failure.ts';
	import PaneFrame, { BIG, ROW, badge, lands } from './PaneFrame.svelte';
	import TabBody, { refuse } from './TabBody.svelte';
	import Stale from './Stale.svelte';
	import { ready } from './engine.js';
	import { fillTab } from './chooser.js';
	import { CHANGE } from './menu.js';
	import type { NodeId, Pane as PaneNode, Split, Tab } from './types.js';
	import { isSplit } from './types.js';
	import { apply, editing, layout } from './current.js';
	import { EMPTY_KIND, floorOf, hidesPanel, rootFloorOf, setRatios, setTall, soleWidgetOf } from './tree.js';
	import { maximized, maximizedIn } from './maximize.js';
	import { KINDS, legibleOfKind, snapsOfKind } from './registry.js';
	import { resizing } from './resizing.js';
	import { keyOf, session, setSession, withSession } from './session.js';
	import { modifyWidget } from './mode.js';
	import { fieldPill } from '#lib/bar.ts';
	import { newField } from '#lib/fieldWidget.ts';
	import { QUIET_MS, settled } from '#lib/run.ts';

	let {
		pane,
		epoch = 0,
		/** The root pane's id: the one pane whose last tab cannot be closed. */
		rootId,
		/**
		 * Normal mode: the page is not in layout mode, so nothing here moves the
		 * tree — or a widget's modify mode is not this pane's (da-k5hu5).
		 */
		locked = false,
		/** The one pane of a root tab (da-7nh4l): a layout of one widget is drawn in a pane of its own (PaneFrame.svelte). */
		lone = false
	}: {
		pane: PaneNode;
		epoch?: number;
		rootId: NodeId;
		locked?: boolean;
		lone?: boolean;
	} = $props();

	/** A field's own page is what the fields tab shows (FieldsWidget.svelte). */
	const paged = $derived($fieldPill !== null && $newField === null);

	/**
	 * The border between two children, in pixels — the gap between panes,
	 * and the whole of it is the handle. Halved from the old grid's 12
	 * (vividn: "reduce margins some"), to the floor a finger needs. The half
	 * of a title's row that hangs outside its pane (`ROW / 2`) fits in it.
	 */
	const BORDER = 8;
	/** A widget pane's outline, 1px a side. */
	const OUTLINE = 2;
	/** What one arrow press moves a border. */
	const NUDGE = 0.02;
	/**
	 * How near a dragged extent comes to a snap, in whole pixels, before it
	 * lands on it — to the nearest pixel, since the extent is worked out
	 * through the pair's ratio and 8 can come back as 8.000001.
	 */
	const SNAP_PX = 8;
	/** How near the screen's bottom a held drag grows a tall layout, and how fast. */
	const HOLD_EDGE_PX = 24;
	const HOLD_PX_PER_S = 400;
	const NONE = { width: 0, height: 0 };

	const active = $derived(pane.tabs[pane.active]);
	const content = $derived(active.content);
	const canClose = $derived(!(pane.id === rootId && pane.tabs.length === 1));
	/**
	 * Whether nothing here moves the tree: `locked`, unless this is the pane a
	 * widget's modify mode is on (da-k5hu5), which its children inherit.
	 */
	const fixed = $derived(locked && $editing?.pane !== pane.id);
	/**
	 * The maximized pane (da-00am), resolved HERE and nowhere else: there is
	 * no `maximized` prop threaded down every level. Null unless this is the
	 * root, the state belongs to the tab in front, and the pane is still in
	 * its tree — which is how a closed or broken-out pane heals itself.
	 *
	 * The tree stays mounted under it (da-x7xjg): the root's split is marked
	 * `maximized`, which hides it, and the pane's own frame (`.big`,
	 * PaneFrame.svelte) is laid over the root's box by the CSS below. Every
	 * other pane keeps its box and its picture, so a restore draws nothing
	 * again but the pane that was big, and the layouts kept behind stay.
	 */
	const big = $derived(pane.id === rootId ? maximizedIn($maximized, active) : null);

	/**
	 * The root's layouts once opened, the latest first (da-tajsm): each stays
	 * mounted behind the one in front as an inner pane's tabs do, so a
	 * return shows a picture already drawn instead of building every widget
	 * and asking the CLI again. `KEPT` of them, the tab in front included:
	 * a phone's three default layouts cost 3 MB of heap and 6,000 DOM nodes
	 * over one. A test's shared app keeps one (`__datumKeptLayouts`).
	 */
	const KEPT = (globalThis as { __datumKeptLayouts?: number }).__datumKeptLayouts ?? 3;
	let opened = $state.raw<NodeId[]>([]);
	// Called here, declared below: `opened` is reassigned, never mutated, so
	// Svelte sees each change.
	$effect.pre(() => {
		const id = active.id;
		if (pane.id === rootId) untrack(() => remember(id));
	});
	function remember(id: NodeId): void {
		if (opened[0] !== id) opened = [id, ...opened.filter((o) => o !== id)].slice(0, KEPT);
	}
	/**
	 * The epoch the layouts behind are drawn at: the page's, once every
	 * command has answered and a second has gone by with no other. A run
	 * cannot be stopped once started, and a hidden layout's refresh drawn the
	 * moment a write lands kept a line typed after it waiting about 250 ms
	 * longer on a phone at 4× (vremya's LINE2, da-tajsm). The tab in front,
	 * and the one a swipe is bringing on, are always at the page's: a layout
	 * brought to the front catches up then.
	 */
	let behind = $state(untrack(() => epoch));
	let lagging = 0;
	$effect.pre(() => {
		const next = epoch;
		if (pane.id === rootId) untrack(() => void lag(next));
	});
	async function lag(next: number): Promise<void> {
		const mine = ++lagging;
		await settled();
		await new Promise((resolve) => setTimeout(resolve, QUIET_MS));
		if (mine === lagging) behind = next;
	}
	/**
	 * The epoch each root tab was last drawn at live. A tab left in the
	 * moment after a write is drawn at no less: an epoch going back is a
	 * change, and its panes ran again at the old one and once more as it
	 * caught up (vremya on #1188). A plain map, so the write below, made as
	 * the tab is drawn, invalidates nothing.
	 */
	const live = new Map<NodeId, number>();
	function drawnAt(tab: Tab, front: boolean, now: number, held: number): number {
		if (front) live.set(tab.id, now);
		return front ? now : Math.max(held, live.get(tab.id) ?? held);
	}

	/** The old grid named its areas by what they showed; a cell does too. */
	const named = (child: PaneNode): string => {
		const c = child.tabs[child.active].content;
		return isSplit(c) ? '' : (KINDS[c.kind]?.meta.title ?? c.kind);
	};
	/**
	 * What a pane's frame adds around its content: see PaneFrame.svelte.
	 * The bar's row (`ROW`, the frame's `--row`) and half another across a
	 * tabbed holder's edge — its strip, and the room its children's titles
	 * straddle their outlines in — and the inside half of it on a framed
	 * pane's, where it straddles the outline.
	 *
	 * A tab carrying a LAYOUT draws the frame too, however its content is
	 * shaped (da-9puz), and insets its panes from it — the gap all round
	 * and the maximize's whole box on the bar's edge (`BIG`, da_vmp1152r). The root's chrome cancels itself in
	 * `rootFloorOf`, so neither test need except it.
	 */
	const chromeOf = $derived((p: PaneNode) => {
		const tab = p.tabs[p.active];
		const nested = isSplit(tab.content) && tab.layout !== undefined;
		const widget = !isSplit(tab.content);
		const outline = widget || nested ? OUTLINE : 0;
		// The inset already holds the title's half-row: only a widget pane's
		// bar lies over its content. One of several tabs has a row of its own
		// on the bar's edge instead, ruled off from the content (da_vmp1152r).
		// A tabbed holder's
		// strip is a row, and the half-row its children's titles hang above
		// them is kept clear under it (da-cesj): the badge's box, which is a
		// finger's under a coarse pointer and the row under a fine one
		// (da-kpjn). The strip is as tall as the maximize in it (`BIG`).
		const vertical = p.bar.edge === 'left' || p.bar.edge === 'right';
		const across = nested ? 2 * BORDER : 0;
		if (widget) {
			const row = p.tabs.length > 1 ? BIG + 1 : 0;
			const over = row ? 0 : ROW / 2;
			return vertical ? { width: outline + (row || over), height: outline } : { width: outline, height: outline + (row || over) };
		}
		// A layout frame keeps its top clear of its own maximize too.
		if (nested) return { width: outline + (vertical ? BIG + BORDER : across), height: outline + BIG + (p.bar.edge === 'bottom' ? BIG : BORDER) };
		const bar = p.tabs.length > 1 ? Math.max(BIG, $badge) + $badge / 2 : 0;
		return vertical ? { width: outline + bar, height: outline + across } : { width: outline + across, height: outline + bar };
	});
	/**
	 * The settings a tab's widget is DRAWN from (da-vhwq): the tree's with
	 * this session's over them, the same merge the widget itself is handed.
	 *
	 * Everything that SIZES a widget reads this and not the tree, or a
	 * session-level day height would be drawn at one height and snapped and
	 * floored at another.
	 *
	 * `keyOf` is the ONE derivation of a session key, here and at the write
	 * below and in PaneFrame and RootBar (da-vhwq, the panel on #64). It was
	 * a `scope` prop threaded down beside the lock, which agreed with
	 * `scopes()` for every tree that ships — but only because a root tab
	 * always names a layout. A pane's `scope` came from its pane's ACTIVE
	 * tab, and `scopes()` walks the tab's own path, so a nameless root tab
	 * over a pane whose tabs carry layouts of their own had the writer and
	 * the reader disagreeing: the setting would be written under one key,
	 * read under another, and pruned as dead. One derivation cannot
	 * disagree with itself.
	 */
	const shownOf = (tab: Tab): Record<string, unknown> =>
		isSplit(tab.content) ? {} : withSession(tab.content.settings, $session[keyOf($layout, tab.id)]);

	// One function, two callers, two `minOf`s — keep them apart: the drag's
	// floor is the frame alone, the root's is every pane legible.
	const floor = $derived((child: PaneNode) => floorOf(child, () => NONE, BORDER, chromeOf));
	/**
	 * The root split's least box: its panes' legible boxes, laid out as the
	 * tree lays them. Not a tab of one widget (da-7nh4l): it fills the tab as
	 * it did before it had a pane, there being no pane to close to make room.
	 */
	const legible = $derived((root: PaneNode) =>
		rootFloorOf(
			root,
			(tab) => (isSplit(tab.content) ? NONE : legibleOfKind(tab.content.kind, shownOf(tab))),
			BORDER,
			chromeOf
		));
	/** A child's snaps as extents along the split: its widget tabs' snaps, plus its frame. */
	const snapsOf = (child: PaneNode, split: Split): number[] => {
		const axis = split.direction === 'row' ? 'width' : 'height';
		const chrome = chromeOf(child)[axis];
		return child.tabs.flatMap((t) =>
			isSplit(t.content) ? [] : snapsOfKind(t.content.kind, shownOf(t))[axis].map((s) => s + chrome)
		);
	};

	// ---- dragging a border -----------------------------------------------

	/** Every mounted tab's split, by id: a hidden tab keeps its own (da-rjmg). */
	const splitEls: Record<NodeId, HTMLDivElement> = {};
	/**
	 * What a maximize hides (da-961be): every box beside the way from the
	 * big pane up to the root's split, so nothing that holds it. Hidden as
	 * a root tab behind is (TabBody.svelte): clipped to nothing
	 * (`[data-under]`, below), `aria-hidden`, and refusing focus (`hold`).
	 * Not `visibility` on the root's content: being inherited, it restyled
	 * the whole layout in front at every maximize and every restore.
	 */
	$effect(() => {
		const split = big && isSplit(content) ? splitEls[content.id] : undefined;
		const shown = split?.querySelector(`section[data-pane="${CSS.escape(big!.id)}"]`);
		if (!split || !shown) return;
		const under: Element[] = [];
		for (let el: Element = shown; el !== split; el = el.parentElement!)
			for (const beside of el.parentElement!.children) if (beside !== el) under.push(beside);
		const muted = under.filter((el) => !el.hasAttribute('aria-hidden'));
		for (const el of under) el.setAttribute('data-under', '');
		for (const el of muted) el.setAttribute('aria-hidden', 'true');
		if (under.some((el) => el.contains(document.activeElement))) (document.activeElement as HTMLElement).blur();
		return () => {
			for (const el of under) el.removeAttribute('data-under');
			for (const el of muted) el.removeAttribute('aria-hidden');
		};
	});
	function hold(event: FocusEvent) {
		const under = (event.target as Element).closest('[data-under]');
		if (under) refuse(under, event);
	}
	let drag: {
		index: number;
		origin: number;
		pair: number;
		span: number;
		from: number[];
		minRatios: number[];
		/** The first child's extents a drag snaps to: its own snaps and the second's, from the far side. */
		stops: number[];
		/** A tall root's drag: what grows, measured at the grab. */
		tall?: Tall;
	} | null = null;

	/**
	 * A drag in a layout taller than the screen: the root tab, the page's
	 * scroller and where it was, one screen and the layout's height, and
	 * each column split from the dragged one up to the root with its cells'
	 * heights and the one that grows. `least` is the drag's own floor, the
	 * most the dragged cell may shrink, as a negative drag.
	 */
	type Tall = {
		tab: NodeId;
		scroller: HTMLElement;
		scroll: number;
		screen: number;
		height: number;
		least: number;
		stack: { id: NodeId; heights: number[]; grows: number }[];
		/** The pointer's last height on the screen, and the held drag's frame. */
		at?: number;
		held?: number;
	};

	/** The root tab in front, where it is taller than the screen. */
	const tallTab = (): Tab | undefined => {
		const tab = $layout.root.tabs[$layout.root.active];
		return tab?.tall === undefined ? undefined : tab;
	};

	function tallFrom(el: HTMLElement, index: number, floor: number): Tall | undefined {
		const tab = tallTab();
		const scroller = el.closest<HTMLElement>('.root > .content');
		const body = scroller?.querySelector<HTMLElement>(':scope > .tab-body:not(.behind)');
		if (!tab || !scroller || !body) return undefined;
		const stack: Tall['stack'] = [];
		let at: HTMLElement | null = el;
		let grows = index;
		while (at) {
			const boxes = [...at.querySelectorAll<HTMLElement>(':scope > .cell')];
			if (at.classList.contains('column'))
				stack.push({ id: at.dataset.split!, heights: boxes.map((b) => b.getBoundingClientRect().height), grows });
			const cell: HTMLElement | null = at.parentElement?.closest('[data-split] > .cell') ?? null;
			if (!cell || !body.contains(cell)) break;
			at = cell.parentElement;
			grows = [...at!.querySelectorAll(':scope > .cell')].indexOf(cell);
		}
		const pad = getComputedStyle(scroller);
		const screen = scroller.clientHeight - parseFloat(pad.paddingTop) - parseFloat(pad.paddingBottom);
		const height = body.getBoundingClientRect().height;
		const least = stack[0] ? floor - stack[0].heights[index] : -Infinity;
		return { tab: tab.id, scroller, scroll: scroller.scrollTop, screen, height, least, stack };
	}

	/** A tall drag moved `by` pixels: the dragged cell and every cell holding it grow by it, and the root. */
	function tallPreview(t: Tall, by: number): void {
		const grown = Math.max(t.least, by);
		const ratios: Record<string, number[]> = {};
		for (const { id, heights, grows } of t.stack) {
			const total = heights.reduce((a, b) => a + b, 0) + grown;
			ratios[id] = heights.map((h, i) => (h + (i === grows ? grown : 0)) / total);
		}
		dragged.set({ ratios, tall: Math.max(1, (t.height + grown) / t.screen) });
	}

	/** The drag's pixels: the pointer's travel through the content, scrolled or not. */
	const tallBy = (t: Tall, at: number): number => at - drag!.origin + t.scroller.scrollTop - t.scroll;

	/** Held at the screen's bottom, a tall drag grows and scrolls with it, frame by frame. */
	function holdAt(t: Tall, at: number): void {
		t.at = at;
		const bottom = t.scroller.getBoundingClientRect().bottom;
		if (at < bottom - HOLD_EDGE_PX) {
			if (t.held !== undefined) cancelAnimationFrame(t.held);
			t.held = undefined;
			return;
		}
		if (t.held !== undefined) return;
		let last = performance.now();
		const step = (now: number) => {
			if (drag?.tall !== t) return;
			const px = (HOLD_PX_PER_S * (now - last)) / 1000;
			last = now;
			flushSync(() => tallPreview(t, tallBy(t, t.at!) + px));
			t.scroller.scrollTop += px;
			t.held = requestAnimationFrame(step);
		};
		t.held = requestAnimationFrame(step);
	}

	/** A tall drag of border `index` (or the foot) in hand, at `origin`: measured now, or none where the tab is not tall. */
	function tallDrag(split: Split, index: number, foot: boolean, origin: number): boolean {
		const el = splitEls[split.id];
		const tall =
			(foot || split.direction === 'column') && el ? tallFrom(el, index, floor(split.children[index]).height) : undefined;
		if (tall) drag = { index, origin, pair: 0, span: 0, from: split.ratios, minRatios: [], stops: [], tall };
		return tall !== undefined;
	}

	// A pane unmounted mid-drag (its tab closed, the mode left) leaves no
	// preview over the next tree, and its held frame stops (`drag` is gone).
	$effect(() => () => {
		if (!drag) return;
		drag = null;
		dragged.set(null);
		resizing.set(false);
	});

	function cells(split: Split): HTMLElement[] {
		const el = splitEls[split.id];
		return el ? [...el.querySelectorAll<HTMLElement>(':scope > .cell')] : [];
	}

	function extent(el: HTMLElement, split: Split): number {
		const box = el.getBoundingClientRect();
		return split.direction === 'row' ? box.width : box.height;
	}

	/** Each child's floor as a share of the split, from what is on screen. */
	function minRatios(split: Split): number[] {
		const boxes = cells(split);
		let free = 0;
		let share = 0;
		split.children.forEach((child, i) => {
			if (!boxes[i]) return;
			free += extent(boxes[i], split);
			share += split.ratios[i];
		});
		return split.children.map((child) => {
			if (free <= 0) return 0;
			const f = floor(child);
			return ((split.direction === 'row' ? f.width : f.height) * share) / free;
		});
	}

	function down(event: PointerEvent, split: Split, index: number, foot = false) {
		const border = event.currentTarget as HTMLElement;
		border.setPointerCapture(event.pointerId);
		border.focus();
		const boxes = cells(split);
		if (tallDrag(split, index, foot, event.clientY)) {
			resizing.set(true);
			event.preventDefault();
			return;
		}
		if (foot || !boxes[index] || !boxes[index + 1]) return;
		const span = extent(boxes[index], split) + extent(boxes[index + 1], split);
		drag = {
			index,
			origin: split.direction === 'row' ? event.clientX : event.clientY,
			pair: split.ratios[index] + split.ratios[index + 1],
			span,
			from: split.ratios,
			minRatios: minRatios(split),
			stops: [
				...snapsOf(split.children[index], split),
				...snapsOf(split.children[index + 1], split).map((s) => span - s)
			]
		};
		resizing.set(true);
		event.preventDefault();
	}

	function move(event: PointerEvent, split: Split) {
		if (drag?.tall) {
			tallPreview(drag.tall, tallBy(drag.tall, event.clientY));
			holdAt(drag.tall, event.clientY);
			return;
		}
		if (!drag || drag.span <= 0) return;
		const at = split.direction === 'row' ? event.clientX : event.clientY;
		const delta = ((at - drag.origin) / drag.span) * drag.pair;
		const next = shifted(drag.from, drag.index, delta, drag.minRatios);
		// The two children share the span as they share the pair's ratio.
		const px = (next[drag.index] / drag.pair) * drag.span;
		const stop = drag.stops.reduce((a, b) => (Math.abs(b - px) < Math.abs(a - px) ? b : a), Infinity);
		const ratios =
			Math.abs(stop - px) < SNAP_PX + 0.5
				? shifted(drag.from, drag.index, (stop / drag.span) * drag.pair - drag.from[drag.index], drag.minRatios)
				: next;
		dragged.set({ ratios: { [split.id]: ratios } });
	}

	/** The drop: the tree takes the previewed ratios, once, and the panes redraw. */
	function up(split: Split) {
		const shown = $dragged;
		const floors = drag?.minRatios;
		const tall = drag?.tall;
		if (tall?.held !== undefined) cancelAnimationFrame(tall.held);
		drag = null;
		dragged.set(null);
		if (tall && shown?.tall !== undefined) {
			const screens = shown.tall;
			apply((l) =>
				Object.entries(shown.ratios).reduce((t, [id, r]) => setRatios(t, id, r), setTall(l, tall.tab, screens))
			);
		} else if (shown?.ratios[split.id]) apply((l) => setRatios(l, split.id, shown.ratios[split.id], floors));
		resizing.set(false);
	}

	/**
	 * Move `delta` of the split from child `index + 1` to child `index`,
	 * neither side below its floor — so what the drag shows is what the
	 * drop stores, and the drop moves nothing.
	 */
	function shifted(ratios: number[], index: number, delta: number, floors?: number[]): number[] {
		const next = [...ratios];
		const pair = next[index] + next[index + 1];
		const lo = Math.min(floors?.[index] ?? 0, pair);
		const hi = Math.max(lo, pair - (floors?.[index + 1] ?? 0));
		next[index] = Math.min(hi, Math.max(lo, next[index] + delta));
		next[index + 1] = pair - next[index];
		return next;
	}

	/** The arrows; in a tall layout a column's border and the foot push down by `NUDGE` of a screen. */
	function nudge(event: KeyboardEvent, split: Split, index: number, foot = false) {
		const across = split.direction === 'row' && !foot;
		const grow = across ? 'ArrowRight' : 'ArrowDown';
		const shrink = across ? 'ArrowLeft' : 'ArrowUp';
		const delta = event.key === grow ? NUDGE : event.key === shrink ? -NUDGE : 0;
		if (delta === 0) return;
		event.preventDefault();
		if (tallDrag(split, index, foot, 0)) {
			tallPreview(drag!.tall!, delta * drag!.tall!.screen);
			up(split);
			return;
		}
		if (foot) return;
		const floors = minRatios(split);
		apply((l) => setRatios(l, split.id, shifted(split.ratios, index, delta, floors), floors));
	}
</script>

<PaneFrame
	{pane}
	{canClose}
	root={pane.id === rootId}
	locked={fixed}
	{lone}
	kind={isSplit(content) ? undefined : content.kind}
>
	{#snippet children(peek, moves)}
		<!-- Every tab of the pane is mounted, the one in front and the ones
		     behind it (da-rjmg), so a swipe moves a picture already drawn.
		     The root's: the layouts it has opened (`opened`), and the one a
		     swipe in hand is bringing on (da-24fgb). In the tree's order, so
		     a switch moves no element, and a moved one loses its scroll. By
		     id and with `pane.active` too: the slot can be updated with a
		     newer `pane` than its `active`, and the tab in front must not
		     drop out for a frame and remount. -->
		{#each pane.id === rootId ? pane.tabs.filter((t, i) => i === peek || i === pane.active || opened.includes(t.id)) : pane.tabs as tab (tab.id)}
		{@const content = tab.content}
		{@const at = pane.id === rootId ? drawnAt(tab, tab === active || tab === pane.tabs[peek], epoch, behind) : epoch}
		<!-- A fitted tall root's panes take shares of the screen and never grow into the least height: it would be blank room to scroll (da_enphdctq). -->
		{@const fitted = tab.tall !== undefined && isSplit(content) && content.children.some((c) => c.fit)}
		{@const least = pane.id === rootId && isSplit(content) && !soleWidgetOf(tab) ? { ...legible(pane), ...(fitted && { height: 0 }) } : undefined}
		{@const tall = pane.id === rootId ? ((tab === active && $dragged?.tall) || tab.tall) : undefined}
		<TabBody
			active={tab === active}
			beside={tab === pane.tabs[peek]}
			moved={tab === active ? moves?.front : tab === pane.tabs[peek] ? moves?.beside : undefined}
			shy={pane.id === rootId ? lands(tab) - lands(active) : 0}
			{least}
			{tall}
			kept={pane.id === rootId}
			barred={pane.id === rootId && hidesPanel(active, paged) && !hidesPanel(tab, paged)}
			still={!!$editing && !isSplit(content) && (content.kind !== EMPTY_KIND || fixed) && !(KINDS[content.kind]?.modifies && !fixed)}
			lit={!fixed && !!$editing?.pane}
		>
			{#if isSplit(content)}
				{@const split = content}
				{@const grow = $dragged?.ratios[split.id] ?? split.ratios}
				<!-- A tall tab behind holds its height on its split (da-o7v14): its
				     box is one screen, and a swipe drew it squeezed into that until it
				     landed. 100% is the box's content, the screen the one in front's
				     `tall` counts in (TabBody.svelte), so it lands at the height drawn. -->
				<div
					class="split {split.direction}"
					class:tall={pane.id === rootId && tab.tall !== undefined}
					class:maximized={tab === active && big !== null}
					onfocusin={tab === active && big !== null ? hold : undefined}
					bind:this={splitEls[split.id]}
					data-split={split.id}
					style:--border="{BORDER}px"
					style:min-width={least && `${least.width}px`}
					style:min-height={tab !== active && tall
						? `max(${least?.height ?? 0}px, ${tall * 100}%)`
						: least && `${least.height}px`}
				>
					{#each split.children as child, i (child.id)}
						{#if i > 0}
							{#if fixed}
								<div class="border static" aria-hidden="true"></div>
							{:else}
								<!-- A focusable separator is a widget in ARIA (it carries a
								     value), which is what the keyboard needs it to be. -->
								<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
								<div
									class="border"
									role="separator"
									tabindex="0"
									aria-orientation={split.direction === 'row' ? 'vertical' : 'horizontal'}
									aria-valuenow={Math.round(grow[i - 1] * 100)}
									aria-valuemin="0"
									aria-valuemax="100"
									aria-label="resize"
									onpointerdown={(e) => down(e, split, i - 1)}
									onpointermove={(e) => move(e, split)}
									onpointerup={() => up(split)}
									onpointercancel={() => up(split)}
									onkeydown={(e) => nudge(e, split, i - 1)}
								></div>
							{/if}
						{/if}
						<div
							class="cell {named(child)}"
							class:fit={child.fit}
							style:--ratio={grow[i]}
							style:--floor="{split.direction === 'row' ? floor(child).width : floor(child).height}px"
						>
							<Layout pane={child} epoch={at} {rootId} locked={fixed} lone={pane.id === rootId && split.children.length === 1} />
						</div>
					{/each}
				</div>
				{#if pane.id === rootId && tab.tall !== undefined && !fixed}
					<!-- A tall layout's foot (da-py6pl): dragged down, its last pane grows. -->
					<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
					<div
						class="border foot"
						role="separator"
						tabindex="0"
						aria-orientation="horizontal"
						aria-label="grow the layout"
						aria-valuenow={Math.round(((tab === active && $dragged?.tall) || tab.tall) * 100)}
						aria-valuemin="100"
						aria-valuetext="{(((tab === active && $dragged?.tall) || tab.tall) as number).toFixed(1)} screens"
						style:--border="{BORDER}px"
						onpointerdown={(e) => down(e, split, split.children.length - 1, true)}
						onpointermove={(e) => move(e, split)}
						onpointerup={() => up(split)}
						onpointercancel={() => up(split)}
						onkeydown={(e) => nudge(e, split, split.children.length - 1, true)}
					></div>
				{/if}
			{:else if content.kind === EMPTY_KIND}
				{@const tabId = tab.id}
				<Pane title="empty">
					<div class="choose">
						<button type="button" class="control" use:act={'open'} onclick={() => void fillTab(tabId)}
							>{CHANGE}</button
						>
					</div>
				</Pane>
			{:else if KINDS[content.kind]}
				{@const widget = content}
				{@const kind = KINDS[content.kind]}
				{@const fold = kind.onChange}
				{@const key = keyOf($layout, tab.id)}
				<!-- What the widget is DRAWN from: the tree's settings with this
				     session's over them (da-vhwq, session.ts). A session setting
				     never reaches the tree, so a widget asks for neither — it is
				     handed one set of settings and cannot tell which is which. -->
				{@const settings = withSession(widget.settings, $session[key])}
				<!-- A widget that changes a setting of its own (nowview's − / +,
				     the strip's handle, the stats widget's range chips) says so
				     with `onchange`, and it lands in THIS SESSION, exactly where the menu's option
				     rows land — through the kind's `onChange`, which knows what
				     the callback's argument is. The layout hears of it only when the
				     reader asks («Save options with layout»), which is what makes
				     the layout safe from a widget's own in-body controls without
				     a guard on every one of them.

				     `fold` is given the settings as SHOWN, so a change folds onto
				     what this session already set rather than onto the tree
				     underneath it; `setSession` keeps only what differs from the
				     tree, so a setting moved back leaves nothing held.

				     `onsave` is the one door past that: a setting the widget writes
				     into the layout itself, as «Save options with layout» would that
				     one, the text widget's keep alone (da-v42x5). -->
				<!-- The tree is drawn before the CLI has answered (da-bhudz), with each
				     widget's last output over it; the widget itself mounts once the
				     bar can take a command, so the bar's own reads are not queued
				     behind every pane's. A `live` kind, which asks nothing, is
				     mounted at once and takes no copy (da-ch6oc): the copy,
				     dimmed, stayed over it until the queue ran dry, on the boot
				     and on every return to its root tab. -->
				<!-- Each in a boundary of its own (da-pdmc3), so a throw in one widget
				     is that pane's, never the page's: SvelteKit's boundary round the
				     page drew a bare «500 Internal Error» over every pane. A copy that
				     cannot be laid is dropped, and the widget draws; a widget that
				     throws says what threw, with a retry. -->
				{#if !kind.live}
					<svelte:boundary onerror={(e) => console.warn('the last visit’s copy could not be drawn:', e)}>
						<Stale id={widget.id} live={$ready} />
						{#snippet failed()}{/snippet}
					</svelte:boundary>
				{/if}
				{#if $ready || kind.live}
					<svelte:boundary onerror={(e) => console.error(e)}>
						<kind.component
							{...kind.props ? kind.props(settings) : { settings }}
							epoch={at}
							{key}
							{...kind.modifies && { modifying: !!$editing && !fixed }}
							onchange={(moved: unknown) =>
								fold &&
								(kind.modifies && $editing && !fixed
									? modifyWidget(tab.id, key, fold, moved)
									: setSession(key, widget.settings, fold(settings, moved), kind.passing))}
							onsave={(moved: unknown) => fold && modifyWidget(tab.id, key, fold, moved)}
						/>
						{#snippet failed(error, retry)}
							<Pane title={kind.meta.title}>
								<div class="failed" role="alert">
									<p>{failure(error)}</p>
									<button type="button" class="control" use:act={'show'} onclick={retry}>Retry</button>
								</div>
							</Pane>
						{/snippet}
					</svelte:boundary>
				{/if}
			{:else}
				<Pane title={content.kind}>
					<p class="quiet">no widget of kind “{content.kind}” in this build</p>
				</Pane>
			{/if}
		</TabBody>
		{/each}
	{/snippet}
</PaneFrame>

<style>
	.split {
		display: flex;
		flex: 1;
		min-width: 0;
		min-height: 0;
	}
	.split.row {
		flex-direction: row;
	}
	.split.column {
		flex-direction: column;
	}

	/* A maximize (da-x7xjg): the tree in the root's content laid out as it
	   was, all but the big pane's way up clipped to nothing (da-961be), and
	   the big pane shown over the root's whole box — a pane inside a nested
	   layout included, since a maximize into a small box is not one. Its
	   containing block is the root's section: every frame between them is
	   unpositioned while it is big, and the root's scroller too, which
	   neither scrolls nor clips it then. Its own ground covers the frames
	   that hold it. */
	:global(.root > .content:has(> .tab-body > .split.maximized)),
	.maximized :global(:is(section, .content):has(section.big)) {
		position: static;
	}
	.maximized :global(section.big) {
		position: absolute;
		inset: 0 0 var(--strip-rise, 0px);
		background: var(--ground);
	}
	.maximized :global([data-under]) {
		clip-path: inset(50%);
	}

	.cell {
		display: flex;
		flex-direction: column;
		flex: var(--ratio) 1 0px;
		min-width: 0;
		min-height: 0;
	}
	/* A pane its content sizes (`Pane.fit`, da-83y6w); in a tall root it is room
	   on top of the screens, which the others take their ratios of
	   (`--tall-height`, TabBody.svelte), and the tab grows by it. */
	.cell.fit {
		flex: 0 0 auto;
	}
	.split.column.tall:has(> .cell.fit) > .cell:not(.fit) {
		flex: 0 0 calc(var(--ratio) * var(--tall-height, 100%));
	}
	.row > .cell {
		min-width: var(--floor);
	}
	.column > .cell {
		min-height: var(--floor);
	}
	/* The least that shows a nowview's axis labels, which the rough patch's height took on a short phone (da_su5inevc); a column that scrolls has room. */
	@media (max-width: 720px) and (max-height: 700px) {
		.column:not(:has(> .cell.fit)) > .cell.nowview {
			min-height: 99px;
		}
	}
	/* `BORDER`, the one number the floors are worked out from. */
	.border {
		flex: 0 0 var(--border);
		touch-action: none;
		position: relative;
	}
	.row > .border {
		cursor: col-resize;
	}
	.column > .border,
	.foot {
		cursor: row-resize;
	}
	.border.static {
		cursor: default;
	}

	/* A border is a handle only in layout mode (da-vvcxc), and there it is
	   meant to be SEEN: a thick accent grip in the middle of the gap. The
	   gap is what a finger lands on. */
	.border:not(.static)::after {
		content: '';
		position: absolute;
		inset: 50% auto auto 50%;
		background: var(--accent);
		border-radius: 3px;
	}
	.row > .border:not(.static)::after {
		width: 4px;
		height: 3rem;
		transform: translate(-50%, -50%);
	}
	.column > .border:not(.static)::after,
	.foot::after {
		width: 3rem;
		height: 4px;
		transform: translate(-50%, -50%);
	}
	.border:hover::after,
	.border:focus-visible::after {
		background: var(--accent-bright);
	}
	.border:focus-visible {
		outline: none;
	}

	/* One centred button, and nothing else: an empty pane is a question,
	   not a menu (vividn, da-uyx1 — a grid of pills read as a fields widget).
	   Not `.empty`: a cell carries the class of what it shows (`named`), so
	   an empty tab's cell IS `.cell.empty` and this would centre the pane
	   itself inside it. */
	.choose {
		display: grid;
		place-items: center;
		block-size: 100%;
	}
	.choose button {
		min-block-size: 24px;
		padding: 0.3rem 0.9rem;
		color: var(--accent);
	}
	.choose button:hover,
	.choose button:focus-visible {
		color: var(--accent-bright);
		border-color: var(--accent);
	}

	.quiet {
		margin: 0;
		color: var(--quiet);
		font-style: italic;
	}
	.failed {
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: 0.5rem;
		color: var(--error);
	}
	.failed p {
		margin: 0;
	}
</style>
