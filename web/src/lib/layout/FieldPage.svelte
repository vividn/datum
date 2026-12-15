<!--
	A field's own page (da_27n2qu6u), what a field in the fields widget opens. vividn, 2026-12-11: «when you
	are in an existing field I want this to be a dedicated space to work on that field», and 2026-12-14:
	«show an embedded filtered tail/dayview (tabbed) widget underneath the field title / then underneath
	that have the logging section, which should have time controls, similar to the time section in the
	collect widget, but let's have it be horizontal instead (so -5m -1m <time nudger> clock icon. If this
	is a on/off or change, then have the dur section as well. Clicking the clock icon or the nudgers opens
	the more detailed time section downwards for more fine grained control / then have the buttons for
	logging».

	Its field is the bar's field pill while it is open, which is what filters the tail and what Analyze
	opens on. Its time and length are the page's selection (#lib/cursor.ts), collect's, so a press logs
	with the same pills a collect press does (`pressWithPills`), and the section below is collect's own.
-->
<script lang="ts">
	import { onDestroy, untrack } from 'svelte';
	import { get } from 'svelte/store';
	import CliPane from '#lib/CliPane.svelte';
	import CollectWhen, { earlier, jogBy, longer, nudge } from '#lib/CollectWhen.svelte';
	import { act } from '#lib/act.ts';
	import { fieldPill, setFieldPill } from '#lib/bar.ts';
	import { CLICK_SLOP } from '#lib/inspect.ts';
	import { cursor, lengthArg, pointed } from '#lib/cursor.ts';
	import { openField } from '#lib/fieldWidget.ts';
	import { pressArgv, typedState, type FieldButton } from '#lib/fields.ts';
	import { TAIL } from '#lib/panes.ts';
	import { pressWithPills } from './engine.js';
	import { openPlace } from './shell.js';

	let { button, about, epoch = 0, onback }: { button: FieldButton; about: string; epoch?: number; onback: () => void } = $props();

	const field = $derived(button.field);
	const kind = $derived(button.shape.kind);
	const mine = untrack(() => button);
	setFieldPill(mine.field, mine.color);
	onDestroy(() => get(fieldPill) === mine.field && setFieldPill(null));

	let view = $state<'tail' | 'dayview'>('tail');
	let open = $state(false);
	const timed = $derived(kind === 'on/off' || kind === 'change');

	const pad = (n: number) => String(n).padStart(2, '0');
	const atLabel = $derived.by(() => {
		const c = $pointed;
		if (!c) return 'now';
		return c.rel !== undefined && Number.isInteger(c.rel) ? `−${lengthArg(c.rel)}` : `${pad(c.at.getHours())}:${pad(c.at.getMinutes())}`;
	});
	const durLabel = $derived($cursor?.span ? `${$cursor.ahead ? '+' : ''}${lengthArg($cursor.span)}` : 'none');
	const now = $derived(button.current === true ? 'on' : (button.current ?? (kind === 'moment' ? '' : 'off')));

	/** A nudger: dragged, it moves the time or the length; tapped, it opens the section. */
	function jog(which: 'time' | 'dur', down: PointerEvent) {
		const was = get(pointed) ?? { at: new Date(), rel: 0 };
		let moved = false;
		const move = (e: PointerEvent) => {
			const dx = e.clientX - down.clientX;
			if (e.pointerId !== down.pointerId || (!moved && Math.abs(dx) < CLICK_SLOP)) return;
			moved = true;
			nudge(which, was, jogBy(dx));
		};
		const end = (e: PointerEvent) => {
			if (e.pointerId !== down.pointerId) return;
			removeEventListener('pointermove', move);
			removeEventListener('pointerup', end);
			removeEventListener('pointercancel', end);
			if (!moved && e.type === 'pointerup') open = true;
		};
		addEventListener('pointermove', move);
		addEventListener('pointerup', end);
		addEventListener('pointercancel', end);
	}

	/** What each button logs: a moment's MOMENT, ON and OFF, a change's every state. */
	const logs = $derived.by((): { label: string; argv: string[]; color?: string }[] => {
		if (kind === 'on/off') return [{ label: 'ON', argv: ['on', field] }, { label: 'OFF', argv: ['off', field] }];
		if (button.shape.kind === 'change') return button.shape.states.map((s) => ({ label: s, argv: ['change', field, typedState(button, s)], color: button.stateColors[s] }));
		return [{ label: kind === 'allday' ? 'ALL DAY' : kind.toUpperCase(), argv: pressArgv(button) }];
	});

	const CONFIGURE = [
		{ label: 'Appearance', tab: 'basics' },
		{ label: 'Aliases', tab: 'aliases' },
		{ label: 'Kind and data', tab: 'data' }
	] as const;

	function analyze(): void {
		setFieldPill(field, button.color);
		void openPlace('dayview');
	}
	function entries(): void {
		setFieldPill(field, button.color);
		void openPlace('tail');
	}
</script>

{#snippet row(name: 'at' | 'dur', label: string)}
	<div class="when" data-row={name}>
		<span class="said">{name.toUpperCase()}</span>
		{#if name === 'at'}
			<button type="button" use:act={'arm'} data-earlier="5" onclick={() => earlier(5)}>−5m</button>
			<button type="button" use:act={'arm'} data-earlier="1" onclick={() => earlier(1)}>−1m</button>
		{:else}
			<button type="button" use:act={'arm'} data-longer="1" onclick={() => longer(1)}>1m</button>
			<button type="button" use:act={'arm'} data-longer="5" onclick={() => longer(5)}>5m</button>
		{/if}
		<button type="button" class="nudger" data-nudger={name} data-pans="x" aria-label="{name} {label}: drag to nudge" onpointerdown={(e) => jog(name === 'at' ? 'time' : 'dur', e)}
			>‹ {label} ›</button
		>
		<button type="button" class="clock" use:act={'show'} data-clock={name} aria-expanded={open} aria-label="more time options" onclick={() => (open = !open)}>⏲</button>
	</div>
{/snippet}

<div class="page" data-field-page={field}>
	<button type="button" class="back" use:act={'show'} onclick={onback}>‹ Fields</button>
	<header>
		<span class="dot" style:background={button.color}></span>
		<h3>{field}</h3>
		<span class="tag">{kind === 'allday' ? 'all day' : kind}</span>
	</header>
	<p class="state" data-state>{[now, about].filter(Boolean).join(' · ')}</p>

	<div class="views">
		<div class="tabs" role="tablist">
			{#each ['tail', 'dayview'] as const as v (v)}
				<button type="button" role="tab" data-view={v} aria-selected={view === v} onclick={() => (view = v)}>{v}</button>
			{/each}
		</div>
		<div class="view" data-shows={view}>
			{#if view === 'tail'}
				<CliPane spec={TAIL} {epoch} />
			{:else}
				<CliPane spec={{ title: 'dayview', argv: ['dayview', field] }} {epoch} />
			{/if}
		</div>
	</div>

	{@render row('at', atLabel)}
	{#if timed}{@render row('dur', durLabel)}{/if}
	{#if open}
		<div class="more" data-more-time><CollectWhen shown wide noLength={!timed} onshown={(o) => (open = o)} /></div>
	{/if}

	<div class="logs">
		{#each logs as l (l.label)}
			<button type="button" class="log" use:act={'run'} data-log={l.label} style:--c={l.color ?? button.color} onclick={() => pressWithPills(l.argv, undefined, [], true)}>{l.label}</button>
		{/each}
	</div>

	<h4>configure {field}</h4>
	{#each CONFIGURE as c (c.tab)}
		<button type="button" class="row" use:act={'open'} data-configure={c.tab} onclick={() => openField(field, null, { brought: true, tab: c.tab })}>{c.label}</button>
	{/each}
	<button type="button" class="row" use:act={'open'} data-configure="entries" onclick={entries}>Entries</button>
	<button type="button" class="analyze" use:act={'show'} data-analyze onclick={analyze}>Analyze {field} →</button>
</div>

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
		gap: 0.5rem;
	}

	h3 {
		margin: 0;
		font-size: 1.2rem;
		color: var(--ink-bright);
	}

	.dot {
		inline-size: 0.8rem;
		block-size: 0.8rem;
		border-radius: 50%;
	}

	.tag {
		border: 1px solid var(--rule);
		border-radius: 999px;
		padding: 0 0.5rem;
		font-size: 0.7rem;
		color: var(--muted);
	}

	.state {
		margin: 0;
		color: var(--quiet);
		font-size: 0.75rem;
	}

	.views {
		border: 1px solid var(--rule);
		border-radius: 6px;
	}

	.tabs {
		display: flex;
		border-block-end: 1px solid var(--rule);
	}

	.tabs button {
		flex: 1;
		min-block-size: 36px;
		background: none;
		border: none;
		color: var(--muted);
	}

	.tabs button[aria-selected='true'] {
		color: var(--ink-bright);
		box-shadow: inset 0 -2px var(--accent);
	}

	.view {
		display: flex;
		flex-direction: column;
		block-size: 15rem;
	}

	.when {
		display: flex;
		align-items: center;
		gap: 0.4rem;
	}

	.said {
		inline-size: 2.5rem;
		font-size: 0.7rem;
		letter-spacing: 0.06em;
		color: var(--muted);
	}

	.when button {
		min-block-size: 36px;
		min-inline-size: 44px;
		background: var(--raised);
		border: 1px solid var(--rule);
		border-radius: 6px;
	}

	.when .nudger {
		flex: 1;
		touch-action: none;
	}

	.more {
		position: relative;
		block-size: 216px;
	}

	.logs {
		display: flex;
		flex-wrap: wrap;
		gap: 0.5rem;
	}

	.log {
		flex: 1 1 6rem;
		min-block-size: 48px;
		background: var(--c);
		border: none;
		border-radius: 6px;
		color: var(--page);
		font-weight: bold;
	}

	h4 {
		margin: 0.5rem 0 0;
		font-size: 0.75rem;
		font-weight: normal;
		letter-spacing: 0.06em;
		text-transform: uppercase;
		color: var(--muted);
	}

	.row {
		min-block-size: 44px;
		background: none;
		border: none;
		border-block-end: 1px solid var(--rule);
		text-align: start;
	}

	.analyze {
		min-block-size: 48px;
		background: var(--track);
		border: none;
		border-radius: 6px;
		color: var(--page);
	}
</style>
