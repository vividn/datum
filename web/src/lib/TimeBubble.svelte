<!--
	THE CLOCK IS THE TIME PILL (da_utq2we9i), vividn, 2026-12-22: «when you have a time pill selected the clock
	essentially becomes the time pill / nudgers». Nothing chosen, it ticks. With a time chosen (`CLOCK_ID`, the
	cursor's, which the input bar then leaves out) it is that time, ringed: a still hold or a right click locks it or
	unlocks it, and the now button beside it clears it (NowButton.svelte). A tap always opens the time menu
	(TimePicker.svelte, da_zceqyelw), and closes it (da_mh7ogh2h). A drag nudges it, or starts one from now, and where the press
	STARTS is its step: «the further to the left you are the faster the time changes / the middle should adjust
	comfortably by minutes … if you are into the seconds range … by seconds».
	Dragged, its row is an axis of notches (TickAxis.svelte, da_ml33pn1s) and the time being set stands over it, in the rough
	patch; from now it sets a relative time, which about a minute later is the instant it stood for (da_xrp4pjsc).
	A press held says its step there for a moment, vividn, 2026-12-28.

	A WHOLE DAY chosen, it reads «full day» (da_5ysq837x), vividn, 2026-12-22: «dragging to the left starts at the end
	of the day and works backward, dragging to the right starts at the beginning of the day and works forward».
	Another day than today it names (`dayWord`, da_zkz52765): «yesterday», `-2d` to `-7d`, then the date.
-->
<script lang="ts">
	import Bubble from './Bubble.svelte';
	import { CLOCK_ID, lockClock, onClock, pills, selected } from './bar.js';
	import { clockSecondsLabel, now } from './clock.js';
	import { cursor, dateLabel, dayWord, lengthArg, pickTime, pointed, wholeDay } from './cursor.js';
	import { shifts } from './selection.js';
	import { axisAt } from './ticks.js';
	import { timeDrag } from './when.js';

	/** `dated`: a day other than today is said before the time, where no date bubble says it; a whole day says its own. */
	let { dated = false }: { dated?: boolean } = $props();

	const mine = $derived($pills.filter((p) => onClock(p) && ($pointed || p.id !== CLOCK_ID)));
	const pill = $derived(mine.find((p) => !p.locked) ?? mine[0]);
	const says = $derived(mine.map((p) => p.text).join(' '));
	/** Beside an entry a relative time is a shift from the entry's own (`retime -r`), so it says how far and no clock; so does one dragged from now, till it settles (da_xrp4pjsc). */
	const shift = $derived(!$wholeDay && pill && ($cursor?.since || (shifts(pill) && $selected.length)) ? ($cursor?.rel ?? null) : null);
	const said = $derived(
		$wholeDay ? dayWord($wholeDay, $now) : shift === null ? clockSecondsLabel(pill && $pointed ? $pointed.at : $now) : `${shift < 0 ? '+' : '−'}${lengthArg(Math.abs(shift))}`
	);
	const day = $derived.by(() => {
		const at = $pointed?.at;
		return dated && at && !$wholeDay && shift === null ? dateLabel(at, $now) : null;
	});

	let digits: HTMLElement;
	function drags(e: PointerEvent, left: number) {
		const box = digits.getBoundingClientRect();
		const axis = axisAt(e.clientX, box, innerWidth, !!$wholeDay, left);
		return { axis, middle: box.left + box.width / 2, ...timeDrag(axis.step, $wholeDay) };
	}
</script>

<Bubble
	data-time-bubble
	which="time"
	{pill}
	{says}
	{drags}
	over={said}
	lock={lockClock}
	opens={() => pickTime.update((open) => !open)}
	aria-expanded={$pickTime}
	data-help="The time a command is logged at: now, or the one chosen. Tap it for the time menu, or drag it sideways: from the hours it goes by 15 or 5 minutes, from the minutes by one, from the seconds by 10 or one. The now button beside a chosen time puts it back to now; hold the time to lock it for the commands after too."
	title={says || 'choose a time: tap to pick, drag to nudge'}
	aria-label="choose a time"
	>{#if day}<span class="day">{day}</span>{/if}<span class="clock" bind:this={digits}
		><span style:font-size={said.length > 8 ? `${8 / said.length}em` : null}>{said}</span></span
	></Bubble
>

<style>
	/* HH:MM:SS's box, whatever it says. */
	.clock {
		position: relative;
		display: inline-block;
		inline-size: 8ch;
		text-align: center;
	}

	/* Smaller type makes the line no taller. */
	.clock > span {
		line-height: 1;
	}

	.day {
		margin-inline-end: 1.8ch;
	}

	:global(.set) > .clock::before {
		position: absolute;
		inset-inline-start: -0.65em;
		opacity: 0.6;
		content: '‹';
	}
</style>
