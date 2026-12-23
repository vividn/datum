<!--
	A field's basics (da_b6sqpx7k), what the symbol's square on its page (FieldPage.svelte) opens, in the page's
	place in the fields widget (da_pdggtk45, vividn, 2026-12-19: «it completely covers everything (including header
	bar, and bottom tabs) it should just be embedded inside the fields widget»). vividn, 2026-12-16: «put the symbol inside of a bigger square that is obviously tappable. That expands
	the header to fill the screen, and you can rename the field, change the symbol, color, and description. Since
	rename is an expensive operation, maybe we put an extra "rename" button at this stage, before the field name is
	editable», and of the kind: «This should also be changeable in this basics menu».

	Nothing here has a save: every edit is the spec whole, held and written as ONE `setup F
	--from-json` when the edits go quiet or the view is left (./basics.ts). The kind is buttons,
	each saying what it is (#lib/Kinds.svelte): «the full type buttons there with the brief description of each
	inside the button».

	At its foot, whether the field is TRACKED, IGNORED or FINISHED and the button that changes it at once (a finish
	ends a field for good, da-5n7zh), and the walk along its setup's saved history (da-hda4j; vividn, 2026-10-26:
	«clicking revert goes back to the unsaved settings, or if already at a save checkpoint undoes the spec to the
	previous save … whole saved history»): Revert drops the edits not yet written, or with none steps the spec back a
	version, `revert SPEC --to-version N`; Redo steps forward again, up to where the walk began. A save ends it.

	With a `draft`, its name or all that was filled in, and no `button` it is a field not made yet (da_pv312ken; vividn, 2026-12-22: «route this "setup"
	button to the basics tab of the not yet existing field, where you can choose the color etc. to create the field,
	the user selects the kind, which creates the field and dumps you to the main view for that field»): its name is a
	box, no kind is chosen, nothing is held, and the kind chosen makes it, whole, in ONE `setup F --from-json --track`.
-->
<script lang="ts">
	import { onDestroy, untrack } from 'svelte';
	import { act } from '#lib/act.ts';
	import { fieldInk, ICON } from '#lib/ansi.ts';
	import { ignoreArgv, revertToVersionArgv, specHistoryArgv, specShowArgv, trackArgv, type SpecVersion } from '#lib/calls.ts';
	import { confirm } from '#lib/confirm.ts';
	import { fieldCalled, fieldNameHint } from '#lib/fieldName.ts';
	import { defaultColor, type FieldButton } from '#lib/fields.ts';
	import { answerField, newField, openMade, type Draft } from '#lib/fieldWidget.ts';
	import Glyph from '#lib/Glyph.svelte';
	import { openDoc } from '#lib/help.ts';
	import Kinds from '#lib/Kinds.svelte';
	import NameHint from '#lib/NameHint.svelte';
	import { run } from '#lib/run.ts';
	import Swatch from '#lib/Swatch.svelte';
	import { shellJoin } from '#lib/shellSplit.ts';
	import { owe } from '#lib/tour.ts';
	import { declareArgv, draftSpec, editedSpec, formOf, specArgv, VERBS, verbOfKind, type Spec, type Verb } from '#lib/track.ts';
	import { flush, hold, renameField } from './basics.js';
	import { fields, press } from './engine.js';

	let { button, draft = '' }: { button?: FieldButton; draft?: string | Draft } = $props();
	const begun: Partial<Draft> = untrack(() => (typeof draft === 'string' ? { field: draft } : draft));

	/** The field, or the name one not made yet is to have. */
	let field = $state(untrack(() => button?.field ?? begun.field ?? ''));
	const auto = $derived(defaultColor(field.trim()));
	/** The spec the edits are laid over. */
	let base: Spec | null = $state.raw(null);
	let color = $state(begun.color ?? '');
	let symbol = $state(begun.symbol ?? '');
	let icon = $state(begun.icon ?? '');
	let description = $state(begun.description ?? '');
	let verb: Verb | null = $state(untrack(() => button && (verbOfKind(button.shape.kind)?.verb ?? 'occur')) ?? null);
	/** What is picked, or, for one stored as an ANSI number, what the CLI resolved it to. */
	const tint = $derived(color.startsWith('#') ? color : ((color && button?.color) || auto));
	const ink = $derived(fieldInk(tint, ICON));
	const kind = $derived(VERBS.find((v) => v.verb === verb));

	type Edits = Parameters<typeof editedSpec>[1];
	const written = (spec: Spec, edits: Partial<Edits> = {}) => specArgv(editedSpec(spec, { ...formOf(spec), ...edits }));
	const argv = $derived(button && base && verb ? written(base, { verb, color, symbol, icon, description }) : null);
	/** The spec as read or last written, as the line that writes it: what an edit differs from. */
	let saved = $state('');
	const dirty = $derived(argv !== null && JSON.stringify(argv) !== saved);

	/** The spec's walk along its history: its entry, the version the walk began at, and the one it is at. */
	let walk: { hid: string; top: number; at: number } | null = $state.raw(null);
	async function versions(): Promise<void> {
		const r = await run(specHistoryArgv(field));
		try {
			const [newest]: SpecVersion[] = r.code === 0 ? JSON.parse(r.stdout) : [];
			walk = newest ? { hid: newest.hid, top: newest.version, at: newest.version } : null;
		} catch {
			walk = null;
		}
	}

	async function load(): Promise<void> {
		const r = await run(specShowArgv(field));
		let spec: Spec | null = null;
		try {
			spec = r.code === 0 ? JSON.parse(r.stdout) : null;
		} catch {
			// None: as a field with no spec.
		}
		// A field logged with no setup has no spec: its first edit sets one up.
		const b = spec ?? draftSpec(field, { verb: verb ?? 'occur', color: '', description: '', states: [] });
		[color, symbol, icon, description, verb] = [b.color ?? '', b.symbol ?? '', b.icon ?? '', b.description ?? '', b.verb];
		saved = JSON.stringify(written(b));
		base = b;
	}
	if (untrack(() => button)) {
		void load();
		void versions();
	}

	let holding = false;
	$effect(() => {
		const line = argv;
		if (dirty) {
			holding = true;
			hold(line, () => {
				saved = JSON.stringify(line);
				void versions();
			});
		} else if (holding) {
			// Written, or taken back by hand: nothing to write.
			holding = false;
			hold(null);
		}
	});
	onDestroy(() => void flush());

	/** Revert: the edits dropped, or with none, the spec a version back. */
	function revert(): void {
		if (dirty) {
			hold(null);
			void load();
		} else if (walk) void step(walk.at - 1);
	}
	/** The spec put back as version `at` of its history, the walk at it; refused (the bar says why), the walk begun again. */
	async function step(at: number): Promise<void> {
		const from = walk!;
		const { code } = await press(revertToVersionArgv(from.hid, at));
		if (code === 0) walk = { ...from, at };
		else void versions();
		await load();
	}

	// ---- a field not made yet ----
	/** The field there is by the name typed, which a kind chosen here would write over. */
	const there = $derived(button ? undefined : fieldCalled($fields, field.trim()));
	let making = $state(false);
	const usable = $derived(!!button || (field.trim() !== '' && !there && !making && fieldNameHint(field.trim()) === null));
	async function make(verb: Verb): Promise<void> {
		const made = field.trim();
		const first = $fields.every((f) => f.ignored);
		making = true;
		const result = await press(declareArgv(made, { verb, color, symbol, icon, description, states: [] }));
		if (result.code !== 0) return void (making = false);
		answerField(result);
		await openMade(made);
		if (first) owe(made);
	}

	/** The docs on the kinds, whose ‹ comes back here: in a desktop's modal they take this one's place, so a draft is put back. */
	function explain(): void {
		const kept: Draft = { field, color, symbol, icon, description };
		void openDoc('basics.md', 'kinds-of-data', field.trim() || 'new field', button ? undefined : () => newField.set(kept));
	}

	/** Another kind, once the person has read what it does to the entries there are. */
	async function become(v: (typeof VERBS)[number]): Promise<void> {
		if (!button) return make(v.verb);
		if (v.verb === verb) return;
		const said = `Make ${field} ${v.label}? The entries already logged keep their own kind; what is logged from now on is ${v.label}.`;
		if (await confirm(said, 'change kind')) verb = v.verb;
	}
</script>

<div class="basics" role="region" aria-label="{field}'s basics" data-basics={field}>
	<div class="in">
		<header>
			<span class="square" style:--c={tint} style:--ink-c={ink}>{symbol || kind?.glyph}</span>
			<div class="named">
				{#if button}
					<h2 data-name style:--n={[...field].length}>{field}</h2>
				{:else}
					<input class="field" bind:value={field} aria-label="field name" placeholder="field name" spellcheck="false" autocapitalize="none" autocomplete="off" autocorrect="off" enterkeyhint="done" onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} />
				{/if}
				<span class="kind">{#if kind}<span class="glyph" style:color={ink}>{kind.glyph}</span>{kind.label}{:else}not set up yet{/if}</span>
			</div>
			{#if button}<button type="button" class="rename" use:act={'open'} aria-haspopup="dialog" onclick={() => renameField(field)}>rename</button>{/if}
		</header>
		{#if !button}
			<NameHint bind:name={field} />
			{#if there && !making}<p class="quiet" data-there>{there.field} is a field already: choose another name.</p>{/if}
		{/if}
		{#if base || !button}
			<div class="row">
				<span class="label">color</span>
				<Swatch bind:value={color} fallback={auto} label="the field's color" />
				<span class="label near">symbol</span>
				<Glyph bind:value={symbol} bind:icon color={color || auto} label="the field's symbol" />
			</div>
			<label class="row">
				<span class="label">description</span>
				<input class="description" bind:value={description} enterkeyhint="done" onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} />
			</label>
			<div class="row kinds">
				<span>kind</span>
				<button type="button" class="what" use:act={'open'} aria-label="what the kinds are" onclick={explain}
					><span class="mark">?</span></button
				>
			</div>
			{#if !button}<p class="quiet">Choosing one sets the field up. Until then nothing is saved.</p>{/if}
			<Kinds {verb} {ink} disabled={!usable} onpick={become} />
			{#if button}
				{@const off = !!button.ignored}
				{@const tracking = (off ? trackArgv : ignoreArgv)([field])}
				<div class="foot" data-status={button.finished ? 'finished' : off ? 'ignored' : 'tracked'}>
					<span class="word">{button.finished ? 'FINISHED' : off ? 'IGNORED' : 'TRACKED'}</span>
					{#if !button.finished}
						<button type="button" data-tracking use:act={'run'} title={shellJoin(tracking)} onclick={() => press(tracking)}>{off ? 'start tracking' : 'stop tracking'}</button>
					{/if}
					<span class="walk">
						<button
							type="button"
							data-walk="revert"
							use:act={'run'}
							disabled={!dirty && !(walk && walk.at > 1)}
							title={dirty ? 'drop the edits not saved yet' : 'the version before this one'}
							onclick={revert}>revert</button
						>
						<button type="button" data-walk="redo" use:act={'run'} disabled={dirty || !walk || walk.at >= walk.top} title="the version after this one" onclick={() => step(walk!.at + 1)}>redo</button>
					</span>
				</div>
			{/if}
		{/if}
	</div>
</div>

<style>
	.basics {
		color: var(--ink);
		font-size: 0.9rem;
	}

	.in {
		display: flex;
		flex-direction: column;
		gap: 1rem;
		max-inline-size: 40rem;
		margin-inline: auto;
	}

	button {
		font: inherit;
		color: var(--ink-bright);
		cursor: pointer;
	}

	header {
		display: flex;
		align-items: center;
		gap: 1rem;
	}

	.square {
		display: grid;
		place-items: center;
		flex: none;
		inline-size: 5rem;
		block-size: 5rem;
		border: 2px solid var(--ink-c);
		border-radius: 12px;
		background: color-mix(in srgb, var(--c) 18%, var(--raised));
		color: var(--ink-c);
		font-size: 2.6rem;
	}

	.named {
		display: flex;
		flex-direction: column;
		gap: 0.25rem;
		flex: 1;
		min-inline-size: 0;
		container-type: inline-size;
	}

	/* As large as its `--n` characters fit on one line, monospace's 0.6em each and a little over, to a floor of 70%. */
	h2 {
		margin: 0;
		font-size: clamp(1.26rem, 100cqi / (var(--n) * 0.61), 1.8rem);
		color: var(--ink-bright);
		overflow-wrap: anywhere;
	}

	.kind {
		display: flex;
		align-items: center;
		gap: 0.4rem;
		font-size: 1rem;
		letter-spacing: 0.06em;
		color: var(--ink);
	}

	.rename,
	.foot button {
		min-block-size: 44px;
		background: var(--raised);
		border: 1px solid var(--rule);
		border-radius: 6px;
		padding: 0.2rem 0.8rem;
	}

	.row {
		display: flex;
		align-items: center;
		gap: 0.75rem;
	}

	.label,
	.kinds {
		flex: none;
		color: var(--muted);
		font-size: 0.8rem;
		letter-spacing: 0.06em;
	}

	.label {
		inline-size: 6.5rem;
	}

	.label.near {
		inline-size: auto;
		margin-inline-start: 1rem;
	}

	.foot {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.5rem 0.75rem;
		border-block-start: 1px solid var(--rule);
		padding-block-start: 0.75rem;
	}

	.word {
		color: var(--ink-bright);
		font-size: 0.8rem;
		letter-spacing: 0.06em;
	}

	.walk {
		display: flex;
		gap: 0.5rem;
		margin-inline-start: auto;
	}

	.foot button:disabled {
		opacity: 0.4;
		cursor: default;
	}

	/* A fingertip round a small mark, taking no more of the page than the mark. */
	.what {
		display: flex;
		align-items: center;
		min-block-size: 44px;
		min-inline-size: 44px;
		margin: -0.6rem -0.5rem;
		padding: 0 0.5rem;
		background: none;
		border: none;
		color: var(--ink);
	}

	.what .mark {
		display: grid;
		place-items: center;
		inline-size: 1.6rem;
		block-size: 1.6rem;
		border: 1px solid var(--rule);
		border-radius: 50%;
		background: var(--raised);
		color: var(--ink-bright);
	}

	.field,
	.description {
		flex: 1;
		min-inline-size: 0;
		min-block-size: 40px;
		background: var(--raised);
		border: 1px solid var(--rule);
		border-radius: 6px;
		padding: 0.25rem 0.5rem;
		color: var(--ink-bright);
		font: inherit;
	}

	.field {
		inline-size: 100%;
		box-sizing: border-box;
		font-size: 1.3rem;
	}

	.quiet {
		margin: 0;
		color: var(--quiet);
		font-size: 0.75rem;
	}
</style>
