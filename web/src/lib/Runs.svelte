<!--
	Runs of an info line painted as the terminal paints them (da-yu9s): a run
	with an `fg` is a chip, `color` its background; split slot cells fill
	(`splitFill`). The output's entry (Doc.svelte) and its tab (PromptBar.svelte).
	Nothing may come between the spans: a newline in the markup is a space.
-->
<script lang="ts">
	import { splitFill, textColor } from '#lib/ansi.ts';
	import type { InfoSegment } from '#lib/echo.ts';

	let { runs }: { runs: InfoSegment[] } = $props();
</script>

{#each runs as segment}{@const fill = splitFill(segment.text, segment.color, segment.fg)}<span
		style:color={segment.fg ?? textColor(segment.text, segment.color)}
		style:background={fill ?? (segment.fg && segment.color)}>{fill ? ' ' : segment.text}</span
	>{/each}
