// The fields widget's doors (da-fu29p): a field's own page, the presets, and a new field's Basics.
//
// A field is made and edited in a PLACE, never in a dialog (da-94q1's was the last, da-hbrfg), and that place is the
// fields widget (da_zv4oi7r4): vividn, 2026-12-19, «get rid of the setup tab now. put each of the sections inside of
// the fields widget», and 2026-12-22, «it's time I think to remove the old setup widget entirely» (da_pv312ken).
// `openField` is every other surface's way in: Home's Start tracking, the commands widget's and a typed `setup`, and
// the CLI's «which kind?» refusal (#lib/layout/engine.ts).

import { derived, get, writable } from 'svelte/store';
import { openPage } from './back.js';
import { fieldPill, setFieldPill } from './bar.js';
import { fieldCalled } from './fieldName.js';
import { fields, refresh } from './layout/engine.js';
import { layout } from './layout/current.js';
import { modalPlace, openPlace } from './layout/shell.js';
import type { RunResult } from './run.js';

/** The widget they open in, and the name of its place. */
const FIELD = 'fieldlist';

/** A field not made yet, as far as its Basics are filled in. */
export type Draft = { field: string; color: string; symbol: string; icon: string; description: string };

/**
 * What stands in the fields widget in the list's or a page's place: `''` the presets over manual setup
 * (SetupHome.svelte), a name or a draft the Basics of that new field (FieldBasics.svelte), null neither.
 */
export const newField = writable<string | Draft | null>(null);

/** Whether a fields widget is on screen: a pane's tabs behind the front one stay mounted, hidden (TabBody.svelte). */
const inView = () => [...document.querySelectorAll(`.host[data-widget="${FIELD}"]`)].some((host) => !host.closest('.tab-body.behind'));

/** Open `field`'s own page, in the fields widget on screen, else in its place (da_l7v7psqb). The pill is the page (da_69ufnlrt). */
export function openFieldPage(field: string, color?: string): void {
	newField.set(null);
	const pill = () => setFieldPill(field, color);
	if (!inView()) return void openPlace(FIELD).then(pill);
	// A step of its own, so a back is the list again, as a row tapped is.
	if (get(fieldPill) !== field) openPage(field, pill);
}

/** `field` was just made: its page, once the fields there are list it, so nothing else shows between. */
export async function openMade(field: string): Promise<void> {
	await refresh();
	openFieldPage(field, get(fields).find((f) => f.field === field)?.color);
}

/** The premade example whose preview stands in manual setup's place (SetupHome.svelte): kept across its mounts, and set by the fields widget's presets. */
export const previewed = writable<string | null>(null);

/** Whether the fields widget's place is in front, the desktop's modal or the root tab, and on the bar at all (da-jozgv, da_1519fev6). */
const place = derived([layout, modalPlace, newField], ([l, m, making]) => ({
	making: making !== null,
	open: m?.name === FIELD || l.root.tabs.some((t) => t.layout === FIELD),
	front: m?.name === FIELD || l.root.tabs[l.root.active]?.layout === FIELD
}));

// The modal closed closes what stood in it: the next opening of Fields is its list (da_zv4oi7r4).
let wasModal = false;
modalPlace.subscribe((m) => {
	if (wasModal && m?.name !== FIELD) newField.set(null);
	wasModal = m?.name === FIELD;
});

/** Who waits for the new field: answered once, by its being made or by its Basics being left. */
let waiting: ((result: RunResult | null) => void) | null = null;

/**
 * The field a `setup` line opens the widget on (da-ez40f): `''`, a new one,
 * for `setup` alone, F for `setup F`, and null for any other line — a
 * change or a `--delete` runs and opens nothing.
 */
export const specOpens = (argv: string[]): string | null =>
	argv[0] !== 'setup' || argv.length > 2 || argv[1]?.startsWith('-') ? null : (argv[1] ?? '');

/** What making the field ran, or null, left without one: what `openField` resolves with. */
export function answerField(result: RunResult | null): void {
	waiting?.(result);
	waiting = null;
}

/**
 * `field`'s page, or where there is none, a new field's Basics by that name; with no name, the presets and manual
 * setup. In the fields widget on screen, else in its place. Resolves with what made the new field, or null: a field
 * there is, or the new one left unmade, its Basics closed or the place gone from the front.
 */
export async function openField(field = ''): Promise<RunResult | null> {
	answerField(null);
	const there = fieldCalled(get(fields), field);
	if (there) {
		openFieldPage(there.field, there.color);
		return null;
	}
	setFieldPill(null);
	newField.set(field);
	const shown = inView();
	if (!shown) await openPlace(FIELD);
	let answer!: (result: RunResult | null) => void;
	const left = new Promise<RunResult | null>((resolve) => (answer = resolve));
	waiting = answer;
	// Left is what stands there closed, or its place gone from the front once it was there, or from the bar — not a
	// widget unmounting, which the copy a tab slides in as does when it lands (da-6du3o), nor the slide in,
	// before it is in front. Only this open's own waiter, since a later open answers this one itself.
	let seen = false;
	const stop = place.subscribe((here) => {
		seen ||= here.front;
		const gone = !shown && (!here.open || (seen && !here.front));
		if ((!here.making || gone) && waiting === answer) answerField(null);
	});
	return left.finally(stop);
}
