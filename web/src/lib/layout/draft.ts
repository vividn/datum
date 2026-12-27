// The unsaved draft, which layouts this device has open (da-wpgy, da-0a5o),
// and which device it is (da-lsjs9).
//
// All per device, never synced — vividn: "Different devices will want
// different layouts", and of the draft "I lean per device". So they live in
// `localStorage`, one draft per layout name plus one list of open tabs,
// under versioned keys. Every access is guarded: a browser that refuses
// storage gets no draft and the saved layout, never an error.
//
// The per-name LOCK that lived here went with layout mode (da-vvcxc); a
// `datum.layout.locked.v1.*` key an older version wrote is read by nothing.

import { DEFAULT_DB } from '#lib/database.ts';
import type { LayoutListing } from './store.js';
import type { Layout } from './types.js';

/** What every key here begins with. */
const PREFIX = 'datum.layout.';
const DRAFT = `${PREFIX}draft.v1.`;
const ROOT = `${PREFIX}root.v1`;

function get(key: string): string | null {
	try {
		return localStorage.getItem(key);
	} catch {
		return null;
	}
}

/**
 * The panes' copies from the last visit (`Stale.svelte`, da-bhudz): ONE key
 * for every database, so the cache is bounded once, and the first thing to
 * go when the reader's own state needs the room.
 */
export const STALE = 'datum.stale.v1';

/** The fields bar as it last stood (`lastBar` in engine.ts, da-ch6oc): a copy too, and goes with them. */
export const FIELDS = 'datum.fields.v1';

/** The fields' edits not yet written, a list (basics.ts): the next load runs them. */
export const HELD_EDIT = 'datum-field-basics';

/**
 * What `dbs` left under the keys above, each one database's and naming it, and their held saves, gone: the
 * databases cleared from this device (`forgetAll`, #lib/db.ts). Their tabs and layouts stay, this device's own.
 */
export function forgetCopies(dbs: string[]): void {
	for (const key of [STALE, FIELDS, HELD_EDIT]) {
		try {
			const all = [JSON.parse(get(key) ?? 'null')].flat();
			const left = all.filter((c) => !dbs.includes(c?.db));
			if (left.length < all.length) set(key, left.length ? JSON.stringify(left) : null);
		} catch {
			// Unreadable, so nobody's: its reader passes over it too.
		}
	}
	for (const db of dbs) set(SAVES + db, null);
}

function set(key: string, value: string | null): void {
	for (const retry of [false, true]) {
		try {
			if (value === null) localStorage.removeItem(key);
			else localStorage.setItem(key, value);
			return;
		} catch {
			// Full, perhaps of the cache: drop it and try once more. Refused
			// outright: the draft is simply not kept.
			if (retry) return;
			try {
				localStorage.removeItem(STALE);
				localStorage.removeItem(FIELDS);
			} catch {
				return;
			}
		}
	}
}

export function loadDraft(name: string): Layout | null {
	try {
		return JSON.parse(get(DRAFT + name) ?? 'null');
	} catch {
		return null;
	}
}

export const saveDraft = (layout: Layout) => set(DRAFT + layout.name, JSON.stringify(layout));
export const clearDraft = (name: string) => set(DRAFT + name, null);

/**
 * How many of datum's new defaults (`newDefaults`, defaults.ts) this device
 * started on or has been offered (da-cr0w2) — none, where it has never said.
 */
const DEFAULTS = `${PREFIX}defaults.v1`;
export const loadDefaults = (): number => Number(get(DEFAULTS)) || 0;
export const saveDefaults = (seen: number) => set(DEFAULTS, String(seen));

/**
 * The shipped tabs this device has been given (da-3eegv): written at a first
 * visit and at every new default, so a shipped tab not in it is new and one
 * in it that is not open was closed — null where nothing has written it.
 */
const GIVEN = `${PREFIX}given.v1`;
export function loadGiven(): string[] | null {
	try {
		const names = JSON.parse(get(GIVEN) ?? 'null');
		return Array.isArray(names) ? names.filter((n) => typeof n === 'string') : null;
	} catch {
		return null;
	}
}
export const saveGiven = (names: string[]) => set(GIVEN, JSON.stringify(names));

/**
 * Which of a shipped layout's two trees this device draws, `mobile` or
 * `desktop` (da-lsjs9) — null where it has not decided (`device`, shell.ts).
 */
const DEVICE = `${PREFIX}device.v1`;
export const loadDevice = (): string | null => get(DEVICE);
export const saveDevice = (device: string | null) => set(DEVICE, device);

/** Whether a swipe past an end of the tabs, or of the root bar's pages, goes round to the other (`wrapTabs`, shell.ts): off until this device says. */
const WRAP = `${PREFIX}wrap.v1`;
export const loadWrap = (): boolean => get(WRAP) === 'on';
export const saveWrap = (on: boolean) => set(WRAP, on ? 'on' : null);

/** The root bar as this device left it: the open layouts, and which is active. */
export interface RootState {
	names: string[];
	active: number;
	/** Which of `names` is the temporary tab, written only while it is in front (da_t8tn2xum). */
	temp?: string | null;
}

/**
 * One list per DATABASE (da-6cvrd): the tutorial's tabs are its own, and a
 * visit to it neither shows the reader's tabs nor leaves its own in
 * theirs. `datum` keeps the key every device already has. Nothing is keyed
 * under one (`${rootKey(db)}.x`), so a name with a dot collides with no other.
 */
const rootKey = (db: string) => (db === DEFAULT_DB ? ROOT : `${ROOT}.${db}`);

export function loadRoot(db: string): RootState | null {
	try {
		const state = JSON.parse(get(rootKey(db)) ?? 'null');
		if (!Array.isArray(state?.names) || !state.names.every((n: unknown) => typeof n === 'string')) return null;
		if (state.names.length === 0) return null;
		const active = Number.isInteger(state.active) ? state.active : 0;
		const front = Math.min(Math.max(0, active), state.names.length - 1);
		if (state.temp !== undefined) return { names: state.names, active: front, temp: typeof state.temp === 'string' ? state.temp : null };
		// Written before da_t8tn2xum: the first `placed` stood on the bar's pages, five where it does not say, then the
		// last place's. The rest were off the bar, where the chooser has them; the one in front is the temporary tab.
		const names = state.names.slice(0, (Number.isInteger(state.placed) ? state.placed : 5) + 1);
		if (front < names.length) return { names, active: front };
		return { names: [...names, state.names[front]], active: names.length, temp: state.names[front] };
	} catch {
		return null;
	}
}

export const saveRoot = (db: string, state: RootState) => set(rootKey(db), JSON.stringify(state));

/**
 * The PREVIEW in front as the page was left, which the app opens again, after a reload or a close
 * (da_1519fev6, vividn: «unless you're currently viewing the preview tab, in which case you should still
 * be looking at it when you reopen the app»): its name, and the layout a link seeded it from, none for a
 * place. Written only while one is in front, so one behind is gone with the page.
 */
export interface Front {
	name: string;
	from?: string;
}

const frontKey = (db: string) => `${PREFIX}preview.v1.${db}`;

export function loadFront(db: string): Front | null {
	try {
		const p = JSON.parse(get(frontKey(db)) ?? 'null');
		return typeof p?.name === 'string' && (p.from === undefined || typeof p.from === 'string') ? p : null;
	} catch {
		return null;
	}
}

export const saveFront = (db: string, front: Front | null): void => set(frontKey(db), front && JSON.stringify(front));

/**
 * The whole tree as this device last drew it on database `db` (da-bhudz):
 * what the page draws at once, before the CLI has answered anything — a
 * schema upgrade after a deploy can hold the first answer for a minute.
 * Per database, because a kit's layouts are the data db's.
 */
const SHELL = `${PREFIX}shell.v1.`;

export function loadShell(db: string): Layout | null {
	try {
		const tree = JSON.parse(get(SHELL + db) ?? 'null');
		return Array.isArray(tree?.root?.tabs) && tree.root.tabs.length ? tree : null;
	} catch {
		return null;
	}
}

export const saveShell = (db: string, layout: Layout) => set(SHELL + db, JSON.stringify(layout));

/** The saves and kits' layouts as last read on database `db` (`savesHeld`, chooser.ts): the chooser's before the CLI answers (da_txwrkvpt). */
const SAVES = `${PREFIX}saves.v1.`;

export function loadSaves(db: string): LayoutListing[] {
	try {
		const saves = JSON.parse(get(SAVES + db) ?? '[]');
		return Array.isArray(saves) ? saves : [];
	} catch {
		return [];
	}
}

export const saveSaves = (db: string, saves: LayoutListing[]) => set(SAVES + db, JSON.stringify(saves));

/** `from`'s tree, held saves and held field edits as `to`'s: the database renamed (da-rktt6). */
export function moveShell(from: string, to: string): void {
	for (const key of [SHELL, SAVES]) {
		set(key + to, get(key + from));
		set(key + from, null);
	}
	try {
		const edits = [JSON.parse(get(HELD_EDIT) ?? '[]')].flat();
		// Any already under `to` are of a database purged since: a rename onto one with data is refused.
		const left = edits.filter((h) => h?.db !== to).map((h) => (h?.db === from ? { ...h, db: to } : h));
		set(HELD_EDIT, left.length ? JSON.stringify(left) : null);
	} catch {
		// Unreadable, so nobody's.
	}
}

/**
 * JSON with every object's keys sorted, so key order is never a change;
 * `viewing` keeps each pane's open tab (`active`), which is otherwise left out.
 */
function canonical(value: unknown, viewing: boolean): string {
	return JSON.stringify(value, (_, v) =>
		v && typeof v === 'object' && !Array.isArray(v)
			? Object.fromEntries(
					Object.keys(v)
						.sort()
						.filter((k) => viewing || k !== 'active' || !Array.isArray(v.tabs))
						.map((k) => [k, v[k]])
				)
			: v
	);
}

/**
 * Whether the draft differs from the save — ids included: a new id is a
 * change. Which tab a pane has open is viewing, not an edit (da_gx4w2m32),
 * so it counts only under `viewing`: what a draft keeps for a reload.
 */
export const isModified = (draft: Layout, saved: Layout, viewing = false) =>
	canonical(draft, viewing) !== canonical(saved, viewing);
