<!--
	A command's documents, side by side (da-xfa4).

	vividn: "if multiple docs are created, divide this upper [60]% into
	different sections to show all the different docs. If sufficiently many
	docs are created, maybe put a plus or ... or something on the end … that
	if clicked opens a modal". So: one section per document, divided, as
	many as the row's measured width holds at a legible section width — and
	a `+N` at the end when they do not all fit. The COUNT, not an `…`: how
	many more there are is the thing worth knowing, and it is the label of
	the button that opens the modal listing every one of them.

	What a section collapses to when only one fits (a 320px phone): a whole
	section, at the same size, with the `+N` beside it — never a half
	section. The minimum below is a width at which the info line still
	reads; the chip is narrow enough to leave that width at 320.

	`all` is the CLI widget's form: no band to fit, so every document is drawn and
	the row wraps, as many abreast as `columnsIn` says (#lib/scrollback.ts). The
	modal uses it too — one rendering, three places.

	Every section is its entry's frame (Doc.svelte, da-hxjrk), and what this
	file decides is how many the row's measured width holds.
-->
<script lang="ts">
	import { act } from '#lib/act.ts';
	import Doc from '#lib/Doc.svelte';
	import Docs from '#lib/Docs.svelte';
	import type { EchoDoc } from '#lib/echo.ts';
	import { GAP, columnsIn } from '#lib/scrollback.ts';
	import Sheet from '#lib/Sheet.svelte';

	interface Props {
		docs: EchoDoc[];
		/** Draw every document and wrap, rather than fitting a fixed band. */
		all?: boolean;
	}

	let { docs, all = false }: Props = $props();

	/** The narrowest section whose info line still reads, in px. */
	const MIN = 208;
	/** What the `+N` chip takes from the row. */
	const CHIP = 48;

	let width = $state(0);
	let open = $state(false);

	const capacity = $derived(Math.max(1, Math.floor(width / MIN)));
	const over = $derived(!all && width > 0 && docs.length > capacity);
	/** `all`: as many abreast as the row holds, and no emptier column than documents (da-5iyo). */
	const columns = $derived(Math.min(docs.length, columnsIn(width)));
	const shown = $derived(all || !over ? docs.length : Math.max(1, Math.floor((width - CHIP) / MIN)));

	function measure(node: HTMLDivElement): { destroy(): void } {
		const observer = new ResizeObserver(([entry]) => (width = entry.contentRect.width));
		observer.observe(node);
		return { destroy: () => observer.disconnect() };
	}
</script>

<div class="docs" class:all style:--columns={all ? columns : undefined} style:--gap={all ? `${GAP}px` : undefined}>
	<!-- What is MEASURED is the room the row may take, not what it takes:
	     its own width, unless a surface sizes it to its content and says how
	     wide it may grow (the bar's strip, da-7xp82). Out of the flow, so it
	     sizes nothing. -->
	<div class="room" use:measure></div>
	{#each docs.slice(0, shown) as doc (doc.hid + doc.action)}
		<Doc {doc} {all} />
	{/each}
	{#if over}
		<button
			type="button"
			class="more"
			use:act={'open'}
			title="{docs.length - shown} more"
			onclick={() => (open = true)}>+{docs.length - shown}</button
		>
	{/if}
</div>

<Sheet title="{docs.length} documents" bind:open>
	<Docs {docs} all />
</Sheet>

<style>
	.docs {
		position: relative;
		display: flex;
		align-items: stretch;
		gap: 0.6rem;
		width: 100%;
		height: 100%;
		min-width: 0;
		overflow: hidden;
	}

	.room {
		position: absolute;
		width: 100%;
		height: 0;
		visibility: hidden;
	}

	/* Every section takes an equal share and none of them widens past it:
	   `min-width: 0` is what lets the text inside ellipsize instead. */
	.docs > :global(.doc) {
		flex: 1 1 0;
		min-width: 0;
	}

	.docs.all {
		display: grid;
		grid-template-columns: repeat(var(--columns), minmax(0, 1fr));
		column-gap: var(--gap);
		/* Not 100%: the undo's gutter is a margin at its left (CliEntry.svelte). */
		width: auto;
		height: auto;
		overflow: visible;
	}

	.more {
		flex: none;
		align-self: center;
		padding: 0.1rem 0.4rem;
		background: none;
		border: 1px solid var(--accent);
		border-radius: 999px;
		font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
		font-size: 0.8rem;
		color: var(--accent-bright);
		cursor: pointer;
	}

	.more:hover,
	.more:focus-visible {
		background: color-mix(in srgb, var(--accent) 18%, transparent);
	}
</style>
