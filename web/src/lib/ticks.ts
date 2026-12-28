// The time control's axis while it is dragged (da_ml33pn1s, TickAxis.svelte), and the dur's (da_1j47wl8w): where its
// notches lie. Logarithmic, so the first few lie far apart and one swipe reaches the last; a length's right side alone is even.

/** Notches each way: a minute's reach an hour (vividn, 2026-12-28, da_2lnoxzdh). */
const notches = (step: number) => (step === 60 ? 60 : 30);
/** A length's to the left edge, which is its scale: from none an hour, 30 of a minute and 6 of 5. */
const LENGTHS = 36;
/** A length's to the right edge, a minute each, evenly apart: vividn, 2026-12-28, «+20 minutes at a time by swiping to the right, doesn't need a log scale». */
const MORE = 20;
/** How soon the notches crowd: about as many as lie wide apart. */
const BEND = 2;
/** Px kept clear at the screen's edges. */
const EDGE = 16;
/**
 * The most px a side is on a wide screen, a 375px phone's half less `EDGE`: to the far edge, a mouse's first minute would be 70px
 * off. Only where the rail stands: a 390-430px phone, or a thumb off the middle, has more, and its axis runs to the edge (da_2lnoxzdh).
 */
const WIDE_ROOM = 375 / 2 - EDGE;
/** Px to the next notch under which a minor one is not drawn, though it is landed on. */
const DRAWN = 5;

/** Seconds a notch is → seconds its majors are apart. */
const MAJORS: Record<number, number> = { 900: 3600, 300: 900, 60: 300, 10: 60, 1: 10 };

export interface Axis {
	/** The screen's x of 0. */
	zero: number;
	/** Px an e-fold of the scale is, back and forward. */
	scale: [number, number];
	/** The same of the thumb's travel, where its room is not the axis's. */
	thumb?: [number, number];
	/** Px between the notches ahead, where they are even. */
	even?: number;
	/** Notches back and forward. */
	back: number;
	ahead: number;
}

/** Whether `seconds`, past the hour or from now, is a major of `step`'s: 15m's are the full hours. */
export const onMajor = (step: number, seconds: number) => seconds % MAJORS[step] === 0;
/** Px from 0 to notch `n`, left of it under none. */
export const spot = ({ scale, even }: Pick<Axis, 'scale' | 'even'>, n: number) =>
	even && n > 0 ? n * even : Math.sign(n) * scale[+(n > 0)] * Math.log1p(Math.abs(n) / BEND);
/** The notch, not rounded, `px` from 0. */
const reached = (scale: number, px: number) => BEND * Math.expm1(px / scale);
/** The notch a thumb `dx` px from where it landed is on. */
export const notchAt = ({ scale, thumb = scale, even, back, ahead }: Axis, dx: number) =>
	dx < 0 ? -Math.min(back, Math.round(reached(thumb[0], -dx))) || 0 : Math.min(ahead, Math.round(even ? dx / even : reached(thumb[1], dx)));

/**
 * The axis of a press at `x`, and the seconds its notch is (`step`), on a screen `width` wide, by which of HH:MM:SS's eight characters (`digits`) it is on or
 * nearest; a whole `day` has none, so a minute at the least. The outer two steps' 0 is the thumb, the others' the
 * clock's middle, a phone's screen's. Each side's last notch lies at its edge, and the thumb is on it as far from that edge itself;
 * on a wide screen, whose row begins at `row`, past the rail, no farther from 0 than `WIDE_ROOM`.
 * 0 stands as much farther right there as keeps the notches back clear of the rail.
 */
export function axisAt(x: number, digits: { left: number; width: number }, width: number, day = false, row = 0): Axis & { step: number } {
	const on = (8 * (x - digits.left)) / digits.width;
	const step = on < 1 ? 900 : on < 2.5 ? 300 : on < 5.5 || day ? 60 : on < 7 ? 10 : 1;
	const most = notches(step);
	const from = step === 900 || step === 1 ? x : digits.left + digits.width / 2;
	const capped = (room: number) => Math.min(room, row ? WIDE_ROOM : Infinity);
	const zero = Math.max(from, row + EDGE + capped(from - EDGE));
	const scale = (room: number) => capped(room) / Math.log1p(most / BEND);
	const right = width - EDGE;
	return { step, zero, scale: [scale(zero - row - EDGE), scale(right - zero)], thumb: [scale(x - EDGE), scale(right - x)], back: most, ahead: most };
}

/** The minutes a length's notch, counted from none, is, either side: one each to 30, then 5 each. */
export const minutesAt = (n: number) => Math.abs(n) + 4 * Math.max(0, Math.abs(n) - 30);
/** The notch, not whole between two, that `minutes` is. */
export const lengthNotch = (minutes: number) => Math.min(minutes, 30) + Math.max(0, minutes - 30) / 5;
/** Whether `minutes` is a length's major, `side` of the thumb: every 5, but to the left every 15 past 30. */
export const majorLength = (minutes: number, side: number) => minutes % (side < 0 && Math.abs(minutes) > 30 ? 15 : 5) === 0;
/** A length's axis for a press at `x`, its 0: `LENGTHS` notches to the left edge, or to `row`, and `MORE` even ones to the right. */
export function lengthAxis(x: number, width: number, row = 0): Axis {
	const scale = (x - row - EDGE) / Math.log1p(LENGTHS / BEND);
	return { zero: x, scale: [scale, scale], even: Math.max(width - x - EDGE, 1) / MORE, back: LENGTHS, ahead: MORE };
}

/** The notches drawn: 0, every `major`, and a minor where the next is not too near. */
export const drawn = (axis: Axis, major: (n: number) => boolean): number[] =>
	Array.from({ length: axis.back + axis.ahead + 1 }, (_, i) => i - axis.back).filter((n) => !n || major(n) || Math.abs(spot(axis, n + Math.sign(n)) - spot(axis, n)) >= DRAWN);
