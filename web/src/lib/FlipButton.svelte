<!--
	FLIP, beside the dur control while a time and a duration are both set (da_mh7ogh2h): the same span from its other end.
	vividn, 2026-12-29: «It can just have two back-and-forth arrows rather than saying "flip"».
-->
<script lang="ts">
	import { onClock, pills } from './bar.js';
	import { cursor, wholeDay } from './cursor.js';
	import { flip } from './when.js';
</script>

{#if $cursor?.span && !$wholeDay && $pills.some(onClock)}
	<button type="button" data-flip-button title="the same span from its other end" aria-label="flip: the same span from its other end" onmousedown={(e) => e.preventDefault()} onclick={flip}>⇄</button>
{/if}

<style>
	button {
		position: relative;
		padding: 3px 5px;
		border: 1px solid var(--rule);
		border-radius: 4px;
		background: var(--raised);
		color: var(--ink-bright);
		font: inherit;
		font-size: 0.8rem;
		line-height: 1.2;
		cursor: pointer;
		touch-action: manipulation;
	}

	/* Narrow between a phone's controls, as the now button is. */
	@media (max-width: 720px) {
		button {
			padding: 3px 1px;
		}
	}

	/* Touched 44px tall, as the controls beside it are (Bubble.svelte). */
	button::before {
		content: '';
		position: absolute;
		inset: calc(50% - 22px) -2px;
	}
</style>
