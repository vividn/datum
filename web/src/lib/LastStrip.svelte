<!--
	THE STRIP UNDER THE INPUT, a phone's, a row of the shell's between the input bar and the tabs (da_wf1dkjjt, vividn's
	design session of 2026-12-23): what the last command said (OutputTab.svelte) with its undo right after it, both fading:
	«The last output should still appear there though before fading. It's just when it fades no tab is left», and «show the undo right to the right of
	that little render line, keep it close for smaller commands. It might be too far away on wider screens». A wide screen has neither here.
	It is plain, in the output section's shade, empty too (da_su5inevc), vividn, 2026-12-24: «the just entered data still
	appears below the input bar. Let's turn that bar the slightly lighter shade like we use for the output bar». The rough
	patch it was is over the time controls (PaneFrame.svelte), and no swipe here changes the page.
-->
<script lang="ts">
	import { act } from '#lib/act.ts';
	import { ACTION_MS, ERROR_MS, marks } from '#lib/bar.ts';
	import { REFUSED_UNDO, undoable, undoNewest, undoRefused } from '#lib/layout/engine.ts';
	import { grip } from '#lib/grip.ts';
	import { inLog, output, outputless } from '#lib/log.ts';
	import OutputTab from '#lib/OutputTab.svelte';
	import UndoIcon from '#lib/UndoIcon.svelte';

	/** The page in front has no input bar, so no output to open. */
	let { inputless = false, inert = false }: { inputless?: boolean; inert?: boolean } = $props();
</script>

<div class="last-strip" {inert}>
	{#if $marks && !inputless && !$output && !$inLog && !$outputless}
		<!-- Keyed on the object, so a second command restarts the fade. -->
		{#key $marks}
			<div class="last" style="--fade: {$marks.failed ? ERROR_MS : ACTION_MS}ms" use:grip>
				<OutputTab />
				{#if $undoable}
					<button
						type="button"
						class="bar-undo"
						use:act={'run'}
						title={$undoRefused ? REFUSED_UNDO : 'undo the last command'}
						aria-disabled={$undoRefused}
						onmousedown={(event) => event.preventDefault()}
						onclick={undoNewest}><UndoIcon /> undo</button
					>
				{/if}
			</div>
		{/key}
	{/if}
</div>

<style>
	.last-strip {
		display: none;
	}

	/* PHONE_WIDTH (defaults.ts). */
	@media (max-width: 720px) {
		.last-strip {
			grid-area: last;
			display: block;
			position: relative;
			/* Its undo is touched a little past the row, over the input and the tabs. */
			z-index: 1;
			block-size: var(--last-room);
			--ground: var(--output-ground);
			background: var(--ground);
			touch-action: none;
		}
	}

	.last {
		position: absolute;
		inset: 0;
		z-index: 5;
		display: flex;
		gap: 0.4rem;
		padding-inline-end: 0.4rem;
		animation: mark-fade var(--fade) ease-out forwards;
	}

	/* The tab, in the row rather than on the bar's edge, as wide as what it says. */
	.last > :global(.reopen) {
		position: relative;
		inset: auto;
		min-width: 0;
		max-width: none;
		height: 100%;
		border-width: 0 1px 0 0;
		border-radius: 0;
	}

	.last :global(.said) {
		animation: none;
	}

	.bar-undo {
		position: relative;
		flex: none;
		display: flex;
		align-items: center;
		gap: 0.3rem;
		padding: 0 0.4rem;
		border-radius: 3px;
		background: var(--ground);
		color: var(--ink-bright);
		font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
		font-size: 0.75rem;
		line-height: 1;
		white-space: nowrap;
		cursor: pointer;
	}

	/* Runs at once, so the double outline (#lib/act.ts). */
	.bar-undo:global([data-act='run']) {
		border: 3px double var(--accent);
	}

	.bar-undo::after {
		content: '';
		position: absolute;
		inset: -6px -3px;
	}

	@keyframes mark-fade {
		0%,
		80% {
			opacity: 1;
		}
		100% {
			opacity: 0;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.last {
			animation: none;
		}
	}
</style>
