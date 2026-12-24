<!--
	The retime widget (da_o6w23w0z), what the retime button opens for the entries selected. vividn, 2026-12-15: «we build a
	nice retime widget, that has a nowview and the time nudger, that let's you select when to retime to
	nicely».

	It points the page at the entry's own time, the earliest's of several (#lib/cursor.ts), so the nowview inside draws it as its
	selection and the nudger, collect's (`jog`, `earlier`), moves it, and any other way of choosing a time
	on the nowview does too. Confirm runs `retime <hid> -t <time>` and says that time, or for several
	`retime <hids> -r -t <±minutes>`, each moved by as much, since two of a field cannot share one time; Cancel, the ×,
	Escape or the backdrop write nothing. Either way the page's selection goes back to what it was.
-->
<script lang="ts" module>
	import { writable } from 'svelte/store';

	/** The entries being retimed, by hid; none while the widget is shut. */
	const retiming = writable<string[]>([]);

	/** Open the retime widget on entries. */
	export const openRetime = (hids: string[]): void => retiming.set(hids);
</script>

<script lang="ts">
	import { untrack } from 'svelte';
	import { get } from 'svelte/store';
	import Sheet from '#lib/Sheet.svelte';
	import { earlier, jog } from '#lib/CollectWhen.svelte';
	import { act } from '#lib/act.ts';
	import { entryTimesArgv } from '#lib/calls.ts';
	import { cursor, dateLabel, lengthArg, pointAt, pointed, timeArg, type Cursor } from '#lib/cursor.ts';
	import { run } from '#lib/run.ts';
	import { epoch, press } from './engine.js';
	import NowviewWidget from './NowviewWidget.svelte';

	/** The page's selection before the widget took it, given back on close. */
	let before: Cursor | null = null;
	let open = $state(false);
	/** Each opening's own, so a read an earlier one started never points this one. */
	let opening = 0;
	/** The entries' times once landed, earliest first: until then the selection is none, and nothing confirms. */
	let times = $state.raw<{ hid: string; at: number }[]>([]);

	$effect(() => {
		const hids = $retiming;
		if (!hids.length) return;
		// Open already (another entry): the selection to give back is still the one from before the first.
		if (!untrack(() => open)) before = get(cursor);
		open = true;
		times = [];
		cursor.set(null);
		const mine = ++opening;
		void run(entryTimesArgv(hids)).then((r) => {
			if (mine !== opening) return;
			// A timed hid's next line is its time; an untimed one's is the next hid.
			const lines = r.stdout.split('\n');
			const read = lines.flatMap((hid, i) => (lines[i + 1]?.includes('-') ? [{ hid, at: Date.parse(lines[i + 1]) }] : [])).sort((a, b) => a.at - b.at);
			// Entries that cannot be read (gone since) or have no time have nothing to retime.
			if (!read.length) return close();
			pointAt({ at: new Date(read[0].at), step: 1 });
			times = read;
		});
	});

	const pad = (n: number) => String(n).padStart(2, '0');
	// Absolute (`pointAt` above names no `rel`), so it holds still as the minutes pass.
	const to = $derived(times.length ? $pointed?.at : undefined);
	/** Several entries' shift, in whole minutes; null for one, which goes to the time itself. */
	const by = $derived(times.length > 1 && to ? Math.round((+to - times[0].at) / 60_000) : null);
	const label = $derived(to ? [dateLabel(to), `${pad(to.getHours())}:${pad(to.getMinutes())}${to.getSeconds() ? `:${pad(to.getSeconds())}` : ''}`].filter(Boolean).join(' ') : '…');

	function close(): void {
		opening++;
		retiming.set([]);
		open = false;
		cursor.set(before);
	}

	function confirm(): void {
		if (!to) return;
		// The one in front first, so none lands on the next one's time before that has left it.
		const order = by && by > 0 ? times.toReversed() : times;
		// `press` adds no pills, so the selection given back by `close` is not composed into it.
		void press(['retime', order.map((t) => t.hid).join(','), ...(by === null ? ['-t', timeArg(to)] : ['-r', '-t', `${by > 0 ? '+' : ''}${by}`])]);
		close();
	}
</script>

{#if open}
	<Sheet title="retime" bind:open onclose={close} data-retime={$retiming.join(',')}>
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
			<button type="button" class="go" use:act={'run'} data-confirm disabled={!to || by === 0} onclick={confirm}>Retime {by === null ? `to ${label}` : `${times.length} by ${by < 0 ? '−' : '+'}${lengthArg(Math.abs(by))}`}</button>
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
