<!--
	The time picker (da-m4w0s, da_k9wo9i8o): a tap on the plain clock (TimeBubble.svelte), or on collect's
	`time`. vividn, 2026-12-22: «tapping the clock bubble should open a nice time picker, which let's you
	quickly choose a time, there should also be some quick buttons in here to bump it by 1/5/15 minutes in
	either direction, and the getting the last set time, or the times of recent and recently edited entries
	quickly here too», and «make the now button yellow». A sheet from the foot on a phone, a dialog on a wide
	screen. Everything in it moves the time it shows; only «Set» points the page there (`pointTo`).

	A typed time is read by the CLI, as `-t` reads it (`readTime`, the
	parser no TypeScript copies), so `9:15pm` and `yesterday 10am` move the
	hand, the second with its day. The face is 24 hours on two rings, as a
	phone's is: 1 to 12 outside, 13 to 23 and 00 inside. A hand let go on an
	hour goes on to the minutes, and drops the seconds; a recent time keeps its
	own, so an entry can start on the second another ended. Escape, the ×,
	Cancel or a tap outside picks nothing.
-->
<script lang="ts">
	import { stepped } from '#lib/back.ts';
	import { onMount } from 'svelte';
	import { get } from 'svelte/store';
	import { dayOf, pointTo, showDate } from './CollectWhen.svelte';
	import { act } from './act.js';
	import { entryTimesArgv } from './calls.js';
	import { dateLabel, localTime } from './clock.js';
	import { dateLabel as dayLabel, lastSet, pickTime, pillSections, pointed } from './cursor.js';
	import { NEUTRAL } from './fields.js';
	import { fields } from './layout/engine.js';
	import { run } from './run.js';
	import { tailListing, type TailRow } from './tail.js';
	import { readTime } from './timeRead.js';

	const MINUTE = 60_000;
	let dialog: HTMLDialogElement;
	let face: SVGSVGElement;
	let box: HTMLInputElement;
	let dateInput: HTMLInputElement;
	const floored = (ms: number, unit: number) => new Date(Math.floor(ms / unit) * unit);
	const nowMinute = () => floored(Date.now(), MINUTE);
	/** The time shown: the one pointed at when it opened, or now. */
	let value = $state.raw(get(pointed)?.at ?? nowMinute());
	let mode = $state<'hours' | 'minutes'>('hours');
	const pad = (n: number) => String(n).padStart(2, '0');
	/** `HH:MM`, its seconds when it has any, as the time pill says it. */
	const spell = (d: Date) => pillSections(d).at(-1)!.text;
	let typed = $state(spell(get(pointed)?.at ?? nowMinute()));
	let bad = $state(false);
	/** The reads of the box: a later one, or the hand, wins. */
	let reads = 0;

	let timer: ReturnType<typeof setTimeout> | undefined;
	onMount(() => {
		dialog.showModal();
		// Typed into at once with a keyboard; on a phone the box would bring its own up over the sheet.
		if (matchMedia('(pointer: fine)').matches) box.select();
		void readRecent().catch(() => {});
		// Closed with a read pending or in flight: neither lands.
		return () => (clearTimeout(timer), reads++);
	});

	/** The box read as `-t` reads it; the hand goes there. */
	async function read(): Promise<boolean> {
		const said = typed.trim();
		const mine = ++reads;
		if (!said) return false;
		const ms = (await readTime(said))?.at ?? null;
		if (reads !== mine) return false;
		bad = ms === null;
		if (ms !== null) value = new Date(ms);
		return ms !== null;
	}

	/** Show `next`, dropping whatever is typed. */
	function show(next: Date) {
		clearTimeout(timer);
		value = next;
		typed = spell(next);
		bad = false;
		reads++;
	}
	/** The hand moved: the time it names, on the same day. */
	function set(h: number, m: number) {
		const next = new Date(value);
		next.setHours(h, m, 0, 0);
		show(next);
	}

	/** A time to choose again, and the entry's it is; a period's is its `start` or its `end`. */
	type Recent = { at: Date; field?: string; edge?: 'start' | 'end' };
	/** How many times each of the entries' two rows offers, and the entries read for them, some of them untimed. */
	const EACH = 5;
	const READ = 15;
	let recent = $state.raw<Record<'last set' | 'recent' | 'edited', Recent[]>>({ 'last set': lastSet ? [{ at: lastSet }] : [], recent: [], edited: [] });

	/** The times of the newest entries, then of the last written, each newest first and none twice. */
	async function readRecent() {
		const [newest, written] = await Promise.all([tailListing({ count: READ, until: 'now' }), tailListing({ count: READ, metric: 'modify' })]);
		const hids = written.rows.map((r) => r.hid).reverse();
		// A listing by `modify` says in `time` when each was written, so its own time is asked for; `time_uncertainty` is its own.
		const lines = hids.length ? (await run(entryTimesArgv(hids))).stdout.split('\n') : [];
		// A timed hid's next line is its time; an untimed one's is the next hid, which `Date.parse` may read as a date too.
		const at = new Map(lines.flatMap((hid, i) => (lines[i + 1]?.includes('-') ? [[hid, Date.parse(lines[i + 1])] as const] : [])));

		const seen = new Set(lastSet ? [spell(lastSet) + lastSet.toDateString()] : []);
		const some = (all: Recent[]) => {
			const out: Recent[] = [];
			for (const r of all) {
				const key = spell(r.at) + r.at.toDateString();
				if (out.length < EACH && !seen.has(key)) (seen.add(key), out.push(r));
			}
			return out;
		};
		const times = ({ field, dur_seconds: dur }: TailRow, end: number): Recent[] =>
			dur ? [{ at: floored(end, 1000), field, edge: 'end' }, { at: floored(end - dur * 1000, 1000), field, edge: 'start' }] : [{ at: floored(end, 1000), field }];
		const timed = newest.rows.filter((r) => r.time && r.time_metric === 'occur' && !r.time_uncertainty);
		recent = {
			...recent,
			recent: some(timed.flatMap((r) => times(r, Date.parse(r.time!))).sort((a, b) => +b.at - +a.at)),
			edited: some([...written.rows].reverse().flatMap((r) => (at.has(r.hid) && !r.time_uncertainty ? times(r, at.get(r.hid)!) : [])))
		};
	}

	const R_OUT = 80;
	const R_IN = 54;
	const hour = $derived(value.getHours());
	const minute = $derived(value.getMinutes());
	/** Degrees clockwise from 12 and the radius the hand reaches. */
	const hand = $derived(mode === 'hours' ? { deg: (hour % 12) * 30, r: hour === 0 || hour > 12 ? R_IN : R_OUT } : { deg: minute * 6, r: R_OUT });
	const tip = $derived({ x: hand.r * Math.sin((hand.deg * Math.PI) / 180), y: -hand.r * Math.cos((hand.deg * Math.PI) / 180) });
	const spot = (i: number, r: number) => ({ x: r * Math.sin((i * Math.PI) / 6), y: -r * Math.cos((i * Math.PI) / 6) });

	/** Where a press on the face is: its angle and how far out. */
	function pointer(e: PointerEvent) {
		const box = face.getBoundingClientRect();
		const [x, y] = [((e.clientX - box.left) / box.width) * 200 - 100, ((e.clientY - box.top) / box.height) * 200 - 100];
		const deg = ((Math.atan2(x, -y) * 180) / Math.PI + 360) % 360;
		return { deg, r: Math.hypot(x, y) };
	}
	function choose(e: PointerEvent) {
		const { deg, r } = pointer(e);
		if (mode === 'minutes') return set(hour, Math.round(deg / 6) % 60);
		const i = Math.round(deg / 30) % 12;
		set(r < (R_IN + R_OUT) / 2 ? (i === 0 ? 0 : i + 12) : i === 0 ? 12 : i, minute);
	}
	let pressing = false;
	function down(e: PointerEvent) {
		pressing = true;
		face.setPointerCapture?.(e.pointerId);
		choose(e);
	}
	const move = (e: PointerEvent) => pressing && choose(e);
	function up() {
		if (!pressing) return;
		pressing = false;
		if (mode === 'hours') mode = 'minutes';
	}

	function typing() {
		bad = false;
		clearTimeout(timer);
		timer = setTimeout(() => void read(), 120);
	}

	/** Set: the box read first when it says something the hand does not. */
	async function done() {
		clearTimeout(timer);
		if (typed.trim() !== spell(value) && !(await read())) return void (bad = true);
		pointTo(value);
		dialog.close();
	}

	/** A press began outside the sheet, on its backdrop. */
	let outside = false;
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog
	class="picker"
	data-time-picker
	aria-label="choose a time"
	bind:this={dialog}
	{@attach stepped}
	onclose={() => pickTime.set(false)}
	onpointerdown={(e) => (outside = e.target === dialog)}
	onclick={(e) => outside && e.target === dialog && dialog.close()}
>
	<form method="dialog" onsubmit={(e) => (e.preventDefault(), void done())}>
		<div class="head">
			<button type="button" class="day" data-picker-date use:act={'show'} aria-label="date {dateLabel(localTime(value))}: change" onclick={() => showDate(dateInput, value)}
				>{dateLabel(localTime(value))} ▾</button
			>
			<input type="date" tabindex="-1" aria-label="date" bind:this={dateInput} onchange={() => show(dayOf(dateInput, value) ?? value)} />
			<button type="button" class="now" data-picker-now onclick={() => show(nowMinute())}>now</button>
			<button type="button" class="close" aria-label="close" onclick={() => dialog.close()}>×</button>
		</div>
		<div class="modes">
			<button type="button" data-picker-mode="hours" aria-pressed={mode === 'hours'} onclick={() => (mode = 'hours')}>{pad(hour)}</button>:<button
				type="button"
				data-picker-mode="minutes"
				aria-pressed={mode === 'minutes'}
				onclick={() => (mode = 'minutes')}>{pad(minute)}</button
			>{#if value.getSeconds()}<small>:{pad(value.getSeconds())}</small>{/if}
		</div>
		<div class="bumps">
			{#each [-15, -5, -1, 1, 5, 15] as by (by)}
				<button type="button" data-bump={by} aria-label="{Math.abs(by)} minutes {by < 0 ? 'earlier' : 'later'}" onclick={() => show(new Date(+value + by * MINUTE))}
					>{by < 0 ? '−' : '+'}{Math.abs(by)}</button
				>
			{/each}
		</div>
		<!-- svelte-ignore a11y_no_static_element_interactions -->
		<svg class="face" viewBox="-100 -100 200 200" bind:this={face} data-picker-face={mode} onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}>
			<circle class="dial" r="98" />
			<line class="hand" data-hand={mode} data-deg={hand.deg} x1="0" y1="0" x2={tip.x} y2={tip.y} />
			<circle class="knob" cx={tip.x} cy={tip.y} r="13" />
			<circle class="pin" r="3" />
			{#each Array.from({ length: 12 }, (_, i) => i) as i (i)}
				{#if mode === 'hours'}
					{@const o = spot(i, R_OUT)}
					{@const n = spot(i, R_IN)}
					<text x={o.x} y={o.y} class:on={hour === (i || 12)}>{i || 12}</text>
					<text class="inner" x={n.x} y={n.y} class:on={hour === (i ? i + 12 : 0)}>{i ? i + 12 : '00'}</text>
				{:else}
					{@const o = spot(i, R_OUT)}
					<text x={o.x} y={o.y} class:on={minute === i * 5}>{pad(i * 5)}</text>
				{/if}
			{/each}
		</svg>
		<input
			data-picker-typed
			bind:this={box}
			bind:value={typed}
			oninput={typing}
			aria-label="a time, as -t reads it"
			aria-invalid={bad || undefined}
			spellcheck="false"
			autocapitalize="none"
			autocomplete="off"
			autocorrect="off"
			placeholder="9:15am"
		/>
		<!-- The entries' two rows whatever they hold, so nothing moves under a finger as they are read. -->
		<div class="recents">
			{#each Object.entries(recent).filter(([kind, times]) => kind !== 'last set' || times.length) as [kind, times] (kind)}
				<span class="kind">{kind}</span>
				<div class="times" data-recents={kind}>
					{#each times as { at, field, edge } (+at)}
						{@const day = dayLabel(at)}
						<button type="button" data-recent={edge ?? 'at'} onclick={() => show(at)}
							>{#if day}<span class="edge">{day}</span>{/if}{spell(at)}{#if field}<span class="field" style:--pill={$fields.find((f) => f.field === field)?.color ?? NEUTRAL}
									>{field}</span
								>{/if}{#if edge}<span class="edge">{edge}</span>{/if}</button
						>
					{/each}
				</div>
			{/each}
		</div>
		<div class="buttons">
			<button type="button" data-picker-cancel onclick={() => dialog.close()}>Cancel</button>
			<button type="submit" data-picker-set use:act={'arm'}>Set {spell(value)}</button>
		</div>
	</form>
</dialog>

<style>
	.picker {
		width: min(23rem, calc(100vw - 2rem));
		max-height: calc(100dvh - 2rem);
		box-sizing: border-box;
		padding: 0.8rem;
		background: var(--ground);
		color: var(--ink-bright);
		border: 1px solid var(--accent);
		border-radius: 10px;
		font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
	}

	/* A phone's: a sheet from the foot (PHONE_WIDTH, defaults.ts). */
	@media (max-width: 720px) {
		.picker {
			width: 100%;
			max-width: none;
			margin-block-end: 0;
			padding-block-end: calc(0.8rem + env(safe-area-inset-bottom));
			border-width: 1px 0 0;
			border-radius: 14px 14px 0 0;
		}
	}

	.picker::backdrop {
		background: rgb(0 0 0 / 0.6);
	}

	form {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 0.5rem;
	}

	button {
		box-sizing: border-box;
		min-block-size: 44px;
		background: var(--raised);
		color: inherit;
		border: 1px solid var(--rule);
		border-radius: 10px;
		padding: 0 0.7rem;
		font: inherit;
		white-space: nowrap;
		cursor: pointer;
		touch-action: manipulation;
	}

	.head,
	.bumps,
	.buttons {
		position: relative;
		display: flex;
		gap: 0.4rem;
		align-self: stretch;
	}

	/* The nowview's now (NowviewWidget.svelte). */
	.now {
		background: #ffcc00;
		border-color: #ffcc00;
		color: #000000;
		font-weight: 600;
	}

	.close {
		min-inline-size: 44px;
		margin-inline-start: auto;
		background: none;
		border: none;
		font-size: 1.4rem;
	}

	/* Not seen: the date button opens its picker, which stands by it. */
	input[type='date'] {
		position: absolute;
		inset: auto auto 0 0;
		inline-size: 1px;
		block-size: 1px;
		padding: 0;
		border: none;
		opacity: 0;
		pointer-events: none;
	}

	.bumps button {
		flex: 1;
		padding: 0;
	}

	[data-picker-typed] {
		width: 100%;
		min-block-size: 40px;
		box-sizing: border-box;
		background: var(--raised);
		color: var(--ink);
		border: 1px solid var(--rule);
		border-radius: 10px;
		padding: 0.3rem 0.4rem;
		font: inherit;
		text-align: center;
		color-scheme: dark;
	}

	[data-picker-typed]:focus {
		outline: 1px solid var(--accent);
		outline-offset: -1px;
	}

	[data-picker-typed][aria-invalid] {
		outline: 1px solid var(--warn);
	}

	.modes {
		font-size: 2.6rem;
		line-height: 1.1;
		display: flex;
		align-items: center;
	}

	.modes button {
		color: var(--muted);
		background: none;
		border: none;
		padding: 0 0.2rem;
	}

	.modes button[aria-pressed='true'] {
		color: var(--ink-bright);
		background: var(--raised);
	}

	.modes small {
		font-size: 0.5em;
		color: var(--muted);
	}

	.face {
		width: min(100%, 14rem, 32dvh);
		touch-action: none;
		cursor: pointer;
	}
	.dial {
		fill: var(--raised);
	}

	.hand {
		stroke: var(--accent);
		stroke-width: 2;
	}

	.knob,
	.pin {
		fill: var(--accent);
	}

	text {
		fill: var(--ink);
		font-size: 13px;
		text-anchor: middle;
		dominant-baseline: central;
		pointer-events: none;
	}

	text.inner {
		fill: var(--muted);
		font-size: 10px;
	}

	text.on {
		fill: var(--ground);
	}

	.recents {
		align-self: stretch;
		display: grid;
		grid-template-columns: auto minmax(0, 1fr);
		align-items: center;
		gap: 0.3rem 0.5rem;
		font-size: 0.85rem;
	}

	.kind,
	.edge {
		color: var(--muted);
		font-size: 0.75rem;
	}

	.times {
		display: flex;
		gap: 0.4rem;
		min-block-size: 44px;
		overflow-x: auto;
		scrollbar-width: none;
	}

	.times button {
		flex: none;
		display: flex;
		align-items: center;
		gap: 0.4rem;
	}

	/* A field's pill, as the bar's (Pill.svelte), but no button: the time's is. */
	.field {
		max-inline-size: 9rem;
		overflow: hidden;
		text-overflow: ellipsis;
		padding: 0.15rem 0.5rem;
		border-radius: 999px;
		background: var(--pill);
		color: var(--page);
	}

	/* In reach on a screen too short for the sheet, which scrolls under it. */
	.buttons {
		position: sticky;
		inset-block-end: 0;
		background: var(--ground);
		justify-content: flex-end;
	}

	.buttons button[type='submit'] {
		border-color: var(--accent);
	}
</style>
