<!--
	A command's printed text on the output strip, as a chunk an entry's size (da_hrii1g0k).

	vividn, 2026-12-21: «for many cli type output entries (such as `sync status`), the output chunk takes
	up the whole output bar, let's keep it small (like about the size of a normal entry on the output
	bar), with a ... at the end. If you click on it, then it expands to show the full thing, like a modal».

	Its first `lines`, cut by the browser's line clamp, which draws the `…`. Cut, it is a button, and the
	whole output opens in a sheet (#lib/Sheet.svelte: Escape, the backdrop and its × close it, and the
	dialog gives focus back to the chunk). An output that fits is drawn whole, and opens nothing.
-->
<script lang="ts">
	import CliOutput from '#lib/CliOutput.svelte';
	import Sheet from '#lib/Sheet.svelte';
	import { act } from '#lib/act.ts';
	import { stripAnsi } from '#lib/ansi.ts';

	let { text, title, table = false, lines = 3 }: { text: string; title: string; table?: boolean; lines?: number } = $props();

	const SVG_START = /^\s*(?:<\?xml[\s?]|<svg[\s>])/;
	const body = $derived(stripAnsi(text).replace(/\n+$/, ''));

	let box: HTMLElement | undefined = $state();
	let width = $state(0);
	let cut = $state(false);
	let open = $state(false);
	$effect(() => {
		void body, width;
		cut = !!box && box.scrollHeight > box.clientHeight + 1;
	});
</script>

{#if SVG_START.test(text)}
	<!-- Not datum's words: its stdout is a picture, which the CLI widget draws. -->
	<p class="raw chunk aside">a drawing</p>
{:else if cut}
	<button
		type="button"
		class="raw chunk cut"
		style="-webkit-line-clamp: {lines}; line-clamp: {lines}"
		aria-haspopup="dialog"
		aria-expanded={open}
		use:act={'open'}
		onclick={() => (open = true)}
		bind:this={box}
		bind:clientWidth={width}>{body}</button
	>
{:else}
	<div class="raw chunk" style="-webkit-line-clamp: {lines}; line-clamp: {lines}" bind:this={box} bind:clientWidth={width}>{body}</div>
{/if}
<!-- Outside the branches: a resize that lets the text fit while it is open does not take it away. -->
{#if open}
	<Sheet {title} bind:open><div class="whole"><CliOutput {text} {table} /></div></Sheet>
{/if}

<style>
	.chunk {
		display: -webkit-box;
		-webkit-box-orient: vertical;
		overflow: hidden;
		box-sizing: border-box;
		width: 0;
		min-width: 100%;
		margin: 0;
		padding: 0;
		font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
		font-size: 0.68rem;
		line-height: 1.15;
		text-align: start;
		/* Not a token: RawLines.svelte's step between `--quiet` and `--ink`. */
		color: #8888aa;
		background: none;
		border: none;
		white-space: pre-wrap;
		overflow-wrap: anywhere;
	}

	.cut {
		cursor: pointer;
	}

	.cut:hover,
	.cut:focus-visible {
		color: var(--ink);
	}

	.aside {
		font-style: italic;
		color: var(--quiet);
	}

	.whole {
		font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
	}
</style>
