// Which entries are selected, as the bar's ONE `hid` pill (da-r13j).
//
// vividn, 2026-09-17: «Clicking on a row in the tail, or on the generated
// document in the CLI widget adds a pill with the hid in the Input», and «control
// click allows selecting multiple different hids, shift click can select a
// range … you can lock the hid, which then enters a multi select mode».
//
// The selection is stored nowhere but the pill: its `text` is the hids,
// comma-joined, and its sections are one per hid, each ✕-able. Everything
// here is pure; `select` in #lib/bar.ts applies it to the store.

import type { Pill, PillSection } from './bar.js';
import { argumentsOf, fits, logs, pillWord, type Grammar, type Takes } from './commands.js';
import type { EchoDoc } from './echo.js';
import { isStatusState, stateLabel, stripes } from './fields.js';
import { formatDur } from './stats.js';
import { shellSplit } from './shellSplit.js';

/** What a tap does to the selection. */
export type Pick = 'replace' | 'toggle' | 'range';

/**
 * Two spellings of one entry: a tail row carries the whole hid, a document
 * the short one the CLI prints — each is a prefix of the other.
 */
export const same = (a: string, b: string): boolean => a.startsWith(b) || b.startsWith(a);

export const isSelected = (selected: string[], hid: string): boolean => selected.some((h) => same(h, hid));

/** The pick a pointer event means: shift a range, ctrl/⌘ — or a locked pill — a toggle. */
export const pickOf = (e: { shiftKey: boolean; ctrlKey: boolean; metaKey: boolean }, locked: boolean): Pick =>
	e.shiftKey ? 'range' : e.ctrlKey || e.metaKey || locked ? 'toggle' : 'replace';

/**
 * The selection after a tap on `hid`.
 *
 * `replace` selects it alone, and clears it when it was the one selected.
 * `range` is `anchor` (the last tap) to `hid` in `order`, the entries in the
 * order that surface draws them — what is not drawn is not in it; it
 * replaces the selection, or adds to it while the pill is `locked`. With no
 * anchor in `order` a range is a plain tap.
 */
export function picked(
	current: string[],
	hid: string,
	pick: Pick,
	order: string[],
	anchor: string | null,
	locked: boolean
): string[] {
	const from = anchor === null ? -1 : order.findIndex((h) => same(h, anchor));
	const to = order.findIndex((h) => same(h, hid));
	if (pick === 'range' && from >= 0 && to >= 0) {
		const span = order.slice(Math.min(from, to), Math.max(from, to) + 1);
		return [...(locked ? current.filter((h) => !isSelected(span, h)) : []), ...span];
	}
	if (pick === 'toggle' || (pick === 'range' && locked))
		return isSelected(current, hid) ? current.filter((h) => !same(h, hid)) : [...current, hid];
	return current.length === 1 && same(current[0], hid) ? [] : [hid];
}

/** Each `_n` and the hid it names, as `datum ids --ref --json` says them. */
export type Refs = Record<string, string>;

/**
 * How a hid is drawn on the pill: its ref, as the tail's `ref` column says
 * it (da-kjikt) — its `_n` in `refs` where it has one, else the CLI's short
 * form. Only the drawing: the pill's text stays the hid.
 */
export const labelOf = (hid: string, refs: Refs): string =>
	Object.keys(refs).find((n) => same(refs[n], hid)) ?? hid.slice(0, 5);

/**
 * One section per hid, each dropping its own: what it leaves is the others
 * as TEXT, and `select`'s store redraws their sections (#lib/bar.ts) — a
 * `rest` carrying its own sections would nest every order of every subset.
 */
const drawn = (hids: string[], refs: Refs): PillSection[] =>
	hids.length > 1
		? hids.map((h) => ({ text: labelOf(h, refs), rest: { text: hids.filter((x) => x !== h).join(',') } }))
		: [{ text: labelOf(hids[0], refs) }];

/** The `hid` pill holding `hids`, or null for none; `refs` labels them. */
export const hidPill = (hids: string[], locked = false, refs: Refs = {}): Pill | null =>
	hids.length ? { id: 'hid', kind: 'hid', text: hids.join(','), locked, sections: drawn(hids, refs) } : null;

/** An entry as `get --show json` says it: its echo, and its time, length and the states around it (da_z5tzbnl4). */
export interface EntryDoc extends EchoDoc {
	/** RFC 3339 at the offset it was logged at; null for an untimed one. */
	time: string | null;
	dur_seconds: number | null;
	/** `"IGNORED"` where the field was not tracked, null for an untimed entry. */
	previous_state: unknown;
	previous_state_color: string | null;
	/** What goes on past the entry, on the same rules. */
	following_state: unknown;
	following_state_color: string | null;
}

const stateWord = (s: unknown): string =>
	s === null || s === undefined ? '' : s === true ? 'on' : s === false ? 'off' : Array.isArray(s) ? s.map(stateWord).join(',') : (stateLabel(s) ?? '');

/** A state's colors, a multi-state's one each (`states` is the field's `stateColors`), or null where the field is in none: off, or not tracked. */
function colorsOf(state: unknown, color: string | null | undefined, field: string, states: Record<string, string>): string[] | null {
	if (!state || isStatusState(state)) return null;
	return Array.isArray(state) ? state.map((s) => (s === false ? 'transparent' : (states[stateWord(s)] ?? field))) : [color ?? field];
}

const clockOf = (d: EntryDoc): string => (d.shape === 'ALLDAY' ? (d.info_time ?? '') : (d.time?.slice(11, 16) ?? ''));

/** Minutes under 100 of them (vividn's `<-90m`), else as the CLI spells a length. */
const lengthOf = (secs: number): string => (secs % 60 || secs >= 6000 ? formatDur(secs) : `${secs / 60}m`);

/** The entry pill's two lines: the field and the state after it, and the time; a change's state stands before its time (da_klr7u6jb). */
export function entryWords(docs: EntryDoc[]): { field: string; state: string; when: string } {
	const [d] = docs;
	if (docs.length === 1) {
		const [field, state] = [d.field ?? '', stateWord(d.state)];
		if (d.shape === 'CHANGE') return { field, state: '', when: [state, clockOf(d)].filter(Boolean).join(' ') };
		const dur = d.shape === 'PERIOD' && d.dur_seconds ? ` ←${lengthOf(d.dur_seconds)}` : '';
		return { field, state, when: clockOf(d) + dur };
	}
	const fields = [...new Set(docs.map((e) => e.field))];
	const times = docs.filter((e) => e.time).sort((a, b) => Date.parse(a.time!) - Date.parse(b.time!)).map(clockOf);
	return fields.length === 1
		? { field: `${d.field} ×${docs.length}`, state: '', when: times.join(', ') }
		: { field: fields.join(', '), state: '', when: [...new Set([times[0], times.at(-1)])].filter(Boolean).join(' – ') };
}

/** The colors a change's state fills the pill with, inside a rim of its field's; null for any other entry. */
export const entryFill = (d: EntryDoc, states: Record<string, string>): string[] | null =>
	d.shape === 'CHANGE' ? colorsOf(d.state, d.state_color, d.field_color ?? 'var(--accent)', states) : null;

/**
 * The entry pill's picture: a dot, or its blocks from left to right, each a CSS background (a multi-state's its stripes),
 * null where that is the bare baseline. A period's stands between what is before and after it; any other entry's two are
 * before and after its instant, which is the last one's left edge in both. No picture (null) where the entry has none to draw.
 */
export type EntryPicture = { dot: string } | { blocks: (string | null)[] };
export function entryPicture(d: EntryDoc, states: Record<string, string>): EntryPicture | null {
	const field = d.field_color ?? 'var(--accent)';
	const block = (state: unknown, color: string | null | undefined) => {
		const colors = colorsOf(state, color, field, states);
		return colors && stripes(colors);
	};
	const [before, during, after] = [
		block(d.previous_state, d.previous_state_color),
		block(d.state, d.state_color),
		block(d.following_state, d.following_state_color)
	];
	if (d.shape === 'MOMENT') return { dot: field };
	if (d.shape === 'PERIOD') return d.state === false ? null : { blocks: [before, during ?? field, after] };
	if (d.shape === 'ON/OFF') return { blocks: d.state ? [null, during] : [before ?? field, null] };
	if (d.shape === 'CHANGE') return { blocks: [before, during] };
	return null;
}

/**
 * Whether `argv`'s FIELD slot is still empty, and so a field pill's word
 * may fill it (da-8810n).
 *
 * `takes.field` is which positional the command's field is — 1 for `tail
 * [FIELD]`, 2 for `meta show <FIELD>` — so the slot is open exactly when
 * the argv is that many words short of it. THIS IS WHERE THE SILENT ONE
 * WOULD BE: the field is a line's first positional, so a press from the collect widget
 * already carries its own field (`occur coffee`), and a second field
 * appended to it is read as coffee's STATE — no error, just a wrong row. A
 * refused pill stays loaded, as any other pill a command cannot take does.
 *
 * A FLAG's words are not positionals (da-e9e5g): `tail -n 20` still has
 * its field slot open, because `datum help --json` says `-n` takes a value
 * (`takes_value`), so `20` is `-n`'s and the pill makes `tail -n 20 mood`.
 * STILL CONSERVATIVE where the grammar cannot say (canary deepseek, PR
 * #62): a flag the command's table does not list (a global one, `--db`), a
 * `--`, a value flag with nothing after it yet (the pill would BE its
 * value), or an optional-value flag written bare (`value_optional`,
 * `tail -w`) — the
 * pill is refused there and the reader types the field. A refusal is
 * VISIBLE — the pill stays on the bar — where a misplacement is a wrong
 * row, so this is the side to err on.
 */
const fieldSlotOpen = (takes: Takes | undefined, argv: string[]): boolean =>
	!!takes && takes.field !== false && positionals(takes, argv) === takes.field;

/** How many of `argv`'s words are positionals, the name included; -1 when a flag's words cannot be told apart. */
function positionals(takes: Takes, argv: string[]): number {
	let n = 1;
	for (let i = 1; i < argv.length; i++) {
		const word = argv[i];
		if (!word.startsWith('-') || word === '-') {
			n++;
			continue;
		}
		// `--long[=v]`, or a cluster of shorts (`-yy`, `-n20`, `-t=-8`).
		const long = word.startsWith('--');
		const names = long ? [word.slice(2).split('=')[0]] : [...word.slice(1)];
		for (let j = 0; j < names.length; j++) {
			const flag = takes.flags.find((f) => (long ? !!f.long && f.long === names[j] : f.short === names[j]));
			if (!flag) return -1;
			if (!flag.takes_value) continue;
			const attached = long ? word.includes('=') : j < names.length - 1;
			if (flag.value_optional && !attached) return -1;
			if (!attached && ++i >= argv.length) return -1;
			break;
		}
	}
	return n;
}

/** A time pill that is a shift (`-q`, `-t -7`), which `retime` takes as `-r`: by that much, from each entry's own time (da-1f9d5). */
export const shifts = (p: Pill): boolean => p.kind === 'time' && !p.fromNow && /^-(q+|t [+-]\S+)$/.test(p.text);

/**
 * The argv a press runs with the pills, and the pills it spent.
 *
 * A command gets only the ARGUMENT pills its grammar takes — the rest stay
 * loaded for the next one, and a context pill is never its (`argumentsOf`).
 * A first word the grammar does not know (an alias, or
 * no grammar yet) gets every pill but the hid and the field (`fits`). The hids go right after the command's name, where every
 * id-taking usage line has them (`retime <id> -5` parses, `retime -5 <id>`
 * does not), several as ONE comma-joined word (`update A B` takes B as a
 * state); a FIELD goes at the end of the command's own words, which is its
 * positional slot; the other pills after that, since `stats -t 09:00
 * coffee` is not the command `stats coffee --today` is.
 */
export function withPills(
	grammar: Grammar | null,
	argv: string[],
	pills: Pill[],
	/** Pills the line already holds as words (da-0eqgg): placed by the reader, not here. */
	skip: Pill[] = []
): { argv: string[]; used: Pill[] } {
	const takes = argv.length ? grammar?.get(argv[0]) : undefined;
	// A locked hid a tap already wrote into the line stays loaded (da-8ru0m): it is not added twice.
	// A log writes a new entry, so a selected one is not its: the field beside it is its argument, not context.
	const args = argumentsOf(logs(argv[0]) ? pills.filter((p) => p.kind !== 'hid') : pills);
	const taken = args.filter(
		(p) =>
			!skip.includes(p) && fits(takes, p) && (p.kind !== 'field' || fieldSlotOpen(takes, argv)) && !(p.kind === 'hid' && argv.includes(p.text))
	);
	// A state goes only with its field: alone, `change outside` turns on a new field of its name (da_rj11gztd).
	const fielded = [...taken, ...skip].some((p) => p.kind === 'field');
	const used = taken.filter((p) => p.kind !== 'state' || fielded);
	const hid = used.find((p) => p.kind === 'hid');
	const field = used.find((p) => p.kind === 'field');
	const ids = hid ? [hid.text] : [];
	// da-1f9d5: retime reads a time flag from now, so a time that is a shift
	// (`-q`, `-t -7`: collect's −5m, a relative selection) goes with `-r`,
	// and moves each entry from its own time. A nowview's relative time is
	// its dotted line, now − rel, and stays read from now (da_z1pd5t35).
	const shift = takes === grammar?.get('retime') && used.some(shifts);
	// A state is the word after its field, so a press's head is one its state's alias runs (da-9frv2).
	const after = used.filter((p) => p !== hid && p !== field).sort((a, b) => +(b.kind === 'state') - +(a.kind === 'state'));
	const rest = [...(shift ? ['-r'] : []), ...after.flatMap((p) => shellSplit(pillWord(p)))];
	return {
		argv: [...argv.slice(0, 1), ...ids, ...argv.slice(1), ...(field ? [field.text] : []), ...rest],
		used
	};
}
