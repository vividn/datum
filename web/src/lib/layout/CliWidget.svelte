<!--
	The CLI as a widget kind: its scrollback, wired to the engine.

	Whichever pane it sits in, it announces itself to `engine.ts` so a
	widget-bar press finds it (`press`), and its `ran` is the engine's
	`ran` — the one beat every pane refreshes on. `reversed` is its option
	(registry.ts, da-gvdc). Under it, the command palette, which a command
	that runs closes.

	Alone in its root tab it has a ‹ Back over it, to the tab it was opened
	from (vividn, 2026-12-30: «let's add a nice chevron back», da_l58dtmsw), and
	beside it the switch that draws the words typed on the bar as pills
	(da_3p53aqmd, #lib/wordPills.ts): at the top, so nothing is between the
	newest answer and the line. The ‹ Back gives way to the palette's own ‹
	while that is open.
-->
<script lang="ts">
	import CliScrollback from '#lib/CliScrollback.svelte';
	import CommandPalette from '#lib/CommandPalette.svelte';
	import { act } from '#lib/act.ts';
	import { outputless } from '#lib/log.ts';
	import { wordPills } from '#lib/wordPills.ts';
	import { layout } from './current.js';
	import { ran, registerCli } from './engine.js';
	import { keyOf } from './session.js';
	import { goBack } from './shell.js';
	import { soleWidgetOf } from './tree.js';

	let { reversed = false, key }: { reversed?: boolean; key?: string } = $props();

	/** Whether this is all its root tab holds, and there is another tab to go back to. */
	const leaves = $derived(
		$layout.root.tabs.length > 1 &&
			$layout.root.tabs.some((t) => {
				const sole = soleWidgetOf(t);
				return sole !== undefined && keyOf($layout, sole.tab.id) === key;
			})
	);

	let scrollback = $state<CliScrollback>();
	let open = $state(false);

	$effect(() => {
		if (scrollback) return registerCli(scrollback);
	});
</script>

<div class="top">
	{#if leaves && !open}
		<button type="button" class="back" use:act={'show'} onclick={() => void goBack()}><span aria-hidden="true">‹</span> Back</button>
	{/if}
	{#if $outputless}
		<label><input type="checkbox" data-word-pills bind:checked={$wordPills} /> words as pills</label>
	{/if}
</div>
<CliScrollback bind:this={scrollback} {reversed} onran={(result) => ((open = false), void ran(result))} />
<CommandPalette bind:open />

<style>
	.top {
		display: flex;
		align-items: center;
		flex: none;
	}

	label {
		display: flex;
		align-items: center;
		gap: 0.4rem;
		padding: 0.25rem 0.4rem;
		color: var(--quiet);
		font-size: 0.8rem;
	}

	/* The fields' ‹ (FieldPage.svelte), a thumb's size. */
	.back {
		display: flex;
		align-items: center;
		gap: 0.4rem;
		flex: none;
		min-block-size: 44px;
		min-inline-size: 44px;
		padding: 0 0.75rem;
		background: none;
		border: none;
		color: var(--accent);
		font: inherit;
		cursor: pointer;
	}

	.back span {
		font-size: 1.75rem;
		line-height: 1;
		translate: 0 -0.08em;
	}
</style>
