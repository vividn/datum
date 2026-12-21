<!--
	The fields list (da_efcuavj2, its own since da_lib652vs): every field, alphabetical, each its color dot, its
	name and «kind · N entries · last entry», over one big button and a line that filters. vividn, 2026-12-11:
	«list all the fields in alphabetical order … ghost text says: "or type what you want to track" / this filters
	the list of existing fields, and turns the "track something new" button into "track sleep" … if what you typed
	is exactly one of your fields, the button just says "edit <fieldname>"», and 2026-12-14: «move the "track
	something new" and related buttons to the bottom … if a prebuilt thing exists while you're searching, we can
	show that in the list too. Under presets header».

	The line runs nothing: it narrows the list, and Enter presses the button. A row is `onpick`'s: the Fields
	widget opens its page, `pickField` (#lib/fieldPicker.ts) returns it. Every other door is the setup form's
	(`openField`), in the list's place (da_zv4oi7r4): «+ new field», none chosen, a name typed for manual setup, an
	exact name, or a preset's preview (`previewed`).
	Nothing guesses a kind: vividn, «I wouldn't let the first log decide».

	`readonly` is the picker's choose-only mode (vividn, 2026-12-17: «with a read-only mode, so that it doesn't
	suggest creating a new field in most places»): no button, no presets, and Enter chooses the field named or
	the one row left.

	Over the unfiltered list a header (da_q28eczaw): «Fields», a sort and its reverse, list or pills (FieldChip,
	as collect draws them), and a zoom. Each is a setting of the caller's (`onchange`).
	Frequency is entries a week since the field's first entry (a week at least); number of entries the total.
-->
<script lang="ts" module>
	import { tallyArgv, type Reads } from '#lib/calls.ts';

	export type Tallies = Map<string, Reads['tallyArgv'][number]>;
	/** Each field's count, first and last entry: one `count` run for every field. */
	export async function readTallies(): Promise<Tallies | undefined> {
		const r = await run(tallyArgv());
		if (r.code === 0) return new Map((JSON.parse(r.stdout) as Reads['tallyArgv']).map((t) => [t.key, t]));
	}
	/** «12 entries · 3 h ago», or nothing until the tally has read the field. */
	export function counted(tallies: Tallies, field: string): string {
		const t = tallies.get(field);
		const at = Date.parse(t?.last ?? '');
		const last = Number.isNaN(at) ? '' : ` · ${ago(Math.max(0, (Date.now() - at) / 1000))} ago`;
		return t ? `${t.count} ${t.count === 1 ? 'entry' : 'entries'}${last}` : '';
	}
</script>

<script lang="ts">
	import { untrack } from 'svelte';
	import { browser } from '$app/env';
	import Mark from '#lib/Mark.svelte';
	import { act } from '#lib/act.ts';
	import { ago } from '#lib/backups.ts';
	import FieldChip from '#lib/FieldChip.svelte';
	import { lookOf } from '#lib/fields.ts';
	import { frecencyArgv } from '#lib/calls.ts';
	import { openField, previewed } from '#lib/fieldWidget.ts';
	import { run } from '#lib/run.ts';
	import { VERBS, verbOfKind, type Example } from '#lib/track.ts';
	import { fields } from './engine.js';
	import { read } from './SetupHome.svelte';

	let {
		epoch = 0,
		settings = {},
		onchange,
		readonly = false,
		tallies,
		query,
		onpick
	}: {
		epoch?: number;
		settings?: Record<string, unknown>;
		onchange?: (moved: Record<string, unknown>) => void;
		/** Choose only: no «track something new», no presets, no «edit»; a row, or Enter on one, is `onpick`'s. */
		readonly?: boolean;
		/** The tally its caller reads, which it reads itself where none is given. */
		tallies?: Tallies;
		/** The filter typed elsewhere (the input bar's, da_8yxtotzd): given, the picker draws no line of its own. */
		query?: string;
		/** A row tapped: the field chosen. */
		onpick: (field: string, color: string) => void;
	} = $props();

	const SORTS = {
		az: 'A–Z',
		recency: 'recency',
		frequency: 'frequency',
		frecency: 'frecency',
		entries: 'number of entries',
		age: 'age',
		position: 'position'
	} as const;
	type Sort = keyof typeof SORTS;
	const ZOOMS = [0.75, 0.875, 1, 1.25, 1.5];
	const sort = $derived<Sort>((settings.sort as Sort) in SORTS ? (settings.sort as Sort) : 'az');
	const reverse = $derived(settings.reverse === true);
	const pills = $derived(settings.view === 'pills');
	const zoom = $derived(ZOOMS.includes(settings.zoom as number) ? (settings.zoom as number) : 1);
	const zoomBy = (step: number) => onchange?.({ zoom: ZOOMS[ZOOMS.indexOf(zoom) + step] });
	let sorting = $state(false);

	let typed = $state('');
	let own = $state.raw<Tallies>(new Map());
	const tally = $derived(tallies ?? own);
	let examples = $state.raw<Example[]>([]);
	$effect.pre(() => {
		if (!readonly) untrack(() => read().then((p) => (examples = p?.examples ?? [])));
	});
	$effect.pre(() => {
		void epoch;
		if (browser && !tallies) untrack(() => readTallies().then((t) => t && (own = t)));
	});

	let frecency = $state.raw(new Map<string, number>());
	$effect.pre(() => {
		void epoch;
		if (browser && sort === 'frecency') untrack(score);
	});
	async function score(): Promise<void> {
		const r = await run(frecencyArgv());
		if (r.code === 0) frecency = new Map((JSON.parse(r.stdout) as Reads['frecencyArgv']).map((f) => [f.field, f.frecency]));
	}

	const all = $derived([...$fields].sort((a, b) => a.field.localeCompare(b.field)));
	const ms = (t: string | null | undefined) => (t ? Date.parse(t) : NaN);
	/** What each sort ranks a field by, highest first; a field with nothing to rank by goes last (the sort is stable, so ties stay A–Z). */
	const rank: Record<Exclude<Sort, 'az'>, (f: (typeof all)[number]) => number> = {
		recency: (f) => ms(tally.get(f.field)?.last),
		frequency: (f) => {
			const t = tally.get(f.field);
			// All timeless (`first` null): NaN, last, as recency and age.
			return t ? t.count / Math.max(1, (Date.now() - ms(t.first)) / 604_800_000) : NaN;
		},
		frecency: (f) => frecency.get(f.field) ?? 0,
		entries: (f) => tally.get(f.field)?.count ?? 0,
		age: (f) => -ms(tally.get(f.field)?.first),
		position: (f) => -f.y
	};
	const sorted = $derived.by(() => {
		const by = sort === 'az' ? undefined : rank[sort];
		const key = (f: (typeof all)[number]) => {
			const n = by!(f);
			return Number.isNaN(n) ? -Infinity : n;
		};
		const out = by ? [...all].sort((a, b) => key(b) - key(a)) : [...all];
		return reverse ? out.reverse() : out;
	});
	const q = $derived((query ?? typed).trim());
	const mine = $derived(sorted.filter((f) => f.field.toLowerCase().includes(q.toLowerCase())));
	const taken = $derived(new Set(all.map((f) => f.field)));
	const presets = $derived(q ? examples.filter((e) => !taken.has(e.field) && e.field.toLowerCase().includes(q.toLowerCase())) : []);
	/** The field the text names, whatever its case: its own spelling first. */
	const exact = $derived(taken.has(q) ? q : all.find((f) => f.field.toLowerCase() === q.toLowerCase())?.field);

	/** «ON/OFF · 12 entries · 3 h ago»: the kind alone until the tally has read the field. */
	const about = (field: string, kind: string) => [verbOfKind(kind)?.label ?? kind, counted(tally, field)].filter(Boolean).join(' · ');
	const verbOf = (e: Example) => VERBS.find((v) => v.verb === e.kind) ?? VERBS[0];

	/** Enter: the button's, or read only the field named, or the one row left. */
	export function enter(): void {
		if (!readonly) return track();
		const f = all.find((f) => f.field === exact) ?? (mine.length === 1 ? mine[0] : undefined);
		if (f) onpick(f.field, f.color);
	}
	function track(): void {
		$previewed = null;
		void openField(exact ?? q);
	}
	function preset(e: Example): void {
		$previewed = e.field;
		void openField();
	}
</script>

<div class="fields">
	{#if !q}
		<header>
			<h3>Fields</h3>
			<div class="sort">
				<button type="button" class="control" aria-haspopup="menu" aria-expanded={sorting} onclick={() => (sorting = !sorting)}
					>{SORTS[sort]}{reverse ? ' ↑' : ''} ▾</button
				>
				{#if sorting}
					<div role="menu" aria-label="sort fields">
						{#each Object.entries(SORTS) as [k, label] (k)}
							<button type="button" role="menuitemradio" aria-checked={sort === k} data-sort={k}
								onclick={() => ((sorting = false), onchange?.({ sort: k }))}>{label}</button
							>
						{/each}
						<button type="button" role="menuitemcheckbox" aria-checked={reverse} data-sort="reverse"
							onclick={() => onchange?.({ reverse: !reverse })}>reverse</button
						>
					</div>
				{/if}
			</div>
			<button type="button" class="control" aria-label="view" aria-pressed={pills} onclick={() => onchange?.({ view: pills ? 'list' : 'pills' })}
				>{pills ? 'pills' : 'list'}</button
			>
			<button type="button" class="control" aria-label="smaller" disabled={zoom === ZOOMS[0]} onclick={() => zoomBy(-1)}>−</button>
			<button type="button" class="control" aria-label="bigger" disabled={zoom === ZOOMS.at(-1)} onclick={() => zoomBy(1)}>+</button>
		</header>
	{/if}
	<div class="list">
		{#if q}<h4>your fields · {mine.length} of {all.length}</h4>{/if}
		<div class="entries" class:pills style:zoom>
			{#each mine as f (f.field)}
				{#if pills}
					<FieldChip button={f} look={lookOf(f)} kind="show" title={about(f.field, f.shape.kind)} onclick={() => onpick(f.field, f.color)} />
				{:else}
					<button type="button" class="row" use:act={'show'} data-field={f.field} onclick={() => onpick(f.field, f.color)}>
						<span class="dot glyph" style:color={f.color}><Mark glyph={f.glyph ?? ''} stripes={f.stripes} /></span>
						<span><span class="name">{f.field}</span><span class="about">{about(f.field, f.shape.kind)}</span></span>
					</button>
				{/if}
			{/each}
		</div>
		{#if presets.length}
			<h4>presets · {presets.length}</h4>
			{#each presets as e (e.field)}
				<button type="button" class="row" use:act={'show'} data-preset={e.field} onclick={() => preset(e)}>
					<span class="dot glyph" style:color={e.color}>{e.symbol}</span>
					<span><span class="name">{e.field}</span><span class="about">{verbOf(e).label} · {e.shows}</span></span>
				</button>
			{/each}
		{/if}
	</div>
	{#if !readonly}<button type="button" class="track" use:act={'show'} data-edit={exact} onclick={track}
		>{!q ? '+ new field' : exact ? `Edit ${exact}` : `Track ${q}`}</button
	>{/if}
	{#if query === undefined}<input
		class="filter"
		type="search"
		placeholder={readonly ? 'type to filter' : 'or type what you want to track'}
		aria-label="filter fields"
		bind:value={typed}
		onkeydown={(e) => e.key === 'Enter' && enter()}
	/>{/if}
</div>

<style>
	.fields {
		block-size: 100%;
		display: flex;
		flex-direction: column;
		gap: 0.5rem;
		color: var(--ink);
		font-size: 0.85rem;
	}

	.list {
		flex: 1 1 0;
		min-block-size: 0;
		overflow-y: auto;
		display: flex;
		flex-direction: column;
	}

	/* A short list (filtered, or few fields) sits at the foot under a finger, near the thumbs (vividn, 2026-12-21,
	   da_s0h6rbnq), at the top under a mouse. An auto margin, not `justify-content: flex-end`: a list longer than
	   the pane still scrolls to its top. */
	@media (pointer: coarse) {
		.list > :first-child {
			margin-block-start: auto;
		}
	}

	/* Short of the pane's maximize, which lies on the content's upper right (PaneFrame's `--under-top`). */
	header {
		display: flex;
		align-items: center;
		gap: 0.4rem;
		padding-inline-end: var(--under-top, 0px);
	}

	h3 {
		flex: 1;
		margin: 0;
		font-size: 1rem;
	}

	.control {
		min-block-size: 32px;
		min-inline-size: 32px;
		background: var(--raised);
		border: 1px solid var(--rule);
		border-radius: 6px;
		color: var(--ink-bright);
		font: inherit;
		cursor: pointer;
	}

	.control:disabled {
		opacity: 0.4;
		cursor: default;
	}

	.sort {
		position: relative;
	}

	[role='menu'] {
		position: absolute;
		inset-inline-end: 0;
		z-index: 1;
		display: flex;
		flex-direction: column;
		min-inline-size: 10rem;
		background: var(--raised);
		border: 1px solid var(--rule);
		border-radius: 6px;
	}

	[role='menu'] button {
		min-block-size: 36px;
		background: none;
		border: none;
		padding: 0 0.75rem;
		color: var(--ink-bright);
		font: inherit;
		text-align: start;
		white-space: nowrap;
		cursor: pointer;
	}

	[role='menu'] [aria-checked='true']::before {
		content: '✓ ';
	}

	[role='menu'] [data-sort='reverse'] {
		border-block-start: 1px solid var(--rule);
	}

	.entries {
		display: flex;
		flex-direction: column;
	}

	.entries.pills {
		flex-flow: row wrap;
		gap: 0.4rem;
		padding-block: 0.4rem;
	}

	h4 {
		margin: 0.5rem 0 0.2rem;
		font-size: 0.75rem;
		font-weight: normal;
		letter-spacing: 0.06em;
		text-transform: uppercase;
		color: var(--muted);
	}

	.row {
		display: flex;
		align-items: center;
		gap: 0.75rem;
		min-block-size: 44px;
		background: none;
		border: none;
		border-block-end: 1px solid var(--rule);
		padding: 0.25rem 0.4rem;
		color: var(--ink-bright);
		font: inherit;
		text-align: start;
		cursor: pointer;
	}

	.row:hover {
		background: var(--tint);
	}

	.row > span:last-child {
		display: flex;
		flex-direction: column;
		min-inline-size: 0;
	}

	.dot {
		flex: none;
		inline-size: 0.7rem;
		block-size: 0.7rem;
		border-radius: 50%;
	}

	.glyph {
		inline-size: 1.2rem;
		block-size: auto;
		text-align: center;
	}

	.about {
		color: var(--quiet);
		font-size: 0.75rem;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.track {
		flex: none;
		min-block-size: 48px;
		background: var(--track);
		border: none;
		border-radius: 6px;
		color: var(--page);
		font: inherit;
		font-size: 1rem;
		cursor: pointer;
	}

	.filter {
		flex: none;
		box-sizing: border-box;
		min-block-size: 40px;
		background: var(--raised);
		border: 1px solid var(--rule);
		border-radius: 6px;
		padding: 0 0.75rem;
		color: var(--ink-bright);
		font: inherit;
	}
</style>
