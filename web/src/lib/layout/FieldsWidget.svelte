<!--
	The fields widget (da_efcuavj2), the Fields destination: the fields list (FieldPicker.svelte, da_lib652vs) in
	its full mode, and a field's row opens its own page (FieldPage.svelte, da_27n2qu6u), the field pill's.
-->
<script lang="ts">
	import { untrack } from 'svelte';
	import { browser } from '$app/env';
	import Pane from '#lib/Pane.svelte';
	import { closePage, openPage } from '#lib/back.ts';
	import { fieldPill, setFieldPill } from '#lib/bar.ts';
	import { recover } from './basics.js';
	import { fields } from './engine.js';
	import FieldPage from './FieldPage.svelte';
	import FieldPicker, { counted, readTallies, type Tallies } from './FieldPicker.svelte';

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
</script>

<Pane title="fields">
	{#if paged}
		{#key paged.field}<FieldPage button={paged} about={counted(tallies, paged.field)} {epoch} onback={() => closePage(() => setFieldPill(null))} />{/key}
	{:else}
		<FieldPicker {epoch} {settings} {onchange} {tallies} onpick={(field, color) => openPage(field, () => setFieldPill(field, color))} />
	{/if}
</Pane>
