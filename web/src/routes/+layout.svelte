<!--
	The app shell.

	The top bar over the page, and the root tabs a bar of destinations under it at a phone's foot or a
	rail down a wide screen's left (da_ny50xf4t, RootBar.svelte). The
	PAGE: a scroller holding three boxes — the dashboard, the log, and
	the bottom bar, which is the output over the input (da-ckw3, da-mwp4m). The document itself still never scrolls, and neither does
	this box under any gesture of the browser's: it is `overflow: hidden`
	and the only thing that moves it is the bar's own drag and wheel
	(#lib/log.ts, which has the arithmetic that makes the two rest states
	exact). Panes inside the page scroll individually (see #lib/Pane.svelte),
	so at rest the bottom bar — the prompt, the brand, the receipt — stays
	put whatever the page does, on a phone too.

	The shell is FIXED to the viewport the browser paints, not sized in
	viewport units (da-31ts): an installed PWA resolved `100dvh` before its
	system bars settled, too tall, and hung the bottom bar below the screen
	until a rotation re-resolved it. A fixed box follows the browser's own
	chrome sliding in and out, which is what `100dvh` was there for, and
	`followViewport` narrows it to what is VISIBLE — above an on-screen
	keyboard that only shrinks the visual viewport (iOS) — measured on every
	viewport change and once more after load.
-->
<script lang="ts">
	import { onMount, tick, type Snippet } from 'svelte';
	import { resolve } from '$app/paths';
	import '../app.css';
	import { schedule } from '#lib/backups.ts';
	import { installConsole } from '#lib/console.ts';
	import { holdPage, pinched } from '#lib/pans.ts';
	import BarLog from '#lib/BarLog.svelte';
	import { attach, foot, glideEnds, logHeight, shown } from '#lib/log.ts';
	import PromptBar from '#lib/PromptBar.svelte';
	import LastStrip from '#lib/LastStrip.svelte';
	import Waiting from '#lib/Waiting.svelte';
	import Damaged from '#lib/Damaged.svelte';
	import { damaged } from '#lib/damaged.ts';
	import RootBar from '#lib/layout/RootBar.svelte';
	import PlaceModal from '#lib/layout/PlaceModal.svelte';
	import RetimeSheet from '#lib/layout/RetimeSheet.svelte';
	import Tour from '#lib/Tour.svelte';
	import TimePicker from '#lib/TimePicker.svelte';
	import { pickTime } from '#lib/cursor.ts';
	import { boot as bootEngine } from '#lib/layout/engine.ts';
	import { besideBar, boot as bootShell, openPlace } from '#lib/layout/shell.ts';
	import { layout } from '#lib/layout/current.ts';
	import { hidesPanel } from '#lib/layout/tree.ts';
	import { fieldPill } from '#lib/bar.ts';
	import { newField } from '#lib/fieldWidget.ts';
	import { approving, joining } from '#lib/syncView.ts';
	import { get, toStore } from 'svelte/store';
	import { colorOf, currentDb, DEFAULT_DB, INTERNAL_DB, refusedDb } from '#lib/database.ts';
	import { browser } from '$app/env';
	import { page } from '$app/state';
	import { landed } from '#lib/back.ts';

	let { children }: { children?: Snippet } = $props();

	// A back or a forward: where it landed (da-iw3j8).
	$effect(() => landed(page.state));

	// `?db=<name>` (da-vk1x). Off `page.url` rather than `location`, so a
	// client-side navigation that changes the query re-renders the title and
	// the refusal with it; the seam reads the same query for itself.
	const url = toStore(() => page.url);
	const db = $derived($url ? currentDb() : DEFAULT_DB);
	const refused = $derived($url ? refusedDb() : null);
	/** A widget's demo (da-2fxiz): its page alone, which boots what it needs itself (DemoPlayer.svelte). */
	const demo = page.route.id === '/demo';
	/**
	 * The root tab in front hides the control panel (`hidesPanel`): the time controls, the input bar, the output with its
	 * log and the last command's strip are not drawn, and take no room. da_3lfcvrct, vividn, 2026-12-24: «bring back the
	 * idea of different pages being able to hide the control panel (input/output/time sections)».
	 */
	const front = $derived($layout.root.tabs[$layout.root.active]);
	const inputless = $derived(hidesPanel(front, $fieldPill !== null && $newField === null));

	// The input bar slides up into place as a tab that shows it comes in front, and down out of sight as one that
	// does not (da_fnhwvum4), vividn, 2026-12-14: «the input bar slides up into place (quickly 200ms but with some
	// nice easing)». Going, it stands over the page for the slide (`leaving`); the page is already its new height.
	const SLIDE_MS = 200;
	let pages: HTMLElement | undefined = $state();
	let leaving = $state(false);
	let sliding: Animation | undefined;
	let showed: boolean | undefined;
	let turn = 0;
	$effect(() => {
		const shows = !inputless;
		const was = showed;
		showed = shows;
		if (was === undefined || was === shows) return;
		const mine = ++turn;
		sliding?.cancel();
		const slides = !matchMedia('(prefers-reduced-motion: reduce)').matches;
		leaving = !shows && slides;
		if (!slides) return;
		void tick().then(() => {
			const below = { transform: 'translateY(100%)' };
			// Going, the page has the strip's room too.
			const gone = { transform: 'translateY(calc(100% + var(--last-room)))' };
			const placed = { transform: 'none' };
			const bar = mine === turn ? pages?.querySelector('.prompt-bar') : null;
			sliding = bar?.animate(shows ? [below, placed] : [placed, gone], { duration: SLIDE_MS, easing: 'cubic-bezier(0.2, 0.8, 0.2, 1)' });
			// On a clock and not the animation's end: a bar remounted meanwhile (a database switched) never slid.
			if (!shows) setTimeout(() => mine === turn && (leaving = false), SLIDE_MS);
		});
	});

	// The page's base color says which database it is (da-y992): a hue, a
	// saturation and a lightness derived from the name (da-wikou), and every
	// accent and ground in app.css is drawn from them.
	//
	// Written on the DOCUMENT rather than on `.shell`, because the things
	// that most need to agree with the page are not inside it: a menu, a
	// chooser and a confirm dialog are all moved out to `document.body`
	// (PaneMenu's `portal`), where a custom property set on the shell does
	// not reach.
	$effect.pre(() => {
		if (!browser) return;
		const { hue, sat, shift } = colorOf(db);
		const { style } = document.documentElement;
		style.setProperty('--hue', String(hue));
		style.setProperty('--sat', String(sat));
		style.setProperty('--shift', `${shift}%`);
	});

	// `window.datum` — the command seam at the browser's own prompt, mounted
	// with the layout (not on a demo's). See #lib/console.ts. Then the two boots: the engine's
	// (the database, the bar's fields) and the shell's (the root tabs),
	// which every route needs — a `/<name>` opens a tab into a booted shell.
	onMount(() => {
		// This boot mounted: a later one whose modules fail may reload again (app.html, da-13r7d).
		try {
			sessionStorage.removeItem('datum.bootRetried');
		} catch {}
		if (demo) return;
		installConsole(window as unknown as Record<string, unknown>);
		void bootEngine();
		void bootShell();
		// Backup plans run while a tab is open (da-9ow8m, #lib/backups.ts).
		schedule();
		// A join or approve link still waiting for its card (da-amhrv): the
		// `/sync/…` route opens the place itself, but a reload lands on `/`
		// with the link held in the tab alone.
		if (!location.pathname.startsWith(`${resolve('/')}sync/`) && (get(joining) || get(approving))) void openPlace('sync');
		const unhold = holdPage();
		const unfollow = followViewport();
		return () => (unhold(), unfollow?.());
	});

	/**
	 * Hand the page's scroller to the bar, which is the only thing that
	 * moves it (da-ckw3, #lib/log.ts).
	 */
	const page_scroller = (el: HTMLElement) => ({ destroy: attach(el) });

	/**
	 * An on-screen keyboard is up (da_qk7ed55i): on a touch screen, with a text entry focused, the visible viewport
	 * is `KEYBOARD_PX` shorter than the tallest seen at this width. The tallest seen, since Android's keyboard
	 * shrinks the layout viewport too. 150 is under a phone's keyboard, and over a URL bar or iOS's form bar alone.
	 */
	const KEYBOARD_PX = 150;
	let keyboard = $state(false);
	const tallest = new Map<number, number>();
	function keyboardUp({ width, height }: VisualViewport) {
		const full = Math.max(tallest.get(width) ?? 0, height, document.documentElement.clientHeight);
		tallest.set(width, full);
		return full - height >= KEYBOARD_PX && matchMedia('(pointer: coarse)').matches && !!document.activeElement?.matches('input, textarea, [contenteditable]');
	}

	/**
	 * Hand the shell the visible viewport's height and top as
	 * `--viewport-height` / `--viewport-top` (da-31ts), on every change a
	 * phone makes to it — the visual viewport's own `resize` and `scroll`
	 * (a keyboard, the URL bar), `orientationchange`, `pageshow` (a PWA
	 * brought back) — and once more a frame after mounting, because a launch that
	 * measured wrong sends no event to correct itself. vividn: a rotation
	 * cured it, «so maybe just one size refresh is necessary after the page
	 * loads». Not while pinch-zoomed: there the visible part is a
	 * magnifier's view, not a smaller screen. The top is held to the room a
	 * keyboard leaves, between 0 and the layout viewport less the visible
	 * part (da-atwj6): an iOS rubber-band moves `offsetTop` past it with the
	 * height unchanged, and the shell followed it a frame late, against the
	 * finger.
	 *
	 * And `--below-page`, the screen below the page, where a browser says it
	 * (Firefox's `mozInnerScreenY`): Firefox for Android's browser gives the
	 * gesture bar's height as `safe-area-inset-bottom` and paints that bar
	 * itself, under the page, so the shell's inset is taken off by it and
	 * left no band of empty space under the bar (da-yh4w0).
	 */
	function followViewport() {
		const viewport = window.visualViewport;
		if (!viewport) return;
		const root = document.documentElement.style;
		const measure = () => {
			if (pinched()) {
				root.setProperty('--page-overscroll', 'auto');
				root.removeProperty('--viewport-height');
				root.removeProperty('--viewport-top');
				root.removeProperty('--below-page');
				keyboard = false;
				return;
			}
			root.removeProperty('--page-overscroll');
			keyboard = keyboardUp(viewport);
			root.setProperty('--viewport-height', `${viewport.height}px`);
			const room = Math.max(0, document.documentElement.clientHeight - viewport.height);
			root.setProperty('--viewport-top', `${Math.min(Math.max(viewport.offsetTop, 0), room)}px`);
			const { mozInnerScreenY } = window as { mozInnerScreenY?: number };
			if (mozInnerScreenY !== undefined)
				root.setProperty('--below-page', `${Math.max(0, screen.height - mozInnerScreenY - viewport.height)}px`);
		};
		measure();
		const frame = requestAnimationFrame(measure);
		// A blur is measured once its tap is over: the destinations coming back between a press and its click
		// would move what was pressed. The keyboard's own going is a `resize`.
		const blurred = () => setTimeout(measure, 300);
		addEventListener('focusin', measure);
		addEventListener('focusout', blurred);
		viewport.addEventListener('resize', measure);
		viewport.addEventListener('scroll', measure);
		addEventListener('orientationchange', measure);
		addEventListener('pageshow', measure);
		return () => {
			cancelAnimationFrame(frame);
			removeEventListener('focusin', measure);
			removeEventListener('focusout', blurred);
			viewport.removeEventListener('resize', measure);
			viewport.removeEventListener('scroll', measure);
			removeEventListener('orientationchange', measure);
			removeEventListener('pageshow', measure);
		};
	}
</script>

<svelte:head>
	<title>{db === DEFAULT_DB ? 'datum' : `datum · ${db}`}</title>
</svelte:head>

<!--
	No native drag-and-drop anywhere (da-mcvmi). Every drag on the page is a pointer drag of its own, and
	Chromium takes a press inside a text selection as a drag of that selection, `user-select: none` or not:
	`dragstart`, then `pointercancel` before the drag's slop, so the drag never began (da-w4rrn). What this
	gives up is dragging selected text, an image or a link out of the page to another app.
-->
<svelte:window ondragstart={(e) => e.preventDefault()} />

{#if demo}
	{@render children?.()}
{:else}
<div
	class="shell"
	class:inputless
	class:keyboard
	style="--shown: {$shown}px; --log-height: {inputless ? 0 : $logHeight}px; --output-foot: {$foot}px"
	data-glide-ends={$glideEnds}
>
	<!-- Behind a sheet beside the bar, all but the bar is inert (da-njt0f). -->
	<div class="veiled" inert={$besideBar}><RootBar {keyboard} /></div>
	{#if $damaged !== null}<Damaged db={$damaged} />{:else}<Waiting />{/if}

	<!-- The page. Moved by the bar and by nothing else: see the header. -->
	<div class="pages" use:page_scroller bind:this={pages}>
		<main inert={$besideBar}>
			{#if refused !== null}
				<!--
					The one database the page may not be pointed at is the app's own
					(da-vk1x): `_internal` holds the saved layouts, and a frame drawn
					on it would be reading its own furniture as data. A path is
					refused for a plainer reason — there is no filesystem out there
					for it to be a path into. Either way the app underneath is the
					default database, so the prompt still works while this is read.
				-->
				<p class="notice">
					{refused === INTERNAL_DB
						? `“${INTERNAL_DB}” is datum.day's own database — the saved layouts live there, not your entries.`
						: `“${refused}” is not a database name.`}
					showing <code>{DEFAULT_DB}</code> instead. <a href={resolve('/')}>home</a>
				</p>
			{:else}
				{@render children?.()}
			{/if}
		</main>

		<div class="veiled" class:gone={inputless} inert={$besideBar}><BarLog /></div>
		<!-- Leaving, it is gone but for the slide: `aria-hidden` too, since a role query that skips no `inert` would find two choosers (da_j2a70qai). -->
		<div class="veiled" class:gone={inputless && !leaving} class:leaving inert={leaving} aria-hidden={leaving || undefined}><PromptBar /></div>
	</div>
	{#if !inputless}<LastStrip inert={$besideBar} />{/if}
	<PlaceModal />
	<RetimeSheet />
</div>
<!-- Outside the shell, a size container, which would be its fixed boxes' frame. -->
<Tour />
{#if $pickTime}<TimePicker />{/if}
{/if}

<style>
	/* See the note above. `100%` is the layout viewport the shell is fixed
	   to; `--viewport-height` the visible part of it, which is never taller,
	   so a stale measurement can only be ignored, never hang the bar below
	   the screen. The insets keep a notch or a home indicator off the
	   prompt. A size container, so a box inside is a share of THIS box
	   rather than of `vh`.

	   THE BAR'S TWO HEIGHTS ARE DECLARED HERE, together and nowhere else
	   (da-ckw3): the bar is the sum of them, and the dashboard is what is
	   left of the page when that sum is taken off it, so the two numbers
	   have to be read in one place by both. vividn: «we may have to play
	   around with the heights some» — this is where. Folded, the bar is the
	   input row alone and the dashboard gains the output's height back;
	   that is the only thing that ever reflows the dashboard. */
	.shell {
		/* vividn, 2026-09-18: "increase fontsize of input bar slightly, and
		   decrease height of input bar so that there is not so much wasted
		   space with padding". The row was 3.6rem for symmetry with the
		   output section; it only ever needed to hold a 1.25rem line, and the
		   rest was padding. The OUTPUT keeps its 3.6rem — that number is the
		   four raw lines and the two-line document it has to hold
		   (BarResult.svelte), and it is not the row's to shrink. */
		/* 52px since da_ljl0j4av: the field's point, its state and the key boxes (42px, «a bit taller on the value boxes so
		   the text doesn't get too small») are drawn on it. */
		--input-height: 3.25rem;
		/* The time controls' row over the input on a phone (TimeRow.svelte, da_wf1dkjjt). */
		--time-room: 0px;
		/* The output section's column of Open CLI over Clear (PromptBar.svelte, da_1gl60w6z): on a
		   phone as wide as «hold to» on a line, so two commands stand whole beside it at 390px (vividn,
		   2026-12-16: «at least 2 commands in view is nice, the buttons don't have to be square»). */
		--ends-width: 3.2rem;
		/* The destination bar's height where it is under the page (a phone's), else none: RootBar.svelte. */
		--nav-room: 0px;
		/* The last command's strip, over it (LastStrip.svelte). */
		--last-room: 0px;
		/* ONE ENTRY TALL (da-7xp82). vividn, 2026-10-28: «it is too tall right
		   now, it should be wide enough for a single entry to fit nicely (+
		   maybe space for one line for extra data) / let's make the font size
		   a bit smaller in the output bar». So it is a strip entry's lines
		   (below) at the strip's own type, with the strip's
		   padding and the rule under it, and one line more wherever the
		   share of the page it was (da-mwp4m: 15cqh, 121px on a 390×844
		   phone) has room for it. A short phone (412×563, 15cqh 77px) gets
		   the entry alone: the line more would take the sliver of yesterday
		   from the day strip above (da-frewq). */
		--output-font: 0.8rem;
		/* THE ENTRY'S OWN TYPE, a step under the strip's (da-f5vhr). vividn,
		   2026-12-02, on an iPhone SE: «font size in the output section should
		   probably be reduced to allow for sufficient lines within the output
		   boxes right now it can't even get the full three lines without
		   truncation». So the box's lines are smaller and the box is as tall
		   as it was: the heights below still count them in the strip's type,
		   and at 375×667 the line of data, cut 4px at its foot at 0.8rem,
		   clears it by 4px at this. The command and the time on the frame
		   keep the strip's type. */
		--output-doc-font: 0.7rem;
		--output-line: calc(var(--output-font) * 1.35);
		--output-pad: 0.25rem;
		/* Since da-hbpkw the entry is two lines — the time, the field and
		   state — in two frames: the command at 0.9em tall on the outer's top
		   border and the time and undo at 0.9em on its bottom one, the label
		   at 1.2em on the inner's top border (CliEntry.svelte, Doc.svelte),
		   and the frames' four borders. The 0.24em over is what taking the
		   command off its own line left; the entry's frame takes it. */
		--output-entry: calc(
			2 * var(--output-line) + 3.24 * var(--output-font) + 2 * var(--output-pad) + 4px + 1px
		);
		/* Of the page with the destination bar's room given back (`--nav-room`), so a phone gets the lines it
		   had before the bar moved to its foot (da_ny50xf4t). */
		--output-height: clamp(var(--output-entry), 15cqh + 0.15 * (var(--nav-room) + var(--last-room)), calc(var(--output-entry) + var(--output-line)));
		/* How far under the input's top the open output stands (#lib/log.ts's `foot`). */
		--output-reach: 0px;
		/* The hairline that separates the bar from the dashboard is part of
		   the bar's box, so it belongs in the sum: without it the sections
		   add up to a pixel more than the bar they are in, and the output's
		   foot hangs one pixel below the screen. */
		--bar-rule: 1px;
		/* The bar is the input row and the rule, and a phone's time controls. The output section and the log
		   open OVER the dashboard and never shrink it (da_u6ng35af), vividn,
		   2026-12-14: «when it opens it does not shrink the page … it just pops
		   over». */
		--bar-room: calc(var(--time-room) + var(--input-height) + var(--bar-rule));
		--bar-height: var(--bar-room);
		position: fixed;
		top: var(--viewport-top, 0px);
		left: 0;
		right: 0;
		/* The top bar over the rail and the page on a wide screen; on a phone the destinations under the
		   page (RootBar.svelte places itself by `grid-area`). */
		display: grid;
		grid-template: 'top top' auto 'rail pages' minmax(0, 1fr) / auto minmax(0, 1fr);
		height: min(100%, var(--viewport-height, 100%));
		padding: env(safe-area-inset-top, 0px) env(safe-area-inset-right, 0px)
			max(0px, env(safe-area-inset-bottom, 0px) - var(--below-page, 0px)) env(safe-area-inset-left, 0px);
		container-type: size;
	}

	/* PHONE_WIDTH (defaults.ts), which RootBar reads to draw the rail: change the two together. */
	@media (min-width: 480px) {
		.shell {
			--ends-width: 4.5rem;
		}
	}

	@media (max-width: 720px) {
		.shell {
			--time-room: 2.25rem;
			--last-room: 1.3rem;
			--nav-room: 5.4rem;
			/* The open output covers the time controls, the input and the strip under it, exactly (da_dkv7xpp7), vividn,
			   2026-12-24: «Let's have the ouput section cover the same area as the time controls/input bar/output preview
			   sections. I think combined that is about the same height anyway». */
			--output-reach: calc(var(--input-height) + var(--last-room));
			--output-height: calc(var(--time-room) + var(--output-reach));
			grid-template: 'top' auto 'pages' minmax(0, 1fr) 'last' auto 'rail' auto / minmax(0, 1fr);
		}
	}

	/* The tabs without their words (`narrow`, RootBar.svelte) want less, and the panes have it (da_wf1dkjjt). */
	@media (max-width: 367px) {
		.shell {
			--time-room: 2.125rem;
			--nav-room: 4.6rem;
		}
	}

	/* The keyboard covers the home indicator, and the destinations go (RootBar.svelte). */
	.shell.keyboard {
		padding-block-end: 0;
	}

	@media (max-width: 720px) {
		.shell.keyboard {
			--nav-room: 0px;
		}
	}

	/* No control panel (`inputless`): the dashboard is the whole page. */
	.shell.inputless {
		--bar-height: 0px;
	}

	/* The page: the dashboard, the log, the bar. `overflow: hidden` and a
	   size container — hidden because the browser must never move this box
	   (a rubber-band, a flick, a focus), and a container because the three
	   heights inside are shares of it and `cqh` is the one unit that says
	   so without a percentage chain. The bar's own code moves it
	   (#lib/log.ts).

	   TWO SIZE CONTAINERS, NESTED, ON PURPOSE (a canary on PR #46 asked why).
	   `cqh` resolves against the NEAREST one, so `100cqh` in `main` and in
	   `.log` is this box — the page under the root tab bar — and never the
	   shell, which is that bar plus this box. That is exactly what the
	   arithmetic wants: the travel is the dashboard's height, and the
	   dashboard is the page less the bar. The shell keeps its own container
	   because it is what a box measured against the WHOLE window wants. */
	.pages {
		/* What the log stands in, over the dashboard (BarLog.svelte, da_u6ng35af). */
		position: relative;
		grid-area: pages;
		min-height: 0;
		display: flex;
		flex-direction: column;
		overflow: hidden;
		/* `auto` while pinch-zoomed (`followViewport`): `none` keeps a drag from panning the zoomed view (da_b90rexya). */
		overscroll-behavior: var(--page-overscroll, none);
		container-type: size;
	}

	/* A phone's page runs on under the last command's strip, as padding, so the open output can cover it. */
	@media (max-width: 720px) {
		.pages {
			grid-area: pages / pages / last / pages;
			padding-block-end: var(--last-room);
		}

		/* No strip there either. */
		.shell.inputless .pages {
			padding-block-end: 0;
		}
	}

	/* A box of no box of its own, there only to carry `inert`. */
	.veiled {
		display: contents;
	}

	.veiled.gone {
		display: none;
	}

	/* Sliding away over a page that hides it: from where it stood, over the strip's room, at its own height. */
	.veiled.leaving > :global(.prompt-bar) {
		--bar-height: var(--bar-room);
		position: absolute;
		inset: auto 0 var(--last-room);
	}

	.notice {
		margin: 1rem 0.75rem;
		color: var(--quiet);
		font-style: italic;
	}

	.notice a {
		color: var(--accent);
	}

	/* The dashboard: the page less the bar. That number is also the whole of
	   the travel into the log, which is what puts the bar's top on the top
	   of the screen exactly when the scroll runs out (#lib/log.ts). */
	main {
		flex: none;
		height: calc(100cqh - var(--bar-height));
		/* A flex item will not shrink under its content unless told, and this
		   one has to reach ZERO: at the log's tallest the dashboard is gone
		   and the bar's top is the top of the page. Without this it stopped
		   24px short and the three boxes overflowed the one they are in. */
		min-height: 0;
		/* The frame fills this box exactly and scrolls its own panes. */
		overflow: auto;
		/* NO PADDING HERE. A box-sized element cannot be shorter than its own
		   padding, so 0.75rem all round was a 24px floor — and this box has to
		   reach ZERO when the log is at its tallest. The air moved inside, to
		   the frame and the notice, which collapse with it. */
	}
</style>
