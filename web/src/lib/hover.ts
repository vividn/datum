// What a drawn view says under the pointer (da-s5da).
//
// datum draws dayview and nowview as SVG and names every mark in it: a
// `<title>` that reads the row (`work: coding 14:00–14:30` in a nowview,
// `run: on [30m]` in a dayview, da-k16pi), its state and instants as
// `data-` attributes, and on each day group the span of time the day's
// axis covers (`data-from` → `data-to` over `data-lo` → `data-hi` user
// units along `data-axis`). The page adds the one thing a picture cannot know, which is where the
// pointer is — `timeAt` — and shows a label with it. The `<title>` does
// not come along (da-8jb8): inline, it is the browser's own tooltip, drawn
// over the page's, so `inlineSvg` moves its text onto the mark.

import { get } from 'svelte/store';
import { fieldPill, pills, removePill, select, selected, type Pill } from './bar.js';
import { clockLabel } from './clock.js';
import { pointAt, pointed, reach, setCursor, type Cursor } from './cursor.js';
import {
	CLICK_SLOP,
	hidOf,
	inspectMods,
	markOf,
	marksIn,
	pressSpent,
	pressTraveled,
	spendPress
} from './inspect.js';
import { AHEAD_BOX, aheadArrow } from './nowcrop.js';
import { pxStep } from './nowpoint.js';
import { HINT_OPACITY, preview, stopOf, type Preview } from './preview.js';
import { inlineSvg } from './svgSafe.js';
import { isSelected } from './selection.js';

/** The outermost `<svg>` an element is drawn in. */
function pictureOf(el: Element): SVGSVGElement | null {
	let svg = el.closest('svg');
	while (svg?.ownerSVGElement) svg = svg.ownerSVGElement;
	return svg;
}

/** A day group of a picture, read: its axis in user units and in time, and where its slot begins across it. */
function readDay(svg: SVGSVGElement, el: Element) {
	const attr = (name: string) => el.getAttribute(name) ?? '';
	const y = attr('data-axis') === 'y';
	// The slot begins at its label group's origin (dayview_svg.rs), in
	// the root's user units as `data-lo` is.
	const label = svg.querySelector<SVGGraphicsElement>(`.day-label[data-day="${attr('data-day')}"]`);
	const [root, own] = [svg.getScreenCTM(), label?.getScreenCTM()];
	const origin = root && own ? root.inverse().multiply(own) : null;
	return {
		el,
		y,
		lo: Number(attr('data-lo')),
		hi: Number(attr('data-hi')),
		from: Date.parse(attr('data-from')),
		to: Date.parse(attr('data-to')),
		start: origin ? (y ? origin.e : origin.f) : -Infinity
	};
}

type Day = ReturnType<typeof readDay>;

/**
 * Which stretch of `day`'s day a point is over (da-1v9gp).
 *
 * A day the clock jumped in is one group per UTC offset it was lived at,
 * each with a straight axis of its own. Clock times a jump skipped are
 * under none of them, and the point reads as the nearest end; ones a jump
 * repeated are under two, each in a lane its own `.lane` path bounds (drawn
 * with no stroke), and the point is in one of them.
 */
function stretchAt(days: Day[], day: Day, along: number, clientX: number, clientY: number): Day {
	const same = days.filter((d) => d.el.getAttribute('data-day') === day.el.getAttribute('data-day'));
	const under = same.filter((d) => d.lo <= along && along <= d.hi);
	const inLane = (d: Day) => {
		const lane = d.el.querySelector<SVGGeometryElement>(':scope > .lane');
		const ctm = lane?.getScreenCTM();
		return !!lane && !!ctm && lane.isPointInFill(new DOMPoint(clientX, clientY).matrixTransform(ctm.inverse()));
	};
	const off = (d: Day) => Math.max(d.lo - along, along - d.hi);
	return under.find(inLane) ?? under.at(-1) ?? same.reduce((a, b) => (off(b) < off(a) ? b : a), day);
}

/** A point on screen in `svg`'s user units. */
function userPoint(svg: SVGSVGElement, x: number, y: number): DOMPoint | null {
	const ctm = svg.getScreenCTM();
	return ctm && new DOMPoint(x, y).matrixTransform(ctm.inverse());
}

/**
 * The instant under the pointer on the day `el` is drawn in — the day
 * group it sits inside, or, on the picture's ground, the day whose slot
 * the point is in (a gap belongs to the day above it). Clamped to the
 * day, so a click in the margin is the day's edge; `null` when the
 * picture has no time axis (nowview's snapshot). Read off the picture's
 * own geometry, so it holds at any scale the picture is shown at: the one
 * mapping the time cursor calls too; its line is placed by `placeOf`.
 *
 * A mark is asked about its own stretch of the day; anything else — the
 * ground, the day the strip holds for a gesture — about the stretch the
 * point is over (`stretchAt`).
 */
export function timeAt(el: Element, clientX: number, clientY = 0): Date | null {
	const svg = pictureOf(el);
	const p = svg && userPoint(svg, clientX, clientY);
	if (!svg || !p) return null;
	const days = [...svg.querySelectorAll('[data-lo]')].map((d) => readDay(svg, d));
	const own = el.closest('[data-lo]');
	const found = days.find((d) => d.el === own) ?? days.findLast((d) => d.start <= (d.y ? p.x : p.y)) ?? days[0];
	if (!found) return null;
	const along = found.y ? p.y : p.x;
	const day = own && own !== el ? found : stretchAt(days, found, along, clientX, clientY);
	if (!(day.hi > day.lo)) return null;
	const f = Math.min(1, Math.max(0, (along - day.lo) / (day.hi - day.lo)));
	return new Date(day.from + f * (day.to - day.from));
}

/** Day `i` of `days` drawn on `svg`, with how much its axis moves a millisecond and the cross axis its slot takes. */
function slotOf(svg: SVGSVGElement, days: Day[], i: number) {
	const view = svg.viewBox.baseVal;
	const day = days[i];
	const perMs = (day.hi - day.lo) / (day.to - day.from);
	// A picture with no date column has no label group to read a slot
	// origin from, and `readDay` says so with `-Infinity` (which is what
	// makes `timeAt` fall back to it). The slot is then the whole
	// picture across, which for nowview's one day it is.
	const near = day.y ? view.x : view.y;
	const far = day.y ? view.x + view.width : view.y + view.height;
	const start = Number.isFinite(day.start) ? day.start : near;
	// The next DAY's: a day the clock jumped in is several groups (da-1v9gp).
	const next = days.slice(i + 1).find((d) => d.start !== day.start)?.start;
	return { ...day, perMs, start, end: next !== undefined && Number.isFinite(next) ? next : far };
}

/**
 * Where on `svg` a selection is drawn: the day it belongs to, how far
 * along that day's axis it falls, and how much of the cross axis the day's
 * slot takes. `'snapshot'` for a picture with no time axis at all, `null`
 * when the selection is on none of the days drawn.
 *
 * A RELATIVE selection belongs to the day whose span ENDS at now — the
 * nowview's window — and is measured back from that end, so `-qq` lands
 * on the −10m gridline exactly and STAYS there: the window moves with the
 * minute and the line moves with it. Any other picture, the dayview's day
 * running to midnight, places it at the instant it currently is — and
 * «seven minutes ago» is a later instant every minute, so there the same
 * selection creeps FORWARD tick by tick.
 */
function placeOf(svg: SVGSVGElement, c: Cursor) {
	const days = [...svg.querySelectorAll('[data-lo]')].map((d) => readDay(svg, d));
	if (!days.length) return null;
	// No day with a span at all is the SNAPSHOT — which is not «the instant
	// is off this picture», the window a selection has been panned out of.
	if (!days.some((d) => d.hi > d.lo)) return 'snapshot' as const;
	// A picture that flows has slid its data to the clock since it was drawn, and an instant with it (da_rls053ol).
	const slid = parseFloat(/\((.+)px/.exec(svg.querySelector<SVGElement>('.flow')?.style.transform ?? '')?.[1] ?? '0');
	const at = (i: number) => ({ ...slotOf(svg, days, i), slid });
	const now = c.rel === undefined ? null : nowAlong(svg, days[0].y);
	const ending = now === null ? -1 : days.findIndex((d) => d.hi > d.lo && Math.abs(d.hi - now) <= 1);
	if (ending >= 0) {
		const day = at(ending);
		return { ...day, along: day.hi - (c.rel ?? 0) * 60_000 * day.perMs };
	}
	// A picture drawn AHEAD of now (nowview's `--ahead`, da-hklaz) runs its
	// day on past the line, so the line is INSIDE the day and not at its
	// end; it stays put while the picture slides under it, and a relative
	// selection is measured back from it all the same.
	if (now !== null && svg.querySelector('.flow')) {
		const ahead = days.findIndex((d) => d.hi > d.lo && d.lo <= now && now < d.hi);
		if (ahead >= 0) {
			const day = at(ahead);
			return { ...day, along: now - (c.rel ?? 0) * 60_000 * day.perMs };
		}
	}
	// A nowview's strip cuts its axis at now (da-dv45l): a selection there is
	// the end of the stretch before it.
	const within = (d: Day) => d.hi > d.lo && d.from <= +c.at && +c.at < d.to;
	const i = Math.max(days.findIndex(within), days.findIndex((d) => d.hi > d.lo && d.to === +c.at));
	if (i < 0) return null;
	const day = at(i);
	return { ...day, along: day.lo + (+c.at - day.from) * day.perMs + slid };
}

/**
 * The picture's time axis ON SCREEN: where its span begins and ends in px
 * along the axis it runs, and the two instants those are.
 *
 * What a gesture over the band needs and `timeAt` cannot give it — how
 * much TIME a pixel is worth, for the length of a drag and the distance a
 * pan moves the window (da-rskp). Read through `readDay`, the same reader
 * `timeAt` and `placeOf` go through, so the three cannot come to disagree
 * about where the picture put the hour. `null` for a picture with no time
 * axis at all: nowview's snapshot. Of the stretch holding `at` where there
 * are several, the first otherwise.
 */
export function timeAxis(
	svg: SVGSVGElement,
	at?: number
): { y: boolean; from: number; to: number; lo: number; hi: number } | null {
	const days = [...svg.querySelectorAll('[data-lo]')].map((el) => readDay(svg, el));
	const ctm = days.length && svg.getScreenCTM();
	if (!ctm) return null;
	// The stretch that holds `at`: a nowview cut by its now strip (da-9g3bf,
	// da-6csum) draws the time past the strip a strip further on, so a line
	// through the stretch before it misses the one after by that much.
	const day = (at === undefined ? undefined : days.find((d) => d.from <= at && at <= d.to)) ?? days[0];
	if (!(day.hi > day.lo) || !(day.to > day.from)) return null;
	const screen = (u: number) => {
		const p = new DOMPoint(day.y ? 0 : u, day.y ? u : 0).matrixTransform(ctm);
		return day.y ? p.y : p.x;
	};
	return { y: day.y, from: day.from, to: day.to, lo: screen(day.lo), hi: screen(day.hi) };
}

/** The instant `pos` px along `axis` is, unclamped: a drag may run past the picture. */
export function instantOn(axis: { from: number; to: number; lo: number; hi: number }, pos: number): number {
	return axis.from + ((pos - axis.lo) / (axis.hi - axis.lo)) * (axis.to - axis.from);
}

/** How many milliseconds one pixel along `axis` is worth. */
export const msPerPx = (axis: { from: number; to: number; lo: number; hi: number }): number =>
	(axis.to - axis.from) / (axis.hi - axis.lo);

/**
 * The step a press at a point of `el`'s picture snaps to (`pxStep`), by how
 * far a pixel moves the instant there: the least move of a pixel any way that
 * moves it at all, so either axis is read, a day's clamped end reads its
 * other side, and a pixel across into the next day's band is not the zoom.
 */
export function stepAt(el: Element, clientX: number, clientY = 0): number {
	const t = (dx: number, dy: number) => +(timeAt(el, clientX + dx, clientY + dy) ?? NaN);
	const at = t(0, 0);
	const moves = [[1, 0], [-1, 0], [0, 1], [0, -1]].map(([dx, dy]) => Math.abs(t(dx, dy) - at)).filter((d) => d > 0);
	return pxStep(Math.min(...moves));
}

/** The element the selection's marks are drawn as, ready to append. */
function mark(name: string, attrs: Record<string, string | number>): SVGElement {
	const el = document.createElementNS('http://www.w3.org/2000/svg', name);
	for (const [key, value] of Object.entries(attrs)) el.setAttribute(key, String(value));
	el.setAttribute('pointer-events', 'none');
	return el;
}

/**
 * The selection's line: bright white over a dark casing.
 *
 * Yellow is NOW's alone (da-ex56), so white is the selection's everywhere
 * — this one function draws it for every picture, the nowview's and the
 * dayview's alike, which is what makes the two colours mean one thing each
 * across the page. Written here, not as a token: these are SVG attributes,
 * where `var()` does not reach.
 */
function dottedLine(a: string, b: string, along: number, from: number, to: number): SVGElement[] {
	return (
		[
			['cursor-casing', 'rgba(0, 0, 0, 0.6)', 3.5],
			['cursor', '#ffffff', 1.5]
		] as const
	).map(([cls, stroke, width]) =>
		mark('line', {
			class: `selection ${cls}`,
			[`${a}1`]: along,
			[`${a}2`]: along,
			[`${b}1`]: from,
			[`${b}2`]: to,
			stroke,
			'stroke-width': width,
			'stroke-dasharray': '3 3',
			'vector-effect': 'non-scaling-stroke'
		})
	);
}

/**
 * The arrow at the selection's head (da-rskp — vividn's «maybe … with a
 * little arrow pointing at it too??»): a small solid triangle sitting on
 * the day's leading edge and pointing down the line.
 *
 * Small on purpose: it says WHICH of two dotted lines is the selection
 * without becoming a third mark competing with them. In the picture's own
 * units, which a sized pane asks for at one unit per pixel.
 */
const HEAD = { half: 4, deep: 7 };

function arrowHead(y: boolean, along: number, start: number): SVGElement {
	const { half, deep } = HEAD;
	const points = y
		? [`${start},${along - half}`, `${start},${along + half}`, `${start + deep},${along}`]
		: [`${along - half},${start}`, `${along + half},${start}`, `${along},${start + deep}`];
	return mark('polygon', { class: 'selection cursor-head', points: points.join(' '), fill: '#ffffff' });
}

/**
 * Where the picture puts NOW along a day's axis, when it draws it at all.
 *
 * The CLI's own yellow line (`current-time-line`), read off the picture:
 * present only where now falls inside the window (da-5flt). It is what a
 * RELATIVE selection is measured back from — see `drawCursor`. Beside a
 * now strip the line stands a gap past now, and says where now is in
 * `data-now` (da-9g3bf).
 */
function nowAlong(svg: SVGSVGElement, y: boolean): number | null {
	const line = svg.querySelector('.current-time-line');
	const at = line?.getAttribute('data-now');
	if (at) return Number(at);
	const box = line?.getBoundingClientRect();
	const p = box && userPoint(svg, box.left + box.width / 2, box.top + box.height / 2);
	return p ? (y ? p.y : p.x) : null;
}

/**
 * The selection on `svg`, replacing whatever was drawn before it: the
 * white dotted line where `placeOf` puts it, the arrow at its head, and —
 * when it has a length — the band of the range it covers, behind them both.
 *
 * A picture with no time axis at all is the nowview's SNAPSHOT: one
 * instant, no span to place anything along. There a selection is said by
 * drawing the line THROUGH the chips, top to bottom, so the snapshot reads
 * as «a selected time» rather than as now (da-rskp).
 */
function drawCursor(svg: SVGSVGElement | null, c: Cursor | null | undefined): void {
	svg?.querySelectorAll('.selection').forEach((el) => el.remove());
	if (!svg || !c) return;
	const place = placeOf(svg, c);
	if (!place) return;
	if (place === 'snapshot') return drawOnSnapshot(svg);
	const [a, b] = place.y ? ['y', 'x'] : ['x', 'y'];
	const along = place.along;
	// A window the selection has been panned out of draws none of it.
	if (along < place.lo - 0.5 || along > place.hi + 0.5) return;
	if (c.span) {
		// The range, behind the line that ends it: from `span` minutes
		// before the selection to the selection, or after it when it runs
		// `ahead`, clamped to the day drawn; past a now strip that cuts the
		// axis, on the stretch beyond it (da_rl9derdn).
		const far = placeOf(svg, { at: new Date(place.from + (along - place.slid - place.lo) / place.perMs + reach(c)) });
		const across = far && far !== 'snapshot' && far.start === place.start && far.end === place.end;
		const from = across ? far.along : Math.max(place.lo, Math.min(place.hi, along + reach(c) * place.perMs));
		const [lo, hi] = [Math.min(from, along), Math.max(from, along)];
		svg.append(
			mark('rect', {
				class: 'selection cursor-span',
				[place.y ? 'y' : 'x']: lo,
				[place.y ? 'x' : 'y']: place.start,
				[place.y ? 'height' : 'width']: Math.max(0, hi - lo),
				[place.y ? 'width' : 'height']: Math.max(0, place.end - place.start),
				fill: 'rgba(255, 255, 255, 0.22)'
			}),
			...dottedLine(a, b, from, place.start, place.end)
		);
	}
	svg.append(...dottedLine(a, b, along, place.start, place.end), arrowHead(place.y, along, place.start));
}

/**
 * What collect would log, on `svg` (da-axrdv): the dry run's entry in its
 * field's lane as `fields --json` places it, filled in its colour at 30% and
 * outlined white and dotted, as the selection is — not yet logged, and not
 * now, whose dots are yellow. A length runs back from its time; a switch
 * with none runs to the field's next entry, an end included (`stopOf`), or now, and one still to come
 * is a box at its time with an arrow on; a moment is a ring.
 * At now, beside a now section, it stands in that section (da-gifvw, vividn,
 * 2026-12-01: «it should be drawn at the center of the now section»): a
 * moment at its middle, a switch across the whole of it (da_fnkm11vl), a length
 * through the history to its middle, where NowStrip.svelte's now stands meanwhile.
 */
function drawPreview(svg: SVGSVGElement | null, p: Preview | null): void {
	svg?.querySelectorAll('.preview').forEach((el) => el.remove());
	if (!svg || !p) return;
	const placed = (c: Cursor) => {
		const place = placeOf(svg, c);
		return place && place !== 'snapshot' ? place : null;
	};
	const end = placed({ at: new Date(p.at) });
	if (!end) return;
	// The now section, in the picture's own units: its box on screen, read back.
	const r = svg.querySelector('.at-now rect.now-strip')?.getBoundingClientRect();
	const [c0, c1] = r ? [userPoint(svg, r.left, r.top), userPoint(svg, r.right, r.bottom)] : [];
	const strip = c0 && c1 && (end.y ? { along: [c0.y, c1.y], across: [c0.x, c1.x] } : { along: [c0.x, c1.x], across: [c0.y, c1.y] });
	const stop = Math.min(Date.now(), stopOf(svg, p) ?? Infinity);
	const middle = strip && (strip.along[0] + strip.along[1]) / 2;
	const back = () => (p.dur && !p.point ? (placed({ at: new Date(p.at - p.dur * 1000) })?.along ?? end.lo) : end.along);
	const [from, to] =
		p.now && strip
			? p.point || p.dur
				? [p.point ? middle! : back(), middle!]
				: strip.along
			: p.point || p.dur
				? [back(), end.along]
				: [end.along, (stop < Date.now() ? placed({ at: new Date(stop) })?.along : undefined) ?? placed({ at: new Date(), rel: 0 })?.along ?? end.hi];
	// Across: the field's lane in the band, which the now section spans where there is one.
	const [s0, s1] = strip?.across ?? [end.start, end.end];
	const [lo, hi] = [s0 + p.y * (s1 - s0), s0 + (p.y + p.h) * (s1 - s0)];
	const outline = { class: 'preview', fill: p.color, 'fill-opacity': HINT_OPACITY, stroke: '#ffffff', 'stroke-width': 1.5, 'stroke-dasharray': '3 3', 'vector-effect': 'non-scaling-stroke' };
	// A switch still to come, whose length is unknown, is a box at its time with its arrow on, as a logged one is
	// drawn (da-z8c3c, vividn, 2026-12-03: «a box that starts at the given time and then extending to the right»).
	if (!p.point && !p.dur && !p.now && p.at > Date.now()) {
		const ctm = svg.getScreenCTM();
		const px = 1 / (Math.abs(ctm?.[end.y ? 'd' : 'a'] ?? 1) || 1);
		const box = AHEAD_BOX * px;
		// The arrow's units are the picture's: scaled from px about the box's end, so its head is as a logged one's.
		const arrow = aheadArrow(0, lo / px, (hi - lo) / px, end.y);
		const shift = end.y ? `translate(0 ${end.along + box})` : `translate(${end.along + box} 0)`;
		return void svg.append(
			mark('rect', { ...outline, [end.y ? 'y' : 'x']: end.along, [end.y ? 'x' : 'y']: lo, [end.y ? 'height' : 'width']: box, [end.y ? 'width' : 'height']: hi - lo }),
			mark('path', { ...outline, d: arrow, transform: `${shift} scale(${px})` })
		);
	}
	const [a, b] = [Math.min(from, to), Math.max(from, to)];
	svg.append(
		p.point
			? mark('circle', { ...outline, [end.y ? 'cy' : 'cx']: from, [end.y ? 'cx' : 'cy']: (lo + hi) / 2, r: Math.max(3, (hi - lo) / 2) })
			: mark('rect', { ...outline, [end.y ? 'y' : 'x']: a, [end.y ? 'x' : 'y']: lo, [end.y ? 'height' : 'width']: b - a, [end.y ? 'width' : 'height']: hi - lo })
	);
}

/** The selection and the preview on the picture in `el` again, its data slid from under them. */
export function drawPointed(el: Element | undefined): void {
	const svg = el?.querySelector<SVGSVGElement>('svg.svg') ?? null;
	drawCursor(svg, get(pointed));
	drawPreview(svg, get(preview));
}

/**
 * Where the entries selected were LOGGED, on `svg` (da-k16pi, vividn: «a
 * light tan dotted line with the time of the entry written above it»):
 * the `data-created` of their marks anywhere in `root`, drawn on this
 * picture where one of its days holds it in view. Not a selection — no
 * pill, nothing points at it — and it goes with the selection.
 */
function drawLogged(svg: SVGSVGElement | null, root: ParentNode | null, hids: string[]): void {
	svg?.querySelectorAll('.logged').forEach((el) => el.remove());
	if (!svg || !root) return;
	const chosen = marksIn(root).filter((m) => isSelected(hids, hidOf(m) ?? ''));
	for (const created of new Set(chosen.map((m) => m.getAttribute('data-created')))) {
		const at = new Date(created ?? NaN);
		const place = !isNaN(+at) && placeOf(svg, { at });
		if (!place || place === 'snapshot' || place.along < place.lo || place.along > place.hi) continue;
		const [a, b] = place.y ? ['y', 'x'] : ['x', 'y'];
		const offset = place.el.getAttribute('data-offset');
		const label = mark('text', {
			class: 'logged',
			[a]: place.along,
			[b]: place.start + LOGGED_FONT,
			'text-anchor': 'middle',
			'font-size': LOGGED_FONT,
			fill: LOGGED
		});
		label.textContent = clockLabel(at, offset ? Number(offset) : undefined);
		svg.append(
			label,
			mark('line', {
				class: 'logged',
				[`${a}1`]: place.along,
				[`${a}2`]: place.along,
				[`${b}1`]: place.start + LOGGED_FONT + 2,
				[`${b}2`]: place.end,
				stroke: LOGGED,
				'stroke-width': 1,
				'stroke-dasharray': '1 3',
				'vector-effect': 'non-scaling-stroke'
			})
		);
	}
}

const LOGGED = 'rgba(210, 180, 140, 0.8)';
const LOGGED_FONT = 9;

/**
 * The snapshot's line: the same white dashes, drawn through the middle of
 * the chips rather than at an instant, because the snapshot HAS no axis to
 * put one on. A selection at now is not drawn at all (it is not a
 * selection, #lib/cursor.ts), so a line here always means «not now».
 *
 * The chips are the CLI's own `.now-chunk` rects, so their middle is read
 * off the picture rather than guessed from a canvas width.
 */
function drawOnSnapshot(svg: SVGSVGElement): void {
	const chunks = [...svg.querySelectorAll('.now-chunk')].map((r) => r.getBoundingClientRect());
	if (!chunks.length) return;
	const middle = (Math.min(...chunks.map((r) => r.left)) + Math.max(...chunks.map((r) => r.right))) / 2;
	const p = userPoint(svg, middle, 0);
	if (!p) return;
	const view = svg.viewBox.baseVal;
	svg.append(...dottedLine('x', 'y', p.x, view.y, view.y + view.height), arrowHead(false, p.x, view.y));
}

/** Where a block's drawing begins: its start, or its day's if it began before. */
function drawnStart(mark: Element): Date {
	const from = (el: Element | null) => Date.parse(el?.getAttribute('data-from') ?? '');
	return new Date(Math.max(from(mark), from(mark.closest('[data-lo]'))));
}

/** A mark's own time: a dot's instant, or where a block is drawn from. */
function markTime(mark: Element): Date {
	const at = mark.getAttribute('data-at');
	return at ? new Date(at) : drawnStart(mark);
}

/**
 * The label for a mark: a time, then the mark's title — or, for an entry
 * selected in a picture marked `data-labels="entry"`, the title alone. A
 * dot's time is its own; a block's is the one under `clientX`, or where
 * it is drawn from when there is no pointer — as when it has the
 * keyboard's focus.
 * It is told on the clock the mark is drawn on (da-3ctgr): its stretch's
 * `data-offset`, the one a day was lived by, and the reader's own where
 * the picture names none, as nowview's does not.
 */
export function tipText(mark: Element, clientX?: number): string {
	// A selected entry's label in the day strip is its name alone (da-k16pi).
	if (mark.hasAttribute('data-selected') && mark.closest('[data-labels="entry"]'))
		return mark.getAttribute('data-title') ?? '';
	const when = mark.hasAttribute('data-at') || clientX === undefined ? markTime(mark) : timeAt(mark, clientX);
	const title = mark.getAttribute('data-title') ?? '';
	const offset = mark.closest('[data-lo]')?.getAttribute('data-offset');
	return when ? `${clockLabel(when, offset ? Number(offset) : undefined)} ${title}` : title;
}

/**
 * A FIELD PILL brought out in the picture (da-8810n).
 *
 * vividn, on what a view that cannot filter should do instead: "maybe a
 * highlight outline, so that all the occurences or data of that field is
 * brought out a little bit. nothing too intense, it must still be possible
 * to see all the other data well." So it is an outline around the marks
 * THAT field drew, and nothing at all is done to the others: no dimming,
 * no reordering, no second colour — a reader of a narrowed dayview still
 * reads the whole day.
 *
 * `data-pilled` on the CLI's own `.field[data-field]` groups, and the halo
 * is CSS (`CliOutput.svelte`). No geometry is invented and no field name is
 * guessed: the group already says which field it is.
 */
function highlight(svg: SVGSVGElement | null, field: string | null): void {
	svg?.querySelectorAll('.field[data-pilled]').forEach((g) => g.removeAttribute('data-pilled'));
	if (!svg || field === null) return;
	for (const g of svg.querySelectorAll(`.field[data-field="${CSS.escape(field)}"]`))
		g.setAttribute('data-pilled', '');
}

/**
 * THE SELECTED ENTRIES, brought out in the picture (da-pzzoz).
 *
 * vividn: «when a piece of data is selected through other means (like
 * clicking in tail), then it should be highlighted in the dayview (and
 * nowview if that particular piece of data is represented there)». So this
 * is driven by the bar's `selected` store and by nothing a picture did:
 * every surface that selects an entry — a tail row, a document in the
 * CLI widget, a double tap on a mark — reaches every picture through it.
 *
 * «the field outline will highlight all data in that field, the hid will
 * highlight just one block, I suppose they should look the same». What it
 * wears is `outlineSelected`, and every other mark dimmed (CliOutput.svelte).
 */
function bringOut(svg: SVGSVGElement | null, hids: string[]): void {
	svg?.querySelectorAll('[data-selected]').forEach((m) => m.removeAttribute('data-selected'));
	if (!svg || !hids.length) return;
	for (const mark of marksIn(svg)) {
		const hid = hidOf(mark);
		if (hid && isSelected(hids, hid)) mark.setAttribute('data-selected', '');
	}
}

/**
 * Whether `root`, a picture or the day strip's days together, draws a selected
 * mark, which dims the rest (CliOutput.svelte). An attribute and not `:has`:
 * over the strip, each element a pan adds or takes away makes Chromium ask
 * again and restyle every mark (da-uovtn).
 */
const dimOthers = (root: Element) => root.toggleAttribute('data-dims', !!root.querySelector('[data-selected]'));

/**
 * A mark's box as it is SEEN: one that flows (nowview's `--ahead`, da-hklaz)
 * is drawn on past the now-line, where its clip hides it, and its box would
 * take the outline there — so it stops at the line. A mark past the clip is
 * whole (da-7257d).
 */
function shownBox(mark: Element): DOMRect {
	const box = mark.getBoundingClientRect();
	const line = mark.closest('[clip-path^="url(#flow-past"]') && mark.closest('svg')?.querySelector('.current-time-line')?.getBoundingClientRect();
	if (!line) return box;
	if (mark.closest('[data-axis]')?.getAttribute('data-axis') === 'y')
		return new DOMRect(box.x, box.y, box.width, Math.max(0, Math.min(box.bottom, line.top) - box.y));
	return new DOMRect(box.x, box.y, Math.max(0, Math.min(box.right, line.left) - box.x), box.height);
}

/**
 * THE ONE MARKER on a picture's marks: a pixel's outline around each selected
 * mark and the mark with the keyboard's focus, the same at any zoom (da-67mwa,
 * da-rvbns, vividn: «Subtle outline»). A halo or a
 * ring on the mark is drawn in its own units, which the crop and a gesture
 * stretch, and non-scaling-stroke leaves the svg's own CSS transform out; so
 * these are boxes beside the svg, in its `.slide` where it has one, so a pan
 * carries them, read where the marks are SEEN.
 *
 * A picture calls it as its marks or the selection change. A widget that
 * stretches or moves a picture any other way calls it at each step.
 */
export function outlineSelected(root: ParentNode | null | undefined): void {
	for (const layer of root?.querySelectorAll('.outlines') ?? []) {
		const boxes = [...(layer.previousElementSibling?.querySelectorAll('[data-selected], [data-state]:focus-visible') ?? [])]
			.map((m) => ({ m, r: shownBox(m) }))
			.filter(({ r }) => r.width && r.height);
		// The same boxes moved, none swapped: the nowview reads a picture's
		// children changing as a redraw and comes back here (`place`).
		while (layer.childElementCount > boxes.length) layer.lastElementChild!.remove();
		while (layer.childElementCount < boxes.length) layer.append(document.createElement('span'));
		if (!boxes.length) continue;
		const home = layer.getBoundingClientRect();
		boxes.forEach(({ m, r }, i) => {
			const o = layer.children[i] as HTMLElement;
			o.className = 'outline';
			o.classList.toggle('dot', m.localName === 'circle');
			o.classList.toggle('focus', m.matches(':focus-visible'));
			o.style.cssText = `left:${r.left - home.left}px;top:${r.top - home.top}px;width:${r.width}px;height:${r.height}px`;
		});
	}
}

/** How soon a second tap makes a DOUBLE tap, in ms, and how near the first it must land, in px. */
export const DOUBLE_MS = 300;
const DOUBLE_SLOP = 24;

/** The last tap on a picture: when, where, and the hid pill as it was before it. */
let last: { t: number; x: number; y: number; hid: Pill | undefined } | null = null;

type At = { clientX: number; clientY: number; timeStamp: number };

/**
 * Whether a press or a tap at `e` is the SECOND of a double tap: soon after
 * the last tap on a picture, and near it. The nowview and the dayview read
 * it at the press, where a drag on it selects a duration (da-w6yft).
 */
export const secondTap = (e: At): boolean =>
	!!last && e.timeStamp - last.t < DOUBLE_MS && Math.hypot(e.clientX - last.x, e.clientY - last.y) <= DOUBLE_SLOP;

/**
 * A double tap puts back the hid pill as it was before its first tap
 * (da-fzdkc), whatever its second then does: a time, or a duration
 * dragged out (da-w6yft).
 */
export function takeBackTap(): void {
	const was = last?.hid;
	last = null;
	pills.update((all) =>
		all.some((p) => p.kind === 'hid')
			? all.flatMap((p) => (p.kind !== 'hid' ? [p] : was ? [was] : []))
			: [...all, ...(was ? [was] : [])]
	);
}

/**
 * A tap on a picture, at `mark` or on ground: the entry it names is
 * selected, as a tap on it does — the hid pill, and the time pill it
 * replaces taken away — and `true`; `false` where the caller selects the
 * time instead.
 *
 * vividn: a tap «in dayview or nowview selects an existing piece of data
 * and creates an hid pill RATHER THAN a time pill» (da-pzzoz, where it was
 * a double tap; a single one since da-xg1vi). So the cursor is cleared
 * here, and the press is marked spent so the click and the lift that
 * share this finger do not make another.
 *
 * And vividn, 2026-10-28 (da-fzdkc): «double tapping chooses a time, but
 * it should also leave what was selected before the double tap selected
 * (including nothing if nothing was selected beforehand). Tapping (not
 * double tapping) on an entry that is already selected should unselect
 * it». So a tap on the entry selected unselects it and is spent, and a
 * second tap within DOUBLE_MS puts back the hid pill the first found and
 * is the time. Ctrl or ⌘ toggle, and a locked pill accumulates.
 */
export function inspectMark(
	mark: Element | null,
	e: { ctrlKey: boolean; metaKey: boolean; clientX: number; clientY: number; timeStamp: number },
	root: ParentNode | null = pictureOf(mark ?? document.body)
): boolean {
	const hidPill = () => get(pills).find((p) => p.kind === 'hid');
	const plain = !e.ctrlKey && !e.metaKey;
	if (plain && secondTap(e)) {
		takeBackTap();
		return false;
	}
	last = plain ? { t: e.timeStamp, x: e.clientX, y: e.clientY, hid: hidPill() } : null;
	const hid = hidOf(mark);
	if (!hid || !mark) return false;
	if (plain && !hidPill()?.locked && get(selected).includes(hid)) removePill('hid');
	else {
		const order = root ? marksIn(root).map(hidOf).filter((h): h is string => !!h) : [hid];
		pointAt(null);
		select(hid, inspectMods(e), order);
	}
	spendPress();
	return true;
}

let tips = 0;

/** What `picture` draws: the CLI's text, or the page's node of it, and since when it may lack what another device has. */
export type PictureOf = { text: string; svg?: SVGSVGElement };

/**
 * Whether something ABOVE this picture takes the pointer itself.
 *
 * The nowview's band does (da-rskp): a press there is one of four
 * gestures, and what a tap on it MEANS is a relative selection that does
 * not move the window — not the absolute instant this action sets. One
 * attribute and no import either way, the same idiom as `data-pans`
 * (PaneFrame.svelte). Asked at the press rather than at mount, because a
 * picture outlives the trees it is drawn in.
 */
const ownsPointer = (node: HTMLElement) => !!node.closest('[data-points="own"]');

/**
 * Svelte action: draw `text` into `node` and make its marks answer a
 * mouse and the keyboard with a label — the time and what the mark is. A
 * tap selects and says none (da-rvbns). Nothing is shown over empty space.
 *
 * And the time cursor (da-wnt2, #lib/cursor.ts): a tap on a day's ground,
 * a right click, or a double tap points the page at
 * the time under it — a tap on a mark selects its entry (da-xg1vi) — Enter
 * on a mark at the mark's own time, and wherever the cursor falls
 * on one of the picture's days a dotted line marks it, redrawn with the
 * picture.
 *
 * `svg`, where given, is the picture already a node of this page and
 * sanitized (`sanitizeSvg`): the day strip's band laid out from a held layer
 * (da-mi2s6), drawn as it is rather than serialized and parsed again. One
 * on screen elsewhere is drawn as a copy.
 */
export function picture(node: HTMLElement, { text, svg: given }: PictureOf) {
	const tip = document.createElement('div');
	tip.className = 'tip';
	tip.id = `picture-tip-${++tips}`;
	tip.setAttribute('role', 'tooltip');
	tip.hidden = true;
	const outlines = document.createElement('div');
	outlines.className = 'outlines';

	const own = () => ownsPointer(node);
	/** Where the marks whose log time this picture draws are: the day strip's, all its bands. */
	const logs = () => node.closest('[data-labels="entry"]');

	let shown: Element | null = null;
	/** Where the pointer was when `shown` was labeled: a block's time is the one under it. */
	let shownX: number | undefined;
	const marks = () => [...node.querySelectorAll('[data-state]')];
	const markAt = (target: EventTarget | null) =>
		target instanceof Element ? target.closest('[data-state]') : null;

	function show(mark: Element | null, x = 0, y = 0, clientX?: number) {
		// Hidden already: nothing to write. A drag hides the label on every
		// move, and each write restyled the tip and laid the page out (da-uovtn).
		if (!mark && !shown && tip.hidden) return;
		shown?.removeAttribute('aria-describedby');
		shown = mark;
		tip.hidden = !mark;
		if (!mark) return;
		mark.setAttribute('aria-describedby', tip.id);
		shownX = clientX;
		tip.textContent = tipText(mark, clientX);
		// Beside the pointer, and turned back inside the window at its
		// edges — a phone's included.
		// Measured from a known origin. The tip is `position: fixed` with no
		// offsets until the two lines below, so until then it sits at its
		// STATIC position — and a shrink-to-fit box there is only as wide as
		// the room to the right of it. In the day strip, whose bands start
		// after the date column (da-iu9i), that read ~70px narrow and the
		// clamp let the label off the right of a 390px screen.
		tip.style.left = '0px';
		tip.style.top = '0px';
		const { width, height } = tip.getBoundingClientRect();
		tip.style.left = `${Math.max(4, Math.min(x + 12, innerWidth - width - 4))}px`;
		tip.style.top = `${y + 16 + height <= innerHeight ? y + 16 : Math.max(4, y - height - 8)}px`;
	}

	function draw(text: string, given?: SVGSVGElement) {
		// The keyboard's alone: `focus()` on a mark a press focused would read
		// as the keyboard's (:focus-visible), and outline it.
		const focused = document.activeElement?.matches(':focus-visible') ? marks().indexOf(document.activeElement) : -1;
		const labeled = !!shown && shown === document.activeElement;
		show(null);
		const svg = given ? (given.isConnected ? (given.cloneNode(true) as SVGSVGElement) : given) : inlineSvg(text);
		svg?.classList.add('svg');
		svg?.setAttribute('role', 'group');
		// A mark's own transform goes to a group around it, drawn the same:
		// the day strip scales a mark back about its own middle (da-dqbso),
		// which a transform on the mark itself would be composed inside.
		for (const el of svg?.querySelectorAll('.point-fg[transform]') ?? []) {
			const g = document.createElementNS('http://www.w3.org/2000/svg', 'g');
			g.setAttribute('transform', el.getAttribute('transform')!);
			el.removeAttribute('transform');
			el.replaceWith(g);
			g.append(el);
		}
		// A picture a pan slides (`data-slides`: the day strip's bands, the
		// nowview's) is held in a box of its own, which the pan moves: a move
		// of the svg root itself lays out every text in it again (da-uovtn).
		const slide = svg && node.closest('[data-slides]') ? document.createElement('div') : null;
		if (slide) {
			slide.className = 'slide';
			slide.append(svg!, outlines);
		}
		node.replaceChildren(...(slide ? [slide] : svg ? [svg, outlines] : []), tip);
		const drawn = marks();
		for (const mark of drawn) mark.setAttribute('tabindex', '0');
		// A redraw replaces every mark; the keyboard keeps its place, and its
		// label only if it had one: a mark a press focused and a pan then
		// took the label off stays unlabeled (da-tke7i). And nothing moves for
		// it: a reader scrolled away from that mark stays where they are (da-332xu).
		(drawn[focused] as SVGElement | undefined)?.focus({ preventScroll: true });
		if (!labeled) show(null);
		drawCursor(svg, sel);
		drawPreview(svg, ahead);
		highlight(svg, pilled);
		bringOut(svg, chosen);
		dimOthers(logs() ?? node);
		outlineSelected(node);
		drawLogged(svg, logs(), chosen);
	}

	/**
	 * A redraw that lands while a press is down on the picture waits for
	 * the lift (da-hn2w6). It replaces the element the press went down on,
	 * and the browser then has nothing to dispatch the click at: the press
	 * set no cursor and said nothing. Drawn a task after the lift, which is
	 * after its click; at the lift itself for a press that traveled, which
	 * has no click to wait for. A zoom's release hands the day strip's band
	 * a picture at the new window's width, which the band is mapped by from
	 * then on: held a task, the old picture was shown at that map (da-mdfkf).
	 */
	let pressed = false;
	let late: PictureOf | null = null;
	// A task, or what a test says in `datum.liftHoldMs`: a runner whose next
	// read lands inside the task then reads inside it every run (da-49ssb).
	// Read only in a build made for tests (da-zl2xa), as sync's levers are.
	const liftHold = () => {
		if (!__DATUM_TEST_LEVERS__) return 0;
		try {
			return Number(localStorage.getItem('datum.liftHoldMs')) || 0;
		} catch {
			return 0;
		}
	};
	let lifting: ReturnType<typeof setTimeout> | undefined;
	const hold = (e: PointerEvent) => {
		// Only the press a click comes of: a right press's lift may go to
		// the browser's menu and never arrive.
		if (e.button !== 0) return;
		clearTimeout(lifting);
		pressed = true;
	};
	const lift = () => {
		if (!pressed) return;
		clearTimeout(lifting);
		const release = () => {
			pressed = false;
			if (late !== null) draw(late.text, late.svg);
			late = null;
		};
		if (pressTraveled()) release();
		else lifting = setTimeout(release, liftHold());
	};
	const LIFTS = ['pointerup', 'pointercancel', 'contextmenu'];

	let sel: Cursor | null = null;
	/** What collect would log, as the last dry run said. */
	let ahead: Preview | null = null;
	/** The field the bar's pill names, as the last change left it. */
	let pilled: string | null = null;
	/** The entries the bar's hid pill names, as the last change left it. */
	let chosen: string[] = [];
	let down = { x: NaN, y: NaN };
	const press = (e: PointerEvent) => void (down = { x: e.clientX, y: e.clientY });

	/** The instant under a pointer event, on the day it landed in. */
	const timeOf = (e: MouseEvent) => (e.target instanceof Element ? timeAt(e.target, e.clientX, e.clientY) : null);

	/** Point the page at the time under `e`. */
	function pointTime(e: MouseEvent): boolean {
		const at = timeOf(e);
		if (!at || !(e.target instanceof Element)) return false;
		setCursor(at, stepAt(e.target, e.clientX, e.clientY));
		return true;
	}

	/**
	 * The right click is a TIME, wherever it lands (da-xg1vi, vividn: «long
	 * tap / right click → select a time»). On `contextmenu`, the one of a
	 * right press's events with a default to suppress. A band that takes the
	 * pointer itself (the nowview's) answers it there.
	 */
	const chord = (e: MouseEvent) => {
		if (pressSpent() || own()) return;
		if (Math.hypot(e.clientX - down.x, e.clientY - down.y) > CLICK_SLOP) return;
		if (!pointTime(e)) return;
		spendPress();
		e.preventDefault();
	};

	// A tap: the entry under it, or the time where there is none (da-xg1vi,
	// vividn: «single tap → select a piece of data; single tap where there
	// is no data … → select a time»). Not a press another listener already
	// answered, and not one that traveled: that was a pan or a scroll.
	const click = (e: MouseEvent) => {
		if (pressSpent() || own() || pressTraveled()) return;
		if (inspectMark(markOf(e.target), e, node)) return;
		pointTime(e);
	};
	// Enter on a focused mark selects the mark's own time — and it does so
	// even where the POINTER is somebody else's. The nowview's band takes
	// clicks (`data-points="own"`), and returning early here took the
	// keyboard's way to select with them: on main Enter in the band made
	// `-t 14:30`, and on the first head of da-rskp it made no pill at all
	// (vremya on PR #48). There the selection is marked as the band's, so
	// it leaves the window where it is — the same rule a tap there follows.
	const enter = (e: KeyboardEvent) => {
		const mark = e.key === 'Enter' && markAt(e.target);
		if (!mark) return;
		if (own()) pointAt({ at: markTime(mark), from: 'nowview' });
		else setCursor(markTime(mark));
	};

	// A pan never labels what it passes over (da-xg1vi): a drag that traveled
	// hides the label. A finger never labels: its tap selects, and a selection
	// says no label (da-67mwa, da-rvbns, vividn: «it still produces a label.
	// Please remove this selection marker»).
	const point = (e: PointerEvent) =>
		e.pointerType === 'touch' || (e.buttons && pressTraveled())
			? show(null)
			: show(markAt(e.target), e.clientX, e.clientY, e.clientX);
	const leave = () => show(null);
	// The keyboard's focus alone: a press focuses the mark too, and is a selection.
	const focus = (e: FocusEvent) => {
		outlineSelected(node);
		const mark = markAt(e.target);
		if (!mark?.matches(':focus-visible')) return;
		const box = mark.getBoundingClientRect();
		show(mark, box.left, box.bottom);
	};
	const unfocus = () => {
		outlineSelected(node);
		show(null);
	};
	const blur = () => show(null);
	const away = (e: PointerEvent) => !node.contains(e.target as Node) && show(null);

	draw(text, given);
	node.addEventListener('pointermove', point);
	node.addEventListener('pointerdown', point);
	node.addEventListener('pointerleave', leave);
	// The wheel scrolls and pans: the label would stay where the mark was.
	node.addEventListener('wheel', blur, { passive: true });
	node.addEventListener('focusin', focus);
	node.addEventListener('focusout', unfocus);
	document.addEventListener('pointerdown', away);
	node.addEventListener('pointerdown', press);
	node.addEventListener('pointerdown', hold);
	// On the document, in capture: the lift may land anywhere on the page.
	for (const type of LIFTS) document.addEventListener(type, lift, true);
	// And the window losing focus: a button let go over another app never
	// lifts here. Not in capture, where every element's own blur would be one.
	window.addEventListener('blur', lift);
	node.addEventListener('contextmenu', chord);
	node.addEventListener('click', click);
	node.addEventListener('keydown', enter);
	const unsubscribe = pointed.subscribe((c) => {
		sel = c ?? null;
		drawCursor(node.querySelector('svg'), sel);
	});
	const unpreviewed = preview.subscribe((p) => drawPreview(node.querySelector('svg'), (ahead = p)));
	// Marked on the picture already drawn, not by redrawing it: a pill is
	// not a new command, and asking datum for the day again to outline one
	// of its fields would be a process per gesture.
	const unpilled = fieldPill.subscribe((field) => {
		pilled = field;
		highlight(node.querySelector('svg'), pilled);
	});
	// The selection, the same way and for the same reason — and from the
	// STORE, so an entry selected in the tail is brought out here without
	// the two surfaces knowing about each other.
	const unchosen = selected.subscribe((hids) => {
		chosen = hids;
		bringOut(node.querySelector('svg'), chosen);
		dimOthers(logs() ?? node);
		outlineSelected(node);
		drawLogged(node.querySelector('svg'), logs(), chosen);
		// The label up says whether its entry is selected.
		if (shown) tip.textContent = tipText(shown, shownX);
	});
	return {
		update: (next: PictureOf) => {
			if (next.text === text && next.svg === given) return;
			[text, given] = [next.text, next.svg];
			if (pressed) late = next;
			else draw(text, given);
		},
		destroy: () => {
			document.removeEventListener('pointerdown', away);
			for (const type of LIFTS) document.removeEventListener(type, lift, true);
			window.removeEventListener('blur', lift);
			clearTimeout(lifting);
			unsubscribe();
			unpreviewed();
			unpilled();
			unchosen();
		}
	};
}
