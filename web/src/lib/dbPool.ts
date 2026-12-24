// The databases the brand offers (da_mrpfl0fl): the pool as last read, and whether the bar shows them in place of its
// tabs. One store each, since the brand that opens the picker (#lib/Brand.svelte, the bar's and Home's) and the bar
// that draws it (#lib/layout/DbPicker.svelte) are apart.

import { writable } from 'svelte/store';
import { listDatabases } from '#lib/databases.ts';
import { run } from '#lib/run.ts';
import { currentDb } from '#lib/database.ts';
import { dbIconArgv } from '#lib/calls.ts';

/** Every database file this device has, `_internal` among them (the picker's rule leaves it out). */
export const pool = writable<string[]>([]);

/** Read again: as the brand is pointed at or focused, just before it can be pressed, and as the picker opens. */
export const refreshPool = async (): Promise<void> => pool.set(await listDatabases());

/** Whether the bar's places hold the databases instead of the tabs. */
export const picking = writable(false);

/**
 * Each database's icon (da_2gz885lm), by name: its `db config icon`, a setting that syncs with it, as this device last
 * read it. Only the open database is read (opening another may migrate it, da-14x46), each time the picker opens and
 * after a pick, so a change from another device shows once the picker opens on that database here. Absent, the default.
 */
const KEY = 'datum-db-icons';
const stored = (): Record<string, string> => {
	try {
		return JSON.parse(localStorage.getItem(KEY) ?? '{}');
	} catch {
		return {};
	}
};
export const icons = writable<Record<string, string>>(stored());
icons.subscribe((all) => {
	try {
		localStorage.setItem(KEY, JSON.stringify(all));
	} catch {
		// Storage refused: the icons hold for this page alone.
	}
});
// Another tab's change is this one's, or this one's next would write back an icon that tab dropped.
if (typeof window !== 'undefined') window.addEventListener('storage', (e) => e.key === KEY && icons.set(stored()));

/** `dbs`' icons dropped: the databases cleared from this device (`forgetAll`, #lib/db.ts). */
export const forgetIcons = (dbs: string[]): void =>
	icons.set(Object.fromEntries(Object.entries(stored()).filter(([db]) => !dbs.includes(db))));

/**
 * Read the open database's icon, or set it to `icon` first, and keep it. A name this page cannot draw is kept as
 * read, and drawn as the default: a newer page may draw it.
 */
export async function readIcon(icon?: string): Promise<void> {
	const db = currentDb();
	const r = await run(dbIconArgv(icon));
	if (r.code !== 0) return;
	const got = /^icon (\S+)$/.exec(r.stdout.trim())?.[1];
	icons.update(({ [db]: _, ...rest }) => (got ? { ...rest, [db]: got } : rest));
}
