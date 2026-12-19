<!--
	One of a field's sections, Appearance (the setup form's basics), Data or Aliases, opened from its page IN the
	fields widget, in the page's place (da_pdggtk45). vividn, 2026-12-19: «let's embed the appearance/placement
	widget directly inside the fields tab when you click on appearance? rather than going to the setup tab … put
	each of the sections inside of the fields widget». The setup form's own tab (FieldForm.svelte's `only`), its
	edits saved as the basics' are (./basics.ts): the whole spec held, written as ONE `setup F --from-json` when
	they go quiet or the section is left.
-->
<script lang="ts">
	import { onDestroy } from 'svelte';
	import FieldForm from '#lib/FieldForm.svelte';
	import { setFieldPill } from '#lib/bar.ts';
	import { specShowArgv } from '#lib/calls.ts';
	import type { FieldButton } from '#lib/fields.ts';
	import { run, type RunResult } from '#lib/run.ts';
	import { draftSpec, VERBS, type Save, type Spec } from '#lib/track.ts';
	import { flush, hold } from './basics.js';
	import { fields, press } from './engine.js';

	let { button, tab }: { button: FieldButton; tab: 'basics' | 'data' | 'aliases' } = $props();

	let spec: Spec | null = $state.raw(null);
	/** Bumped by every read, so the form is drawn afresh from it. */
	let read = $state(0);
	let pending: Save | null = $state.raw(null);

	async function load(): Promise<void> {
		const shown = await run(specShowArgv(button.field));
		let next: Spec | null = null;
		try {
			next = shown.code === 0 ? JSON.parse(shown.stdout) : null;
		} catch {
			// None: as a field with no spec, whose first edit sets one up.
		}
		const verb = VERBS.find((v) => v.what === button.shape.kind)?.verb ?? 'occur';
		spec = next ?? draftSpec(button.field, { verb, color: '', description: '', states: [] });
		read++;
	}
	void load();

	$effect(() => void (pending && hold(pending.argv)));
	onDestroy(() => void flush());

	/** A write on the saved spec (a state renamed, archived, brought back): the edits held written first, then the spec read again. */
	async function write(argv: string[]): Promise<RunResult> {
		await flush();
		const result = await press(argv);
		if (result.code === 0) await load();
		return result;
	}

	const nothing = () => {};
</script>

<div class="section" data-section={tab}>
	{#key read}
		{#if spec}
			<FieldForm
				field={button.field}
				{spec}
				fields={$fields}
				only={tab}
				bind:pending
				onclose={nothing}
				onrun={nothing}
				onrevert={nothing}
				onredo={nothing}
				onact={write}
				onopen={(f) => f && setFieldPill(f, $fields.find((b) => b.field === f)?.color)}
			/>
			<p class="saved">Saved as you go.</p>
		{/if}
	{/key}
</div>

<style>
	.section {
		display: flex;
		flex-direction: column;
		gap: 0.5rem;
	}

	.saved {
		margin: 0;
		color: var(--quiet);
		font-size: 0.75rem;
	}
</style>
