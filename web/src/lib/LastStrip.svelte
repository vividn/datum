<!--
	THE STRIP UNDER THE INPUT, a phone's, a row of the shell's between the input bar and the tabs (da_wf1dkjjt, vividn's
	design session of 2026-12-23): what the last command said (OutputTab.svelte) with its undo right after it, both fading:
	«The last output should still appear there though before fading. It's just when it fades no tab is left», and «show the undo right to the right of
	that little render line, keep it close for smaller commands. It might be too far away on wider screens». A wide screen has neither here.
	It is plain, in the output section's shade, empty too (da_su5inevc), vividn, 2026-12-24: «the just entered data still
	appears below the input bar. Let's turn that bar the slightly lighter shade like we use for the output bar». The rough
	patch it was is over the time controls (PaneFrame.svelte), and no swipe here changes the page.
	Both stand at its right end, and a new one sweeps in from there as the line that ran sweeps out over it (da_s9g93cv5).
	A flick up anywhere on it opens the output, which covers it (da_dkv7xpp7, PromptBar.svelte).

	At its left, THE FIELD AS A FILTER (da_ljl0j4av) while an entry is selected and the field is context (`roleOf`,
	#lib/commands.ts), vividn, 2026-12-24: «when an entry pill is selected the field becomes a "filter pill" right? I think
	it should go down to the output line beneath it in this case». The strip holds that chip alone then.
-->
<script lang="ts">
	import { prefersReducedMotion } from 'svelte/motion';
	import { fly } from 'svelte/transition';
	import { act } from '#lib/act.ts';
	import { ACTION_MS, ERROR_MS, marks, pills, SWEEP_MS } from '#lib/bar.ts';
	import { roleOf } from '#lib/commands.ts';
	import { REFUSED_UNDO, undoable, undoNewest, undoRefused } from '#lib/layout/engine.ts';
	import { grip } from '#lib/grip.ts';
	import { editing } from '#lib/layout/current.ts';
	import { foot, inLog, output, outputless, shown } from '#lib/log.ts';
	import OutputTab from '#lib/OutputTab.svelte';
	import Pill from '#lib/Pill.svelte';
	import UndoIcon from '#lib/UndoIcon.svelte';

	let { inert = false }: { inert?: boolean } = $props();

	const context = $derived($pills.filter((p) => roleOf(p, $pills) === 'context'));
	/** The last answer the strip has had, drawn or under the open output, which closing does not sweep in again. */
	let had = $marks;
	$effect(() => void (had = $marks));
	const arrive = (node: HTMLElement) =>
		fly(node, { x: '100%', opacity: 1, duration: had === $marks || prefersReducedMotion.current ? 0 : SWEEP_MS });
	/** Down from the bar, and back up to it. */
	const drop = () => ({ y: '-100%', duration: prefersReducedMotion.current ? 0 : 200 });
</script>

<div class="last-strip" class:under={$shown > 0 || ($inLog && $foot > 0)} {inert} data-own-gestures={$editing ? '' : undefined} use:grip>
	{#each context as pill (pill.id)}
		<span class="filter" in:fly={drop()} out:fly={drop()}><Pill {pill} context /></span>
	{/each}
	{#if $marks && !context.length && !$output && !$inLog && !$outputless}
		<!-- Keyed on the object, so a second command restarts the fade; `global`, as the first makes the `if` too. -->
		{#key $marks}
			<div class="last" in:arrive|global style="--fade: {$marks.failed ? ERROR_MS : ACTION_MS}ms">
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
			display: flex;
			position: relative;
			/* Its undo is touched a little past the row, over the input and the tabs. */
			z-index: 1;
			block-size: var(--last-room);
			--ground: var(--output-ground);
			background: var(--ground);
			touch-action: none;
			overflow-x: clip;
		}

		/* Under the open output, which covers it. */
		.under {
			z-index: -1;
		}
	}

	.filter {
		flex: none;
		display: flex;
		align-items: center;
		padding-inline: 0.25rem;
	}

	.last {
		position: relative;
		flex: 1;
		min-width: 0;
		z-index: 5;
		display: flex;
		justify-content: flex-end;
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
		border-width: 0 0 0 1px;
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
