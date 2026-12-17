<!--
	The analyze widget (da_xz5pu22k), a first draft of the Analyze tab: one
	field, how often it happened and how long it ran, a bar a bin (day, week
	or month), with a line of their trailing mean over the bins chosen.

	The field is the bar's field pill, so collect's «Analyze F →» arrives
	with it chosen, and the picker here sets the pill. Every number is
	`stats F --since D --until D' --json`'s, a run a bin (`#lib/analyze.ts`),
	again on every beat while its tab is on screen. It writes nothing.
-->
<script lang="ts">
	import { getContext, untrack } from 'svelte';
	import { readable, type Readable } from 'svelte/store';
	import { browser } from '$app/env';
	import Pane from '#lib/Pane.svelte';
	import { run, runKey } from '#lib/run.ts';
	import { fieldPill, setFieldPill } from '#lib/bar.ts';
	import { nowX } from '#lib/chart.ts';
	import type { FieldStats } from '#lib/stats.ts';
	import {
		AVERAGES,
		BINS,
		binLabel,
		COUNTS,
		DEFAULT_ANALYZE,
		spanArgv,
		spansOf,
		tallyOf,
		trailingMean,
		type AnalyzeSettings,
		type Tally
	} from '#lib/analyze.ts';
	import { fields } from './engine.js';

	let {
		settings = DEFAULT_ANALYZE,
		epoch = 0,
		onchange
	}: { settings?: AnalyzeSettings; epoch?: number; onchange?: (s: AnalyzeSettings) => void } = $props();

	let tallies = $state.raw<Tally[]>([]);
	/** The field `tallies` were read for: another field's bars are not drawn in this one's colors while it loads. */
	let drawnFor = $state<string | null>(null);
	let started = 0;
	/** A key a bin, so a newer refresh drops each bin's older, unstarted run and no bin drops another. */
	const keys: string[] = [];

	/** Whether its tab is on screen (TabBody.svelte): behind, a write costs it no runs, and it reads as it comes on. */
	const onScreen = getContext<Readable<boolean> | undefined>('tab-shown') ?? readable(true);
	/** What the last load was asked for. */
	let loaded = '';
	$effect.pre(() => {
		const asked = [$fieldPill, settings.bin, settings.bins, epoch] as const;
		if (!browser || !$onScreen || JSON.stringify(asked) === loaded) return;
		loaded = JSON.stringify(asked);
		untrack(() => void load(...asked));
	});

	async function load(field: string | null, bin: AnalyzeSettings['bin'], bins: number, _epoch: number): Promise<void> {
		const at = ++started;
		if (!field) return void (tallies = []);
		const spans = spansOf(Math.floor(nowX()), bin, bins);
		const read = await Promise.all(
			spans.map(async (s, i) => {
				const r = await run(spanArgv(field, s), undefined, undefined, (keys[i] ??= runKey()), undefined, undefined, true);
				if (r.superseded) return null;
				try {
					return tallyOf(s.x, r.code === 0 ? (JSON.parse(r.stdout) as FieldStats) : null);
				} catch {
					return tallyOf(s.x, null);
				}
			})
		);
		if (at === started && read.every((t) => t)) [tallies, drawnFor] = [read as Tally[], field];
	}

	const button = $derived($fields.find((f) => f.field === $fieldPill));
	const stateColor = (state: string) =>
		button?.stateColors[state] ?? (state === 'true' ? button?.color : undefined) ?? 'var(--muted)';
	const shown = $derived(drawnFor === $fieldPill ? tallies : []);
	const states = $derived([...new Set(shown.flatMap((t) => Object.keys(t.seconds)))].sort());
	const hours = $derived(shown.map((t) => Object.values(t.seconds).reduce((a, b) => a + b, 0) / 3600));

	/**
	 * The two charts: how often, and how long for a field whose state lasts.
	 * A moment's carries to the next as a state `stats` times, which is no time spent.
	 */
	const lasts = $derived(button?.shape.kind === 'on/off' || button?.shape.kind === 'change');
	const charts = $derived([
		{ name: 'count', title: `entries per ${settings.bin}`, ys: shown.map((t) => t.count) },
		...(lasts ? [{ name: 'duration', title: `hours per ${settings.bin}`, ys: hours }] : [])
	]);

	const set = (patch: Partial<AnalyzeSettings>) => onchange?.({ ...settings, ...patch });
	const fmt = (v: number) => String(Number(v.toPrecision(3)));
	const W = 320;
	const H = 110;
	const PAD = { left: 30, right: 4, top: 6, bottom: 14 };
</script>

<Pane title="analyze">
	<div class="analyze">
		<div class="controls">
			<select aria-label="field" value={$fieldPill ?? ''} onchange={(e) => setFieldPill(e.currentTarget.value || null, $fields.find((f) => f.field === e.currentTarget.value)?.color)}>
				<option value="">choose a field</option>
				{#each $fields.filter((f) => !f.ignored || f.field === $fieldPill) as f (f.field)}
					<option value={f.field}>{f.field}</option>
				{/each}
			</select>
			<label>per <select aria-label="bin" value={settings.bin} onchange={(e) => set({ bin: e.currentTarget.value as AnalyzeSettings['bin'] })}>
				{#each BINS as b (b)}<option value={b}>{b}</option>{/each}
			</select></label>
			<label>last <select aria-label="bins" value={String(settings.bins)} onchange={(e) => set({ bins: Number(e.currentTarget.value) })}>
				{#each COUNTS as n (n)}<option value={String(n)}>{n}</option>{/each}
			</select></label>
			<label>mean of <select aria-label="average" value={String(settings.average)} onchange={(e) => set({ average: Number(e.currentTarget.value) })}>
				{#each AVERAGES as n (n)}<option value={String(n)}>{n || 'none'}</option>{/each}
			</select></label>
		</div>
		{#if !$fieldPill}
			<p class="quiet">Choose a field to see how often it happens and how long it lasts.</p>
		{:else}
			{#each charts as c (c.name)}
				{@const top = Math.max(...c.ys, 0) || 1}
				{@const slot = (W - PAD.left - PAD.right) / Math.max(1, c.ys.length)}
				{@const sx = (i: number) => PAD.left + i * slot}
				{@const sy = (y: number) => PAD.top + (1 - y / top) * (H - PAD.top - PAD.bottom)}
				{@const mean = trailingMean(c.ys, settings.average)}
				<figure data-chart={c.name}>
					<figcaption>{c.title}</figcaption>
					<svg viewBox="0 0 {W} {H}" role="img" aria-label="{$fieldPill} {c.title}">
						{#each [0, top] as t (t)}
							<line class="grid" x1={PAD.left} x2={W - PAD.right} y1={sy(t)} y2={sy(t)} />
							<text class="tick" x={PAD.left - 3} y={sy(t)} text-anchor="end" dominant-baseline="middle">{fmt(t)}</text>
						{/each}
						{#each shown as t, i (t.x)}
							<g class="bin" data-x={t.x} data-y={c.ys[i]}>
								{#if c.name === 'count'}
									<rect fill={button?.color ?? 'var(--muted)'} x={sx(i) + 0.5} width={Math.max(1, slot - 1)} y={sy(c.ys[i])} height={sy(0) - sy(c.ys[i])}
										><title>{binLabel(t.x, settings.bin)}: {c.ys[i]}</title></rect>
								{:else}
									{#each states as state, k (state)}
										{@const below = states.slice(0, k).reduce((a, s) => a + (t.seconds[s] ?? 0), 0) / 3600}
										{@const h = (t.seconds[state] ?? 0) / 3600}
										{#if h > 0}
											<rect data-state={state} fill={stateColor(state)} x={sx(i) + 0.5} width={Math.max(1, slot - 1)} y={sy(below + h)} height={sy(below) - sy(below + h)}
												><title>{binLabel(t.x, settings.bin)} {state}: {fmt(h)} h</title></rect>
										{/if}
									{/each}
								{/if}
							</g>
						{/each}
						{#if mean.some((m) => m !== null)}
							<polyline class="mean" points={mean.flatMap((m, i) => (m === null ? [] : [`${sx(i) + slot / 2},${sy(m)}`])).join(' ')} />
						{/if}
						{#if shown.length}
							<text class="tick" x={PAD.left} y={H - 2}>{binLabel(shown[0].x, settings.bin)}</text>
							<text class="tick" x={W - PAD.right} y={H - 2} text-anchor="end">{binLabel(shown.at(-1)!.x, settings.bin)}</text>
						{/if}
					</svg>
				</figure>
			{/each}
			{#if charts.length === 2 && states.length > 1}
				<ul class="legend">
					{#each states as state (state)}<li><i style:background={stateColor(state)}></i>{state}</li>{/each}
				</ul>
			{/if}
		{/if}
	</div>
</Pane>

<style>
	.analyze {
		display: flex;
		flex-direction: column;
		gap: 0.5rem;
		overflow: auto;
		height: 100%;
	}
	.controls {
		display: flex;
		flex-wrap: wrap;
		gap: 0.25rem 0.75rem;
		align-items: center;
		color: var(--muted);
	}
	figure {
		margin: 0;
	}
	figcaption {
		color: var(--muted);
	}
	svg {
		display: block;
		width: 100%;
		max-height: 16rem;
	}
	.grid {
		stroke: var(--rule);
	}
	.tick {
		fill: var(--muted);
		font-size: 8px;
	}
	.mean {
		fill: none;
		stroke: var(--ink);
		stroke-width: 1.5;
	}
	.legend {
		display: flex;
		flex-wrap: wrap;
		gap: 0.1rem 0.75rem;
		margin: 0;
		padding: 0;
		list-style: none;
	}
	.legend i {
		display: inline-block;
		width: 0.7em;
		height: 0.7em;
		margin-right: 0.3em;
		border-radius: 2px;
	}
	.quiet {
		color: var(--muted);
		margin: 0;
	}
</style>
