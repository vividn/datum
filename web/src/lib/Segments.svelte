<!--
	THE BAR'S FIRST SECTIONS (da_ljl0j4av): the chosen field, flush at the left edge and the bar's full height, and its
	state after it at 90%, starting under the field's point. They slide in from the left and back out; the look and
	vividn's words are Pill.svelte's. Which pills these are is the line's to say (`head`, Prompt.svelte).

	Collect heads an open field's rows with them too, smaller (da_37iind1m): with `closes` a press on the field is that,
	the state is the one it is in, shown and not pressed, and neither slides.
-->
<script lang="ts">
	import { quartOut } from 'svelte/easing';
	import { prefersReducedMotion } from 'svelte/motion';
	import { get } from 'svelte/store';
	import { sweeping, type Pill as Chosen } from '#lib/bar.ts';
	import Pill from '#lib/Pill.svelte';

	let { pills, closes, disabled }: { pills: Chosen[]; closes?: () => void; disabled?: boolean } = $props();

	/** As long as the bar's own slide (`SLIDE_MS`, routes/+layout.svelte), and eased about as it is. */
	const SLIDE_MS = 200;
	function slide(node: HTMLElement, _: undefined, { direction }: { direction: string }) {
		// Run, it goes with the line it headed (`sweep`).
		if (closes || prefersReducedMotion.current || (direction === 'out' && get(sweeping))) return { duration: 0 };
		const rest = parseFloat(getComputedStyle(node).marginLeft);
		const width = node.offsetWidth;
		// A state chosen with its field comes in after it.
		const delay = direction === 'in' && node.previousElementSibling?.getAnimations().length ? SLIDE_MS : 0;
		return { delay, duration: SLIDE_MS, easing: quartOut, css: (t: number) => `margin-left: ${rest - (1 - t) * width}px` };
	}
</script>

<span class="segments"
	>{#each pills as pill (pill.id)}{@const field = !!closes && pill.kind === 'field'}{@const still = !!closes && !field}<span
			class="link"
			data-back={field ? '' : undefined}
			data-open-field={field ? pill.text : undefined}
			data-current={still ? '' : undefined}
			in:slide
			out:slide><Pill {pill} pointed closes={field ? closes : undefined} {still} {disabled} /></span
		>{/each}</span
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
