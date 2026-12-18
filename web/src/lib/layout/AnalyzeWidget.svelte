<!--
	The analyze widget (da_xz5pu22k), a first draft of the Analyze tab: one
	field, how often it happened and how long it ran, a bar a bin (day, week
	or month), with a line of their trailing mean over the bins chosen, and
	under them the stats widget's own table over the same window (da_t90qug4n:
	a pane of its own under this one would put these controls mid-screen).

	The field is the bar's field pill, so collect's «Analyze F →» arrives
	with it chosen, and the big button bottom-left opens the field picker
	(`pickField`, read only) to set the pill. Every number is
	`stats F --bin B --since D --json`'s, one run for every bin
	(`#lib/analyze.ts`, da_7bltkksx), again only when the database changed
	(the epoch) while its tab is on screen. It writes nothing.

	The charts on top, the controls at the foot, where a thumb is (vividn,
	2026-12-17: «My thumbs are on the bottom of the phone»). The charts are
	drawn at the box's own width, so a label is the size it says.
-->
<script lang="ts">
	import { getContext, untrack } from 'svelte';
	import { readable, type Readable } from 'svelte/store';
	import { browser } from '$app/env';
	import Pane from '#lib/Pane.svelte';
	import { run, runKey } from '#lib/run.ts';
	import { fieldPill, setFieldPill } from '#lib/bar.ts';
	import { nowX } from '#lib/chart.ts';
	import { pickField } from '#lib/fieldPicker.ts';
	import Stats from '#lib/Stats.svelte';
	import {
		AVERAGES,
		BINS,
		binLabel,
		binsArgv,
		DEFAULT_ANALYZE,
		RANGES,
		spansOver,
		talliesOf,
		trailingMean,
		type AnalyzeSettings,
		type StatsBins,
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
	/** A run is out; what failed, in words. */
	let loading = $state(false);
	let failed = $state<string | null>(null);
	let started = 0;
	const key = runKey();

	/** Whether its tab is on screen (TabBody.svelte): behind, a write costs it no runs, and it reads as it comes on. */
	const onScreen = getContext<Readable<boolean> | undefined>('tab-shown') ?? readable(true);
	/** What the last load was asked for: the epoch moves only when a database changed. */
	let loaded = '';
	$effect.pre(() => {
		const asked = [$fieldPill, settings.bin, settings.range, epoch] as const;
		if (!browser || !$onScreen || JSON.stringify(asked) === loaded) return;
		loaded = JSON.stringify(asked);
		untrack(() => void load(...asked));
	});

	async function load(field: string | null, bin: AnalyzeSettings['bin'], range: AnalyzeSettings['range'], _epoch: number): Promise<void> {
		const at = ++started;
		if (!field) return void ([tallies, failed, loading] = [[], null, false]);
		loading = true;
		const r = await run(binsArgv(field, bin, spansOver(Math.floor(nowX()), bin, range)), undefined, undefined, key, undefined, undefined, true);
		if (r.superseded || at !== started) return;
		loading = false;
		try {
			if (r.code !== 0) throw new Error(r.stderr.trim().replace(/^Error: /, '') || `stats exited ${r.code}`);
			[tallies, drawnFor, failed] = [talliesOf(JSON.parse(r.stdout) as StatsBins), field, null];
		} catch (e) {
			failed = e instanceof SyntaxError ? 'stats did not answer in JSON' : (e as Error).message;
		}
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

	/** The epoch the stats table reads at: held while the tab is behind, as the charts' load is. */
	let statsEpoch = $state(untrack(() => epoch));
	$effect.pre(() => {
		if ($onScreen) statsEpoch = epoch;
	});
	/** The stats table's window: the charts' first bin to now. */
	const since = $derived(spansOver(Math.floor(nowX()), settings.bin, settings.range)[0].since);

	async function choose(): Promise<void> {
		const field = await pickField('Analyze a field');
		if (field) setFieldPill(field, $fields.find((f) => f.field === field)?.color);
	}

	const set = (patch: Partial<AnalyzeSettings>) => onchange?.({ ...settings, ...patch });
	const fmt = (v: number) => String(Number(v.toPrecision(3)));
	/** The box's width, the charts' own: a label is drawn at the size it says, never scaled. */
	let width = $state(0);
	const W = $derived(Math.max(160, width));
	const H = 140;
	const PAD = { left: 34, right: 6, top: 8, bottom: 18 };
</script>

<Pane title="analyze">
	<div class="analyze">
		<div class="charts" bind:clientWidth={width} aria-busy={loading}>
			{#if !$fieldPill}
				<p class="quiet">Choose a field to see how often it happens and how long it lasts.</p>
			{:else if failed}
				<p class="failed" role="alert">Could not read {$fieldPill}: {failed}</p>
			{:else if !shown.length}
				<p class="quiet loading" role="status">Reading {$fieldPill}…</p>
			{:else}
				{#each charts as c (c.name)}
					{@const top = Math.max(...c.ys, 0) || 1}
					{@const slot = (W - PAD.left - PAD.right) / Math.max(1, c.ys.length)}
					{@const sx = (i: number) => PAD.left + i * slot}
					{@const sy = (y: number) => PAD.top + (1 - y / top) * (H - PAD.top - PAD.bottom)}
					{@const mean = trailingMean(c.ys, settings.average)}
					<figure data-chart={c.name}>
						<figcaption>{c.title}{#if loading}<span class="quiet" role="status"> · updating…</span>{/if}</figcaption>
						<svg width={W} height={H} viewBox="0 0 {W} {H}" role="img" aria-label="{$fieldPill} {c.title}">
							{#each [0, top] as t (t)}
								<line class="grid" x1={PAD.left} x2={W - PAD.right} y1={sy(t)} y2={sy(t)} />
								<text class="tick" x={PAD.left - 4} y={sy(t)} text-anchor="end" dominant-baseline="middle">{fmt(t)}</text>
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
							<text class="tick" x={PAD.left} y={H - 4}>{binLabel(shown[0].x, settings.bin)}</text>
							<text class="tick" x={W - PAD.right} y={H - 4} text-anchor="end">{binLabel(shown.at(-1)!.x, settings.bin)}</text>
						</svg>
					</figure>
				{/each}
				{#if charts.length === 2 && states.length > 1}
					<ul class="legend">
						{#each states as state (state)}<li><i style:background={stateColor(state)}></i>{state}</li>{/each}
					</ul>
				{/if}
			{/if}
			{#if $fieldPill}<Stats settings={{ range: { since, until: '' } }} epoch={statsEpoch} chips={false} />{/if}
		</div>
		<div class="controls">
			<button class="field" aria-label="field" onclick={choose}>{$fieldPill ?? 'select field'}</button>
			<div class="scales">
				{#snippet segments(label: string, values: readonly (string | number)[], on: string | number, pick: (v: string) => void, word = (v: string | number) => String(v))}
					<div class="seg" role="group" aria-label={label}>
						{#each values as v (v)}
							<button aria-pressed={String(v) === String(on)} onclick={() => pick(String(v))}>{word(v)}</button>
						{/each}
					</div>
				{/snippet}
				{@render segments('bin', BINS, settings.bin, (v) => set({ bin: v as AnalyzeSettings['bin'] }))}
				{@render segments('range', Object.keys(RANGES), settings.range, (v) => set({ range: v as AnalyzeSettings['range'] }))}
				{@render segments('average', AVERAGES, settings.average, (v) => set({ average: Number(v) }), (v) => (v ? `${v}` : 'no mean'))}
			</div>
		</div>
	</div>
</Pane>

<style>
	.analyze {
		display: flex;
		flex-direction: column;
		height: 100%;
		min-width: 0;
	}
	.charts {
		flex: 1;
		min-height: 0;
		overflow-y: auto;
		overflow-x: hidden;
		display: flex;
		flex-direction: column;
		gap: 0.5rem;
	}
	.controls {
		padding-top: 0.5rem;
		border-top: 1px solid var(--rule);
	}
	.controls {
		display: flex;
		gap: 0.5rem;
		align-items: stretch;
	}
	button {
		background: var(--page);
		border: 1px solid var(--rule);
		color: var(--ink);
		font: inherit;
		cursor: pointer;
	}
	/* The field: big, bottom-left, where a thumb is. */
	button.field {
		flex: 0 0 7rem;
		min-height: 6.5rem;
		border-radius: 0.75rem;
		border-color: var(--accent, var(--rule));
		color: var(--ink-bright);
		font-size: 1.05rem;
		overflow-wrap: anywhere;
	}
	.scales {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 0.35rem;
	}
	.seg {
		display: flex;
	}
	.seg button {
		flex: 1;
		min-height: 2rem;
		padding: 0 0.2rem;
		margin-left: -1px;
		white-space: nowrap;
		font-size: 0.9rem;
	}
	.seg button:first-child {
		border-radius: 0.5rem 0 0 0.5rem;
		margin-left: 0;
	}
	.seg button:last-child {
		border-radius: 0 0.5rem 0.5rem 0;
	}
	.seg button[aria-pressed='true'] {
		background: var(--accent, var(--rule));
		border-color: var(--accent, var(--rule));
		color: var(--page);
	}
	figure {
		margin: 0;
	}
	figcaption {
		color: var(--muted);
	}
	svg {
		display: block;
	}
	.grid {
		stroke: var(--rule);
	}
	.tick {
		fill: var(--muted);
		font-size: 11px;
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
	.failed {
		color: var(--error);
		margin: 0;
	}
</style>
