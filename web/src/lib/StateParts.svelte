<!--
	A MULTI-STATE's words (da-a2cxa): each state's color behind its own words, the boundary through the middle of each comma,
	slanted right at the 45° of the stripes dayview draws a multi-state with. What holds it paints the first state's color,
	and is `position: relative; isolation: isolate`, clipping what runs past it. The collect widget's states and the bar's
	state segment (Pill.svelte) are both drawn by it.
-->
<script lang="ts">
	import { inkOver } from '#lib/fields.ts';

	let { parts }: { parts: { state: string; label?: string; color: string }[] } = $props();
</script>

{#each parts as { state, label = state, color }, j}{#if j}<span class="comma" style:--next={color}>,</span>{/if}<span
		data-part={state}
		style:color={inkOver(color)}>{label}</span
	>{/each}

<style>
	.comma {
		position: relative;
	}

	/* The next state's color from the comma's middle on, under the words. */
	.comma::before {
		content: '';
		position: absolute;
		z-index: -1;
		left: 50%;
		right: -100vw;
		top: -2em;
		bottom: -2em;
		background: var(--next);
		transform: skewX(-45deg);
	}
</style>
