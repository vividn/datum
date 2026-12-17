<!--
	The fields widget (da_efcuavj2), the Fields destination: every field, alphabetical, each its color
	dot, its name and «kind · N entries · last entry», over one big button and a line that filters.
	vividn, 2026-12-11: «list all the fields in alphabetical order … ghost text says: "or type what you
	want to track" / this filters the list of existing fields, and turns the "track something new" button
	into "track sleep" … if what you typed is exactly one of your fields, the button just says "edit
	<fieldname>"», and 2026-12-14: «move the "track something new" and related buttons to the bottom … if
	a prebuilt thing exists while you're searching, we can show that in the list too. Under presets
	header».

	The line runs nothing: it narrows the list, and Enter presses the button. A field's row opens its own
	page (FieldPage.svelte, da_27n2qu6u); every other door is the setup widget's (`openField`): none
	chosen, a name typed for manual setup, an exact name, or a preset's preview (`previewed`). Nothing guesses a kind: vividn, «I wouldn't let the first log decide».
-->
<script lang="ts">
	import { untrack } from 'svelte';
	import { browser } from '$app/env';
	import Pane from '#lib/Pane.svelte';
	import { act } from '#lib/act.ts';
	import { ago } from '#lib/backups.ts';
	import { tallyArgv, type Reads } from '#lib/calls.ts';
	import { closePage, fieldPage, openPage } from '#lib/back.ts';
	import { openField, previewed } from '#lib/fieldWidget.ts';
	import { run } from '#lib/run.ts';
	import { VERBS, verbOfKind, type Example } from '#lib/track.ts';
	import { recover } from './basics.js';
	import { fields } from './engine.js';
	import FieldPage from './FieldPage.svelte';
	import { read } from './SetupHome.svelte';

	let { epoch = 0 }: { epoch?: number } = $props();

	// A field's basics a load before this held and never wrote (./basics.ts), written now.
	if (browser) recover();

	let typed = $state('');
	/** The field whose own page is open (FieldPage.svelte, da_27n2qu6u), or none: the list. A back's, as its pill is (da_ui2o5pfc). */
	const paged = $derived($fieldPage === null ? undefined : $fields.find((f) => f.field === $fieldPage));
	// Its field gone (deleted, renamed), the list again, so a field of that name made later does not reopen it.
	$effect(() => {
		if ($fieldPage !== null && !paged && $fields.length) $fieldPage = null;
	});
	let tallies = $state.raw(new Map<string, Reads['tallyArgv'][number]>());
	let examples = $state.raw<Example[]>([]);
	read().then((p) => (examples = p?.examples ?? []));
	$effect.pre(() => {
		void epoch;
		if (browser) untrack(tally);
	});
	async function tally(): Promise<void> {
		const r = await run(tallyArgv());
		if (r.code === 0) tallies = new Map((JSON.parse(r.stdout) as Reads['tallyArgv']).map((t) => [t.key, t]));
	}

	const all = $derived([...$fields].sort((a, b) => a.field.localeCompare(b.field)));
	const q = $derived(typed.trim());
	const mine = $derived(all.filter((f) => f.field.toLowerCase().includes(q.toLowerCase())));
	const taken = $derived(new Set(all.map((f) => f.field)));
	const presets = $derived(q ? examples.filter((e) => !taken.has(e.field) && e.field.toLowerCase().includes(q.toLowerCase())) : []);
	/** The field the text names, whatever its case: its own spelling first. */
	const exact = $derived(taken.has(q) ? q : all.find((f) => f.field.toLowerCase() === q.toLowerCase())?.field);

	/** «12 entries · 3 h ago», or nothing until the tally has read the field. */
	function counted(field: string): string {
		const t = tallies.get(field);
		const at = Date.parse(t?.last ?? '');
		const last = Number.isNaN(at) ? '' : ` · ${ago(Math.max(0, (Date.now() - at) / 1000))} ago`;
		return t ? `${t.count} ${t.count === 1 ? 'entry' : 'entries'}${last}` : '';
	}
	/** «ON/OFF · 12 entries · 3 h ago»: the kind alone until the tally has read the field. */
	const about = (field: string, kind: string) => [verbOfKind(kind)?.label ?? kind, counted(field)].filter(Boolean).join(' · ');
	const verbOf = (e: Example) => VERBS.find((v) => v.verb === e.kind) ?? VERBS[0];

	function track(): void {
		$previewed = null;
		void openField(exact ?? q);
	}
	function preset(e: Example): void {
		$previewed = e.field;
		void openField();
	}
</script>

<Pane title="fields">
	{#if paged}
		{#key paged.field}<FieldPage button={paged} about={counted(paged.field)} {epoch} onback={closePage} />{/key}
	{:else}
		<div class="fields">
			<div class="list">
				{#if q}<h4>your fields · {mine.length} of {all.length}</h4>{/if}
				{#each mine as f (f.field)}
					<button type="button" class="row" use:act={'show'} data-field={f.field} onclick={() => openPage(f.field)}>
						<span class="dot glyph" style:color={f.color}>{f.glyph}</span>
						<span><span class="name">{f.field}</span><span class="about">{about(f.field, f.shape.kind)}</span></span>
					</button>
				{/each}
				{#if presets.length}
					<h4>presets · {presets.length}</h4>
					{#each presets as e (e.field)}
						<button type="button" class="row" use:act={'open'} data-preset={e.field} onclick={() => preset(e)}>
							<span class="dot glyph" style:color={e.color}>{e.symbol}</span>
							<span><span class="name">{e.field}</span><span class="about">{verbOf(e).label} · {e.shows}</span></span>
						</button>
					{/each}
				{/if}
			</div>
			<button type="button" class="track" use:act={'open'} data-edit={exact} onclick={track}
				>{!q ? 'Track something new' : exact ? `Edit ${exact}` : `Track ${q}`}</button
			>
			<input
				class="filter"
				type="search"
				placeholder="or type what you want to track"
				aria-label="filter fields"
				bind:value={typed}
				onkeydown={(e) => e.key === 'Enter' && track()}
			/>
		</div>
	{/if}
</Pane>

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
