<!--
	THE TIME MENU, a mantle clock (da_zceqyelw) that a tap on the time control (TimeBubble.svelte) opens over it. vividn,
	2026-12-28: «a little mantle clock that pops up out of the time control. So it has a circular clock in the center with
	then a nice outline that bows outward at the base», the base a row of buttons over each of the date, time and dur
	controls. In its corners «last», back through the times chosen, and «at», which «turns the clock face into a
	rectangle» of recent entries, whose times (and lengths) a tap takes.

	Every change is the page's time at once: there is no Set and no Cancel. A tap outside or Escape closes it, and the now
	button is the undo. It is no modal, since the controls under it stay in use: its backdrop takes the taps on the rest.

	A typed time is read by the CLI, as `-t` reads it (`readTime`, the parser no TypeScript copies), so `9:15pm` and
	`yesterday 10am` work. The face is 24 hours on two rings, as a phone's is: 1 to 12 outside, 13 to 23 and 00 inside. A
	hand let go on an hour goes on to the minutes, and on a minute back to the hours.
-->
<script lang="ts">
	import { stepped } from '#lib/back.ts';
	import { onMount } from 'svelte';
	import { now } from './clock.js';
	import { cursor, dateLabel, dayWord, lengthArg, pickTime, pillSections, pointAt, pointed, setTimes, wholeDay } from './cursor.js';
	import { NEUTRAL } from './fields.js';
	import { fields } from './layout/engine.js';
	import { tailListing } from './tail.js';
	import { readTime } from './timeRead.js';
	import { bumpDay, bumpLength, bumpTime, flip, pointTo, setMoment } from './when.js';

	const MINUTE = 60_000;
	let face = $state<SVGSVGElement>();
	let box = $state<HTMLInputElement>();
	const floored = (ms: number, unit: number) => new Date(Math.floor(ms / unit) * unit);
	/** The time chosen, or now. */
	const value = $derived($wholeDay ?? $pointed?.at ?? floored(+$now, MINUTE));
	/** `HH:MM`, its seconds when it has any, as the time pill says it. */
	const spell = (d: Date) => pillSections(d).at(-1)!.text;
	const close = () => pickTime.set(false);

	/** What is typed in the box, until it is left or the time moves otherwise. */
	let typed = $state<string | null>(null);
	let bad = $state(false);
	let timer: ReturnType<typeof setTimeout> | undefined;
	/** The reads of the box: a later one, or any other change of the time, wins. */
	let reads = 0;
	/** The time is moved by the box itself. */
	let own = false;
	/** The times «last» has yet to go back through, once it has begun; any other change begins it anew. */
	let walk = $state.raw<Date[] | null>(null);
	/** The time «last» put there. */
	let walked: number | undefined;
	onMount(() => {
		const was = document.activeElement;
		// Typed into at once with a keyboard; on a phone the box would bring its own up.
		const keys = matchMedia('(pointer: fine)').matches;
		if (keys) box?.select();
		const off = cursor.subscribe((c) => {
			if (+(c?.at ?? 0) !== walked) walk = null;
			if (own) return;
			clearTimeout(timer);
			timer = undefined;
			typed = null;
			bad = false;
			reads++;
		});
		return () => {
			off();
			// Typed just before the close, it still counts.
			if (timer) void read();
			if (keys && was instanceof HTMLElement) was.focus();
		};
	});

	function typing(e: Event & { currentTarget: HTMLInputElement }) {
		typed = e.currentTarget.value;
		bad = false;
		clearTimeout(timer);
		timer = setTimeout(() => void read(), 120);
	}
	/** The box read as `-t` reads it, and the time put there. */
	async function read() {
		clearTimeout(timer);
		timer = undefined;
		const said = typed?.trim();
		const mine = ++reads;
		if (!said) return;
		const got = await readTime(said);
		if (reads !== mine) return;
		bad = !got;
		if (!got) return;
		own = true;
		pointTo(new Date(got.at));
		own = false;
	}
	async function entered(e: SubmitEvent) {
		e.preventDefault();
		await read();
		if (!bad) close();
	}
	async function left() {
		if (timer) await read();
		if (!bad) typed = null;
	}

	const lasts = $derived(walk ?? $setTimes.filter((t) => +t !== +($pointed?.at ?? 0)));
	function last() {
		const [to, ...rest] = lasts;
		walked = +to;
		walk = rest;
		pointTo(to);
	}

	/** The entries «at» lists, and how many are read for them, some untimed. */
	const READ = 40;
	type Row = { hid: string; at: Date; span?: number; field: string; state: string | null };
	let rows = $state.raw<Row[] | null>(null);
	async function list() {
		if (rows) return void (rows = null);
		const { rows: all } = await tailListing({ count: READ, until: 'now' });
		rows = all
			.filter((r) => r.time && r.time_metric === 'occur' && !r.time_uncertainty)
			.map((r) => ({ hid: r.hid, at: floored(Date.parse(r.time!), 1000), span: r.dur_seconds ? r.dur_seconds / 60 : undefined, field: r.field, state: r.state_label }));
	}
	/** An entry's time, and its length where it has one. */
	function take({ at, span }: Row) {
		pointTo(at);
		if (!span) return;
		setMoment(false);
		pointAt({ at, step: 1, span });
	}

	const R_OUT = 80;
	const R_IN = 54;
	let mode = $state<'hours' | 'minutes'>('hours');
	const hour = $derived(value.getHours());
	const minute = $derived(value.getMinutes());
	const pad = (n: number) => String(n).padStart(2, '0');
	const spot = (deg: number, r: number) => ({ x: r * Math.sin((deg * Math.PI) / 180), y: -r * Math.cos((deg * Math.PI) / 180) });
	const hands = $derived({ hours: spot(hour * 30, hour === 0 || hour > 12 ? R_IN : R_OUT), minutes: spot(minute * 6, R_OUT) });

	function choose(e: PointerEvent) {
		const at = face!.getBoundingClientRect();
		const [x, y] = [((e.clientX - at.left) / at.width) * 200 - 100, ((e.clientY - at.top) / at.height) * 200 - 100];
		const deg = ((Math.atan2(x, -y) * 180) / Math.PI + 360) % 360;
		const i = Math.round(deg / 30) % 12;
		const inner = Math.hypot(x, y) < (R_IN + R_OUT) / 2;
		const next = new Date(value);
		if (mode === 'minutes') next.setHours(hour, Math.round(deg / 6) % 60, 0, 0);
		else next.setHours(inner ? (i ? i + 12 : 0) : i || 12, minute, 0, 0);
		if (!$pointed || $wholeDay || +next !== +value) pointTo(next);
	}
	let pressing = false;
	function down(e: PointerEvent) {
		pressing = true;
		face!.setPointerCapture(e.pointerId);
		choose(e);
	}
	const move = (e: PointerEvent) => pressing && choose(e);
	function up() {
		if (!pressing) return;
		pressing = false;
		mode = mode === 'hours' ? 'minutes' : 'hours';
	}

	const span = $derived($cursor?.span ?? 0);
	const steps = $derived(span > 120 ? [30, 15] : span > 30 ? [15, 5] : [5, 1]);
</script>

<svelte:window onkeydowncapture={(e) => e.key === 'Escape' && (e.preventDefault(), e.stopPropagation(), close())} />

{#snippet bump(kind: string, by: number, says: string, label: string, onclick: () => void)}
	<button type="button" data-bump="{kind}:{by}" aria-label={label} onmousedown={(e) => e.preventDefault()} {onclick}>{says}</button>
{/snippet}

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="backdrop" data-own-gestures onclick={close}></div>
<dialog open data-time-picker={rows ? 'list' : 'face'} data-own-gestures aria-label="choose a time" {@attach stepped} onclose={close}>
	<svg class="case" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true"
		><path d={rows ? 'M0 100V0H100V100Z' : 'M0 100V60C0 50 13 53 13 35C13 12 30 0 50 0S87 12 87 35C87 53 100 50 100 60V100Z'} /></svg
	>
	<div class="top">
		{#if rows}
			<div class="list" {@attach (el) => void (el.scrollTop = el.scrollHeight)}>
				{#each rows as row (row.hid)}
					{@const day = dateLabel(row.at)}
					<button type="button" data-recent={row.hid} aria-pressed={+row.at === +value && row.span === $cursor?.span && !$cursor?.ahead} onclick={() => take(row)}
						><span class="when">{#if day}<small>{day}</small>{/if}{spell(row.at)}</span><span
							class="field"
							style:--pill={$fields.find((f) => f.field === row.field)?.color ?? NEUTRAL}>{row.field}</span
						>{#if row.state}<span class="state">{row.state}</span>{/if}{#if row.span}<small class="length">{lengthArg(row.span)}</small>{/if}</button
					>
				{:else}
					<p>no entries with a time yet</p>
				{/each}
			</div>
		{:else}
			<!-- svelte-ignore a11y_no_static_element_interactions -->
			<svg class="face" viewBox="-100 -100 200 200" bind:this={face} data-picker-face={mode} onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}>
				<circle class="dial" r="98" />
				{#if !$wholeDay}
					{#each ['hours', 'minutes'] as const as which (which)}
						<g class:rest={which !== mode}>
							<line x1="0" y1="0" x2={hands[which].x} y2={hands[which].y} />
							{#if which === mode}<circle class="knob" cx={hands[which].x} cy={hands[which].y} r="13" />{/if}
						</g>
					{/each}
				{/if}
				{#each Array.from({ length: 12 }, (_, i) => i) as i (i)}
					{@const o = spot(i * 30, R_OUT)}
					{@const n = spot(i * 30, R_IN)}
					{#if mode === 'hours'}
						<text x={o.x} y={o.y} class:on={!$wholeDay && hour === (i || 12)}>{i || 12}</text>
						<text class="inner" x={n.x} y={n.y} class:on={!$wholeDay && hour === (i ? i + 12 : 0)}>{i ? i + 12 : '00'}</text>
					{:else}
						<text x={o.x} y={o.y} class:on={!$wholeDay && minute === i * 5}>{pad(i * 5)}</text>
					{/if}
				{/each}
			</svg>
			<form onsubmit={entered}>
				<input
					data-picker-typed
					bind:this={box}
					value={typed ?? ($wholeDay ? '' : spell(value))}
					placeholder={$wholeDay ? dayWord($wholeDay) : '9:15am'}
					oninput={typing}
					onfocus={(e) => e.currentTarget.select()}
					onblur={left}
					aria-label="a time, as -t reads it"
					aria-invalid={bad || undefined}
					enterkeyhint="done"
					spellcheck="false"
					autocapitalize="none"
					autocomplete="off"
					autocorrect="off"
				/>
			</form>
		{/if}
		<button type="button" class="corner" data-picker-last disabled={!lasts.length} onclick={last}
			>last{#if lasts.length}:<b>{#if dateLabel(lasts[0])}<small>{dateLabel(lasts[0])}</small>{/if}{spell(lasts[0])}</b>{/if}</button
		>
		<button type="button" class="corner at" data-picker-at aria-label={rows ? 'the clock face' : 'times of recent entries'} onclick={() => void list().catch(() => {})}>{rows ? 'clock' : 'at'}</button>
	</div>
	<div class="base">
		<button type="button" class="flip" data-picker-flip disabled={!span} aria-label="flip: the same span from its other end" onclick={flip}>⇄ flip</button>
		<div class="days">
			{#each [-1, 1] as by (by)}
				{@render bump('date', by, `${by < 0 ? '−' : '+'}1d`, `a day ${by < 0 ? 'earlier' : 'later'}`, () => bumpDay(by, $wholeDay))}
			{/each}
		</div>
		<div>
			{#each [-5, -1, 1, 5] as by (by)}
				{@render bump('time', by, `${by < 0 ? '−' : ''}${Math.abs(by)}m`, `${Math.abs(by)} minutes ${by < 0 ? 'earlier' : 'later'}`, () => bumpTime(by, $wholeDay))}
			{/each}
		</div>
		<div>
			<!-- By place, so a step that changes under the finger is the same button. -->
			{#each [-steps[0], -steps[1], steps[1], steps[0]] as by, i (i)}
				{@render bump('dur', by, by < 0 ? `←${-by}m` : `${by}m→`, `duration ${Math.abs(by)} minutes ${by < 0 ? 'back' : 'forward'}`, () => bumpLength(by))}
			{/each}
		</div>
	</div>
</dialog>

<style>
	/* Under the controls, in the stacking context they make while this is open (TimeRow.svelte, PromptBar.svelte). */
	.backdrop {
		position: fixed;
		inset: 0;
		z-index: -1;
		background: rgb(0 0 0 / 0.35);
		touch-action: none;
	}

	dialog {
		--face: 14.5rem;
		/* How far the face's foot stands into the flip button's row. */
		--dip: 20px;
		--columns: repeat(3, minmax(0, 1fr));
		position: absolute;
		inset: auto 2px calc(100% + 4px);
		box-sizing: border-box;
		inline-size: auto;
		max-inline-size: none;
		max-block-size: none;
		margin: 0;
		padding: 10px 4px 4px;
		border: none;
		background: none;
		overflow: visible;
		color: var(--ink-bright);
		font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
		font-size: 1rem;
		/* Only what is drawn is the clock: beside its dome is outside. */
		pointer-events: none;
	}

	/* A wide screen's: the time's row over the clock, the dur's over the dur bubble, and the date's, with no control there, after them. */
	@media (min-width: 721px) {
		dialog {
			--columns: 8.6rem 9.4rem 4.2rem;
			--dip: -4px;
			/* From where it stands in the bar, at the clock. */
			inset-inline: auto;
			margin-inline-start: -6px;
			inline-size: calc(22.2rem + 20px);
		}
	}

	.case {
		position: absolute;
		inset: 0;
		inline-size: 100%;
		block-size: 100%;
		overflow: visible;
	}

	.case path {
		fill: var(--ground);
		stroke: var(--accent);
		stroke-width: 1.5;
		vector-effect: non-scaling-stroke;
		pointer-events: auto;
	}

	button,
	input,
	.list,
	.dial {
		pointer-events: auto;
	}

	button {
		box-sizing: border-box;
		min-block-size: 44px;
		padding: 0;
		border: 1px solid var(--rule);
		border-radius: 8px;
		background: var(--raised);
		color: inherit;
		font: inherit;
		white-space: nowrap;
		cursor: pointer;
		touch-action: manipulation;
	}

	button:disabled {
		opacity: 0.4;
		cursor: default;
	}

	.top {
		position: relative;
		block-size: var(--face);
	}

	.face {
		display: block;
		block-size: 100%;
		margin-inline: auto;
		cursor: pointer;
		touch-action: none;
	}

	.dial {
		fill: var(--raised);
	}

	line {
		stroke: var(--accent);
		stroke-width: 2;
	}

	.rest line {
		stroke: var(--muted);
	}

	.knob {
		fill: var(--accent);
	}

	.knob,
	line {
		pointer-events: none;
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

	input {
		position: absolute;
		inset: calc(50% - 22px) auto auto calc(50% - 2.6rem);
		box-sizing: border-box;
		inline-size: 5.2rem;
		block-size: 44px;
		padding: 0;
		border: 1px solid var(--rule);
		border-radius: 10px;
		background: var(--ground);
		color: var(--ink-bright);
		font: inherit;
		text-align: center;
	}

	input:focus {
		outline: 1px solid var(--accent);
	}

	input[aria-invalid] {
		outline: 1px solid var(--warn);
	}

	.corner {
		position: absolute;
		inset: auto auto calc(var(--dip) + 4px) 0;
		inline-size: 4.2rem;
		font-size: 0.75rem;
		line-height: 1.2;
	}

	.corner b {
		display: block;
	}

	.at {
		inset-inline: auto 0;
	}

	small {
		margin-inline-end: 0.4em;
		color: var(--muted);
		font-size: 0.75em;
	}

	.list {
		block-size: calc(100% - 54px - var(--dip));
		overflow: hidden auto;
		overscroll-behavior: contain;
		touch-action: pan-y;
	}

	.list button {
		display: flex;
		align-items: center;
		gap: 0.5rem;
		inline-size: 100%;
		padding-inline: 0.5rem;
		border-width: 0 0 1px;
		border-radius: 0;
		background: none;
		font-size: 0.8rem;
	}

	.list button[aria-pressed='true'] {
		background: color-mix(in srgb, var(--accent) 16%, var(--ground));
	}

	.list p {
		text-align: center;
		color: var(--muted);
	}

	.when {
		min-inline-size: 8.2rem;
		text-align: end;
		font-size: 1.25rem;
	}

	/* A field's pill, as the bar's (Pill.svelte), but no button: the row is. */
	.field,
	.state {
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.field {
		padding: 0.15rem 0.5rem;
		border-radius: 999px;
		background: var(--pill);
		color: var(--page);
	}

	.length {
		margin-inline: auto 0;
	}

	/* Over the outline, its first row beside the foot of the face. */
	.base {
		position: relative;
		display: grid;
		grid-template-columns: var(--columns);
		gap: 4px 6px;
		margin-block-start: calc(-1 * var(--dip));
		font-size: 0.7rem;
	}

	.flip {
		grid-column: 3;
	}

	.base > div {
		grid-row: 2;
		display: flex;
		gap: 2px;
	}

	.base > div > button {
		flex: 1 1 0;
		min-inline-size: 0;
		letter-spacing: -0.04em;
	}

	@media (min-width: 721px) {
		.flip {
			grid-column: 2;
		}

		.days {
			order: 1;
		}
	}

	@media (max-width: 367px) {
		dialog {
			--face: 12.5rem;
			--dip: 10px;
		}

		.corner {
			inline-size: 3.7rem;
		}

		.base {
			font-size: 0.6rem;
		}
	}
</style>
