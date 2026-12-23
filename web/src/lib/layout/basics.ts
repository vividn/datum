// A field's basics, edited from its page's header (da_b6sqpx7k, FieldBasics.svelte), and its rename.
//
// vividn, 2026-12-16: «saves should happen automatically, most people these days expect their changes to
// persist», and «nudging the y position 3 times in a row shouldn't be 3 separate entries, but rather get saved
// when you navigate away from the page or after a timeout or something». So an edit is HELD, the latest whole
// `setup F --from-json` replacing the one before, and written once: after QUIET of no edit, or when the view is
// left. Held, it is in localStorage too, so a reload or a closed tab that cut the write short runs it at the
// next load (`recover`).

import { stripAnsi } from '#lib/ansi.ts';
import { renameFieldArgv } from '#lib/calls.ts';
import { ask, choose } from '#lib/confirm.ts';
import { currentDb } from '#lib/database.ts';
import { run } from '#lib/run.ts';
import { press, renamed } from './engine.js';

/** How long the edits go quiet before they are written. */
export const QUIET = 3000;
const KEY = 'datum-field-basics';

/** `wrote` runs once it is written, in this load alone. */
type Held = { db: string; argv: string[]; wrote?: () => void };
let held: Held | null = null;
let timer: ReturnType<typeof setTimeout> | undefined;

function keep(h: Held | null): void {
	try {
		if (h) localStorage.setItem(KEY, JSON.stringify(h));
		else localStorage.removeItem(KEY);
	} catch {
		// Refused: the write still runs when the edits go quiet or are left.
	}
}

/** Hold `argv`, the whole of the edits so far, in place of what was held; null drops it (the edits undone by hand). */
export function hold(argv: string[] | null, wrote?: () => void): void {
	clearTimeout(timer);
	held = argv && { db: currentDb(), argv, wrote };
	// An edit since a rename: the last change is the edit's, no longer the rename's (da_oygk2b8e).
	if (held) renamed.set(null);
	keep(held);
	if (held) timer = setTimeout(() => void flush(), QUIET);
}

/** Write what is held, as ONE command: what leaving does. */
export async function flush(): Promise<void> {
	clearTimeout(timer);
	const h = held;
	held = null;
	if (!h) return;
	const result = await press(h.argv);
	if (result.code === 0) h.wrote?.();
	// Kept on a refusal too, unless it was held again meanwhile: the next load says so again rather than lose it.
	if (result.code === 0 && !held) keep(null);
}

/** What a load before this one held and never wrote: written now, in its own database. */
export function recover(): void {
	try {
		const h: Held | null = JSON.parse(localStorage.getItem(KEY) ?? 'null');
		if (h?.db === currentDb() && !held) held = h;
	} catch {
		return;
	}
	void flush();
}

// Best-effort: the browser need not let a write started as the page goes finish. What is held stays in
// localStorage until a write of it succeeds, and that is what keeps it (`recover`).
if (typeof document !== 'undefined') {
	addEventListener('pagehide', () => void flush());
	document.addEventListener('visibilitychange', () => document.hidden && void flush());
}

/**
 * `old` renamed (da-qimwi): asked for the new name, `rename OLD NEW --dry-run`'s counts shown before it runs, a
 * refusal asking again saying why, and a name that exists offering the merge with its dry run (da-icna7).
 * The edits held are written just before the rename. The new name, or null for none.
 */
export async function renameField(old: string): Promise<string | null> {
	let [to, said, merge]: [string | null, string, boolean] = [old, `rename ${old} to:`, false];
	for (;;) {
		to = await ask(said, 'rename', to ?? old);
		if (to === null || to === old) return null;
		const dry = await run(renameFieldArgv(old, to, true));
		if (dry.code === 0) {
			if ((await choose(dry.stdout.trim(), ['rename'], 'cancel', 'run')) === null) return null;
			break;
		}
		// Refused as it stands and not as a merge: the name exists. Refused either way, the name is what is wrong.
		const merging = await run(renameFieldArgv(old, to, true, true));
		if (merging.code === 0) {
			const offer = `${to} already exists. Merge ${old} into it?\n\n${stripAnsi(merging.stdout).trim()}`;
			if ((await choose(offer, ['merge'], 'cancel', 'run')) === null) return null;
			merge = true;
			break;
		}
		said = `${stripAnsi(merging.stderr).trim()} — rename ${old} to:`;
	}
	await flush();
	return (await press(renameFieldArgv(old, to, false, merge))).code === 0 ? to : null;
}
