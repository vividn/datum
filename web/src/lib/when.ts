// The page's time and length as its controls move them: the clock's and the
// dur bubble (Bubble.svelte), the time picker, and the retime widget.

import { get } from 'svelte/store';
import { pills, selected } from './bar.js';
import { cursor, pointAt, pointed, type Cursor } from './cursor.js';
import { HOLD_MS } from './hold.js';
import { CLICK_SLOP } from './inspect.js';

const MINUTE = 60_000;

export const MOMENT_ID = 'moment';
/** Collect's rows' glide (`.spot.shelf.glide`). */
export const GLIDE_MS = 300;
const ALLDAY_ID = 'allday';

/** `-m`, a moment with no length, on the bar or off it. */
export function setMoment(on: boolean): void {
	pills.update((all) => [...all.filter((p) => p.id !== MOMENT_ID), ...(on ? [{ id: MOMENT_ID, kind: 'moment', text: '-m' }] : [])]);
}

/** `-D`, the whole day the time names, on the bar or off it. */
function setAllday(on: boolean): void {
	pills.update((all) => [...all.filter((p) => p.id !== ALLDAY_ID), ...(on ? [{ id: ALLDAY_ID, kind: 'allday', text: '-D' }] : [])]);
}

/**
 * What made a time once a control has moved it: a range keeps it, its
 * spelling, and an instant is no longer the dayview's click, which alone
 * the nowview centres on (da-nwf1h).
 */
const moved = (c: Cursor) => (c.span ? c.from : undefined);
/** A selection's length, which way it runs included. */
const lengthOf = (c: Cursor | null) => ({ span: c?.span, ahead: c?.ahead });
/** Point at `at`, keeping the length. */
export const pointTo = (at: Date) => pointAt({ at, step: 1, ...lengthOf(get(cursor)) });

const pad = (n: number) => String(n).padStart(2, '0');
/** The browser's own date picker, of the hidden date input `box`, on `at`'s day. */
export function showDate(box: HTMLInputElement, at: Date): void {
	box.value = `${at.getFullYear()}-${pad(at.getMonth() + 1)}-${pad(at.getDate())}`;
	try {
		box.showPicker();
	} catch {
		// No picker to show (a browser before it, or no user activation): the box itself, typed into, which a reader is told of by its label.
		box.focus();
	}
}
/** The day `box` says at `at`'s clock, or nothing when it is empty. */
export function dayOf(box: HTMLInputElement, at: Date): Date | null {
	const [y, m, d] = box.value.split('-').map(Number);
	if (!y) return null;
	const next = new Date(at);
	next.setFullYear(y, m - 1, d);
	return next;
}
/** Where a selection is, without its length. */
const where = (c: Cursor) => (c.rel !== undefined ? { rel: c.rel, from: moved(c) } : { at: c.at, step: 1, from: moved(c) });

/** That much earlier, summing; a whole `day` chosen, back from its end, as a drag left is (`jog`). */
export function earlier(by: number, day?: Date | null) {
	if (day) {
		setAllday(false);
		return pointAt({ at: new Date(+new Date(day.getFullYear(), day.getMonth(), day.getDate() + 1) - by * MINUTE) });
	}
	const c = get(cursor);
	if (c && c.rel === undefined) return pointAt({ at: new Date(+c.at - by * MINUTE), step: 1, ...lengthOf(c), from: moved(c) });
	pointAt({ rel: (c?.rel ?? 0) + by, ...lengthOf(c), from: c?.from });
}
/** That much longer, summing, whichever way the length runs. */
export function longer(by: number) {
	const c = get(cursor) ?? { at: new Date(), rel: 0 };
	setMoment(false);
	pointAt({ ...where(c), span: (c.span ?? 0) + by, ahead: c.ahead });
}
/** Px of drag for the first minute. */
const JOG_PX = 6;
/** The minutes a drag of `dx` px is: a minute for every few pixels, faster the further it goes (da-axrdv). */
const jogBy = (dx: number) => Math.sign(dx) * Math.round((Math.abs(dx) / JOG_PX) ** 1.4);
/**
 * A time or length dragged `by` minutes from where it was when the drag began (`was`, a time from now with
 * nothing chosen): the bubbles' and the retime widget's (da_27n2qu6u). To the minute, or to the second
 * with `step`, the minutes a step is, under one or from a time chosen, which may have its seconds.
 */
function nudge(kind: 'time' | 'dur', c: Cursor, by: number, step = 1): void {
	// An entry selected, a time from now or none stays a shift, `-r -t ±N`: retime moves it from its own time (da_gtrprfpc).
	if (kind === 'time' && c.rel !== undefined && get(selected).length) return pointAt({ rel: c.rel - by, ...lengthOf(c), from: c.from });
	// `pointAt`'s step is the seconds it rounds to, not the drag's minutes.
	if (kind === 'time') return pointAt({ at: new Date(+c.at + by * MINUTE), step: step < 1 || c.rel === undefined ? 1 : 60, ...lengthOf(c), from: moved(c) });
	setMoment(false);
	// One axis through none: left a length back from the time, right one forward from it.
	const axis = (c.ahead ? -1 : 1) * (c.span ?? 0) - by;
	pointAt({ ...where(c), span: Math.abs(axis), ahead: axis < 0 });
}

/**
 * A nudger pressed: dragged, it moves the time or the length, `step` minutes at a time (one); a tap with no drag
 * calls `tapped`, and a hold with none `held` (the retime widget's, the clock's). A whole `day` chosen, the drag
 * makes it a time on that day: left, back from its end; right, forward from its start (da_5ysq837x).
 * With `drag`, the px dragged go to it alone (the date bubble's days).
 */
export function jog(which: 'time' | 'dur', down: PointerEvent, { tapped, held, step = 1, day, drag }: { tapped?: () => void; held?: () => void; step?: number; day?: Date | null; drag?: (dx: number) => void } = {}): void {
	const was = get(pointed) ?? { at: new Date(), rel: 0 };
	let moved = false;
	const timer = held && setTimeout(() => (off(), held()), HOLD_MS);
	const move = (e: PointerEvent) => {
		const dx = e.clientX - down.clientX;
		if (e.pointerId !== down.pointerId || (!moved && Math.abs(dx) < CLICK_SLOP)) return;
		moved = true;
		clearTimeout(timer);
		if (drag) return drag(dx);
		if (!day) return nudge(which, was, jogBy(dx) * step, step);
		const [start, end] = [0, 1].map((n) => +new Date(day.getFullYear(), day.getMonth(), day.getDate() + n));
		const at = (dx < 0 ? end : start) + jogBy(dx) * step * MINUTE;
		setAllday(false);
		pointAt({ at: new Date(Math.min(Math.max(at, start), end - MINUTE)) });
	};
	const off = () => {
		clearTimeout(timer);
		removeEventListener('pointermove', move);
		removeEventListener('pointerup', end);
		removeEventListener('pointercancel', end);
	};
	const end = (e: PointerEvent) => {
		if (e.pointerId !== down.pointerId) return;
		off();
		if (!moved && e.type === 'pointerup') tapped?.();
	};
	addEventListener('pointermove', move);
	addEventListener('pointerup', end);
	addEventListener('pointercancel', end);
}
