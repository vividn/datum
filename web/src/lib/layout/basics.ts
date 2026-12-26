// A field's basics, edited from its page's header (da_b6sqpx7k, FieldBasics.svelte), and its rename.
//
// vividn, 2026-12-16: «saves should happen automatically, most people these days expect their changes to
// persist», and 2026-12-22 (da_xf1obsvv): «I think it would be better to wait until leaving the page (either with back
// or by changing tabs, or closing the app) to save». So an edit is HELD, the latest `setup F` of all that changed
// replacing the one before, and written once, when the page is left (`saveOnLeaving`) or the app hidden or closed.
// Held, it is in localStorage too, one entry a field, so a reload or a closed tab that cut the write short runs it at
// the next load (`recover`), and one the CLI refused stays for its form to show again (`heldEdit`, da_vcv7l0p4).

import { getContext, onDestroy } from 'svelte';
import type { Readable } from 'svelte/store';
import { stripAnsi } from '#lib/ansi.ts';
import { renameFieldArgv } from '#lib/calls.ts';
import { ask, choose } from '#lib/confirm.ts';
import { currentDb } from '#lib/database.ts';
import { run } from '#lib/run.ts';
import type { Save } from '#lib/track.ts';
import { HELD_EDIT as KEY } from './draft.js';
import { press, renamed } from './engine.js';


/** `edit` is what the form it came from draws it again by; `wrote` runs once it is written, in this load alone. */
type Held = Omit<Save, 'edit'> & { db: string; edit?: Save['edit'] };
/** Each field's edits not yet run. */
const held = new Map<string, Held>();

/** What localStorage has: one a field and database, `argv[1]` its field. A lone object is an older version's. */
function kept(): Held[] {
	try {
		return [JSON.parse(localStorage.getItem(KEY) ?? '[]')].flat();
	} catch {
		return [];
	}
}

const isOf = (field: string) => (h: Held) => h.db === currentDb() && h.argv[1] === field;

/** `field`'s edits not written yet, a refused one among them: what its form lays over the spec it reads. */
export const heldEdit = (field: string) => kept().find(isOf(field));

function keep(field: string, h: Held | null): void {
	const all = [...kept().filter((k) => !isOf(field)(k)), ...(h ? [h] : [])];
	try {
		if (all.length) localStorage.setItem(KEY, JSON.stringify(all));
		else localStorage.removeItem(KEY);
	} catch {
		// Refused: the write still runs when the edits are left.
	}
}

/** Hold `save`, the whole of `field`'s edits so far, in place of what was held of it; null drops it (the edits undone by hand). */
export function hold(field: string, save: Save | null): void {
	const h = save && { db: currentDb(), ...save };
	if (h) {
		held.set(field, h);
		// An edit since a rename: the last change is the edit's, no longer the rename's (da_oygk2b8e).
		renamed.set(null);
	} else held.delete(field);
	// An older version's entry has no `edit`, so its form opened without it: that is no undoing.
	if (h || heldEdit(field)?.edit) keep(field, h);
}

/** Write what is held, ONE command a field: what leaving does. */
export async function flush(): Promise<void> {
	const all = [...held];
	held.clear();
	for (const [field, h] of all) {
		// Kept on a refusal: its form shows it again, and the next load says so again, rather than lose it.
		if ((await press(h.argv)).code !== 0) continue;
		h.wrote?.();
		// Unless it was held again meanwhile.
		if (JSON.stringify(heldEdit(field)?.argv) === JSON.stringify(h.argv)) keep(field, null);
	}
}

/** Write what is held when the component it is called in goes, or its tab is no longer the one in front. */
export function saveOnLeaving(): void {
	onDestroy(() => void flush());
	const shown = getContext<Readable<boolean> | undefined>('tab-shown');
	if (shown) onDestroy(shown.subscribe((up) => void (up || flush())));
}

/** What a load before this one held and never wrote: written now, in its own database. */
export function recover(): void {
	for (const h of kept()) if (h.db === currentDb() && !held.has(h.argv[1])) held.set(h.argv[1], h);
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
	if ((await press(renameFieldArgv(old, to, false, merge))).code !== 0) return null;
	// A refused edit goes with its field; merged, the field is gone.
	const h = heldEdit(old);
	keep(old, null);
	if (h && !merge) keep(to, { ...h, argv: h.argv.with(1, to) });
	return to;
}
