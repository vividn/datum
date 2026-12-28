<!--
	The fields widget (da_efcuavj2), the Fields destination: the fields list (FieldPicker.svelte, da_lib652vs) in
	its full mode, and a field's row opens its own page (FieldPage.svelte, da_27n2qu6u), the field pill's. The presets
	over manual setup (SetupHome.svelte), or a new field's Basics (FieldBasics.svelte), take the list's place while
	`newField` holds one (da_pv312ken): «+ new field» and every other door (`openField`) open them here.
-->
<script lang="ts">
	import { getContext, untrack } from 'svelte';
	import { get, readable, type Readable } from 'svelte/store';
	import { browser } from '$app/env';
	import Pane from '#lib/Pane.svelte';
	import { closePage, openPage } from '#lib/back.ts';
	import { act } from '#lib/act.ts';
	import { fieldPill, role, setFieldPill, text } from '#lib/bar.ts';
	import { newField } from '#lib/fieldWidget.ts';
	import { recover } from './basics.js';
	import { layout } from './current.js';
	import { fields } from './engine.js';
	import FieldBasics from './FieldBasics.svelte';
	import FieldPage from './FieldPage.svelte';
	import FieldPicker, { counted, readTallies, type Tallies } from './FieldPicker.svelte';
	import RenameUndo from './RenameUndo.svelte';
	import SetupHome from './SetupHome.svelte';

	let {
		// In a desktop's modal (PlaceModal.svelte) it is handed none.
		key = 'modal',
		epoch = 0,
		settings = {},
		onchange
	}: { key?: string; epoch?: number; settings?: Record<string, unknown>; onchange?: (moved: Record<string, unknown>) => void } = $props();

	// A field's basics a load before this held and never wrote (./basics.ts), written now.
	if (browser) recover();

	/** The field whose own page is open (FieldPage.svelte, da_27n2qu6u): the field pill's, wherever it was set, or none: the list (da_69ufnlrt). */
	// Read here, the list's and its page's both.
	let tallies = $state.raw<Tallies>(new Map());
	$effect.pre(() => {
		void epoch;
		if (browser) untrack(() => readTallies().then((t) => t && (tallies = t)));
	});
	const paged = $derived($fieldPill === null ? undefined : $fields.find((f) => f.field === $fieldPill));

	// The list has a filter line of its own, but on a tab whose «Input bar» is on takes the bar as its filter while it is
	// on screen (da_8yxtotzd): what is typed there narrows it, and Enter is the list's button, so nothing is logged. Given
	// back, the bar is the command line, emptied.
	const onScreen = getContext<Readable<boolean> | undefined>('tab-shown') ?? readable(true);
	/** The tab in front has no bar, as last seen on screen, so a swipe away changes nothing. */
	let barless = $state(true);
	$effect.pre(() => {
		if ($onScreen) barless = $layout.root.tabs[$layout.root.active]?.input === false;
	});
	let picker: { enter: () => void } | undefined = $state();
	// A field pilled is its page (da_69ufnlrt), whatever stood there.
	$effect.pre(() => {
		if ($fieldPill !== null) $newField = null;
	});
	const filtering = $derived($onScreen && !barless && $newField === null && !paged);
	$effect(() => {
		if (!filtering) return;
		const mine = { placeholder: 'filter fields, or type what you want to track', enter: () => picker?.enter() };
		role.set(mine);
		return () => {
			if (get(role) === mine) (role.set(null), text.set(''));
		};
	});
</script>

<Pane title="fields">
	<RenameUndo />
	{#if $newField !== null}
		<div class="setup">
			<button type="button" class="back" use:act={'show'} data-back-from-setup onclick={() => ($newField = null)}>‹ Fields</button>
			{#if $newField}{#key $newField}<FieldBasics draft={$newField} />{/key}{:else}<SetupHome />{/if}
		</div>
	{:else if paged}
		{#key paged.field}<FieldPage button={paged} about={counted(tallies, paged.field)} {epoch} onback={() => closePage(() => setFieldPill(null))} />{/key}
	{:else}
		<FieldPicker bind:this={picker} {key} query={barless ? undefined : filtering ? $text : ''} {epoch} {settings} {onchange} {tallies} onpick={(field, color) => openPage(field, () => setFieldPill(field, color))} />
	{/if}
</Pane>

<style>
	.setup {
		display: flex;
		flex-direction: column;
		gap: 0.25rem;
		block-size: 100%;
	}

	.back {
		align-self: start;
		background: none;
		border: none;
		padding: 0.25rem 0;
		color: var(--accent);
		font: inherit;
		font-size: 0.85rem;
		cursor: pointer;
	}
</style>
