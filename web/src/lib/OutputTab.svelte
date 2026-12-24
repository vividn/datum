<!--
	THE OUTPUT'S TAB: what the last command said (`tabWord`), fading, and a press that opens the output or closes it.
	On a wide screen it stands on the bar's top edge, «recent» once the word has gone (PromptBar.svelte); on a phone in
	the strip under the input, only while there is a word (LastStrip.svelte, da_wf1dkjjt).
-->
<script lang="ts">
	import { ACTION_MS, ERROR_MS, marks } from '#lib/bar.ts';
	import { picked, swipeAxis } from '#lib/grip.ts';
	import { closeLog, openOutput, output, raise } from '#lib/log.ts';
	import Runs from '#lib/Runs.svelte';
	import { tabWord } from '#lib/tabWord.ts';

	/** How far a finger goes before its axis is known: the bar's own `DRAG_START` (#lib/grip.ts). */
	const SLOP = 8;

	/**
	 * THE TAB'S SWIPE BY AXIS (da_u6ng35af). vividn, 2026-12-15: «yes by axis
	 * sounds right». Across is, on a wide screen, the swipe strip's, which hears it as its reach
	 * (`data-strip-reach`, PaneFrame.svelte); up or down is the grip's, told
	 * as the output strip tells it.
	 */
	let tabFrom: { x: number; y: number } | null = null;
	function tabAxis(event: TouchEvent): void {
		const t = event.touches[0];
		if (!tabFrom || !t || Math.hypot(t.clientX - tabFrom.x, t.clientY - tabFrom.y) < SLOP) return;
		const axis = swipeAxis(t.clientX - tabFrom.x, t.clientY - tabFrom.y);
		if (!axis) return;
		picked(axis === 'bar');
		tabFrom = null;
	}

	/** What it says. */
	const said = $derived($marks && tabWord($marks.words, $marks.failed));
</script>

<button
	type="button"
	class="reopen"
	class:open={$output}
	class:failed={!$output && $marks?.failed}
	aria-label={$output ? 'hide the output' : 'show the output'}
	title={$output ? 'hide the output' : 'show the output'}
	onclick={$output ? closeLog : $marks?.failed ? openOutput : raise}
	data-strip-reach
	data-picks-axis
	ontouchstart={(e) => (tabFrom = { x: e.touches[0].clientX, y: e.touches[0].clientY })}
	ontouchmove={tabAxis}
>
	<!-- Keyed on the object, so a second command restarts the fade. -->
	{#key $marks}
		{#if $output || !said}
			<span class="recent">recent</span>
		{:else}
			<span class="said" style="--fade: {$marks?.failed ? ERROR_MS : ACTION_MS}ms">
				{#if said.failed}<span class="chip">ERROR!</span>{:else}{#if said.action}<span
							class="action"
							style:color={said.action.color}>{said.action.text}</span
						>{/if}{#if said.time}<span class="time">{said.time}</span>{/if}<span class="rest"
						>{#each said.parts as part, i (i)}{#if i},{' '}{/if}{#if part.action}<span
									class="action"
									style:color={part.action.color}>{part.action.text}</span
								>{' '}{/if}{#if part.time}{part.time}{' '}{/if}<Runs runs={part.what} />{/each}</span
					>{/if}
			</span>
		{/if}
	{/key}
</button>

<style>
	/* A wide screen's place; a phone's strip lays it in its row instead (LastStrip.svelte).
	   The tab: it comes out of the bar's top edge at the far left, its
	   own ground covering the rule under it, and fits its six characters.
	   vividn, 2026-10-30: «It should just come right out of the border of the
	   input widget. The text on it will always have exactly 6 characters so it
	   can be made to fit the text exactly and needs very small margins». No
	   higher than the nowview's handles leave (reachable.test). A finger's
	   24px goes on down into the row unseen, under the box's own controls
	   (Prompt.svelte). */
	.reopen {
		--tab-reach: 10px;
		position: absolute;
		left: 0;
		bottom: calc(var(--input-height) + var(--shown, 0px));
		z-index: 21;
		display: flex;
		align-items: center;
		justify-content: center;
		/* Much wider at rest, and as wide as the action asks up to 80% of the
		   bar (da_u6ng35af). */
		min-width: 9rem;
		max-width: 80%;
		box-sizing: border-box;
		height: 14px;
		padding: 0 0.4rem;
		background: var(--ground);
		border: 1px solid var(--rule);
		border-width: 1px 1px 0 0;
		border-radius: 0 4px 0 0;
		color: var(--quiet);
		font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
		font-size: 0.7rem;
		line-height: 1;
		cursor: grab;
	}
	.reopen::after {
		content: '';
		position: absolute;
		inset: 0 0 calc(-1 * var(--tab-reach));
	}
	/* Open, what is under it is a command, its undo or its words: a finger's
	   reach goes up instead. */
	.reopen.open::after {
		inset: calc(-1 * var(--tab-reach)) 0 0;
	}
	/* vividn, 2026-10-31: «increase the size of the output section tab as well
	   so that the text can be bigger and more readable»: 1.3×, with the swipe
	   strip it stands in, and still a finger's 24px where it is pressed. */
	@media (pointer: coarse) {
		.reopen {
			--tab-reach: 6px;
			height: 18px;
			font-size: 0.91rem;
		}
	}
	/* Held bright for most of its life and then gone: a word that fades
	   evenly from the first second reads as unimportant for fourteen of
	   them. */
	.said {
		display: flex;
		gap: 1ch;
		min-width: 0;
		white-space: nowrap;
		animation: mark-fade var(--fade) ease-out forwards;
	}
	/* The action and the time are never cut; the field and the state are, from the end. */
	.said > :not(.rest) {
		flex: none;
	}
	/* `pre`: the runs are the CLI's, spaces and blank chips (a change's before) included. */
	.rest {
		min-width: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: pre;
		color: var(--ink);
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
	/* datum's own color for the tag, inline from `action_color` (da-ckw3);
	   this is the fallback for a module too old to publish one. */
	.action {
		color: var(--accent-bright);
		white-space: nowrap;
	}
	.chip {
		background: var(--error);
		border-radius: 2px;
		color: var(--page);
		font-weight: 700;
	}
	.reopen:hover,
	.reopen:focus-visible {
		color: var(--accent-bright);
	}

	/* Shown, then gone at the same moment, for a reader who asked for no
	   animation — the store's timer is what actually takes it away. */
	@media (prefers-reduced-motion: reduce) {
		.said {
			animation: none;
		}
	}
</style>
