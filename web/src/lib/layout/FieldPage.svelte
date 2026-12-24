<!--
	A field's own page (da_27n2qu6u), what a field in the fields widget opens. vividn, 2026-12-11: «when you
	are in an existing field I want this to be a dedicated space to work on that field».

	Laid out by da_8g2p3r0q, vividn, 2026-12-16: «remove the dayview tab in the fields widget for now, so just
	the tail / remove the time section too. Instead, put action buttons below the tail», «if you select something
	in the tail, then the action buttons change to be relevant for entries», «beneath all that, have 3 large
	buttons: Appearance … Data … Aliases», and «any defined aliases should appear in the action button section».
	So: the tail, filtered by the field pill; under it the field's log buttons, and a button for each alias of the person's
	that logs to it; with an entry selected, that entry's commands (#lib/entryActs.ts) instead. Every one is the
	commands widget's circle (`button.command.round`). At the foot, setup on the field at a tab.

	da_aehsgw3w, vividn, 2026-12-17: «remove the "entries" button, and move the Appearance data and aliases button to
	the bottom / make the action/command buttons much bigger, especially the default one, that should be the primary
	thing». So the circles are larger here than the commands widget's, and the one a press of the field's button in
	Collect logs (`pressArgv`: a moment's moment, on/off's toggle) is larger still, filled. A change's opens its list of states (ChangeList.svelte, da_b3t3m5cp).

	da_pa0neew3, vividn, 2026-12-24: «put the primary action button over to the left … show the icon of the field for
	moment, or show what will happen. instead of "moment" written below the button write "<field> now" … "<field> at
	<time>" or "<field> 5m ago"», and to its right «a nice (-5m) button for time and a (5m) button for dur». Each step
	button's pill, the bar's own, stands under it: a tap takes it off. Analyze is a full-width button of the foot.

	Its field is the bar's field pill (da_69ufnlrt): the pill set anywhere opens it, and taken away closes it.
	The pill filters the tail and is what Analyze opens on. A press logs with the bar's pills, as a collect press does (`pressWithPills`).

	da_pdggtk45, vividn, 2026-12-19: «put each of the sections inside of the fields widget». The square's basics and
	the foot's Appearance, Data and Aliases each take the page's place in the widget (`view`), a back returning to it:
	`show`, not `open`, so no `›`.
-->
<script lang="ts">
	import CliPane from '#lib/CliPane.svelte';
	import EntrySheet from '#lib/EntrySheet.svelte';
	import Mark from '#lib/Mark.svelte';
	import Pill from '#lib/Pill.svelte';
	import Sheet from '#lib/Sheet.svelte';
	import { act, type ActKind } from '#lib/act.ts';
	import { fieldInk, ICON, inkOn } from '#lib/ansi.ts';
	import { pills, selected, setFieldPill } from '#lib/bar.ts';
	import { aliasesArgv } from '#lib/calls.ts';
	import { now as clockNow } from '#lib/clock.ts';
	import { ICONS, type Alias } from '#lib/commands.ts';
	import { dayWord, lengthArg, pointed, when, wholeDay } from '#lib/cursor.ts';
	import { entryActs } from '#lib/entryActs.ts';
	import { pressArgv, type FieldButton } from '#lib/fields.ts';
	import { TAIL } from '#lib/panes.ts';
	import { VERBS, verbOfKind } from '#lib/track.ts';
	import FieldBasics from './FieldBasics.svelte';
	import FieldSection from './FieldSection.svelte';
	import { knowReadOnly, readOnly } from '#lib/readonly.ts';
	import { run } from '#lib/run.ts';
	import { shellSplit } from '#lib/shellSplit.ts';
	import { earlier, longer } from '#lib/when.ts';
	import ChangeList from './ChangeList.svelte';
	import { fields, pressWithPills, unrenamed } from './engine.js';
	import { openPlace } from './shell.js';

	let { button, about, epoch = 0, onback }: { button: FieldButton; about: string; epoch?: number; onback: () => void } = $props();

	const field = $derived(button.field);
	const kind = $derived(button.shape.kind);
	/** The field's color where it is a word, and where it is an icon or a line, legible on the page. */
	const ink = $derived(fieldInk(button.color));
	const mark = $derived(fieldInk(button.color, ICON));

	/** The kind as the CLI draws it (VERBS), and the basics its symbol's square opens (da_b6sqpx7k). */
	const shape = $derived(verbOfKind(kind) ?? VERBS[0]);
	/** What takes the page's place: its basics (the square), or a foot section; none, the page. */
	let view = $state<'square' | 'basics' | 'data' | 'aliases' | null>(null);

	const now = $derived(button.current === true ? 'on' : (button.current ?? (kind === 'moment' ? '' : 'off')));
	/** A change's list of states, open. */
	let changing = $state(false);
	/** The large button: what a press logs, its face the field's own symbol or the state it goes to; a change's opens its list. */
	const primary = $derived.by((): { label: string; argv: string[]; icon: string } => {
		if (kind === 'moment') return { label: kind, argv: pressArgv(button), icon: button.glyph || shape.glyph };
		const label = kind === 'on/off' ? pressArgv(button)[0] : kind;
		return { label, argv: kind === 'change' ? [] : pressArgv(button), icon: ICONS[label] ?? '' };
	});
	/** An on/off's other command. */
	const other = $derived(kind === 'on/off' ? (button.current ? 'on' : 'off') : null);

	/** A record or a whole day is logged at no clock time, so it has no time controls. */
	const timed = $derived(kind === 'moment' || kind === 'on/off' || kind === 'change');
	/** When a press logs, after the field's name: now, or the time chosen. */
	const said = $derived.by(() => {
		if ($wholeDay) return dayWord($wholeDay, $clockNow);
		if (!$pointed || $pointed.rel === 0) return 'now';
		const { at, rel } = $pointed;
		if (rel === undefined) return `at ${when(at.toISOString())}`;
		return rel > 0 ? `${lengthArg(rel)} ago` : `in ${lengthArg(-rel)}`;
	});

	/**
	 * The person's aliases that log to this field. `alias list --json` names no field for a user alias, so its field is
	 * the first word after its command that is a field (`moment -t 07:00 coffee` is coffee's), through the aliases its
	 * first word names (`outside` → `envi outside` → `switch environment`).
	 */
	let aliases = $state.raw<Alias[]>([]);
	/** Reads started: the newest answers, an older one landing late does not. */
	let asked = 0;
	$effect(() => {
		void epoch;
		const at = ++asked;
		void run(aliasesArgv()).then((r) => {
			try {
				if (r.code === 0 && at === asked) aliases = JSON.parse(r.stdout) as Alias[];
			} catch {
				// Not the JSON asked for: the buttons stay as they were.
			}
		});
	});
	const mineAliases = $derived.by(() => {
		const by = new Map(aliases.map((a) => [a.name, a]));
		const known = new Set($fields.map((f) => f.field));
		const fieldOf = (a: Alias, hops = 4): string | undefined => {
			if (a.field) return a.field;
			const [head, ...rest] = shellSplit(a.expansion);
			const next = by.get(head);
			return next && next !== a && hops ? fieldOf(next, hops - 1) : rest.find((w) => known.has(w));
		};
		return aliases.filter((a) => a.source === 'user' && fieldOf(a) === field);
	});

	$effect(() => void ($selected.length && knowReadOnly()));
	let entryOpen = $state(false);
	let entryHids = $state.raw<string[]>([]);
	let entryTab = $state<'view' | 'update'>('view');
	const acts = $derived(
		entryActs($selected, $readOnly, (tab) => ((entryHids = $selected), (entryTab = tab), (entryOpen = true)))
	);

	const FOOT = [
		{ label: 'Appearance', tab: 'basics' },
		{ label: 'Data', tab: 'data' },
		{ label: 'Aliases', tab: 'aliases' }
	] as const;
	/** Where the field's lane sits in a day, as Appearance's mark: a 24×16 day, its lane in its color. */
	const lane = $derived({ y: button.y * 16, h: Math.max(button.height * 16, 1.5) });

	function analyze(): void {
		setFieldPill(field, button.color);
		void openPlace('analyze');
	}
</script>

<!-- A circle's face, as the commands widget's: its line drawing where its mark is one (a glyph is `data-glyph`), and its name. -->
{#snippet face(icon: string, name: string)}
	{#if icon.length > 1}<svg viewBox="0 0 16 16" aria-hidden="true"><path d={icon} /></svg>{/if}<span class="name">{name}</span>
{/snippet}

{#snippet round(label: string, icon: string, run: () => void, kind: ActKind = 'run', color?: string)}
	<button type="button" class="command round" use:act={kind} data-glyph={icon.length === 1 ? icon : undefined} style:color={color} aria-label={label} onclick={run}
		>{@render face(icon, label)}</button
	>
{/snippet}

<!-- A step button, and under it the bar's pills it moves. -->
{#snippet step(says: string, label: string, kind: 'time' | 'dur', run: () => void)}
	<div class="step" data-step={kind}>
		<button type="button" use:act={'arm'} aria-label={label} onclick={run}>{says}</button>
		{#each $pills.filter((p) => p.kind === kind) as pill (pill.id)}<Pill {pill} />{/each}
	</div>
{/snippet}

<div class="page" data-field-page={field} data-showing={view ?? undefined}>
	{#if view}
	<button type="button" class="back" use:act={'show'} data-back-to-page onclick={() => (view = null)}>‹ {field}</button>
	{#key $unrenamed}{#if view === 'square'}<FieldBasics {button} {epoch} />{:else}<FieldSection {button} tab={view} {epoch} />{/if}{/key}
	{:else}
	<button type="button" class="back" use:act={'show'} onclick={onback}>‹ Fields</button>
	<header>
		<button type="button" class="square" use:act={'show'} aria-label="{field}'s basics" data-square style:--c={button.color} style:--ink-c={mark} onclick={() => (view = 'square')}
			><Mark glyph={button.glyph || shape.glyph} stripes={button.stripes} small={false} /></button
		>
		<div class="named">
			<h3 style:--n={[...field].length}>{field}</h3>
			<span class="kind" data-kind={shape.verb}><span class="glyph" style:color={mark}>{shape.glyph}</span>{shape.label}</span>
		</div>
	</header>
	<p class="state" data-state>{[now, about].filter(Boolean).join(' · ')}</p>

	<div class="view"><CliPane spec={TAIL} {epoch} /></div>

	<div class="acts" data-acts={$selected.length ? 'entry' : 'field'}>
		{#if $selected.length}
			{#each acts as a (a.key)}
				<span data-command={a.key}>{@render round(a.key, a.icon, a.run, a.key === 'delete' ? 'run' : 'open')}</span>
			{/each}
		{:else}
			<div class="lead">
				<span data-log={primary.label} data-primary
					><button
						type="button"
						class="command round primary"
						use:act={primary.argv.length ? 'run' : 'open'}
						data-glyph={primary.icon}
						style:color={ink}
						style:--fill={button.color}
						style:--edge={mark}
						style:--on={inkOn(button.color)}
						aria-label={timed ? `${primary.label}: ${field} ${said}` : primary.label}
						onclick={() => (primary.argv.length ? void pressWithPills(primary.argv, undefined, [], true) : (changing = true))}
						><span class="name">{#if timed}<span class="of">{field}</span> {said}{:else}{primary.label}{/if}</span></button
					></span
				>
				{#if timed}
					{@render step('−5m', '5 minutes earlier', 'time', () => earlier(5, $wholeDay))}
					{#if kind !== 'moment'}{@render step('5m', '5 minutes longer', 'dur', () => longer(5))}{/if}
				{/if}
			</div>
			{#if other}
				<span data-log={other}>{@render round(other, ICONS[other], () => void pressWithPills([other, field], undefined, [], true), 'run', ink)}</span>
			{/if}
			{#each mineAliases as a (a.name)}
				<span data-alias={a.name} title={a.expansion}>{@render round(a.name, ICONS.alias, () => void pressWithPills([a.name]))}</span>
			{/each}
		{/if}
	</div>

	<div class="foot">
		<button type="button" class="big wide" use:act={'show'} data-analyze onclick={analyze}
			><svg viewBox="0 0 16 16" aria-hidden="true"><path d={ICONS.stats} /></svg><span>Analyze</span></button
		>
		{#each FOOT as c (c.tab)}
			<button type="button" class="big" use:act={'show'} data-configure={c.tab} onclick={() => (view = c.tab)}>
				{#if c.tab === 'basics'}
					<svg viewBox="0 0 24 16" aria-hidden="true" data-placement
						><rect x="0.5" y="0.5" width="23" height="15" rx="2" fill="none" stroke="var(--rule)" />{#if kind === 'moment'}{#each [6, 12, 18] as x (x)}<circle
									cx={x}
									cy={lane.y + lane.h / 2}
									r={Math.min(2, Math.max(lane.h / 2, 1))}
									fill={button.color}
								/>{/each}{:else}<rect x="1" y={lane.y} width="22" height={lane.h} fill={button.color} />{/if}</svg
					>
				{:else}
					<span class="mark" aria-hidden="true">{c.tab === 'data' ? '{}' : '@'}</span>
				{/if}
				<span>{c.label}</span>
			</button>
		{/each}
	</div>
	{/if}
</div>

{#if changing}
	<Sheet title="change {field}" bind:open={changing} data-change-sheet={field}>
		<ChangeList {button} {epoch} ondone={() => (changing = false)} />
	</Sheet>
{/if}
{#if entryOpen && entryHids.length}<EntrySheet hids={entryHids} bind:open={entryOpen} writes={$readOnly === false} start={entryTab} />{/if}

<style>
	.page {
		display: flex;
		flex-direction: column;
		gap: 0.5rem;
		color: var(--ink);
		font-size: 0.85rem;
	}

	button {
		font: inherit;
		color: var(--ink-bright);
		cursor: pointer;
	}

	.back {
		align-self: start;
		background: none;
		border: none;
		padding: 0.25rem 0;
		color: var(--accent);
	}

	header {
		display: flex;
		align-items: center;
		gap: 0.75rem;
	}

	/* The symbol, plainly a button: its color's border and a tint of it, pressed in on a press. */
	.square {
		display: grid;
		place-items: center;
		flex: none;
		inline-size: 3.5rem;
		block-size: 3.5rem;
		border: 2px solid var(--ink-c);
		border-radius: 10px;
		background: color-mix(in srgb, var(--c) 18%, var(--raised));
		color: var(--ink-c);
		font-size: 1.8rem;
		line-height: 1;
	}

	.square:active {
		transform: scale(0.94);
		background: color-mix(in srgb, var(--c) 35%, var(--raised));
	}

	.named {
		display: flex;
		flex-direction: column;
		gap: 0.15rem;
		flex: 1;
		min-inline-size: 0;
		container-type: inline-size;
	}

	/* Sized to one line, as the basics' (FieldBasics.svelte). */
	h3 {
		margin: 0;
		font-size: clamp(1.12rem, 100cqi / (var(--n) * 0.61), 1.6rem);
		color: var(--ink-bright);
		overflow-wrap: anywhere;
	}

	.kind {
		display: flex;
		align-items: center;
		gap: 0.35rem;
		font-size: 0.95rem;
		letter-spacing: 0.06em;
		color: var(--ink);
	}

	.state {
		margin: 0;
		color: var(--quiet);
		font-size: 0.75rem;
	}

	.view {
		display: flex;
		flex-direction: column;
		block-size: 15rem;
		border: 1px solid var(--rule);
		border-radius: 6px;
	}

	/* The commands widget's circles (app.css), larger, their names hanging beneath; the default first, at the
	   left of a row of its own, its time and length beside it. */
	.acts {
		display: grid;
		grid-template-columns: repeat(auto-fill, 5rem);
		justify-content: space-evenly;
		justify-items: center;
		row-gap: 1.6rem;
		padding-block: 0.5rem 1rem;
	}

	.acts .command.round {
		inline-size: 3.2rem;
		block-size: 3.2rem;
		font-size: 1.3rem;
	}

	.acts .command.round svg {
		inline-size: 1.5rem;
		block-size: 1.5rem;
	}

	.lead {
		grid-column: 1 / -1;
		justify-self: stretch;
		container-type: inline-size;
		display: flex;
		gap: 0.75rem;
	}

	.step {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 0.25rem;
		--input-font: 0.85rem;
	}

	/* A thumb's, the two together as tall as the circle. */
	.step :global(.pill button) {
		min-block-size: 2rem;
	}

	.step > button {
		min-inline-size: 3.6rem;
		min-block-size: 44px;
		background: var(--raised);
		border: 1px solid var(--rule);
		border-radius: 8px;
		font-size: 1rem;
		touch-action: manipulation;
	}

	/* Filled in its color and outlined in `--edge`, which is that color too unless it is lost on the page; its mark in
	   what reads on the fill. The accent is the keyboard's ring alone. */
	.acts .command.round.primary {
		inline-size: 5rem;
		block-size: 5rem;
		font-size: 2rem;
		background: var(--fill);
		border-color: var(--edge);
	}

	.acts .command.round.primary::before {
		color: var(--on);
	}

	.acts .command.round.primary:focus-visible {
		outline: 2px solid var(--accent);
		outline-offset: 2px;
	}

	/* A column each, a long name wrapped in it rather than over its neighbor's. */
	.acts .name {
		inline-size: 4.8rem;
		white-space: normal;
		text-align: center;
		line-height: 1.15;
		font-size: 0.75rem;
	}

	/* On one line from the circle's left, as wide as the row lets it: a long field is cut, never its time. */
	.acts .primary .name {
		inset-inline-start: 0;
		transform: none;
		inline-size: max-content;
		min-inline-size: 100%;
		white-space: nowrap;
		font-size: 0.95rem;
		font-weight: 600;
	}

	.of {
		display: inline-block;
		max-inline-size: calc(100cqi - 20ch);
		overflow: hidden;
		text-overflow: ellipsis;
		vertical-align: bottom;
	}

	/* A tap that opens a sheet wears its `›` (app.css) beside the circle, in the gap, as the commands widget's do. */
	.command.round::after {
		position: absolute;
		inset-inline-start: 100%;
		inset-block-start: 50%;
		transform: translateY(-50%);
		margin: 0;
		font-size: 0.6rem;
	}

	.foot {
		display: grid;
		grid-template-columns: repeat(3, 1fr);
		gap: 0.5rem;
	}

	.big {
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 0.35rem;
		min-block-size: 5rem;
		background: var(--raised);
		border: 1px solid var(--rule);
		border-radius: 8px;
	}

	.big svg {
		inline-size: 2.4rem;
		block-size: 1.6rem;
	}

	.wide {
		grid-column: 1 / -1;
		flex-direction: row;
		min-block-size: 3rem;
	}

	.wide svg {
		inline-size: 1.4rem;
		block-size: 1.4rem;
		fill: none;
		stroke: var(--accent);
		stroke-width: 1.5;
		stroke-linecap: round;
		stroke-linejoin: round;
	}

	.mark {
		font-family: monospace;
		font-size: 1.3rem;
		line-height: 1.6rem;
		color: var(--accent);
	}
</style>
