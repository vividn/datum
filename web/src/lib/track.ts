// The web's «which kind?» — the five field kinds, as data.
//
// A field cannot be born without a kind (da-c8mh): `track <field>` on a field
// with neither a spec nor a log refuses and names the five choices. The
// CLI asks with that sentence; the web asks with a new field's Basics (`FieldBasics.svelte`), and
// this module is the one place that knows what the five are, what they
// look like, and what answering one runs — or, on a field that already
// has a spec, what saving the edited one runs (da-ci85o).
//
// The GLYPHS are the CLI's, not the web's: `track_action_label` in
// crates/datum-core/src/track.rs paints `ATTEND●`/`▬`/`▨`/`¢`/`▤` beside the row
// that ends a field's ignoring on every surface that has an action column, so a pictogram
// here that drifted from it would teach the wrong shape for the field's
// rows. `tests/track.test.mjs` runs all five through
// the real CLI and holds this table to what it renders.
//
// Pure, and away from the markup as `fields.ts` is: node loads this file
// as it is, which is what lets the glyph table be compared with the CLI's
// own render.

import type { SpecKey } from './fields.js';
import type { RunResult } from './run.js';

/** The values a spec STORES for its kind — `VERB_CHOICES` in datum-core's field_spec (phase 2 of the vocabulary migrates them). */
export type Verb = 'occur' | 'start' | 'switch' | 'add' | 'allday';

/** One of the five, as the modal draws it. */
export interface VerbChoice {
	verb: Verb;
	/** The glyph the CLI prints after `ATTEND` for a field declared this way. */
	glyph: string;
	/** The kind's name, the glossary's (AGENTS.md), the one a newcomer chooses by (da-fu29p), shared with the tutorial's games and docs/basics.md. */
	what: string;
	/** Its name as a label, in capitals wherever datum.day shows it (da_oixmsfvj); `what` stays the key. */
	label: string;
	/** What a field of this kind is, in a line, under its name: on the kind buttons. */
	line: string;
}

/**
 * The five, in the CLI's order (`VERB_CHOICES`): a moment (stored `occur`)
 * first, the smallest claim a field can make.
 */
export const VERBS: VerbChoice[] = [
	{ verb: 'occur', glyph: '●', what: 'moment', label: 'MOMENT', line: 'a point in time' },
	{ verb: 'start', glyph: '▬', what: 'on/off', label: 'ON/OFF', line: 'events that start and stop' },
	{ verb: 'switch', glyph: '▨', what: 'change', label: 'CHANGE', line: 'transition through distinct states' },
	{ verb: 'add', glyph: '¢', what: 'record', label: 'RECORD', line: 'values with no time attached' },
	{ verb: 'allday', glyph: '▤', what: 'all day', label: 'ALLDAY', line: 'single value for an entire day' }
];

/** The kind a field's shape (`FieldKind['kind']`) or a stored verb names, by either spelling. */
export const verbOfKind = (kind: string): VerbChoice | undefined => VERBS.find((v) => v.what === kind || v.verb === kind);

/**
 * A field to start from (da-fu29p): one `[[example]]` of premade.toml, as
 * `setup --premade --json` prints it (da-rky8h). What it fills the setup
 * form with is its `spec`, as `setup F --json` prints one; never the
 * database until it is saved.
 */
export interface Example {
	field: string;
	/** The theme it is listed under in the presets (da-asgtm). */
	theme: string;
	kind: Verb;
	symbol: string;
	color: string;
	/** What it shows of datum, under its name. */
	shows: string;
	/** Its words beside a variant's, where it has one. */
	label?: string;
	/** What its marks print when the catalog shows its labels (da-cepjy). */
	labels?: Label[];
	/** Its example day, the file's. */
	day?: unknown;
	/** @shallow a spec, whose keys `specShowArgv` reads as `Spec`. */
	spec: Spec;
	/** Ways to log it that each give their own keys: weight's lbs or kg. */
	choices?: Record<string, Choice>;
	/** Another kind for the same field: menstruation each day. */
	as?: Variant[];
}

/**
 * One label on a field's marks (da-cepjy), as the spec stores it: what it
 * shows — a data key, or `field`, `at` (the entry's time) or `state` — and
 * where, relative to time: a dot's `over`, `under`, `before`, `after`, a
 * bar's `over-start` … `outside-end` (`BAR_SPOTS` in `Placement.svelte`).
 */
export interface Label {
	show: string;
	at: string;
}

/** One of an example's choices: its label key, and the spec it gives. */
export interface Choice {
	labels?: Label[];
	/** @shallow as the example's. */
	spec: Spec;
}

/** An example as another kind, with its own words and day. */
export interface Variant {
	kind: Verb;
	label: string;
	shows: string;
	day?: unknown;
	/** @shallow as the example's. */
	spec: Spec;
}

/** premade.toml whole: its themes, in order, and its examples. */
export interface Premade {
	themes: string[];
	examples: Example[];
}

/** `example` as `choice` gives it: what a tap on one of its choices fills the form with. */
export const chosen = (example: Example, choice?: string): Example =>
	choice && example.choices?.[choice] ? { ...example, ...example.choices[choice] } : example;

/** The action word the CLI prints for the row that ends the ignoring of a field declared with `verb`. */
export const trackLabel = (verb: Verb): string =>
	`ATTEND${VERBS.find((v) => v.verb === verb)?.glyph ?? ''}`;

/** One state row of Appearance: a state, its colour, what it means and its glyph (empty for none). */
export interface StateRow {
	name: string;
	color: string;
	description: string;
	glyph?: string;
	/** A state the spec lists, as the form opened: its name a word, renamed only by its `…` (da-sbgff). */
	saved?: boolean;
}

/** A spec as `setup F --json` prints it; only the keys the modal edits are named. */
export interface Spec {
	field: string;
	verb: Verb;
	color: string | null;
	description: string | null;
	allowed_states: string[] | null;
	/** The states `setup --archive-state` took off the list, kept for their past rows; left out when none. */
	archived?: string[];
	/** The CLI's reading of the states archived (`FieldSpec::archived_states`, da-asr9x); left out when none. */
	archived_states?: string[];
	state_colors: Record<string, string>;
	/** Left out of `setup F --json` when empty, as the CLI serialises it. */
	state_descriptions?: Record<string, string>;
	/** The occur dot's symbol (da-gzowt) and its overrides; each left out when empty. */
	symbol?: string;
	state_symbols?: Record<string, string>;
	symbol_by?: SymbolBy;
	subfields?: Record<string, Subfield>;
	no_autoalias?: boolean;
	/** The field is never off (da-cwieh); left out of `setup F --json` when false. */
	never_false?: boolean;
	/** The key a line's leftover words go to, as `-R KEY` sends them; left out when none. */
	remainder?: string;
	/** Those words joined into one string, as `-SR KEY` (da-zqnt3); left out when false. */
	string_remainder?: boolean;
	/** The leftover words as one comment, as `-C`; left out when false. */
	comment_remainder?: boolean;
	/** The field a bare state names an entry of (`--state-lookup-field`); left out when none. */
	state_lookup_field?: string;
	/** The field's `<svg>` icon for the dayview (da-45wgz); the band draws `symbol` in its place. */
	icon?: string;
	[key: string]: unknown;
}

/** A symbol picked by one data key's value; a value it does not name draws the field's symbol. */
export interface SymbolBy {
	key: string;
	map: Record<string, string>;
}

/** The glyph picker's curated set, in groups (`Glyph.svelte`); any other character is typed. */
export const GLYPHS: { group: string; glyphs: string[] }[] = [
	{ group: 'shapes', glyphs: [...'●○◆◇■□▲△▼▽★☆✚✖♥♦'] },
	{ group: 'arrows', glyphs: [...'↑↓←→↗↘↙↖⇑⇓↺⟳'] },
	{ group: 'weather', glyphs: [...'☀☁☂❄☃🌧☔⚡🌙🌈⛅⭐'] },
	{ group: 'food and drink', glyphs: [...'☕🍵🍺🍷🥛🍎🍞🍕🍫🍩🍪🥗'] }
];

/**
 * Whether `glyph` is two columns wide, which the terminal band draws as
 * `●` (`push_cell_point` in datum-layout's nowview_terminal.rs, by
 * unicode-width): an emoji-presentation character, or a CJK or fullwidth
 * one. A glyph is one character (`check_symbol` in the CLI's spec.rs), so
 * no variation selector ever reaches this.
 */
export const wide = (glyph: string): boolean =>
	/\p{Emoji_Presentation}|[\u1100-\u115F\u2E80-\u303E\u3041-\u33FF\u3400-\u4DBF\u4E00-\u9FFF\uA000-\uA4CF\uAC00-\uD7A3\uF900-\uFAFF\uFE30-\uFE4F\uFF00-\uFF60\uFFE0-\uFFE6\u{20000}-\u{3FFFD}]/u.test(
		glyph
	);

/** A key's type — `SubfieldType` in datum-core's field_spec. */
export type KeyType =
	| 'string'
	| 'number'
	| 'bool'
	| 'date'
	| 'datetime'
	| 'array'
	| 'any'
	| 'ref'
	| 'number[]'
	| 'string[]'
	| 'bool[]'
	| 'ref[]';
export const KEY_TYPES: KeyType[] = [
	'string',
	'number',
	'bool',
	'date',
	'datetime',
	'array',
	'any',
	'ref',
	'number[]',
	'string[]',
	'bool[]',
	'ref[]'
];

/** A key of the entry's data as the spec declares it — `SubfieldSpec`. */
export interface Subfield {
	required: boolean;
	value_type: KeyType;
	/** Whether the key's value is part of the entry's slug: it identifies, not annotates. */
	in_slug: boolean;
	default: unknown;
}

/** How a log fills a key (da-9s98k): `-k key`, `-k key=`, `-k key=default`, `key=value`. */
export type KeyKind = SpecKey['kind'];
export const KEY_KINDS: KeyKind[] = ['required', 'optional', 'default', 'assign'];

/** One key row of the modal: a key the spec declares, as the CLI parsed it, and its type. */
export interface KeyRow {
	name: string;
	kind: KeyKind;
	/** A default's or an assign's value, as typed. */
	value: string;
	value_type: KeyType;
	/** Whether the key's value is part of the entry's slug: it identifies, not annotates. */
	in_slug: boolean;
	/** Set on the one row that takes the rest of the line, which is no slot. */
	rest?: Rest;
}

/** How a row takes the rest of the line: `-R KEY` a list, `-SR KEY` one string, `-C` one comment. */
export type Rest = 'R' | 'SR' | 'C';
/** A row's mode button — the flag that declares the key on the CLI (`datum help logging`). */
export type KeyMode = 'k' | 'K' | Rest;

/** The modes in the order the button cycles them, each with the line under a row in it. */
export const KEY_MODES: { mode: KeyMode; line: string }[] = [
	{ mode: 'k', line: '' },
	{ mode: 'K', line: "goes into the entry's id: a record's id, as in book:dune" },
	{ mode: 'R', line: 'takes the rest of the line, as a list of its words' },
	{ mode: 'SR', line: 'takes the rest of the line, as one string' },
	{ mode: 'C', line: 'the rest of the line is kept as a comment' }
];

export const modeOf = (row: KeyRow): KeyMode => row.rest ?? (row.in_slug ? 'K' : 'k');

/**
 * Where a row dragged from `from` of `rows` goes with the pointer at `y`: past a neighbor once the pointer reaches the
 * neighbor's middle, so rows of different heights settle where the pointer is and do not swap back on the next move (da-ua9gv).
 */
export function draggedTo(rows: Element[], from: number, y: number): number {
	const middle = (i: number) => {
		const r = rows[i].getBoundingClientRect();
		return r.top + r.height / 2;
	};
	let to = from;
	while (to > 0 && y <= middle(to - 1)) to--;
	while (to < rows.length - 1 && y >= middle(to + 1)) to++;
	return to;
}

/** `list` with its `from`th item moved to `to`. */
export function moved<T>(list: T[], from: number, to: number): T[] {
	const next = [...list.slice(0, from), ...list.slice(from + 1)];
	next.splice(to, 0, list[from]);
	return next;
}

/**
 * Turn `row`, one of `rows`, to its next mode, in place. Only one row takes
 * the rest of the line, so a row taking it takes it from the one that had it.
 */
export function cycle(rows: KeyRow[], row: KeyRow): void {
	const modes = KEY_MODES.map((m) => m.mode);
	const mode = modes[(modes.indexOf(modeOf(row)) + 1) % modes.length];
	if (mode !== 'k' && mode !== 'K') for (const other of rows) delete other.rest;
	if (mode === 'k' || mode === 'K') delete row.rest;
	else row.rest = mode;
	row.in_slug = mode === 'K';
}

/**
 * The modal's key rows for `spec`: `setup F --json`'s `keys`, parsed by the CLI
 * and in binding order (da-p3hxn) — every key the spec declares, not only
 * its subfields — each with its subfield's type where it has one; then the
 * row that takes the rest of the line, if one does.
 */
export function keyRows(spec: Spec): KeyRow[] {
	const rows: KeyRow[] = ((spec.keys as SpecKey[] | undefined) ?? []).map(({ name, kind, value, in_slug }) => ({
		name,
		kind,
		value: value ?? '',
		value_type: spec.subfields?.[name]?.value_type ?? 'any',
		in_slug
	}));
	const rest: Rest | null = spec.comment_remainder ? 'C' : spec.remainder ? (spec.string_remainder ? 'SR' : 'R') : null;
	if (rest) rows.push({ name: rest === 'C' ? 'comment' : spec.remainder ?? '', kind: 'optional', value: '', value_type: 'any', in_slug: false, rest });
	return rows;
}

/** A typed default as it is stored: blank is none, a string key's is its text, any other's is JSON if it parses. */
function storedDefault({ value: typed, value_type }: KeyRow): unknown {
	if (typed.trim() === '') return null;
	if (value_type === 'string') return typed;
	try {
		return JSON.parse(typed);
	} catch {
		return typed;
	}
}
/**
 * Where a field's lane is (da-btyvj): free, `y` and `height` as fractions
 * of the day; or tied to another field by the anchor triple. A key the
 * spec does not set is absent — «nobody chose this» — not a default.
 */
export interface Place {
	y?: number;
	height?: number;
	relative_to?: string;
	anchor_pos_ratio?: number;
	anchor_size_ratio?: number;
	/** An occur dot's height over its lane's and its width over its height (da-c05v1, da-c1b6m); absent is 1. */
	symbol_scale?: number;
	symbol_aspect?: number;
	/** What the field's marks print beside them, in order (da-cepjy); absent prints nothing. */
	labels?: Label[];
	/** Other fields may be placed relative to this one (da-w5ruf); absent is no. */
	anchorable?: boolean;
	/** Whether the pictures draw the field (da-woyqh): false on none, a map by surface; absent is every one. */
	render?: boolean | Record<string, boolean>;
}

const PLACE_KEYS = [
	'y',
	'height',
	'relative_to',
	'anchor_pos_ratio',
	'anchor_size_ratio',
	'symbol_scale',
	'symbol_aspect',
	'labels',
	'anchorable',
	'render'
] as const;

/** The placement keys `spec` sets, and only those. */
export const placeOf = (spec: Spec): Place =>
	Object.fromEntries(PLACE_KEYS.filter((k) => spec[k] != null).map((k) => [k, spec[k]]));

/** The state rows for `spec`: its allowed states, each with its colour and description. */
export const stateRows = (spec: Spec): StateRow[] =>
	(spec.allowed_states ?? []).map((name) => ({
		name,
		color: spec.state_colors[name] ?? '',
		description: spec.state_descriptions?.[name] ?? '',
		glyph: spec.state_symbols?.[name] ?? ''
	}));

/**
 * Where the key rows are saved — a key lives in ONE place (da-ulc0v): an
 * assign in `assign`, `id_assign` in the slug; any other key a slot, spelt
 * `key`, `key=` or `key=default`, in `data_keys` or `id_keys` in the slug,
 * in the rows' order, which is the order the words bind in (da-zqnt3). A
 * slot has no type, so a typed key also keeps a subfield for it, which
 * binds in its slot's place (`declared_keys`). The row that takes the rest
 * of the line is the remainder. The maps are absent when empty, as `setup
 * show` prints them.
 */
function placed(rows: KeyRow[]): Partial<Spec> {
	// A fixed key with no value yet fixes nothing: it is optional until it has one.
	const named = rows
		.map((r): KeyRow => ({ ...r, name: r.name.trim(), ...(r.kind === 'assign' && !r.value && { kind: 'optional' }) }))
		.filter((r) => r.name || r.rest === 'C');
	const slots = named.filter((r) => !r.rest && r.kind !== 'assign');
	const spell = ({ name, kind, value }: KeyRow) => (kind === 'required' ? name : `${name}=${kind === 'default' ? value : ''}`);
	const listed = (slug: boolean) => slots.filter((r) => r.in_slug === slug).map(spell);
	const assigned = (slug: boolean) =>
		Object.fromEntries(named.filter((r) => !r.rest && r.kind === 'assign' && r.in_slug === slug).map((r) => [r.name, r.value]));
	const [assign, id_assign] = [assigned(false), assigned(true)];
	const route = named.find((r) => r.rest);
	return {
		id_keys: listed(true),
		data_keys: listed(false),
		subfields: Object.fromEntries(
			slots
				.filter((r) => r.value_type !== 'any')
				.map((r) => [
					r.name,
					{ required: r.kind === 'required', value_type: r.value_type, in_slug: r.in_slug, default: r.kind === 'default' ? storedDefault(r) : null }
				])
		),
		...(Object.keys(assign).length ? { assign } : {}),
		...(Object.keys(id_assign).length ? { id_assign } : {}),
		...(route?.rest === 'C' && { comment_remainder: true }),
		...(route && route.rest !== 'C' && { remainder: route.name }),
		...(route?.rest === 'SR' && { string_remainder: true })
	};
}

/**
 * `spec` with the modal's edits laid over it — everything it does not
 * edit (placement, tags, id keys) carried as it was, and so are the keys
 * and aliases when the edit leaves them out.
 *
 * The states are the WHOLE list, which is `--from-json`'s shape: a
 * state removed takes its colour, description and symbol
 * with it, and an empty one clears the entry. A symbol goes only for a
 * state that LEFT the list — `state_symbols` may name a state the list
 * never did — or a row that carries an empty one; a renamed row carries
 * its symbol to the new name.
 *
 * `symbol_by` null removes it, and left out carries it (Appearance
 * never edits it, da-rpfws); its map rows with no value or no symbol are
 * dropped.
 *
 * An `icon` given replaces the spec's and an empty one clears it; one
 * not given is carried (da-45wgz).
 */
export function editedSpec(
	spec: Spec,
	edit: {
		verb: Verb;
		color: string;
		description: string;
		states: StateRow[];
		symbol?: string;
		symbol_by?: SymbolBy | null;
		keys?: KeyRow[];
		/** Whether the field's name and its states are words (`!no_autoalias`). */
		autoalias?: boolean;
		/** The field is never off (`never_false`, da-cwieh); left out, the spec's is kept. */
		neverFalse?: boolean;
		place?: Place;
		icon?: string;
		/** The field a bare state names an entry of; empty clears it, left out the spec's is kept. */
		lookup?: string;
	}
): Spec {
	const rows = edit.states.map((s) => ({ ...s, name: s.name.trim() })).filter((s) => s.name);
	const names = [...new Set(rows.map((s) => s.name))];
	const state_colors = { ...spec.state_colors };
	const state_descriptions = { ...spec.state_descriptions };
	const state_symbols = { ...spec.state_symbols };
	for (const gone of spec.allowed_states ?? []) {
		delete state_colors[gone];
		delete state_descriptions[gone];
		if (!names.includes(gone)) delete state_symbols[gone];
	}
	for (const { name, color, description, glyph } of rows) {
		if (color) state_colors[name] = color;
		if (description.trim()) state_descriptions[name] = description.trim();
		if (glyph) state_symbols[name] = glyph;
		else if (glyph === '') delete state_symbols[name];
	}
	const key = edit.symbol_by?.key.trim() ?? '';
	const map = Object.fromEntries(
		Object.entries(edit.symbol_by?.map ?? {})
			.map(([v, g]) => [v.trim(), g])
			.filter(([v, g]) => v && g)
	);
	const symbol = edit.symbol ?? spec.symbol ?? '';
	const symbol_by = edit.symbol_by === undefined ? spec.symbol_by : key ? { key, map } : undefined;
	const icon = edit.icon === undefined ? spec.icon : edit.icon.trim();
	const never_false = edit.neverFalse ?? (spec.never_false === true);
	const state_lookup_field = (edit.lookup ?? spec.state_lookup_field ?? '').trim();
	// `keys`, `keys_by_state` and `archived_states` are the CLI's reading of the spec, not the spec: never sent (da-p3hxn).
	const { state_descriptions: _d, symbol: _g, state_symbols: _s, symbol_by: _b, icon: _i, keys: _k, keys_by_state: _ks, archived_states: _a, never_false: _n, state_lookup_field: _l, ...rest } = spec;
	// The key rows are the whole answer: every place a key can live is written from them.
	if (edit.keys)
		for (const k of ['id_keys', 'data_keys', 'assign', 'id_assign', 'remainder', 'string_remainder', 'comment_remainder']) delete rest[k];
	// The placement is the form's whole answer: free drops the anchor, tied drops y/height.
	if (edit.place) for (const k of PLACE_KEYS) delete rest[k];
	return {
		...rest,
		...edit.place,
		verb: edit.verb,
		color: edit.color || null,
		description: edit.description.trim() || null,
		allowed_states: spec.allowed_states === null && names.length === 0 ? null : names,
		state_colors,
		// Each absent when empty, as `setup F --json` prints it, so what is sent is what is read back.
		...(Object.keys(state_descriptions).length ? { state_descriptions } : {}),
		...(symbol ? { symbol } : {}),
		...(Object.keys(state_symbols).length ? { state_symbols } : {}),
		...(symbol_by ? { symbol_by } : {}),
		...(icon ? { icon } : {}),
		...(never_false ? { never_false } : {}),
		...(state_lookup_field ? { state_lookup_field } : {}),
		...(edit.keys && placed(edit.keys)),
		...(edit.autoalias !== undefined && { no_autoalias: !edit.autoalias })
	};
}

/** A form's edits, whole. */
export type Edits = Parameters<typeof editedSpec>[1];

/** What of `now` differs from `was`: laid over a spec's `formOf`, a form draws the edits again. */
export const editsSince = (was: Edits, now: Edits): Partial<Edits> =>
	Object.fromEntries(Object.entries(now).filter(([k, v]) => JSON.stringify(v) !== JSON.stringify(was[k as keyof Edits])));

/** The form's edits as `spec` reads: what `editedSpec(spec, formOf(spec))` leaves as it was. */
export const formOf = (spec: Spec): Edits => ({
	verb: spec.verb,
	color: spec.color ?? '',
	description: spec.description ?? '',
	states: stateRows(spec),
	symbol: spec.symbol ?? '',
	symbol_by: spec.symbol_by ?? null,
	keys: keyRows(spec),
	autoalias: !spec.no_autoalias,
	neverFalse: !!spec.never_false,
	place: placeOf(spec),
	icon: spec.icon ?? '',
	lookup: spec.state_lookup_field ?? ''
});

/** A field nothing has declared yet: what a new field's form is laid over. */
const blank = (field: string, verb: Verb): Spec => ({ field, verb, color: null, description: null, allowed_states: null, state_colors: {} });

/**
 * A new field's spec as its Basics hold it, what `declareArgv` declares. The states belong to
 * `switch` alone: a field given one and then changed to another verb
 * would otherwise smuggle it out.
 */
export const draftSpec = (field: string, edit: Parameters<typeof editedSpec>[1]): Spec =>
	editedSpec(blank(field, edit.verb), edit.verb === 'switch' ? edit : { ...edit, states: [] });

/**
 * The ONE command that declares a new field, which one Undo takes back
 * whole (da-2pbvd): `setup F --from-json` with the whole of it, and
 * `--track`, which writes its TRACK row in the same transaction.
 */
export const declareArgv = (field: string, edit: Parameters<typeof editedSpec>[1]): string[] => [...specArgv(draftSpec(field, edit)), '--track'];

/** What a save runs: ONE command, which one Undo takes back (da-2pbvd), and what to do once it is written. */
export interface Save {
	argv: string[];
	/** The edits it writes, for the form to show again if they are refused. */
	edit: Partial<Edits>;
	wrote?: () => void;
}

/** Hidden from the pictures (da-woyqh): `render` as the dayview reads it, which the nowview shares unless a kit's map says otherwise. */
export const isHidden = (render: Place['render']): boolean => render === false || (typeof render === 'object' && render.dayview === false);

/** `names` as `setup`'s list flags read them: split on commas, one a name holds written `\,`. */
export const listed = (names: string[]): string => names.map((n) => n.replaceAll(',', '\\,')).join(',');

/** The key a slot's spelling (`key`, `key=`, `key=default`) declares. */
const slotName = (slot: string) => slot.split('=')[0];
const slots = (spec: Spec, list: 'id_keys' | 'data_keys') => (spec[list] as string[] | undefined) ?? [];
const assigns = (spec: Spec, map: 'assign' | 'id_assign') => (spec[map] as Record<string, string> | undefined) ?? {};

/** A state's assigned keys as `--state-assign` names them, `S=K`. */
const prefixed = (state: string, map: Record<string, string> = {}) => Object.fromEntries(Object.entries(map).map(([k, v]) => [`${state}=${k}`, v]));

/**
 * The ONE command that takes a field's spec from `was` to `now`, both `editedSpec`'s, with a flag for each thing that
 * differs and nothing else (da_xf1obsvv): `setup tea --hide`. Null when nothing does. It names every key a spec stores
 * but `declared`, which nothing takes back, so a page's Revert is written by it too (`putBackArgv`, fieldPages.ts); a
 * `render` by surface, a kit's alone, has no flag, and is put back as the dayview's: drawn or hidden.
 */
export function changeArgv(was: Spec, now: Spec): string[] | null {
	const flags: string[] = [];
	// A value that begins with `-` is attached, or it would read as a flag.
	const flag = (name: string, value?: string | number) =>
		value === undefined ? flags.push(`--${name}`) : `${value}`.startsWith('-') ? flags.push(`--${name}=${value}`) : flags.push(`--${name}`, `${value}`);
	/** `--name value` where `key` differs, `none` where it is gone. */
	const one = (name: string, key: string, none = '') => {
		const [a, b] = [was, now].map((s) => `${s[key] ?? none}`);
		if (a !== b) flag(name, b);
	};
	const either = (key: string, on: string, off: string) => !!was[key] !== !!now[key] && flag(now[key] ? on : off);
	/** `--name K=V` for each of a map's that differs, `K=` where it is gone. A key in `gone` was cleared by a flag before, so it counts as empty in `a`; absent and empty are one. */
	const pairs = (name: string, a: Record<string, string> = {}, b: Record<string, string> = {}, gone: string[] = []) => {
		for (const k of new Set([...Object.keys(a), ...Object.keys(b)])) if (((!gone.includes(k) && a[k]) || '') !== (b[k] ?? '')) flag(name, `${k}=${b[k] ?? ''}`);
	};

	if (was.verb !== now.verb) flag('kind', verbOfKind(now.verb)!.what.replace(' ', ''));

	// The states taken off and put on where that is all, else the list whole, in its order.
	const [had, has] = [was, now].map((s) => s.allowed_states ?? []);
	const lost = had.filter((s) => !has.includes(s));
	const added = has.filter((s) => !had.includes(s));
	const [filed, files] = [was, now].map((s) => s.archived ?? []);
	const gone = [...new Set([...lost, ...filed])].filter((s) => !has.includes(s) && !files.includes(s));
	const archive = files.filter((s) => !filed.includes(s) && !has.includes(s));
	const ordered = [...had.filter((s) => has.includes(s)), ...added].join('\n') === has.join('\n');
	// One archived that is not there any more is put on the list to be archived off it.
	const on = [...(ordered ? added : []), ...archive.filter((s) => !had.includes(s))];
	const off = gone.filter((s) => ordered || !had.includes(s));
	if (!ordered) flag('states', listed(has));
	if (off.length) flag('remove-state', listed(off));
	if (on.length) flag('add-state', listed(on));
	if (archive.length) flag('archive-state', listed(archive));
	one('color', 'color');
	one('description', 'description');
	one('symbol', 'symbol');
	one('icon', 'icon');
	pairs('state-color', was.state_colors, now.state_colors, gone);
	pairs('state-description', was.state_descriptions, now.state_descriptions, gone);
	pairs('state-symbol', was.state_symbols, now.state_symbols, gone);
	either('never_false', 'never-false', 'allow-false');
	either('no_autoalias', 'no-autoalias', 'autoalias');
	one('state-lookup-field', 'state_lookup_field');
	type By = { key?: string; map?: Record<string, string> };
	const [by, to] = [was, now].map((s): By => s.symbol_by ?? {});
	if (by.key !== to.key) flag('symbol-by', to.key ?? '');
	if (to.key) pairs('symbol-map', by.key === to.key ? by.map : {}, to.map);
	const list = (s: Spec, key: string) => (s[key] as string[] | undefined) ?? [];
	if (list(was, 'tags').join('\n') !== list(now, 'tags').join('\n')) flag('tags', listed(list(now, 'tags')));
	// A state's word and keys are of a state there is: one that went took them with it.
	for (const s of list(now, 'takes_words')) if (has.includes(s) && !list(was, 'takes_words').includes(s)) flag('take-word', s);
	for (const s of list(was, 'takes_words')) if (has.includes(s) && !list(now, 'takes_words').includes(s)) flag('leave-word', s);
	const there = (s: string) => !has.length || has.includes(s) || files.includes(s);
	const [hadKeys, hasKeys] = [was, now].map((s) => (s.state_keys as Record<string, string[]> | undefined) ?? {});
	for (const s of new Set([...Object.keys(hadKeys), ...Object.keys(hasKeys)]))
		if (there(s) && hadKeys[s]?.join('\n') !== hasKeys[s]?.join('\n')) for (const k of hasKeys[s] ?? ['']) flag('state-key', `${s}=${k}`);
	const [hadSet, hasSet] = [was, now].map((s) => (s.state_assign as Record<string, Record<string, string>> | undefined) ?? {});
	for (const s of new Set([...Object.keys(hadSet), ...Object.keys(hasSet)]))
		if (there(s)) pairs('state-assign', prefixed(s, hadSet[s]), prefixed(s, hasSet[s]));

	const names = (s: Spec) => [...slots(s, 'id_keys'), ...slots(s, 'data_keys')].map(slotName);
	const assigned = (s: Spec) => [...Object.keys(assigns(s, 'assign')), ...Object.keys(assigns(s, 'id_assign'))];
	const kept = [...names(now), ...assigned(now)];
	const removed = [...names(was), ...assigned(was)].filter((k) => !kept.includes(k));
	for (const k of removed) flag('remove-key', k);
	/** The slots as the flags above leave them: each new one last of its list. */
	const landed: string[] = [];
	for (const [list, name] of [['id_keys', 'id-key'], ['data_keys', 'data-key']] as const) {
		const [a, b] = [slots(was, list), slots(now, list)];
		for (const k of b) if (!a.includes(k)) flag(name, k);
		const [before, after] = [a.map(slotName), b.map(slotName)];
		landed.push(...before.filter((k) => after.includes(k)), ...after.filter((k) => !before.includes(k)));
	}
	// An assign moved to a slot, or to the other list, leaves with the flag that puts it there.
	pairs('assign', assigns(was, 'assign'), assigns(now, 'assign'), [...removed, ...names(now), ...Object.keys(assigns(now, 'id_assign'))]);
	pairs('id-assign', assigns(was, 'id_assign'), assigns(now, 'id_assign'), [...removed, ...names(now), ...Object.keys(assigns(now, 'assign'))]);
	const types = (s: Spec) => Object.fromEntries(Object.entries(s.subfields ?? {}).map(([k, f]) => [k, f.value_type]));
	pairs('key-type', types(was), types(now), removed);
	if (landed.join('\n') !== names(now).join('\n')) flag('key-order', listed(names(now)));
	const rest = (s: Spec) => (s.comment_remainder ? ['--comment-remainder'] : ['--remainder', s.remainder ?? '', ...(s.remainder && s.string_remainder ? ['--string-remainder'] : [])]);
	if (rest(was).join('\n') !== rest(now).join('\n')) flags.push(...rest(now));

	one('id-template', 'id_template');
	one('conflict', 'conflict');
	pairs('key-conflict', was.key_conflict as Record<string, string>, now.key_conflict as Record<string, string>);
	either('only_listed_keys', 'only-listed-keys', 'any-keys');
	either('only_listed_states', 'only-listed-states', 'any-states');
	one('auto-setup', 'auto_setup');

	one('y', 'y');
	one('height', 'height');
	one('z-index', 'z_index');
	one('relative-to', 'relative_to');
	if (now.relative_to) {
		one('anchor-pos', 'anchor_pos_ratio', '0');
		one('anchor-size', 'anchor_size_ratio', '1');
	}
	one('symbol-scale', 'symbol_scale', '1');
	one('symbol-aspect', 'symbol_aspect', '1');
	either('anchorable', 'anchorable', 'not-anchorable');
	const labels = (s: Spec) => listed(((s.labels as Label[] | undefined) ?? []).map((l) => `${l.show}=${l.at}`));
	if (labels(was) !== labels(now)) flag('labels', labels(now));
	const render = (s: Spec) => JSON.stringify(s.render ?? true);
	if (render(was) !== render(now)) flag(isHidden(now.render as Place['render']) ? 'hide' : 'draw');
	return flags.length ? ['setup', now.field, ...flags] : null;
}

/** The ONE command that sets a new field up: `setup F --from-json` with the whole of its spec. */
export const specArgv = (spec: Spec): string[] => [
	'setup',
	spec.field,
	'--from-json',
	JSON.stringify(spec)
];

/**
 * The field a «which kind?» refusal is about, or null when the result is
 * not one.
 *
 * The sentence is `VERB_CHOICES_TEXT`'s companion in
 * crates/datum-commands/src/commands/track.rs — the ONE refusal, so
 * matching it here is matching every surface that can raise it.
 */
export function kindAsked(argv: string[], result: RunResult): string | null {
	if (result.code === 0 || argv[0] !== 'track') return null;
	const asked = /'([^']+)' is new — say what a press of it means/.exec(result.stderr);
	return asked ? asked[1] : null;
}
