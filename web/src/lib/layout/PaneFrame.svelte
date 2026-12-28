<!--
	The frame of one pane: its bar — the maximize, its tabs, edit mode's
	buttons — and the swipe.

	A PANE is the holder (vividn's word); what it holds is in the slot. NO
	PANE WEARS A TITLE (da_vmp1152r, vividn's design session, 2026-12-11:
	«we remove the titles of the widget»). Its bar is the maximize, the tab
	strip where it has several tabs, and in edit mode a row of buttons.

	The MAXIMIZE is big (vividn: «right now it is almost invisible»), at the
	pane's upper right whatever edge its bar is on («Let's move the maximize
	button to the upper right side of the pane»), and wears the modified dot
	the title wore. A tap maximizes; a HOLD — the
	app's ONE hold (#lib/hold.ts), and its desktop twin, a right click —
	enters THIS pane's edit mode (`enter(pane.id)`, da-k5hu5), the door the
	title's hold and the menu's «Modify» were. The `contextmenu` the hold
	swallows is the maximize's alone: a right click on a pane's CONTENT
	still gets the browser's menu, which is where text is selected and
	copied.

	The TABS have a row of their own inside the frame, on the bar's edge,
	sharing its width with a plain line between them (vividn: «when there
	are tabs, actually section off the top part of the pane to have the tabs,
	simple vertical lines between them», «have the tabs take up the full
	width of the pane too, distributed»), and a tap on the open one
	renames it (vividn: «tapping on a tab name while it is already open could
	rename it maybe? We can start with that»).

	EDIT MODE — the pane's own, or the page's layout mode (`mode.ts`, da-vvcxc)
	— draws its acts as buttons along the top of the frame (vividn: «we can
	put buttons along the top of the widget frame»): Change Widget, Split,
	Break out, a `⋯` holding the whole list (`arranged`, menu.ts: Rename,
	`Widget options ▸` with what the pane IS — Reset widget, its own options,
	its layout's acts — and the rest), the `+` and the `×`, with ↺ and ✓ at
	either end in the pane's own edit mode. A pane not being edited has no
	menu at all. The bar's drag handle is gone (vividn: «once the title goes,
	there doesn't really need to be that»): nothing moves a bar, and one a
	stored layout put on another edge is drawn there still.

	The line is the edge the pane's `bar`
	names — top or bottom running across, left or right running DOWN with
	the words rotated (`writing-mode: vertical-rl`), and on the left turned
	round so it reads bottom-to-top like a book's spine (vividn, 15:39) —
	with what is on it gathered by `bar.align`. Edit mode's buttons are
	centred ON the outline, half out and half
	in, and the content is padded by nothing: the row lies over the top
	strip of what is underneath (vividn's third look, da-13bc — "just overlay
	it directly on the frame […] it can overlap slightly with the underlying
	display"). The row is as tall as its words and outlined like the frame
	(vividn's fourth look, da-om9v — "the widget titles bleed too much into
	other frames"): `ROW`, 16px, so the 8px that hang out fit the 8px gap
	and nothing lies over the neighbour. The badge is the row's height too,
	except under a coarse pointer, where a finger needs 24px and 4px of it
	still reach over. The bar itself takes no pointer, so the border
	between two panes is still grabbed right beside it.

	The maximize hangs over BOTH borders at the upper right, a little of it
	outside the pane on either axis and the rest over the content.

	A widget with title controls of its OWN — the custom pane's ✎ and the
	editor it opens, which is the only place its command can be written —
	draws them here: `Pane.svelte` moves them into `.own`, a box on the
	line after the tabs (da-ndjo).

	A pane whose tab holds a split rather than a widget is a HOLDER: no
	border, no background, and — with one tab — no bar at all: a box that
	is not there, since the children's own bars can split them (vividn's
	second look, da-2a5y: "they have their own ... button floating there,
	but aren't really necessary"). With two or more tabs it keeps its tab
	strip, as a row of its own, and the `+` after the last tab. It is
	`section.holder` rather than `section.pane` so that "the panes" — as
	the test harness and the rest of the app find them — remain exactly
	the ones with a thing in them.

	A tab carrying a LAYOUT is such a thing, whatever shape its content
	has (da-9puz): the layout is the boundary vividn drew, so it draws the
	frame and wears the layout's name (`labelOf`, registry.ts — the rule
	the root bar's tabs read too), where a holder made by splitting is
	scaffolding with no name of its own. Without that, choosing a layout
	of several panes for a tab spilled them loose into its space,
	indistinguishable from the panes around them. The panes inside keep
	their own frames, so the layout's is a second, outer line — which is
	what says where it begins and ends. The ROOT pane is the exception at
	the other end: it draws no bar of its own at all, however many tabs
	it has, and no box, because the shell draws the root's tabs as the
	page's tab bar (da-0a5o).

	A layout tab's frame is also where that layout's identity is worked
	(da-crp5): the acts the root bar draws for a root tab — save, restore,
	save as, and `Reset layout` where the layout is one that SHIPPED with
	datum (da-luwe) — are in its `⋯` when the tab holds a layout,
	whatever its depth, and the orange modified dot is on the maximize or
	the tab.

	Swiping across the content moves between tabs along the bar's axis:
	left/right under a horizontal bar, up/down under a vertical one. Touch
	only, and with the motion under the finger (da-kcmp). Whose the gesture
	is, is settled at the first move that commits an axis, by DIRECTION and
	not by what merely exists under the finger:

	  - a scroller between the finger and this frame's content box — or an
	    element declaring the axis its own with `data-pans` (the nowview's
	    band; a day strip's, but not at an end its `data-pan-stop` names) —
	    keeps the gesture while it can still go that way. At its
	    end it yields, which is vividn's rule: "when they reach the end then
	    allow swiping". A sideways scroll that runs out under the finger
	    yields there too, and the drag going on past the edge is the
	    frame's (da_7uxf3xht). Up and down, or over a `data-pans`, it is
	    read once, at the start, and the NEXT swipe moves the tab.
	  - a drag from selected text, a long press's word included, extends the
	    selection and never swipes, the window below included (da_7uxf3xht).
	  - else the innermost frame with a tab in the finger's direction takes
	    it and stops the event, so no frame above it moves too. A frame on
	    its LAST tab lets it through — which is how a swipe over a tabbed
	    pane reaches the root and moves the whole layout, the root's tabs
	    being the page's layouts (da-0a5o).
	  - the outermost frame along the axis, with no tab that way, takes it
	    too, and nothing above is left to let it through to (da-25qs9). vividn,
	    2026-10-31: «on the first and last tab, add an elastic effect for
	    trying to swipe further»: the tab follows the finger with resistance
	    (`give`) and goes back on release. With the Settings widget's «Wrap tabs when
	    swiping» on (`wrapTabs`, «maybe we have wrap be an option you can
	    enable»), the other end's tab comes on from the side the finger is
	    bringing it from, and lands.
	  - a touch on the frame itself — the nested inset, the root's page
	    margin — has nothing under it and is always the frame's: "always
	    allow swiping when swiping in the margins or along the frame".
	  - for `AGAIN_MS` after a frame's tab switch lands, a swipe along its
	    axis that has a tab to go to is that frame's wherever it starts,
	    ahead of scrollers, panners and tabbed panes inside — the root's
	    after a layout switch (da-d9p5m), vividn: "a swipe anywhere on the
	    new tab keeps switching tabs, even if otherwise a widget would have
	    taken that swipe internally". A run: a place the shell slides in
	    opens no window, and a swipe the window does not take ends it
	    (da-bgve9).
	  - the root's swipe strip (da-k5kwu), the page's foot under a finger, is
	    nothing but this frame: it is drawn outside the scroller, so it stays
	    where it is and holds nothing that could take the gesture. vividn,
	    2026-10-30: «the dedicated intertab swiping space».

	Then the tab and its neighbour move as ONE STRIP (da-24fgb): the tab
	the finger is bringing on is drawn beside the one in front, a box away,
	and the two follow the finger together; the release slides the strip
	the rest of the way and the neighbour lands where the tab was. At no
	instant is the box empty — vividn: "swiping between tabs or widgets
	still has an awkward nomans land between them, the swiping should go
	immediately between the two widgets without the blank space". The
	content box itself stays still and clips the strip, and nothing moves
	until the finger is past `SWIPE_PX`, so a short drag is still a touch.
	Every tab of a pane is mounted and drawn already (da-rjmg,
	`TabBody.svelte`), so what moves is a picture, not a mount; the root
	mounts only its layout in front, and the neighbour for as long as a
	gesture is in hand (`peek`).
-->
<script lang="ts" module>
	import { readable, writable } from 'svelte/store';
	import type { Pane, Tab } from './types.js';
	import { isSplit } from './types.js';
	import { helpsOf } from '#lib/help.ts';

	/**
	 * The bar's row, in pixels: the title's words (0.75rem at a line of
	 * 14px) and its 1px outline. The frame's `--row` and Layout.svelte's
	 * chrome both read it, so the floors follow the row drawn. Half of it
	 * hangs outside the outline, and must fit the gap between panes
	 * (Layout.svelte's `BORDER`).
	 */
	export const ROW = 16;

	/** The maximize's box (da_vmp1152r): the frame's one mark, a finger's under either pointer. */
	export const BIG = 24;

	/**
	 * The badge's box, in pixels — the frame's `--badge`: the row where the
	 * pointer is fine, a finger's 24px where it is coarse. Layout.svelte's
	 * chrome reads it too, so a tabbed holder's floor counts the strip a
	 * finger is given and not the one a mouse is (da-kpjn).
	 */
	export const badge = readable(ROW, (set) => {
		if (typeof matchMedia !== 'function') return;
		const coarse = matchMedia('(pointer: coarse)');
		const read = () => set(coarse.matches ? 24 : ROW);
		read();
		coarse.addEventListener('change', read);
		return () => coarse.removeEventListener('change', read);
	});

	/**
	 * The frame whose tab switched last, and until when a swipe across it
	 * is its own (da-d9p5m). One for the page, so a switch anywhere else
	 * ends it.
	 */
	let switched: { frame: object; until: number } | null = null;

	/**
	 * How far in from the root's frame a root tab's layout lands: a single
	 * pane inside the frame's 1px outline (`.pane`), a split on it.
	 */
	export const lands = (tab: Tab | undefined) => (tab && !isSplit(tab.content) ? 1 : 0);

	/**
	 * How long the strip takes to finish the swipe the finger started. The
	 * transition reads it as `--slide`, so the wait after the transform and
	 * the transition itself are the one number.
	 */
	export const SLIDE_MS = 150;

	/**
	 * Where the root's tab has carried the rough texture (`worn + offset`, as
	 * the swipe strip's), for the page behind the panes (routes/+page.svelte,
	 * da_hq80exnz), and whether it glides there as the tab does.
	 */
	export const rough = writable({ at: '0 0', gliding: false });

	/** The strip's transforms while it moves: the tab in front's, and its neighbour's. */
	export interface Strip {
		front: string;
		beside: string;
	}
</script>

<script lang="ts">
	import { setContext, tick, untrack, type Snippet } from 'svelte';
	import { on } from 'svelte/events';
	import { MediaQuery } from 'svelte/reactivity';
	import { PHONE_WIDTH } from './defaults.js';
	import { act } from '#lib/act.ts';
	import { currentDb } from '#lib/database.ts';
	import { ask } from '#lib/confirm.ts';
	import { swipeAxis } from '#lib/grip.ts';
	import { holds } from '#lib/hold.ts';
	import { pannersUnder, pinched, selectedAt, takes } from '#lib/pans.ts';
	import { syncNow, syncStates } from '#lib/sync.ts';
	import { apply, editing, layout } from './current.js';
	import { APPLY, RESET, accept, discard, enter } from './mode.js';
	import { choose, fillTab, put } from './chooser.js';
	import { ancestorsOf, modified, resetLayout, resetWidget, restore, save, saveAs, shippedTree, sliding, underway, wrapTabs } from './shell.js';
	import { addTab, breakOut, canBreakOut, closeTab, newTab, setActive, setBar, setTitle, splitPane, splitTab } from './tree.js';
	import { inForce, toggleMaximize } from './maximize.js';
	import { labelOf, titleOf } from './registry.js';
	import { CHANGE, CLOSE, arranged, menuItems, type Helps } from './menu.js';
	import { offers, widgetOptions } from './options.js';
	import { keyOf, session } from './session.js';
	import PaneMenu from './PaneMenu.svelte';

	let {
		pane,
		/** False on the last pane: the close item is greyed, not hidden. */
		canClose = true,
		/** The layout's root: the one pane whose content box is the scroller. */
		root = false,
		/**
		 * NORMAL MODE (da-vvcxc): the page is not in layout mode. Then there is
		 * no `+` and no `×`, the name opens what the pane IS, and the tab strip
		 * still switches; in layout mode the name opens what is DONE to the
		 * pane, the outline is drawn in the accent, and the maximize is the
		 * bar's handle. In a widget's modify mode (da-k5hu5) every pane but
		 * that widget's is locked, and dimmed and inert besides (`dim`).
		 */
		locked = false,
		/**
		 * The active widget's kind. Its title goes on a wrapper round the frame
		 * as a class — `.repl`, `.tail`, `.dayview` — which is how the old
		 * grid's areas were named and how the rest of the app and its tests
		 * still find a pane's insides.
		 */
		kind = undefined,
		/** The one pane of a root tab (da-7nh4l): a layout of one widget is drawn in a pane of its own. */
		lone = false,
		/** What the pane holds, handed the tab a swipe is bringing on (`peek`) and the strip's transforms. */
		children
	}: {
		pane: Pane;
		canClose?: boolean;
		root?: boolean;
		locked?: boolean;
		kind?: string | undefined;
		lone?: boolean;
		children?: Snippet<[number, Strip | null]>;
	} = $props();

	/** A swipe shorter than this is a touch, not a swipe. */
	const SWIPE_PX = 40;
	/**
	 * How long after this frame's tab switch lands a swipe along its axis is
	 * its own wherever it starts — over a scroller, a panner or a tabbed
	 * pane inside — so a run of swipes keeps moving through the same tabs
	 * (vividn, da-d9p5m). A second: time for the next flick of a run, and
	 * short of a reader who has looked at the tab and reached into it.
	 */
	const AGAIN_MS = 1000;
	/** The most a tab gives past the end of its tabs, however far the finger goes. */
	const GIVE_PX = 120;
	/** How long a tap on the swipe strip keeps its words up, their fade included. */
	const TOLD_MS = 3000;
	/**
	 * How far down the swipe strip a finger goes before a lift syncs, read
	 * from the room under the strip as the pull begins (`pullLine`): 80 where
	 * there is room, with the output open, and with the bar closed what the
	 * room left to the screen's foot allows, at least 44, still past a swipe's
	 * 40: a phone's destination bar under the input (da_ny50xf4t) leaves 80. vividn, 2026-10-31: «When the output bar is open, let's
	 * increase the distance to refresh to be more normal. When it is closed it
	 * can be reduced out of necessity.»
	 */
	const PULL_PX = 80;
	const PULL_LEAST_PX = 44;
	/** What a pull keeps back from the screen's foot: a finger does not report its last pixels. */
	const PULL_SPARE_PX = 3;

	// What `Pane.svelte` looks for: it renders body-only inside a frame and
	// reports its alarm here, so the orange reaches whichever pane holds
	// the CLI widget.
	const alarm = writable(false);
	/**
	 * Where a widget that draws its own title puts it (the custom pane's
	 * ✎): the box on the line after the tabs, if any (da-ndjo). Null while there is nothing hosting, which is what keeps
	 * those controls out of the content.
	 */
	const titleHost = writable<HTMLElement | null>(null);
	const hosted = writable(false);
	setContext('layout-frame', { alarm, titleHost, hosted });
	let hostBox: HTMLElement | null = $state(null);
	$effect.pre(() => {
		const host = hostBox;
		untrack(() => titleHost.set(host));
	});

	const active = $derived(pane.tabs[pane.active]);
	/**
	 * Scaffolding, not a thing: a split someone made by splitting. A tab
	 * carrying a LAYOUT is not one however its content is shaped (da-9puz)
	 * — the layout is the boundary, so it draws the frame and wears the
	 * name, instead of spilling its panes loose among the panes around it.
	 * The page root is the exception at the other end: the shell draws its
	 * identity (its tabs, its name, its acts), so the root is never a box.
	 */
	const holder = $derived(isSplit(active.content) && (root || active.layout === undefined));
	/** A frame round a LAYOUT's panes: they are inset from it, so the two outlines read as two. */
	const nested = $derived(isSplit(active.content) && !holder);
	const many = $derived(pane.tabs.length > 1);
	/** What this frame's menu calls the thing it acts on: with one tab, the tab is the pane. */
	const thing = $derived(many ? 'tab' : 'pane');
	const vertical = $derived(pane.bar.edge === 'left' || pane.bar.edge === 'right');
	/**
	 * `labelOf` (registry.ts), the one rule — except at the root, which
	 * wears no name of its own: its tab always carries a layout, and the
	 * shell already wears that name on the root bar (da-0a5o). So the root
	 * is called what it SHOWS, which is what `data-title` means everywhere
	 * the shell is not the one naming the pane.
	 */
	const title = $derived(labelOf(root ? { ...active, layout: undefined } : active));
	/** No bar at all: the root's is the shell's, a lone holder's is its children's. */
	const bare = $derived(root || (!many && holder));
	/** Whether this pane has a group to leave: everything but the root's own pane. */
	const canBreak = $derived(canBreakOut($layout, pane.id));

	/**
	 * What this session has set on the tab in front (da-vhwq): the option
	 * items' state. `keyOf` walks the tab's own path, which is the ONE
	 * derivation the renderer and the store use too — see Layout.svelte.
	 */
	const sessionOf = $derived(keyOf($layout, active.id));
	const held = $derived($session[sessionOf] ?? {});
	/**
	 * The widget's own options, inline (da-vhwq): drawn from the registry's
	 * declarations and changed in the menu, and — with something held —
	 * ending in «Save options with layout».
	 */
	const options = $derived(widgetOptions(active, held, sessionOf, $offers));

	/**
	 * Whether this pane is the one filling the root (da-00am) — which is
	 * what turns the badge round into its restore state, and lays the
	 * section over the root's box (`.big`, Layout.svelte). The store alone is
	 * not the answer: a maximize belongs to the root tab it was made in, and
	 * stops applying when another is in front (`isMaximized`).
	 */
	const big = $derived($inForce?.pane === pane.id);

	/**
	 * A failed act: reported where a developer sees it. The root bar has a
	 * line for the active layout's errors; a pane's bar is one row of words
	 * with no room for one, and the act is the reader's own press, so it
	 * must not throw into the page either.
	 */
	const attempt = (job: Promise<unknown>) => void job.catch((e) => console.error(e));

	/**
	 * The acts on the layout this tab HOLDS (da-crp5) — the same ones the
	 * root bar offers, since a nested copy is no different in kind: `Reset
	 * layout` among them where the name has a shipped tree (da-luwe), which
	 * is a fact about the LAYOUT and so is the same in either menu.
	 */
	const acts = $derived(
		active.layout === undefined
			? undefined
			: {
					dirty: $modified.has(active.id),
					save: () => attempt(save(active.id)),
					restore: () => attempt(restore(active.id)),
					reset: shippedTree(active.layout) ? () => attempt(resetLayout(active.id)) : undefined,
					saveAs: () => {
						const to = prompt('Save this layout as:', '')?.trim();
						if (to) attempt(saveAs(active.id, to));
					}
				}
	);

	/**
	 * The menu, from the one builder the root bar uses too (`menu.ts`). In
	 * normal mode it is what the pane IS (`named`): the widget's reset and
	 * own options, and the acts of a layout it holds. In layout mode it is
	 * what is done to it (`arranged`), with that list one step in under
	 * `Widget options` (vividn: «Widget Options > (rather than being the
	 * primary menu, this goes in a secondary menu when in layout mode»).
	 */
	const leaving = (h: Helps): Helps => ({ tour: () => (accept(), h.tour()), docs: () => (accept(), h.docs()) });
	const all = $derived(menuItems({
		choose: () => void fillTab(active.id),
		// About the widget in front.
		reset: resetWidget(active),
		options,
		// Its tour and its guide (da-7dflk), on this pane's widget. Only edit
		// mode's `⋯` offers them (da_vmp1152r), whose widgets are inert, so
		// each leaves the mode first (✓, keeping what was done).
		help: isSplit(active.content) ? undefined : leaving(helpsOf(active.content.kind, () => section?.parentElement)),
		// A PANE IS RENAMEABLE TOO (da-s7sdm), not just a tab of a
		// strip: with one tab the tab IS the pane, and the name on the
		// frame is that tab's. Named after whichever it is, as `close`
		// is. A tab holding a LAYOUT is still named by that layout.
		rename: active.layout === undefined ? { label: `Rename ${thing}`, run: rename(active) } : undefined,
		// In a strip, Split splits the TAB in front (da-6ji5). A lone
		// holder's children split themselves; its own split is a tab's.
		split: many
			? { what: 'split: a new pane', run: (t) => apply((l) => splitTab(l, pane.id, t)) }
			: holder
				? undefined
				: { what: 'split: a new pane', run: (t) => apply((l) => splitPane(l, pane.id, t)) },
		breakOut: canBreak ? { what: 'break out: this widget', run: (t) => apply((l) => breakOut(l, pane.id, t)) } : undefined,
		// A pane's tabs on its top or its foot (da_2wejs10m; vividn, 2026-12-20:
		// «can we allow the pane tabs to be on the bottom?»). Left and right are
		// a stored tree's alone.
		tabsAt:
			many && !root && !vertical
				? {
						label: pane.bar.edge === 'bottom' ? 'Tabs at the top' : 'Tabs at the bottom',
						run: () => apply((l) => setBar(l, pane.id, { ...pane.bar, edge: pane.bar.edge === 'bottom' ? 'top' : 'bottom' }))
					}
				: undefined,
		close: {
			label: many ? 'Close tab' : 'Close pane',
			disabled: !canClose,
			run: () => apply((l) => closeTab(l, pane.id, pane.active))
		},
		acts,
		saveAs: holder && !root ? saveAsLayout(active.id) : undefined
	}));
	/** Edit mode's menu, the `⋯` among the frame's buttons; a pane not being edited has none (da_vmp1152r). */
	const own = $derived(locked ? [] : arranged(all));

	/**
	 * A WIDGET'S MODIFY MODE (da-k5hu5). vividn, 2026-11-10: «individual
	 * widgets should have a modify mode too, which you can access by tapping
	 * and holding on the widget title, or an option "Modify" in the widget
	 * menu». `scoped`: it is this pane's, which wears ↺ and ✓ either side of
	 * its name, the ✓ taking the focus so Enter applies. `dim`: the page is
	 * in modify mode and this pane is not worked, so its bar is dimmed and
	 * inert (its widget is TabBody's `still`) and it swipes nowhere.
	 */
	const scoped = $derived($editing?.pane === pane.id);
	const dim = $derived(!!$editing && locked);
	let applyButton: HTMLButtonElement | null = $state(null);
	$effect(() => {
		if (scoped) void tick().then(() => applyButton?.focus({ preventScroll: true }));
	});

	/**
	 * THE HOLD ON THE MAXIMIZE (da_vmp1152r): a long press, or the right
	 * click that is its desktop twin, enters THIS pane's edit mode, as the
	 * title's hold did before the title went (da-k5hu5). vividn,
	 * 2026-12-11. The app's one hold (#lib/hold.ts), so its `contextmenu`
	 * is the maximize's alone: a right click on a pane's CONTENT still gets
	 * the browser's menu. Off while the pane is already being edited, or
	 * dimmed under another's edit.
	 */
	const editThis = $derived(locked && !$editing ? () => enter(pane.id) : undefined);

	/**
	 * `Rename tab` / `Rename pane` (da-6ji5, da-s7sdm): the answer is the
	 * tab's `title`. The field starts at the name it wears now; emptied,
	 * the title goes — the key with it — and
	 * the thing wears the name it is given again (`nameOf`). A user title
	 * OVERRIDES the default name and never replaces it as the source of one.
	 *
	 * It edits the tree, so it dirties the layout like any other edit
	 * (`isModified`, draft.ts, which compares everything but which tab is open).
	 */
	function rename(tab: Tab): () => void {
		return () =>
			void ask(`Rename this ${thing} (empty: its own name again):`, 'rename', labelOf(tab), true).then((to) => {
				if (to !== null && to !== labelOf(tab)) apply((l) => setTitle(l, tab.id, to || undefined));
			});
	}

	/** `Save as layout` (da-6ji5): only when asked — a split is never saved by splitting. */
	function saveAsLayout(tabId: string): () => void {
		return () =>
			void ask('Save this tab as the layout:', 'save').then((to) => {
				if (to) attempt(saveAs(tabId, to));
			});
	}

	/**
	 * The `+`: the chooser, then a tab holding what it came back with —
	 * dismissed, it creates nothing. The names open above the new tab are
	 * the ones above its sibling, less that sibling's own.
	 */
	async function addChosen(): Promise<void> {
		const picked = await choose(ancestorsOf(active.id).filter((name) => name !== active.layout));
		if (!picked) return;
		const tab = newTab();
		apply((l) => addTab(l, pane.id, tab));
		await put(tab.id, picked);
	}

	const activate = (index: number) => apply((l) => setActive(l, pane.id, index));

	let section: HTMLElement;

	/** The tab strip, to put the focus back on the tab switched to. */
	let strip: HTMLElement | null = $state(null);

	/**
	 * Arrow keys walk the tab strip; the tab focused is the tab shown.
	 *
	 * After the tick, since switching swaps which tab is the menu's button
	 * (da-9vtw) and so replaces two of the strip's elements: the tab to
	 * focus is the one that is there once it has.
	 */
	async function onTabKey(event: KeyboardEvent, index: number) {
		const forward = vertical ? 'ArrowDown' : 'ArrowRight';
		const back = vertical ? 'ArrowUp' : 'ArrowLeft';
		const next = event.key === forward ? index + 1 : event.key === back ? index - 1 : null;
		if (next === null || next < 0 || next >= pane.tabs.length) return;
		event.preventDefault();
		activate(next);
		await tick();
		strip?.querySelectorAll<HTMLElement>('[role="tab"]')[next]?.focus();
	}

	// ---- swipe -----------------------------------------------------------

	/**
	 * A gesture in hand (da-kcmp).
	 *
	 * `panners` is the walk from the finger to this frame's content box,
	 * done ONCE at the start — a computed style per ancestor is the cost,
	 * and it does not change under the finger. `state` is decided at the
	 * first move that commits an axis, and revisited only while `held`: a
	 * sideways scroller has it, until its edge (da_7uxf3xht). `fresh` is
	 * whether it started inside this frame's window after a switch
	 * (`AGAIN_MS`), read at the start too.
	 */
	type Swipe = {
		x: number;
		y: number;
		target: EventTarget | null;
		panners: HTMLElement[];
		fresh: boolean;
		/** It began on the swipe strip, where a tap and a pull down mean something too. */
		strip: boolean;
		/** It began in the strip's reach, under it: sideways first, or it is the output's. */
		reach?: boolean;
		/** No frame above takes along this axis what this one lets through. */
		last: boolean;
		state: 'pending' | 'held' | 'ours' | 'theirs' | 'pull';
		/** While `held`, how far the scrollers under the finger stood scrolled at the last move. */
		scrolled: number;
		/** The way the finger was going when a scroller's edge gave the gesture up. */
		edge?: number;
	};
	let touch: Swipe | null = null;
	const scrolledOf = (panners: HTMLElement[]) => panners.reduce((sum, el) => sum + el.scrollLeft, 0);
	/** The finger's pointer id, for the cancel a window's claim sends what is under it. */
	let finger = $state(-1);

	/**
	 * Any change of the tab in front — a swipe landing, a tap, the root bar
	 * — opens the window. A slide the shell asked for (`goTo`, a place
	 * coming or going) is no switch between tabs: it ends any window
	 * instead (da-bgve9).
	 */
	const self = {};
	let shown = $state(untrack(() => pane.active));
	/** The tab the shell's slide is bringing on. */
	let asked: string | null = $state(null);
	/** The tab asked for while a slide was under way: slid to when it lands. */
	let queued: string | null = null;
	$effect.pre(() => {
		if (pane.active === shown) return;
		untrack(() => {
			shown = pane.active;
			const slid = pane.tabs[shown]?.id === asked;
			switched = slid ? null : { frame: self, until: performance.now() + AGAIN_MS };
			// A tab switched to meanwhile is asked for later than the one queued.
			if (!slid) queued = null;
			asked = null;
		});
	});

	/** The content box: the window the strip moves in, and what says how far off is off. */
	let contentEl: HTMLElement | null = $state(null);
	/** How far the strip is from home along the bar's axis, in px. */
	let offset = $state(0);
	/**
	 * The tab drawn beside the one in front — the one the finger is
	 * bringing on — or -1. Handed to the slot, so the root mounts it.
	 */
	let peek = $state(-1);
	/**
	 * Which side of the tab in front it is drawn, 1 the far side: a wrap's
	 * neighbor stands where the finger is bringing it from, not where its
	 * index would put it.
	 */
	let side = $state(1);
	/** Whether that offset is moving on its own — the slide, or the snap back. */
	let gliding = $state(false);
	/**
	 * How much smaller the neighbour lands than the tab in front, each side
	 * (da-466lv): its box is the front's, so it is drawn in the box it will
	 * land in rather than measured at one and drawn again at the other.
	 */
	const shy = $derived(root && peek >= 0 ? lands(pane.tabs[peek]) - lands(active) : 0);

	/**
	 * Where the strip stands while it is moving, or null at rest: handed to
	 * the two tab bodies, which each take theirs as an inline transform
	 * (da-7etnf). It was a custom property on the content box, which is
	 * inherited, so every move of the finger restyled everything in both
	 * layouts. `beside`'s 100% is the neighbour's own box, which is the
	 * content's padding box because `.behind` is `inset: 0` in it
	 * (TabBody.svelte), less `shy` either side: the box it lands in, where
	 * the root's in front is another kind (da-466lv). 100% and both margins
	 * is one box away, whatever the box.
	 */
	const moves: Strip | null = $derived.by(() => {
		if (offset === 0 && !gliding && !arriving) return null;
		const axis = vertical ? 'Y' : 'X';
		const sign = side > 0 ? '+' : '-';
		return {
			front: `translate${axis}(${offset}px)`,
			beside: `translate${axis}(calc(${offset}px ${sign} (100% + ${2 * shy}px)))`
		};
	});

	/**
	 * Whether a swipe moves between this pane's tabs: not the root's in
	 * layout mode, whose tabs are the layouts and which is left only by
	 * asking how (`leave`, mode.ts — the root bar's tabs do).
	 */
	const swipes = $derived(many && !dim && (locked || !root));
	const axis = $derived(vertical ? 'y' : 'x');
	const phone = new MediaQuery(`(max-width: ${PHONE_WIDTH}px)`);
	/** The strip at the page's foot: where a finger is, and there are tabs to swipe to. */
	const stripped = $derived(root && swipes && $badge > ROW);
	/** Its room, kept in modify mode too, where nothing swipes: the panes stay as they were. */
	const gapped = $derived(root && many && $badge > ROW);
	/** A tap on the strip, counted so another restarts the fade; 0 while its words are gone. */
	let told = $state(0);
	let telling: ReturnType<typeof setTimeout> | undefined;
	/** How far down the strip the finger has pulled. */
	let pulled = $state(0);
	/** How far this pull has to go. */
	let pullAt = $state(PULL_PX);
	/**
	 * Whether a pull has a round to run (da-si4bw): the open database is in a
	 * chain and not paused, as its leader says. Elsewhere `syncNow` does
	 * nothing, and the pull says so rather than pretend.
	 */
	const syncing = $derived(Boolean($syncStates[currentDb()]?.endpoint && !$syncStates[currentDb()]?.paused));
	/** A finger has hold of the tab: the strip's texture moves with it, with no transition. */
	let gripped = $state(false);
	/**
	 * Where earlier swipes left the texture, which is printed on the tab: it
	 * stands at `worn + offset`, and only ever moves along the tab's axis.
	 * vividn, 2026-10-31: «It should seem completely fixed to the tab. So moving
	 * exactly with the tab as you move left and right. Dragging down or up
	 * doesn't move the pattern at all». They swap at a landing, as the tab's own
	 * offset goes back to 0, so the texture does not move there.
	 */
	let worn = $state(0);
	$effect(() => {
		if (root) rough.set({ at: vertical ? `0 ${worn + offset}px` : `${worn + offset}px 0`, gliding });
	});

	/** The line for a pull begun on `strip`, whose room stops at the safe area's edge. */
	function pullLine(strip: HTMLElement): number {
		const style = getComputedStyle(strip);
		const below = parseFloat(style.getPropertyValue('--below-page')) || 0;
		const foot = Math.max(0, parseFloat(style.getPropertyValue('--safe-foot')) - below);
		const room = innerHeight - strip.getBoundingClientRect().bottom - foot;
		return Math.max(PULL_LEAST_PX, Math.min(PULL_PX, Math.floor(room) - PULL_SPARE_PX));
	}

	function tell() {
		clearTimeout(telling);
		told++;
		telling = setTimeout(() => (told = 0), TOLD_MS);
	}

	/**
	 * The words stand in the strip's width the output's tab leaves them
	 * (da_yzp8l5zj), followed as the tab grows with a command's words: the
	 * `.free` box starts where they end, and its container queries step
	 * the words down to what fits.
	 */
	function clearOfTab(free: HTMLElement) {
		const tab = document.querySelector('.reopen');
		const strip = free.parentElement;
		if (!tab || !strip) return;
		const fit = () => {
			const s = strip.getBoundingClientRect();
			const t = tab.getBoundingClientRect();
			free.style.marginLeft = t.bottom > s.top && t.top < s.bottom ? `${Math.max(0, t.right - s.left)}px` : '';
		};
		const watch = new ResizeObserver(fit);
		watch.observe(tab);
		watch.observe(strip);
		return () => watch.disconnect();
	}

	const inRange = (index: number) => index >= 0 && index < pane.tabs.length;
	/** The tab a swipe `way` brings on, or -1. Round an end, only for the frame nothing is above and with the setting on. */
	function bringing(way: number, last: boolean): number {
		const at = pane.active + way;
		if (inRange(at)) return at;
		return last && $wrapTabs ? (at + pane.tabs.length) % pane.tabs.length : -1;
	}
	/** How far a tab goes for `past` px beyond the end of its tabs: 0.55 of the first px, and less for each one after. */
	const give = (past: number) => GIVE_PX * (1 - 1 / (1 + (0.55 * past) / GIVE_PX));
	/** A frame the big pane is inside is hidden under it (da-x7xjg): a swipe on the big pane is not its. */
	const hidden = (frame: Element) => frame.closest('.split.maximized') !== null && frame.closest('section.big') === null;
	/** Whether a frame above this one hears a swipe along its axis. */
	function frameAbove(): boolean {
		for (let up = section.parentElement?.closest('section[data-swipes]'); up; up = up.parentElement?.closest('section[data-swipes]'))
			if (up.getAttribute('data-swipes') === axis && !hidden(up)) return true;
		return false;
	}
	/** The reader asked for no motion: the swap is instant, as it was. */
	const still = () => matchMedia('(prefers-reduced-motion: reduce)').matches;

	function onTouchStart(event: TouchEvent) {
		const t = event.touches[0];
		const strip = event.currentTarget !== contentEl;
		touch = {
			x: t.clientX,
			y: t.clientY,
			target: event.target,
			panners: pannersUnder(event.target, event.currentTarget as HTMLElement, axis),
			fresh: switched?.frame === self && performance.now() < switched.until,
			strip,
			last: !frameAbove(),
			state: event.touches.length > 1 || hidden(section) || (!strip && pinched()) ? 'theirs' : 'pending',
			scrolled: 0
		};
	}

	/** Until a gesture has moved this far it has not said which way it is going. */
	const COMMIT_PX = 10;

	/**
	 * THE STRIP'S REACH (da-2rk14): how far under its drawn foot a swipe still
	 * starts on it, over the top of the output section, which opens over the
	 * strip itself, so measured from the output's top (`data-strip-reach`,
	 * PromptBar.svelte). vividn, 2026-11-17: «Increase the swiping hit box of
	 * the [swipe] strip downward a bit, when swiping in that region better to
	 * switch tabs then scroll the output section». Only a touch whose first
	 * move goes across is the tab's; a tap, or a drag up or down, is the
	 * output's. Heard on the window, since the output is no part of this frame:
	 * until its axis is known the move is kept from the output, whose strip
	 * would otherwise begin its sideways scroll. Not on a phone: the time
	 * controls stand between the two, and a swipe is what it started on's (da_su5inevc).
	 */
	const STRIP_REACH_PX = 16;
	let stripEl: HTMLElement | undefined = $state();

	function onReachStart(event: TouchEvent) {
		const t = event.touches[0];
		const over = (event.target as Element | null)?.closest?.('[data-strip-reach]');
		if (!stripEl || !over) return;
		// The output opens over the strip (da_u6ng35af): the strip's height and its reach, from the output's top.
		const { left, right, height } = stripEl.getBoundingClientRect();
		const top = over.getBoundingClientRect().top;
		if (t.clientX < left || t.clientX > right || t.clientY < top || t.clientY > top + height + STRIP_REACH_PX) return;
		touch = {
			x: t.clientX,
			y: t.clientY,
			target: event.target,
			panners: [],
			fresh: false,
			strip: false,
			reach: true,
			last: !frameAbove(),
			state: event.touches.length > 1 ? 'theirs' : 'pending',
			scrolled: 0
		};
	}

	function onReachMove(event: TouchEvent) {
		if (!touch?.reach) return;
		onTouchMove(event);
		if (touch?.state !== 'pending') return;
		event.preventDefault();
		event.stopPropagation();
	}

	$effect(() => {
		if (!stripped || phone.current) return;
		const offs = [
			on(window, 'touchstart', onReachStart, { capture: true }),
			on(window, 'touchmove', onReachMove, { capture: true, passive: false }),
			on(window, 'touchend', (e) => touch?.reach && onTouchEnd(e)),
			on(window, 'touchcancel', () => touch?.reach && cancel())
		];
		return () => offs.forEach((off) => off());
	});

	/**
	 * The first move that commits an axis decides whose the gesture is, and
	 * the innermost frame that CAN move takes it: a scroller (or a panner)
	 * with room in the finger's direction keeps it, else this frame claims
	 * it if it has a tab that way — and stops it, so no frame above moves
	 * too. A frame on its last tab lets it through, which is how a swipe on
	 * the last tab of a nested pane reaches the root and moves the layout.
	 * The last frame along the axis has nothing to let it through to, so it
	 * keeps it there, unless a scroller above it has room to go that way.
	 *
	 * The listener is non-passive so that a claimed gesture can be kept
	 * from the page's own scroller as well. `touch-action` would not do:
	 * it is read per element when the touch starts, and would forbid the
	 * inner scrollers their own pans.
	 *
	 * Inside the window after a switch (da-d9p5m) the frame also hears the
	 * move in the capture phase, `windowed`, ahead of everything under it,
	 * and takes it if it has a tab that way, asking nothing under the
	 * finger; else the move goes on to the rule above.
	 */
	function onTouchMove(event: TouchEvent, windowed = false) {
		const was = touch;
		if (!was || was.state === 'theirs' || (windowed && (!was.fresh || was.state === 'held'))) return;
		if (event.touches.length > 1) return void cancel();
		const t = event.touches[0];
		if (was.state === 'held') {
			// The swipe is measured from where the scroll ran out. Chrome sends few moves while it scrolls, so what
			// was scrolled since the last one is taken off too.
			const scrolled = scrolledOf(was.panners);
			const room = was.panners.some((el) => takes(el, axis, t.clientX - was.x));
			was.x = room ? t.clientX : was.x - (scrolled - was.scrolled);
			if (room) was.y = t.clientY;
			was.scrolled = scrolled;
		}
		const dx = t.clientX - was.x;
		const dy = t.clientY - was.y;
		const along = vertical ? dy : dx;
		const across = vertical ? dx : dy;
		if (was.state === 'pending' && was.strip && !vertical && across >= COMMIT_PX && across > Math.abs(along)) {
			was.state = 'pull';
			pullAt = pullLine(event.currentTarget as HTMLElement);
		}
		if (was.state === 'pull') {
			event.preventDefault();
			// Gone more sideways than down, it is no pull, and a lift syncs nothing.
			pulled = across > Math.abs(along) ? across : 0;
			return;
		}
		if (was.edge && along * was.edge <= 0) {
			// Back over the edge: the scroller's again.
			Object.assign(was, { state: 'held', edge: undefined, scrolled: scrolledOf(was.panners) });
			gripped = false;
			offset = 0;
			peek = -1;
			return;
		}
		if (was.state === 'pending' || was.state === 'held') {
			if (Math.max(Math.abs(along), Math.abs(across)) < COMMIT_PX) return;
			// In the reach, up or down is the output's only once it has left the rough patch's height: a page zoomed out
			// makes a thumb's first wobble many CSS px, which opened the output on a swipe across (da_2q12legr). And only
			// clearly up or down (`swipeAxis`): one that leans is nobody's until it goes across (da_esg5w8hb).
			if (was.reach && Math.abs(across) >= Math.abs(along) && (swipeAxis(dx, dy) !== 'bar' || Math.abs(across) < (stripEl?.offsetHeight ?? 0))) return;
			if (was.state === 'pending' && !was.strip && selectedAt(was.target, was.x, was.y)) return void (was.state = 'theirs');
			// A widget that has already taken the move for a gesture of its
			// own — a day strip's scrub or range at the whole day, which is
			// at both ends — keeps it (da-xg1vi, da-w6yft).
			const lengthwise = Math.abs(along) > Math.abs(across);
			if (lengthwise && was.last && !inRange(pane.active + (along < 0 ? 1 : -1)))
				was.last = !pannersUnder(section.parentElement, document.documentElement, axis).some((el) => takes(el, axis, along));
			const toward = lengthwise && bringing(along < 0 ? 1 : -1, was.last) >= 0;
			// A swipe the window does not take is the reader working in the
			// tab: the run is over, and the next swipe is asked as ever (da-bgve9).
			if (windowed && !toward) return void (switched = null);
			const mine = windowed || (lengthwise && (toward || was.last) && !event.defaultPrevented && !was.panners.some((el) => takes(el, axis, along)));
			if (!mine) {
				const scrolls = lengthwise && !vertical && !event.defaultPrevented && was.panners.some((el) => takes(el, axis, along));
				const declared = was.panners.some((el) => el.dataset.pans?.includes(axis));
				was.state = was.state === 'held' || (scrolls && !declared) ? 'held' : 'theirs';
				was.scrolled = scrolledOf(was.panners);
				return;
			}
			if (was.state === 'held') was.edge = Math.sign(along);
			was.state = 'ours';
			// A widget panning by pointer had the first moves: it is told the
			// gesture is gone, as the browser tells it when it takes a pan.
			if (windowed)
				was.target?.dispatchEvent(new PointerEvent('pointercancel', { pointerId: finger, pointerType: 'touch', bubbles: true }));
		}
		event.stopPropagation();
		if (event.cancelable) event.preventDefault();
		if (still()) return;
		gripped = true;
		// The strip waits out the first SWIPE_PX, then follows from there,
		// with resistance towards a side with no tab on it, where this frame
		// is the last that could move; where it is not, not at all.
		const way = along < 0 ? 1 : -1;
		const next = bringing(way, was.last);
		if (next >= 0) {
			peek = next;
			side = way;
		}
		const past = Math.abs(along) - SWIPE_PX;
		offset = past <= 0 ? 0 : next >= 0 ? -way * past : was.last ? -way * give(past) : 0;
	}

	function onTouchEnd(event: TouchEvent) {
		const was = touch;
		touch = null;
		gripped = false;
		if (was?.state === 'pull') {
			// A round of the open database at once, as a bare `sync` asks (da-si4bw).
			if (pulled >= pullAt && syncing) void syncNow(currentDb()).catch(() => {});
			pulled = 0;
			return;
		}
		if (was?.state === 'pending' && was.strip) tell();
		if (!was || was.state !== 'ours') return;
		event.stopPropagation();
		const t = event.changedTouches[0];
		const along = vertical ? t.clientY - was.y : t.clientX - was.x;
		// Pushing the content away from the bar's start is "next".
		const next = bringing(along < 0 ? 1 : -1, was.last);
		if (Math.abs(along) < SWIPE_PX || next < 0) void home();
		else void slide(next, along < 0 ? -1 : 1);
	}

	function cancel() {
		touch = null;
		gripped = false;
		pulled = 0;
		void home();
	}

	/** Back where it started, and the neighbour put away. */
	async function home() {
		await glide(0);
		if (!touch) peek = -1;
	}

	/**
	 * The swap, with the motion: the strip goes the rest of the way, which
	 * brings the neighbour exactly home, and in the same frame the tab is
	 * switched and the strip put back — the neighbour becoming the tab in
	 * front where it already stood, so nothing on screen moves. A tab
	 * pressed in the strip, or reached by an arrow, still switches
	 * instantly: the motion belongs to the swipe. It lands by id, not index:
	 * a swap into the bar's slot during the glide reorders the root's tabs
	 * (da_i6mpb36b), and a switch made meanwhile, off `from`, wins over it.
	 */
	async function slide(next: number, way: number, to = pane.tabs[next]?.id, from = pane.tabs[pane.active]?.id) {
		if (still()) return void activate(next);
		const extent = (vertical ? contentEl?.clientHeight : contentEl?.clientWidth) ?? 0;
		await glide(way * extent);
		const at = pane.tabs.findIndex((t) => t.id === to);
		if (at >= 0 && pane.tabs[pane.active]?.id === from) activate(at);
		worn += offset;
		offset = 0;
		peek = -1;
	}

	/** A slide the shell asked for is under way: the strip stands a box apart before it moves. */
	const arriving = $derived(root && $underway);
	/** The crossfade that stands in for a slide under reduced motion. */
	let fading = $state(false);

	/**
	 * A slide the SHELL asks for (`sliding`, da-6du3o) — a place coming in
	 * from the right, or going back to the tab it was opened from — is a
	 * swipe's release without the finger: the neighbour is set a box away
	 * first, so the glide starts from there. Under reduced motion, a fade.
	 * One at a time: a request during a slide waits for it, and is found by
	 * its id once the slide's own close has moved the indices.
	 */
	$effect.pre(() => {
		const id = $sliding;
		if (root && id !== null) untrack(() => void goTo(id));
	});

	async function goTo(id: string) {
		sliding.set(null);
		if (arriving) return void (queued = id);
		const index = pane.tabs.findIndex((t) => t.id === id);
		if (!inRange(index) || index === pane.active) return;
		asked = id;
		const from = pane.tabs[pane.active]?.id;
		if (still()) {
			fading = true;
			return activate(index);
		}
		peek = index;
		side = index > pane.active ? 1 : -1;
		underway.set(true);
		try {
			await tick();
			// The strip's resting place is computed before the transition goes on.
			void contentEl?.offsetWidth;
			await slide(index, index > pane.active ? -1 : 1, id, from);
		} finally {
			underway.set(false);
		}
		// After the tick, so the id is found where it now is.
		await tick();
		const next = queued;
		queued = null;
		if (next !== null) void goTo(next);
	}

	/** Move the content to `to` with the transition on, and wait it out. */
	async function glide(to: number): Promise<void> {
		if (offset === to) return;
		gliding = true;
		offset = to;
		await tick();
		await new Promise<void>((resolve) => {
			const el = contentEl;
			const done = () => {
				clearTimeout(timer);
				el?.removeEventListener('transitionend', onEnd);
				resolve();
			};
			const onEnd = (e: TransitionEvent) => {
				if ((e.target as Element).parentElement === el && e.propertyName === 'transform') done();
			};
			const timer = setTimeout(done, SLIDE_MS + 50);
			el?.addEventListener('transitionend', onEnd);
		});
		gliding = false;
	}
</script>

<div class="host {kind === undefined ? '' : titleOf(kind)}" data-widget={kind}>
<section
	bind:this={section}
	class="{holder ? 'holder' : 'pane'} edge-{pane.bar.edge}"
	class:alarm={$alarm}
	class:vertical
	class:root
	class:nested
	class:tabbed={many && kind !== undefined}
	class:bare
	class:big
	class:stripped={gapped}
	class:clip={!root && !lone && kind !== undefined}
	class:lone
	class:editing={!locked}
	data-pane={pane.id}
	data-swipes={swipes ? axis : undefined}
	data-title={title}
	style:--row="{ROW}px"
	style:--big="{BIG}px"
	style:--badge="{$badge}px"
>
	{#if !bare}
	<!-- The maximize (da-00am), big and at the pane's UPPER RIGHT (vividn,
	     2026-12-11: «right now it is almost invisible», then «Let's move the
	     maximize button to the upper right side of the pane»), whatever edge
	     the bar is on. First in the DOM, so first for the keyboard. It wears
	     the modified dot the title wore, and its hold enters this pane's
	     edit mode (`editThis`). -->
	<button
		type="button"
		class="control badge maximize"
		class:dim
		inert={dim}
		aria-label="{big ? 'restore' : 'maximize'} the {title} pane"
		title={big ? 'restore' : editThis ? 'maximize; hold to edit' : 'maximize'}
		aria-pressed={big}
		use:holds={{ run: editThis }}
		onclick={() => toggleMaximize(pane.id)}
	>
		<!-- No `width`/`height` of its own: the CSS insets it inside
		     the button, which a fixed 16px could not be. -->
		<svg viewBox="0 0 16 16" aria-hidden="true">
			{#if big}
				<!-- Two offset boxes: this one comes back among the others. -->
				<path d="M5.5 5.5h7v7h-7z" />
				<path d="M3.5 10.5v-7h7" />
			{:else}
				<!-- Four corner ticks: the box opens out to the page's. -->
				<path d="M2.5 6v-3.5H6M10 2.5h3.5V6M13.5 10v3.5H10M6 13.5H2.5V10" />
				{#if editThis}
					<!-- A small gear: a hold here edits this pane (da_9ck3jqor). -->
					<path
						class="gear"
						fill-rule="evenodd"
						d="M10.16 7.21L11.13 7.33L11.13 8.67L10.16 8.79L9.76 9.48L10.14 10.38L8.99 11.04L8.4 10.27L7.6 10.27L7.01 11.04L5.86 10.38L6.24 9.48L5.84 8.79L4.87 8.67L4.87 7.33L5.84 7.21L6.24 6.52L5.86 5.62L7.01 4.96L7.6 5.73L8.4 5.73L8.99 4.96L10.14 5.62L9.76 6.52zM9 8a1 1 0 1 0-2 0a1 1 0 1 0 2 0z"
					/>
				{/if}
			{/if}
		</svg>
		{#if $modified.has(active.id)}<span class="dot" title="modified"></span>{/if}
	</button>
	<div class="titlebar" class:dim inert={dim}>
		<div class="along align-{pane.bar.align}">
			<!-- This widget's modify mode (da-k5hu5): ↺ before the rest and ✓
			     after, as the root tab wears them at the tab's scope. -->
			{#if scoped}
				<button type="button" class="control badge way-out reset" aria-label="reset the changes" title="reset the changes (Escape)" onclick={discard}
					>{RESET}</button
				>
			{/if}
			{#if many}
				<!-- A tap on the tab already open renames it (vividn, 2026-12-11:
				     «tapping on a tab name while it is already open could rename
				     it maybe? We can start with that»); a tab holding a layout
				     wears that layout's name, and a tap on it does nothing. -->
				<div class="tabs" role="tablist" aria-orientation={vertical ? 'vertical' : 'horizontal'} bind:this={strip}>
					{#each pane.tabs as tab, i (tab.id)}
						<button
							type="button"
							role="tab"
							class="control tab"
							class:modified={$modified.has(tab.id)}
							use:act={i === pane.active && tab.layout === undefined ? 'open' : undefined}
							title={i === pane.active && tab.layout === undefined ? `${labelOf(tab)}: tap to rename` : labelOf(tab)}
							aria-selected={i === pane.active}
							tabindex={i === pane.active ? 0 : -1}
							onclick={() => (i !== pane.active ? activate(i) : tab.layout === undefined && rename(tab)())}
							onkeydown={(e) => onTabKey(e, i)}
							>{labelOf(tab)}{#if $modified.has(tab.id)}<span class="dot" title="modified">•</span>{/if}</button
						>
					{/each}
				</div>
			{/if}
			{#if $hosted}
				<!-- A widget's OWN title controls — the custom pane's ✎ and its
				     editor, the only place its command is written (da-ndjo). -->
				<div class="own" bind:this={hostBox}></div>
			{/if}
			<!-- EDIT MODE'S BUTTONS, along the top of the frame (vividn,
			     2026-12-11: «we can put buttons along the top of the widget frame
			     for doing some of the other actions»). The `⋯` holds the whole
			     list, as the name opened it in layout mode, the buttons beside it
			     being its most wanted. The DOM order is the drawn order and the
			     keyboard's both. -->
			{#if !locked}
				<div class="edits">
					<button type="button" class="control badge word" use:act={'open'} onclick={() => void fillTab(active.id)}>{CHANGE}</button>
					{#each all.filter((item) => item.row) as item (item.label)}
						<PaneMenu items={[item]} look="badge" class="word" label="{item.label} the {title} {thing}">{item.label}</PaneMenu>
					{/each}
					<PaneMenu items={own} look="badge" class="menu" label="menu of the {title} {thing}" aria-label="menu of the {title} {thing}">⋯</PaneMenu>
					<button
						type="button"
						class="control badge add"
						use:act={'open'}
						aria-label="add a tab to the {title} pane"
						title="add a tab"
						onclick={() => void addChosen()}>+</button
					>
					<!-- The `×` that closes what the frame holds (da-efr4i), last,
					     the far end from the `+`; not on a pane of several tabs
					     (da-k5hu5), whose `⋯` holds `Close tab`. -->
					{#if !many}
						<button
							type="button"
							class="control badge close"
							disabled={!canClose}
							aria-label="close the {title} {thing}"
							title="close this {thing}"
							onclick={() => apply((l) => closeTab(l, pane.id, pane.active))}>{CLOSE}</button
						>
					{/if}
				</div>
			{/if}
			{#if scoped}
				<button
					type="button"
					class="control badge way-out apply"
					aria-label="apply the changes"
					title="apply the changes (Enter): kept on this device, Save in the tab's menu writes them"
					bind:this={applyButton}
					onclick={accept}>{APPLY}</button
				>
			{/if}
		</div>
	</div>
	{/if}
	<!-- svelte-ignore a11y_no_static_element_interactions -->
	<div
		class="content"
		class:gliding
		class:moving={moves !== null}
		class:fading
		onanimationend={() => (fading = false)}
		bind:this={contentEl}
		style:--slide="{SLIDE_MS}ms"
		onpointerdowncapture={swipes ? (e) => (finger = e.pointerId) : undefined}
		ontouchstart={swipes ? onTouchStart : undefined}
		{@attach (el) => (swipes ? on(el, 'touchmove', (e) => onTouchMove(e, true), { capture: true, passive: false }) : undefined)}
		{@attach (el) => (swipes ? on(el, 'touchmove', onTouchMove, { passive: false }) : undefined)}
		ontouchend={swipes ? onTouchEnd : undefined}
		ontouchcancel={swipes ? cancel : undefined}
	>
		{@render children?.(peek, moves)}
	</div>
	{#if stripped}
		<!-- THE ROUGH PATCH (da-sz4f6). vividn, 2026-10-31: «if you tap on the
		     rough patch show that in white for a few seconds before fading
		     away»; gone (da_gtzitng3) and back, 2026-12-19 (da_yzp8l5zj): «centered
		     in the remaining space on the rough strip, and then truncated», down to
		     the word «swipe» between the arrows, then the arrows alone. The texture is printed on the tab (`worn`). A drag down
		     on it syncs at once, 2026-11-05 (da-si4bw): «remove the down to
		     refresh thing on the rough patch. It's no longer necessary with this
		     new version button. Instead maybe it can trigger an immediate sync?» -->
		{#if pulled > 0}
			<div
				class="sync-pull"
				class:bright={pulled >= pullAt}
				style:opacity={Math.min(pulled / pullAt, 1)}
				style:--grown={Math.min(pulled / pullAt, 1)}
			>
				<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M2.5 6.5a5.5 5.5 0 0 1 10-2M13.5 1.5v3h-3M13.5 9.5a5.5 5.5 0 0 1-10 2M2.5 14.5v-3h3" /></svg>
				{syncing ? 'sync' : 'not syncing'}
			</div>
		{/if}
		<!-- svelte-ignore a11y_no_static_element_interactions -->
		<div
			class="swipe-strip"
			class:gripped
			bind:this={stripEl}
			style:--slide="{SLIDE_MS}ms"
			style:background-position={vertical ? `0 ${worn + offset}px` : `${worn + offset}px 0`}
			ontouchstart={onTouchStart}
			{@attach (el) => on(el, 'touchmove', onTouchMove, { passive: false })}
			ontouchend={onTouchEnd}
			ontouchcancel={cancel}
		>
			{#key told}
				{#if told}
					<span class="free" aria-hidden="true" {@attach clearOfTab}>
						<!-- Drawn, not typed: a font's arrow heads are its own size and height. -->
						<span class="told" style:--told="{TOLD_MS}ms">
							<svg viewBox="0 0 32 8"><path d="M1 4h30M5 1 1 4l4 3" /></svg>
							<span class="word">swipe</span>
							<span class="more">between tabs</span>
							<svg viewBox="0 0 32 8"><path d="M1 4h30M27 1l4 3-4 3" /></svg>
						</span>
					</span>
				{/if}
			{/key}
		</div>
	{/if}
</section>
</div>

<style>
	/* A name for the pane, not a box: the section is the box. */
	.host {
		display: contents;
	}

	section {
		container: pane / inline-size;
		position: relative;
		display: flex;
		flex-direction: column;
		flex: 1;
		min-width: 0;
		min-height: 0;
		/* TWO tokens, because a badge is two boxes (da-wyofs).

		   `--badge` is the box a POINTER lands on, and only that: the row's
		   height where the pointer is fine, a finger's 24px where it is
		   coarse (reachable.test.mjs). Nobody sees it. It is set on the
		   section from `badge` above, the one number Layout.svelte's floors
		   read as well (da-kpjn).

		   `--mark` is the box that is DRAWN — the title's ground and
		   outline, the maximize's box and glyph, the `+` and the `×`. One
		   value under either pointer, because a reader looking at a phone
		   and a reader looking at a screen are looking at the same app.
		   It is the row, so everything on the bar hangs half a row outside
		   its outline and the half-row gap between panes (Layout.svelte's
		   `BORDER`) is exactly enough to hold it clear of the neighbour.

		   They were ONE token until da-wyofs, so every ask that tuned the
		   drawing moved the hit area, and every ask that tuned the hit area
		   moved the drawing on the pointer nobody was looking at. */
		--mark: var(--row);
	}

	.pane {
		background: var(--ground);
		border: 1px solid var(--rule);
		border-radius: 6px;
	}

	/* A holder has no outline to sit on, so its bar stays a row of its own.
	   The bar's edge is the flex direction: the bar is always first in the
	   DOM (so it is first for the keyboard) and the direction puts it on
	   the edge asked for. */
	.holder.edge-bottom,
	.tabbed.edge-bottom {
		flex-direction: column-reverse;
	}
	.holder.edge-left,
	.tabbed.edge-left {
		flex-direction: row;
	}
	.holder.edge-right,
	.tabbed.edge-right {
		flex-direction: row-reverse;
	}

	.titlebar {
		display: flex;
		align-items: center;
		flex: none;
		min-width: 0;
		min-height: 0;
	}

	/* A holder's bar is a row of its own, and the titles of the panes under
	   it straddle the top of the content right below it (da-om9v): the row
	   stays above them, or the tab in front — the button that opens the
	   menu (da-9vtw) — is half covered by the first child's title. */
	.holder > .titlebar {
		position: relative;
		z-index: 3;
		/* As tall as the maximize at its end (da_vmp1152r). */
		min-block-size: max(var(--big), var(--badge));
	}

	/* On a pane the bar is a LINE, not a box: zero thick, laid down the
	   middle of the 1px outline (half a pixel out from the padding box),
	   with its items centred on it — so they straddle the outline, as much
	   out as in. It takes no pointer itself (the border beside it must
	   stay grabbable); its items do. */
	.pane > .titlebar {
		position: absolute;
		z-index: 2;
		pointer-events: none;
	}
	.pane.edge-top > .titlebar {
		top: -0.5px;
		left: 0;
		right: 0;
		height: 0;
	}
	.pane.edge-bottom > .titlebar {
		bottom: -0.5px;
		left: 0;
		right: 0;
		height: 0;
	}
	.pane.edge-left > .titlebar {
		left: -0.5px;
		top: 0;
		bottom: 0;
		width: 0;
	}
	.pane.edge-right > .titlebar {
		right: -0.5px;
		top: 0;
		bottom: 0;
		width: 0;
	}

	/* A PANE OF SEVERAL TABS SECTIONS OFF ITS TOP for them (da_vmp1152r;
	   vividn, 2026-12-11: «when there are tabs, actually section off the top
	   part of the pane to have the tabs, simple vertical lines between
	   them»): the bar is a row inside the outline, ruled off from the
	   content, not a line laid on it, and the content starts below it. Its
	   far end is kept for the maximize in the corner. */
	.pane.tabbed > .titlebar {
		position: relative;
		inset: auto;
		block-size: var(--big);
		inline-size: auto;
		border-block-end: 1px solid var(--rule);
	}
	.pane.tabbed.edge-bottom > .titlebar {
		border-block-end: 0;
		border-block-start: 1px solid var(--rule);
	}
	.pane.tabbed > .titlebar > .along {
		align-self: stretch;
		padding-inline-start: 0;
	}
	/* «have the tabs take up the full width of the pane too, distributed»
	   (vividn, 2026-12-11): the row's width, less the maximize's corner and
	   edit mode's buttons, shared evenly, a long name cut inside its share. */
	.pane.tabbed .tabs {
		flex: 1 1 0;
		align-self: stretch;
		gap: 0;
		/* Edit mode's buttons scroll before they squeeze the tabs out. */
		min-inline-size: 45%;
	}
	.pane.tabbed .tabs :global(.tab) {
		flex: 1 1 0;
		min-inline-size: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
		padding-inline: 0.4rem;
		block-size: auto;
		border: 0;
		border-radius: 0;
		background: none;
	}
	.pane.tabbed .tabs :global(.tab + .tab) {
		border-inline-start: 1px solid var(--rule);
	}
	.pane.tabbed .tabs :global(.tab[aria-selected='true']) {
		background: none;
		color: var(--accent);
		box-shadow: inset 0 -2px var(--accent);
	}
	/* A row at the pane's foot marks the open tab on the side facing the content. */
	.pane.tabbed.edge-bottom .tabs :global(.tab[aria-selected='true']) {
		box-shadow: inset 0 2px var(--accent);
	}
	.pane.tabbed .tabs :global(.tab[aria-selected='true']) :global(.dot) {
		color: var(--warn);
	}

	/* How far a left-hand bar lies over the content, for a widget whose own
	   controls sit in that corner to keep clear of it (the nowview's steps,
	   the tail's header); a top bar's half row lies in the strip kept clear
	   of the maximize. The display underneath is not moved. */
	.pane.edge-left:not(.bare, .tabbed) {
		--under-left: calc(var(--row) / 2);
	}

	/* The maximize hangs 7.5px out of the outline and the rest of its 24px
	   in, at the upper right (da_vmp1152r). Over a pane with no tab row on
	   top it lies on the content's corner, as the title lay on the other
	   one, and says how far in (`--under-top`) for a widget whose own
	   controls run along its top to keep clear of it (the tail's header,
	   the stats' table, the nowview's steps). The display underneath is not
	   moved: a strip as deep across every pane cost collect its last row at
	   the foot of a laptop's page. `chromeOf` counts it. */
	.pane:not(.nested, .bare):not(.tabbed.edge-top) {
		--under-top: calc(var(--big) - 7.5px);
	}
	/* A widget's quiet line — a placeholder, «nothing yet» — wraps short of
	   it: on a phone the first one ran under it (da_vmp1152r). */
	.content :global(.quiet) {
		padding-inline-end: var(--under-top, 0px);
	}
	/* And the bar's own buttons stop short of it: the end of a top bar and
	   the start of a right-hand one, which reads top to bottom. */
	.edge-top > .titlebar > .along {
		padding-inline-end: var(--big);
	}
	.edge-right > .titlebar > .along {
		padding-inline-start: var(--big);
	}

	/* Along the left and the right the words are rotated. `vertical-rl`
	   reads top-to-bottom, which is right for the right-hand edge; the
	   left-hand bar is turned round so it reads bottom-to-top, like the
	   spine of a book on a shelf (vividn, 15:39). A half turn maps the bar's
	   box onto itself, so nothing else moves. */
	.vertical > .titlebar {
		writing-mode: vertical-rl;
	}
	.edge-left > .titlebar {
		transform: rotate(180deg);
	}

	.along {
		flex: 1;
		display: flex;
		align-items: center;
		gap: 4px;
		min-width: 0;
		min-height: 0;
		pointer-events: none;
		/* Off the rounded corners. Logical: along the bar, whichever way it runs. */
		padding-inline: 0.5rem;
	}
	.holder > .titlebar > .along {
		padding-inline-start: 0;
	}
	.align-start {
		justify-content: flex-start;
	}
	.align-center {
		justify-content: center;
	}
	.align-end {
		justify-content: flex-end;
	}
	/* The hosted box (da-ndjo): a widget's own controls, the custom pane's
	   ✎ and its command, drawn on the line as the title was. */
	.own {
		box-sizing: border-box;
		margin: 0;
		padding-inline: 0.25rem;
		block-size: var(--mark);
		line-height: calc(var(--mark) - 2px);
		min-inline-size: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		font-size: 0.75rem;
		letter-spacing: 0.06em;
		color: var(--accent);
		white-space: nowrap;
		pointer-events: auto;
		background: var(--ground);
		border: 1px solid var(--rule);
		border-radius: 4px;
	}

	.own :global(button),
	.own :global(input) {
		position: relative;
		z-index: 1;
	}

	/* The modified dot (da-crp5): the same mark the root bar puts on a
	   modified layout's tab, in the same orange, wherever the copy is
	   drawn. `:global` on the tabs, since the tab in front is PaneMenu's
	   button and carries no scope of this file's. */
	.dot,
	.tabs :global(.dot) {
		margin-inline-start: 0.3rem;
		color: var(--warn);
	}

	.own {
		flex: 0 1 auto;
	}

	/* The three badges do not stretch, and take the pointer where the line
	   they sit on does not — and nothing here MOVES one. The maximize was
	   dealt out to the bar's far corner from da-jlgp until vividn,
	   2026-09-21: «move the maximize button to be before the tab names,
	   rather than on the opposite side of the bar» (da-bzhq). So the
	   `order` and the auto margins that did it are gone, and the row is
	   drawn in the order it is written, at every alignment and on a
	   rotated bar too — which is the order the Tab walk reads. */
	.add,
	.close,
	.maximize,
	.way-out {
		flex: none;
		pointer-events: auto;
	}

	/* BIG AND AT THE UPPER RIGHT (da_vmp1152r). vividn, 2026-12-11, of the
	   14px mark: «right now it is almost invisible», and after seeing it big:
	   «Let's move the maximize button to the upper right side of the pane».
	   With the title gone it is the frame's one mark, so its box is `--big`,
	   24px, a finger's under either pointer, and the mark drawn in it 22px.
	   It is the SECTION's, not the bar's: the upper right whatever edge a
	   stored bar is on. It does not centre on the corner point, which would
	   put 12px of it in an 8px gap: it hangs 7.5px out of the outline on
	   both axes, short of the neighbour, and the rest lies inside, which the
	   content's padding or the tab row keeps clear. */
	.maximize {
		--mark: var(--big);
		position: absolute;
		z-index: 3;
		inset-block-start: calc(-7.5px - (max(var(--big), var(--badge)) - var(--big)) / 2);
		right: calc(-7.5px - (max(var(--big), var(--badge)) - var(--big)) / 2);
		inline-size: max(var(--big), var(--badge));
		block-size: max(var(--big), var(--badge));
	}
	/* The modified dot (da-crp5), which the title wore: on the mark's corner. */
	.maximize .dot {
		position: absolute;
		inset-block-start: 1px;
		inset-inline-end: 1px;
		inline-size: 6px;
		block-size: 6px;
		margin: 0;
		border-radius: 50%;
		background: var(--warn);
	}

	/* «reduce the distance […] between tabnames and the + and downarrow»
	   (vividn, 2026-09-23, da-33ves): taken in at the `+`'s end. */
	.along > .add {
		margin-inline-start: -2px;
	}

	/* THE BUTTON READS SMALLER; THE HIT AREA DOES NOT. vividn, 2026-09-22
	   (da-lihui): «maximize button didn't actually seem to get smaller
	   […] it can still be a bit smaller than it is (reduce padding
	   some)». da-fphjw shrank the GLYPH and he saw no change, because the
	   box drawn around it never moved — so the box is what moves now.

	   The way the beta ⓘ did it: the drawn thing is small, the
	   thing a finger lands on is not. The BUTTON keeps `--badge` square —
	   the 16px/24px floor `reachable.test.mjs` holds every badge to — and
	   draws nothing of its own; the ground, the outline and the radius go
	   on a `::before` smaller than it, in the same grid cell as the
	   glyph, so the two are centred together and the mark paints over the
	   ground. Two pixels of padding a side where there were four (three
	   since da-33ves, below), and the glyph is untouched: `--badge` sizes the hit area and the mark, and
	   only the visible box is off it now.

	   `.control.badge`'s hover colours the BUTTON's border, which is not
	   the one on the screen any more, so the drawn edge follows a
	   property that all three states set.

	   The size of that drawn box came off `--badge` until da-wyofs, which
	   meant it was 12px under a cursor and 20px under a finger — the same
	   badge drawn twice, at two sizes, and only the first of them ever
	   measured. It comes off `--mark` now, so it is one size for everyone:
	   12px until «now the maximize button is too small, make a little
	   bigger» (vividn, 2026-09-23, da-33ves), and two pixels off `--mark`
	   since — 14px, which is what the `+` and the `×` beside it
	   paint (below). It was the one badge on the row drawn smaller.

	   THE OTHER BADGES ARE THE SAME CLAIM, so they are the same rule
	   (da-wyofs; the `×` joined them in da-efr4i). The `+` and the `×`
	   drew their ground and outline on the
	   BUTTON, which is `--badge` square: on a phone that put a 24px box on
	   a bar whose panes are eight pixels apart, and the badge of the pane
	   below lay 3.5px over the pane above — half of vividn's «overlap with
	   other panes», the title being the other half. They keep the finger's
	   box and draw inside it, like the maximize. Their box is `--mark`
	   whole rather than inset from it: that is the size they have always
	   drawn at under a cursor, and nothing about a cursor changes here.
	   `--mark` less two, as painted: the inset is from the button's
	   PADDING box, one transparent pixel inside its border. Absolutely placed instead of `grid-area`, because their glyph
	   is a character and an anonymous grid item cannot be sent to a named
	   cell; `isolation` makes the button the stacking context the `z-index`
	   is measured in, so the box lands under the glyph and over nothing
	   else. The class is repeated, which is what lets these outweigh
	   `.control.badge:hover:not(:disabled)` in `app.css` and keep the
	   button's own outline away under the pointer: Svelte 4 repeated its
	   scope class to the same weight, and Svelte 5 adds it once.
	   Asserted in layout-maximize.test.mjs.

	   ⚑ THE `×` WAS IN FLIGHT WHILE THIS LANDED and the two rebased past
	   each other with no conflict, which is how a badge comes to be on the
	   row and off this mechanism: it went on drawing on its BUTTON. Under
	   a cursor that is invisible, `--badge` and `--mark` being the same
	   16px there; under a finger it was a 24px drawn box between two 16px
	   ones, and one more of the bleeds da-wyofs removed. The tests read
	   every badge now, and read both pointers, which is what makes the
	   next one arrive noisily instead of quietly. */
	.maximize,
	.add,
	.close {
		--edge: var(--rule);
	}
	/* The maximize's glyph in the bright ink at rest, not the muted one, and
	   no accent outline (vividn, 2026-12-14: «I don't like the highlighted
	   borders actually […] make the font of the maximize icon white instead
	   of dimmed», da_9ck3jqor). Twice, to outweigh `.control`'s muted ink
	   and stay under the badge's hover in app.css. */
	.maximize.maximize {
		color: var(--ink-bright);
	}
	/* The gear says a hold edits this pane (`editThis`), so it is drawn only
	   where one does, filled where the ticks are stroked. */
	.maximize svg .gear {
		fill: currentColor;
		stroke: none;
	}
	.maximize.maximize.maximize.maximize,
	.add.add.add.add,
	.close.close.close.close,
	.way-out.way-out.way-out.way-out {
		background: none;
		border-color: transparent;
	}
	/* A widget's modify mode (da-k5hu5): its ↺ and ✓ in the accent, the ✓
	   filled, as the root tab's are (RootBar.svelte); a pane it is not on
	   has its bar dimmed. */
	.way-out {
		--edge: var(--accent);
		color: var(--accent);
	}
	.way-out.apply {
		--ground: var(--accent);
		color: var(--page);
		font-weight: 700;
	}
	.titlebar.dim,
	.maximize.dim {
		opacity: 0.4;
	}
	.maximize::before {
		content: '';
		grid-area: 1 / 1;
		inline-size: calc(var(--mark) - 2px);
		block-size: calc(var(--mark) - 2px);
		background: var(--ground);
		border: 1px solid var(--edge);
		border-radius: 5px;
	}
	.add,
	.close,
	.way-out {
		position: relative;
		isolation: isolate;
	}
	.add::before,
	.close::before,
	.way-out::before {
		content: '';
		position: absolute;
		z-index: -1;
		box-sizing: border-box;
		inset: calc((var(--badge) - var(--mark)) / 2);
		background: var(--ground);
		border: 1px solid var(--edge);
		border-radius: 6px;
	}
	.maximize:hover:not(:disabled),
	.maximize:focus-visible,
	.maximize[aria-pressed='true'],
	.add:hover:not(:disabled),
	.add:focus-visible,
	.close:hover:not(:disabled),
	.close:focus-visible {
		--edge: var(--accent);
	}

	/* Edit mode, a pane's or the page's (da-vvcxc), is very visibly a mode:
	   every pane's outline is the accent and twice as heavy. */
	.pane.editing {
		border-color: var(--accent);
		box-shadow: 0 0 0 1px var(--accent);
	}
	/* A flat mono-colour mark in `currentColor` (da-tnv3's rule for the
	   lock): strokes, so the two states are the same weight, and `block`
	   so a rotated bar does not give the box a baseline's slack.

	   The box is INSIDE the drawing, not the 16px the viewBox is: a mark is
	   `--mark` square with a 1px outline, so a 16px glyph on a 16px mark
	   hung a pixel out of each side (da-jlgp). FOUR pixels in from it —
	   three until «it can be a bit smaller as well» (vividn, 2026-09-21,
	   da-fphjw) — and square, so which way the bar runs makes no
	   difference to it. Off `--mark` and not `--badge` since da-wyofs: a
	   glyph a cursor saw at 8px was drawn at SIXTEEN under a finger, which
	   is the literal doubling vividn saw. The HIT AREA is not touched: the
	   mark is one size and the button stays the 16px/24px floor
	   `reachable.test.mjs` holds it to. The stroke does not scale with the
	   box — a hairline at 8px and a slab at 16px are the same mark drawn
	   twice — so it stays the 1.25px it was drawn as.

	   Its grid cell is named because the `::before` above names one: an
	   auto-placed item is put in the next FREE cell, so an unnamed glyph
	   would fall into a second row and neither would be centred. */
	.maximize svg {
		display: block;
		grid-area: 1 / 1;
		inline-size: calc(var(--mark) - 8px);
		block-size: calc(var(--mark) - 8px);
		fill: none;
		stroke: currentColor;
		stroke-width: 1.25;
		stroke-linecap: round;
		stroke-linejoin: round;
	}
	.maximize svg path {
		vector-effect: non-scaling-stroke;
	}

	/* Filling the page is a state, so it is drawn as one — the ink here,
	   and the drawn edge in the `--edge` rule above. */
	/* Repeated to outweigh the badge's hover colour in app.css, as above. */
	.maximize.maximize.maximize.maximize[aria-pressed='true'] {
		color: var(--accent);
	}

	.tabs {
		display: flex;
		gap: 4px;
		min-width: 0;
		min-height: 0;
		/* A strip longer than its bar is CUT at the bar, never drawn past
		   it: a pane's bar lies along that pane's outline, so anything of
		   it outside the pane is inside a neighbour (da-om9v's rule). It
		   was four pixels from happening on a phone with three tabs on a
		   vertical bar, and the taller bottom bar of da-xfa4 spent those
		   four; the tabs give way instead, which is what everything else
		   in this app does when it runs out of room. */
		overflow: hidden;
		pointer-events: auto;
	}

	/* `.control` (app.css) is the pill. On the line a tab is the title's
	   shape and height, and a smaller radius than a control gets elsewhere
	   — the line it straddles is 1px, and 6px of round on a 16px box reads
	   as a lozenge. `:global`, and under `.tabs` so that it reaches no
	   further: the tab in front is drawn by PaneMenu, being the button
	   that opens the menu (da-9vtw), and carries no scope of this file's. */
	.tabs :global(.tab) {
		block-size: var(--mark);
		padding-block: 0;
		padding-inline: 0.5rem;
		border-radius: 4px;
		font-size: 0.75rem;
		line-height: 1;
		letter-spacing: 0.06em;
		white-space: nowrap;
		/* `min-inline-size: auto` is a flex item's own words, so a strip
		   of nowrap tabs cannot shrink at all without this. With it they
		   share what the bar has and each cuts to an ellipsis. */
		min-inline-size: 0;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	/* The tab in front says so with its outline, which is why the hover
	   below is here and not on `.control`: it has to be able to argue with
	   this rule, and it can only do that from inside the component. */
	.tabs :global(.tab[aria-selected='true']) {
		color: var(--accent);
		border-color: var(--accent);
	}

	/* CLEARER TABS (da_vmp1152r), vividn, 2026-12-11: «a wider tab bar with
	   clearer tab buttons». More room for each name, and the tab in front
	   filled, so which one is open reads at a glance. */
	.tabs {
		flex: 0 1 auto;
		gap: 6px;
	}
	.tabs :global(.tab) {
		padding-inline: 0.9rem;
	}
	.tabs :global(.tab[aria-selected='true']) {
		background: var(--accent);
		color: var(--page);
	}
	.tabs :global(.tab[aria-selected='true']) :global(.dot) {
		color: var(--page);
	}

	/* EDIT MODE'S BUTTONS (da_vmp1152r): on the line, as the tabs are, and
	   scrolled along it where a narrow pane has no room for them all. A word
	   keeps the finger's box and draws the row's inside it, as the `+` does.
	   The `⋯` holds the whole list, so it never scrolls away and the row
	   never gives way past it: a phone's pane of three tabs had none left.
	   Short of room the buttons give way before the tabs do, which say what
	   is being edited (vremya, #2515: «the tab names stop being readable in
	   the mode where you'd most want to know which tab you're editing»). */
	.edits {
		display: flex;
		align-items: center;
		gap: 4px;
		flex: 0 10 auto;
		min-inline-size: calc(var(--badge) + 0.8rem);
		overflow: auto hidden;
		scrollbar-width: none;
		pointer-events: auto;
	}
	.edits > :global(*) {
		flex: none;
	}
	.edits :global(.word),
	.edits :global(.menu) {
		/* In a row, so an `act` chevron stands after the words (a grid stacked it under them). */
		display: inline-flex;
		align-items: center;
		position: relative;
		isolation: isolate;
		inline-size: auto;
		min-inline-size: var(--badge);
		padding-inline: 0.4rem;
		font-size: 0.75rem;
		letter-spacing: 0.06em;
		white-space: nowrap;
		color: var(--accent);
		background: none;
		border-color: transparent;
	}
	/* Too narrow for them, the word buttons go and the `⋯`, which holds the
	   whole list, stays: nothing on the row lies over another, and the gap's
	   grip stays clear (da_vmp1152r, vremya on a phone's edit row). */
	@container pane (inline-size < 560px) {
		.edits :global(.word) {
			display: none;
		}
	}
	.edits :global(:is(.word, .menu))::before {
		content: '';
		position: absolute;
		z-index: -1;
		inset: calc((var(--badge) - var(--mark)) / 2) 0;
		background: var(--ground);
		border: 1px solid var(--accent);
		border-radius: 4px;
	}

	.tabs :global(.tab:hover),
	.tabs :global(.tab:focus-visible) {
		color: var(--accent-bright);
	}

	/* Orange rather than red: this is "your data is not safe yet", which
	   is a warning about the future, not a report of a failure that
	   already happened. It has to be visible at a glance from across a
	   desk. (From Pane.svelte, which drew it before there was a frame.) */
	.pane.alarm {
		border-color: var(--alarm);
		box-shadow: 0 0 0 1px var(--alarm) inset;
	}
	/* The content box: `Pane.svelte` inside a frame is `display:
	   contents`, so its scrolling body is this box's own flex item and
	   takes the room. */
	.content {
		position: relative;
		display: flex;
		flex-direction: column;
		flex: 1;
		min-width: 0;
		min-height: 0;
	}

	/* The swipe's motion (da-kcmp, da-24fgb): the content box stays and
	   clips, and what moves in it is the strip — the tab in front, a box
	   of the content's size (TabBody.svelte), and its neighbour a box
	   away. Under the finger they follow it with no transition at all;
	   the slide the release finishes and the snap back of one too short
	   are the same strip, moved with one, which each tab body takes inline
	   (`moves`). Under `prefers-reduced-motion` nothing is ever
	   `moving` (the handlers), so the swap is the instant one it was. */
	.content.moving > :global(.tab-body.beside) {
		visibility: visible;
		clip-path: none;
	}
	.content.gliding > :global(.tab-body:is(:not(.behind), .beside)) {
		transition: transform var(--slide) ease-out;
	}
	/* Under reduced motion a place arrives or leaves by a fade (da-6du3o). */
	.content.fading {
		animation: fade var(--slide) ease-out;
	}
	@keyframes fade {
		from {
			opacity: 0;
		}
	}
	/* A pane dragged down to its frame (da-zh2o) shows nothing of its
	   widget outside it — the body's own padding included. A widget with
	   more in it than the box holds scrolls inside its own body. */
	.clip > .content {
		overflow: hidden;
	}

	/* Only the root scrolls, of the frames: a split whose children's
	   floors do not fit overflows into it and the page scrolls to the
	   rest. A widget's own body may scroll inside its pane. */
	.root > .content {
		overflow: auto;
	}
	/* A root tab's one pane scrolls as the root did when the widget filled
	   it (da-7nh4l): a widget with no scroller of its own, the stats on a
	   short phone, is read to its end, not cut off at the pane's edge. */
	.lone > .content {
		overflow: auto;
	}
	/* The strip's frame: what hangs out of the box is not drawn. And a
	   transformed box widens the overflow of whatever scrolls it — the
	   root's content IS the page's scroller — so while it is moving,
	   nothing scrolls to the part hanging out. Along the swipe's axis alone,
	   the only way the strip moves (da-y7k1m): `overflow: hidden` both ways
	   made the page's scroller no scroller for the length of every swipe,
	   and iOS, which builds a scroller as a view of its own, took it down
	   and built it again around the scrollers inside it, the welcome's text
	   among them, which no finger scrolled again (vividn's iPhone SE). Kept
	   a scroller across, it is never taken down. `clip`, which a box that
	   scrolls the other way computes to `hidden`, and one that does not
	   leaves as it was: `hidden` would make it scroll. */
	section:not(.vertical) > .content.moving {
		overflow-x: clip;
	}
	section.vertical > .content.moving {
		overflow-y: clip;
	}
	/* A layout's panes are inset from its frame: the page's own gap all
	   round (`BORDER`, Layout.svelte — half a row), so the two outlines
	   read as two rather than as one thick line, and the maximize's whole
	   box along the top and on the bar's edge (`--big`, da_vmp1152r): the
	   layout's maximize reaches 16.5px in at the upper right and its pane's
	   there 7.5px out, which without it land on each other (da-9puz).
	   `chromeOf` counts this. */
	.pane.nested > .content {
		padding: calc(var(--row) / 2);
	}
	.pane.nested > .content {
		padding-top: var(--big);
	}
	.pane.nested.edge-bottom > .content {
		padding-bottom: var(--big);
	}
	.pane.nested.edge-left > .content {
		padding-left: var(--big);
	}
	.pane.nested.edge-right > .content {
		padding-right: var(--big);
	}

	/* A holder's strip is a row of its own, and the panes under it hang
	   their titles — and their badges — half a row above their outlines:
	   the content keeps that half clear on the strip's edge, or the strip
	   lies over them (da-cesj). Only a holder with a strip; one without
	   draws none and moves nothing. `chromeOf` counts this.

	   `--badge` AND NOT `--mark` (da-wyofs, which nearly got this wrong).
	   Everywhere else on the bar the two panes are only neighbours and
	   what matters is what is drawn — a finger's four pixels of slack
	   either side of the mark are not on the screen, so they cannot lie
	   over anything. A strip is not a neighbour: it is an opaque row that
	   paints AND TAKES THE POINTER above what is under it (`z-index: 3`,
	   over the panes' 2). What slides beneath it is not merely hidden, it
	   is untappable — so what this has to keep clear is the box a finger
	   lands on. `layout-menu.test.mjs`'s two Split-in-a-tab-stack cases
	   are that claim, and they are read under a coarse pointer. */
	.holder.edge-top:not(.bare) > .content {
		padding-top: calc(max(var(--row), var(--badge)) / 2);
	}
	.holder.edge-bottom:not(.bare) > .content {
		padding-bottom: calc(max(var(--row), var(--badge)) / 2);
	}
	.holder.edge-left:not(.bare) > .content {
		padding-left: calc(max(var(--row), var(--badge)) / 2);
	}
	.holder.edge-right:not(.bare) > .content {
		padding-right: calc(max(var(--row), var(--badge)) / 2);
	}

	/* The titles along the page's own edges hang half their row outside
	   their panes — their badges half theirs — and the scroller would cut
	   that half off: it reaches out over the page's margin by that much
	   and pads it back, so the panes stay where they were and their titles
	   are whole. The badge again, not the mark: a cut here takes the
	   OUTERMOST pixels of a badge, which under a finger are the hit area's
	   and not the drawing's, and a control at the page's edge is the one
	   that can least afford to lose them. */
	.holder.root.bare > .content {
		margin: calc(max(var(--row), var(--badge)) / -2);
		padding: calc(max(var(--row), var(--badge)) / 2);
	}

	/* THE SWIPE STRIP (da-k5kwu). vividn, 2026-10-30: «the space between the
	   output section and the bottommost widget be the dedicated intertab
	   swiping space, we can increase its width slightly maybe x1.3, give it a
	   textured background like a rough patch, and a dim <---- swipe between
	   tabs ---->». The words went (da_gtzitng3) and came back fitted beside the
	   output's tab (da_yzp8l5zj). That space was the page's 0.75rem (`.frame`,
	   routes/+page.svelte), so the strip fills it edge to edge and the root
	   gives up the rest, `--strip-rise`: a maximized pane stops there too
	   (Layout.svelte). Over the content, whose padding reaches under it. A
	   short phone keeps the gap's own height: at 412×563 the rise took the
	   sliver of yesterday from the day strip (da-frewq). And 1.3× as tall again
	   (da-sz4f6), vividn, 2026-10-31: «increase the height of the rough patch
	   x1.3»: 16px to 20.8px. Set on the page rather than the section, so
	   the bar's warnings stand over the strip, not under it (PromptBar.svelte,
	   da-ahwmc). On a phone it is the margin between the widgets and the time
	   controls (da_su5inevc), 28.8px (da_k8vmb16m), vividn, 2026-12-24: «that
	   rough patch is way too big now. it eats up too much real estate like
	   that. let's make it 60% of it's current width», which was 48px. */
	:global(:root:has(section.stripped)) {
		--strip-rise: 0px;
		--strip-height: calc(0.75rem + var(--strip-rise));
	}
	@media (max-width: 720px) {
		:global(:root:has(section.stripped)) {
			/* Over the page's own 0.75rem: 28.8px in all. */
			--strip-rise: 1.05rem;
		}
	}
	/* A short phone's is 24px, 60% of its 40: at 390×664 Collect's rows have little room (collect-rest and collect-kinds tests) */
	@media (max-width: 720px) and (max-height: 700px) {
		:global(:root:has(section.stripped)) {
			--strip-rise: 0.75rem;
		}
	}
	@media (min-width: 721px) and (min-height: 600px) {
		:global(:root:has(section.stripped)) {
			--strip-rise: 0.55rem;
		}
	}
	.stripped {
		padding-bottom: var(--strip-rise, 0px);
	}
	/* Tiny scattered dots (`--rough`, app.css). vividn, 2026-10-30: «I like
	   scattered the best». */
	.swipe-strip {
		--safe-foot: env(safe-area-inset-bottom, 0px);
		position: absolute;
		left: -0.75rem;
		right: -0.75rem;
		bottom: -0.75rem;
		z-index: 4;
		height: var(--strip-height);
		display: flex;
		background: var(--rough), var(--strip-ground);
		color: white;
		font-size: 0.78rem;
		line-height: 1;
		white-space: nowrap;
		touch-action: none;
		transition: background-position var(--slide) ease-out;
	}
	.swipe-strip.gripped {
		transition: none;
	}
	/* The strip's width right of the output's tab (`clearOfTab`). */
	.free {
		flex: 1;
		min-width: 0;
		display: grid;
		place-items: center;
		overflow: hidden;
		container-type: inline-size;
	}
	/* Held for most of its life and then gone, as the output tab's word is. */
	.told {
		display: flex;
		align-items: center;
		gap: 0.4em;
		animation: told-fade var(--told) ease-out forwards;
	}
	/* Each step a little wider than what it draws, whatever the font. */
	@container (max-width: 15rem) {
		.more {
			display: none;
		}
	}
	@container (max-width: 8rem) {
		.word {
			display: none;
		}
	}
	@container (max-width: 4.75rem) {
		.told {
			display: none;
		}
	}
	@keyframes told-fade {
		0%,
		70% {
			opacity: 1;
		}
		100% {
			opacity: 0;
		}
	}
	@media (prefers-reduced-motion: reduce) {
		.swipe-strip {
			transition: none;
		}
		.told {
			animation: none;
		}
	}
	.told svg {
		width: 2.5em;
		height: 0.7em;
		fill: none;
		stroke: currentColor;
		stroke-width: 1;
		stroke-linecap: round;
		stroke-linejoin: round;
	}
	/* What a pull down on the strip is about to do, over the widget above the
	   strip since the finger hides what is under it: it grows with the pull,
	   and is bright past the line, where a lift syncs, or says it would not. As the
	   output's × comes out (da-uqx7n). */
	.sync-pull {
		position: absolute;
		left: 50%;
		bottom: calc(var(--strip-rise, 0px) + 0.5rem);
		z-index: 4;
		display: flex;
		flex-direction: column;
		align-items: center;
		padding: 0.3rem 0.5rem;
		translate: -50% 0;
		scale: calc(0.4 + 0.6 * var(--grown));
		transform-origin: bottom;
		background: var(--ground);
		border: 1.5px solid currentColor;
		border-radius: 0.5rem;
		color: var(--quiet);
		font-size: 0.7rem;
		pointer-events: none;
	}
	.sync-pull.bright {
		background: var(--accent);
		color: var(--ground);
	}
	.sync-pull svg {
		width: 1.2rem;
		height: 1.2rem;
		fill: none;
		stroke: currentColor;
		stroke-width: 1.5;
		stroke-linecap: round;
		stroke-linejoin: round;
	}
</style>
