// The time cursor (da-wnt2): the one instant the page is pointed at.
//
// A tap on a drawn day sets it (the `picture` action, #lib/hover.ts) where
// it falls on ground or the time axis, or on the entry already selected, or
// as a long tap or a right click; a tap on a mark selects that entry
// instead (da-xg1vi, the table at the head of #lib/nowpoint.ts). Then
// every picture draws a dotted line where it falls, the nowview widget
// centres on it, and the bar holds it as ONE `time` pill — the argv the
// CLI reads it as, so a line typed after it is logged at it. The pill is
// the cursor's other face: its × clears the cursor, and a cleared cursor
// takes the pill away. Other pills are left alone.
//
// That one pill is DRAWN in two sections (da-ui4i): a date — `-y`, `-yy`,
// `sep14`, `2025-09-14` — and a time, divided by a hairline, each
// pressable on its own. Only the drawing is short: the pill's text, and so
// the argv, stays the `-t` the CLI reads, because `sep14` is a date the
// CLI searches for in the PAST by default (`apr29` in
// datum-parse/src/time/date.rs) while the cursor may be pointed later in
// this year, and a pill must mean the instant it was set to.
//
// A selection is not always an absolute instant (da-rskp). Pointed INTO
// the nowview while its window is on now, it is RELATIVE: `rel` minutes,
// to the second, back from whenever the command finally runs — `-q` for
// five, `-t -7` for seven, `-t -20s` for twenty seconds (`relArg`). The axis
// it was dropped on is relative too, so the
// white line stays on its gridline as the minutes pass, and `occur coffee`
// typed after it is logged that long before the moment of the Enter, not
// before the moment of the click. On an ABSOLUTE axis — the dayview's —
// the same selection is drawn at now − `rel`, and moves with the minute:
// that is what `pointed` is for, and every picture draws from it.
//
// A selection may also have a LENGTH: `span` minutes, to the second, ENDING at the
// selection, drawn as a white band and carried as a second pill, because
// a duration runs back from the entry's time (da-zwct). `rel: 0` is the
// length that ends NOW — the nowview's own gesture — and makes the length
// pill alone, since the entry's time is already now and needs no `-t` at
// all. A length `ahead` runs FORWARD from the selection instead, `+5m`
// (`dur=+5m`, da-vvo03), collect's dur dragged right.
//
// HOW a range spells itself is the view it was MADE in (da-ku7y), and
// nothing else: the two spellings are the same block to the CLI, and
// which one a person reads is what teaches them the flag they did not
// know. A range dragged in the nowview is minutes, so it says `-t` and
// `30m` (`dur=30m` on the line, `pillWord` in #lib/commands.ts). One
// dragged across a day of the strip is two clock times read off a wall —
// usually long, usually remembered as "nine to half ten" — so it says `start_time=09:00 end_time=10:30`, which is the
// pair the CLI lifts onto at and dur (da-mjwq). The other view
// DRAWS the range all the same; it does not re-spell it.

import { browser } from '$app/env';
import { derived, get, writable } from 'svelte/store';
import { follow, holdsBar } from './back.js';
import { CLOCK_ID, DATE_ID, onClock, pills, selected, type Pill, type PillSection } from './bar.js';
import { dateLabel as isoDate, localTime, minute, now as clockNow } from './clock.js';
import { relArg } from './nowpoint.js';

/**
 * Where the page is pointed.
 *
 * `at` is always the instant, resolved when the selection was made; for a
 * relative one it goes stale by a minute at a time, which is why readers
 * take `pointed` below rather than this. `rel`, `span` and `from` are the
 * three things a selection can carry beyond its instant.
 */
export interface Cursor {
	/** The instant pointed at. */
	at: Date;
	/** Minutes back from NOW, to the second, when the selection is relative. */
	rel?: number;
	/**
	 * When a relative time that settles was set, in ms, the clock's drag's (da_xrp4pjsc): `SETTLE_MS` later it is the
	 * instant it stood for then, `at`, which the pictures draw from the first, so the switch moves nothing on them.
	 */
	since?: number;
	/** Minutes, to the second, of range ENDING at the selection — the length pill. */
	span?: number;
	/** The length runs forward from the selection, `dur=+N` (da-vvo03). */
	ahead?: boolean;
	/**
	 * What made it. The nowview centres its window on a dayview's instant
	 * alone (da-nwf1h); the day strip is how a range comes to be spelled
	 * with the CLI's two keys rather than with a length.
	 */
	from?: 'nowview' | 'daystrip';
}

export const cursor = writable<Cursor | null>(null);

/** The time menu (TimePicker.svelte) is open, over the time controls. */
export const pickTime = writable(false);
/** Months from the time's own that its calendar shows, `null` while it shows none. */
export const turned = writable<number | null>(null);

/** The times chosen, however they were, newest first: what the time menu's «last» walks back through (da_zceqyelw). */
export const setTimes = writable<Date[]>([]);
/** Ms within which a time moved again is the same one still being set, a drag's or a button's steps. */
const SETTING_MS = 5000;
/** When the newest of them was last moved; 0 once it is done with. */
let setting = 0;
function remember(at: Date): void {
	setTimes.update((all) => {
		const others = all.filter((t) => +t !== +at);
		const known = others.length < all.length;
		const same = !known && Date.now() - setting < SETTING_MS;
		// One of them chosen again comes first, and a walk's next does not take its place.
		setting = known ? 0 : Date.now();
		return [at, ...others.slice(same ? 1 : 0)].slice(0, 30);
	});
}

/** When the cursor's pills were last written, which a bare `-t HH:MM` is the day of. */
let spelled = new Date();

const MINUTE = 60_000;
/** How long a time dragged from now stays relative, with nothing run (da_xrp4pjsc). */
const SETTLE_MS = MINUTE;
const DAY = 24 * 60 * 60_000;
const pad = (n: number) => String(n).padStart(2, '0');
export const MONTHS = ['jan', 'feb', 'mar', 'apr', 'may', 'jun', 'jul', 'aug', 'sep', 'oct', 'nov', 'dec'];

/** The clock time `at` reads on the page's wall, with its seconds when it has any. */
const clock = (at: Date) =>
	`${pad(at.getHours())}:${pad(at.getMinutes())}${at.getSeconds() ? `:${pad(at.getSeconds())}` : ''}`;

/**
 * The UTC offset `at` must say for its clock time to be read as it, or
 * nothing (da-fir4a). A clock the day reads twice, the hour the clocks go
 * back over, is asked about by the CLI's `-t` (da-6i7l1), so each of its
 * two occurrences says its own: `+02:00`, then `+01:00`. The other one is
 * as far off as the offset moves within three hours either side.
 */
function offset(at: Date): string {
	const east = (t: number) => -new Date(t).getTimezoneOffset();
	const wall = (t: number) => new Date(t).toString().slice(0, 24);
	const twice = [-3, 3].some((h) => {
		const other = +at + (east(+at) - east(+at + h * 3_600_000)) * MINUTE;
		return other !== +at && wall(other) === wall(+at);
	});
	if (!twice) return '';
	const e = east(+at);
	return `${e < 0 ? '-' : '+'}${pad(Math.floor(Math.abs(e) / 60))}:${pad(Math.abs(e) % 60)}`;
}

/**
 * `-t` as the CLI parses it, in the page's zone: `HH:MM` today (`HH:MM:SS`
 * off a whole minute), the dated `YYYY-MM-DDTHH:MM` another day (`-t "YYYY-MM-DD HH:MM"` it
 * does not read), and dated with its offset when the clock time alone
 * would be read as an earlier instant.
 */
export function timeArg(at: Date, now = new Date()): string {
	const day = `${at.getFullYear()}-${pad(at.getMonth() + 1)}-${pad(at.getDate())}`;
	const off = offset(at);
	return !off && at.toDateString() === now.toDateString() ? clock(at) : `${day}T${clock(at)}${off}`;
}

/** The instant `-t <arg>` names, as `timeArg` writes it; `null` if it is not one. */
export function timeArgAt(arg: string, now = new Date()): Date | null {
	// With its offset it is ISO, which `Date` reads as the CLI does.
	if (/^\d{4}-\d\d-\d\dT\d\d:\d\d(?::\d\d)?[+-]\d\d:\d\d$/.test(arg)) return new Date(arg);
	const m = /^(?:(\d{4})-(\d\d)-(\d\d)T)?(\d\d):(\d\d)(?::(\d\d))?$/.exec(arg);
	if (!m) return null;
	const [y, mo, d] = m[1] ? [+m[1], +m[2] - 1, +m[3]] : [now.getFullYear(), now.getMonth(), now.getDate()];
	return new Date(y, mo, d, +m[4], +m[5], +(m[6] ?? 0));
}

/** Midnight of the day `at` falls in, for counting calendar days. */
const midnight = (at: Date) => new Date(at.getFullYear(), at.getMonth(), at.getDate()).getTime();

/** Calendar days from the day of `at` to that of `now`: 1 is yesterday, under 0 a coming one. */
const daysBack = (at: Date, now = new Date()) => Math.round((midnight(now) - midnight(at)) / DAY);

/**
 * How the cursor's DATE is drawn (da-ui4i): nothing at all today, the `-y`
 * and `-yy` the CLI itself takes for the two days before it, the short
 * `sep14` for any other date this year, and the full `2025-09-14` once the
 * year is not this one — «sufficiently far back» said as one rule.
 *
 * vividn, 2026-09-16: "for other dates, use a short from like sep14 to keep
 * it small unless it is sufficiently far back in time."
 */
export function dateLabel(at: Date, now = new Date()): string | null {
	const days = daysBack(at, now);
	if (days === 0) return null;
	if (days === 1) return '-y';
	if (days === 2) return '-yy';
	if (at.getFullYear() !== now.getFullYear())
		return `${at.getFullYear()}-${pad(at.getMonth() + 1)}-${pad(at.getDate())}`;
	return `${MONTHS[at.getMonth()]}${at.getDate()}`;
}

/** What the clock says of a whole day chosen (da_zkz52765): «full day» today, «yesterday», `-2d` to `-7d`, and past that, or to come, its date. */
export function dayWord(at: Date, now = new Date()): string {
	const back = daysBack(at, now);
	if (back === 0) return 'full day';
	if (back === 1) return 'yesterday';
	return back > 1 && back <= 7 ? `-${back}d` : dateLabel(at, now)!;
}

/**
 * The pill's two sections: the date, when there is one to say, and the
 * time. Pressing the date leaves the time behind — today's date implied,
 * which is what a bare `-t HH:MM` means — and pressing the time takes the
 * whole pill, and so the cursor, away. A time that says its offset in the
 * argv says it here too, or the two lanes of a repeated hour read alike.
 */
export function pillSections(at: Date, now = new Date()): PillSection[] {
	const bare = { text: clock(at) };
	const time = { text: bare.text + offset(at) };
	const date = dateLabel(at, now);
	return date === null ? [time] : [{ text: date, rest: { text: `-t ${bare.text}`, sections: [bare] } }, time];
}

/** A time as the page says one, the selection pill's date and clock (`-yy 10:00`), so it reads as the tail beside it does. */
export const when = (iso: string): string =>
	pillSections(new Date(iso))
		.map((p) => p.text)
		.join(' ');

/** To the nearest `step` seconds: a whole minute unless the view says finer. */
const toStep = (at: Date, step = 60) => new Date(Math.round(at.getTime() / (step * 1000)) * step * 1000);

/**
 * The instant `rel` minutes back from now, from now floored to the unit
 * `rel` is in: the minute for whole minutes, the second otherwise, so a
 * `-t -20s` is drawn 20 s before now and not up to 79.
 */
const back = (rel: number, now = Date.now()) => {
	const unit = Number.isInteger(rel) ? MINUTE : 1000;
	return new Date(Math.floor(now / unit) * unit - Math.round(rel * MINUTE));
};

/** Minutes to the second, never negative, and 0 read as «none» for a span. */
const whole = (n: number | undefined) => (n === undefined ? undefined : Math.max(0, Math.round(n * 60)) / 60);

/**
 * Whether this selection is a range that says its two EDGES — the day
 * strip's spelling (da-ku7y). Anything else says an instant and a length.
 */
const edged = (c: Cursor): boolean => c.from === 'daystrip' && !!c.span && !c.ahead;

/** Ms from the selection to its range's other edge: back for a length ending there, forward for one `ahead`. */
export const reach = (c: Cursor): number => (c.ahead ? 1 : -1) * (c.span ?? 0) * MINUTE;

/** Where a range begins: its length before the instant it ends at. */
const startOf = (c: Cursor): Date => new Date(+c.at - Math.round((c.span ?? 0) * 60) * 1000);

/**
 * The instant a selection puts on the command line, or `null` when it has
 * none to put there: `rel: 0` ends its range at now, and now is what an
 * entry's time already is.
 */
export function cursorArg(c: Cursor, now = new Date()): string | null {
	if (c.rel === 0) return null;
	if (c.since !== undefined) return `-t ${farArg(c.rel!)}`;
	if (c.rel !== undefined) return relArg(c.rel);
	// The strip's range ENDS here, and `end_time=` is the CLI's word for
	// that — the same `-t` value, under the key that says which edge it is.
	return `${edged(c) ? 'end_time=' : '-t '}${timeArg(c.at, now)}`;
}

/** The LENGTH pill's id — the second half of a range, however it is spelled. */
export const SPAN_ID = 'cursor-span';

/** A length as the CLI prints one: `25m`, `1h`, `1h30m`, `1h30m15s`, `45s` (da-g2ruk). */
export function lengthArg(minutes: number): string {
	const all = Math.round(minutes * 60);
	const [h, m, s] = [Math.floor(all / 3600), Math.floor(all / 60) % 60, all % 60];
	return `${h ? `${h}h` : ''}${m || (!h && !s) ? `${m}m` : ''}${s ? `${s}s` : ''}`;
}

/** Minutes back from now as the clock's drag says them: `-12m`, `+10m`. */
export const farArg = (rel: number): string => `${rel < 0 ? '+' : '-'}${lengthArg(Math.abs(rel))}`;

/** What the length pill says: the range's other edge, or the length between them. */
const spanArg = (c: Cursor, now = new Date()): string =>
	edged(c) ? `start_time=${timeArg(startOf(c), now)}` : `${c.ahead ? '+' : ''}${lengthArg(c.span ?? 0)}`;

/**
 * The pills a selection is: its time, when it has one, and its length,
 * when it has one — the edged range reading `start_time=` first, because
 * that is the order a person says a block in and the order the two words
 * teach best.
 */
function cursorPills(c: Cursor, now: Date): Pill[] {
	const arg = cursorArg(c, now);
	const time =
		arg === null
			? []
			: [
					{
						id: CLOCK_ID,
						kind: 'time',
						text: arg,
						// A relative pill is one short word already, and a keyed
						// one says which edge it is in the word itself; only the
						// bare absolute pill wants dividing (da-ui4i).
						...(c.rel === undefined && !edged(c) ? { sections: pillSections(c.at, now) } : {}),
						...(c.rel !== undefined && c.from === 'nowview' ? { fromNow: true } : {})
					}
				];
	const span = c.span ? [{ id: SPAN_ID, kind: 'dur', text: spanArg(c, now) }] : [];
	return edged(c) ? [...span, ...time] : [...time, ...span];
}

/**
 * Point the page at a selection, or clear it with `null`.
 *
 * `rel` minutes back from now makes it RELATIVE (less than none, that far
 * ahead: `-t +N`, da-nv4g5), `at` makes it absolute,
 * and `span` gives it a length ending there, or starting there with `ahead`. `rel` is rounded to the
 * second, and `at` to the `step` seconds the view that made it says
 * (`tapStep`, `pxStep`), a whole minute when it says none; `span` is minutes to the second.
 * So nothing downstream has to wonder.
 */
export function pointAt(sel: (Partial<Cursor> & { at?: Date; step?: number }) | null): void {
	if (!sel) return void cursor.set(null);
	const rel = sel.rel === undefined ? undefined : Math.round(sel.rel * 60) / 60 || 0;
	const at = rel === undefined ? sel.at && toStep(sel.at, sel.step) : back(rel, sel.since);
	if (!at) return void cursor.set(null);
	const span = whole(sel.span) || undefined;
	// A selection AT now with no length is not a selection: now is the
	// yellow line's, and a white one over it would say the same thing twice.
	if (rel === 0 && !span) return void cursor.set(null);
	cursor.set({ at, ...(rel === undefined ? {} : { rel }), ...(rel && sel.since ? { since: sel.since } : {}), ...(span ? { span, ...(sel.ahead ? { ahead: true } : {}) } : {}), ...(sel.from ? { from: sel.from } : {}) });
}

/**
 * The pill naming a whole day (da-x3l9n), a tap on its date label or its
 * ALLDAY band in the day strip: `-D` today, the CLI's stacked `-y` for the
 * three days before it («each y is a day»), and `-d <date>` for any other,
 * a coming one (`back` under 0, a time picked on it) among them.
 */
export const dayArg = (back: number, iso: string): string =>
	back === 0 ? '-D' : back > 0 && back <= 3 ? `-${'y'.repeat(back)}` : `-d ${iso}`;

/**
 * Put a day's pill on the bar, or take it off when it is already there, as
 * a second tap on a time does. It is a `time` pill, the bar's one «when»:
 * it clears the cursor, and a cursor set later takes it away (below). In place
 * of a locked time or day it is locked, as a cursor moved is.
 */
export function pointDay(arg: string): void {
	const was = get(pills).filter(onClock);
	const again = was.some((p) => p.id === DATE_ID && p.text === arg);
	const locked = was.some((p) => p.locked) ? { locked: true } : {};
	// First: a cleared cursor takes every time pill away, which would take this one too.
	cursor.set(null);
	pills.update((all) => [...all.filter((p) => !onClock(p)), ...(again ? [] : [{ id: DATE_ID, kind: 'time', text: arg, ...locked }])]);
}

/** Point the page at `at`, to `step` seconds (a minute by default), as a dayview's click does, which the nowview centres on; `null` clears it. */
export const setCursor = (at: Date | null, step?: number): void => pointAt(at && { at, step, from: 'daystrip' });

/**
 * WHERE the page is pointed, now: the selection with its instant resolved
 * against the clock.
 *
 * A relative selection's instant is now − `rel`, so it moves on every
 * minute tick — which is exactly what an ABSOLUTE axis has to draw
 * (the dayview's line creeps FORWARD as the minutes pass — «seven
 * minutes ago» is a later instant every minute) and what a RELATIVE
 * one gets for free (nowview's window moves with it, so the line stays
 * on its gridline). An absolute selection is handed through as the same
 * OBJECT, so a reader comparing by identity sees nothing change — but
 * every subscriber is still CALLED on each tick (Svelte's `safe_not_equal`
 * counts every object as changed), so a subscriber that acts rather than
 * draws must key on what it cares about. `follow` in NowviewWidget takes
 * `cursor` itself for exactly that reason (vremya on PR #48).
 *
 * One that settles (`since`) is handed on as the instant it will be.
 */
export const pointed = derived([cursor, minute], ([c]) =>
	!c || c.rel === undefined ? c : c.since ? { ...c, rel: undefined } : { ...c, at: back(c.rel) }
);

/** The whole day chosen, any instant of it: the one a day's pill names, or with collect's `-D` the time's; `null` with neither. On `minute` for midnight: under a day's pill `pointed` stays `null` and tells nothing. */
export const wholeDay = derived([pills, pointed, minute], ([all, c]): Date | null => {
	const said = all.find((p) => p.id === DATE_ID)?.text;
	if (said === undefined) return all.some((p) => p.kind === 'allday') ? (c?.at ?? new Date()) : null;
	if (said.startsWith('-d ')) return timeArgAt(`${said.slice(3)}T00:00`);
	const at = new Date();
	at.setDate(at.getDate() - said.split('y').length + 1);
	return at;
});

/** Choose the whole of the day `at` falls in, the date bubble's (da_5ysq837x). */
export function chooseDay(at: Date): void {
	const arg = dayArg(daysBack(at), isoDate(localTime(at)));
	// `pointDay` would take the same one off.
	if (!get(pills).some((p) => p.id === DATE_ID && p.text === arg)) pointDay(arg);
}

/** Px of the date bubble's drag a day is: from its middle on a phone, three days fit before the screen's edge. */
const DAY_PX = 20;
/**
 * A drag of the date bubble (da_zkz52765), by its px so far: left a day back a step, right forward again, today the
 * last (or the day it began on, one to come). Each day is a resting notch, left only 0.7 of a step from its middle.
 */
export function dragDay(): (dx: number) => void {
	const was = get(wholeDay) ?? get(pointed)?.at ?? new Date();
	let back = 0;
	return (dx) => {
		const by = Math.max(-dx / DAY_PX, Math.min(0, -daysBack(was)));
		if (Math.abs(by - back) < 0.7) return;
		back = Math.round(by);
		chooseDay(new Date(was.getFullYear(), was.getMonth(), was.getDate() - back));
	};
}

cursor.subscribe((c) => {
	spelled = new Date();
	if (c && c.rel !== 0) remember(c.at);
	else setting = 0;
	pills.update((all) => [
		...all.filter((p) => p.kind !== 'time' && p.id !== SPAN_ID),
		// Moved, a locked one stays locked, a whole day's as its time is chosen too.
		// By kind: the cursor's and a day's (`pointDay`) are the only `time` pills, each taking the other away, and the one `dur` is its length.
		...(c ? cursorPills(c, spelled) : []).map((p) => (all.some((was) => was.kind === p.kind && was.locked) ? { ...p, locked: true } : p))
	]);
});

// An absolute selection is spelled against the day it was spelled on: a bare
// `-t 23:55` means today's (da-2s8kq). So when the day turns, it is spelled
// again, or a line sent after midnight would be logged on the new day at a
// time picked on the old one. A relative one says nothing of the day. The
// SAME object is set on purpose: the store calls its subscribers for any
// object (`safe_not_equal`, see `pointed`), and a copy or an identity guard
// would only hide that. The clock ticks in a page alone (node has no
// document).
if (browser)
	clockNow.subscribe((t) => {
		const c = get(cursor);
		if (c && c.rel === undefined && t.toDateString() !== spelled.toDateString()) cursor.set(c);
		// Beside an entry selected a relative time is a shift from the entry's own, so it stays one.
		if (c?.since && +t - c.since >= SETTLE_MS && !get(selected).length) pointAt({ ...c, rel: undefined });
	});

// The pills are the selection's other face, and a press on one of them
// changes the selection: the length pill's × takes the range's length away
// and leaves the instant (and takes the whole selection, when the range
// was the whole of it — a `rel: 0` one has no time pill to fall back to);
// no time pill at all clears the selection; and a time pill that no longer
// says the selection's instant MOVES it — dropping the date section leaves
// `-t 09:00`, which is today at 09:00 and has to be where the page is
// pointed too. Read back off the text rather than tracked beside it, so
// the pills and the selection cannot come to disagree.
//
// THE ORDER MATTERS, and getting it wrong wrote a wrong time into the next
// entry (vremya on PR #48, da-rskp). A command spends BOTH of a range's
// pills in one update — the strip's `start_time=` / `end_time=` pair as
// much as the nowview's. Answering the missing length first — «a span and
// no length pill» → keep the instant, drop the length — put the cursor back, and
// `cursor.subscribe` then drew a fresh time pill over a line the person had
// just watched be spent; the next plain `occur` was logged at it. So the
// TIME pill's absence is asked about FIRST, because it takes the whole
// selection, length and all, and subsumes the other case.
pills.subscribe((all) => {
	const c = get(cursor);
	if (!c) return;
	// Against the day the pills were spelled on, so a pill the day tick has
	// not yet spelled again is not read as a move to the new day.
	const want = cursorArg(c, spelled);
	const pill = all.find((p) => p.kind === 'time');
	if (want !== null && !pill) return void cursor.set(null);
	if (c.span !== undefined && !all.some((p) => p.id === SPAN_ID))
		return void (want === null ? cursor.set(null) : pointAt({ ...c, span: undefined }));
	if (want === null || !pill || pill.text === want) return;
	// A relative pill has one section and no other text it can become, so
	// a press on it is the press that takes it away — already handled
	// above. Only the absolute pill's date section leaves something behind.
	const at = c.rel === undefined && pill.text.startsWith('-t ') ? timeArgAt(pill.text.slice(3), spelled) : null;
	if (at) pointAt({ ...c, at, rel: undefined, step: 1 });
	else cursor.set(null);
});

// A history entry holds the bar (da_ui2o5pfc), and the URL's #fragment too (da_gb8m39zo): `pills`, its one
// value, with the cursor they are the face of, so a back or a reload puts both as they were. The cursor first:
// setting it writes its own time pills, which the pills then say as they were. A fragment's is JSON, its instant
// a string, and what is no pill goes. At load the fragment only fills what storage did not bring back: a locked
// pill is storage's alone (one the fragment holds and storage not was cleared), and the locked set is unchanged,
// so the load writes nothing.
holdsBar(
	() => ({ pills: get(pills), cursor: get(cursor) }),
	(held, loading) => {
		const valid = held.pills.filter((p) => typeof p?.id === 'string' && typeof p.kind === 'string' && typeof p.text === 'string');
		const kept = loading ? get(pills) : [];
		const added = loading ? valid.filter((p) => !p.locked && !kept.some((k) => k.id === p.id)) : valid;
		const c = held.cursor && { ...held.cursor, at: new Date(held.cursor.at) };
		if (!loading || added.some((p) => p.kind === 'time')) cursor.set(c && !isNaN(+c.at) ? c : null);
		pills.set([...kept, ...added]);
	}
);
// The fragment follows the pills, at once where one went.
let ids: string[] = [];
if (browser)
	pills.subscribe((all) => {
		const gone = ids.some((id) => !all.some((p) => p.id === id));
		ids = all.map((p) => p.id);
		follow(gone);
	});
