// What the output's tab says about a command (da_u6ng35af). vividn,
// 2026-12-14: «ACTION <time> <field> [state] … for multi action stuff, split
// with commas … if during a multi create, all fields all have the same occur
// time, then just show the occur time once». So an action or a time every
// document shares is said once, in front; the rest is one part a document.
// A failure goes first (da-k5kwu: «FAILED or ERROR! … should take precedence»).
// Each part's `what` is the output's own runs for the field and state (`infoParts`, da_g2yamyya).

import type { InfoSegment } from './echo.js';

export interface Word {
	text: string;
	color?: string;
	time?: string;
	what: InfoSegment[];
}

export interface Part {
	action?: Word;
	time?: string;
	what: InfoSegment[];
}

export type Said = { failed: true } | { failed: false; action?: Word; time?: string; parts: Part[] };

export function tabWord(words: Word[], failed: boolean): Said {
	const bad = (w: Word) => w.text === 'FAILED' || w.text === 'ERROR!';
	if (failed && !words.some(bad)) return { failed: true };
	const docs = [...words.filter(bad), ...words.filter((w) => !bad(w))];
	const action = docs.every((w) => w.text === docs[0].text) ? docs[0] : undefined;
	// A shared time follows the shared action, or the first action where they differ.
	const shared = docs.every((w) => w.time === docs[0].time);
	return {
		failed: false,
		action,
		time: shared && action ? docs[0].time : undefined,
		parts: docs.map((w, i) => ({
			action: action ? undefined : w,
			time: !shared || (!action && !i) ? w.time : undefined,
			what: w.what
		}))
	};
}
