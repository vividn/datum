<!--
	THE UNDO MARK, everywhere undo is drawn (da_l19cs81q): the output's boxes,
	the bar's undo, the commands widget's; `redo` mirrors it. vividn,
	2026-12-17: «something a bit thicker and ending with arrow pointing left», and of five candidates, on
	#2642: «half-loop, open chevron». A line drawing,
	not a font's glyph, so its weight is ours; `currentColor`, so it is the
	theme's. Its drawing is undoIcon.ts's.
-->
<script lang="ts">
	import { UNDO } from '#lib/undoIcon.ts';

	let { redo = false }: { redo?: boolean } = $props();
</script>

<svg class="undo-icon" class:redo viewBox="0 0 24 24" style:stroke-width={UNDO.weight} aria-hidden="true"
	>{#each UNDO.paths as p (p.d)}<path d={p.d} />{/each}</svg
>

<style>
	/* Its own, over what a host draws its line drawings with (app.css's `.round svg`). */
	.undo-icon.undo-icon {
		inline-size: 1em;
		block-size: 1em;
		vertical-align: -0.125em;
		fill: none;
		stroke: currentColor;
		stroke-linecap: round;
		stroke-linejoin: round;
	}

	.redo {
		transform: scaleX(-1);
	}
</style>
