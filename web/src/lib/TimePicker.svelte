<!--
	The time picker (da-m4w0s): a clock face whose hand sets the hour, then
	the minute, and a box to type a time into. vividn, 2026-12-04: «a
	standard time selection modal, with clock hands (hopefully also the
	ability to type something in that auto adjusts the clock hands to the
	specified position)».

	A typed time is read by the CLI, as `-t` reads it (`timeReadArgv`, the
	parser no TypeScript copies), so `9:15pm` and `yesterday 10am` move the
	hand, the second with its day. The face is 24 hours on two rings, as a
	phone's is: 1 to 12 outside, 13 to 23 and 00 inside. A hand let go on an
	hour goes on to the minutes. `onpick` hears the instant chosen, its
	seconds dropped; Escape or cancel picks nothing.
-->
<script lang="ts">
	import { stepped } from '#lib/back.ts';
	import { onMount } from 'svelte';
	import { act } from './act.js';
	import { run } from './run.js';
	import { timeReadArgv, type Reads } from './calls.js';

	let { at, onpick, onclose }: { at: Date; onpick: (at: Date) => void; onclose: () => void } = $props();

	let dialog: HTMLDialogElement;
	let face: SVGSVGElement;
	/** The instant it opened on, read once: the picker's own from then. */
	const opened = () => new Date(at);
	let value = $state(opened());
	let mode = $state<'hours' | 'minutes'>('hours');
	const pad = (n: number) => String(n).padStart(2, '0');
	const spell = (d: Date) => `${pad(d.getHours())}:${pad(d.getMinutes())}`;
	let typed = $state(spell(opened()));
	let bad = $state(false);
	/** The reads of the box: a later one, or the hand, wins. */
	let reads = 0;

	let timer: ReturnType<typeof setTimeout> | undefined;
	onMount(() => {
		dialog.showModal();
		// Closed with a read pending or in flight: neither lands.
		return () => (clearTimeout(timer), reads++);
	});

	/** The box read as `-t` reads it; the hand goes there. */
	async function read(): Promise<boolean> {
		const said = typed.trim();
		const mine = ++reads;
		if (!said) return false;
		const got = await run(timeReadArgv(said));
		let ms: number | null = null;
		try {
			ms = got.code === 0 ? ((JSON.parse(got.stdout) as Reads['timeReadArgv']).at_ms ?? null) : null;
		} catch {
			// Not an answer: the box says so.
		}
		if (reads !== mine) return false;
		bad = ms === null;
		if (ms !== null) value = new Date(ms);
		return ms !== null;
	}

	/** The hand moved: the time it names, on the same day. */
	function set(h: number, m: number) {
		const next = new Date(value);
		next.setHours(h, m, 0, 0);
		value = next;
		typed = spell(next);
		bad = false;
		reads++;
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
		onpick(value);
		dialog.close();
	}
</script>

<dialog class="picker" data-time-picker bind:this={dialog} {@attach stepped} {onclose}>
	<form method="dialog" onsubmit={(e) => (e.preventDefault(), void done())}>
		<input
			data-picker-typed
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
		<div class="modes">
			<button type="button" data-picker-mode="hours" aria-pressed={mode === 'hours'} onclick={() => (mode = 'hours')}>{pad(hour)}</button>:<button
				type="button"
				data-picker-mode="minutes"
				aria-pressed={mode === 'minutes'}
				onclick={() => (mode = 'minutes')}>{pad(minute)}</button
			>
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
		<div class="buttons">
			<button type="button" onclick={() => dialog.close()}>cancel</button>
			<button type="submit" data-picker-set use:act={'arm'}>set</button>
		</div>
	</form>
</dialog>

<style>
	.picker {
		width: min(17rem, calc(100vw - 2rem));
		box-sizing: border-box;
		padding: 0.8rem;
		background: var(--ground);
		color: var(--ink-bright);
		border: 1px solid var(--accent);
		border-radius: 6px;
		font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
	}

	.picker::backdrop {
		background: rgb(0 0 0 / 0.6);
	}

	form {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 0.6rem;
	}

	input {
		width: 100%;
		box-sizing: border-box;
		background: var(--raised);
		color: var(--ink);
		border: 1px solid var(--rule);
		border-radius: 0.3rem;
		padding: 0.3rem 0.4rem;
		font: inherit;
		text-align: center;
		color-scheme: dark;
	}

	input:focus {
		outline: 1px solid var(--accent);
		outline-offset: -1px;
	}

	input[aria-invalid] {
		outline: 1px solid var(--warn);
	}

	.modes {
		font-size: 1.8rem;
		display: flex;
		align-items: center;
	}

	.modes button {
		font: inherit;
		color: var(--muted);
		background: none;
		border: none;
		border-radius: 0.3rem;
		padding: 0 0.2rem;
		cursor: pointer;
	}

	.modes button[aria-pressed='true'] {
		color: var(--ink-bright);
		background: var(--raised);
	}

	.face {
		width: 100%;
		max-width: 14rem;
		touch-action: none;
		user-select: none;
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

	.buttons {
		display: flex;
		gap: 0.5rem;
		align-self: flex-end;
	}

	.buttons button {
		background: var(--raised);
		border: 1px solid var(--rule);
		border-radius: 999px;
		color: inherit;
		font: inherit;
		padding: 0.2rem 0.8rem;
		min-height: 24px;
		cursor: pointer;
	}

	.buttons button[type='submit'] {
		border-color: var(--accent);
	}
</style>
