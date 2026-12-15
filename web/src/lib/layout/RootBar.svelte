<!--
	The ROOT TABS ARE A BAR OF DESTINATIONS (da_ny50xf4t, vividn's design session of 2026-12-11): at the
	foot of a phone, under the input bar, and a side rail on a wide screen, each tab a larger, squarer
	button, an icon over its name (vividn: «you know what i mean here, many mobile apps do this»). It was
	at the top since da-mt32t (vividn, 2026-10-31: «let's move the tab bar back to the top, i don't like it
	at the bottom»), which this supersedes, vividn, 2026-12-11: «it didn't feel right then, though I think
	with the wider icon based tabs it will be nicer and more intuitive». A first visit's are Home, Fields,
	Collect, Analyze and Account & Sync (`DESTINATIONS`, icons.ts); a device's own tabs stay, each a destination.

	MORE is always last, outside the strip that scrolls: the one chooser (da-uyx1), everything else —
	settings, docs, backups, the person's own layouts, «New layout». What it opens is a PLACE (shell.ts):
	last on the bar, in italics, one at a time, staying when left, and tapping it in front keeps it there
	(da_1519fev6, as VS Code keeps a preview); a tap on it kept opens its menu. vividn: «When you open one that is not on the bottom bar, tapping it again opens the
	menu, and one of the options is "keep on bottom", after which it stays / if there are enough on the
	bottom eventually it starts scrolling, the last is always "more"».

	It is the pane title bar, formatted as a bar of the page (da-wjob): the ACTIVE tab is the button of
	the same `PaneMenu` a pane's title opens, from the same builder (`menu.ts`); an inactive tab just
	switches, and the arrow keys walk them. In normal mode its menu is the tab's own (da-bfqw4, `tabItems`):
	Choose another (in place), Modify, Save (Save & sync in a chain), Reset or Revert, Factory default, Save
	layout as, Layout settings (da_ny50xf4t: its name, its icon, whether the input bar shows), Reorder, Close.
	Save and Reset are marked while the tab is modified, which is what its orange dot points at. Revert opens
	the save's versions beside the bar, and `→ forward` undoes the last restore.

	MODIFY MODE (da-vvcxc, `mode.ts`) is entered HERE: a long press on the open tab let go where it was,
	its context menu — a right click, the menu key, Shift+F10 — or its menu's Modify; a preview is kept first
	(da_1519fev6), never modified while still one. The bar is hatched
	in the accent, the tab being modified wears ↺ and ✓ either side (da-00c29), the other tabs and More are
	dimmed and only drag, and the open tab opens `Change Widget`, `Split` (at the root a side of the whole
	layout, `addEdge`, da-a642), «Taller than the screen» (da-py6pl) and `Close tab`.

	A root tab is one COPY of its layout and has no privilege over a copy nested in a pane (da-crp5): the
	acts ask by the copy's TAB ID. A PREVIEW (da-xamd), and a place, is drawn in italics, and a tap on it in
	front keeps it (a save, for a link's preview). A tab DRAGGED along the bar moves there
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
	import { tick } from 'svelte';
	import { MediaQuery } from 'svelte/reactivity';
	import { currentDb } from '#lib/database.ts';
	import { run } from '#lib/run.ts';
	import { chainListArgv, pausedArgv } from '#lib/calls.ts';
	import { syncStates, syncs } from '#lib/sync.ts';
	import { ackNotice, expelDevice, noticeWords } from '#lib/syncView.ts';
	import { act } from '#lib/act.ts';
	import { ask, choose as chooseAnswer } from '#lib/confirm.ts';
	import { ARMED, arm, helping, helpsOf } from '#lib/help.ts';
	import { upgrade } from '#lib/upgrade.ts';
	import { updated } from '$app/state';
	import { choose, fillTab } from './chooser.js';
	import { apply, editing, layout, loaded } from './current.js';
	import { CHANGE, CLOSE, aimed, helpItems, tabItems, type Item } from './menu.js';
	import { accept, discard, enter, exits, onKey as onModeKey } from './mode.js';
	import { offers, widgetOptions } from './options.js';
	import { keyOf, session } from './session.js';
	import PaneMenu from './PaneMenu.svelte';
	import { ALIASES, PHONE_WIDTH } from './defaults.js';
	import { DESTINATIONS, ICONS, iconOf } from './icons.js';
	import { labelOf } from './registry.js';
	import { kitOf } from './store.js';
	import { activate, close, keepTab, modified, openBlank, openPlace, previews, resetLayout, resetWidget, restore, save, saveAs, shippedTree, showVersion, syncLayout, synced, taken, unlikeShipped, versions } from './shell.js';
	import { reorders } from './reorder.js';
	import { addEdge, moveTab, setRootKey, setTall } from './tree.js';
	import type { BarEdge, Tab } from './types.js';
	import { isSplit } from './types.js';
	import type { Toward } from './tree.js';

	let busy = $state(false);
	/** How many saves each layout has behind it, by name, as last read (`countSaves`). */
	let saves: Record<string, number> = $state({});
	/** Reads of them under way, which keep the bar `aria-busy`: the menu's Revert waits on them. */
	let counting = $state(0);
	let error = $state('');
	/** A wide screen, where the destinations are a rail down the side rather than a bar at the foot. */
	const wide = new MediaQuery(`(min-width: ${PHONE_WIDTH + 1}px)`);
	/** The active save's versions, newest first, while the list is open. */
	let trail: { version: number; modifyTime: string }[] | null = $state(null);

	/** The root's `Split`: an arrow is a side of the whole layout (`addEdge`). */
	const SIDE: Record<Toward, BarEdge> = { left: 'left', right: 'right', up: 'top', down: 'bottom' };

	const tabs = $derived($layout.root.tabs);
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
	 * which the database holds already. It alone names Save «Save & sync» (da-bfqw4).
	 */
	let sharing: boolean | null = $state(null);
	/** What was last read, by layout: a tab switch runs no command (layout-swipe.test.mjs), so it reads this. */
	const known = new Map<string, boolean | null>();
	$effect(() => {
		const of = holds && !preview && name !== undefined && kitOf(name) === null ? name : undefined;
		// Asked as the mode is entered, and once a tab is modified, where Save may say «Save & sync».
		const mode = $editing !== null && !$editing.pane;
		void endpoint;
		sharing = of === undefined ? null : (known.get(of) ?? null);
		if (of === undefined || !(mode || dirty) || (!mode && known.has(of))) return;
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
	const ready = $derived($loaded && !busy && counting === 0 && active !== undefined);

	/**
	 * MORE: the chooser, and what it came back with, opened as a place on the bar (`openPlace`) until it is
	 * kept. A widget kind opens its built-in one-widget layout, by the name `widgetInto` reaches it by
	 * (`ALIASES` in defaults.ts: `collect`, the widget, is not `collect`, the page); «New layout» is named
	 * first, and kept. Nothing is above a root tab, so nothing is refused here.
	 */
	async function more(): Promise<void> {
		const picked = await choose([], true);
		if (!picked) return;
		if ('blank' in picked) return named();
		await attempt(() => openPlace('layout' in picked ? picked.layout : (ALIASES[picked.kind] ?? picked.kind), true));
	}

	/**
	 * «New layout» (da-1a9fh): asked for a name until it is one nothing
	 * answers to yet — a taken one is said and asked again — then opened
	 * blank. Cancel creates nothing.
	 */
	async function named(question = 'Name the new layout:', verb = 'create', first = '', then = openBlank): Promise<void> {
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
		// What it did may have added a save, or moved the tab to a name that has some.
		void countSaves();
	}

	const doSave = () => attempt(async () => id !== undefined && save(id));

	/** Modified: back to the last save. Clean: the versions, to pick one. */
	const doRestore = () =>
		attempt(async () => {
			if (name === undefined || id === undefined) return;
			if (dirty) return restore(id);
			trail = trail ? null : await versions(name).catch(() => []);
		});

	const pick = (version?: number) =>
		attempt(async () => {
			if (id !== undefined) await restore(id, version);
			trail = null;
		});

	/** Back to the tree that shipped: the draft alone, so Restore is the way back (da-luwe). */
	const doReset = () => attempt(async () => id !== undefined && resetLayout(id));

	const doSaveAs = () =>
		attempt(async () => {
			if (id === undefined) return;
			const to = prompt('Save this layout as:', '')?.trim();
			if (!to) return;
			await saveAs(id, to);
		});

	/**
	 * How many saves the open layout has behind it: Revert is offered where
	 * there is one (da-bfqw4). A read is a CLI command, so it is made as the
	 * menu opens and after this bar's own acts, and never as a tab is
	 * switched to, which runs nothing (da-tajsm): a layout not read yet
	 * counts none until its menu opens.
	 */
	async function countSaves(): Promise<void> {
		const of = name;
		if (of === undefined) return;
		counting++;
		try {
			const trail = preview ? [] : await versions(of).catch(() => []);
			saves = { ...saves, [of]: trail.length };
		} finally {
			counting--;
		}
	}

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
	 * What the open tab's name opens. In NORMAL MODE, what the tab is saved
	 * as: the layout's acts — and on a tab that
	 * is a bare widget, that widget's reset and options first (da-ze1x).
	 *
	 * In MODIFY MODE (da-vvcxc), «all the down arrow actions» (vividn) — what
	 * the root `▾` held: `Change Widget`, `Split`, which at the root is a side
	 * of the whole layout (`addEdge`, da-a642), «Taller than the screen»
	 * (da-py6pl: the layout may grow past one screen and the page scrolls;
	 * off fits it back, each pane keeping its share), and `Close tab`, last.
	 * The ways out are the tab's ↺ and ✓ (da-00c29).
	 */
	const arrange = $derived([
		{ label: CHANGE, act: 'open' as const, run: () => id !== undefined && void fillTab(id) },
		{ label: 'Split', row: aimed('split: a new pane', (t) => apply((l) => addEdge(l, SIDE[t]))) },
		{
			label: 'Taller than the screen',
			toggled: active?.tall !== undefined,
			run: () => id !== undefined && apply((l) => setTall(l, id, active?.tall === undefined ? 1 : undefined))
		},
		{ label: 'Close tab', glyph: CLOSE, disabled: tabs.length < 2, run: () => close($layout.root.active) }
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
	const layoutSettings = $derived(
		holds && active !== undefined && id !== undefined
			? [
					{ label: 'Name…', act: 'open' as const, run: (): void => void named('Name this layout:', 'save', name ?? '', (to) => saveAs(id, to)) },
					{ label: 'Icon', list: icons },
					inputBar
				]
			: undefined
	);

	const reset = $derived(resetWidget(active));
	/** A bare widget's tour and guide (da-7dflk), after its options, as a pane's menu has them. */
	const helps = $derived(active && !isSplit(active.content) ? helpItems(helpsOf(active.content.kind)) : []);
	/** Move the open tab one place, the menu staying open on it (da-bfqw4); none at that end. */
	const bump = (by: number) => {
		const [from, to] = [$layout.root.active, $layout.root.active + by];
		return to < 0 || to >= tabs.length ? undefined : () => apply((l) => moveTab(l, l.root.id, from, to));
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
			: tabItems({
					choose: () => id !== undefined && void fillTab(id),
					modify: enter,
					widget: widgetItems,
					save: holds && dirty ? { run: doSave, sync: sharing === true } : undefined,
					reset: holds && dirty ? doRestore : undefined,
					revert: holds && (saves[name ?? ''] ?? 0) > 0 ? doRestore : undefined,
					factory: holds && active !== undefined && unlikeShipped(active, $session) ? doReset : undefined,
					saveAs: holds ? doSaveAs : undefined,
					settings: layoutSettings,
					left: bump(-1),
					right: bump(1),
					close: { disabled: tabs.length < 2, run: () => close($layout.root.active) }
				})
	);

	/** Another root tab; none in modify mode, whose other tabs are dimmed and still. */
	function go(index: number) {
		if (index === $layout.root.active || $editing) return;
		activate(index);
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
	const changed = $derived(renamed !== null || ($editing !== null && JSON.stringify($layout) !== JSON.stringify($editing.before)));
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
		...arrange.slice(0, -1),
		inputBar,
		...shareItem,
		...(holds ? [{ label: 'Save layout as', act: 'open' as const, run: doSaveAs }, reorder] : [reorder]),
		...widgetItems,
		...arrange.slice(-1)
	] satisfies Item[]);
	/** Enter is the toolbar's Save, or Back with nothing changed (mode.ts). */
	$effect(() => {
		exits.save = changed ? doLeave : discard;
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
				'\n\nTo manage devices, open Account & Sync on the bar. OK acknowledges this.';
			const picked = await chooseAnswer(text, ['OK', ...expels], 'not now', 'run');
			if (picked === null) return;
			const expelled = devices[expels.indexOf(picked)];
			if (expelled) await expelDevice(expelled.db, expelled.endpoint);
			for (const { db, n } of shown) await ackNotice(db, n);
		});

	/** Arrow keys walk the tabs; the tab focused is the tab shown. */
	async function onTabKey(event: KeyboardEvent, index: number) {
		const [back, on] = wide.current ? ['ArrowUp', 'ArrowDown'] : ['ArrowLeft', 'ArrowRight'];
		const next = event.key === on ? index + 1 : event.key === back ? index - 1 : null;
		if (next === null || next < 0 || next >= tabs.length || $editing) return;
		event.preventDefault();
		go(next);
		// After the tick: switching swaps which tab is the menu's button, so
		// the tab to focus is the one that is there once it has (da-9vtw).
		await tick();
		strip?.querySelectorAll<HTMLElement>('[role="tab"]')[next]?.focus();
	}

	let strip: HTMLElement | null = $state(null);

	/**
	 * Whatever moved it — a swipe, a tap, a key, a script — the tab in front
	 * is scrolled to the strip's middle, so its neighbours show either side
	 * as far as they fit (da-i0hbs, vividn: «the tab bar at the top should
	 * scroll with the active tab … and also possible to see what the next
	 * and previous tabs are»). The browser clamps at the ends, and a strip
	 * whose tabs all fit has nowhere to go.
	 */
	$effect(() => {
		void [$layout.root.active, tabs.length, $loaded];
		void tick().then(() => {
			const tab = strip?.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]');
			if (!strip || !tab) return;
			const [s, t] = [strip.getBoundingClientRect(), tab.getBoundingClientRect()];
			const behavior = matchMedia('(prefers-reduced-motion: reduce)').matches ? 'instant' : 'smooth';
			if (wide.current) strip.scrollTo({ top: strip.scrollTop + t.top - s.top - (s.height - t.height) / 2, behavior });
			else strip.scrollTo({ left: strip.scrollLeft + t.left - s.left - (s.width - t.width) / 2, behavior });
		});
	});

	/** A tab's marks: the dot's class, and the italics of a preview. */
	const marks = (tab: Tab, dots: Set<string>, shown: Set<string>) =>
		[dots.has(tab.id) ? 'modified' : '', tab.layout !== undefined && shown.has(tab.layout) ? 'preview' : '']
			.filter(Boolean)
			.join(' ');

	/** Pressed «↑ new», waiting for the CLI to be idle to reload; false again if it failed. */
	let upgrading = $state(false);

	/** A tab's word under its icon: its destination's, else what the tab is called. */
	const wordOf = (tab: Tab) => DESTINATIONS[tab.layout ?? '']?.label ?? labelOf(tab);
</script>

<svelte:window onkeydown={onModeKey} />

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
			disabled={upgrading}
			aria-label="New version: reload to update"
			title="New version: reload to update"
			data-help="A newer datum.day is out. Loads it, past every cache, once nothing is running or syncing; your data stays as it is."
			onclick={() => {
				upgrading = true;
				upgrade().catch(() => (upgrading = false));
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
	class="root-bar"
	class:rail={wide.current}
	class:modified={dirty}
	aria-busy={!ready}
	aria-label="layouts"
	data-layout-mode={$editing ? '' : undefined}
>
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
			move: (from, to) => apply((l) => moveTab(l, l.root.id, from, to)),
			hold: (tab) => tab.getAttribute('aria-selected') === 'true' && (enter(), true)
		}}
	>
		{#each $loaded ? tabs : [] as tab, i (tab.id)}
			{#if i === $layout.root.active && items.length > 0 && !(preview && !$editing)}
				<!-- The tab in front is the menu's button, a preview's a tap that keeps it; the others switch. -->
				<PaneMenu
					{items}
					onshow={countSaves}
					look="tab"
					label="menu of the {labelOf(tab)} layout"
					title="layout menu"
					data-help="The layout in front: choose another in its place, modify it, save it, reset it to its last save or revert to an earlier one, put it back to how it shipped, name it, give it an icon, hide the input bar on it, move it along the bar, or close it. Long press or right-click it to modify it too, where its panes are split, moved, resized and closed."
					role="tab"
					aria-selected="true"
					data-layout={tab.layout}
					tabindex="0"
					class={marks(tab, $modified, $previews)}
					onkeydown={(e: KeyboardEvent) => onTabKey(e, i)}
					>{@render face(tab)}</PaneMenu
				>
			{:else}
				<button
					type="button"
					role="tab"
					data-layout={tab.layout}
					class="control tab"
					class:modified={$modified.has(tab.id)}
					class:preview={tab.layout !== undefined && $previews.has(tab.layout)}
					aria-disabled={$editing ? 'true' : undefined}
					aria-selected={i === $layout.root.active}
					tabindex={i === $layout.root.active ? 0 : -1}
					onclick={() => (i === $layout.root.active && preview && !$editing ? keep() : go(i))}
					onkeydown={(e) => onTabKey(e, i)}
				>
					{@render face(tab)}
				</button>
			{/if}
		{/each}
	</div>
	<!-- More, always last (da_ny50xf4t). -->
	<button type="button" class="control tab more" use:act={'open'} aria-label="more" title="more" disabled={!!$editing}
		data-help="Everything that is not on the bar: settings, docs, backups, the tutorial, your own layouts, a new blank one you name, or a single widget on its own. What it opens shows in italics at the end of the bar until something else opens there; a tap on it in front keeps it."
		onclick={more}>{@render icon('more')}<span class="word">More</span></button
	>
	{#if trail && !dirty}
		<ul class="versions">
			{#if trail.length}
				<li><button type="button" onclick={() => pick()}>→ forward</button></li>
			{:else}
				<li>not saved yet</li>
			{/if}
			{#each trail as v (v.version)}
				<li>
					<button type="button" onclick={() => pick(v.version)}
						>v{v.version} · {new Date(v.modifyTime).toLocaleString()}</button
					>
				</li>
			{/each}
		</ul>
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
					{#if at > 0 || factory}<button type="button" class="control step" aria-label="a later version" title="lay out the version saved after" onclick={() => step(-1)}>→</button>{/if}
				</span>
			{/if}
			{#if shipped}
				<button type="button" class="control factory" title="lay out the layout as datum ships it, to keep with Save" onclick={doFactory}>Factory default</button>
			{/if}
		</span>
		<span class="exits">
			{#if changed}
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

{#snippet face(tab: Tab)}
	{@render icon(iconOf(tab))}<span class="word">{wordOf(tab)}{#if $modified.has(tab.id)}<span class="dot" title="modified">•</span>{/if}</span>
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
	   screen's left. `grid-area` places it in the shell (routes/+layout.svelte). */
	.root-bar {
		grid-area: rail;
		position: relative;
		display: flex;
		align-items: stretch;
		gap: 2px;
		min-width: 0;
		min-height: 0;
		padding: 2px 4px;
		background: var(--ground);
		border-top: 1px solid var(--rule);
	}

	.root-bar.rail {
		flex-direction: column;
		padding: 4px 2px;
		border-top: none;
		border-right: 1px solid var(--rule);
	}

	/* The strip scrolls once the destinations outgrow it; More stays put after it. */
	.tabs {
		display: flex;
		gap: 2px;
		flex: 1 1 auto;
		min-width: 0;
		min-height: 0;
		overflow: auto hidden;
		scrollbar-width: none;
	}

	.rail .tabs {
		flex-direction: column;
		overflow: hidden auto;
	}

	.root-bar.rail :global(.tab) {
		flex: none;
		inline-size: 4.25rem;
	}

	/* A destination: an icon over its word, larger and squarer than a pill. The active one is a
	   PaneMenu's button, which carries `.control.tab` from its `look` too, so both are the same. */
	.root-bar :global(.tab) {
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 2px;
		flex: 1 0 3.5rem;
		max-inline-size: 5rem;
		block-size: 3.25rem;
		padding: 0 2px;
		border-color: transparent;
		border-radius: 10px;
		font-size: 0.7rem;
		letter-spacing: 0.02em;
		white-space: nowrap;
	}

	/* Two lines at most, so «Account & Sync» (da_k4l1qvkr) reads whole on a phone's tab and in the rail. */
	.root-bar :global(.tab .word) {
		display: -webkit-box;
		-webkit-box-orient: vertical;
		-webkit-line-clamp: 2;
		line-clamp: 2;
		max-inline-size: 100%;
		overflow: hidden;
		white-space: normal;
		text-align: center;
		line-height: 1.1;
	}

	.root-bar :global(.tab .icon) {
		fill: none;
		stroke: currentColor;
		stroke-width: 1.8;
		stroke-linecap: round;
		stroke-linejoin: round;
	}

	/* The tab in front says so, its icon on a tint of the accent. */
	.root-bar :global(.tab[aria-selected='true']) {
		color: var(--accent);
		background: color-mix(in srgb, var(--accent) 16%, transparent);
	}

	.root-bar :global(.tab:hover),
	.root-bar :global(.tab:focus-visible) {
		color: var(--accent-bright);
	}

	/* More is always last: after the strip, at the bar's end. */
	.more {
		position: relative;
		flex: none;
		inline-size: 3.5rem;
	}

	/* Its `›` (#lib/act.ts: it opens the chooser) beside the icon, not a line of its own. */
	.more:global([data-act='open'])::after {
		position: absolute;
		inset-block-start: 0.6rem;
		inset-inline-end: 0.2rem;
	}

	.rail .more {
		margin: auto 0 0;
	}

	/* A tab being dragged (da-w19ny) rides over the others, and the tab it
	   would land beside wears an accent line on that side. */
	.tabs :global([data-dragging]) {
		position: relative;
		z-index: 1;
		cursor: grabbing;
	}

	.tabs :global([data-drop='before']) {
		box-shadow: inset 2px 0 0 var(--accent);
	}

	.tabs :global([data-drop='after']) {
		box-shadow: inset -2px 0 0 var(--accent);
	}

	.rail .tabs :global([data-drop='before']) {
		box-shadow: inset 0 2px 0 var(--accent);
	}

	.rail .tabs :global([data-drop='after']) {
		box-shadow: inset 0 -2px 0 var(--accent);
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
		box-shadow: 0 -1px 0 var(--accent);
	}

	.root-bar.rail[data-layout-mode] {
		box-shadow: 1px 0 0 var(--accent);
	}

	/* What modify mode cannot change is dimmed (da-00c29): the other tabs and More. */
	.root-bar[data-layout-mode] .tabs :global(.tab[aria-selected='false']),
	.root-bar[data-layout-mode] .more {
		opacity: 0.4;
	}

	.tabs.dim {
		opacity: 0.4;
	}

	/* Modify mode's toolbar (da_ivka0y1y): over the input bar at the page's foot, and on a phone over the
	   destinations under it too, by a negative margin up its row, so the page under it does not move. */
	.modify-bar {
		grid-area: pages;
		align-self: end;
		z-index: 5;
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
		grid-area: rail;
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
		opacity: 0.6;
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

	/* The save's versions, over the bar at a phone's foot, beside the rail on a wide screen. */
	.versions {
		position: absolute;
		bottom: 100%;
		left: 0;
		z-index: 10;
		margin: 0 0 0.3rem;
		max-block-size: calc(100cqh - 6rem);
		overflow-y: auto;
		padding: 0.3rem 0.6rem;
		list-style: none;
		background: var(--ground);
		border: 1px solid var(--rule);
		border-radius: 6px;
		white-space: nowrap;
		font-size: 0.85rem;
		color: var(--muted);
	}

	.rail .versions {
		bottom: auto;
		top: 0;
		left: 100%;
		margin: 0 0 0 0.3rem;
	}

	.versions button {
		background: none;
		border: none;
		padding: 0;
		font: inherit;
		color: var(--accent);
		cursor: pointer;
	}

	.versions button:hover {
		color: var(--accent-bright);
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
