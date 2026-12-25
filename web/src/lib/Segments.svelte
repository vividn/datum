<!--
	THE BAR'S FIRST SECTIONS (da_ljl0j4av): the chosen field, flush at the left edge and the bar's full height, and its
	state after it at 90%, starting under the field's point. They slide in from the left and back out; the look and
	vividn's words are Pill.svelte's. Which pills these are is the line's to say (`head`, Prompt.svelte).
-->
<script lang="ts">
	import { quartOut } from 'svelte/easing';
	import { prefersReducedMotion } from 'svelte/motion';
	import type { Pill as Chosen } from '#lib/bar.ts';
	import Pill from '#lib/Pill.svelte';

	let { pills }: { pills: Chosen[] } = $props();

	/** As long as the bar's own slide (`SLIDE_MS`, routes/+layout.svelte), and eased about as it is. */
	const SLIDE_MS = 200;
	function slide(node: HTMLElement, _: undefined, { direction }: { direction: string }) {
		if (prefersReducedMotion.current) return { duration: 0 };
		const rest = parseFloat(getComputedStyle(node).marginLeft);
		const width = node.offsetWidth;
		// A state chosen with its field comes in after it.
		const delay = direction === 'in' && node.previousElementSibling?.getAnimations().length ? SLIDE_MS : 0;
		return { delay, duration: SLIDE_MS, easing: quartOut, css: (t: number) => `margin-left: ${rest - (1 - t) * width}px` };
	}
</script>

<span class="segments"
	>{#each pills as pill (pill.id)}<span class="link" in:slide out:slide><Pill {pill} pointed /></span>{/each}</span
>

<style>
	/* Clips what slides past the bar's edge. `--edge` and `--edge-block` are the padding of what holds it. */
	.segments {
		--point: 1.25rem;
		--input-font: 1.25rem;
		display: flex;
		align-self: stretch;
		min-width: 0;
		margin: calc(-1 * var(--edge-block, 0px)) 0 calc(-1 * var(--edge-block, 0px)) calc(-1 * var(--edge, 0px));
		overflow: clip;
	}

	.segments:empty {
		display: none;
	}

	.link {
		display: flex;
		align-items: center;
		min-width: 0;
	}

	/* The field's point is drawn over the state's color, and where the row is short the state gives way first. */
	.link:first-child {
		flex-shrink: 0;
		position: relative;
		z-index: 1;
	}

	.link + .link {
		--under: var(--point);
		margin-left: calc(-1 * var(--point));
	}

	/* Over the foot of the closed output's tab, a wide screen's (PromptBar.svelte). */
	@media (min-width: 721px) {
		.segments {
			position: relative;
			z-index: 22;
		}
	}
</style>
