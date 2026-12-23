<!--
	THE CLOCK IS THE TIME PILL (da_utq2we9i), vividn, 2026-12-22: «when you have a time pill selected the clock
	essentially becomes the time pill / nudgers». Nothing chosen, it ticks. With a time chosen (`CLOCK_ID`, the
	cursor's, which the input bar then leaves out) it is that time, ringed: a tap dismisses it, a still hold or a
	right click locks it, a tap on it locked unlocks it. With none, a tap opens the time picker (da_k9wo9i8o). A drag nudges it, or starts one from now, and where the press
	STARTS is its step: «the further to the left you are the faster the time changes / the middle should adjust
	comfortably by minutes … if you are into the seconds range … by seconds».

	A WHOLE DAY chosen, it reads «full day» (da_5ysq837x), vividn, 2026-12-22: «dragging to the left starts at the end
	of the day and works backward, dragging to the right starts at the beginning of the day and works forward».
-->
<script lang="ts">
	import { CLOCK_ID, lockClock, onClock, pills, selected, tapClock } from './bar.js';
	import { clockSecondsLabel, now } from './clock.js';
	import { act } from './act.js';
	import { jog } from './CollectWhen.svelte';
	import { dateLabel, lengthArg, pickTime, pointed, wholeDay } from './cursor.js';
	import { shifts } from './selection.js';

	/** `dated`: a day other than today is said before the time, where no date bubble says it. */
	let { dated = false }: { dated?: boolean } = $props();

	const mine = $derived($pills.filter((p) => onClock(p) && ($pointed || p.id !== CLOCK_ID)));
	const pill = $derived(mine.find((p) => !p.locked) ?? mine[0]);
	const says = $derived(mine.map((p) => p.text).join(' '));
	/** Beside an entry a relative time is a shift from the entry's own (`retime -r`), so it says how far and no clock. */
	const shift = $derived(!$wholeDay && pill && shifts(pill) && $selected.length ? ($pointed?.rel ?? null) : null);
	const said = $derived(
		$wholeDay ? 'full day' : shift === null ? clockSecondsLabel(pill && $pointed ? $pointed.at : $now) : `${shift < 0 ? '+' : '−'}${lengthArg(Math.abs(shift))}`
	);
	const day = $derived.by(() => {
		const at = $wholeDay ?? $pointed?.at;
		return dated && at && shift === null ? dateLabel(at, $now) : null;
	});

	let digits: HTMLElement;
	/** Minutes a step of the drag is, by which of HH:MM:SS's eight characters the press is on or nearest. */
	function stepAt(x: number): number {
		const { left, width } = digits.getBoundingClientRect();
		const on = (8 * (x - left)) / width;
		return on < 1 ? 15 : on < 2.5 ? 5 : on < 5.5 ? 1 : on < 7 ? 1 / 6 : 1 / 60;
	}

	const lock = () => pill && lockClock();
	const tap = () => pill && tapClock();
	/** The press began with no time chosen: its click opens the picker, where the click after a dismissing tap does not. */
	let plain = false;
	/** «full day» has no digits to press: a minute at the least. */
	function press(e: PointerEvent) {
		plain = !pill;
		if (e.button === 0) jog('time', e, { tapped: tap, held: pill ? lock : undefined, step: Math.max(stepAt(e.clientX), $wholeDay ? 1 : 0), day: $wholeDay });
	}
</script>

<button
	type="button"
	class="time"
	class:set={pill}
	class:locked={pill?.locked}
	data-time-bubble
	use:act={pill ? undefined : 'open'}
	data-pans="x"
	data-own-gestures
	data-help="The time a command is logged at: now, or the one chosen. Tap it to pick a time, or drag it sideways: from the hours it goes by 15 or 5 minutes, from the minutes by one, from the seconds by 10 or one. A tap on a chosen time puts it back to now; hold it to lock it for the commands after too."
	title={says || 'choose a time: tap to pick, drag to nudge'}
	aria-label={pill ? `${pill.locked ? 'locked: unlock' : 'remove'} ${says}` : 'choose a time'}
	aria-pressed={pill?.locked || undefined}
	aria-haspopup={pill ? undefined : 'dialog'}
	onmousedown={(e) => e.preventDefault()}
	onpointerdown={press}
	onclick={(e) => (pill ? e.detail === 0 && tap() : (plain || e.detail === 0) && pickTime.set(true))}
	oncontextmenu={(e) => (e.preventDefault(), 'pointerType' in e && e.pointerType === 'touch') || lock()}
	>{#if day}<span class="day">{day}</span>{/if}<span class="clock" bind:this={digits}
		>{said.slice(0, 5)}<span class="seconds">{said.slice(5)}</span></span
	>{#if pill?.locked}<svg class="lock" viewBox="0 0 16 16" aria-hidden="true" focusable="false"
			><rect x="3" y="7" width="10" height="7" rx="1.5" /><path d="M5.5 7V5a2.5 2.5 0 0 1 5 0v2" /></svg
		>{/if}</button
>

<style>
	.time {
		position: relative;
		display: block;
		padding: var(--bubble-pad, 0.15em 1em);
		border: 0;
		border-radius: 10px;
		background: none;
		color: inherit;
		font: inherit;
		cursor: ew-resize;
		/* The drag and the hold are its own: no pan, selection or callout. */
		touch-action: none;
		user-select: none;
		-webkit-user-select: none;
		-webkit-touch-callout: none;
		-webkit-tap-highlight-color: transparent;
	}

	/* Touched 44px tall and a little wider than drawn. */
	.time::before {
		content: '';
		position: absolute;
		inset: calc(50% - 22px) -4px;
	}

	.time.set {
		outline: 1.5px solid var(--accent);
		outline-offset: -1px;
		background: color-mix(in srgb, var(--accent) 16%, var(--ground));
		color: var(--accent-bright);
	}

	/* A locked pill's white ring (Pill.svelte). */
	.time.locked {
		outline-color: var(--ink-bright);
	}

	/* HH:MM:SS's box, whatever it says. */
	.clock {
		position: relative;
		display: inline-block;
		inline-size: 8ch;
		text-align: center;
	}

	.day {
		margin-inline-end: 1.8ch;
	}

	/* Plain, the › of what opens a sheet (app.css); set, one of the pair that says it drags. */
	.time::after,
	.set .clock::before {
		position: absolute;
		opacity: 0.6;
	}

	.time::after {
		inset-inline-end: 0.35em;
	}

	.time.set::after {
		content: '›';
	}

	.set .clock::before {
		inset-inline-start: -0.65em;
		content: '‹';
	}

	.time.set.locked::after {
		content: none;
	}

	.lock {
		position: absolute;
		inset-inline-end: 0.1em;
		inset-block-start: calc(50% - 0.3em);
		inline-size: 0.6em;
		block-size: 0.6em;
		fill: currentColor;
	}

	.lock path {
		fill: none;
		stroke: currentColor;
		stroke-width: 1.7;
	}
</style>
