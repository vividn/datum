<!--
	A field's symbol as datum.day draws it (da_1ktj8m9m): the CLI's resolved glyph as text, except a CHANGE field's
	with no symbol of its own, ▨, which is drawn: a square outlined in the current color (the field's, set by the
	caller) and striped with its states' colors in the spec's order, cycling. vividn, 2026-12-16: «make the outline the
	color of the field, and then color in the stripes based on the first defined state colors». `small` draws three
	stripes of equal area, so they read at a character's size. A terminal's cell takes one color, so the CLI keeps ▨.
-->
<script lang="ts">
	let { glyph, stripes = null, small = true }: { glyph: string; stripes?: string[] | null; small?: boolean } = $props();

	/** The square's diagonal, the span the stripes cut across. */
	const D = 12 * Math.SQRT2;
	/** How many stripes: small, 3; else a stripe a state, twice round where there are three or fewer, at most 6.
	 * No states still draws stripes, four in the field's color (`fills`), so the square still reads as ▨. */
	const states = $derived(stripes?.length ?? 0);
	const n = $derived(small ? 3 : Math.min(6, states > 3 ? states : Math.max(2, states) * 2));
	const fills = $derived(Array.from({ length: n }, (_, i) => (stripes?.length ? stripes[i % stripes.length] : 'currentColor')));
	/** Where stripe `i` starts along the diagonal, 0 to 1: small, each an equal share of the square, so a corner's is no sliver. */
	const at = (i: number) => {
		if (!small) return i / n;
		const f = i / n;
		return f <= 0.5 ? Math.sqrt(f / 2) : 1 - Math.sqrt((1 - f) / 2);
	};
</script>

{#if stripes}<svg class="mark" viewBox="0 0 16 16" role="img" aria-label={glyph}
		><svg x="2" y="2" width="12" height="12" viewBox="2 2 12 12"
			><g transform="rotate(45 8 8)"
				>{#each fills as fill, i (i)}<rect data-stripe x={8 - D / 2 + at(i) * D} y="-4" width={(at(i + 1) - at(i)) * D + 0.05} height="24" {fill} />{/each}</g
			></svg
		><rect data-outline x="1" y="1" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" /></svg
	>{:else}{glyph}{/if}

<style>
	.mark {
		display: inline-block;
		inline-size: 1em;
		block-size: 1em;
		vertical-align: -0.125em;
	}
</style>
