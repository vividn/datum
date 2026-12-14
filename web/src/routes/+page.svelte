<!--
	The frame — the shell's single screen (`/`).

	It used to be a CSS grid with four fixed areas, laid out as the
	wireframe (da-hrz0) drew it. It is a layout tree now (da-jdop): panes
	holding widgets, split and tabbed and resized from each pane's `…`
	menu, with today's arrangement as the default (`#lib/layout/defaults`)
	and the reader's own kept as a draft (`#lib/layout/current`). Its root
	pane's tabs are the page's tab bar (da-0a5o, `#lib/layout/RootBar`),
	each one a layout, and the shell (`#lib/layout/shell`) fills the tree
	on boot — from `+layout.svelte`, so `loaded` is already on its way by
	the time this mounts.

	Every widget still talks to datum through `run(argv)` in #lib/run.ts
	and nothing else. What this page owns is the one refresh beat: the
	engine's epoch, bumped after every command here that wrote and every write
	another tab makes, flows down the tree as a prop to every pane.
-->
<script lang="ts">
	import { onDestroy } from 'svelte';
	import Layout from '#lib/layout/Layout.svelte';
	import { SLIDE_MS, rough } from '#lib/layout/PaneFrame.svelte';
	import { editing, layout, loaded } from '#lib/layout/current.ts';
	import { epoch, ran } from '#lib/layout/engine.ts';
	import { onExternalChange } from '#lib/changes.ts';
	import { currentDb } from '#lib/database.ts';
	import { forget, settled } from '#lib/run.ts';

	// Another tab wrote. Same treatment as a local command finishing — bump
	// the epoch the panes hang off and rebuild the widget bar — so there is
	// one refresh path rather than two that can disagree.
	//
	// `ran`'s own promise, not a call wrapped in `void`: it is how the
	// channel knows this refresh is still out, and a burst next door is
	// coalesced behind it (da-s3pt, #lib/changes.ts). Out until the panes it
	// set off have answered too (`settled`): the bar's reads go ahead of
	// them (da-icmo1), so `ran` alone ends before the refresh does.
	//
	// Subscribed here rather than from `onMount`: Svelte takes a teardown from
	// a SYNCHRONOUS onMount only, and an async one returns a promise it cannot
	// call. Safe during init because `onExternalChange` opens nothing outside
	// a browser (see #lib/changes.ts) and returns an empty teardown there.
	// Keyed by THIS page's database (da-vk1x): a write in a `?db=other` tab
	// is no reason for a `datum` tab to re-run its panes, and the other way
	// about. `announceChange` already carries which databases a process
	// wrote to, measured off their change counters (#lib/cli.ts).
	onDestroy(onExternalChange(() => ran().then(settled), currentDb()));
	// At once, not coalesced behind a refresh: an undo pressed meanwhile must not swap to a state from before it (da-gou47).
	onDestroy(onExternalChange(forget, currentDb()));
</script>

<!-- Layout mode (da-vvcxc, `mode.ts`) is the one state in which the tree
     moves; outside it every pane is `locked`, and at a widget's scope every
     pane but that one (da-k5hu5, Layout.svelte). -->
<!-- The rough texture moves with the root tab, as the swipe strip's does (da_hq80exnz). -->
<div
	class="frame"
	class:gliding={$rough.gliding}
	data-layout-mode={$editing ? '' : undefined}
	style:--slide="{SLIDE_MS}ms"
	style:background-position={$rough.at}
>
	{#if $loaded}
		<Layout pane={$layout.root} epoch={$epoch} rootId={$layout.root.id} locked={!$editing || !!$editing.pane} />
	{/if}
</div>

<style>
	/* The page's air lives here rather than on `main` (routes/+layout.svelte):
	   a padded box cannot be shorter than its padding, and `main` has to be
	   able to reach zero when the bar's log is pulled to its tallest. */
	.frame {
		position: relative;
		display: flex;
		flex-direction: column;
		height: 100%;
		padding: 0.75rem;
		/* The swipe strip's rough patch behind every pane, so they stand out
		   in the gaps (da_yppurfd8). vividn, 2026-12-14: «let's see what that
		   looks like, I might change my mind later»: this line alone undoes it. */
		background: var(--rough), var(--strip-ground);
	}
	.frame.gliding {
		transition: background-position var(--slide) ease-out;
	}

	/* Layout mode is VERY visibly a mode (vividn, da-vvcxc): the page behind
	   the panes is hatched in the accent, so no glance mistakes it for the
	   page a reader logs on. The panes' own outlines are PaneFrame's. */
	.frame[data-layout-mode] {
		background: repeating-linear-gradient(
			-45deg,
			color-mix(in srgb, var(--accent) 12%, transparent) 0 6px,
			transparent 6px 14px
		);
		outline: 2px solid var(--accent);
		outline-offset: -2px;
	}

</style>
