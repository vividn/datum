// This page's database only reads (da_q4pvbwkd): its copy is a sync reader
// (da-9yvb6), which receives and writes nothing. A widget offering commands
// for what is selected offers no write action unless it is `false` (vividn,
// 2026-12-15: «not appear at all in read only mode»): `null` is not read yet.

import { browser } from '$app/env';
import { writable } from 'svelte/store';
import { syncStatusArgv } from './calls.js';
import { currentDb } from './database.js';
import { run } from './run.js';

export const readOnly = writable<boolean | null>(null);

/** The database last asked about, and the answer is its or on its way. */
let asked: string | null = null;

/**
 * Read it for the page's database, on the first widget that needs it:
 * `sync status`, whose `this.reader` it is. Once a database, as the page
 * may move to another in the tab; a failed read is asked again next time.
 */
export function knowReadOnly(): void {
	const db = currentDb();
	if (asked === db || !browser) return;
	asked = db;
	readOnly.set(null);
	void run(syncStatusArgv()).then((r) => {
		if (asked !== db) return;
		try {
			if (r.code !== 0) throw new Error(r.stderr);
			readOnly.set(!!JSON.parse(r.stdout)?.this?.reader);
		} catch {
			asked = null;
		}
	});
}
