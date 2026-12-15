<!--
	The retime widget (da_o6w23w0z), what «retime to…» opens for an entry. vividn, 2026-12-15: «we build a
	nice retime widget, that has a nowview and the time nudger, that let's you select when to retime to
	nicely».

	It points the page at the entry's own time (#lib/cursor.ts), so the nowview inside draws it as its
	selection and the nudger, collect's (`jog`, `earlier`), moves it, and any other way of choosing a time
	on the nowview does too. Confirm runs `retime <hid> -t <time>` and says that time; Cancel, the ×,
	Escape or the backdrop write nothing. Either way the page's selection goes back to what it was.
-->
<script lang="ts" module>
	import { writable } from 'svelte/store';

	/** The entry being retimed, by hid; none while the widget is shut. */
	const retiming = writable<string | null>(null);

	/** Open the retime widget on an entry. */
	export const openRetime = (hid: string): void => retiming.set(hid);
</script>

<script lang="ts">
	import { untrack } from 'svelte';
	import { get } from 'svelte/store';
	import Sheet from '#lib/Sheet.svelte';
	import { earlier, jog } from '#lib/CollectWhen.svelte';
	import { act } from '#lib/act.ts';
	import { entrySpanArgv } from '#lib/calls.ts';
	import { cursor, dateLabel, pointAt, pointed, timeArg, type Cursor } from '#lib/cursor.ts';
	import { run } from '#lib/run.ts';
	import { epoch, press } from './engine.js';
	import NowviewWidget from './NowviewWidget.svelte';

	/** The page's selection before the widget took it, given back on close. */
	let before: Cursor | null = null;
	let open = $state(false);
	/** Each opening's own, so a read an earlier one started never points this one. */
	let opening = 0;
	/** The entry's time has landed: until then the selection is none, and nothing confirms. */
	let landed = $state(false);

	$effect(() => {
		const hid = $retiming;
		if (!hid) return;
		// Open already (another entry): the selection to give back is still the one from before the first.
		if (!untrack(() => open)) before = get(cursor);
		open = true;
		landed = false;
		cursor.set(null);
		const mine = ++opening;
		void run(entrySpanArgv(hid)).then((r) => {
			if (mine !== opening) return;
			const at = Date.parse(r.stdout.split('\n')[0]);
			// An entry that cannot be read (gone since) has nothing to retime.
			if (!Number.isFinite(at)) return close();
			pointAt({ at: new Date(at), step: 1 });
			landed = true;
		});
	});

	const pad = (n: number) => String(n).padStart(2, '0');
	// Absolute (`pointAt` above names no `rel`), so it holds still as the minutes pass.
	const to = $derived(landed ? $pointed?.at : undefined);
	const label = $derived(to ? [dateLabel(to), `${pad(to.getHours())}:${pad(to.getMinutes())}${to.getSeconds() ? `:${pad(to.getSeconds())}` : ''}`].filter(Boolean).join(' ') : '…');

	function close(): void {
		opening++;
		retiming.set(null);
		open = false;
		cursor.set(before);
	}

	function confirm(): void {
		const hid = get(retiming);
		if (!hid || !to) return;
		// `press` adds no pills, so the selection given back by `close` is not composed into it.
		void press(['retime', hid, '-t', timeArg(to)]);
		close();
	}
</script>

{#if open}
	<Sheet title="retime" bind:open onclose={close} data-retime={$retiming}>
		<div class="view"><NowviewWidget epoch={$epoch} /></div>
		<div class="when">
			<button type="button" use:act={'arm'} data-earlier="5" onclick={() => earlier(5)}>−5m</button>
			<button type="button" use:act={'arm'} data-earlier="1" onclick={() => earlier(1)}>−1m</button>
			<button type="button" class="nudger" data-nudger="at" data-pans="x" aria-label="time {label}: drag to nudge" onpointerdown={(e) => jog('time', e)}>‹ {label} ›</button>
			<button type="button" use:act={'arm'} data-later="1" onclick={() => earlier(-1)}>+1m</button>
			<button type="button" use:act={'arm'} data-later="5" onclick={() => earlier(-5)}>+5m</button>
		</div>
		<div class="acts">
			<button type="button" use:act={'show'} data-cancel onclick={close}>Cancel</button>
			<button type="button" class="go" use:act={'run'} data-confirm disabled={!to} onclick={confirm}>Retime to {label}</button>
		</div>
	</Sheet>
{/if}

<style>
	.view {
		display: flex;
		flex-direction: column;
	}

	/* The sheet's head names it already. */
	.view :global(section.pane > h2) {
		display: none;
	}

	.when,
	.acts {
		display: flex;
		gap: 0.4rem;
		margin-block-start: 0.5rem;
	}

	button {
		min-block-size: 44px;
		min-inline-size: 44px;
		background: var(--raised);
		border: 1px solid var(--rule);
		border-radius: 6px;
		font: inherit;
		color: var(--ink-bright);
		cursor: pointer;
	}

	.nudger {
		flex: 1;
		touch-action: none;
	}

	.acts button {
		flex: 1;
	}

	.go {
		background: var(--accent);
		border: none;
		color: var(--page);
		font-weight: bold;
	}
</style>
