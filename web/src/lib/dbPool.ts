// The databases the brand offers (da_mrpfl0fl): the pool as last read, and whether the bar shows them in place of its
// tabs. One store each, since the brand that opens the picker (#lib/Brand.svelte, the bar's and Home's) and the bar
// that draws it (#lib/layout/DbPicker.svelte) are apart.

import { writable } from 'svelte/store';
import { listDatabases } from '#lib/databases.ts';

/** Every database file this device has, `_internal` among them (the picker's rule leaves it out). */
export const pool = writable<string[]>([]);

/** Read again: as the brand is pointed at or focused, just before it can be pressed, and as the picker opens. */
export const refreshPool = async (): Promise<void> => pool.set(await listDatabases());

/** Whether the bar's places hold the databases instead of the tabs. */
export const picking = writable(false);
