<!--
	The fields list (da_efcuavj2, its own since da_lib652vs): every field, alphabetical, each its color dot, its
	name and «kind · N entries · last entry», over one big button and a line that filters. vividn, 2026-12-11:
	«list all the fields in alphabetical order … ghost text says: "or type what you want to track" / this filters
	the list of existing fields, and turns the "track something new" button into "track sleep" … if what you typed
	is exactly one of your fields, the button just says "edit <fieldname>"», and 2026-12-14: «move the "track
	something new" and related buttons to the bottom … if a prebuilt thing exists while you're searching, we can
	show that in the list too. Under presets header».

	The line runs nothing: it narrows the list, and Enter presses the button. A row is `onpick`'s: the Fields
	widget opens its page, `pickField` (#lib/fieldPicker.ts) returns it. Every other door is
	`openField`'s (#lib/fieldWidget.ts): «+ new field», the presets and manual setup; a name typed, that new field's
	Basics; an exact name, its page; or a preset's preview (`previewed`).
	Nothing guesses a kind: vividn, «I wouldn't let the first log decide».

	`readonly` is the picker's choose-only mode (vividn, 2026-12-17: «with a read-only mode, so that it doesn't
	suggest creating a new field in most places»): no button, no presets, and Enter chooses the field named or
	the one row left.

	Under the list, which scrolls above it, a bar (da_cink4b6z; vividn, 2026-12-22: «move the fields list buttons
	(sort, zoom etc) to the bottom … (+ new field) part of this line on the right»): unfiltered, a sort, its
	reverse, list or pills (FieldChip, as collect draws them), and a zoom, each a setting of the caller's
	(`onchange`); at its right, or alone and as wide as the bar over a filtered list, the one button.
	In the list's corner, while it scrolls, ⤒ and ⤓ (da_ywo1y38h). Its place is kept for the session by the widget's
	`key`: the field at its top, which a sort, a reverse, a view or a zoom keeps there too; an unscrolled list stays at its top.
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
	/** Where a list was left: its scroll, and the field at its top (none unscrolled), `y` px under the top edge. */
	type Place = { top: number; field?: string; y: number };
	const places = new Map<string, Place>();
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
	import { face } from '#lib/CommandsWidget.svelte';
	import FieldChip from '#lib/FieldChip.svelte';
	import { lengthAsked } from '#lib/bar.ts';
	import { fieldsTaking } from '#lib/commands.ts';
	import { lookOf } from '#lib/fields.ts';
	import { frecencyArgv } from '#lib/calls.ts';
	import { fieldCalled } from '#lib/fieldName.ts';
	import { openField, previewed } from '#lib/fieldWidget.ts';
	import { run } from '#lib/run.ts';
	import { VERBS, verbOfKind, type Example } from '#lib/track.ts';
	import { fields } from './engine.js';
	import { ICONS } from './icons.js';
	import { read } from './SetupHome.svelte';

	let {
		key,
		epoch = 0,
		settings = {},
		onchange,
		readonly = false,
		tallies,
		query,
		onpick
	}: {
		/** The widget whose place in the list this is; without one, no place outlives the picker. */
		key?: string;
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
	// The bar's own drawings, on the tab bar's 24×24 box; not in `ICONS`, whose every name a layout's icon menu offers.
	const LENS = 'M10.5 4a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13M15.2 15.2l5.3 5.3M7.5 10.5h6';
	const DRAWN = {
		reverse: 'M8 19V5M4.5 8.5 8 5l3.5 3.5M16 5v14M12.5 15.5 16 19l3.5-3.5',
		sort: 'M7 5v14M3.5 15.5 7 19l3.5-3.5M13 6h8M13 12h6M13 18h4',
		pills: 'M6.25 4.5h7a3.25 3.25 0 0 1 0 6.5h-7a3.25 3.25 0 0 1 0-6.5zM10.75 13.5h7a3.25 3.25 0 0 1 0 6.5h-7a3.25 3.25 0 0 1 0-6.5z',
		smaller: LENS,
		bigger: `${LENS}M10.5 7.5v6`
	};
	const ZOOMS = [0.75, 0.875, 1, 1.25, 1.5];
	const sort = $derived<Sort>((settings.sort as Sort) in SORTS ? (settings.sort as Sort) : 'az');
	const reverse = $derived(settings.reverse === true);
	const pills = $derived(settings.view === 'pills');
	/** The view a tap changes to, which its button shows. */
	const other = $derived(pills ? 'list' : 'pills');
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
		const ranked = (f: (typeof all)[number]) => {
			const n = by!(f);
			return Number.isNaN(n) ? -Infinity : n;
		};
		const out = by ? [...all].sort((a, b) => ranked(b) - ranked(a)) : [...all];
		return reverse ? out.reverse() : out;
	});
	const q = $derived((query ?? typed).trim());
	// A length set elsewhere filters nothing where the bar is hidden, and the dur bubble that takes it off with it (da_3lfcvrct).
	const mine = $derived((readonly || query === undefined ? sorted : fieldsTaking(sorted, $lengthAsked)).filter((f) => f.field.toLowerCase().includes(q.toLowerCase())));
	const taken = $derived(new Set(all.map((f) => f.field)));
	const presets = $derived(q ? examples.filter((e) => !taken.has(e.field) && e.field.toLowerCase().includes(q.toLowerCase())) : []);
	/** The field the text names, whatever its case: its own spelling first. */
	const exact = $derived(fieldCalled(all, q)?.field);

	let list = $state<HTMLElement>();
	/** The heights of the list's box and of its fields, which say when its ends move. */
	let boxed = $state(0), long = $state(0);
	let atTop = $state(true), atEnd = $state(true);
	let place: Place = untrack(() => places.get(key ?? '')) ?? { top: 0, y: 0 };
	/** The scroll `restore` set: its own event is no scroll of the reader's. */
	let put = NaN;
	const under = (el: Element) => el.getBoundingClientRect().top - list!.getBoundingClientRect().top;
	function see(): void {
		if (!list) return;
		atTop = list.scrollTop <= 0;
		atEnd = list.scrollTop + list.clientHeight >= list.scrollHeight - 1;
	}
	function scrolled(): void {
		see();
		if (!list?.clientHeight || q || list.scrollTop === put) return;
		put = NaN;
		const row = atTop ? undefined : [...list.querySelectorAll<HTMLElement>('[data-field]')].find((el) => under(el) + el.getBoundingClientRect().height > 0);
		place = { top: list.scrollTop, field: row?.dataset.field, y: row ? under(row) : 0 };
		if (key) places.set(key, place);
	}
	function restore(): void {
		if (!list) return;
		const row = place.field && list.querySelector(`[data-field="${CSS.escape(place.field)}"]`);
		list.scrollTop = row ? list.scrollTop + under(row) - place.y : place.top;
		put = list.scrollTop;
	}
	/** A sheet's list has no height until the sheet is shown, and scrolls nowhere. */
	const drawn = $derived(mine.length > 0 && boxed > 0);
	const scored = $derived(frecency.size > 0);
	// Not on every new order: an entry logged moves its field, never the reader.
	$effect(() => {
		void [sort, reverse, pills, zoom, drawn, scored];
		if (!q) untrack(restore);
	});
	$effect(() => {
		void [boxed, long, zoom, q, presets.length];
		see();
	});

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
	<div class="body">
		<div class="list" bind:this={list} bind:clientHeight={boxed} onscroll={scrolled}>
			{#if q}<h4>your fields · {mine.length} of {all.length}</h4>{/if}
			<div class="entries" class:pills style:zoom bind:offsetHeight={long}>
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
		{#if !(atTop && atEnd)}
			<div class="ends">
				<button type="button" class="command" aria-label="to the top" title="to the top" disabled={atTop} onclick={() => list?.scrollTo(0, 0)}>⤒</button>
				<button type="button" class="command" aria-label="to the bottom" title="to the bottom" disabled={atEnd} onclick={() => list?.scrollTo(0, list.scrollHeight)}>⤓</button>
			</div>
		{/if}
		{#if sorting && !q}
			<div role="menu" aria-label="sort fields">
				{#each Object.entries(SORTS) as [k, label] (k)}
					<button type="button" role="menuitemradio" aria-checked={sort === k} data-sort={k}
						onclick={() => ((sorting = false), onchange?.({ sort: k }))}>{label}</button
					>
				{/each}
			</div>
		{/if}
	</div>
	{#if !q || !readonly}
		<div class="bar">
			{#if !q}
				<button type="button" class="command round" aria-label="sort" title="sort: {SORTS[sort]}" aria-haspopup="menu" aria-expanded={sorting} onclick={() => (sorting = !sorting)}
					>{@render face(DRAWN.sort, sort === 'entries' ? sort : SORTS[sort], 24)}</button
				>
				<button type="button" class="command round" aria-label="reverse" title="reverse" aria-pressed={reverse} onclick={() => onchange?.({ reverse: !reverse })}
					>{@render face(DRAWN.reverse, 'reverse', 24)}</button
				>
				<button type="button" class="command round" aria-label="view" title="show as {other}" aria-pressed={pills} onclick={() => onchange?.({ view: other })}
					>{@render face(pills ? ICONS.list : DRAWN.pills, other, 24)}</button
				>
				{#each ['smaller', 'bigger'] as const as way, i (way)}
					<button type="button" class="command round" aria-label={way} title={way} disabled={zoom === ZOOMS.at(-i)} onclick={() => zoomBy(i ? 1 : -1)}
						>{@render face(DRAWN[way], way, 24)}</button
					>
				{/each}
			{/if}
			{#if !readonly}<button type="button" class="track" use:act={'show'} data-edit={exact} onclick={track}
				>{!q ? '+ new field' : exact ? `Edit ${exact}` : `Track ${q}`}</button
			>{/if}
		</div>
	{/if}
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

	.body {
		position: relative;
		flex: 1 1 0;
		min-block-size: 0;
		display: flex;
	}

	.list {
		flex: 1;
		min-inline-size: 0;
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

	.bar {
		flex: none;
		display: flex;
		flex-wrap: wrap;
		align-items: start;
		gap: 0.25rem;
	}

	/* The commands widget's circles (app.css) at a thumb's size, their drawings at the tab bar's size and weight. */
	.bar .round {
		inline-size: 44px;
		block-size: 44px;
	}

	.bar .round :global(svg) {
		inline-size: 22px;
		block-size: 22px;
		stroke-width: 1.8;
	}

	.bar [aria-label='reverse'][aria-pressed='true'] {
		border-color: var(--accent);
		color: var(--accent);
	}

	[role='menu'] {
		position: absolute;
		inset-block-end: 0;
		inset-inline-start: 0;
		z-index: 1;
		max-block-size: 100%;
		overflow-y: auto;
		display: flex;
		flex-direction: column;
		min-inline-size: 10rem;
		background: var(--raised);
		border: 1px solid var(--rule);
		border-radius: 6px;
	}

	[role='menu'] button {
		flex: none;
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

	.ends {
		position: absolute;
		inset-block-end: 0.4rem;
		inset-inline-end: 0.6rem;
		display: flex;
		flex-direction: column;
		gap: 0.3rem;
	}

	.ends button {
		inline-size: 36px;
		block-size: 36px;
		padding: 0;
		font-size: 1.1rem;
	}

	/* Its ink alone: faded whole, the row under it would show through. */
	.ends button:disabled {
		opacity: 1;
		color: color-mix(in srgb, var(--ink) 35%, var(--ground));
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

	/* As wide as its words where there is room; on a phone beside the five circles, on two lines rather than a row of its own. */
	.track {
		flex: 1 1 4.5rem;
		max-inline-size: max-content;
		margin-inline-start: auto;
		min-block-size: 44px;
		padding-inline: 0.6rem;
		background: var(--track);
		border: none;
		border-radius: 6px;
		color: var(--page);
		font: inherit;
		font-size: 1rem;
		line-height: 1.1;
		cursor: pointer;
	}

	.track:only-child {
		max-inline-size: none;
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
