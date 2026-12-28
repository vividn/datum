<!--
	THE TIME CONTROL'S AXIS, over the whole of its row while it is dragged (da_ml33pn1s, TimeBubble.svelte), so the date
	and the length are hidden until it is let go. The geometry is ticks.ts's.
-->
<script lang="ts">
	import { lengthArg } from './cursor.js';
	import { drawn, spot, type Axis } from './ticks.js';

	/** `n`: the notch the thumb is on. `left`: the row's on the screen. `say`: what a notch sets, and `major` whether it is one. */
	let { axis, n, left, say, major }: { axis: Axis; n: number; left: number; say: (n: number) => string; major: (n: number) => boolean } = $props();

	/** Px a character of a label is, and the air round one. */
	const [CHAR, AIR] = [6.1, 6];
	const ticks = $derived(drawn(axis, major));
	/** The labels, from the first notch out: the step on each side's first, which stays, then each major there is room for. */
	const labels = $derived(
		[-1, 1].flatMap((side) => {
			let past = 0;
			return ticks
				.filter((n) => n * side === 1 || (n * side > 1 && major(n)))
				.sort((a, b) => (a - b) * side)
				.flatMap((n) => {
					const text = Math.abs(n) === 1 ? lengthArg(axis.step / 60) : say(n).split(' ').pop()!.replace(/^[-+]/, '');
					const at = Math.abs(spot(axis.scale, n));
					const half = (text.length * CHAR) / 2;
					const x = axis.zero + side * at;
					if (Math.abs(n) > 1 && (at - half < past + AIR || x - half < left || x + half > innerWidth)) return [];
					past = at + half;
					return [{ n, text }];
				});
		})
	);
	const x = (n: number) => `${axis.zero - left + spot(axis.scale, n)}px`;
</script>

<span class="axis" data-tick-axis aria-hidden="true">
	{#each ticks as t (t)}<i class:major={major(t)} data-notch={t} style:left={x(t)}></i>{/each}
	{#each labels as { n, text } (n)}<b data-label={n} style:left={x(n)}>{text}</b>{/each}
	<i class="on" style:left={x(n)}></i>
</span>

<style>
	.axis {
		position: absolute;
		inset: 0;
		z-index: 6;
		overflow: hidden;
		background: var(--ground);
		pointer-events: none;
	}

	i {
		position: absolute;
		inset-block-end: 0;
		inline-size: 1px;
		block-size: 25%;
		background: var(--muted);
		translate: -50%;
	}

	.major {
		block-size: 45%;
		background: var(--ink);
	}

	.on {
		inline-size: 3px;
		block-size: 60%;
		background: var(--accent-bright);
	}

	b {
		position: absolute;
		inset-block-start: 2px;
		color: var(--ink);
		font-size: 10px;
		font-weight: 400;
		line-height: 1.2;
		translate: -50%;
	}
</style>
