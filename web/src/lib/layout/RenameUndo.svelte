<!--
	The way back from a rename, where it was made (da_oygk2b8e): what was renamed, and the CLI's `undo` in one tap,
	until something else changes (`renamed`, engine.ts). vividn, 2026-12-22: «after renaming a field in the app, it
	doesn't seem to be possible to undo that action? I would hope that that would be undoable (even with a merge)».
	Atop the fields widget, whichever of its views the rename was made in, and atop a change's list of states, whose
	sheet covers it. It stays at the top as they scroll.
-->
<script lang="ts">
	import { act } from '#lib/act.ts';
	import UndoIcon from '#lib/UndoIcon.svelte';
	import { renamed, undoRename } from './engine.js';

	let busy = $state(false);
	async function undo(): Promise<void> {
		busy = true;
		try {
			await undoRename();
		} finally {
			busy = false;
		}
	}
</script>

{#if $renamed}
	{@const { old, to, field, merge } = $renamed}
	<div class="renamed" role="status" data-rename-undo>
		<span>{merge ? 'merged' : 'renamed'} {field ? `${field}: ` : ''}<b>{old}</b> {merge ? 'into' : '→'} <b>{to}</b></span>
		<button type="button" use:act={'run'} disabled={busy} onclick={undo}><UndoIcon /> undo</button>
	</div>
{/if}

<style>
	.renamed {
		position: sticky;
		inset-block-start: 0;
		z-index: 2;
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 0.75rem;
		margin-block-end: 0.5rem;
		/* The button clear of the pane's maximize, which hangs over this corner (PaneFrame.svelte). */
		padding: 0.25rem calc(0.25rem + var(--under-top, 0px)) 0.25rem 0.75rem;
		background: var(--raised);
		border: 1px solid var(--accent);
		border-radius: 8px;
		color: var(--ink);
		font-size: 0.85rem;
	}

	span {
		min-inline-size: 0;
		overflow-wrap: anywhere;
	}

	b {
		color: var(--ink-bright);
	}

	button {
		flex: none;
		min-block-size: 44px;
		padding-inline: 0.9rem;
		background: none;
		border: 1px solid var(--rule);
		border-radius: 6px;
		color: var(--accent);
		font: inherit;
		cursor: pointer;
	}
</style>
