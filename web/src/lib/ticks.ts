// The time control's axis while it is dragged (da_ml33pn1s, TickAxis.svelte): where its notches lie. Logarithmic, so
// the first few lie far apart and one swipe reaches the last, and one scale for both sides.

/** Notches each way, whatever the step. */
const NOTCHES = 30;
/** How soon the notches crowd: about as many as lie wide apart. */
const BEND = 2;
/** Px kept clear at the screen's edges, and the farthest the last notch is from 0. */
const EDGE = 16;
const FARTHEST = 170;
/** Px to the next notch under which a minor one is not drawn, though it is landed on. */
const DRAWN = 5;

/** Seconds a notch is → seconds its majors are apart. */
const MAJORS: Record<number, number> = { 900: 3600, 300: 900, 60: 300, 10: 60, 1: 10 };

export interface Axis {
	/** Seconds a notch is. */
	step: number;
	/** The screen's x of 0. */
	zero: number;
	/** Px an e-fold of the scale is. */
	scale: number;
	/** Notches back and forward. */
	back: number;
	ahead: number;
}

/** Whether `seconds`, past the hour or from now, is a major of `step`'s: 15m's are the full hours. */
export const onMajor = (step: number, seconds: number) => seconds % MAJORS[step] === 0;
/** Px from 0 to notch `n`, left of it under none. */
export const spot = (scale: number, n: number) => Math.sign(n) * scale * Math.log1p(Math.abs(n) / BEND);
/** The notch, not rounded, `px` from 0. */
const reached = (scale: number, px: number) => BEND * Math.expm1(px / scale);
/** The notch a thumb `dx` px from where it landed is on. */
export const notchAt = ({ scale, back, ahead }: Axis, dx: number) =>
	dx < 0 ? -Math.min(back, Math.round(reached(scale, -dx))) || 0 : Math.min(ahead, Math.round(reached(scale, dx)));

/**
 * The axis of a press at `x` on a screen `width` wide, by which of HH:MM:SS's eight characters (`digits`) it is on or
 * nearest; a whole `day` has none, so a minute at the least. The outer two steps' 0 is the thumb, with the notches that
 * fit before each edge; the others' is the clock's middle, a phone's screen's, with all of them in the thumb's reach.
 * 0 stands farther right where the row begins at `row`, past a wide screen's rail, so that no notch is under the rail.
 */
export function axisAt(x: number, digits: { left: number; width: number }, width: number, day = false, row = 0): Axis {
	const on = (8 * (x - digits.left)) / digits.width;
	const step = on < 1 ? 900 : on < 2.5 ? 300 : on < 5.5 || day ? 60 : on < 7 ? 10 : 1;
	const outer = step === 900 || step === 1;
	const [left, right] = [x - EDGE, width - x - EDGE];
	const scale = Math.min(FARTHEST, ...(outer ? [width / 2 - EDGE] : [left, right])) / Math.log1p(NOTCHES / BEND);
	const fit = (room: number) => Math.min(NOTCHES, Math.floor(reached(scale, room) + 1e-6));
	const back = fit(left);
	const zero = Math.max(outer ? x : digits.left + digits.width / 2, row + EDGE - spot(scale, -back));
	return { step, zero, scale, back, ahead: fit(right) };
}

/** The notches drawn: 0, every `major`, and a minor where the next is not too near. */
export const drawn = ({ scale, back, ahead }: Axis, major: (n: number) => boolean): number[] =>
	Array.from({ length: back + ahead + 1 }, (_, i) => i - back).filter((n) => !n || major(n) || spot(scale, Math.abs(n) + 1) - spot(scale, Math.abs(n)) >= DRAWN);
