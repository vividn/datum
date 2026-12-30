<!--
	THE TIME MENU, a mantle clock (da_zceqyelw) that a tap on the time control (TimeBubble.svelte) opens over it. vividn,
	2026-12-28: «a little mantle clock that pops up out of the time control. So it has a circular clock in the center with
	then a nice outline that bows outward at the base», and on 2026-12-29 (da_mh7ogh2h): «pull the border of the widget in
	close to the clock until about 8/4, and then sweep out». The base is round buttons over each of the date, time and dur
	controls, each an "M" (da_vlk3aa3y), and between the last two ⇄, the same span from its other end. Filling its two sweeps, «last», back through the times chosen, and «at», which
	«turns the clock face into a rectangle» of recent entries, whose times (and lengths) a tap takes. The date's calendar icon does as much for a month
	of our own: the browser's date picker does not work on iOS.

	Every change is the page's time at once: there is no Set and no Cancel. A tap outside or Escape closes it, and the now
	button is the undo. It is no modal, since the controls under it stay in use: its backdrop takes the taps on the rest.

	A typed time is read by the CLI, as `-t` reads it (`readTime`, the parser no TypeScript copies), so `9:15pm` and
	`yesterday 10am` work. The face is three rings: the minutes outside, then 1 to 12, then 13 to 23 and 00. A press moves
	the hand whose ring it is on, with no mode: «it's good to be able to adjust both minutes and hours freely».
-->
<script lang="ts">
	import { stepped } from '#lib/back.ts';
	import { onDestroy, onMount } from 'svelte';
	import { prefersReducedMotion } from 'svelte/motion';
	import { fade } from 'svelte/transition';
	import { act } from './act.js';
	import { onClock, pills, removePill, toNow } from './bar.js';
	import { now } from './clock.js';
	import { argumentsOf } from './commands.js';
	import { chooseDay, cursor, dateLabel, dayWord, lengthArg, MONTHS, pickTime, pillSections, pointAt, pointed, setTimes, turned, wholeDay } from './cursor.js';
	import { NEUTRAL } from './fields.js';
	import NowButton from './NowButton.svelte';
	import { fields } from './layout/engine.js';
	import { tailListing } from './tail.js';
	import { readTime } from './timeRead.js';
	import { bumpDay, bumpLength, bumpTime, flip, MOMENT_ID, pointTo, setMoment, toDay } from './when.js';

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
	onMount(() =>
		cursor.subscribe((c) => {
			if (+(c?.at ?? 0) !== walked) walk = null;
			// The calendar goes to the time's month.
			$turned &&= 0;
			if (own) return;
			clearTimeout(timer);
			timer = undefined;
			typed = null;
			bad = false;
			reads++;
		})
	);

	/** What had the focus before the box. */
	let was: Element | null = null;
	/** As it begins to rise: typed into at once with a keyboard; on a phone the box would bring its own up. */
	function opened() {
		if (!matchMedia('(pointer: fine)').matches) return;
		was = document.activeElement;
		box?.select();
	}
	/** As it begins to sink, what is typed next is not its own. */
	function shut() {
		// Typed just before the close, it still counts.
		if (timer) void read();
		if (was instanceof HTMLElement) was.focus();
	}
	const slid = () => ({ duration: prefersReducedMotion.current ? 0 : 180 });
	/** Up out of the time control's top edge, and back into it; past the other edges by the outline's stroke. */
	const rise = (_: Element) => ({ ...slid(), css: (_t: number, u: number) => `translate: 0 ${u * 100}%; clip-path: inset(-4px -4px ${u * 100}%)` });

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
		const { rows: all } = await tailListing({ count: READ, until: 'now' });
		$turned = null;
		rows = all
			.filter((r) => r.time && r.time_metric === 'occur' && !r.time_uncertainty)
			.map((r) => ({ hid: r.hid, at: floored(Date.parse(r.time!), 1000), span: r.dur_seconds ? r.dur_seconds / 60 : undefined, field: r.field, state: r.state_label }));
	}
	onDestroy(() => turned.set(null));
	/** The clock is a square, of entries or of a month's days. */
	const square = $derived(!!rows || $turned !== null);
	const toFace = () => void ((rows = null), ($turned = null));
	const month = $derived(new Date(value.getFullYear(), value.getMonth() + ($turned ?? 0), 1));
	/** Six weeks from the Monday the month begins in. */
	const days = $derived(Array.from({ length: 42 }, (_, i) => new Date(month.getFullYear(), month.getMonth(), i + 1 - ((month.getDay() + 6) % 7))));
	const sameDay = (a: Date, b: Date) => a.toDateString() === b.toDateString();
	/** The time ⌶ made a whole day of, which it gives back. */
	let before: { at: Date; span?: number; ahead?: boolean } | null = null;
	$effect(() => {
		if (!$wholeDay) before = null;
	});
	function allday() {
		if (!$wholeDay) {
			const was = $pointed;
			chooseDay(value);
			return void (before = was);
		}
		const was = $pointed ?? before;
		if (!was && sameDay($wholeDay, $now)) return toNow();
		const at = new Date(was?.at ?? floored(+$now, MINUTE));
		at.setFullYear($wholeDay.getFullYear(), $wholeDay.getMonth(), $wholeDay.getDate());
		pointTo(at);
		if (was?.span) pointAt({ at, step: 1, span: was.span, ahead: was.ahead });
	}
	/** An entry's time, and its length where it has one. */
	function take({ at, span }: Row) {
		pointTo(at);
		if (!span) return;
		setMoment(false);
		pointAt({ at, step: 1, span });
	}

	/** The rings' radii in the dial's 100: the minutes, 1 to 12, and 13 to 00. */
	const [R_MIN, R_OUT, R_IN] = [87, 65, 44];
	const hour = $derived(value.getHours());
	const minute = $derived(value.getMinutes());
	const spot = (deg: number, r: number) => ({ x: r * Math.sin((deg * Math.PI) / 180), y: -r * Math.cos((deg * Math.PI) / 180) });
	const hands = $derived({ hours: spot(hour * 30, hour === 0 || hour > 12 ? R_IN : R_OUT), minutes: spot(minute * 6, R_MIN) });

	/** The hand a press took, its drag's to the end. */
	let held: 'hours' | 'minutes' | null = null;
	function choose(e: PointerEvent) {
		const at = face!.getBoundingClientRect();
		const [x, y] = [((e.clientX - at.left) / at.width) * 200 - 100, ((e.clientY - at.top) / at.height) * 200 - 100];
		const deg = ((Math.atan2(x, -y) * 180) / Math.PI + 360) % 360;
		const i = Math.round(deg / 30) % 12;
		const r = Math.hypot(x, y);
		held ??= r > (R_MIN + R_OUT) / 2 ? 'minutes' : 'hours';
		const next = new Date(value);
		if (held === 'minutes') next.setHours(hour, Math.round(deg / 6) % 60, 0, 0);
		else next.setHours(r < (R_IN + R_OUT) / 2 ? (i ? i + 12 : 0) : i || 12, minute, 0, 0);
		if (!$pointed || $wholeDay || +next !== +value) pointTo(next);
	}
	function down(e: PointerEvent) {
		held = null;
		face!.setPointerCapture(e.pointerId);
		choose(e);
	}
	const move = (e: PointerEvent) => held && choose(e);
	const up = () => (held = null);

	/** The dialog's width and height, the face's, and the padding over it. */
	let [w, h, d] = $state([0, 0, 0]);
	const TOP = 10;
	/** Where the sweeps end and the base begins. */
	const foot = $derived(TOP + d + 2);
	/** The curve's four points from the face at 8 o'clock out to the base, `by` px inside the outline; the right one's by `x`, given the left one's x; `top` px down. */
	function sweep(by: number, x = (left: number) => left, top = 0): string[] {
		const r = d / 2 + 5 - by;
		const [ax, ay] = [w / 2 - r * Math.sin(Math.PI / 3), TOP + d / 2 + r / 2];
		return [[ax, ay], [ax + 10, ay + 17], [by, foot - 30], [by, foot]].map(([left, y]) => `${x(left)} ${y - top}`);
	}
	const outline = $derived.by(() => {
		if (square) return `M0 0H${w}V${h}H0Z`;
		const [l, r] = [sweep(0), sweep(0, (x) => w - x)];
		return `M${l[0]}A${d / 2 + 5} ${d / 2 + 5} 0 1 1 ${r[0]}C${r.slice(1)}V${h}H0L${l[3]}C${[l[2], l[1], l[0]]}Z`;
	});
	/** Where a sweep's button begins, level with its narrow end, so the middle of its box is on it, not under the dial. */
	const brow = $derived(TOP + (d * 3) / 4);
	/** A button's shape filling its sweep, in under the dial to the middle: «last» on the left, «at» on the right. */
	const fills = (x = (left: number) => left) => {
		if (square) return null;
		const [a, ...curve] = sweep(5, x, brow);
		return `path('M${a}C${curve}H${x(w / 2 - 2)}V0Z')`;
	};

	const span = $derived($cursor?.span ?? 0);
	const steps = $derived(span > 120 ? [30, 15] : span > 30 ? [15, 5] : [5, 1]);
	const length = $derived($pills.find((p) => p.kind === 'dur'));
	const moment = $derived($pills.some((p) => p.id === MOMENT_ID));
	/** A MOMENT field's entry has no length to say so of (DurBubble.svelte). */
	const fixed = $derived($fields.find((f) => f.field === argumentsOf($pills).find((p) => p.kind === 'field')?.text)?.shape.kind === 'moment');
</script>

<svelte:window onkeydowncapture={(e) => e.key === 'Escape' && (e.preventDefault(), e.stopPropagation(), close())} />

{#snippet bump(kind: string, by: number, says: string, label: string, onclick: () => void)}
	<button type="button" data-bump="{kind}:{by}" aria-label={label} use:act={'fill'} onmousedown={(e) => e.preventDefault()} {onclick}>{says}</button>
{/snippet}

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="backdrop" data-own-gestures onclick={close} transition:fade={slid()}></div>
<dialog
	open
	data-time-picker={$turned !== null ? 'month' : rows ? 'list' : 'face'}
	data-own-gestures
	aria-label="choose a time"
	{@attach stepped}
	onclose={close}
	transition:rise
	onintrostart={opened}
	onoutrostart={shut}
	bind:clientWidth={w}
	bind:clientHeight={h}
>
	<svg class="case" aria-hidden="true"><path d={outline} /></svg>
	<button type="button" class="corner" data-picker-last disabled={!lasts.length} style:clip-path={fills()} style:inset-block-start={square ? null : `${brow}px`} style:block-size={square ? null : `${foot - brow}px`} onclick={last}
		>last{#if lasts.length}:<b>{#if dateLabel(lasts[0])}<small>{dateLabel(lasts[0])}</small>{/if}{spell(lasts[0])}</b>{/if}</button
	>
	<button
		type="button"
		class="corner at"
		data-picker-at
		aria-label={square ? 'the clock face' : 'times of recent entries'}
		style:clip-path={fills((x) => w / 2 - x)}
		style:inset-block-start={square ? null : `${brow}px`}
		style:block-size={square ? null : `${foot - brow}px`}
		onclick={() => (square ? toFace() : void list().catch(() => {}))}>{square ? 'clock' : 'at'}</button
	>
	<div class="top" bind:clientHeight={d}>
		{#if rows && $turned === null}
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
		{:else if $turned !== null}
			<div class="month">
				<button type="button" data-month="-1" aria-label="the month before" use:act={'show'} onclick={() => $turned!--}>‹</button>
				<span class="name" data-month-name>{MONTHS[month.getMonth()]} {month.getFullYear()}</span>
				<button type="button" data-month="1" aria-label="the month after" use:act={'show'} onclick={() => $turned!++}>›</button>
				{#each ['mo', 'tu', 'we', 'th', 'fr', 'sa', 'su'] as name (name)}<small>{name}</small>{/each}
				{#each days as day (+day)}
					<button
						type="button"
						data-day={day.getDate()}
						class:out={day.getMonth() !== month.getMonth()}
						class:today={sameDay(day, $now)}
						aria-label={day.toDateString()}
						aria-pressed={sameDay(day, value)}
						use:act={'fill'}
						onmousedown={(e) => e.preventDefault()}
						onclick={() => (toDay(day, $wholeDay), ($turned = 0))}>{day.getDate()}</button
					>
				{/each}
			</div>
		{:else}
			<!-- svelte-ignore a11y_no_static_element_interactions -->
			<svg class="face" viewBox="-100 -100 200 200" bind:this={face} data-picker-face onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}>
				<circle class="dial" r="98" />
				<circle class="ring" r={(R_MIN + R_OUT) / 2} />
				{#each [0, 90, 180, 270] as deg (deg)}
					<line class="tick" x1="0" x2="0" y1={-R_MIN - 7} y2={-R_MIN + 7} transform="rotate({deg})" />
				{/each}
				{#if !$wholeDay}
					{#each ['minutes', 'hours'] as const as which (which)}
						<line x1="0" y1="0" x2={hands[which].x} y2={hands[which].y} />
						<circle class="knob" data-hand={which} cx={hands[which].x} cy={hands[which].y} r={which === 'hours' ? 11 : 8} />
					{/each}
				{/if}
				{#each Array.from({ length: 12 }, (_, i) => i) as i (i)}
					{@const o = spot(i * 30, R_OUT)}
					{@const n = spot(i * 30, R_IN)}
					<text x={o.x} y={o.y} class:on={!$wholeDay && hour === (i || 12)}>{i || 12}</text>
					<text class="inner" x={n.x} y={n.y} class:on={!$wholeDay && hour === (i ? i + 12 : 0)}>{i ? i + 12 : '00'}</text>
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
	</div>
	<div class="base">
		<div class="m days">
			<button type="button" data-picker-calendar aria-label="a month to pick the date from" aria-pressed={$turned !== null} use:act={'show'} onmousedown={(e) => e.preventDefault()} onclick={() => (($turned = $turned === null ? 0 : null), (rows = null))}
				><svg class="icon" viewBox="0 0 16 16" aria-hidden="true"><path d="M2 3.5h12v10.5H2zM2 7h12M5 1.5v3M11 1.5v3" /></svg></button
			>
			{@render bump('date', -1, '−1d', 'a day earlier', () => bumpDay(-1, $wholeDay))}
			<button type="button" class="today" data-picker-today disabled={sameDay(value, $now)} aria-label="back to today" use:act={'fill'} onmousedown={(e) => e.preventDefault()} onclick={() => toDay($now, $wholeDay)}>⇥</button>
			{@render bump('date', 1, '+1d', 'a day later', () => bumpDay(1, $wholeDay))}
			<button type="button" data-picker-allday aria-label="the whole day" aria-pressed={!!$wholeDay} use:act={'fill'} onmousedown={(e) => e.preventDefault()} onclick={allday}
				><svg class="icon" viewBox="0 0 16 16" aria-hidden="true"><path d="M2 4v8M14 4v8M2 8h12" /></svg></button
			>
		</div>
		<!-- By place, so a step that changes under the finger is the same button. -->
		<div class="m time">
			{#each [-5, -1, 0, 1, 5] as by, i (i)}
				{#if by}
					{@render bump('time', by, `${by < 0 ? '−' : '+'}${Math.abs(by)}m`, `${Math.abs(by)} minutes ${by < 0 ? 'earlier' : 'later'}`, () => bumpTime(by, $wholeDay))}
				{:else}
					<span class="now"><NowButton /></span>
				{/if}
			{/each}
		</div>
		<div class="m dur">
			{#each [-steps[0], -steps[1], 0, steps[1], steps[0]] as by, i (i)}
				{#if by}
					{@render bump('dur', by, by < 0 ? `←${lengthArg(-by)}` : `${lengthArg(by)}→`, `duration ${Math.abs(by)} minutes ${by < 0 ? 'back' : 'forward'}`, () => bumpLength(by))}
				{:else}
					<button
						type="button"
						data-picker-length
						disabled={fixed && !length}
						aria-label={length ? 'no duration' : 'moment, with no duration'}
						aria-pressed={length ? undefined : moment}
						use:act={'fill'}
						onmousedown={(e) => e.preventDefault()}
						onclick={() => (length ? removePill(length.id) : setMoment(!moment))}>{length ? '×' : '●'}</button
					>
				{/if}
			{/each}
			<!-- «It can just have two back-and-forth arrows rather than saying "flip"» (vividn, 2026-12-29). -->
			{#if span && !$wholeDay && $pills.some(onClock)}
				<button type="button" class="flip" data-flip-button title="the same span from its other end" aria-label="flip: the same span from its other end" use:act={'fill'} onmousedown={(e) => e.preventDefault()} onclick={flip}>⇄</button>
			{/if}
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
		--face: min(16.5rem, 70vw);
		/* The round buttons: three across each third of a phone's width, 2px between. */
		--round: min(44px, (100vw - 36px) / 9);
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
			/* A phone on its side has little over the bar. */
			--face: min(16.5rem, 100dvh - 12.5rem);
			--columns: 10.5rem 9.5rem 9rem;
			/* From where it stands in the bar, at the clock. */
			inset-inline: auto;
			margin-inline-start: -6px;
			inline-size: calc(29rem + 20px);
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

	button[aria-pressed='true'] {
		border-color: var(--accent);
		background: color-mix(in srgb, var(--accent) 24%, var(--ground));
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

	/* Its rim is the gap between it and the buttons that run in under it. */
	.dial {
		fill: var(--raised);
		stroke: var(--ground);
		stroke-width: 4;
	}

	.ring {
		fill: none;
		stroke: var(--rule);
		pointer-events: none;
	}

	line {
		stroke: var(--accent);
		stroke-width: 2;
	}

	.tick {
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
		/* Frosted: the hands show through, and the time still reads at 4.5:1 with one right behind it (time-picker.test.mjs). */
		background: color-mix(in srgb, var(--ground) 62%, transparent);
		backdrop-filter: blur(0.5px);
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
		inset: 0 auto auto 0;
		display: flex;
		flex-direction: column;
		justify-content: flex-end;
		inline-size: 50%;
		padding: 0 20% 8px 10%;
		border: none;
		border-radius: 0;
		background: color-mix(in srgb, var(--accent) 12%, var(--raised));
		font-size: 0.75rem;
		line-height: 1.2;
	}

	.at {
		inset-inline: auto 0;
		padding: 0 10% 8px 20%;
		font-size: 1rem;
	}

	dialog:not([data-time-picker='face']) .corner {
		inset-block-start: calc(var(--face) - 38px);
		block-size: 44px;
		inline-size: calc(50% - 6px);
		margin-inline: 4px;
		padding: 0;
		justify-content: center;
		border-radius: 8px;
	}

	small {
		margin-inline-end: 0.4em;
		color: var(--muted);
		font-size: 0.75em;
	}

	.list {
		block-size: calc(100% - 54px);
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

	.base {
		position: relative;
		display: grid;
		grid-template-columns: var(--columns);
		align-items: end;
		gap: 6px;
		margin-block-start: 4px;
	}

	.base > div {
		position: relative;
		display: flex;
		justify-content: center;
		align-items: flex-end;
		gap: 2px;
	}

	/* Between the sections, in the gap. */
	.base > div::before {
		content: '';
		position: absolute;
		inset: 0 auto 0 -3.5px;
		inline-size: 1px;
		background: var(--rule);
	}

	.base > .days::before {
		content: none;
	}

	.base button {
		flex: none;
		inline-size: var(--round);
		block-size: var(--round);
		min-block-size: 0;
		border-radius: 50%;
		font-size: min(0.8rem, 3.2vw);
		letter-spacing: -0.04em;
	}

	/* Low, raised, low, raised, low: each stands in the gap of the two beside it, as close as they are to each other. */
	.m > * + :not(.flip) {
		margin-inline-start: calc(var(--round) / -2 - 1px);
	}

	.m > :nth-child(even) {
		margin-block-end: calc((var(--round) + 2px) * 0.867);
	}

	/* A little bigger than the round it stands in for: the gaps around it give the room. */
	.now {
		--now: calc(var(--round) + 3px);
		flex: none;
		display: grid;
		place-content: center;
		inline-size: var(--round);
		block-size: var(--round);
	}

	.base .today,
	.base [data-picker-length] {
		font-size: 1.1rem;
	}

	.base .today {
		color: #ffcc00;
	}

	.icon {
		display: block;
		inline-size: 1.1rem;
		margin-inline: auto;
		fill: none;
		stroke: currentColor;
		stroke-width: 1.3;
	}

	/* Over the line between the time and the dur, in the gap of the raised buttons; no round step, so no fill, and the ink's outline. */
	.base .flip {
		position: absolute;
		inset: calc(var(--round) / 2) auto auto -3px;
		translate: -50% -50%;
		inline-size: 32px;
		block-size: 26px;
		margin: 0;
		border-color: var(--ink);
		border-radius: 6px;
		background: none;
		font-size: 1.1rem;
		line-height: 1;
	}

	/* Touched as tall as «at» over it and the low buttons under it leave. */
	.flip::before {
		content: '';
		position: absolute;
		inset: -8px 0 -4px;
	}

	.dur:has(.flip)::before {
		inset-block-start: calc(var(--round) / 2 + 17px);
	}

	.month {
		display: grid;
		grid-template: 2.25rem 1rem / repeat(7, 1fr);
		grid-auto-rows: 1fr;
		gap: 2px;
		block-size: calc(100% - 50px);
		text-align: center;
	}

	.month .name {
		grid-column: span 5;
		align-self: center;
	}

	.month small {
		margin: 0;
	}

	.month button {
		min-block-size: 0;
		border-radius: 6px;
		font-size: 0.8rem;
		line-height: 1;
	}

	.month .out {
		color: var(--muted);
	}

	.month .today {
		color: #ffcc00;
	}

	@media (min-width: 721px) {
		.days {
			order: 1;
		}

		.base > .days::before {
			content: '';
		}

		.base > .time::before {
			content: none;
		}
	}
</style>
