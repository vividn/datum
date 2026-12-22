<!--
	The fields widget (da_efcuavj2), the Fields destination: the fields list (FieldPicker.svelte, da_lib652vs) in
	its full mode, and a field's row opens its own page (FieldPage.svelte, da_27n2qu6u), the field pill's. The setup
	form (FieldSetup.svelte) takes the place of either while it is shown (`setupShown`, da_zv4oi7r4): «+ new field»
	and every other door to setup (`openField`) open it here, and its ‹ goes back to what it covered.
-->
<script lang="ts">
	import { getContext, untrack } from 'svelte';
	import { get, readable, type Readable } from 'svelte/store';
	import { browser } from '$app/env';
	import Pane from '#lib/Pane.svelte';
	import { closePage, openPage } from '#lib/back.ts';
	import { act } from '#lib/act.ts';
	import { fieldPill, role, setFieldPill, text } from '#lib/bar.ts';
	import { setupShown } from '#lib/fieldWidget.ts';
	import { recover } from './basics.js';
	import { fields, unrenamed } from './engine.js';
	import FieldPage from './FieldPage.svelte';
	import FieldPicker, { counted, readTallies, type Tallies } from './FieldPicker.svelte';
	import FieldSetup from './FieldSetup.svelte';
	import RenameUndo from './RenameUndo.svelte';

	let {
		epoch = 0,
		settings = {},
		onchange
	}: { epoch?: number; settings?: Record<string, unknown>; onchange?: (moved: Record<string, unknown>) => void } = $props();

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

	// The list takes the input bar as its filter while it is on screen (da_8yxtotzd): what is typed there narrows it,
	// and Enter is the list's button, so nothing is logged. Given back, the bar is the command line, emptied.
	const onScreen = getContext<Readable<boolean> | undefined>('tab-shown') ?? readable(true);
	let picker: { enter: () => void } | undefined = $state();
	const filtering = $derived($onScreen && !$setupShown && !paged);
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
	{#if $setupShown}
		<div class="setup">
			<button type="button" class="back" use:act={'show'} data-back-from-setup onclick={() => ($setupShown = false)}>‹ {$fieldPill ?? 'Fields'}</button>
			{#key $unrenamed}<FieldSetup />{/key}
		</div>
	{:else if paged}
		{#key paged.field}<FieldPage button={paged} about={counted(tallies, paged.field)} {epoch} onback={() => closePage(() => setFieldPill(null))} />{/key}
	{:else}
		<FieldPicker bind:this={picker} query={filtering ? $text : ''} {epoch} {settings} {onchange} {tallies} onpick={(field, color) => openPage(field, () => setFieldPill(field, color))} />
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
