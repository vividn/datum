// The setup widget's door (da-fu29p): which field it is on, and opening it.
//
// vividn, 2026-10-08: «let's fully combine track/spec widgets into just 1 …
// make it so that you can switch the field you're editing inside of it more
// easy and intuitive». So there is ONE widget (`setup`,
// #lib/layout/FieldSetup.svelte) and one answer to «which field?»:
// `editing`, a store every copy of the widget draws rather than a setting
// of each — so two copies on one page cannot be on two fields: a chip
// pressed in one moves the other. Its chips write it, a field pill minted beside it writes it, and
// `openField` writes it and brings the widget into view — which is what the
// collect widget's `+`, the commands widget's `track` and `setup`, and the
// CLI's «which verb?» refusal (#lib/layout/engine.ts) all call. The empty
// name is a NEW field, with its kind chosen when the door knew one.
//
// There is no modal that asks (da-94q1's was the last): a field is made and
// edited in a PLACE (da-hbrfg), and the widget runs its own save.
//
// What the four kinds ARE is `./track.js`, kept separate so node can load
// it and hold the glyphs to the CLI's render.

import { derived, get, writable } from 'svelte/store';
import { fieldPill, setFieldPill } from './bar.js';
import { layout } from './layout/current.js';
import { activate, inPlace, leavePlace, modalPlace, openPlace } from './layout/shell.js';
import type { RunResult } from './run.js';
import type { Example, Verb } from './track.js';

/** The widget it opens in, and the name of its place: the fields widget (da_zv4oi7r4; the setup tab until then). */
const FIELD = 'fieldlist';

/**
 * Whether the setup form stands in the fields widget, in the list's or a field's page's place (da_zv4oi7r4).
 * vividn, 2026-12-19: «get rid of the setup tab now. put each of the sections inside of the fields widget», and
 * of new fields: «Yes in the fields widget».
 */
export const setupShown = writable(false);

/**
 * The field the widget is on — `''` is a new one — and the kind a new one
 * opens with, or the example it opens filled with (its catalog's,
 * da-asgtm). Every set is a new object, which is what draws the form
 * afresh: a new field opened twice is an empty form twice.
 */
export const editing = writable<{ field: string; verb?: Verb | null; example?: Example; tab?: 'basics' | 'data' | 'aliases' }>({ field: '' });

/** Open `field`'s own page in the Fields place (da_l7v7psqb): collect's «properties». */
export function openFieldPage(field: string, color?: string): void {
	setupShown.set(false);
	// Once its tab is in front, so the entry left behind does not hold the page: the pill is the page (da_69ufnlrt).
	void openPlace('fieldlist').then(() => setFieldPill(field, color));
}

/** The premade example whose preview has the setup widget's foot (SetupHome.svelte): kept across its mounts, and set by the fields widget's presets. */
export const previewed = writable<string | null>(null);

/**
 * Where the widget's place stands: `front` in the desktop's modal or the root tab in front, `open` on the
 * bar at all (da-jozgv). A place left stays on the bar (da_1519fev6), so leaving is its going from the front.
 */
const place = derived([layout, modalPlace, setupShown], ([l, m, shown]) => ({
	shown,
	open: m?.name === FIELD || l.root.tabs.some((t) => t.layout === FIELD),
	front: m?.name === FIELD || l.root.tabs[l.root.active]?.layout === FIELD
}));

/** The root tab in front when the form was opened, which a person brought there goes back to. */
let cameFrom: string | undefined;

/**
 * Whether the person was BROUGHT to the widget from another pane (da-wz84y):
 * a hold on a field, then the setup command, which says so to `openField`
 * (`brought`) — never inferred from its opening the place, so a typed
 * `setup F` is the person going there themselves (da-29s6c). Its Cancel and
 * a spec's Save then go back there, and wear the chevron; otherwise it is
 * false, and Save stays. vividn, 2026-10-26: «maybe it should depend on how
 * you got there?». The place left, or a pick in its own list, it is false again.
 */
export const away = writable(false);
let wasFront = false;
place.subscribe((here) => {
	if (wasFront && !here.front) away.set(false);
	wasFront = here.front;
});
// The modal closed closes the form in it: the next opening of Fields is its list (da_zv4oi7r4).
let wasModal = false;
modalPlace.subscribe((m) => {
	if (wasModal && m?.name !== FIELD) setupShown.set(false);
	wasModal = m?.name === FIELD;
});

/** Who waits on the place: answered once, by a save or by its leaving. */
let waiting: ((result: RunResult | null) => void) | null = null;

/**
 * The field a `setup` line opens the widget on (da-ez40f): `''`, a new one,
 * for `setup` alone, F for `setup F`, and null for any other line — a
 * change or a `--delete` runs and opens nothing.
 */
export const specOpens = (argv: string[]): string | null =>
	argv[0] !== 'setup' || argv.length > 2 || argv[1]?.startsWith('-') ? null : (argv[1] ?? '');

/** The widget ran `result`, or was left running nothing: what `openField` resolves with. */
export function answerField(result: RunResult | null): void {
	waiting?.(result);
	waiting = null;
}

/**
 * Put the setup form on `field` — none is a new one, `verb` its kind, an `example` what a new one is filled
 * with — in the fields widget (`setupShown`), and bring it into view: a pane showing that widget already,
 * else its place (`openPlace`), `away` from where the caller was when it is `brought`. Resolves with what the
 * form's next save ran — a refused one leaves it open, to be put right — or null when it is left without one:
 * the form closed, or its place gone from the front.
 */
export async function openField(
	field = '',
	verb: Verb | null = null,
	{ brought = false, example, tab }: { brought?: boolean; example?: Example; tab?: 'basics' | 'data' | 'aliases' } = {}
): Promise<RunResult | null> {
	answerField(null);
	away.set(false);
	// The bar's field pill is the form's field (da-upig4): one naming another goes, and the form mints its own once read.
	if (get(fieldPill) !== (field || null)) setFieldPill(null);
	editing.set({ field, verb, ...(example && { example }), ...(tab && { tab }) });
	setupShown.set(true);
	const { tabs, active } = get(layout).root;
	cameFrom = tabs[active]?.id;
	// A pane's tabs behind the front one stay mounted, hidden (TabBody.svelte): not in view.
	const hosts = [...document.querySelectorAll(`.host[data-widget="${FIELD}"]`)];
	const inView = hosts.some((host) => !host.closest('.tab-body.behind'));
	if (!inView) await openPlace(FIELD);
	away.set(brought);
	let answer!: (result: RunResult | null) => void;
	const left = new Promise<RunResult | null>((resolve) => (answer = resolve));
	waiting = answer;
	// Left is the form closed, or its place gone from the front once it was there, or from the bar — not a
	// widget unmounting, which the copy a tab slides in as does when it lands (da-6du3o), nor the slide in,
	// before it is in front. Only this open's own waiter, since a later open answers this one itself.
	let seen = false;
	const stop = place.subscribe((here) => {
		seen ||= here.front;
		const gone = !inView && (!here.open || (seen && !here.front));
		if ((!here.shown || gone) && waiting === answer) answerField(null);
	});
	return left.finally(stop);
}

/**
 * The form left (its Cancel, a save for a person brought there): closed, and its place left, a modal or a
 * place tab as `leavePlace` leaves it, else back to the root tab the person was brought from.
 */
export function leaveSetup(): void {
	const back = get(away);
	setupShown.set(false);
	if (get(modalPlace) !== null || inPlace()) return leavePlace();
	const { tabs, active } = get(layout).root;
	const at = tabs.findIndex((t) => t.id === cameFrom);
	if (back && at >= 0 && at !== active) activate(at);
}

/**
 * One of the setup widget's commands in the bar's palette (da-r674m), where
 * its buttons were: vividn, 2026-11-11, «the command pallete is how you
 * should save stuff from the setup screen! save should be the primary
 * action». `local` runs nothing through the CLI, so the palette stays open
 * for the next; `leave` goes back where the person came from; the rest run a
 * command, and the output section shows it, as any run's.
 */
export interface SetupCommand {
	name: string;
	/** Its mark in the circle: a character. */
	glyph: string;
	enabled: boolean;
	/** Why it is grayed, while it is. */
	why?: string;
	does?: 'local' | 'leave';
	run: () => void;
}

/** The setup widget's commands (da-r674m), kept beside the palette they hold open (`setupCommands` in #lib/bar.ts). */
export { setupCommands } from './bar.js';
