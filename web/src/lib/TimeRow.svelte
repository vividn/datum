<!--
	THE TIME CONTROLS, a phone's: the ISO date (da_k6s1nekc), the clock, which is the time pill (da_utq2we9i), and the
	dur bubble (da_soo21fn6), evenly spaced in a small section of their own over the input bar (da_wf1dkjjt, vividn's
	design session of 2026-12-23). The rough patch is over it. They straddled the tab bar's top
	line from da_3ly03xq7 until then. A wide screen has them before the input's box (PromptBar.svelte).
-->
<script lang="ts">
	import { dateLabel, localTime, now } from '#lib/clock.ts';
	import { dayOf, jog, showDate } from '#lib/when.js';
	import { chooseDay, dragDay, pickTime, pointed, wholeDay } from '#lib/cursor.ts';
	import DurBubble from '#lib/DurBubble.svelte';
	import FlipButton from '#lib/FlipButton.svelte';
	import NowButton from '#lib/NowButton.svelte';
	import TimeBubble from '#lib/TimeBubble.svelte';
	import TimePicker from '#lib/TimePicker.svelte';

	/** The day of a time chosen, which the clock says without it; a tap is that whole day (da_5ysq837x), and a second the browser's date picker (da_zkz52765). */
	const at = $derived($wholeDay ?? $pointed?.at ?? $now);
	const day = $derived(dateLabel(localTime(at)));
	let picker = $state<HTMLInputElement>();
	/** The press was a drag, whose click, a mouse's, is no tap. */
	let dragged = false;
	function press(e: PointerEvent) {
		dragged = false;
		const drag = dragDay();
		if (e.button === 0) jog(e, { drag: (dx) => ((dragged = true), drag(dx)) });
	}
	function tap(e: MouseEvent) {
		if (dragged && e.detail) return;
		if ($wholeDay) picker && showDate(picker, at);
		else chooseDay(at);
	}
	function pick() {
		const to = picker && dayOf(picker, at);
		if (to) chooseDay(to);
	}

	let { inert = false }: { inert?: boolean } = $props();
</script>

<section class="time-row" aria-label="time" {inert}>
	<span class="date"
		><button
			type="button"
			class:set={$wholeDay || day !== dateLabel(localTime($now))}
			data-date-bubble
			data-help="The day a command is logged on. A tap chooses the whole of it, with no clock time; another picks a date. Drag it left for the days before, right to come forward again."
			aria-label={$wholeDay ? `date ${day}: change` : `full day ${day}`}
			aria-pressed={!!$wholeDay}
			onmousedown={(e) => e.preventDefault()}
			data-pans="x"
			data-own-gestures
			onpointerdown={press}
			onclick={tap}>{day}</button
		>{#if $wholeDay}<input type="date" tabindex="-1" aria-label="date" bind:this={picker} onchange={pick} />{/if}</span
	>
	<span class="stamp"><TimeBubble /></span>
	<span class="end"><NowButton /><FlipButton /><span class="dur"><DurBubble /></span></span>
	{#if $pickTime}<TimePicker />{/if}
</section>

<style>
	.time-row {
		--clock-side: 20px;
		/* Its bubbles are touched a little past it, over the input's edge and the rough patch's foot (`.swipe-strip`, 4). */
		position: relative;
		z-index: 5;
		flex: none;
		display: grid;
		/* The clock in the middle, the other two in the middle of what it leaves on their side. */
		grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
		place-items: center;
		box-sizing: border-box;
		block-size: var(--time-room);
		border-block-end: 1px solid var(--rule);
		font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
		font-size: 1.25rem;
		line-height: 1.2;
		font-variant-numeric: tabular-nums;
		white-space: nowrap;
	}

	/* The time menu's backdrop is in it: over the page, under these controls. */
	.time-row:has(> :global(dialog)) {
		z-index: 30;
	}

	.end {
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 4px;
		inline-size: 100%;
	}

	/* The now button against the clock, and the dur in the middle of what is left, or with flip beside it at the end. */
	.end:has(> :global([data-now-button])) {
		box-sizing: border-box;
		gap: 2px;
		padding-inline: 2px 4px;
	}

	.end > :global([data-now-button]),
	.end > :global([data-now-button] + .dur) {
		margin-inline-end: auto;
	}

	.end > :global([data-flip-button] + .dur) {
		--bubble-pad: 4px 0.2em;
		font-size: 0.65em;
	}

	/* Beside the now button the dur bubble gives up its two drag marks for room. */
	.end:has(> :global([data-now-button])) .dur {
		--bubble-pad: 4px 0.45em;
	}

	.end:has(> :global([data-now-button])) .dur :global(.set::after),
	.end:has(> :global([data-now-button])) .dur :global(.set > .said::before) {
		content: none;
	}

	.stamp {
		--bubble-pad: 4px var(--clock-side);
	}

	.dur {
		--bubble-pad: 4px 0.9em;
	}

	/* The bar's own line round each (da_n54hthlx): an inset outline, so it takes no room. */
	.stamp,
	.dur,
	.date > button {
		background: var(--ground);
		border-radius: 10px;
		outline: 1px solid var(--rule);
		outline-offset: -1px;
		color: var(--ink-bright);
	}

	.date {
		position: relative;
	}

	/* Not seen: the browser's picker stands by it. */
	.date > input {
		position: absolute;
		inset: auto auto 0 0;
		inline-size: 1px;
		block-size: 1px;
		padding: 0;
		border: none;
		opacity: 0;
		pointer-events: none;
	}

	.date,
	.dur {
		font-size: 0.75em;
	}

	.date > button {
		position: relative;
		padding: 5px 0.4em;
		border: 0;
		font: inherit;
		cursor: ew-resize;
		/* The drag is its own, as the clock's (Bubble.svelte). */
		touch-action: none;
		user-select: none;
		-webkit-user-select: none;
		-webkit-tap-highlight-color: transparent;
	}

	/* Touched 44px tall and a little wider than drawn, as the clock is (Bubble.svelte). */
	.date > button::before {
		content: '';
		position: absolute;
		inset: calc(50% - 22px) -4px;
	}

	/* As a bubble that is a pill is ringed (Bubble.svelte). */
	.date > .set {
		outline: 1.5px solid var(--accent);
		background: color-mix(in srgb, var(--accent) 16%, var(--ground));
		color: var(--accent-bright);
	}

	/* The narrowest phones, where the tabs drop their words too (`narrow`, RootBar.svelte). */
	@media (max-width: 367px) {
		.time-row {
			--clock-side: 16px;
		}

		.end {
			gap: 2px;
		}

		.end:has(> :global([data-now-button])) .dur {
			--bubble-pad: 4px 0.2em;
		}

		.date,
		.dur {
			font-size: 0.65em;
		}

		.end > :global([data-flip-button] + .dur) {
			font-size: 0.55em;
		}

		.end > :global([data-now-button]) {
			font-size: 0.6rem;
		}
	}
</style>
