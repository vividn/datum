// The collect widget's logic, kept pure and away from the markup: which
// fields get a button, what shape each has, how it is painted, and the
// exact argv a press composes (da-nz29, da-c7u8).
//
// The argv built here is the argv that runs — CollectWidget.svelte hands it
// straight to `run()` and echoes the result's own `argv` back into the
// CLI widget. Nothing reconstructs a "what you could have typed" string from the
// press, because a reconstruction can drift from the command and the whole
// point of the echo is that it teaches the truth.

import type { FieldSpec } from './types.js';
import type { StateUse } from './calls.js';

/** The statuses that hide a field, datum-core's `is_hidden_state`: IGNORED, and FINISHED, which no `track` reopens (da-5n7zh). */
export const isHiddenState = (state: unknown): boolean => state === 'IGNORED' || state === 'FINISHED';

/** The three statuses, datum-core's `is_status_state`: a field's standing, never a state it is switched to. */
export const isStatusState = (state: unknown): boolean => state === 'TRACKED' || isHiddenState(state);

/**
 * What a press on a button means: the field's KIND (the glossary's word,
 * AGENTS.md), derived from its spec.
 *
 *   moment — a thing that happened:  `moment <field>`
 *   on/off — on for a while, then off: `on <field>` / `off <field>`
 *   change — one state among several: `change <field> <state>`
 *   record — a keyed record:          `record <field> …`, typed, never pressed
 *   allday — a value for a whole day: `allday <field>` (da-rvvce)
 */
export type FieldKind =
	| { kind: 'moment' }
	| { kind: 'on/off' }
	/** `declared`: the states are its spec's, in its order, and not the ones it was logged with. */
	/** `objects`: its object states by their keys, as `stateKey` names them (da-65mbu, da-ze020). */
	| { kind: 'change'; states: string[]; declared?: true; sets?: string[][]; objects?: Record<string, object> }
	| { kind: 'record' }
	| { kind: 'allday' };

export interface FieldButton {
	field: string;
	shape: FieldKind;
	/**
	 * `datum fields --json`'s `ignored` — the field's latest track/ignore
	 * status, defined once in datum-core (da-d08c). The bar draws a button
	 * for every field that is not; the fields widget offers the ignored ones back.
	 * A FINISHED field is ignored too, and `finished`.
	 */
	ignored: boolean;
	/** `datum fields --json`'s `finished`: its status is FINISHED, which `track` does not undo, so nothing offers it back (da-5n7zh). */
	finished: boolean;
	/**
	 * The field's RESOLVED colour (`#rrggbb`) — `datum fields --json`'s
	 * `color`, computed the same way the CLI paints it: a spec override, else
	 * `md5(field)` (da-yiyj). Always present; there is no untracked/colourless
	 * case left for the widget to fall back on.
	 */
	color: string;
	/** Every listed state's RESOLVED colour (`#rrggbb`) — `fields --json`'s `state_colors`. */
	stateColors: Record<string, string>;
	/** The field's symbol as `fields --json` resolves it: its spec's, else its kind's glyph (da_2phqitig). */
	glyph?: string;
	/** A change field with no symbol of its own: its ▨'s stripe colors, its states' in order (`Mark.svelte`, da_1ktj8m9m). */
	stripes?: string[];
	/**
	 * The spec says the field is never off (`never_false`, da-cwieh), and
	 * its `allowed_states` do not list `false`: its ring leaves a gap where
	 * `end` would stand.
	 */
	neverFalse?: boolean;
	/** `fields --json`'s `own`: datum logs it itself, so the collect widget draws no button (da-cyq92). */
	own?: boolean;
	/**
	 * What the field is in now, by `datum now --json`: `true` for an open
	 * block, the state's name for a switch; absent when it is off. Until
	 * that answers after a write, by the write's own echo (`guess` in
	 * #lib/layout/engine.ts).
	 */
	current?: true | string;
	/** The multi-state the field is in now, where `now --json` names an array (da-a2cxa): `current` paints one color, so has none; `lookOf` stripes the button with each one's (da-t1zna). */
	set?: string[];
	/** The key of the object state it is in now, where that object holds keys beside its id (`stateKey`, da-ze020): `current` is its label. */
	object?: string;
	/**
	 * Whether the field is in an ACTIVE state right now — `datum now
	 * --json` named it, and the rows it names are exactly the truthy ones
	 * (`is_truthy` over `is_inactive_state`, datum-core/src/db/now.rs:
	 * null, `false`, IGNORED, TRACKED and an all-falsy array are inactive;
	 * an empty string is a state and so active). The rule is the CLI's and
	 * is not restated here.
	 *
	 * Not the same question as `current`, which is the field's state as a
	 * COLOUR and so is absent for a field whose active state paints
	 * nothing.
	 */
	active: boolean;
	/**
	 * A moment field's entry at the page's selected time, by hid (da-0qdsp):
	 * the field stands in the active section, filled a little, and a tap
	 * deletes that entry rather than logging another.
	 */
	here?: string;
	/** Where the field's band sits in the pictures, 0 at the top — `fields --json`'s `y`. */
	y: number;
	/** How tall that band is, as a share of the pictures — `fields --json`'s `height`. */
	height: number;
	/** A moment's dot's height over the standard dot's and its width over its height: the spec's `symbol_scale` and `symbol_aspect`, absent for 1. */
	dotScale?: number;
	dotAspect?: number;
	/** The keys a log of it cannot do without (`requiredKeys`). */
	required: string[];
	/** Every key its spec declares (`keysOf`): the input line's frames. */
	keys: Key[];
	/** A state's keys where it declares its own (`stateKeysOf`): a switch to it frames these. */
	stateKeys: Record<string, Key[]>;
	/** `fields --json`'s `words`: what a press may say instead of its command (`shortest`). */
	words?: Word[];
}

/** A word that logs to a field by the database's aliases, and the command it runs, as `fields --json` resolves it (da-9frv2). */
export interface Word {
	word: string;
	runs: string[];
}

/**
 * Decide a field's kind.
 *
 * The spec says it: its stored `verb` (`switch`, `start`, `add`, `occur`, `allday`,
 * which phase 2 of the vocabulary migrates) says what a press means
 * regardless of how the field has been logged so far, and every spec has one
 * (da-c8mh). Only a field with NO spec is read off its log — a field the next
 * log is about to write a spec for: string states make a change field,
 * `true`/`false` an on/off one, anything else a moment. The field's *name* is
 * never consulted.
 */
export function kindFor(spec: FieldSpec | undefined, observed: unknown[] = []): FieldKind {
	const objects = Object.fromEntries(observed.flatMap((v) => (isObject(v) && stateKey(v) ? [[stateKey(v), v]] : [])));
	const strings = [...new Set(observed.map(stateKey).filter((v) => v !== undefined))].sort();
	// The arrays it has been logged with, a multi-state each (da-a2cxa), as `fields --json` lists them.
	const sets = observed.filter((v): v is string[] => Array.isArray(v) && v.length > 1 && v.every((s) => typeof s === 'string'));
	const change = (states: string[], declared?: true): FieldKind => ({ kind: 'change', states, ...(declared ? { declared } : {}), ...(sets.length ? { sets } : {}), ...(Object.keys(objects).length ? { objects } : {}) });

	switch (spec?.verb) {
		case 'switch':
			// A change field with no allowed set is unconstrained, so the states
			// it has been logged with are the honest menu.
			return spec.allowed_states?.length ? change(spec.allowed_states, true) : change(strings);
		case 'start':
			return { kind: 'on/off' };
		case 'add':
			return { kind: 'record' };
		case 'occur':
			return { kind: 'moment' };
		case 'allday':
			return { kind: 'allday' };
	}

	if (strings.length > 0) return change(strings);
	if (observed.some((v) => typeof v === 'boolean')) return { kind: 'on/off' };
	return { kind: 'moment' };
}

const isObject = (s: unknown): s is Record<string, unknown> => !!s && typeof s === 'object' && !Array.isArray(s);

/** A state as the CLI labels it: a string as itself, an object by its id, `{balatro}` (da-65mbu); undefined for any other. */
export function stateLabel(s: unknown): string | undefined {
	if (typeof s === 'string') return s;
	return isObject(s) && typeof s.id === 'string' ? `{${s.id}}` : undefined;
}

/**
 * A state as a row of collect is keyed (da-ze020): its label, but an object with keys beside its id its JSON, so two
 * objects with one id are two rows (`{"id":"balatro","medium":"videogame"}`, `{"id":"balatro","medium":"boardgame"}`).
 */
export function stateKey(s: unknown): string | undefined {
	if (!isObject(s) || Object.keys(s).length < 2) return stateLabel(s);
	// Its keys sorted, so one object is one key whatever order a listing gives them in.
	return stateLabel(s) && JSON.stringify(Object.fromEntries(Object.entries(s).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))));
}

/** The object a state's key names, if it names one. */
export const objectOf = (button: FieldButton, state: string): Record<string, unknown> | undefined =>
	button.shape.kind === 'change' ? (button.shape.objects?.[state] as Record<string, unknown> | undefined) : undefined;

/** A state as it is typed: an object state's key as its JSON, every key it holds, so the object logged is the one picked (da-65mbu). */
export function typedState(button: FieldButton, state: string): string {
	const object = objectOf(button, state);
	return object ? JSON.stringify(object) : state;
}

/** A key the spec declares for the field (`keysOf`). */
export interface Key {
	name: string;
	/** What an unwritten key is filled with, as it would be typed. */
	default?: string;
	/** No default, and a log cannot do without it. */
	required: boolean;
}

/**
 * A key as the CLI parsed it (da-p3hxn): `setup F --json`'s and `fields
 * --json`'s `keys` — `FieldSpec::declared_keys`, in binding order. The web
 * never splits a spelling: `brand` of kind assign is how it learns of an
 * assign, which no spelling carries.
 */
export interface SpecKey {
	name: string;
	kind: 'required' | 'optional' | 'default' | 'assign';
	/** A default's or an assign's value. */
	value?: string;
	in_slug: boolean;
}

/** The keys a reader types: an assigned one is fixed, and gets no frame. */
const typed = (keys: SpecKey[] | undefined): Key[] =>
	(keys ?? [])
		.filter((k) => k.kind !== 'assign')
		.map(({ name, kind, value }) => (kind === 'default' ? { name, default: value, required: false } : { name, required: kind === 'required' }));

/** The keys the spec declares, in the order a log binds them (`keys`). */
export const keysOf = (spec: FieldSpec | null | undefined): Key[] => typed(spec?.keys as SpecKey[] | undefined);

/** The keys an entry in each state that declares its own takes (`keys_by_state`, da-cej7q). */
export const stateKeysOf = (spec: FieldSpec | null | undefined): Record<string, Key[]> =>
	Object.fromEntries(
		Object.entries((spec?.keys_by_state as Record<string, SpecKey[]> | undefined) ?? {}).map(([s, keys]) => [s, typed(keys)])
	);

/**
 * The keys a log of the field cannot do without (da-lxqqz): the ones of
 * kind required. A key with a default is filled from it, so it asks
 * nothing of the person.
 */
export const requiredKeys = (spec: FieldSpec | null | undefined): string[] =>
	keysOf(spec)
		.filter((k) => k.required)
		.map((k) => k.name);

/** One row of `datum fields --json`. */
export interface FieldListing {
	field: string;
	spec: FieldSpec | null;
	/** The distinct states the field has been logged with. */
	states: unknown[];
	/** The field's resolved colour (`#rrggbb`) — spec override, else `md5(field)`. */
	color: string;
	/** Every listed state's resolved colour (`#rrggbb`), keyed by state name. */
	state_colors: Record<string, string>;
	/** The field's resolved symbol: its spec's, else its kind's glyph (da_2phqitig). */
	symbol: string;
	/** The latest status hides the field: IGNORED or FINISHED (da-d08c). */
	ignored: boolean;
	/** The latest status is FINISHED (da-5n7zh). */
	finished: boolean;
	/** Where the field's band sits in the dayview and nowview, 0 at the top (da-vu7pi). */
	y: number;
	/** How tall the band is, as a share of the pictures' data area. */
	height: number;
	/** When the field was last used, RFC 3339 to the millisecond, null for never — `--sort recency` alone carries it (da-lw7ue). */
	last_used?: string | null;
	/** The field has no off whatever its spec says: `timezone`'s row alone. */
	never_false?: boolean;
	/** datum logs the field itself and no one taps it: `timezone`'s row alone (da-cyq92). */
	own?: boolean;
	/** The words that log to it, each with the command it runs (da-9frv2). */
	words?: Word[];
}

/** One row of `datum now --json`'s `active`. */
export interface NowActive {
	field: string;
	state: unknown;
}

/** `datum now --json`. */
export interface NowListing {
	active?: NowActive[];
}

/**
 * The widget's entries: every field `datum fields` lists, as high up the
 * pictures as the CLI draws it (the `y` it resolved, da-vu7pi), and the
 * CLI's alphabetical order among equals — the order a tie falls back to.
 * `active` is `datum now --json`'s — a field it does not name is off.
 *
 * An active field no longer comes first (da-xtkcp): its button already
 * shows its state, and moving it was what put `mood` in front of `coffee`
 * under a long press. Where a button STANDS in the bar is `fieldRows`.
 */
export function buttonsFor(listing: FieldListing[], active: NowActive[] = []): FieldButton[] {
	const now = new Map(active.map((a) => [a.field, a.state]));
	return [...listing]
		.sort((a, b) => a.y - b.y)
		.map(({ field, spec, states, color, state_colors, symbol, ignored, finished, y, height, never_false, own, words }) => {
			const shape = kindFor(spec ?? undefined, states);
			// An object's key is painted as its label is, in its id's color (da-ze020).
			const objects = shape.kind === 'change' ? Object.entries(shape.objects ?? {}) : [];
			const keyed = objects.map(([key, o]) => [key, state_colors[stateLabel(o) ?? '']]).filter(([, c]) => c);
			return {
				field,
				shape,
				ignored,
				finished: !!finished,
				color,
				stateColors: { ...Object.fromEntries(keyed), ...state_colors },
				glyph: symbol,
				...(shape.kind === 'change' && symbol === '▨' && !spec?.symbol ? { stripes: shape.states.map((s) => state_colors[s] ?? color) } : {}),
				neverFalse: never_false || (!!spec?.never_false && !spec.allowed_states?.includes('false')),
				...(own ? { own } : {}),
				...(words?.length ? { words } : {}),
				...standing(now, field),
				y,
				height,
				dotScale: num(spec?.symbol_scale),
				dotAspect: num(spec?.symbol_aspect),
				required: requiredKeys(spec),
				keys: keysOf(spec),
				stateKeys: stateKeysOf(spec)
			};
		});
}

const num = (n: unknown) => (typeof n === 'number' ? n : undefined);

/** Whether `field` is active and in what, by `now --json`'s states. */
function standing(now: Map<string, unknown>, field: string): Pick<FieldButton, 'active' | 'current' | 'set' | 'object'> {
	const state = now.get(field);
	const set = Array.isArray(state) && state.every((s) => typeof s === 'string') ? { set: state } : {};
	const label = stateLabel(state);
	const key = stateKey(state);
	const object = key !== label && key ? { object: key } : {};
	return { active: now.has(field), current: state === true ? true : label || undefined, ...set, ...object };
}

/**
 * The buttons as they stood at a selected time (da-0qdsp): `active` is
 * `now --json -t <time>`'s, and `here` each moment field's entry at that
 * instant (`momentsAt` in #lib/nowStrip.ts), which stands it with the active ones.
 */
export function standingAt(buttons: FieldButton[], active: NowActive[], here: Map<string, string>): FieldButton[] {
	const now = new Map(active.map((a) => [a.field, a.state]));
	return buttons.map((b) => {
		const hid = b.shape.kind === 'moment' ? here.get(b.field) : undefined;
		const at = standing(now, b.field);
		return { ...b, ...at, active: at.active || !!hid, here: hid };
	});
}

/**
 * Where each field stood when the bar was last sorted (da-xtkcp): its `y`,
 * which picks its row, and when it was `last` used, in ms since the epoch
 * (`datum fields --sort recency`, da-lw7ue; 0 for never), which places it
 * along the row.
 * Taken on load and when the app comes back to the foreground (`resort` in
 * #lib/layout/engine.ts), and moved between those only for a field that
 * starts or ends (`bumped`): nothing else a press sets off moves a button.
 */
export type Standings = Map<string, { y: number; last: number }>;

/**
 * `standings` with each of `fields` made the most recent (da-lw7ue): a
 * field that started or ended was just used, so one that ends takes the
 * first slot of its row, ahead of everything the last sort read.
 */
export function bumped(standings: Standings, fields: { field: string; y: number }[]): Standings {
	if (fields.length === 0) return standings;
	const next = new Map(standings);
	const last = Math.max(0, ...[...standings.values()].map((s) => s.last)) + 1;
	for (const { field, y } of fields) next.set(field, { y: standings.get(field)?.y ?? y, last });
	return next;
}

/** `items` cut, in order, into `rows` runs of equal count (one apart at most); none empty. */
export function bands<T>(items: T[], rows: number): T[][] {
	const n = Math.min(Math.max(1, rows), items.length);
	return Array.from({ length: n }, (_, i) =>
		items.slice(Math.floor((i * items.length) / n), Math.floor(((i + 1) * items.length) / n))
	);
}

/**
 * The bar's rows (vividn, 2026-09-24: «the frecency is left to right, the y
 * spec is top to bottom»; recency since da-lw7ue): the fields that STOOD at the last sort, by `y`,
 * cut into `rows` bands of equal count — not fixed ranges of `y`, which
 * overflow one row and leave another empty whenever fields cluster — and
 * each band most recently used first, all by the `standings` and not by the
 * fields as they are now.
 *
 * A field that has appeared since (a new one tracked) moves nothing
 * either: it is not counted into the bands, and goes at the END of the row
 * its `y` falls in. With nothing standing at all — before the first sort
 * — the rows are the bands of `y` alone.
 */
export function fieldRows(buttons: FieldButton[], rows: number, standings: Standings): FieldButton[][] {
	const stood = buttons.filter((b) => standings.has(b.field));
	if (stood.length === 0) return bands(buttons, rows);
	const at = (b: FieldButton) => standings.get(b.field)!;
	const cut = bands([...stood].sort((a, b) => at(a).y - at(b).y), rows);
	const tops = cut.map((band) => at(band[0]).y);
	const lanes = cut.map((band) => band.sort((a, b) => at(b).last - at(a).last));
	for (const b of buttons)
		if (!standings.has(b.field)) lanes[Math.max(0, tops.findLastIndex((top) => top <= b.y))].push(b);
	return lanes;
}

/**
 * Where the collect widget's buttons stand: in `fieldRows`' rows, or each
 * at the height its field is drawn in the pictures (`aligned`, da-omw4n).
 */
export type Align = 'rows' | 'picture';

/**
 * The part of the pictures' 0–1 height the widget shows (da-omw4n): all of
 * it, `FULL`, until a pinch zooms in.
 */
export interface View {
	from: number;
	to: number;
}

export const FULL: View = { from: 0, to: 1 };

/** As far in as a pinch goes: an eighth of the pictures. */
const DEEPEST = 1 / 8;

/** Where `y` of the pictures lands in the box, as a share of its height. */
export const yIn = (view: View, y: number) => (y - view.from) / (view.to - view.from);

/** Which `y` of the pictures a share `at` of the box's height shows. */
export const yOut = (view: View, at: number) => view.from + at * (view.to - view.from);

/** `view` moved by `by` of the box's height, down for a positive one, and kept inside 0–1. */
export function panned(view: View, by: number): View {
	const span = view.to - view.from;
	const from = Math.min(1 - span, Math.max(0, view.from + by * span));
	return { from, to: from + span };
}

/**
 * `view` zoomed in by `factor` (out, under 1) around the share `at` of the
 * box's height, so the `y` under the pinch stays under it — as far as the
 * pictures' own edges allow, and never past `FULL` or `DEEPEST`.
 */
export function zoomed(view: View, at: number, factor: number): View {
	const span = Math.min(1, Math.max(DEEPEST, (view.to - view.from) / factor));
	const from = yOut(view, at) - at * span;
	return panned({ from, to: from + span }, 0);
}

/** A button the picture layout places: its band (`fields --json`'s `y` and `height`), and its size as drawn. */
export interface Sized {
	y: number;
	height: number;
	w: number;
	h: number;
}

/** Where a placed button stands in the box, in px. */
export interface Stand {
	x: number;
	top: number;
}

/**
 * The collect widget's second layout, «aligned to the picture» (da-omw4n):
 * each button stands where its field is drawn: centred on its band —
 * zoomed by `view` over a box `height` tall — so a button as tall as its
 * band starts where the band does and a shorter one stands in its middle,
 * as far as it stays inside the pictures. Its height is the band's at
 * `FULL`, never the zoom's: a pinch spreads the buttons, it does not
 * grow them. And it takes the LEFTMOST place
 * clear of every button already placed whose height it shares, `gap`
 * between them. So fields whose bands overlap stand side by side, a band
 * crowded past the box's width runs off its right edge, where the widget
 * scrolls, and a zoom that pulls two bands apart lets the second fall back
 * to the left.
 *
 * `items` come in the order they claim places — most recently used first — and the
 * stands come back in it.
 */
export function aligned(items: Sized[], height: number, view: View, gap: number): Stand[] {
	const tall = height / (view.to - view.from);
	const placed: (Stand & Sized)[] = [];
	return items.map((item) => {
		// A button taller than the box itself starts at its top and runs off its bottom.
		const top = Math.max(0, Math.min((item.y + item.height / 2) * tall - item.h / 2, tall - item.h)) - view.from * tall;
		const beside = placed.filter((p) => p.top < top + item.h && top < p.top + p.h);
		const x = [0, ...beside.map((p) => p.x + p.w + gap)]
			.sort((a, b) => a - b)
			.find((x) => beside.every((p) => x + item.w + gap <= p.x || p.x + p.w + gap <= x))!;
		placed.push({ ...item, x, top });
		return { x, top };
	});
}

/** A field collect stands at rest: its band, whether it is on, and its button's width as drawn. */
export interface Shelved {
	field: string;
	y: number;
	height: number;
	active: boolean;
	w: number;
}

/** Where collect stands its fields at rest (`atRest`). */
export interface Shelves {
	/**
	 * Each field's place in the room, in px before any pan: `x` from the
	 * strip's edge of the room, the left on `side: left`, which the widget
	 * mirrors on the right, as it does `section`, `end` and the outline.
	 */
	stands: Map<string, Stand>;
	/** The row a field is in, 0 at the top. */
	rows: Map<string, number>;
	/** The active section's dotted outline, an SVG path; null with nothing active. */
	outline: string | null;
	/** Where the active section ends, or the strip with nothing active. */
	section: number;
	/** The right edge of the furthest field. */
	end: number;
}

/**
 * Collect at rest (da-lw7ue). vividn, 2026-11-04: «on the far left (maybe
 * 20%) of the collect widget, let's draw the current state (so like the now
 * section of the nowview), then have this active section with a dotted
 * line … then you pan to the right to see more and more distantly used
 * fields, but can always see the active ones», and «Everything should be
 * locked to it's proper y positioning».
 *
 * So the room is cut into as many rows as `rowH` and `gap` fit in its
 * `height`, each the same share of the pictures' height, and a field stands
 * in the row its band's middle falls in. Past the `strip`, each row holds
 * its active fields, then the rest. The active section is as wide as its
 * widest row, one row growing it rather than wrapping (vividn: «the active
 * section keeps growing»), and its outline steps with each row's width from
 * its first active row to its last. Each row's rest start right past that
 * row's own part of it (da-il6ni, vividn, 2026-11-04: «nestle the inactive
 * states right up next to the active zone»), or past the strip.
 *
 * `items` come in the order they take their slots, most recent first.
 */
export function atRest(items: Shelved[], o: { height: number; rowH: number; gap: number; strip: number }): Shelves {
	const n = Math.max(1, Math.floor((o.height + o.gap) / (o.rowH + o.gap)));
	const pitch = o.height / n;
	const rowOf = (s: Shelved) => Math.min(n - 1, Math.max(0, Math.floor((s.y + s.height / 2) * n)));
	const topOf = (r: number) => r * pitch + (pitch - o.rowH) / 2;
	const rows = new Map(items.map((s) => [s.field, rowOf(s)]));
	const stands = new Map<string, Stand>();
	const lay = (from: (r: number) => number, active: boolean) => {
		const right: number[] = [];
		for (const s of items.filter((s) => s.active === active)) {
			const r = rows.get(s.field)!;
			const x = right[r] ?? from(r);
			stands.set(s.field, { x, top: topOf(r) });
			right[r] = x + s.w + o.gap;
		}
		return right;
	};
	const inner = o.strip + o.gap;
	const active = lay(() => inner + o.gap, true);
	const lit = active.flatMap((x, r) => (x === undefined ? [] : [r]));
	const [first, last] = [lit[0] ?? n, lit.at(-1) ?? -1];
	/** Where a row's part of the section ends: its active fields, a stub between them, the strip past them. */
	const zone = (r: number) => active[r] ?? (r > first && r < last ? inner + 2 * o.gap : o.strip);
	const section = lit.length ? Math.max(...lit.map((r) => active[r])) : o.strip;
	const rest = lay((r) => zone(r) + o.gap, false);
	let outline: string | null = null;
	if (lit.length) {
		const edge = (r: number) => (r === last ? topOf(r) + o.rowH + o.gap / 2 : (topOf(r) + o.rowH + topOf(r + 1)) / 2);
		const steps = Array.from({ length: last - first + 1 }, (_, i) => first + i).map((r) => `H${zone(r)}V${edge(r)}`);
		outline = `M${inner} ${topOf(first) - o.gap / 2}${steps.join('')}H${inner}Z`;
	}
	const end = Math.max(section, ...rest.filter((x) => x !== undefined).map((x) => x - o.gap));
	return { stands, rows, outline, section, end };
}

/** One item of an open field's view (`opened`): its width as drawn, and whether a dotted outline goes round it. */
export interface Opening {
	w: number;
	/** The first item's height, where it wrapped past `rowH`. */
	h?: number;
	outlined?: boolean;
}

/** Where `opened` stands an item: the item's own `x` and `top`, its row, and its outline as an SVG path, if it has one. */
export interface Opened {
	x: number;
	top: number;
	row: number;
	outline: string | null;
}

/**
 * A field's view in collect's rows (da-r48y9). vividn, 2026-11-07: «same
 * zoom level … then top to bottom, left to right list the states», and «most
 * recently used fields are still as far left as they can be, and the same
 * effect should be present here. just with more y room to layer states in».
 *
 * The rows are `atRest`'s, counted and pitched the same from `height`. The
 * first item takes the first row; each after it the row whose end is furthest
 * left, the top one of a tie, so they fill column by column and a row fallen
 * behind takes two narrow ones. An outlined item keeps `gap` clear inside its
 * outline on each side, as the active section does. `end` is the right edge of
 * the furthest. A first item taller than `rowH` (`h`) takes
 * that much more height at the top.
 */
export function opened(items: Opening[], o: { height: number; rowH: number; gap: number }): { stands: Opened[]; end: number } {
	// A first item taller than a row (da_l7v7psqb, da_37iind1m) puts the rows under it that much lower, and its own row's items at its middle.
	const over = Math.max(0, (items[0]?.h ?? o.rowH) - o.rowH);
	const height = o.height - over;
	const n = Math.max(1, Math.floor((height + o.gap) / (o.rowH + o.gap)));
	const pitch = height / n;
	const ends: number[] = Array(n).fill(o.gap);
	const stands = items.map((item, i): Opened => {
		const row = i === 0 ? 0 : ends.indexOf(Math.min(...ends));
		const [left, pad] = [ends[row], item.outlined ? o.gap : 0];
		const top = row * pitch + (pitch - o.rowH) / 2 + (i === 0 ? 0 : row ? over : over / 2);
		const h = o.rowH + (i === 0 ? over : 0);
		ends[row] = left + item.w + 2 * pad + o.gap;
		const outline = item.outlined ? `M${left} ${top - o.gap / 2}H${left + item.w + 2 * pad}V${top + h + o.gap / 2}H${left}Z` : null;
		return { x: left + pad, top, row, outline };
	});
	return { stands, end: Math.max(...ends) - o.gap };
}

/**
 * The app's neutral: what a field without a colour is drawn in.
 *
 * `--accent`'s value, written out rather than read: it is handed to
 * `inkOver` below, which parses the hex, and to SVG attributes, where
 * `var()` does not reach. Change one and change the other (app.css).
 */
export const NEUTRAL = '#7c7cff';

/**
 * The CLI's label ink over a fill — `contrast_fg` in
 * crates/datum-commands/src/render/colors.rs, datum's YIQ rule: black over
 * a fill brighter than 128, white otherwise. Each `hex` is `#rrggbb`; over
 * several (a multi-state's stripes, da-t1zna) the ink whose worst stripe is
 * farther from it, which for one colour is the CLI's rule.
 */
export function inkOver(...hex: string[]): string {
	const yiq = hex.map((h) => parseInt(h.slice(1, 7), 16)).map((n) => Math.floor((((n >> 16) & 255) * 299 + ((n >> 8) & 255) * 587 + (n & 255) * 114) / 1000));
	return Math.min(...yiq) - 128 > 128 - Math.max(...yiq) ? '#000000' : '#ffffff';
}

/** A repeat's `!` over `fill` (da_28zov822): `--repeat`, or black or white where `fill` is reddish, as `repeat_fg` in the CLI's colors.rs. */
export function repeatInk(fill: string | null): string {
	const n = /^#[0-9a-f]{6}/i.test(fill ?? '') ? parseInt(fill!.slice(1, 7), 16) : -1;
	return n >= 0 && n >> 16 >= 0x80 && ((n >> 8) & 255) < 0x80 && (n & 255) < 0x80 ? inkOver(fill!) : 'var(--repeat)';
}

/** Colours as the 45° stripes dayview draws a multi-state with (`striped` in NowStrip.svelte), 8px each; one colour as itself. */
export function stripes(colors: string[]): string {
	if (colors.length === 1) return colors[0];
	return `repeating-linear-gradient(135deg, ${colors.map((c, i) => `${c} ${8 * i}px ${8 * (i + 1)}px`).join(', ')})`;
}

/**
 * The colour datum paints a name that has none stored — `md5_rgb` in
 * crates/datum-commands/src/render/colors.rs: the first three bytes of
 * `md5(name)`. A field falls back to its own name's, a state to the
 * STATE's name's (`state_rgb`), never to the field's. The field form
 * shows it on a swatch left at auto (da-jf6l2), and needs it for a name
 * still being typed, which no `fields --json` has listed yet.
 */
export function defaultColor(name: string): string {
	const bytes = new TextEncoder().encode(name);
	const words = new Uint32Array((((bytes.length + 8) >> 6) + 1) * 16);
	bytes.forEach((b, i) => (words[i >> 2] |= b << ((i % 4) * 8)));
	words[bytes.length >> 2] |= 0x80 << ((bytes.length % 4) * 8);
	words[words.length - 2] = bytes.length * 8;
	const k = Array.from({ length: 64 }, (_, i) => Math.floor(Math.abs(Math.sin(i + 1)) * 2 ** 32));
	const r = [7, 12, 17, 22, 5, 9, 14, 20, 4, 11, 16, 23, 6, 10, 15, 21];
	const h = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476];
	for (let o = 0; o < words.length; o += 16) {
		let [a, b, c, d] = h;
		for (let i = 0; i < 64; i++) {
			const round = i >> 4;
			const f = [(b & c) | (~b & d), (d & b) | (~d & c), b ^ c ^ d, c ^ (b | ~d)][round];
			const g = [i, 5 * i + 1, 3 * i + 5, 7 * i][round] % 16;
			const s = r[round * 4 + (i % 4)];
			const t = (a + f + k[i] + words[o + g]) | 0;
			[a, d, c] = [d, c, b];
			b = (b + ((t << s) | (t >>> (32 - s)))) | 0;
		}
		[a, b, c, d].forEach((v, i) => (h[i] = (h[i] + v) | 0));
	}
	return '#' + [0, 8, 16].map((s) => ((h[0] >>> s) & 255).toString(16).padStart(2, '0')).join('');
}

/**
 * Which WORD a switch in a state is labelled with: `field` — the field's
 * name; `state` — the state's. vividn is to pick (da-c7u8); `field` is the
 * default. It chooses the word only: the ink is the fill's either way.
 */
export type SwitchLabel = 'field' | 'state';

/** What the collect widget offers its `fields` option (`offers`, layout/options.ts, da-gfy7w): every field there is; each widget's menu adds the names it holds (da-jbqf5). */
export const COLLECT_FIELDS_OFFER = 'collect:fields';

export interface Look {
	/** The background, or null for none. */
	fill: string | null;
	/** The outline (the underline, for a record). */
	line: string;
	/** The text colour. */
	text: string;
	label: string;
	/** The mark drawn beside the label, in the field's colour — a point's alone. */
	glyph?: string;
}

/**
 * How a button is painted now (vividn's rules, da-c7u8): a point is an
 * empty outline with the mark an occur of it draws beside its name — the
 * symbol the CLI resolves (its spec's, else its kind's glyph) — in the field's colour, and the name
 * in the app's ink (da-h2io6: «Empty button, but with the occur symbol
 * glyph next to the field name»); a block is filled while it is on and
 * outlined otherwise; a switch in a state is filled with that state's
 * colour (the field's, where the state has none) inside the field's
 * outline, and one in several states with their stripes (da-t1zna). `button.color` / `button.stateColors` are already resolved
 * `#rrggbb` — `datum fields --json` computes them the same way the CLI
 * paints them (da-yiyj), so there is nothing left here to parse or fall
 * back to a neutral for.
 *
 * A label's ink comes from the FILL it lands on, once, for every kind
 * (`filled` below) — never from the field's colour. A switch used to take
 * the field's colour as its text over a fill that falls back to that same
 * colour, so the default case — a switch tracked with no colours set at
 * all — printed the field's name in exactly its own background: contrast
 * 1.00, an invisible label (da-qnvh). Setting a field colour only changed
 * which colour was duplicated. Only an unfilled button keeps the field's
 * colour as its ink, and that is over the pane, not over itself — a
 * point's name excepted, which is the app's ink beside its coloured mark.
 */
export function lookOf(button: FieldButton, variant: SwitchLabel = 'field'): Look {
	const field = button.color;
	const { current, shape } = button;
	const filled = (fill: string, label: string): Look => ({ fill, line: field, text: inkOver(fill), label });
	// A moment there at the selected time is filled a little (da-0qdsp): «somehow filled in a bit more».
	const tint = button.here ? `color-mix(in srgb, ${field} 35%, transparent)` : null;
	if (shape.kind === 'moment' || shape.kind === 'allday') return { fill: tint, line: field, text: 'var(--ink)', label: button.field, glyph: button.glyph };
	// A multi-state (da-t1zna): its states' stripes, the ink read against every one of them.
	const set = shape.kind === 'record' ? undefined : button.set;
	if (set?.length) {
		const colors = set.map((s) => button.stateColors[s] ?? field);
		return { fill: stripes(colors), line: field, text: inkOver(...colors), label: variant === 'state' ? set.join(',') : button.field };
	}
	if (shape.kind === 'record' || current === undefined) return { fill: null, line: field, text: field, label: button.field };
	if (current === true || shape.kind === 'on/off') return filled(field, button.field);
	const fill = button.stateColors[current] ?? button.color;
	return filled(fill, variant === 'state' ? current : button.field);
}

/**
 * Compose the argv one press runs.
 *
 * `state` is required for a change button and ignored otherwise. An
 * on/off field that is on goes off; one that is off goes on. Every other
 * kind's command is its own name.
 *
 * The COMMAND and nothing else. It used to take an `Adjust` as well — a
 * `-t` and a `dur=` the hold panel's bubbles set — and da-e78x6 removed
 * that panel, leaving the bar's own pills as the one way anything is
 * added to a press (`withPills` in #lib/selection.ts). A press composes
 * what it means; the line composes what it carries.
 */
export function pressArgv(button: FieldButton, state?: string): string[] {
	const { kind } = button.shape;
	if (kind === 'on/off') return [button.current ? 'off' : 'on', button.field];
	return kind === 'change' ? ['change', button.field, typedState(button, state ?? '')] : [kind, button.field];
}

/**
 * A press's argv said the shortest way that runs the same line (da-9frv2,
 * vividn, 2026-12-02: «as much as possible the entries should reflect the
 * minimum way of entering it in»): the longest head of `argv` one of its
 * field's `words` runs, the CLI's own alias index, swapped for that word,
 * so `moment smoke -t 9` is `smoke -t 9`, `change posture ochair` is
 * `ochair`. An alias splices its command in front of the words after it, so
 * the two are one line. `cut` is how many words of `argv` the word stands
 * for, 0 where none does and the argv is as it was.
 */
export function shortest(argv: string[], fields: FieldButton[]): { argv: string[]; cut: number } {
	const words = fields.find((b) => b.field === argv[1])?.words ?? [];
	// `backups` the page answers itself (#lib/dbio.ts); the CLI lists no word that is a command.
	const heads = words.filter((w) => w.word !== 'backups' && w.runs.length <= argv.length && w.runs.every((t, i) => t === argv[i]));
	const best = heads.reduce<Word | null>((a, w) => (!a || w.runs.length > a.runs.length || (w.runs.length === a.runs.length && w.word.length < a.word.length) ? w : a), null);
	return best ? { argv: [best.word, ...argv.slice(best.runs.length)], cut: best.runs.length } : { argv, cut: 0 };
}

/**
 * How one state reads when a press opens its field: every state FILLED in
 * its own color, the CLI's ink over it (vividn, 2026-11-10: «let's fully
 * color all the state buttons, not just the active one. Which one is active
 * is now well represented with the exclamation point and surrounding dotted
 * line»); a multi-state takes its first state's, its outline the field's.
 */
export function stateLook(button: FieldButton, state: string, parts?: string[]): Look {
	const color = button.stateColors[parts?.[0] ?? state] ?? button.color;
	return { fill: color, line: parts ? button.color : color, text: inkOver(color), label: state };
}

/** Off in the open view: empty, an outline alone (vividn, 2026-11-10: «the "off" button should not be colored rather empty»). */
export function offLook(button: FieldButton): Look {
	return { fill: null, line: button.color, text: 'var(--ink-bright)', label: 'off' };
}

/**
 * A change field's view, its states in order (da-dz32d): `spec`'s in its
 * order, then every other used, a multi-state of `sets` by its label
 * (`good,bad`) among the single ones, the last used first, then `sets` never
 * used; none twice, and none archived. Off is no state of the list.
 */
export function listedStates(spec: string[], rows: StateUse[], sets: string[]): string[] {
	const label = (s: unknown) => (Array.isArray(s) ? s.join(',') : (stateKey(s) ?? JSON.stringify(s)));
	const shown = (s: unknown) =>
		Array.isArray(s) ? sets.includes(label(s)) : (['string', 'number', 'boolean'].includes(typeof s) || stateKey(s) !== undefined) && s !== false && s !== 'false';
	const at = (r: StateUse) => (r.last_used ? Date.parse(r.last_used) : -Infinity);
	const used = rows
		.filter((r) => r.count > 0 && shown(r.state))
		.sort((a, b) => at(b) - at(a) || 0)
		.map((r) => label(r.state));
	const archived = new Set(rows.filter((r) => r.archived).map((r) => label(r.state)));
	return [...new Set([...spec, ...used, ...sets])].filter((s) => !archived.has(s));
}
