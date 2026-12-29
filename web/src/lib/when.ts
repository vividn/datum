// The page's time and length as its controls move them: the clock's and the
// dur bubble (Bubble.svelte), the time menu, and the retime widget.

import { get } from 'svelte/store';
import { pills, selected } from './bar.js';
import { chooseDay, cursor, farArg, lengthArg, pointAt, pointed, when, type Cursor } from './cursor.js';
import { HOLD_MS } from './hold.js';
import { CLICK_SLOP } from './inspect.js';
import { lengthNotch, majorLength, minutesAt, onMajor } from './ticks.js';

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
/** Point at `at`, no whole day, keeping the length. */
export function pointTo(at: Date): void {
	setAllday(false);
	pointAt({ at, step: 1, ...lengthOf(get(cursor)) });
}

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
/** The selection as it is now; one that settles still relative, which `pointed` does not say. */
const chosen = () => (get(cursor)?.since ? get(cursor) : get(pointed));
/** Where a selection is, without its length. */
const where = (c: Cursor) => (c.rel !== undefined ? { rel: c.rel, since: c.since, from: moved(c) } : { at: c.at, step: 1, from: moved(c) });

/** That much earlier, summing; a whole `day` chosen, back from its end, as a drag left is (`timeDrag`). */
export function earlier(by: number, day?: Date | null) {
	if (day) {
		setAllday(false);
		return pointAt({ at: new Date(+new Date(day.getFullYear(), day.getMonth(), day.getDate() + 1) - by * MINUTE) });
	}
	const c = get(cursor);
	if (c && c.rel === undefined) return pointAt({ at: new Date(+c.at - by * MINUTE), step: 1, ...lengthOf(c), from: moved(c) });
	pointAt({ rel: (c?.rel ?? 0) + by, since: c?.since && Date.now(), ...lengthOf(c), from: c?.from });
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
 * A time dragged `by` minutes from where it was when the drag began (`was`, a time from now with
 * nothing chosen): the retime widget's (da_27n2qu6u). To the minute, or to the second
 * from a time chosen, which may have its seconds.
 */
function nudge(c: Cursor, by: number): void {
	// An entry selected, a time from now or none stays a shift, `-r -t ±N`: retime moves it from its own time (da_gtrprfpc).
	if (c.rel !== undefined && get(selected).length) return pointAt({ rel: c.rel - by, ...lengthOf(c), from: c.from });
	pointAt({ at: new Date(+c.at + by * MINUTE), step: c.rel === undefined ? 1 : 60, ...lengthOf(c), from: moved(c) });
}

/** What a drag's notches do: `set` puts it at one, 0 as it was, `say` is what one reads, `major` whether it is a major, and `step` how far the first on a side is. */
export interface Notches {
	set: (n: number) => void;
	say: (n: number) => string;
	major: (n: number) => boolean;
	step: (side: number) => string;
}
/** The selection and the line as they are now, to put back. */
function kept(): () => void {
	const [began, line] = [get(cursor), get(pills)];
	return () => {
		// The cursor first: setting it writes its own pills.
		cursor.set(began);
		pills.set(line);
	};
}

/**
 * The length as the dur bubble's drag moves it (da_1j47wl8w), on one axis through none: left a length that ends at the time,
 * `10m`, right one that starts there, `+10m`. From the length set: left by notches, each on a mark, 32m to 35m at the first,
 * and right by the minute.
 */
export function lengthDrag(): Notches {
	const [back, was] = [kept(), chosen() ?? { at: new Date(), rel: 0 }];
	/** Where the drag starts, in minutes from none, back under it, and in notches. */
	const from = (was.ahead ? 1 : -1) * (was.span ?? 0);
	const mark = Math.sign(from) * lengthNotch(Math.abs(from));
	/** The minutes notch `n` is, back under none. */
	const to = (n: number) => {
		if (n >= 0) return Math.floor(from + n);
		const at = Math.ceil(mark + n);
		return Math.sign(at) * minutesAt(at);
	};
	return {
		// A hair to the left: from 30 itself, back is by 5.
		step: (side) => (side < 0 && Math.abs(mark - 0.01) > 30 ? '5m' : '1m'),
		say: (n) => `${to(n) > 0 ? '+' : ''}${lengthArg(Math.abs(to(n)))}`,
		major: (n) => majorLength(to(n), n),
		set(n) {
			if (!n) return back();
			setMoment(false);
			pointAt({ ...where(was), span: Math.abs(to(n)), ahead: to(n) > 0 });
		}
	};
}

/** Seconds of the coarsest step, which alone is never said from now, and the farthest any other is. */
const [COARSE, RELATIVE] = [900, 1800];
/**
 * The time as the clock's drag moves it (da_ml33pn1s), by notches of `step` seconds from where it is, back under none.
 * From now it says how far, `-12m`, up to 30 minutes, and by minutes is that, a relative time that
 * settles (`since`, da_xrp4pjsc), as it is from one still settling (da_9m4ia9lc); past that, or from a time chosen, the time.
 * Both are on the step's own marks: 20:43 back by 5m is 20:40, then 20:35, and `-12m` is `-15m`.
 * A whole `day` chosen, it is a time on that day: back from its end, forward from its start (da_5ysq837x).
 */
export function timeDrag(step: number, day: Date | null): Notches {
	const [back, was] = [kept(), day ? null : chosen()];
	const now = new Date();
	/** An entry selected, a time from now or none stays a shift, as `nudge`'s does. */
	const shift = !day && get(selected).length && (!was || was.rel !== undefined);
	const rel = (n: number) => (was?.rel ?? 0) - (n * step) / 60;
	/** Minutes back from now a drag that says how far starts at; one still settling, by minutes alone. */
	const start = day ? undefined : !was || was.rel === 0 ? 0 : was.since && step >= 60 ? was.rel : undefined;
	/** The mark `n` notches from `from`, itself in notches. */
	const mark = (from: number, n: number) => (n < 0 ? Math.ceil : Math.floor)(from + n);
	const far = (n: number) => (-mark((-(start ?? 0) * 60) / step, n) * step) / 60;
	const fromNow = (n: number) => start !== undefined && step < COARSE && Math.abs(far(n)) * 60 <= RELATIVE;
	const at = (n: number) => {
		const ms = step * 1000;
		if (fromNow(n)) {
			const to = step < 60 ? 1000 : MINUTE;
			return new Date(Math.floor(+now / to) * to - far(n) * MINUTE);
		}
		const from = day ? +new Date(day.getFullYear(), day.getMonth(), day.getDate() + (n < 0 ? 1 : 0)) : +(was?.at ?? now);
		return new Date(mark(from / ms, n) * ms);
	};
	return {
		step: () => lengthArg(step / 60),
		say: (n) => (shift ? farArg(rel(n)) : fromNow(n) ? (far(n) ? farArg(far(n)) : 'now') : when(at(n).toISOString())),
		major(n) {
			if (shift) return onMajor(step, Math.round(rel(n) * 60));
			const to = at(n);
			return onMajor(step, fromNow(n) ? Math.round(far(n) * 60) : to.getMinutes() * 60 + to.getSeconds());
		},
		set(n) {
			if (!n) return back();
			if (day) setAllday(false);
			if (shift) pointAt({ rel: rel(n), ...lengthOf(was), from: was?.from });
			// By seconds it is the time at once.
			else pointAt({ ...(fromNow(n) && step >= 60 ? { rel: far(n), since: Date.now() } : { at: at(n), step: 1 }), ...lengthOf(was), from: was ? moved(was) : undefined });
		}
	};
}

// The time menu's buttons (TimePicker.svelte, da_zceqyelw).

/** The time `by` minutes on: from now a relative one that settles, as the drag's; from a whole `day`, on from its start or back from its end. */
export function bumpTime(by: number, day: Date | null): void {
	if (day) return timeDrag(Math.abs(by) * 60, day).set(Math.sign(by));
	const c = get(cursor);
	if (c && c.rel !== 0) return earlier(-by);
	pointAt({ rel: -by, since: Date.now(), ...lengthOf(c), from: c?.from });
}
/** The length by `by` minutes along the dur bubble's axis: under none it runs back from the time, over it forward. */
export function bumpLength(by: number): void {
	const c = chosen() ?? { at: new Date(), rel: 0 };
	setMoment(false);
	const to = (c.ahead ? 1 : -1) * (c.span ?? 0) + by;
	pointAt({ ...where(c), span: Math.abs(to), ahead: to > 0 });
}
/** `by` days on: a whole `day` chosen is another, a time keeps its clock. */
export function bumpDay(by: number, day: Date | null): void {
	const c = chosen();
	if (!day && get(selected).length && (!c || c.rel !== undefined)) return earlier(-by * 1440);
	const at = new Date(day ?? c?.at ?? Math.floor(Date.now() / MINUTE) * MINUTE);
	at.setDate(at.getDate() + by);
	(day ? chooseDay : pointTo)(at);
}
/** The day `to` falls in, picked: a time or a length chosen keeps its clock on it, a relative one as the time it stood for; a whole `day`, or none chosen, is the whole of it. */
export function toDay(to: Date, day: Date | null): void {
	const c = chosen();
	if (day || !c) return chooseDay(to);
	const at = new Date(c.at);
	at.setFullYear(to.getFullYear(), to.getMonth(), to.getDate());
	pointTo(at);
}
/** The same span from its other end, its length the other way: `-t 10:00 +30m` is `-t 10:30 30m`. One that settles is its instant at once. */
export function flip(): void {
	const c = chosen();
	if (!c?.span) return;
	const by = c.ahead ? c.span : -c.span;
	pointAt({ ...(c.rel !== undefined && !c.since ? { rel: c.rel - by } : { at: new Date(+c.at + by * MINUTE), step: 1 }), span: c.span, ahead: !c.ahead, from: c.from });
}

/**
 * A nudger pressed: dragged, it moves the time; a tap with no drag calls `tapped`, and a hold with none
 * `held` (the retime widget's, the clock's). With `drag`, the px dragged go to it alone (the bubbles' notches, the date's
 * days). `done` is called as the press ends, however it does.
 */
export function jog(down: PointerEvent, { tapped, held, drag, done }: { tapped?: () => void; held?: () => void; drag?: (dx: number) => void; done?: () => void } = {}): void {
	const was = chosen() ?? { at: new Date(), rel: 0 };
	let moved = false;
	const timer = held && setTimeout(() => (off(), held()), HOLD_MS);
	const move = (e: PointerEvent) => {
		const dx = e.clientX - down.clientX;
		if (e.pointerId !== down.pointerId || (!moved && Math.abs(dx) < CLICK_SLOP)) return;
		moved = true;
		clearTimeout(timer);
		if (drag) return drag(dx);
		nudge(was, jogBy(dx));
	};
	const off = () => {
		clearTimeout(timer);
		done?.();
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
