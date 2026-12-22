<!--
	A change field's «Change» list (da_b3t3m5cp), the field page's primary action. vividn, 2026-12-17: «tapping that
	opens a list of states … Arranged by defined states and then afterwards the rest of the states that have occured
	(but not archived) sorted by recency», «at the bottom of the list of defined state, have a + button row that let's
	you quickly enter a new state», «To the left of each of these, have a + button, that adds it to the bottom of the
	defined states list», and an «(edit states)» button at the top to «rename, recolor, reorder, toggle on/off».

	Read from `states F --show json`. A tap on a state changes the field to it. The rows are the setup form's
	(FieldForm.svelte): handle · swatch · name, moved by a drag or the arrow keys. Editing writes each act at once, one
	command each: a rename is `rename F --state`, a color `--state-color`, a drop `--states` in the new order, and the
	toggle archives a state (`--archive-state`, hidden from every list but kept for its past rows) or brings it back
	(`--add-state`), so the archived are listed only while editing.
-->
<script lang="ts">
	import { onDestroy, tick, untrack } from 'svelte';
	import { act } from '#lib/act.ts';
	import { renameStateArgv, statesArgv, type StateUse } from '#lib/calls.ts';
	import { defaultColor, typedState, type FieldButton } from '#lib/fields.ts';
	import { run } from '#lib/run.ts';
	import Swatch from '#lib/Swatch.svelte';
	import { draggedTo, moved } from '#lib/track.ts';
	import { press, pressWithPills } from './engine.js';
	import RenameUndo from './RenameUndo.svelte';

	let { button, epoch = 0, ondone }: { button: FieldButton; epoch?: number; ondone: () => void } = $props();
	const field = $derived(button.field);

	let uses = $state.raw<StateUse[]>([]);
	let asked = 0;
	async function read(): Promise<void> {
		const at = ++asked;
		const got = await run(statesArgv(field));
		try {
			if (got.code === 0 && at === asked) uses = JSON.parse(got.stdout).states;
		} catch {
			// Not the JSON asked for: the list stays as it was.
		}
	}
	$effect(() => {
		void epoch;
		void read();
	});

	/** Off is no state of the list: a change is ended by `off`. */
	const named = (u: StateUse) => typeof u.state === 'string' && u.state !== 'false';
	/** The spec's whole list, off kept where it stands, which a reorder writes back; an archived state is declared and not on it. */
	const declared = $derived(uses.filter((u) => u.declared && !u.archived && typeof u.state === 'string').map((u) => u.state as string));
	let order = $state<string[]>([]);
	/** The state a handle is dragging. */
	let held: string | null = $state(null);
	// A read landing mid-drag leaves the dragged order alone: the drop writes it, and the read after that brings it.
	$effect.pre(() => {
		const next = declared.filter((s) => s !== 'false');
		if (!untrack(() => held)) order = next;
	});
	const seen = $derived(
		uses.filter((u) => named(u) && !u.declared && !u.archived).sort((a, b) => (b.last_used ?? '').localeCompare(a.last_used ?? ''))
	);
	const archived = $derived(uses.filter((u) => named(u) && u.archived));
	const colorOf = (s: string) => uses.find((u) => u.state === s)?.color ?? defaultColor(s);

	let editing = $state(false);
	let typed = $state('');

	/** A write on the spec, then the list read again; the list is inert meanwhile, so no act is made on names a write changed. */
	let busy = $state(false);
	async function write(argv: string[]): Promise<void> {
		busy = true;
		try {
			if ((await press(argv)).code === 0) await read();
		} finally {
			busy = false;
		}
	}

	function change(state: string): void {
		void pressWithPills(['change', field, typedState(button, state)], undefined, [], true);
		ondone();
	}

	/** The + row: the change to a new state, and the state on the list after the defined ones. */
	async function add(): Promise<void> {
		const state = typed.trim();
		if (!state) return;
		typed = '';
		ondone();
		if ((await pressWithPills(['change', field, typedState(button, state)], undefined, [], true)).code === 0 && !declared.includes(state))
			await press(['setup', field, '--add-state', state]);
	}

	// ---- the order, as the setup form's (FieldForm.svelte): a drag on the handle, or the arrow keys on it ----
	let list: HTMLUListElement | undefined = $state();
	/** Ends a drag in progress without writing it: the sheet closed under the finger. */
	let release = () => {};
	onDestroy(() => release());
	const reorder = () => write(['setup', field, '--states', [...(declared.includes('false') ? ['false'] : []), ...order].join(',')]);

	function grab(e: PointerEvent, state: string): void {
		e.preventDefault();
		held = state;
		const before = order.join('\0');
		const drag = (m: PointerEvent) => {
			const from = order.indexOf(state);
			const to = draggedTo([...list!.querySelectorAll(':scope > li[data-defined]')], from, m.clientY);
			if (to !== from) order = moved(order, from, to);
		};
		release = () => {
			held = null;
			removeEventListener('pointermove', drag);
			removeEventListener('pointerup', drop);
			removeEventListener('pointercancel', drop);
		};
		const drop = () => {
			release();
			if (order.join('\0') !== before) void reorder();
		};
		addEventListener('pointermove', drag);
		addEventListener('pointerup', drop);
		addEventListener('pointercancel', drop);
	}

	async function nudge(e: KeyboardEvent, i: number): Promise<void> {
		const to = i + ({ ArrowUp: -1, ArrowDown: 1 }[e.key] ?? 0);
		if (to === i || to < 0 || to >= order.length) return;
		e.preventDefault();
		order = moved(order, i, to);
		await reorder();
		await tick();
		list?.querySelectorAll<HTMLElement>(':scope > li[data-defined] .handle')[to]?.focus();
	}

	function rename(e: Event, old: string): void {
		const to = (e.currentTarget as HTMLInputElement).value.trim();
		if (to && to !== old) void write(renameStateArgv(field, old, to));
	}
</script>

<div class="list" data-change-list={field} data-editing={editing || undefined}>
	<RenameUndo />
	<button type="button" class="edit" use:act={'show'} aria-pressed={editing} onclick={() => (editing = !editing)}>{editing ? 'Done' : 'Edit states'}</button>
	<ul bind:this={list} inert={busy}>
		{#each order as state, i (state)}
			<li data-defined={state} class:held={held === state} aria-current={button.current === state || undefined}>
				{#if editing}
					<button
						type="button"
						class="handle"
						data-pans="x"
						aria-label="move {state}: drag, or the arrow keys"
						onpointerdown={(e) => grab(e, state)}
						onkeydown={(e) => nudge(e, i)}>⠿</button
					>
					<Swatch bind:value={() => colorOf(state), (c) => void write(['setup', field, '--state-color', `${state}=${c}`])} fallback={defaultColor(state)} label="the color of {state}" />
					<input class="name" value={state} aria-label="rename {state}" onchange={(e) => rename(e, state)} onkeydown={(e) => e.key === 'Enter' && (e.currentTarget as HTMLInputElement).blur()} />
					<input type="checkbox" checked aria-label="{state} listed" onchange={() => write(['setup', field, '--archive-state', state])} />
				{:else}
					<button type="button" class="pick" use:act={'run'} onclick={() => change(state)}><span class="swatch" style:background={colorOf(state)}></span>{state}</button>
				{/if}
			</li>
		{/each}
		<li data-new>
			<span class="plus" aria-hidden="true">+</span>
			<input
				bind:value={typed}
				placeholder="new state"
				aria-label="a new state of {field}"
				onkeydown={(e) => e.key === 'Enter' && !e.isComposing && (e.preventDefault(), void add())}
			/>
		</li>
		{#each seen as u (u.state)}
			{@const state = u.state as string}
			<li data-seen={state}>
				<button type="button" class="plus" use:act={'run'} aria-label="add {state} to the defined states" onclick={() => write(['setup', field, '--add-state', state])}>+</button>
				<button type="button" class="pick" use:act={'run'} onclick={() => change(state)}><span class="swatch" style:background={u.color ?? defaultColor(state)}></span>{state}</button>
			</li>
		{/each}
		{#if editing}
			{#each archived as u (u.state)}
				{@const state = u.state as string}
				<li data-archived={state}>
					<span class="swatch" style:background={u.color ?? defaultColor(state)}></span>
					<span class="name">{state}</span>
					<input type="checkbox" aria-label="{state} listed" onchange={() => write(['setup', field, '--add-state', state])} />
				</li>
			{/each}
		{/if}
	</ul>
</div>

<style>
	.list {
		display: flex;
		flex-direction: column;
		gap: 0.5rem;
		color: var(--ink);
	}

	button,
	input {
		font: inherit;
		color: var(--ink-bright);
	}

	.edit {
		align-self: end;
		background: none;
		border: 1px solid var(--rule);
		border-radius: 6px;
		padding: 0.25rem 0.6rem;
		color: var(--accent);
		cursor: pointer;
	}

	ul {
		display: flex;
		flex-direction: column;
		gap: 0.25rem;
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li {
		display: flex;
		align-items: center;
		gap: 0.5rem;
		min-block-size: 2.6rem;
	}

	li.held {
		opacity: 0.6;
	}

	/* The defined end at the + row: a rule under it, the seen states quieter. */
	li[data-new] {
		border-block-end: 1px solid var(--rule);
		padding-block-end: 0.25rem;
	}

	li[data-seen] .pick,
	li[data-archived] {
		color: var(--muted);
	}

	li[data-archived] {
		opacity: 0.6;
	}

	.pick {
		flex: 1;
		display: flex;
		align-items: center;
		gap: 0.6rem;
		min-block-size: 2.6rem;
		padding-inline: 0.5rem;
		background: var(--raised);
		border: 1px solid var(--rule);
		border-radius: 6px;
		text-align: start;
		cursor: pointer;
	}

	li[aria-current] .pick {
		border-color: var(--accent);
	}

	.swatch {
		flex: none;
		inline-size: 1rem;
		block-size: 1rem;
		border-radius: 3px;
	}

	.plus,
	.handle {
		flex: none;
		display: grid;
		place-items: center;
		inline-size: 2.2rem;
		block-size: 2.2rem;
		background: none;
		border: 1px solid var(--rule);
		border-radius: 50%;
		color: var(--accent);
		font-size: 1.2rem;
		cursor: pointer;
	}

	.handle {
		border: none;
		cursor: grab;
		touch-action: none;
	}

	li[data-new] input,
	.name {
		flex: 1;
		min-inline-size: 0;
		min-block-size: 2.2rem;
		padding-inline: 0.5rem;
		background: var(--page);
		border: 1px solid var(--rule);
		border-radius: 6px;
	}

	span.name {
		display: flex;
		align-items: center;
		border-color: transparent;
		background: none;
	}
</style>
