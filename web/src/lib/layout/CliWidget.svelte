<!--
	The CLI as a widget kind: its scrollback, wired to the engine.

	Whichever pane it sits in, it announces itself to `engine.ts` so a
	widget-bar press finds it (`press`), and its `ran` is the engine's
	`ran` — the one beat every pane refreshes on. `reversed` is its option
	(registry.ts, da-gvdc).

	Alone in its root tab it has a ‹ Back over it, to the tab it was opened
	from (vividn, 2026-12-30: «let's add a nice chevron back», da_l58dtmsw).
-->
<script lang="ts">
	import CliScrollback from '#lib/CliScrollback.svelte';
	import { act } from '#lib/act.ts';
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

	$effect(() => {
		if (scrollback) return registerCli(scrollback);
	});
</script>

{#if leaves}
	<button type="button" class="back" use:act={'show'} onclick={() => void goBack()}><span aria-hidden="true">‹</span> Back</button>
{/if}
<CliScrollback bind:this={scrollback} {reversed} onran={(result) => void ran(result)} />

<style>
	/* The fields' ‹ (FieldPage.svelte), a thumb's size. */
	.back {
		display: flex;
		align-items: center;
		gap: 0.4rem;
		align-self: start;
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
