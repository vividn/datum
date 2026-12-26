<!--
	One of a field's sections, Appearance (`basics`), Data or Aliases, opened from its page IN the
	fields widget, in the page's place (da_pdggtk45). vividn, 2026-12-19: «let's embed the appearance/placement
	widget directly inside the fields tab when you click on appearance? rather than going to the setup tab … put
	each of the sections inside of the fields widget». FieldForm.svelte draws it, its
	edits saved as the basics' are (./basics.ts): held, and written as ONE `setup F` naming what changed when the
	section is left. At its foot, the versions of the spec that are its own (FieldVersions.svelte).
-->
<script lang="ts">
	import FieldForm from '#lib/FieldForm.svelte';
	import { setFieldPill } from '#lib/bar.ts';
	import { specShowArgv } from '#lib/calls.ts';
	import type { FieldButton } from '#lib/fields.ts';
	import { run, type RunResult } from '#lib/run.ts';
	import { draftSpec, verbOfKind, type Save, type Spec } from '#lib/track.ts';
	import { flush, heldEdit, hold, saveOnLeaving } from './basics.js';
	import { fields, press } from './engine.js';
	import FieldVersions from './FieldVersions.svelte';

	let { button, tab, epoch }: { button: FieldButton; tab: 'basics' | 'data' | 'aliases'; epoch: number } = $props();

	let spec: Spec | null = $state.raw(null);
	/** Bumped by every read, so the form is drawn afresh from it. */
	let read = $state(0);
	/** The form's edits; undefined until it has drawn. */
	let pending: Save | null | undefined = $state.raw();

	async function load(): Promise<void> {
		const shown = await run(specShowArgv(button.field));
		let next: Spec | null = null;
		try {
			next = shown.code === 0 ? JSON.parse(shown.stdout) : null;
		} catch {
			// None: as a field with no spec, whose first edit sets one up.
		}
		const verb = verbOfKind(button.shape.kind)?.verb ?? 'occur';
		spec = next ?? draftSpec(button.field, { verb, color: '', description: '', states: [] });
		read++;
	}
	void load();

	$effect(() => {
		if (pending !== undefined) hold(button.field, pending);
	});
	saveOnLeaving();

	/** A write on the saved spec (a state renamed, archived, brought back): the edits held written first, then the spec read again. */
	async function write(argv: string[]): Promise<RunResult> {
		await flush();
		const result = await press(argv);
		if (result.code === 0) await load();
		return result;
	}

</script>

<div class="section" data-section={tab}>
	{#key read}
		{#if spec}
			<FieldForm
				{spec}
				edit={heldEdit(button.field)?.edit}
				{tab}
				bind:pending
				onact={write}
				onopen={(f) => f && setFieldPill(f, $fields.find((b) => b.field === f)?.color)}
			/>
		{/if}
	{/key}
	<FieldVersions field={button.field} page={tab === 'basics' ? 'appearance' : tab} {epoch} held={!!pending} reload={load} />
</div>

<style>
	.section {
		display: flex;
		flex-direction: column;
		gap: 0.5rem;
	}
</style>
