<!--
	One of a field's sections, Appearance (`basics`), Data or Aliases, as its page shows it in the fields widget
	(#lib/layout/FieldSection.svelte, da_pdggtk45), drawn from the field's spec. It was the setup form (da-94q1,
	da-fu29p), whose making, kinds, tabs and commands went with it (da_pv312ken): a new field and its kind are
	FieldBasics.svelte's.

	Appearance has the color and the SYMBOL its dots draw (da-ogyxa) on one line, the symbol in the
	color, each a popup (da-rpfws), a character or an .svg
	(the spec's `icon`); a change's states, off first and disabled (`never_false`) only once there is another, on
	under it (`true` listed); and where its lane sits in the day (`Placement.svelte`), its entries drawn
	there as the form holds them (da-srrqd). A state is told apart by its color alone, its own
	symbol kept under its `…` as advanced (da-puzij). A saved state's name is
	a word: its `…` renames it everywhere (`rename F --state`, its dry run
	said first, a second press running it) and archives it (`setup F
	--archive-state`), each at once, the archived listed under the states
	with Bring back (`--add-state`, da-sbgff). A
	`symbol_by` (a symbol by a data key's value) is not edited here and a
	save leaves it as it was. The data keys
	are `DataKeys.svelte`'s rows, with each key's type (da-zqnt3), the CLI's own parse of them (`setup F --json`'s
	`keys`), so what is saved is what it reads back.
	A field's name and its states' are words a line may start with, read by
	datum from the kind and the states, until that is switched off
	(`no_autoalias`); no spec stores them, and any other word is an alias
	(`alias set`, da-oklbf).

	It saves nothing itself: `pending` is ONE `setup F` naming what differs from the spec as it opened, or as it was
	last written (`changeArgv`, da_xf1obsvv).
-->
<script lang="ts">
	import { tick, untrack } from 'svelte';
	import { act } from './act.js';
	import { stripAnsi } from './ansi.js';
	import { renameStateArgv } from './calls.js';
	import DataKeys from './DataKeys.svelte';
	import { defaultColor } from './fields.js';
	import Glyph from './Glyph.svelte';
	import Placement from './Placement.svelte';
	import { run, type RunResult } from './run.js';
	import Swatch from './Swatch.svelte';
	import {
		changeArgv,
		draggedTo,
		editedSpec,
		editsSince,
		formOf,
		isHidden,
		listed,
		moved,
		stateRows,
		VERBS,
		type Edits,
		type KeyRow,
		type Place,
		type Spec,
		type Save,
		type StateRow
	} from './track.js';

	let {
		spec,
		/** Edits not written yet, a refused one's, to open with. */
		edit,
		/** The section it draws. */
		tab,
		/** Its edits as the save that writes them, or null while there are none. */
		pending = $bindable(),
		/** Run a write on the saved spec at once and read it again: a state renamed, archived or brought back (da-sbgff). */
		onact,
		/** Go to another field: an anchor's link in the placement. */
		onopen
	}: {
		spec: Spec;
		edit?: Partial<Edits>;
		tab: 'basics' | 'data' | 'aliases';
		pending?: Save | null;
		onact: (argv: string[]) => Promise<RunResult>;
		onopen: (field: string) => void;
	} = $props();

	// The form is drawn from the spec it opened with; a new spec mounts a new form.
	const field = untrack(() => spec.field);
	/** On is `true` listed among the states (da-ksx39), as a field listing `false` keeps off: its own row under off, saved first. */
	const isOn = (s: StateRow) => s.name.trim() === 'true';
	/** The edits as the database has them, by this form: as it opened, then as last written. */
	let saved: Edits = $state.raw(
		untrack(() => ({ ...formOf(spec), states: stateRows(spec).map((r) => ({ ...r, saved: true })).sort((a, b) => +isOn(b) - +isOn(a)) }))
	);
	const opening = untrack(() => ({ ...saved, ...edit }));
	const { verb } = opening;
	let color = $state(opening.color);
	let states: StateRow[] = $state(opening.states.filter((r) => !isOn(r)));
	/** The states archived, kept for their past rows: listed under the states, each brought back by its `…`. */
	const archived = untrack(() => spec.archived_states ?? []);
	let on: StateRow | null = $state(opening.states.find(isOn) ?? null);
	let symbol = $state(opening.symbol ?? '');
	let keys: KeyRow[] = $state(opening.keys ?? []);
	let autoalias = $state(!!opening.autoalias);
	let neverFalse = $state(!!opening.neverFalse);
	let place: Place = $state(opening.place ?? {});
	let icon = $state(opening.icon ?? '');
	/** The field a bare state names an entry of (`state_lookup_field`), or none. */
	let lookup = $state(opening.lookup ?? '');
	// A record's data is with its appearance: it has no data of its own (da-eh4dl).
	const panel = $derived(verb === 'add' && tab === 'data' ? 'basics' : tab);

	// The form's edits as one value, which the draft and the save both read.
	const edits = $derived({
		verb,
		color,
		// Basics' to edit, carried.
		description: opening.description,
		states: on ? [on, ...states] : states,
		keys,
		autoalias,
		neverFalse,
		symbol,
		place,
		icon,
		lookup
	});
	/** The spec a save would store, which the placement draws. */
	const drafted = $derived(editedSpec(spec, edits));
	$effect.pre(() => {
		const now = $state.snapshot(edits) as Edits;
		const argv = changeArgv(editedSpec(spec, saved), editedSpec(spec, now));
		pending = argv && { argv, edit: editsSince(saved, now), wrote: () => (saved = now) };
	});
	/** The kinds the pictures draw in a lane, which the placement places and the eye hides (an all-day's band is not `dayview --sample`'s, da-0cf4z). */
	const drawn = verb !== 'add' && verb !== 'allday';
	const hidden = $derived(isHidden(place.render));
	/** Open the eye, or close it: open writes no key, but `true` on a field under a template, whose own would show through. */
	const blink = () => (place = { ...place, render: hidden ? (spec.template ? true : undefined) : false });
	const auto = defaultColor(field);
	const named = $derived([...(on ? [on] : []), ...states].filter((s) => s.name.trim()));
	const kind = VERBS.find((v) => v.verb === verb);
	/** A change with no symbol of its own draws ▨ striped with its states' colors, as saved it will (`Mark.svelte`, da_1ktj8m9m). */
	const stripes = $derived(
		verb === 'switch' && !symbol ? states.filter((s) => s.name.trim()).map((s) => s.color || defaultColor(s.name.trim())) : null
	);
	/** The words the field's name and its states are, while datum reads them. */
	const aliasNames = $derived(autoalias ? [field, ...named.map((s) => s.name.trim())] : []);

	// ---- the states' order (da-puzij), as the data keys are moved (DataKeys.svelte) ----
	let stateList: HTMLUListElement | undefined = $state();
	/** The state a handle is dragging, and the one whose options are open. */
	let held: StateRow | null = $state(null);
	let shown: StateRow | null = $state(null);
	/** The archived state whose options are open. */
	let shownArchived: string | null = $state(null);

	// ---- a saved state renamed by its `…` (da-sbgff): the CLI's dry run first, a second press the rename ----
	let renameTo = $state('');
	/** What the CLI said of `to`: its dry run, or its refusal. */
	let told: { to: string; line: string; ok: boolean } | null = $state(null);
	const said = (r: RunResult) => stripAnsi(r.code === 0 ? r.stdout : r.stderr).trim();

	function options(state: StateRow) {
		shown = shown === state ? null : state;
		[renameTo, told] = [state.name, null];
	}

	async function renameState(old: string) {
		const to = renameTo.trim();
		if (!to || to === old) return;
		if (told?.ok && told.to === to) {
			const done = await onact(renameStateArgv(field, old, to));
			if (done.code !== 0) told = { to, line: said(done), ok: false };
			return;
		}
		const dry = await run(renameStateArgv(field, old, to, true));
		told = { to, line: said(dry), ok: dry.code === 0 };
	}

	// A drag follows the pointer on the window: the row moves in the DOM as it goes, which would end a capture on the handle.
	function grab(e: PointerEvent, state: StateRow) {
		e.preventDefault();
		held = state;
		const drop = () => {
			held = null;
			removeEventListener('pointermove', drag);
			removeEventListener('pointerup', drop);
			removeEventListener('pointercancel', drop);
		};
		addEventListener('pointermove', drag);
		addEventListener('pointerup', drop);
		addEventListener('pointercancel', drop);
	}

	function drag(e: PointerEvent) {
		if (!held) return;
		const from = states.indexOf(held);
		const to = draggedTo([...stateList!.querySelectorAll(':scope > li.state')], from, e.clientY);
		if (to !== from) states = moved(states, from, to);
	}

	/** The arrow keys move a row as a drag does, and the handle keeps the focus. */
	async function nudge(e: KeyboardEvent, i: number) {
		const to = i + ({ ArrowUp: -1, ArrowDown: 1 }[e.key] ?? 0);
		if (to === i || to < 0 || to >= states.length) return;
		e.preventDefault();
		states = moved(states, i, to);
		await tick();
		stateList!.querySelectorAll<HTMLElement>(':scope > li.state .handle')[to]?.focus();
	}
</script>

<div class="field-form" role="region" aria-label="the spec of {field}">
	<!-- Changed by the page's own buttons, never by a swipe across it, which is the pane's (da-ooflv). -->
	<div class="body" data-panel={panel}>
		{#if panel === 'basics'}
			<!-- No description (vividn, 2026-12-19: «appearance show symbol color and placement, no description»): Basics has it. -->
			<!-- vividn, 2026-10-19: «move color and symbol (not glyph) to one line, next to each other. make
			     the symbol take on the color of color». -->
			<div class="row">
				<span class="label">color</span>
				<Swatch bind:value={color} fallback={auto} label="the field's color" />
				<span class="label near">symbol</span>
				<Glyph bind:value={symbol} bind:icon none={kind?.glyph} {stripes} color={color || auto} label="the field's symbol" />
				<!-- vividn, 2026-12-06: «next to color and symbol, move the eye button and put "visible", change it to
				     "hidden" when the eye is closed» (da-rmzxy). -->
				{#if drawn}
					<button
						type="button"
						class="eye"
						aria-pressed={hidden}
						title={hidden ? 'hidden from the pictures, its data kept: click to draw it' : 'drawn on the pictures: click to hide it, its data kept'}
						onclick={blink}
					>
						<svg viewBox="0 0 16 16" aria-hidden="true">
							{#if hidden}
								<path d="M1.5 6.5 Q8 12.5 14.5 6.5 M4 9.6 2.8 11.4 M8 11 V13.3 M12 9.6 13.2 11.4" />
							{:else}
								<path d="M1.5 8 Q8 1.5 14.5 8 Q8 14.5 1.5 8Z" />
								<circle cx="8" cy="8" r="2.4" />
							{/if}
						</svg>
						{hidden ? 'hidden' : 'visible'}
					</button>
				{/if}
			</div>
			{#if verb === 'switch'}
				<!-- A switch starts with one state, off (da-i9upr): vividn, «that can be disabled as soon as you have
				     more states». Off disabled is `never_false` (da-cwieh); a field that lists `false` keeps its `end`.
				     Each row is handle · color · name · … · ✕ (da-puzij); a state is told apart by its color, and
				     what it means and its symbol are under its …. Off and on are rows of their own, a checkbox where a
				     handle stands offering each (da-ksx39): on is `true` listed among the states, as `false` keeps off. -->
				{@const listsFalse = states.some((s) => s.name.trim() === 'false')}
				<ul class="states" bind:this={stateList}>
					<li class="off" class:disabled={neverFalse}>
						<input
							type="checkbox"
							class="offer"
							aria-label="off"
							checked={!neverFalse}
							title={listsFalse
								? 'false is one of its states, so the ring keeps off'
								: !neverFalse && named.length === 0
									? 'a change field needs another state before off can go'
									: 'off disabled, the collect widget leaves a gap where off would stand'}
							disabled={listsFalse || (!neverFalse && named.length === 0)}
							onchange={() => (neverFalse = !neverFalse)}
						/>
						<span class="swatch" aria-hidden="true"></span>
						<span class="name">off</span>
					</li>
					<!-- vividn, 2026-11-11: «add a second row, also with checkbox for "on", color should be the field's». -->
					<li class="on" class:disabled={!on} style:--c={color || auto}>
						<input
							type="checkbox"
							class="offer"
							aria-label="on"
							checked={!!on}
							title="on, the field's own color: change {field} true"
							onchange={() => (on = on ? null : { name: 'true', color: '', description: '', glyph: '' })}
						/>
						<span class="swatch" aria-hidden="true"></span>
						<span class="name">on</span>
					</li>
					{#each states as state, i (state)}
						{@const which = state.name || 'this state'}
						<li class="state" class:held={held === state}>
							<!-- The order is where each state stands around the tap in the
							     collect widget (da-7q3ka): the first nearest the thumb. A drag on the
							     handle reorders, and is never the pane's tab swipe (`data-pans`). -->
							<button
								type="button"
								class="handle"
								data-pans="x"
								aria-label="move {which}: drag, or the arrow keys"
								onpointerdown={(e) => grab(e, state)}
								onkeydown={(e) => nudge(e, i)}>⠿</button
							>
							<Swatch bind:value={state.color} fallback={defaultColor(state.name.trim())} label="the color of {which}" />
							<!-- A saved state's name is a word, renamed everywhere by its … (da-sbgff, vividn, 2026-11-13: «disable
							     direct text editing for other states as well, preferring to use a rename button inside of the ...»);
							     one added and not yet saved is typed here. -->
							{#if state.saved}
								<span class="name">{state.name}</span>
							{:else}
								<input
									class="name"
									bind:value={state.name}
									placeholder="state"
									aria-label="the state's name"
									spellcheck="false"
									autocapitalize="none"
									autocomplete="off"
									autocorrect="off"
								/>
							{/if}
							<button
								type="button"
								class="remove more"
								aria-label="the options of {which}"
								aria-expanded={shown === state}
								onclick={() => options(state)}>…</button
							>
							<button
								type="button"
								class="remove"
								aria-label="remove {state.name}"
								onclick={() => (states = states.filter((_, j) => j !== i))}>✕</button
							>
							{#if shown === state}
								<div class="options">
									{#if state.saved}
										{@const to = renameTo.trim()}
										{@const confirming = !!told?.ok && told.to === to}
										<!-- Each acts at once, as the CLI does, and not on the form's save: «Put options for archiving
										     state inside the ... section in addition to the rename». -->
										<span class="row">
											<input
												class="rename-to"
												bind:value={renameTo}
												aria-label="rename {state.name} to"
												spellcheck="false"
												autocapitalize="none"
												autocomplete="off"
												autocorrect="off"
												enterkeyhint="go"
												onkeydown={(e) => e.key === 'Enter' && !e.isComposing && (e.preventDefault(), renameState(state.name))}
											/>
											<!-- Its first press arms it, the dry run said; the second runs the rename. -->
											<button
												type="button"
												class="at-once"
												use:act={confirming ? 'run' : 'arm'}
												disabled={!to || to === state.name}
												onclick={() => renameState(state.name)}>{confirming ? 'confirm rename' : 'rename'}</button
											>
										</span>
										{#if told && told.to === to}<p class="told" class:refused={!told.ok}>{told.line}</p>{/if}
										<button
											type="button"
											class="at-once"
											use:act={'run'}
											title="off the list, its past entries drawn as they were"
											onclick={() => onact(['setup', field, '--archive-state', listed([state.name])])}>archive</button
										>
									{/if}
									<input class="meaning" bind:value={state.description} placeholder="what it means" aria-label="what {which} means" />
									<span class="advanced">advanced</span>
									<span class="row">
										<span class="label">symbol</span>
										<Glyph bind:value={state.glyph} none={symbol || kind?.glyph} color={state.color || color} label="the symbol of {which}" />
									</span>
								</div>
							{/if}
						</li>
					{/each}
				</ul>
				<button type="button" class="add" onclick={() => (states = [...states, { name: '', color: '', description: '', glyph: '' }])}
					>+ state</button
				>
				{#if archived.length}
					<!-- Archived states stay reachable (da-sbgff): «Bring back» lists one again, so archiving is never one-way. -->
					<span class="advanced">archived</span>
					<ul class="states archived" aria-label="archived states">
						{#each archived as name (name)}
							<li class="gone">
								<span></span>
								<span class="swatch" style:background={spec.state_colors[name] || defaultColor(name)} aria-hidden="true"></span>
								<span class="name">{name}</span>
								<button
									type="button"
									class="remove more"
									aria-label="the options of {name}"
									aria-expanded={shownArchived === name}
									onclick={() => (shownArchived = shownArchived === name ? null : name)}>…</button
								>
								{#if shownArchived === name}
									<div class="options">
										<button type="button" class="at-once" use:act={'run'} onclick={() => onact(['setup', field, '--add-state', listed([name])])}
											>bring back</button
										>
									</div>
								{/if}
							</li>
						{/each}
					</ul>
				{/if}
				<label class="row" title="a bare state names the entry FIELD:<state>, as change reading dune names book:dune">
					<span class="label">each state is a</span>
					<input class="lookup" bind:value={lookup} placeholder="field, e.g. book" spellcheck="false" autocapitalize="none" autocomplete="off" autocorrect="off" />
				</label>
			{/if}
			<!-- An all-day field's mark is in the day's all-day band, which `dayview --sample` does not draw (da-0cf4z).
			     Its lane keys are kept, as a record's are: the band draws the mark at the lane's height and size. -->
			{#if drawn}
				<Placement field={field} occur={verb === 'occur'} bind:place spec={drafted} keys={keys.map((k) => k.name.trim()).filter(Boolean)} {onopen} />
			{/if}
			{#if verb === 'add'}
				<!-- vividn: «for card, embed the data widget directly on the basics»; the data tab shows the same rows. -->
				<span class="label">data</span>
				<DataKeys bind:keys card detail />
			{/if}
		{:else if panel === 'data'}
			<DataKeys bind:keys detail />
		{:else}
			<label class="auto"
				><input type="checkbox" class="autoalias" bind:checked={autoalias} /> made from the kind and states</label
			>
			<ul class="aliases">
				{#each aliasNames as name (name)}
					<li class="alias"><code class="name">{name}</code></li>
				{/each}
			</ul>
			<p class="later">any other word is an alias: alias set &lt;name&gt; "&lt;command&gt;"</p>
		{/if}
	</div>
</div>

<style>
	.field-form {
		color: var(--ink);
		font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
		font-size: 0.85rem;
	}

	.body {
		display: flex;
		flex-direction: column;
		gap: 0.5rem;
	}

	input {
		box-sizing: border-box;
		min-block-size: 24px;
		/* The buttons' ground below, and for the same reason. */
		background: var(--raised);
		border: 1px solid var(--rule);
		border-radius: 4px;
		padding: 0.25rem 0.4rem;
		color: var(--ink-bright);
		font: inherit;
	}

	.row {
		display: flex;
		align-items: center;
		gap: 0.5rem;
	}

	/* The swatch's set opens under it: the label stays level with the swatch. */
	.row input {
		flex: 1;
		min-inline-size: 0;
	}

	.label {
		flex: none;
		inline-size: 6.5rem;
		color: var(--muted);
		font-size: 0.75rem;
		letter-spacing: 0.06em;
	}

	/* The eye: open or closed, and the word for which. */
	.eye {
		display: flex;
		gap: 0.3rem;
		align-items: center;
		min-block-size: 28px;
		margin-inline-start: 1rem;
		background: none;
		border: 1px solid var(--rule);
		border-radius: 4px;
		color: var(--ink-bright);
		font: inherit;
		font-size: 0.75rem;
	}

	.eye[aria-pressed='true'] {
		border-color: var(--accent);
		color: var(--accent);
	}

	.eye svg {
		inline-size: 16px;
		block-size: 16px;
		fill: none;
		stroke: currentColor;
		stroke-width: 1.3;
		stroke-linecap: round;
	}

	.eye circle {
		fill: currentColor;
		stroke: none;
	}

	/* The second label of a line: as wide as its word, a gap before it. */
	.label.near {
		inline-size: auto;
		margin-inline-start: 1rem;
	}

	/* Handle, swatch, name, …, ✕ on one line, off's too; a state's options
	   the width of the row under it. */
	.states {
		display: flex;
		flex-direction: column;
		gap: 0.5rem;
		margin: 0;
		padding: 0;
		list-style: none;
	}

	.state,
	.off,
	.on,
	.gone {
		position: relative;
		display: grid;
		grid-template-columns: 1.4rem 28px minmax(0, 1fr) auto auto;
		align-items: center;
		gap: 0.4rem;
	}

	.held {
		outline: 1px dashed var(--accent);
	}

	/* Off and on have a checkbox where a handle stands, and no … or ✕: their swatch and name stay in their columns. */
	.offer {
		justify-self: center;
	}

	/* The form's checkboxes are drawn as its inputs are (da-yybfo, vividn: «the check boxes look out of style with
	   the rest of the app»): checked, filled with the row's color and a mark in the page's. */
	.offer,
	.autoalias {
		appearance: none;
		display: inline-grid;
		place-content: center;
		box-sizing: border-box;
		inline-size: 18px;
		block-size: 18px;
		margin: 0;
		border: 1px solid var(--rule);
		border-radius: 4px;
		background: var(--raised);
		vertical-align: middle;
		cursor: pointer;
	}

	.offer:checked,
	.autoalias:checked {
		border-color: var(--c, var(--accent));
		background: var(--c, var(--accent));
	}

	.offer:checked::before,
	.autoalias:checked::before {
		content: '';
		inline-size: 4px;
		block-size: 9px;
		border: solid var(--page);
		border-width: 0 2px 2px 0;
		transform: translateY(-1px) rotate(45deg);
	}

	.offer:focus-visible,
	.autoalias:focus-visible {
		outline: 2px solid var(--accent);
		outline-offset: 2px;
	}

	.offer:disabled {
		opacity: 0.5;
		cursor: not-allowed;
	}

	.off .swatch,
	.on .swatch,
	.gone .swatch {
		grid-column: 2;
		box-sizing: border-box;
		block-size: 28px;
		border: 1px solid var(--rule);
		border-radius: 4px;
	}

	.on .swatch {
		border-color: var(--c);
		background: var(--c);
	}

	/* Not offered, off or on: its swatch and name dimmed and struck, and its checkbox left clear, being what offers
	   it again (da-yybfo, vividn: «Don't cross out the whole line for off, just the color box and the word off»). */
	.disabled .swatch,
	.disabled > .name {
		opacity: 0.5;
	}

	.disabled > .name {
		text-decoration: line-through;
	}

	.disabled .swatch {
		background-image: linear-gradient(var(--ink-bright), var(--ink-bright));
		background-position: center;
		background-size: 100% 1px;
		background-repeat: no-repeat;
	}

	.state .name {
		min-inline-size: 0;
	}

	/* An archived state is dimmed: kept for its past rows, offered by no button. */
	.gone > :not(.options) {
		opacity: 0.55;
	}

	.told {
		margin: 0;
		color: var(--muted);
		font-size: 0.8rem;
		white-space: pre-wrap;
	}

	.told.refused {
		color: var(--ink-bright);
	}

	.options .at-once {
		align-self: flex-start;
	}

	/* Off and on are words, not boxes to type in (vividn, 2026-11-11). */
	.off .name,
	.on .name,
	.state > span.name,
	.gone .name {
		color: var(--ink);
	}

	/* The handle takes the touch: the body would scroll under it. */
	.handle {
		box-sizing: border-box;
		min-block-size: 24px;
		border: 0;
		background: none;
		padding: 0;
		color: var(--muted);
		font: inherit;
		cursor: grab;
		touch-action: none;
	}

	.remove[aria-expanded='true'] {
		border-color: var(--accent);
	}

	.options {
		grid-column: 2 / -1;
		display: flex;
		flex-direction: column;
		gap: 0.4rem;
	}

	.advanced {
		color: var(--muted);
		font-size: 0.7rem;
		letter-spacing: 0.06em;
		border-block-end: 1px solid var(--rule);
	}

	.aliases {
		display: flex;
		flex-direction: column;
		gap: 0.5rem;
		margin: 0;
		padding: 0;
		list-style: none;
	}

	.alias {
		display: grid;
		grid-template-columns: 1fr 1.6fr auto;
		align-items: center;
		gap: 0.4rem;
	}

	.alias code {
		overflow-wrap: anywhere;
	}

	.alias code.name {
		color: var(--ink-bright);
	}

	.auto {
		color: var(--muted);
		font-size: 0.8rem;
	}

	.later {
		margin: 0;
		color: var(--muted);
		font-style: italic;
	}

	.remove,
	.at-once,
	.add {
		box-sizing: border-box;
		min-block-size: 24px;
		min-inline-size: 24px;
		background: var(--raised);
		border: 1px solid var(--rule);
		border-radius: 4px;
		padding: 0.2rem 0.8rem;
		color: inherit;
		font: inherit;
		cursor: pointer;
	}

	.remove {
		padding: 0.2rem 0.45rem;
	}

	.add {
		align-self: flex-start;
	}

	.at-once:disabled,
	.remove:disabled {
		opacity: 0.4;
		cursor: default;
	}
</style>
