// A WORD TYPED ON THE CLI TAB IS DRAWN AS ITS PILL (da_3p53aqmd). vividn,
// 2026-12-30: «As you're typing in the cli, if you enter a word and it's a
// valid token we can transform it into its normal pill/input bar graphic.
// Allow this to be toggleable though in the cli.»
//
// A pill here is how a word is DRAWN (Prompt.svelte), as a key's frame is
// (`keyframes.ts`): the line keeps the text, and the text is what runs. So none
// of these is in `pills` (#lib/bar.ts), and none narrows a pane.

import { writable } from 'svelte/store';
import type { Pill } from './bar.js';
import { pendingCommand, valuedFlags, type Takes } from './commands.js';
import type { FieldButton } from './fields.js';
import { framesOf, keyed, type Frame } from './keyframes.js';
import { shellSpans, type Span } from './shellSplit.js';

/** A finished word (or `-t` and its time) and what it is drawn as: a pill, or a key's box whose text starts at `said`. */
export type Mark = { from: number; to: number } & ({ pill: Pill; of?: string } | { frame: Pick<Frame, 'name' | 'required'>; said: number });

/** Lengths, clocks and dates in the forms the CLI reads; one it reads otherwise (`25`, `noon`) stays text. */
const LENGTH = /^[+-]?(\d+(\.\d+)?(s|secs?|seconds?|m|mins?|minutes?|h|hrs?|hours?|d|days?))+$/;
const CLOCK = /^([01]?\d|2[0-3]):?[0-5]\d(:[0-5]\d)?$/;
const DATE = /^\d{4}-\d\d-\d\d$/;

/**
 * The marks of `line`, in its order: each word with a space after it that the
 * input bar has a pill or a key's box for, but the one the caret is in or just after.
 */
export function marksOf(line: string, caret: number, fields: FieldButton[], takes: Takes | undefined): Mark[] {
	const [verb, ...rest] = shellSpans(line).tokens;
	if (!takes || !verb) return [];
	const valued = valuedFlags(takes);
	const marks: Mark[] = [];
	const pill = (kind: string, { from, to }: { from: number; to: number }, text: string, color?: string, of?: string) =>
		marks.push({ from, to, pill: { id: `typed-${from}`, kind, text, color }, of });

	const bare: Span[] = [];
	const named: Span[] = [];
	rest.forEach((t, i) => {
		const flag = rest[i - 1];
		if (valued.includes(flag?.text)) {
			const reads = /^(-t|--time)$/.test(flag.text) ? CLOCK.test(t.text) || (/^[+-]/.test(t.text) && LENGTH.test(t.text)) : /^(-d|--date)$/.test(flag.text) && DATE.test(t.text);
			if (takes.time && reads) pill('time', { from: flag.from, to: t.to }, `${flag.text} ${t.text}`);
		} else if (t.text.startsWith('-')) {
			if (takes.time && /^-(D|y+)$/.test(t.text)) pill(t.text === '-D' ? 'allday' : 'time', t, t.text);
		} else (keyed(t.text) ? named : bare).push(t);
	});

	const slot = takes.field || Infinity;
	const field = bare[slot - 1];
	const button = fields.find((b) => b.field === field?.text);
	if (button) pill('field', field, button.field, button.color);
	const frames = framesOf(line, fields, valued) ?? [];
	for (const f of frames) if (f.from !== undefined && !named.some((t) => t.from === f.from)) marks.push({ from: f.from, to: f.to!, frame: f, said: f.from });
	for (const t of named) {
		const name = t.text.slice(0, t.text.indexOf('='));
		if (name === 'dur' && LENGTH.test(t.text.slice(4))) pill('dur', t, button?.keys.length ? t.text : t.text.slice(4));
		else marks.push({ from: t.from, to: t.to, frame: frames.find((f) => f.name === name) ?? { name, required: false }, said: line.indexOf('=', t.from) + 1 });
	}
	if (button && pendingCommand(verb.text)) {
		const free = bare.slice(slot).filter((t) => !marks.some((m) => m.from === t.from));
		if (free[0]?.text.split(',').every((s) => Object.hasOwn(button.stateColors, s))) {
			const state = free.shift()!;
			pill('state', state, line.slice(state.from, state.to), button.stateColors[state.text.split(',')[0]], button.field);
		} else if (pendingCommand(verb.text) === 'change') free.length = 0;
		if (free[0] && LENGTH.test(free[0].text)) pill('dur', free[0], free[0].text);
	}
	return marks.filter((m) => m.to < line.length && !(m.from < caret && caret <= m.to)).sort((a, b) => a.from - b.from);
}

/** Never synced: how this device's screen draws its line. */
const KEY = 'datum.cli.wordPills.v1';

function kept(): boolean {
	try {
		return localStorage.getItem(KEY) !== 'off';
	} catch {
		// Blocked, or absent (outside a browser): on, as it comes.
		return true;
	}
}

/** Whether the CLI tab draws them: its own switch and Settings' are this one store. */
export const wordPills = writable(kept());
wordPills.subscribe((on) => {
	try {
		if (on) localStorage.removeItem(KEY);
		else localStorage.setItem(KEY, 'off');
	} catch {
		// Unremembered is not unusable: it lasts the visit.
	}
});
