// The first field's tour (da-ii8lo). vividn, 2026-10-15, asked where someone
// who has just saved their first field logs it: «after saving their first
// field, let's automatically change tabs to the collect tab and pulse the
// field button that was created. Then pulse the nowview and say how their
// recent history appears here … Finally pulse the dayview and with a
// tooltip to say this is where longer history is stored».
//
// So three STOPS, each an element on the page and a sentence: the new
// field's button, the nowview, the dayview. A stop whose element is not on
// the page when the tour begins is left out. It runs once per browser —
// `KEY` is written as the first stop is shown, so a reload mid-tour does
// not start it again — and only for a first field: a field saved with others already
// tracked (another device's, say) is not anyone's first.
//
// The making stays in the fields widget, on the field's page (da_pv312ken; vividn, 2026-12-22: «stay in the fields
// widget and just go to that fields page»), so the tour waits for the collect widget to come to the front (`owed`).
//
// `Tour.svelte` draws `tour`'s first stop and moves on; this decides what
// the stops are and brings their page to the front.
//
// A WIDGET'S TOUR (da-7dflk). vividn, 2026-11-05: «every widget should have a
// tour, where stuff is highlighted and invites you to actually interact with
// it … if there are other widgets open on the page, it can go into how they
// interact. at the end of the tour it can offer a read more button». So each
// kind's registry entry carries its `tour`, steps on parts of the widget; a
// step that INVITES (`do`) lets that part be used through the dimmed page, and
// goes on once it has been; a step `with` another kind is shown only where
// that widget is drawn beside it. It ends on the widget whole, with «read
// more», its guide in the docs. Its menu's «? help», and Help then a tap on
// it, start it.

import { get, writable } from 'svelte/store';
import { actOf } from './act.js';
import type { FieldButton } from './fields.js';
import { HOLD_MS } from './hold.js';
import { fields } from './layout/engine.js';
import { KINDS, WHOLE, titleOf, type Invite } from './layout/registry.js';
import { modalPlace } from './layout/shell.js';
import { currentDb, withDb } from './database.js';
import { TUTORIAL_DB } from './layout/defaults.js';
import { howToPlay, LESSON_TOURS } from './howToPlay.js';
import { leave } from './back.js';
import { cameFrom } from './tutorial.js';

export interface Stop {
	/** The element the stop points at: the first match that is drawn. */
	at: string;
	/** Where `at` is looked for, a widget's host: the page where absent. */
	in?: Element;
	say: string;
	/** What it invites the person to do there: the tour goes on once they have. */
	do?: Invite;
	/** The guide «read more» opens: the last stop of a widget's tour. */
	more?: string;
}

/** The stops still to show, the one on screen first; empty when no tour is running. */
export const tour = writable<Stop[]>([]);

const KEY = 'datum.tour';

/**
 * What a tap on the button does where it opens the field, for each kind of
 * field: said, not asked for, since a tap in the tour only moves it on
 * (da-q8koz).
 */
const TAP: Record<FieldButton['shape']['kind'], (f: string) => string> = {
	moment: (f) => `A tap on ${f} opens it: set its time and data, then log it.`,
	'on/off': (f) => `A tap on ${f} opens it: set its time and data, then turn it on or off.`,
	change: (f) => `A tap on ${f} opens it: choose what it is now, its time and data.`,
	record: (f) => `A tap on ${f} starts a ${f} entry in the bar below.`,
	allday: (f) => `A tap on ${f} opens it: set its day and data, then log it.`
};

/**
 * What a tap on `button` does, as its press decides it: `pressKind`'s answer
 * with the widget's `clicks`, read off the button as its outline is drawn
 * from it (`data-act`, `actOf`), so the sentence cannot drift from the press again
 * (da-x0xpp). A tap that runs logs it, or turns it on or off; one that fills
 * starts the entry in the bar; one that shows opens it.
 */
function tapSays(button: Element, field: string, shape: FieldButton['shape']['kind']): string {
	const act = actOf(button);
	if (act === 'run') return shape === 'on/off' ? `A tap on ${field} turns it on or off.` : `A tap on ${field} logs it.`;
	return TAP[act === 'fill' ? 'record' : shape](field);
}

// The section and not its host: the host is `display: contents`, never drawn.
export const FIELDS = '[data-widget="widgetbar"] > section';
export const NOWVIEW = '[data-widget="nowview"] > section';
export const DAYVIEW = '[data-widget="daystrip"] > section';
export const buttonOf = (field: string) => `[data-widget="widgetbar"] button[data-field="${CSS.escape(field)}"]`;
/** The field's pill in the collect widget opened on it: a field just made is pilled, so collect comes to the front open on it. */
export const openedOf = (field: string) => `[data-widget="widgetbar"] [data-open-field="${CSS.escape(field)}"]`;

/** The first element `at` names in `within` that is drawn, if any: a tab behind the front one is mounted, hidden (TabBody.svelte). */
export function shown(at: string, within: ParentNode = document): Element | null {
	for (const el of within.querySelectorAll(at)) {
		if (el.closest('.tab-body.behind')) continue;
		const r = el.getBoundingClientRect();
		if (r.width > 0 && r.height > 0) return el;
	}
	return null;
}

/** Wait (a few seconds at most) for the page to draw what `at` names. */
async function drawn(at: string): Promise<Element | null> {
	for (const end = performance.now() + 5000; performance.now() < end; ) {
		const el = shown(at);
		if (el) return el;
		await new Promise(requestAnimationFrame);
	}
	return null;
}

/** Whether this browser has had the tour; one that keeps nothing has not. */
function had(): boolean {
	try {
		return localStorage.getItem(KEY) !== null;
	} catch {
		return false;
	}
}

/** The first field, made and not toured yet: this tab's, kept over a reload. */
const OWED = 'datum.tour.first';

/** `field` was just made, the first: its tour is owed, and begins where the collect widget is in front already. */
export function owe(field: string): void {
	if (had()) return;
	try {
		sessionStorage.setItem(OWED, field);
	} catch {}
	void begin();
}

/** The tour owed, on the page in front, once that page draws the field in a collect widget and no place covers it. */
export async function begin(): Promise<void> {
	let field: string | null = null;
	try {
		field = sessionStorage.getItem(OWED);
	} catch {}
	const covered = () => get(modalPlace) !== null;
	if (field === null || covered()) return;
	const button = await drawn(`${buttonOf(field)}, ${openedOf(field)}`);
	try {
		// Undone, or renamed, before its tour: nothing to wait for.
		if (!button && shown(FIELDS) && !get(fields).some((f) => f.field === field)) sessionStorage.removeItem(OWED);
	} catch {}
	if (!button || covered() || had() || !free()) return;
	try {
		sessionStorage.removeItem(OWED);
		localStorage.setItem(KEY, 'seen');
	} catch {}
	const shape = get(fields).find((f) => f.field === field)?.shape.kind ?? 'moment';
	tour.set(
		[
			button.matches(openedOf(field))
				? { at: openedOf(field), say: `This is ${field}, open: set its data here and its time on the bar, then log it. A tap on its name goes back to all your fields.` }
				: { at: buttonOf(field), say: tapSays(button, field, shape) },
			{ at: NOWVIEW, say: 'Your recent history appears here. Tap a time to enter something that happened then but you forgot to record.' },
			{ at: DAYVIEW, say: 'Longer history lives here. Scroll up to see earlier days. You can select times here too.' }
		].filter((s) => shown(s.at))
	);
}

/** The first drawn widget of `kind` but `not`, by its host (`display: contents`, so drawn by its section). */
const hostOf = (kind: string, not?: Element): Element | undefined =>
	[...document.querySelectorAll(`.host[data-widget="${CSS.escape(kind)}"]`)].find((host) => host !== not && shown(WHOLE, host));

/**
 * The stops of `kind`'s tour on the widget `host` (the first drawn where none
 * is given): each step whose element is drawn, a step `with` another kind
 * where that one is, and last the widget whole, with «read more».
 */
export function tourOf(kind: string, host = hostOf(kind)): Stop[] {
	if (!host || !KINDS[kind]) return [];
	const stops: Stop[] = KINDS[kind].tour.flatMap((step) => {
		const within = step.with ? hostOf(step.with, host) : host;
		return within && shown(step.at, within) ? [{ at: step.at, in: within, say: step.say, ...(step.do ? { do: step.do } : {}) }] : [];
	});
	return [...stops, { at: WHOLE, in: host, say: `That is the ${titleOf(kind)} widget. Read more for all it does.`, more: kind }];
}

/** Start `kind`'s tour on the widget `host`: its menu's «? help», or Help then a tap on it. */
export function tourWidget(kind: string, host?: Element | null): void {
	tour.set(tourOf(kind, host ?? undefined));
}

/** How far a press moves to be a drag, as a gesture here counts one. */
const MOVED = 8;

/**
 * Listen for what `stop` invites, done on its element, and call `done` once
 * the gesture's own handlers have run; returns the listeners' removal. The
 * listeners are the window's, in the capture phase, and take nothing from
 * the page: the gesture is the widget's to act on.
 */
export function invited(stop: Stop, done: () => void): () => void {
	const on: Record<string, (event: any) => void> = {};
	const el = () => shown(stop.at, stop.in);
	const inside = (event: Event) => {
		const at = el();
		const t = event.target;
		// A scroll's target is what scrolled, which may hold the element.
		return !!at && t instanceof Node && (at.contains(t) || (stop.do === 'scroll' && t !== document && t.contains(at)));
	};
	let timer: ReturnType<typeof setTimeout> | undefined;
	let from: { x: number; y: number } | null = null;
	const off = () => {
		clearTimeout(timer);
		for (const [type, fn] of Object.entries(on)) removeEventListener(type, fn, true);
	};
	const finish = () => {
		off();
		setTimeout(done);
	};
	const when = (event: Event) => inside(event) && finish();
	if (stop.do === 'tap') on.click = when;
	if (stop.do === 'type') on.input = when;
	if (stop.do === 'scroll') on.wheel = on.scroll = when;
	if (stop.do === 'hold') {
		on.contextmenu = when;
		on.pointerdown = (event) => inside(event) && (timer = setTimeout(finish, HOLD_MS));
		on.pointerup = on.pointercancel = () => clearTimeout(timer);
	}
	if (stop.do === 'drag') {
		on.pointerdown = (event: PointerEvent) => (from = inside(event) ? { x: event.clientX, y: event.clientY } : null);
		on.pointermove = (event: PointerEvent) => from && Math.hypot(event.clientX - from.x, event.clientY - from.y) >= MOVED && finish();
		on.pointerup = on.pointercancel = () => (from = null);
	}
	for (const [type, fn] of Object.entries(on)) addEventListener(type, fn, true);
	return off;
}

// THE SWITCHER'S TOUR (da-vlok0). vividn, 2026-12-06, after watching a
// newcomer: «let's add a leave tutorial button on the welcome screen of the
// tutorial … Maybe the leave tutorial button starts a little tour about
// switching databases, that highlights the database switcher». Leaving is a
// load, so the tour is asked for in this tab's session and shown by the page
// it loads, each time the button is pressed.

const NEXT = 'datum.tour.next';
/** The bar's chooser, never Home's big one (da_68dhq5vo). */
export const SWITCHER = '.brand-menu:not(.big) .brand';
/** Home's big chooser: the switcher where no bar is drawn. */
const HOME_SWITCHER = '.brand-menu.big .brand';

/** «Leave tutorial»: back to the database this tab came from, `datum` where none, and the switcher's tour there. */
export function leaveTutorial(): void {
	try {
		sessionStorage.setItem(NEXT, 'switcher');
	} catch {}
	void leave(withDb('/', cameFrom()));
}

/** The tour a load was asked for, shown once its stop is drawn: the switcher's. */
export async function arrived(): Promise<void> {
	try {
		if (sessionStorage.getItem(NEXT) !== 'switcher') return;
		sessionStorage.removeItem(NEXT);
	} catch {
		return;
	}
	// Home draws no bar (da_ny50xf4t), so there its own chooser is the switcher. Either, as each frame finds it: the
	// bar's is drawn for its slide down to Home too (da_fnhwvum4), and Home's comes first.
	const at = `${HOME_SWITCHER}, ${SWITCHER}`;
	if (!(await drawn(at))) return;
	tour.set([{ at, say: "This is your database's name: a tap on it switches databases, to the tutorial too." }]);
}

// THE TUTORIAL'S OWN TOURS (da_px5cnwy5). vividn, 2026-12-14: «when you first
// enter the tutorial, start a tour that welcomes the user and explains a few
// things … the first time you enter a tutorial tab, let's have the "how to
// play" tour automatically start». So Home's front shows the welcome, and a
// game's tab its «How to play», each once per browser, marked as it starts and
// never over another tour, which leaves it for the next visit.

const WELCOME = 'datum.tour.welcome';
/** The key of a lesson's «How to play», had once it has started by itself. */
export const playKey = (lesson: string) => `datum.tour.play.${lesson}`;

/** Whether this browser has not had the tour `key`, marking it had; one that keeps nothing has not. */
function first(key: string): boolean {
	try {
		if (localStorage.getItem(key) !== null) return false;
		localStorage.setItem(key, 'seen');
	} catch {}
	return true;
}

const free = () => get(tour).length === 0;

/** The root tab `name` came to the front: in the tutorial, its tour, the first time. */
export async function greet(name: string | undefined): Promise<void> {
	if (!name || !free() || currentDb() !== TUTORIAL_DB) return;
	if (name === 'home') {
		if (!(await drawn(HOME_SWITCHER)) || !free() || !first(WELCOME)) return;
		tour.set(
			[
				{ at: HOME_SWITCHER, say: "Welcome to datum's tutorial. It is a practice database of its own: nothing you log here reaches your own data. Its name is the database picker." },
				{ at: '.home [data-open="moment"]', say: 'Start here: the first lesson is a short game in a café.' },
				{ at: '.root-bar .tabs', say: 'Each lesson has a tab on this bar. Take them in order, or come back to any.' },
				{ at: '.home [data-open="leave"]', say: 'Back to datum takes you to your own data whenever you are done.' }
			].filter((s) => shown(s.at))
		);
	} else if (LESSON_TOURS.includes(name)) {
		const game = await drawn('section.game');
		if (game && free() && first(playKey(name))) await howToPlay(name, game);
	}
}
