// The selected entries' commands (da_q4pvbwkd): the tail's `⋯` lists them,
// and a field's page draws them as its action buttons while an entry is
// selected (da_8g2p3r0q). One list, so the two never say different things.

import { sectionsOf, type Pill } from './bar.js';
import { ICONS, MENU_ICONS } from './commands.js';
import { pressWithPills } from './layout/engine.js';
import { openRetime } from './layout/RetimeSheet.svelte';
import { shifts } from './selection.js';

export interface EntryAct {
	key: string;
	label: string;
	/** Its mark, as `ICONS` says one: a glyph, or a 16×16 path. */
	icon: string;
	run: () => void;
}

/**
 * Each is a press with the pills, so the hids and any time pill go in as they
 * would on the line. A reader's copy is offered view alone, and so is a copy
 * not yet known to be none. A shift pill (`-t -7`) moves the entry by that
 * much, as `retime -r`, so it says «by». `opens` opens the entry modal on a tab.
 */
export function entryActs(selected: string[], pills: Pill[], readOnly: boolean | null, opens: (tab: 'view' | 'edit') => void): EntryAct[] {
	const timePill = pills.find((p) => p.kind === 'time');
	const to = !timePill ? 'to now' : `${shifts(timePill) ? 'by' : 'to'} ${sectionsOf(timePill).map((s) => s.text).join(' ').replace(/^-t /, '')}`;
	const writes = readOnly === false;
	return [
		...(writes
			? [
					{ key: 'retime', label: `retime ${to}`, icon: ICONS.retime, run: () => void pressWithPills(['retime']) },
					// No time pill and one entry: the retime widget picks the time (da_q24weo8n).
					...(!timePill && selected.length === 1 ? [{ key: 'retime-to', label: 'retime to…', icon: ICONS.retime, run: () => openRetime(selected[0]) }] : []),
					{ key: 'delete', label: 'delete', icon: ICONS.delete, run: () => void pressWithPills(['delete']) }
				]
			: []),
		// The entry modal (da_0ruluai2): view, and its edit and history tabs.
		{ key: 'view', label: 'view', icon: MENU_ICONS.read, run: () => opens('view') },
		...(writes ? [{ key: 'edit', label: 'edit/history', icon: ICONS.history, run: () => opens('edit') }] : [])
	];
}
