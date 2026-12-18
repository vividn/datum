<!--
	A field's basics (da_b6sqpx7k), what the symbol's square on its page (FieldPage.svelte) opens, filling the
	screen. vividn, 2026-12-16: «put the symbol inside of a bigger square that is obviously tappable. That expands
	the header to fill the screen, and you can rename the field, change the symbol, color, and description. Since
	rename is an expensive operation, maybe we put an extra "rename" button at this stage, before the field name is
	editable», and of the kind: «This should also be changeable in this basics menu».

	The color and symbol are the setup form's own popups (Swatch, Glyph), the rename the setup widget's
	(`renameField`). Nothing here has a save: every edit is the spec whole, held and written as ONE `setup F
	--from-json` when the edits go quiet or the view is left (./basics.ts). A `<dialog>`, so the browser's back
	closes it, as any modal's (#lib/back.ts).
-->
<script lang="ts">
	import { onDestroy, untrack } from 'svelte';
	import { act } from '#lib/act.ts';
	import { settled, stepped } from '#lib/back.ts';
	import { setFieldPill } from '#lib/bar.ts';
	import { specShowArgv } from '#lib/calls.ts';
	import { confirm } from '#lib/confirm.ts';
	import { defaultColor, type FieldButton } from '#lib/fields.ts';
	import Glyph from '#lib/Glyph.svelte';
	import { run } from '#lib/run.ts';
	import Swatch from '#lib/Swatch.svelte';
	import { draftSpec, editedSpec, formOf, specArgv, VERBS, type Spec, type Verb } from '#lib/track.ts';
	import { flush, hold, renameField } from './basics.js';

	let { button, onclose }: { button: FieldButton; onclose: () => void } = $props();

	const field = untrack(() => button.field);
	const auto = defaultColor(field);
	let base: Spec | null = $state.raw(null);
	let color = $state('');
	let symbol = $state('');
	let icon = $state('');
	let description = $state('');
	let verb: Verb = $state(VERBS.find((v) => v.what === untrack(() => button.shape.kind))?.verb ?? 'occur');
	const kind = $derived(VERBS.find((v) => v.verb === verb) ?? VERBS[0]);

	// A field logged with no setup has no spec: its first edit sets one up.
	void run(specShowArgv(field)).then((r) => {
		let spec: Spec | null = null;
		try {
			spec = r.code === 0 ? JSON.parse(r.stdout) : null;
		} catch {
			// None: as a field with no spec.
		}
		const b = spec ?? draftSpec(field, { verb, color: '', description: '', states: [] });
		[color, symbol, icon, description, verb] = [b.color ?? '', b.symbol ?? '', b.icon ?? '', b.description ?? '', b.verb];
		base = b;
	});

	const argv = $derived(base ? specArgv(editedSpec(base, { ...formOf(base), verb, color, symbol, icon, description })) : null);
	let read = false;
	$effect(() => {
		const a = argv;
		if (!a) return;
		// The first is the spec as read, no edit.
		if (read) hold(a);
		read = true;
	});
	onDestroy(() => void flush());

	let dialog: HTMLDialogElement | undefined = $state();
	const close = () => dialog?.close();

	/** Another kind, once the person has read what it does to the entries there are. */
	async function become(v: (typeof VERBS)[number]): Promise<void> {
		if (v.verb === verb) return;
		const said = `Make ${field} a ${v.label}? The entries already logged keep their own kind; what is logged from now on is a ${v.what}.`;
		if (await confirm(said, 'change kind')) verb = v.verb;
	}

	async function rename(): Promise<void> {
		// Read now: the rename takes the old name's page, and this with it, before it is done.
		const tint = button.color;
		const to = await renameField(field);
		if (to === null) return;
		// The rename's dialogs' backs landed first: a close racing them steps back past the field's page.
		await settled();
		close();
		await settled();
		// The pill is the Fields page (da_69ufnlrt): on the new name.
		setFieldPill(to, tint);
	}
</script>

<dialog
	class="basics"
	aria-label="{field}'s basics"
	data-basics={field}
	bind:this={dialog}
	{@attach (d: HTMLDialogElement) => (d.showModal(), stepped(d))}
	onclose={() => void flush().then(onclose)}
>
	<div class="in">
		<button type="button" class="close" aria-label="close" onclick={close}>×</button>
		<header>
			<span class="square" style:--c={color || auto}>{symbol || kind.glyph}</span>
			<div class="named">
				<h2 data-name>{field}</h2>
				<span class="kind"><span class="glyph">{kind.glyph}</span>{kind.label}</span>
			</div>
			<button type="button" class="rename" use:act={'open'} aria-haspopup="dialog" onclick={rename}>rename</button>
		</header>
		{#if base}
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
			<span class="label">kind</span>
			<div class="kinds" role="radiogroup" aria-label="kind">
				{#each VERBS as v (v.verb)}
					<button type="button" role="radio" aria-checked={verb === v.verb} data-verb={v.verb} onclick={() => become(v)}>
						<span class="glyph">{v.glyph}</span>{v.label}
					</button>
				{/each}
			</div>
			<p class="saved">Saved as you go.</p>
		{/if}
	</div>
</dialog>

<style>
	.basics {
		box-sizing: border-box;
		inline-size: 100vw;
		block-size: 100dvh;
		max-inline-size: none;
		max-block-size: none;
		margin: 0;
		padding: 1rem;
		border: 0;
		background: var(--ground);
		color: var(--ink);
		font-size: 0.9rem;
		overflow: auto;
	}

	.in {
		position: relative;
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

	.close {
		align-self: end;
		min-inline-size: 44px;
		min-block-size: 44px;
		background: none;
		border: 0;
		font-size: 1.6rem;
		line-height: 1;
		color: var(--quiet);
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
		border: 2px solid var(--c);
		border-radius: 12px;
		background: color-mix(in srgb, var(--c) 18%, var(--raised));
		color: var(--c);
		font-size: 2.6rem;
	}

	.named {
		display: flex;
		flex-direction: column;
		gap: 0.25rem;
		flex: 1;
		min-inline-size: 0;
	}

	h2 {
		margin: 0;
		font-size: 1.8rem;
		color: var(--ink-bright);
		overflow-wrap: anywhere;
	}

	.kind {
		display: flex;
		align-items: center;
		gap: 0.4rem;
		font-size: 1rem;
		letter-spacing: 0.06em;
		color: var(--muted);
	}

	.glyph {
		color: var(--accent);
	}

	.rename,
	.kinds button {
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

	.label {
		flex: none;
		inline-size: 6.5rem;
		color: var(--muted);
		font-size: 0.8rem;
		letter-spacing: 0.06em;
	}

	.label.near {
		inline-size: auto;
		margin-inline-start: 1rem;
	}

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

	.kinds {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(8rem, 1fr));
		gap: 0.5rem;
	}

	.kinds button {
		display: flex;
		align-items: center;
		gap: 0.5rem;
		letter-spacing: 0.06em;
	}

	.kinds button[aria-checked='true'] {
		border-color: var(--accent);
		box-shadow: 0 0 0 1px var(--accent);
	}

	.saved {
		margin: 0;
		color: var(--quiet);
		font-size: 0.75rem;
	}
</style>
