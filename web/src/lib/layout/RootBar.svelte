<!--
	The ROOT TABS ARE A BAR OF DESTINATIONS (da_ny50xf4t, vividn's design session of 2026-12-11): at the
	foot of a phone, under the input bar, and a side rail on a wide screen, each tab a larger, squarer
	button, an icon over its name (vividn: «you know what i mean here, many mobile apps do this»). It was
	at the top since da-mt32t (vividn, 2026-10-31: «let's move the tab bar back to the top, i don't like it
	at the bottom»), which this supersedes, vividn, 2026-12-11: «it didn't feel right then, though I think
	with the wider icon based tabs it will be nicer and more intuitive». A first visit's are Home, Fields,
	Collect, Analyze and Sync (`DESTINATIONS`, icons.ts); a device's own tabs stay, each a destination.

	THE FIRST TABS THAT FIT, THE BRAND AMONG THEM (da_i6mpb36b, vividn, 2026-12-19: «moving the "datum" db selector
	and clock down into the tab bar on the bottom. In the center … we have the tab buttons be exactly 6 … the last tab
	button, has a 1/3 section top with ... on it, that let's you easily select which tab goes on the 6 button.
	Similarly, if something else opens a tab (like docs) it appears here as the 6th button», and later: «maybe
	leaving the number dynamic based on screen size is a good idea in general»). The tabs are one ordered list, and
	the bar shows it in PAGES (da_3bm7lfg2), `places` a page: on a phone `BAR_TABS`, half either side of the middle;
	on a wide screen the rail, as many as fit. A sideways swipe on the bar, a dot, a triangle beside the dots, or
	PageUp/PageDown on a tab turns the page, a swipe's following the finger (da_929e0508),
	round the ends where `wrapTabs` says. A resize changes only how many show. THE LAST ENTRY IS A «+» (da_18rftrrl), vividn, 2026-12-22: «the final entry in the tab bar list should be a +
	which let's you select a layout to go there … It should animate smoothly over the tab curve». It stands in the
	place after the last tab, on a page of its own where the last is full, and opens the chooser: every layout,
	and «+ New layout». A pick from off the bar is a tab in that place, the «+» sliding one on, its page turning with it.

	THE MIDDLE (da_t8tn2xum) of whatever page shows is the TEMPORARY TAB's, vividn, 2026-12-22: «let's have it open in
	between the two center ones on the tab bar, pushing them out just a bit. It can be slightly smaller and should have
	a dotted line around it. to keep it you can long press it to make it pop out and then stick it in the order where
	you like / it should auto close maybe 30s after you leave that tab. When it is closed, there can be a smaller ...
	button surrounded in a dotted line, that let's you open any tempoary tab you want». Whatever opens a layout from
	elsewhere opens it there (`swapIn`, shell.ts), as a pick from its «⋯» does. Its place is as wide with one or with
	none, vividn, 2026-12-24: «make it so that the other root tab pages don't shift around when a temporary page is
	loaded or not» (da_q7v3vjf7). This replaced the slot, the last place. In front, a tap on it opens the chooser, and
	while another tab is dragged the middle is a ✕ that closes the one let go on it (da_rdhya8ik), vividn,
	2026-12-24: «if you hold and drag a non-tempoarary page, the center dotted lines should expand and have an x icon on it»:
	from the «⋯»'s size to «exactly the same size as a tempoary tab» (2026-12-28, da_863v18k2). Over it the tab that is up
	is see-through and the bar is drawn without it (`gone`), «updated to how it will look like after that tab is removed».

	Where they are too narrow for words, each is its icon alone («drop to just icons at some point»). It replaced More,
	the places kept on the bar and the scrolling strip (da_fm0azkyp, da_1519fev6).

	It is the pane title bar, formatted as a bar of the page (da-wjob): the ACTIVE tab is the button of
	the same `PaneMenu` a pane's title opens, from the same builder (`menu.ts`); an inactive tab just
	switches, and the arrow keys walk them. In normal mode its menu is the tab's own (da-bfqw4, `tabItems`):
	«Modify layout» and «Choose layout», the chooser for that tab (da_i6mpb36b), the temporary tab's the chooser alone; the rest is modify mode's toolbar.

	MODIFY MODE (da-vvcxc, `mode.ts`) is entered HERE: a long press on the open tab let go where it was,
	its context menu — a right click, the menu key, Shift+F10 — or its menu's «Modify layout»; a preview is kept first
	(da_1519fev6), never modified while still one. The bar is hatched
	in the accent, the tab being modified wears ↺ and ✓ either side (da-00c29), the other tabs are
	dimmed and only drag, and the open tab opens `Change Widget`, `Split` (at the root a side of the whole
	layout, `addEdge`, da-a642) and «Taller than the screen» (da-py6pl).

	A root tab is one COPY of its layout and has no privilege over a copy nested in a pane (da-crp5): the
	acts ask by the copy's TAB ID. A PREVIEW (da-xamd), a link's or a new layout's, is drawn in italics, and a
	tap on it in front keeps it (a save). A tab DRAGGED along the bar moves there
	(da-w19ny, `reorder.ts`), down the rail too.

	THE TOP BAR, over the page: at its left «datum [beta]» over its version, and «? help» beside
	(da-hibn3: the commands widget's Help, so a page with no commands widget explains its next tap too;
	armed it reads «(click on something)», da-okj8i). vividn, 2026-12-11: «datum v3.2.xxxx with the [beta]
	badge below it / then put the help button next to it», and 2026-12-14: «datum [beta] on the first line, and
	the version number on the second line / the help button should say "? help"». The gear went: what it held is the Settings
	widget's (vividn: «there can be a dedicated settings tab/widget … but should contain more»). Its right
	side is the page's status: «↑ new» once a newer build is deployed (da-ylkin, da-qob64), an act's error,
	«sync paused» (da-wlbyx), a session's apply (da-a7oa4), and the ⚠ of a sync notice (da-8fucg).
-->
<script lang="ts">
	import { flushSync, tick } from 'svelte';
	import { MediaQuery } from 'svelte/reactivity';
	import { Tween, prefersReducedMotion } from 'svelte/motion';
	import { cubicOut } from 'svelte/easing';
	import { currentDb } from '#lib/database.ts';
	import { run } from '#lib/run.ts';
	import { chainListArgv, pausedArgv } from '#lib/calls.ts';
	import { syncStates, syncs } from '#lib/sync.ts';
	import { ackNotice, expelDevice, noticeWords } from '#lib/syncView.ts';
	import { act } from '#lib/act.ts';
	import { ask, choose as chooseAnswer } from '#lib/confirm.ts';
	import { ARMED, arm, helping, helpsOf } from '#lib/help.ts';
	import { upgrade, type Wait } from '#lib/upgrade.ts';
	import { updated } from '$app/state';
	import { fillTab, holdSaves, savesHeld } from './chooser.js';
	import { apply, editing, layout, loaded } from './current.js';
	import { CHANGE, aimed, helpItems, tabItems, type Item } from './menu.js';
	import Brand from '#lib/Brand.svelte';
	import DbPicker from './DbPicker.svelte';
	import { picking } from '#lib/dbPool.ts';
	import { accept, discard, enter, exits, onKey as onModeKey } from './mode.js';
	import { offers, widgetOptions } from './options.js';
	import { keyOf, session } from './session.js';
	import PaneMenu from './PaneMenu.svelte';
	import { PHONE_WIDTH, layoutTitle } from './defaults.js';
	import { DESTINATIONS, ICONS, SHIPPED, iconOf } from './icons.js';
	import { labelOf } from './registry.js';
	import { kitOf, type LayoutListing } from './store.js';
	import { BAR_TABS, activate, chooseInto, close, holdsWidget, keepTab, modified, open, openBlank, placeTab, previews, resetLayout, resetWidget, save, saveAs, shippedTree, showVersion, syncLayout, synced, taken, underway, versions, wrapTabs } from './shell.js';
	import { reorders } from './reorder.js';
	import { swallowTail } from '#lib/hold.ts';
	import { TAU } from '#lib/detent.ts';
	import { speedOver, tracked, type Sample } from '#lib/grip.ts';
	import { addEdge, setRootKey, setTall } from './tree.js';
	import type { BarEdge, Tab } from './types.js';
	import { isSplit } from './types.js';
	import type { Toward } from './tree.js';

	let busy = $state(false);
	let error = $state('');
	/** A wide screen, where the destinations are a rail down the side rather than a bar at the foot. */
	const wide = new MediaQuery(`(min-width: ${PHONE_WIDTH + 1}px)`);
	/**
	 * Where the six and the brand share less than this, each tab is its icon alone, its name its label and title
	 * (da_i6mpb36b, vividn: «drop to just icons at some point»). Measured: at 375px each tab is 46px and a word of
	 * seven letters («Collect», «Analyze») is 42px at the bar's type, in its 43px; under 368px it no longer fits whole.
	 */
	const narrow = new MediaQuery('(max-width: 367px)');

	/** The root's `Split`: an arrow is a side of the whole layout (`addEdge`). */
	const SIDE: Record<Toward, BarEdge> = { left: 'left', right: 'right', up: 'top', down: 'bottom' };

	let { keyboard = false }: { keyboard?: boolean } = $props();
	const tabs = $derived($layout.root.tabs);
	/** How many places fit down the rail, measured; the bottom bar's are `BAR_TABS`. */
	let fits = $state(BAR_TABS);
	/** Every tab by its index in the list; the pages' (`own`), and the temporary one, which is none of them. */
	const listed = $derived(tabs.map((tab, i) => ({ tab, i })));
	const own = $derived(listed.filter((b) => !b.tab.temp));
	const count = $derived(own.length);
	const temp = $derived(listed.find((b) => b.tab.temp));
	/**
	 * How many places a page shows (da_i6mpb36b, vividn, 2026-12-19: «leaving the number dynamic based on screen
	 * size»): at a phone's foot `BAR_TABS`, half either side of the brand; down the rail every tab, the «+» and the
	 * middle, or as many as fit, never fewer than the foot's while they fit. A resize changes only this, never the order.
	 */
	const places = $derived(wide.current ? Math.max(1, Math.min(fits - 1, Math.max(BAR_TABS, count + 1))) : BAR_TABS);
	/** A tab a drag has taken over to another page (da_h0gdlb52), where it stands until it is let go, and the page it came from. */
	let guest: { id: string; to: number; page: number } | null = $state(null);
	/** The tab over the middle's ✕ (da_863v18k2), as it stood in `bar`, and its index there: the bar closes up as if it were closed. */
	let gone: { tab: Tab; i: number; at: number; from: number } | undefined = $state.raw();
	const order = $derived.by(() => {
		const b = own.find((b) => b.tab.id === guest?.id);
		const all = b ? own.filter((o) => o !== b).toSpliced(guest!.to, 0, b) : own;
		return gone ? all.filter((o) => o.tab.id !== gone!.tab.id) : all;
	});
	/** THE PAGES (da_3bm7lfg2): the tabs, and the «+» after them, a page's places at a time. */
	const pages = $derived(Math.floor(order.length / places) + 1);
	/** The page shown: the tab in front's, until a swipe or a dot turns it; the temporary tab is on every one. */
	let turned = $state(0);
	const page = $derived(Math.min(turned, pages - 1));
	/** A number, so a write to the tree that leaves the front where it was turns no page back. */
	const front = $derived(own.findIndex((b) => b.i === $layout.root.active));
	$effect(() => {
		if (front >= 0) turned = Math.floor(front / places);
	});
	/** Turn to page `to`, if there is one; past an end goes round to the other where tabs wrap (`wrapTabs`). */
	const turn = (to: number) => {
		if ($wrapTabs) to = (to + pages) % pages;
		if (to >= 0 && to < pages && !$editing) turned = to;
	};
	/** Modify mode is the tabs': the database picker gives them back (da_mrpfl0fl). */
	$effect(() => {
		if ($editing) picking.set(false);
	});
	let nav: HTMLElement | null = $state(null);
	/** Down the rail: its height, less its padding (which holds the brand at its foot), in tabs (3.25rem and the 2px gap). */
	$effect(() => {
		if (!wide.current || !nav) return;
		const el = nav;
		const measure = () => {
			const rem = parseFloat(getComputedStyle(document.documentElement).fontSize);
			const style = getComputedStyle(el);
			const free = el.clientHeight - parseFloat(style.paddingTop) - parseFloat(style.paddingBottom);
			fits = Math.max(1, Math.floor((free + 2) / (3.25 * rem + 2)));
		};
		const watch = new ResizeObserver(measure);
		watch.observe(el);
		return () => watch.disconnect();
	});
	/** Turn the page under the tab that is up, taking it along; the temporary one is on every page. No wrapping round. */
	function turnWith(from: number, by: number): boolean {
		const { tab } = bar[from];
		const to = page + by;
		// The last page may hold the «+» alone, where only a tab more, the temporary one, has a place.
		if ($editing || to < 0 || to * places >= count + (tab.temp ? 1 : 0)) return false;
		guest = { id: tab.id, to: Math.min(to * places + (by > 0 ? places : 1), count) - 1, page: guest?.page ?? page };
		turned = to;
		flushSync();
		return true;
	}
	/** A dragged tab let go at `to` of the page shown, which stays shown, wherever the tab in front is. */
	async function drop(from: number, to: number) {
		const at = page * places + to;
		const placed = placeTab(bar[from].tab.id, at);
		guest = null;
		await tick();
		turned = Math.floor(at / places);
		await placed;
	}
	/** The tabs page `k` shows, each by its index in the list and where it stands, the temporary one in the middle. */
	const shownOn = (k: number) => {
		const on = order.slice(k * places, (k + 1) * places).map((b, p) => ({ ...b, at: stand(p) }));
		return temp ? on.toSpliced(half, 0, { ...temp, at: half }) : on;
	};
	/** One `gone` keeps its index, and so its element, which has the pointer. */
	const bar = $derived(gone ? shownOn(page).toSpliced(gone.from, 0, gone) : shownOn(page));
	/**
	 * How many places wide the middle is, slightly smaller than a tab, with a temporary tab or its «⋯» alike, so no
	 * other tab moves for one (da_q7v3vjf7). A row, down the rail.
	 */
	const middle = $derived(wide.current ? 1 : 0.85);
	/** Where the middle begins, in places: half the page's. */
	const half = $derived(Math.floor(places / 2));
	/** How many places the bar is across. */
	const across = $derived(BAR_TABS + middle);
	/** Where the page's `p`th place stands, past the middle or before it. */
	const stand = (p: number) => (p < half ? p : p + middle);
	/** Where the «+» stands on the last page, and where it is: a tab added, or one over the ✕, slides it there (`seat`), and nothing else does. */
	const spot = $derived(stand(order.length % places));
	const plus = new Tween(0, { easing: cubicOut });
	let counted = Infinity;
	$effect.pre(() => {
		const n = order.length;
		// Come from a page of its own, it has nowhere here to slide from.
		const slides = n > counted || (gone && (n + 1) % places);
		void plus.set(spot, { duration: slides && !prefersReducedMotion.current ? 350 : 0 });
		counted = n;
	});
	/**
	 * A tab's style at place `at`, a fraction while it slides (`reorder.ts`): where it stands, `size` places wide, of a
	 * bar `of` across, every one level (da_wf1dkjjt, vividn, 2026-12-23: «make all the tabs in the root bar now just
	 * level»). One lifted (`up`, da_zakusoko) is larger and raised.
	 */
	const seat = (at: number, up = 0, size = 1, of = across) =>
		// The rail's 2px is its gap.
		wide.current
			? `grid-area: ${Math.round(at) + 1} / 1; translate: 0 calc(${at - Math.round(at)} * (100% + 2px))`
			: `grid-area: 1 / 1; inline-size: ${(100 * size) / of}%; translate: ${(100 * at) / size}% ${-6 * up}px; scale: ${1 + 0.14 * up}`;
	/**
	 * THE TABS FOLLOW THE FINGER (da_929e0508), vividn, 2026-12-24: «add nice swiping animation between pages of the tab
	 * bar», «follow and have momentum». The pages stand side by side, each the bar's width: `off` is how far, in px, the
	 * page shown is from its place. A lift that turns the page counts `off` from the new one at once, and a spring
	 * brings it to 0 from the finger's speed. Under reduced motion `off` stays 0.
	 */
	let off = $state(0);
	/** The bar's width, as a swipe begins. */
	let span = $state(1);
	/** The page `by` from the one shown; below 0, there is none. */
	const beside = (by: number) => {
		const k = page + by;
		return pages > 1 && $wrapTabs ? ((k % pages) + pages) % pages : k < pages ? k : -1;
	};
	/** `off` as drawn: stretched, toward a side with no page. */
	const slid = $derived(beside(-Math.sign(off)) < 0 ? off / (2 + Math.abs(off) / 100) : off);
	/** The other pages in sight, by how many pages from the one shown. */
	const passing = $derived(slid ? [0, 1].map((n) => Math.floor(-slid / span) + n).filter((by) => by && beside(by) >= 0) : []);
	/** How far a touch goes sideways, and mostly sideways, before the tabs move with it, and before its lift can turn the page. */
	const SLOP = 6;
	const SWIPE = 40;
	/** The spring's time constant, in ms, critically damped: most of the way in 200. */
	const SPRING = 50;
	/** A touch on the bar, and, once it is a swipe, the `off` it began from. */
	let swipe: { id: number; x: number; y: number; from?: number; track: Sample[] } | null = null;
	let frame = 0;
	$effect(() => () => cancelAnimationFrame(frame));
	function swipeDown(e: PointerEvent) {
		// Not from a dot or the middle's «⋯», a small target, where a turn would be a surprise.
		if ((e.target as Element).closest('.dots, .opener') || $picking || $editing) return;
		if (e.pointerType === 'touch' && !swipe) swipe = { id: e.pointerId, x: e.clientX, y: e.clientY, track: tracked([], e.clientX, e.timeStamp) };
	}
	function swipeMove(e: PointerEvent) {
		if (!swipe || e.pointerId !== swipe.id) return;
		// A tab that is up is being moved, and turns no page.
		if (strip?.querySelector('[data-dragging]')) {
			// Lifted by a second finger, this one's swipe under way.
			if (swipe.from !== undefined) settle(0);
			swipe = null;
			return;
		}
		swipe.track = tracked(swipe.track, e.clientX, e.timeStamp);
		const dx = e.clientX - swipe.x;
		if (swipe.from === undefined) {
			if (Math.abs(dx) <= SLOP || Math.abs(dx) < 1.5 * Math.abs(e.clientY - swipe.y)) return;
			// Caught where a glide has it.
			cancelAnimationFrame(frame);
			swipe.from = off;
			span = nav!.clientWidth;
		}
		if (!prefersReducedMotion.current) off = swipe.from + dx;
	}
	function swipeUp(e: PointerEvent) {
		if (!swipe || e.pointerId !== swipe.id) return;
		const { x, from, track } = swipe;
		swipe = null;
		if (from === undefined) return;
		const lifted = e.type === 'pointerup';
		const dx = e.clientX - x;
		const speed = lifted ? speedOver(track, e.clientX, e.timeStamp) : 0;
		// Where its momentum would carry it: past half the bar, the way it went, is the next page.
		if (lifted && Math.abs(dx) >= SWIPE && Math.sign(dx) * (dx + speed * TAU) > span / 2) {
			swallowTail();
			const by = -Math.sign(dx);
			if (beside(by) >= 0) {
				turn(page + by);
				if (!prefersReducedMotion.current) off += by * span;
			}
		}
		if (off) settle(speed);
	}
	/** `off` to 0, going on from `speed` px/ms. */
	function settle(speed: number) {
		const [from, began] = [off, performance.now()];
		const step = (now: number) => {
			const t = Math.max(0, now - began);
			off = (from + (speed + from / SPRING) * t) * Math.exp(-t / SPRING);
			if (t < SPRING || Math.abs(off) > 0.5) frame = requestAnimationFrame(step);
			else off = 0;
		};
		frame = requestAnimationFrame(step);
	}
	const active = $derived(tabs[$layout.root.active] as Tab | undefined);
	const name = $derived(active?.layout);
	/** The acts work on THIS COPY of the layout (da-crp5): its tab id, not its name. */
	const id = $derived(active?.id);
	const dirty = $derived(id !== undefined && $modified.has(id));
	/**
	 * A PREVIEW (da-xamd): seeded from a link and italic, and written
	 * NOWHERE yet — not this device's open list, not a draft, not the layout
	 * store — so it is gone on a reload. A tap on it in front (`keep` below) is what writes it.
	 */
	const preview = $derived(name !== undefined && $previews.has(name));
	/** When this database's sync was paused, while it is (da-wlbyx). */
	const paused = $derived($syncStates[currentDb()]?.paused);
	/** This database's sync endpoint. */
	const endpoint = $derived($syncStates[currentDb()]?.endpoint);
	/**
	 * «Synchronize changes to this layout» (da_lir27l76): whether this layout's saves go into the database and
	 * so to its chain, or `null` where it is not offered: sync not set up here, or a layout a kit installed,
	 * which the database holds already.
	 */
	let sharing: boolean | null = $state(null);
	/** What was last read, by layout: a tab switch runs no command (layout-swipe.test.mjs), so it reads this. */
	const known = new Map<string, boolean | null>();
	$effect(() => {
		const of = holds && !preview && name !== undefined && kitOf(name) === null ? name : undefined;
		// Asked as the mode is entered, whose `⋯` offers it.
		const mode = $editing !== null && !$editing.pane;
		void endpoint;
		sharing = of === undefined ? null : (known.get(of) ?? null);
		if (of === undefined || !mode) return;
		void (async () => {
			const on = syncs(await run(chainListArgv())) ? await synced(of) : null;
			known.set(of, on);
			if (name === of) sharing = on;
		})().catch(() => {});
	});
	const shareItem = $derived(
		sharing === null || name === undefined
			? []
			: [
					{
						label: 'Synchronize changes to this layout',
						toggled: sharing,
						run: (): void => {
							const [of, on] = [name, !sharing];
							void attempt(async () => (await syncLayout(of, on), known.set(of, on), name === of && (sharing = on)));
						}
					}
				]
	);
	/** How far a sync session's apply is, while one runs (da-a7oa4). */
	const applying = $derived($syncStates[currentDb()]?.applying);
	/**
	 * The sync notices nobody has acknowledged (da-8fucg), of every database
	 * a tab is on: each one's sync leader reads them and says so to every
	 * tab, as it does `paused`. A database no tab is on has no endpoint
	 * running, so nothing joins it unseen, and its old notices are said
	 * again when it is opened.
	 */
	const noticed = $derived(Object.values($syncStates).flatMap((s) => (s.notices ?? []).map((n) => ({ db: s.db, n }))));

	/**
	 * The widget's own options, inline (da-vhwq), for a root tab that IS a
	 * bare widget, a kind with no layout of its own (`widgetInto`): it has
	 * no pane, so this menu is the only door to them. A layout of one
	 * widget holds it in a pane, whose menu has them (da-7nh4l). The scope a session setting is held against is
	 * the layout this tab names, which is the outermost there is.
	 */
	const sessionOf = $derived(keyOf($layout, id ?? ''));
	const held = $derived($session[sessionOf] ?? {});
	const options = $derived(widgetOptions(active, held, sessionOf, $offers));
	/** Loaded, and no act in flight: what a test waits for before pressing. */
	const ready = $derived($loaded && !busy && active !== undefined);

	/**
	 * THE CHOOSER (da_i6mpb36b; a grid since da_txwrkvpt, vividn, 2026-12-24: «make the menu take up the full width,
	 * and show nice icons with labels in a grid … Include ones that are already in the tab bar»): a tile a layout, its
	 * icon over its name — the shipped ones (`SHIPPED`), the person's saves, the kits' and any other a tab holds — and
	 * «+ New layout» last, a blank one in modify mode (`openBlank`). vividn, 2026-12-14: «keep individual widgets out of
	 * this menu». A pick is the temporary tab from the middle's «⋯», and from a tab's «Choose layout» takes that tab's
	 * place; one on the bar already goes to its tab. «The menu should be preknown before hand and drawn immediately and
	 * compeletely»: it reads nothing, and draws what was held (`savesHeld`) as it opened, so no tile arrives under a finger.
	 */
	$effect(holdSaves);
	let saves: LayoutListing[] = $state([]);
	const hold = () => (saves = $savesHeld);
	const tiles = $derived.by(() => {
		const rows = new Map<string, { name: string; tab?: Tab; label: string; icon: string; aside?: string }>();
		const add = (name: string, label: string, icon?: string, aside?: string) => {
			const tab = tabs.find((t) => t.layout === name);
			if (!rows.has(name)) rows.set(name, { name, tab, label, icon: iconOf(tab ?? { layout: name, icon }), aside });
		};
		for (const n of SHIPPED) add(n, DESTINATIONS[n]?.label ?? layoutTitle(n));
		for (const l of saves) add(l.name, l.name, l.icon, l.source.startsWith('kit:') ? l.source.slice(4) : undefined);
		for (const t of tabs) if (t.layout !== undefined) add(t.layout, wordOf(t));
		return [...rows.values()];
	});
	/** For root tab `at`, the «+»'s place past the last, or, with none, the middle (`chooseInto`); `then` once a layout picked is there. */
	const chooser = (at?: number, then?: () => Promise<void>): Item[] => [
		...tiles.map(({ name, tab, ...tile }) => ({
			...tile,
			key: `layout:${name}`,
			tile: true as const,
			on: !!tab,
			title: tab && 'on the bar',
			// A layout put in front, as a modal would be: so it says open, and wears ›; the one in front is there already.
			act: tab && tab === active ? undefined : ('open' as const),
			run: () => void attempt(() => (tab ? open(name).then(toFront) : chooseInto(at, name).then(then)))
		})),
		{ label: 'New layout', glyph: '+', tile: true, act: 'open' as const, run: () => void attempt(() => openBlank(at)) }
	];
	/** The page turned to the tab in front, which may have been in front before, another page showing. */
	const toFront = () => {
		if (front >= 0) turned = Math.floor(front / places);
	};
	/** The page turned to the «+», after the tick that turns it to the tab just added; a new layout's stays, for modify mode. */
	const follow = async () => {
		await tick();
		turned = pages - 1;
	};

	/** A layout's name, asked until it is one nothing answers to yet — a taken one is said and asked again. */
	async function named(question: string, verb: string, first: string, then: (to: string) => Promise<unknown>): Promise<void> {
		let [said, last] = [question, first];
		for (;;) {
			const to = await ask(said, verb, last);
			if (to === null || to === first) return;
			if (!(await taken(to))) return attempt(() => then(to));
			[said, last] = [`«${to}» is taken. ${question}`, to];
		}
	}

	async function attempt(job: () => Promise<unknown>): Promise<void> {
		busy = true;
		error = '';
		try {
			await job();
		} catch (e) {
			error = e instanceof Error ? e.message : String(e);
		} finally {
			busy = false;
		}
	}

	const doSaveAs = () =>
		attempt(async () => {
			if (id === undefined) return;
			const to = prompt('Save this layout as:', '')?.trim();
			if (!to) return;
			await saveAs(id, to);
		});

	/**
	 * The layout's acts belong to the layout the active tab HOLDS — and a
	 * root tab need not hold one: a tab can be a bare widget, which the tree
	 * allows and a pane tab given a widget from the chooser becomes
	 * (da-8o07). At the root that same choice lands the widget's built-in
	 * layout instead, so it keeps its acts (da-y2f6).
	 */
	const holds = $derived(name !== undefined && id !== undefined);

	/**
	 * A tap on the open tab while it is a preview keeps it (da_1519fev6, vividn, 2026-12-14: «for an unkept
	 * layout, a single tap on it should keep it, just like vs code»): it turns upright, and the next tap opens
	 * its menu. Keeping writes nothing into the tree.
	 */
	const keep = () => void attempt(async () => id !== undefined && keepTab(id));

	/**
	 * What the open tab's name opens. In NORMAL MODE «Modify layout» and «Choose layout» (`tabItems`, da_i6mpb36b).
	 *
	 * In MODIFY MODE (da-vvcxc), «all the down arrow actions» (vividn) — what
	 * the root `▾` held: `Change Widget`, `Split`, which at the root is a side
	 * of the whole layout (`addEdge`, da-a642), «Taller than the screen»
	 * (da-py6pl: the layout may grow past one screen and the page scrolls;
	 * off fits it back, each pane keeping its share). No `Close tab`: a tab is
	 * swapped (da_i6mpb36b), or dragged onto the middle's ✕ (da_rdhya8ik).
	 * The ways out are the tab's ↺ and ✓ (da-00c29).
	 */
	const arrange = $derived([
		{ label: CHANGE, act: 'open' as const, run: () => id !== undefined && void fillTab(id) },
		{ label: 'Split', row: aimed('split: a new pane', (t) => apply((l) => addEdge(l, SIDE[t]))) },
		{
			label: 'Taller than the screen',
			toggled: active?.tall !== undefined,
			run: () => id !== undefined && apply((l) => setTall(l, id, active?.tall === undefined ? 1 : undefined))
		}
	] satisfies Item[]);

	/**
	 * The layout's settings (da_ny50xf4t): its name, asked as a new layout's is and saved as «Save layout as»
	 * does, the old save kept: a page or device with it open still draws it (vremya on #2533); its icon (vividn: «you
	 * should be able to pick an icon for your own layout in that layouts settings»); and whether the input
	 * bar shows while it is in front («some of the "tabs", like the home screen would not have the input
	 * bar at all»). Icon and input bar are the tree's, as «Taller than the screen» is: Save writes them.
	 */
	const icons = $derived(
		active !== undefined && id !== undefined
			? // `default` is no key: the destination's icon, or the layout's, followed if that changes.
				['default', ...Object.keys(ICONS)].map((icon) => ({
					label: icon,
					checked: (active.icon ?? 'default') === icon,
					run: () => apply((l) => setRootKey(l, id, 'icon', icon === 'default' ? undefined : icon))
				}))
			: []
	);
	const inputBar = $derived({
		label: 'Input bar',
		toggled: active?.input !== false,
		run: (): void => {
			if (id !== undefined) apply((l) => setRootKey(l, id, 'input', active?.input === false ? undefined : false));
		}
	});
	const reset = $derived(resetWidget(active));
	/** A bare widget's tour and guide (da-7dflk), after its options, as a pane's menu has them. */
	const helps = $derived(active && !isSplit(active.content) ? helpItems(helpsOf(active.content.kind)) : []);
	/** Move the open tab one place, the menu staying open on it (da-bfqw4); none at that end. */
	const bump = (by: number) => {
		// The temporary tab is moved out of the middle, and so kept.
		const to = (front < 0 ? page * places + half : front) + by;
		return id === undefined || to < 0 || to >= own.length ? undefined : () => void placeTab(id, to);
	};
	const widgetItems = $derived([...(reset ? [{ label: 'Reset widget', run: reset }] : []), ...options, ...helps]);
	const reorder = $derived({
		label: 'Reorder',
		row: [
			{ text: '←', title: 'move this tab left', disabled: !bump(-1), stays: true as const, run: () => bump(-1)?.() },
			{ text: '→', title: 'move this tab right', disabled: !bump(1), stays: true as const, run: () => bump(1)?.() }
		]
	});
	const items = $derived(
		$editing
			? arrange
			: active?.temp
				? chooser()
				: tabItems({ modify: enter, choose: chooser($layout.root.active) })
	);

	/** Another root tab; none in modify mode, whose other tabs are dimmed and still. */
	function go(index: number) {
		if (!$editing) activate(index);
	}

	/**
	 * MODIFY MODE'S TOOLBAR (da_ivka0y1y), over the tab bar and the input bar, neither in use then. vividn,
	 * 2026-12-14: «the layout being modified can slide over to the left side … put boxes around the icon and
	 * the name of the layout (maybe with a small pencil icon in the corner) which you can tap to rename or change
	 * the icon», «on the right side … a green "save" button, and a red "cancel" button. If nothing has been
	 * changed then just have one button "Back" … Using the back button, should exit modify mode and discard
	 * changes». Its `⋯` holds the rest of the layout's settings and what the tab's menu held, so a phone, whose
	 * tabs it covers, loses no door. A rename waits for Save, which saves under the new name, the old save kept.
	 */
	let renamed: string | null = $state(null);
	$effect(() => {
		if (!$editing) renamed = null;
	});
	/**
	 * A new layout holding no widget yet (da_xfvu699q), vividn, 2026-12-14: «Until there is a widget in a layout,
	 * do not allow "save", just "cancel"».
	 */
	const unfilled = $derived(preview && active !== undefined && !holdsWidget(active));
	const changed = $derived(renamed !== null || dirty || ($editing !== null && JSON.stringify($layout) !== JSON.stringify($editing.before)));
	const doLeave = () =>
		attempt(async () => {
			if (holds && id !== undefined) await (renamed !== null && renamed !== name ? saveAs(id, renamed) : save(id));
			accept();
		});

	/**
	 * THE VERSION SELECTOR (da_wvwkgi0q), left of the exits. vividn, 2026-12-14: «show which version of the
	 * layout it is, with an arrow on the left side that lets you go back to previously saved versions. This
	 * should lay out the version for you to inspect above, and also changes the "save" button to be
	 * "revert"», and under it «a "factory default" button (only there for non custom layouts), that restores
	 * the default version for you to see without exiting modify mode». Each is laid out and written nowhere
	 * (`showVersion`, `resetLayout`): Save or Revert makes it the newest save, Cancel puts back what was.
	 */
	let saved: { version: number }[] = $state([]);
	/** Which of `saved` is laid out: 0 the newest, or what the mode was entered on. */
	let at = $state(0);
	/** Factory default laid out, which is no saved version. */
	let factory = $state(false);
	$effect(() => {
		const of = $editing && !$editing.pane && holds ? name : undefined;
		at = 0;
		factory = false;
		saved = [];
		if (of !== undefined) void versions(of).then((t) => void (name === of && (saved = t)), () => {});
	});
	const step = (by: number) =>
		attempt(async () => {
			const to = Math.max(at + by, 0);
			if (id === undefined || !saved[to]) return;
			await showVersion(id, to === 0 ? undefined : saved[to].version);
			at = to;
			factory = false;
		});
	const shipped = $derived(holds && name !== undefined && shippedTree(name) !== null);
	const doFactory = () => attempt(async () => id !== undefined && (await resetLayout(id), (at = 0), (factory = true)));

	const tools = $derived([
		...arrange,
		inputBar,
		...shareItem,
		...(holds ? [{ label: 'Save layout as', act: 'open' as const, run: doSaveAs }, reorder] : [reorder]),
		...widgetItems
	] satisfies Item[]);
	/** Enter is the toolbar's Save, or Back with nothing changed (mode.ts). */
	$effect(() => {
		exits.save = unfilled ? () => {} : changed ? doLeave : discard;
		return () => (exits.save = undefined);
	});
	/** Save or Back, focused as the mode is entered, so a keyboard is where the way out is. */
	let exitButton: HTMLButtonElement | null = $state(null);
	$effect(() => {
		if ($editing && !$editing.pane) void tick().then(() => exitButton?.focus({ preventScroll: true }));
	});

	/**
	 * The ⚠'s dialog (da-8fucg): each notice, where devices are managed, and
	 * an OK that acknowledges what it showed, as the Sync widget's OK does —
	 * and for each device that joined, an expel, should it not be the
	 * reader's (da-o9xdd), which acknowledges them too. Nothing is checked of
	 * an ack: one settles a device's rejoins with it, the next then has
	 * nothing to acknowledge, and whatever is left the leader says again, the
	 * ⚠ with it.
	 */
	const doNotices = () =>
		attempt(async () => {
			const shown = noticed;
			// One button a device, its admission and its rejoin alike; a label
			// two devices carry names its id as well.
			const byId = new Map<string, { db: string; label: string; endpoint: string }>();
			for (const { db, n } of shown)
				if ((n.kind === 'endpoint' || n.kind === 'rejoin') && n.endpoint) byId.set(`${db} ${n.endpoint}`, { db, label: n.label, endpoint: n.endpoint });
			const devices = [...byId.values()];
			const shared = (label: string) => devices.filter((d) => d.label === label).length > 1;
			const expels = devices.map((d) => `expel ${d.label}${shared(d.label) ? ` (${d.endpoint.slice(0, 8)})` : ''}`);
			const text =
				shown.map(({ db, n }) => noticeWords(db, n)).join('\n\n') +
				(devices.length ? '\n\nNot yours? Expel it, and it syncs no more.' : '') +
				'\n\nTo manage devices, open Sync on the bar. OK acknowledges this.';
			const picked = await chooseAnswer(text, ['OK', ...expels], 'not now', 'run');
			if (picked === null) return;
			const expelled = devices[expels.indexOf(picked)];
			if (expelled) {
				// It holds the vault's access too (da_7qwl86wl).
				const { alsoDisconnect, disconnectAll, theirGrant } = await import('#lib/dropbox.ts');
				const cut = await alsoDisconnect(expelled.label, [expelled.db]);
				if (!cut) return;
				const theirs = theirGrant((await expelDevice(expelled.db, expelled.endpoint)).stdout, cut.length > 0);
				const said = [await disconnectAll(cut), theirs].filter(Boolean).join(' ');
				if (said) await chooseAnswer(said, ['OK'], 'close', 'run');
			}
			for (const { db, n } of shown) await ackNotice(db, n);
		});

	/** Arrow keys walk the tabs; the tab focused is the tab shown. */
	async function onTabKey(event: KeyboardEvent, at: number) {
		const [back, on] = wide.current ? ['ArrowUp', 'ArrowDown'] : ['ArrowLeft', 'ArrowRight'];
		// PageUp and PageDown turn the page (da_3bm7lfg2); a modifier and an arrow are a tab's move (da_o2o415m8).
		if (event.key === 'PageDown' || event.key === 'PageUp') {
			event.preventDefault();
			turn(page + (event.key === 'PageDown' ? 1 : -1));
			return;
		}
		const next = event.key === on ? at + 1 : event.key === back ? at - 1 : null;
		if (next === null || next < 0 || next >= bar.length || $editing) return;
		event.preventDefault();
		go(bar[next].i);
		// After the tick: switching swaps which tab is the menu's button, so
		// the tab to focus is the one that is there once it has (da-9vtw).
		await tick();
		strip?.querySelectorAll<HTMLElement>('[role="tab"]')[next]?.focus();
	}

	let strip: HTMLElement | null = $state(null);
	/** A tab that can be closed is up, and whether it is over the middle's ✕ (`bin`), which closes it (da_rdhya8ik). */
	let carried: boolean | undefined = $state();
	let bin: HTMLElement | undefined = $state();

	/**
	 * How long the temporary tab stays once it is left, while a clock-like hand goes once round behind it (da_q7v3vjf7),
	 * vividn, 2026-12-24: «show a quick clock like sweep (maybe over 20 seconds or so, after which it automatically
	 * dismisses itself and goes back to the empty ... in dots».
	 */
	const LEFT_MS = 20_000;
	/** How far round the hand is, 0 to 1: a quarter at a time under reduced motion. */
	const swept = new Tween(0, { easing: (t) => (prefersReducedMotion.current ? Math.floor(t * 4) / 4 : t) });
	/** Its changes are the layout's draft, which opening it again shows; a preview's are kept nowhere, so one changed stays. */
	const undrafted = $derived(temp !== undefined && $modified.has(temp.tab.id) && $previews.has(temp.tab.layout ?? ''));
	const left = $derived(temp && temp.i !== $layout.root.active && !$editing && !undrafted ? temp.tab.id : undefined);
	$effect(() => {
		if (left === undefined) return;
		const sweep = () => {
			void swept.set(0, { duration: 0 });
			void swept.set(1, { duration: LEFT_MS });
		};
		sweep();
		// One held just then is let go first, and goes the next time round.
		const timer = setInterval(() => (strip?.querySelector('[data-dragging]') ? sweep() : close(tabs.findIndex((t) => t.id === left))), LEFT_MS);
		return () => clearInterval(timer);
	});

	/** A tab's marks: the dot's class, and the italics of a preview. */
	const marks = (tab: Tab, dots: Set<string>, shown: Set<string>) =>
		[dots.has(tab.id) ? 'modified' : '', tab.layout !== undefined && shown.has(tab.layout) ? 'preview' : '']
			.filter(Boolean)
			.join(' ');

	/** What a press on «↑ new» waits for, while it does (da_prs82rwd): said in its name and title, the button itself a spinning circle (da_g9b2e90u). */
	let upgrading: Wait | null = $state(null);
	const upgradeWords = $derived.by(() => {
		const far = applying ? `${applying.done.toLocaleString()} of ${applying.of.toLocaleString()}` : '';
		if (upgrading === 'command') return 'New version: reloads once the command under way has answered';
		if (upgrading === 'sync') return `New version: reloads once the sync’s step under way ends${far && ` (${far} applied)`}; the rest syncs after the reload`;
		return upgrading ? 'New version: reloading' : 'New version: reload to update';
	});

	/** A tab's word under its icon: its destination's, else what the tab is called. */
	const wordOf = (tab: Tab) => DESTINATIONS[tab.layout ?? '']?.label ?? labelOf(tab);
</script>

<!-- A swipe's lift is heard wherever it lands (pointer-lift.test.mjs). -->
<svelte:window onkeydown={onModeKey} onpointerup={swipeUp} onpointercancel={swipeUp} />

<header class="top-bar">
	<span class="brand" title="{__DATUM_VERSION__} · {__DATUM_COMMIT__}"
		><span><span class="word">datum</span> <span class="beta">beta</span></span><span class="version">v{__DATUM_VERSION__.replace(/-beta$/, '')}</span></span
	>
	{#if !$editing}
	<button
		type="button"
		class="control badge help"
		class:armed={$helping}
		data-command="help"
		aria-pressed={$helping}
		aria-label="help"
		title={$helping ? 'tap anything to have it explained; Help again for general help' : 'explain the next thing you tap'}
		onclick={arm}>{$helping ? ARMED : '? help'}</button
	>
	{/if}
	<span class="end">
	{#if !$editing && updated.current}
		<button
			type="button"
			class="control upgrade"
			use:act={'run'}
			disabled={!!upgrading}
			aria-label={upgradeWords}
			title={upgradeWords}
			data-help="A newer datum.day is out. Loads it, past every cache, once the command under way has answered; a sync under way goes on after. Your data stays as it is."
			onclick={() => {
				upgrade((wait) => (upgrading = wait)).catch(() => (upgrading = null));
			}}>↑ new</button
		>
	{/if}
	{#if error}<span class="error" role="alert">{error}</span>{/if}
	<!-- Sync paused (da-wlbyx) is loud: vividn calls it risky. Every tab hears
	     it from the database's sync leader, and a tap resumes. -->
	{#if paused}
		<button type="button" class="control paused" title="sync paused since {paused} — tap to resume" onclick={() => run(pausedArgv(false))}
			>sync paused</button
		>
	{/if}
	<!-- Any session's apply, not just a join's (da-a7oa4): each step holds the
	     database, so a command typed meanwhile waits, and this says why. -->
	{#if applying}
		<span class="syncing" role="status" title="a command typed meanwhile waits for the step under way"
			>syncing {applying.done.toLocaleString()} of {applying.of.toLocaleString()}</span
		>
	{/if}
	{#if noticed.length}
		<button
			type="button"
			class="control notices"
			use:act={'open'}
			aria-label="sync notices"
			title="a device joined, or the sync chain changed: tap to read"
			data-help="Something changed in a sync chain: a device joined, an admin was added, or the chain was unlocked. Tap to read it and acknowledge it."
			onclick={doNotices}>⚠</button
		>
	{/if}
	</span>
</header>

<nav
	bind:this={nav}
	class="root-bar"
	class:rail={wide.current}
	class:keyboard
	class:narrow={narrow.current && !wide.current}
	class:modified={dirty}
	class:sliding={slid !== 0}
	class:binning={carried}
	style:--pages={pages}
	style:--slid="{slid}px"
	aria-busy={!ready}
	aria-label="layouts"
	data-layout-mode={$editing ? '' : undefined}
	onpointerdown={swipeDown}
	onpointermove={swipeMove}
>
	<!-- THE BRAND (da_3ly03xq7): under the tabs, at the left on a phone (da_wf1dkjjt, vividn's design session of
	     2026-12-23), and at the rail's foot on a wide screen, where the clock stands before the prompt's box (PromptBar). -->
	<div class="brand-block" style:--len={currentDb().length}><Brand /></div>
	{#if $picking}
		<!-- The brand's ▴ (da_mrpfl0fl): the databases in the tabs' places, the brand kept. -->
		<DbPicker {places} seat={(p) => seat(p, 0, 1, BAR_TABS)} />
	{:else}
	<!-- A hold on the OPEN tab, let go where it was, or its context menu —
	     a right click, the menu key, Shift+F10 — enters modify mode
	     (da-vvcxc); a hold that moves still reorders (`reorder.ts`). -->
	<!-- At a widget's scope (da-k5hu5) the widget's pane wears the ↺ and ✓,
	     and the whole strip is dimmed and still. -->
	<div
		class="tabs"
		class:dim={!!$editing?.pane}
		inert={!!$editing?.pane}
		role="tablist"
		aria-orientation={wide.current ? 'vertical' : 'horizontal'}
		bind:this={strip}
		use:reorders={{
			tabs: '[role="tab"]',
			vertical: wide.current,
			places: bar.map((b) => b.at),
			temp: bar.findIndex((b) => b.tab.temp),
			size: middle,
			middle: half,
			seat,
			move: (from, to) => void attempt(() => drop(from, to)),
			turn: turnWith,
			back: () => {
				if (guest) turned = guest.page;
				guest = null;
			},
			carry: (over, from) => {
				carried = over;
				gone = over ? { ...bar[from!], from: from! } : undefined;
				// Drawn before the drag reads the places again.
				if (over !== undefined) flushSync();
			},
			bin: () => bin,
			close: async (from) => {
				const [{ i }, shown] = [bar[from], page];
				guest = null;
				close(i);
				// The page it was let go on stays shown, wherever the tab in front is.
				await tick();
				turned = Math.min(shown, pages - 1);
			},
			hold: (tab) => tab.getAttribute('aria-selected') === 'true' && (enter(), true)
		}}
	>
		{#each bar as { tab, i, at }, n (tab.id)}
			{#if !$loaded}
				<!-- Nothing drawn until the tree is. -->
			{:else if i === $layout.root.active && items.length > 0 && !(preview && !$editing)}
				<!-- The tab in front is the menu's button, a preview's a tap that keeps it; the others switch. -->
				<PaneMenu
					{items}
					look="tab"
					above={tab.temp}
					onshow={() => ($underway ? (go(i), false) : hold())}
					label="menu of the {labelOf(tab)} layout"
					title="layout menu"
					aria-label={narrow.current && !wide.current ? wordOf(tab) : undefined}
					data-help="The layout in front: modify it, or choose another layout for this tab (the temporary tab in the middle opens the choice at once). Long press or right-click it to modify it too. Modifying it is where its panes are split, moved, resized and closed, and where it is saved, renamed, given an icon, moved along the bar, or put back to an earlier version."
					role="tab"
					aria-selected="true"
					data-layout={tab.layout}
					tabindex="0"
					style={seat(at, 0, tab.temp ? middle : 1)}
					class="{marks(tab, $modified, $previews)} {tab.temp ? 'temp' : ''}"
					onkeydown={(e: KeyboardEvent) => onTabKey(e, n)}
					>{@render face(tab)}</PaneMenu
				>
			{:else}
				<button
					type="button"
					role="tab"
					data-layout={tab.layout}
					class="control tab"
					class:temp={tab.temp}
					class:modified={$modified.has(tab.id)}
					class:preview={tab.layout !== undefined && $previews.has(tab.layout)}
					aria-label={wordOf(tab)}
					title={narrow.current && !wide.current ? wordOf(tab) : undefined}
					aria-disabled={$editing ? 'true' : undefined}
					aria-selected={i === $layout.root.active}
					tabindex={i === $layout.root.active ? 0 : -1}
					style={seat(at, 0, tab.temp ? middle : 1)}
					onclick={() => (i === $layout.root.active && preview && !$editing ? keep() : go(i))}
					onkeydown={(e) => onTabKey(e, n)}
				>
					{@render face(tab)}
				</button>
			{/if}
		{/each}
	</div>
	<!-- The last entry (da_18rftrrl): a pick joins the tabs in its place. -->
	{#if $loaded && page === pages - 1}
		<PaneMenu items={chooser(tabs.length, follow)} look="tab" above onshow={hold} label="layouts for a new tab" aria-label="new tab" title="new tab" class="plus" disabled={!!$editing}
			style={seat(plus.current)}
			data-help="A new tab here: choose any layout, or make a new one; one on the bar already is opened there. The + moves one place on."
			>{@render cross()}</PaneMenu
		>
	{/if}
	<!-- No temporary tab: the middle opens one (da_t8tn2xum). -->
	{#if $loaded && !temp}
	<PaneMenu items={chooser()} look="plain" above onshow={hold} label="layouts to open" aria-label="open another layout" title="open another layout" class="opener" disabled={!!$editing}
		style={seat(half, 0, middle)}
		data-help="Shows every layout: settings, docs, backups, the CLI, the day view, your own, or a new blank one. One on the bar already is opened there; any other is a temporary tab here. It closes by itself 20 seconds after you leave it, as a hand sweeps round behind it. To keep it, hold it until it pops out and drop it where you want it among the tabs."
		><span>⋯</span></PaneMenu
	>
	{/if}
	<!-- Never the last tab's, nor in modify mode, whose tree is Save's to write. -->
	{#if carried !== undefined && !$editing && count > 1}
		<span class="closer" class:over={carried} bind:this={bin} style={seat(half, 0, middle)} aria-hidden="true"
			><span><svg viewBox="0 0 24 24" width="22" height="22"><path d="M6 6l12 12M18 6L6 18" /></svg></span></span
		>
	{/if}
	<!-- The pages a swipe brings past (da_929e0508): pictures, gone once the bar is at rest. -->
	{#each passing as by (by)}
		{@const k = beside(by)}
		<div class="tabs passing" aria-hidden="true" inert style:--slid="{slid + by * span}px">
			{#each shownOn(k) as { tab, i, at } (tab.id)}
				<span class="control tab {marks(tab, $modified, $previews)}" class:temp={tab.temp} class:front={i === $layout.root.active} style={seat(at, 0, tab.temp ? middle : 1)}>{@render face(tab)}</span>
			{/each}
			{#if k === pages - 1}<span class="control tab plus" style={seat(spot)}>{@render cross()}</span>{/if}
			{#if !temp}<span class="opener" style={seat(half, 0, middle)}><span>⋯</span></span>{/if}
		</div>
	{/each}
	{#if pages > 1}
		<!-- Which page (da_3bm7lfg2): quiet dots, each a button to its page. -->
		<div class="dots" role="group" aria-label="pages">
			{#each { length: pages } as _, k (k)}
				<button type="button" class="dot" class:on={k === page} aria-label="page {k + 1} of {pages}" aria-current={k === page ? 'page' : undefined} disabled={!!$editing} onclick={() => turn(k)}></button>
			{/each}
		</div>
		<!-- A triangle where there is a page that way (da_a4trxl0z), either side of the dots on a phone. -->
		{#each [-1, 1] as by (by)}
			{#if !$editing && ($wrapTabs || (page + by >= 0 && page + by < pages))}
				{@const label = by < 0 ? 'previous page of tabs' : 'next page of tabs'}
				<button type="button" class="turn" class:next={by > 0} aria-label={label} title={label} onclick={() => turn(page + by)}
					><svg viewBox="0 0 6 10" width="6" height="10" aria-hidden="true"><path d="M6 0L0 5l6 5z" /></svg></button
				>
			{/if}
		{/each}
	{/if}
	{/if}
</nav>

{#if $loaded && $editing && !$editing.pane && active}
	<div class="modify-bar" class:rail={wide.current} role="toolbar" aria-label="modify layout">
		<PaneMenu items={icons} look="plain" label="icon of the layout" title="change the icon" class="box icon-box" aria-label="change the icon"
			>{@render icon(iconOf(active))}<span class="pencil" aria-hidden="true">✎</span></PaneMenu
		>
		<button type="button" class="box name-box" use:act={'open'} disabled={!holds} aria-label="rename the layout" title="rename the layout"
			onclick={() => named('Name this layout:', 'rename', renamed ?? name ?? '', async (to) => void (renamed = to))}
			><span class="name">{renamed ?? wordOf(active)}</span><span class="pencil" aria-hidden="true">✎</span></button
		>
		<PaneMenu items={tools} look="badge" label="layout settings" title="layout settings" aria-label="layout settings">⋯</PaneMenu>
		<span class="pick">
			{#if saved.length}
				<span class="steps">
					<button type="button" class="control step" disabled={!saved[at + 1]} aria-label="an earlier version" title="lay out the version saved before" onclick={() => step(1)}>←</button>
					<span class="version" title="the saved version laid out">{factory ? 'factory' : `v${saved[at].version}`}</span>
					{#if at > 0 || factory || dirty}<button type="button" class="control step" aria-label={at > 0 || factory ? 'a later version' : 'the last save'} title={at > 0 || factory ? 'lay out the version saved after' : 'lay out the last save, without the changes kept on this device'} onclick={() => step(-1)}>→</button>{/if}
				</span>
			{/if}
			{#if shipped}
				<button type="button" class="control factory" title="lay out the layout as datum ships it, to keep with Save" onclick={doFactory}>Factory default</button>
			{/if}
		</span>
		<span class="exits">
			{#if unfilled}
				<button type="button" class="control exit cancel" bind:this={exitButton} title="discard the new layout (Escape): it saves once it holds a widget" onclick={discard}>Cancel</button>
			{:else if changed}
				<button type="button" class="control exit save" use:act={'run'} bind:this={exitButton} title={holds ? 'save the changes (Enter)' : 'keep the changes on this device (Enter): a tab of no layout has nothing to save'} onclick={doLeave}
					>{!holds ? 'Done' : at > 0 ? 'Revert' : 'Save'}</button
				>
				<button type="button" class="control exit cancel" title="discard the changes (Escape)" onclick={discard}>Cancel</button>
			{:else}
				<button type="button" class="control exit back" bind:this={exitButton} title="out of modify mode (Escape)" onclick={discard}>Back</button>
			{/if}
		</span>
	</div>
{/if}

{#snippet icon(name: string)}
	<svg class="icon" viewBox="0 0 24 24" width="22" height="22" aria-hidden="true"><path d={ICONS[name]} /></svg>
{/snippet}

{#snippet cross()}
	<svg class="icon" viewBox="0 0 24 24" width="22" height="22" aria-hidden="true"><path d="M12 4v16M4 12h16" /></svg>
{/snippet}

{#snippet face(tab: Tab)}
	<!-- No space before the icon: a tab's text begins with its word. -->
	{#if tab.id === left}<span class="sweep" aria-hidden="true" style:--swept="{swept.current}turn"></span
	>{/if}{@render icon(iconOf(tab))}<span class="word" aria-hidden={narrow.current && !wide.current ? 'true' : undefined}>{wordOf(tab)}{#if $modified.has(tab.id)}<span class="dot" title="modified">•</span>{/if}</span>
{/snippet}

<style>
	/* The top bar: the brand and the (?) at its left, the page's status at its right (`.end`). */
	.top-bar {
		grid-area: top;
		display: flex;
		align-items: center;
		gap: 8px;
		min-width: 0;
		/* A whole number of pixels, so the panes under it sit on the pixel grid (a 1px line at a box's
		   foot is clipped at a fractional one). */
		block-size: 2.25rem;
		padding: 0 0.5rem;
		background: var(--ground);
		border-bottom: 1px solid var(--rule);
	}

	/* «datum [beta]», the version under it (vividn, 2026-12-14). */
	.brand {
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: 1px;
		font-weight: 700;
		line-height: 1.1;
		white-space: nowrap;
	}

	/* In the database picker's face (vividn, 2026-12-14: «let's use the same font for datum that is used in
	   the db picker», Brand.svelte), at the weight it is vendored at. */
	.brand .word {
		font-family: 'Gemunu Libre', ui-rounded, 'Trebuchet MS', Verdana, sans-serif;
		font-weight: 300;
		font-size: 1.15rem;
		line-height: 1;
		letter-spacing: 0.02em;
	}

	.version {
		font-weight: 400;
		color: var(--muted);
		font-size: 0.8rem;
	}

	/* In the amber of its own the `beta` mark always wore (da-eue7y): no colour of the palette's. */
	.beta {
		padding: 1px 3px;
		border-radius: 2px;
		background: #f0b429;
		color: var(--page);
		font-size: 0.55rem;
		font-weight: 600;
		letter-spacing: 0.05em;
		text-transform: uppercase;
	}

	.end {
		display: flex;
		align-items: center;
		gap: 4px;
		margin-left: auto;
		min-width: 0;
		overflow: hidden;
	}

	/* The destinations: a bar at the foot of a phone, under the input bar, and a rail down a wide
	   screen's left. `grid-area` places it in the shell (routes/+layout.svelte). The brand is under the tabs at the
	   left, or at the rail's foot (da_3ly03xq7); each tab places itself (`seat`). */
	.root-bar {
		grid-area: rail;
		position: relative;
		display: grid;
		align-items: stretch;
		gap: 2px;
		min-width: 0;
		min-height: 0;
		padding: 2px 4px;
		background: var(--ground);
		border-top: 1px solid var(--rule);
	}

	.root-bar.rail {
		grid-template-columns: 4.75rem;
		/* A tab's, whatever is in it: else the row a dragged tab leaves shuts, and the ✕ goes from under the pointer
		   (da_863v18k2), and the «⋯»'s is shorter than a temporary tab's. */
		grid-auto-rows: 3.25rem;
		align-content: start;
		padding: 4px 2px calc(4px + var(--brand-room));
		border-top: none;
		border-right: 1px solid var(--rule);
	}

	/* THE PAGES' DOTS (da_3bm7lfg2): quiet, in the middle of the brand's row, or over the rail's tabs. Each is
	   a button 14px square, drawn as a 6px dot. A sideways swipe is the bar's own: no pan takes it. */
	.root-bar:not(.rail) {
		touch-action: pan-y pinch-zoom;
	}

	.dots {
		position: absolute;
		z-index: 3;
		inset-block-end: calc((var(--brand-room) - 14px) / 2);
		inset-inline-start: 50%;
		translate: -50%;
		display: flex;
	}

	.rail .dots {
		inset-block: 0 auto;
	}

	.dot {
		inline-size: 14px;
		block-size: 14px;
		padding: 4px;
		border: 0;
		background: var(--rule);
		background-clip: content-box;
		border-radius: 50%;
		cursor: pointer;
	}

	.dot.on {
		background-color: var(--ink);
	}

	/* THE PAGE ARROWS (da_a4trxl0z), ◂ and its mirror: either side of the dots on a phone, since the tabs fill the row
	   over them; on the rail a top corner each. */
	.turn {
		position: absolute;
		z-index: 2;
		inset-block-end: 0;
		inset-inline-start: calc(50% - var(--pages) * 7px - 2.75rem);
		inline-size: 2.75rem;
		block-size: var(--brand-room);
		display: flex;
		align-items: center;
		justify-content: center;
		border: 0;
		background: none;
		color: var(--muted);
		cursor: pointer;
		-webkit-tap-highlight-color: transparent;
	}

	.turn.next {
		inset-inline: auto calc(50% - var(--pages) * 7px - 2.75rem);
		scale: -1 1;
	}

	.rail .turn {
		inset-block: 0 auto;
		inset-inline-start: 0;
		inline-size: 17px;
		block-size: 44px;
		padding: 4px;
		align-items: flex-start;
		justify-content: flex-start;
	}

	.rail .turn.next {
		inset-inline: auto 0;
	}

	.turn:is(:hover, :focus-visible) {
		color: var(--accent-bright);
	}

	.turn path {
		fill: currentColor;
	}

	/* The tablist holds the tabs and draws nothing: each is a cell of the bar's grid. */
	.tabs {
		display: contents;
	}

	/* A swipe's pages (da_929e0508), by `transform`: a tab's `translate` is its place (`seat`). */
	.root-bar.sliding {
		overflow-x: clip;
	}

	.root-bar.sliding :global(:is(.tab, .opener)) {
		transform: translateX(var(--slid));
	}

	/* At a phone's foot (da_wf1dkjjt): the tabs, every one level, between two lines, and the brand's row under them,
	   `--nav-room` together (routes/+layout.svelte): change them together. */
	.root-bar:not(.rail) {
		--brand-room: 1.75rem;
		grid-template: calc(var(--nav-room) - var(--brand-room) - 1px) var(--brand-room) / minmax(0, 1fr);
		gap: 0;
		padding: 0 4px;
	}

	.root-bar:not(.rail)::after {
		content: '';
		grid-area: 2 / 1;
		align-self: start;
		margin-inline: -4px;
		border-top: 1px solid;
		border-color: inherit;
		pointer-events: none;
	}

	/* While the on-screen keyboard is up (da_qk7ed55i), vividn, 2026-12-22: «just hide the tabs and db selector». */
	.root-bar.keyboard:not(.rail) {
		display: none;
	}

	.root-bar:not(.rail) :global(.tab) {
		block-size: auto;
		border-block: 0;
		border-radius: 0;
	}

	/* A destination: an icon over its word, larger and squarer than a pill. The active one is a
	   PaneMenu's button, which carries `.control.tab` from its `look` too, so both are the same. */
	.root-bar :global(.tab) {
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 2px;
		min-inline-size: 0;
		block-size: 3.25rem;
		padding: 0 1px;
		border-color: transparent;
		border-radius: 10px;
		font-size: 0.62rem;
		letter-spacing: 0;
		white-space: nowrap;
	}

	/* Icons alone where the six are too narrow for words (`narrow`): the word is the tab's label and title. */
	.root-bar.narrow :global(.tab .word) {
		display: none;
	}

	/* Two lines at most, so a long tab name (a layout's own) reads whole on a phone's tab and in the rail; «Sync» (da_3cqrtd4x) needs one. */
	.root-bar :global(.tab .word) {
		display: -webkit-box;
		-webkit-box-orient: vertical;
		-webkit-line-clamp: 2;
		line-clamp: 2;
		max-inline-size: 100%;
		overflow: hidden;
		white-space: normal;
		/* A word wider than the tab goes on to the next line, never cut mid-letter (da_nkwc5fw1). */
		overflow-wrap: anywhere;
		text-align: center;
		/* Under about 1.2 the clip cuts the tall letters' tops (da_6hi3u1wj). */
		line-height: 1.25;
	}

	.root-bar :global(.tab .icon) {
		fill: none;
		stroke: currentColor;
		stroke-width: 1.8;
		stroke-linecap: round;
		stroke-linejoin: round;
	}

	/* The tab in front says so, its icon on a tint of the accent. */
	.root-bar :global(.tab:is([aria-selected='true'], .front)) {
		color: var(--accent);
		background: color-mix(in srgb, var(--accent) 16%, transparent);
	}

	.root-bar :global(.tab:hover),
	.root-bar :global(.tab:focus-visible) {
		color: var(--accent-bright);
	}

	/* The «+»: quieter than a tab. */
	.root-bar :global(.tab.plus:not([aria-expanded='true'])) {
		color: var(--muted);
	}

	/* THE MIDDLE (da_t8tn2xum): the temporary tab, and the «⋯» that opens one, each in a dotted outline of its own. */
	.root-bar :global(:is(.temp, .opener)) {
		position: relative;
		/* Over a tab sliding past it. */
		z-index: 1;
	}

	/* «settings» whole in the narrower tab. */
	.root-bar :global(.temp) {
		font-size: 0.55rem;
	}

	.root-bar :global(.temp:is([aria-selected='true'], .front)) {
		background: none;
	}

	.root-bar :global(.temp)::after,
	.root-bar :global(.opener span) {
		border: 1.5px dotted currentColor;
		border-radius: 10px;
	}

	.root-bar :global(.temp)::after,
	.sweep {
		content: '';
		position: absolute;
		z-index: -1;
		inset: 3px 6px;
	}

	.root-bar :global(.temp:is([aria-selected='true'], .front))::after {
		background: color-mix(in srgb, var(--accent) 16%, transparent);
	}

	.root-bar:not(.rail) :global(.temp)::after,
	.root-bar:not(.rail) .sweep {
		inset: 3px 0;
	}

	/* The hand's sweep (da_q7v3vjf7): the time left is lit, from the hand round to twelve. */
	.sweep {
		border-radius: 10px;
		background: conic-gradient(
			transparent calc(var(--swept) - 0.5deg),
			var(--accent) var(--swept) calc(var(--swept) + 4deg),
			color-mix(in srgb, var(--accent) 24%, transparent) calc(var(--swept) + 5deg)
		);
	}

	.root-bar :global(.opener) {
		display: flex;
		align-items: center;
		justify-content: center;
		padding: 0 1px;
		color: var(--muted);
		cursor: pointer;
	}

	.root-bar :global(.opener span) {
		inline-size: 100%;
		max-inline-size: 2rem;
		font-size: 1.1rem;
		line-height: 1.5rem;
		text-align: center;
	}

	.root-bar :global(.opener:hover),
	.root-bar :global(.opener[aria-expanded='true']) {
		color: var(--accent-bright);
	}

	/* The middle while a tab is dragged (da_rdhya8ik), a temporary tab's size (da_863v18k2): over the middle's own, and
	   under the tab that is up, which is see-through over it. */
	.closer {
		position: relative;
		z-index: 2;
		pointer-events: none;
	}

	/* As `.temp::after`, in by the tab's own 1px border. */
	.closer span {
		position: absolute;
		inset: 3px 1px;
		display: grid;
		place-items: center;
		border: 1.5px dotted currentColor;
		border-radius: 10px;
		color: var(--muted);
		background: var(--ground);
	}

	.rail .closer span {
		inset: 4px 7px;
	}

	.binning .tabs :global([data-dragging]) {
		opacity: 0.5;
	}

	.closer.over span {
		color: var(--error);
		background: color-mix(in srgb, var(--error) 20%, var(--ground));
	}

	.closer path {
		stroke: currentColor;
		stroke-width: 1.8;
		stroke-linecap: round;
	}

	/* THE BRAND, under the tabs (da_3ly03xq7). On a phone at the left, in an outline of the bar's line with a small
	   radius, no wider than its name wants (da_wf1dkjjt). */
	.root-bar {
		--brand-room: 1.6rem;
	}

	.brand-block {
		position: absolute;
		z-index: 2;
		inset-block-end: 2px;
		inset-inline-start: 8px;
		display: flex;
		justify-content: center;
		box-sizing: border-box;
		/* Clear of the arrows. */
		inline-size: min(50% - var(--pages) * 7px - 3.5rem, var(--len) * 0.52rem + 2.15rem);
		block-size: calc(var(--brand-room) - 4px);
		padding: 0 8px;
		border: 1px solid var(--rule);
		border-radius: 3px;
		/* A size container: the database's name, whatever its length, is fitted into it (Brand.svelte). */
		container-type: inline-size;
	}

	.rail .brand-block {
		inline-size: auto;
		inset-inline: 2px;
		inset-block-end: 4px;
		block-size: var(--brand-room);
		padding: 0 0.25em;
		border: 0;
	}

	/* The brand's whole height is its button, and on a phone the outline's whole width. */
	.brand-block :global(:is(.brand-menu, .brand)) {
		block-size: 100%;
	}

	.root-bar:not(.rail) .brand-block :global(:is(.brand-menu, .brand)) {
		inline-size: 100%;
		justify-content: center;
	}

	.root-bar:not(.rail) .brand-block :global(.brand)::before {
		content: '';
		position: absolute;
		inset: -3px -9px;
	}

	/* A tab being dragged (da-w19ny) rides over the others. */
	.tabs :global([data-lifted]) {
		position: relative;
		z-index: 7;
		cursor: grabbing;
	}

	/* Popped out of the bottom bar (da_zakusoko). */
	.root-bar:not(.rail) .tabs :global([data-lifted]) {
		border-radius: 10px;
		color: var(--accent-bright);
		background: color-mix(in srgb, var(--accent) 28%, var(--ground));
		filter: drop-shadow(0 0 1px var(--accent)) drop-shadow(0 4px 5px rgb(0 0 0 / 0.6));
	}

	/* LAYOUT MODE (da-vvcxc), very visibly: the bar is hatched and ruled in the accent, as the page is
	   (routes/+page.svelte), by a shadow rather than a wider border, so entering it moves nothing. */
	.root-bar[data-layout-mode] {
		background: repeating-linear-gradient(
			-45deg,
			color-mix(in srgb, var(--accent) 16%, var(--ground)) 0 6px,
			var(--ground) 6px 14px
		);
		border-color: var(--accent);
	}

	.root-bar.rail[data-layout-mode] {
		box-shadow: 1px 0 0 var(--accent);
	}

	/* What modify mode cannot change is dimmed (da-00c29): the other tabs, the «+» and the «⋯». */
	.root-bar[data-layout-mode] .tabs :global(.tab[aria-selected='false']),
	.root-bar[data-layout-mode] :global(:is(.plus, .opener)) {
		opacity: 0.4;
	}

	.tabs.dim > :global(*) {
		opacity: 0.4;
	}

	/* Modify mode's toolbar (da_ivka0y1y): over the input bar at the page's foot, and on a phone over the
	   destinations under it too, by a negative margin up its row, so the page under it does not move. */
	.modify-bar {
		grid-area: pages;
		align-self: end;
		/* Over a widget's own cover in modify mode (Collect's, z-index 5), which a layout with no input bar puts under it. */
		z-index: 15;
		display: flex;
		align-items: center;
		gap: 8px;
		min-width: 0;
		block-size: max(var(--input-height), calc(var(--bar-height) + var(--log-height, 0px)));
		padding: 4px 8px;
		background: repeating-linear-gradient(-45deg, color-mix(in srgb, var(--accent) 16%, var(--ground)) 0 6px, var(--ground) 6px 14px);
		border-top: 1px solid var(--accent);
	}

	.modify-bar:not(.rail) {
		grid-area: last / 1 / rail;
		align-self: stretch;
		block-size: auto;
		margin-block-start: calc(-1 * (var(--bar-height) + var(--log-height, 0px)));
	}

	/* The layout's icon and name, each a box with a pencil in its corner. */
	.modify-bar :global(.box) {
		position: relative;
		display: flex;
		align-items: center;
		flex: none;
		block-size: min(3rem, 100%);
		padding: 0 0.6rem;
		color: var(--accent);
		background: var(--ground);
		border: 1px solid var(--accent);
		border-radius: 8px;
		font: inherit;
		cursor: pointer;
	}

	.modify-bar :global(.icon-box .icon) {
		inline-size: 28px;
		block-size: 28px;
		fill: none;
		stroke: currentColor;
		stroke-width: 1.8;
		stroke-linecap: round;
		stroke-linejoin: round;
	}

	.name-box {
		flex: 0 1 auto;
		min-width: 0;
		font-size: 1.1rem;
		font-weight: 600;
	}

	.name-box .name {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.name-box:disabled {
		cursor: default;
		opacity: 0.6;
	}

	.modify-bar :global(.pencil) {
		position: absolute;
		inset-block-start: 1px;
		inset-inline-end: 2px;
		font-size: 0.6rem;
		line-height: 1;
	}

	/* The version selector over Factory default, just left of the exits. */
	.pick {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 2px;
		margin-inline-start: auto;
		font-size: 0.8rem;
	}

	.steps {
		display: flex;
		align-items: center;
		gap: 4px;
	}

	.step,
	.factory {
		padding: 0 0.4rem;
		font-size: inherit;
	}

	.pick .version {
		font-weight: 700;
		color: var(--accent);
	}

	/* Save and Cancel, or Back, at its right. */
	.exits {
		display: flex;
		gap: 6px;
	}

	.exit {
		flex: none;
		block-size: 2rem;
		padding: 0 0.8rem;
		font-weight: 700;
		color: var(--accent);
		border-color: var(--accent);
	}

	.exit.save {
		background: var(--track);
		border-color: var(--track);
		color: var(--page);
	}

	.exit.cancel {
		background: var(--error);
		border-color: var(--error);
		color: var(--page);
	}

	.dot {
		margin-left: 0.2rem;
		color: var(--warn);
	}

	/* A PREVIEW, and a place not kept, is italic (da-xamd): nothing about it is written down yet, and
	   A tap on it in front is what writes it. */
	.tabs :global(.preview) {
		font-style: italic;
	}

	/* «? help» is a pill filled with the accent (da-ylkin), its words the
	   page's ground on it, hovered too. Armed it is the brighter accent, with
	   a ring of it round the bar's ground. */
	.top-bar .help,
	.top-bar .help:hover:not(:disabled),
	.top-bar .help:focus-visible {
		flex: none;
		border-radius: 999px;
		background: var(--accent);
		border-color: var(--accent);
		color: var(--page);
		font-weight: 700;
		inline-size: auto;
		padding-inline: 0.5rem;
		white-space: nowrap;
	}

	.top-bar .help.armed {
		background: var(--accent-bright);
		border-color: var(--accent-bright);
		box-shadow: 0 0 0 2px var(--ground), 0 0 0 3px var(--accent-bright);
	}

	/* «↑ new» (da-ylkin, da-qob64, da-jq1g1): orange, vividn's color for it, which is the
	   palette's `--alarm`; filled, and its double outline drawn round the
	   fill with the bar's ground between the two lines. */
	.upgrade {
		flex: none;
		block-size: 24px;
		padding: 0 0.4rem;
		background: var(--alarm) padding-box;
		color: var(--page);
		font-weight: 700;
		white-space: nowrap;
	}

	/* `:global`, as every `[data-act]` rule: `use:act` writes the attribute,
	   which Svelte cannot see, so it would drop the rule as unused. */
	.upgrade:global([data-act='run']) {
		border: 3px double var(--alarm);
	}

	.upgrade:disabled {
		cursor: progress;
		opacity: 0.8;
		/* Pressed, a circle over its words, which keep its size (da_g9b2e90u). */
		position: relative;
		color: transparent;
	}

	.upgrade:disabled::after {
		content: '';
		position: absolute;
		inset: 0;
		margin: auto;
		box-sizing: border-box;
		inline-size: 14px;
		block-size: 14px;
		border: 2px solid var(--page);
		border-block-start-color: transparent;
		border-radius: 50%;
		animation: upgrade-spin 0.8s linear infinite;
	}

	@keyframes upgrade-spin {
		to {
			rotate: 1turn;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.upgrade:disabled::after {
			animation: none;
		}
	}

	/* The ⚠ (da-8fucg) is a pill and not a badge: it opens a dialog, and so
	   wears the `›` (#lib/act.ts). */
	.notices {
		flex: none;
		block-size: 24px;
		padding: 0 0.4rem;
		color: var(--warn);
		border-color: var(--warn);
		white-space: nowrap;
	}

	.paused {
		padding: 0 0.5rem;
		color: var(--page);
		background: var(--error);
		border-color: var(--error);
		font-weight: 600;
		white-space: nowrap;
	}

	.syncing {
		font-size: 0.75rem;
		color: var(--accent);
		white-space: nowrap;
	}

	.error {
		font-size: 0.75rem;
		/* Not `--error`: a lighter red, because this one is a line of words
		   on the bar rather than a mark on a control. */
		color: #ff7b7b;
		white-space: nowrap;
	}
</style>
