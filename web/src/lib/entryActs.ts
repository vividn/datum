// The selected entries' commands: the tail's side buttons while an entry is
// selected (da_kxl8p21r), and a field's page's action buttons
// (da_8g2p3r0q). One list, so the two never say different things.

import { ICONS, MENU_ICONS } from './commands.js';
import { pressWithPills } from './layout/engine.js';
import { openRetime } from './layout/RetimeSheet.svelte';

export interface EntryAct {
	key: 'delete' | 'retime' | 'view' | 'update';
	/** Its mark, a 16×16 path. */
	icon: string;
	run: () => void;
}

/**
 * Each acts on every entry selected. A reader's copy is offered view alone,
 * and so is a copy not yet known to be none. `opens` opens the entry modal
 * (da_0ruluai2) on a tab.
 */
export function entryActs(selected: string[], readOnly: boolean | null, opens: (tab: 'view' | 'update') => void): EntryAct[] {
	const view: EntryAct = { key: 'view', icon: MENU_ICONS.read, run: () => opens('view') };
	if (readOnly !== false) return [view];
	return [
		{ key: 'delete', icon: ICONS.delete, run: () => void pressWithPills(['delete']) },
		{ key: 'retime', icon: ICONS.retime, run: () => openRetime(selected) },
		view,
		{ key: 'update', icon: MENU_ICONS.write, run: () => opens('update') }
	];
}
