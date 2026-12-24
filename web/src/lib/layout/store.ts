// Saved layouts: datum entries in the `_internal` database (da-wpgy) — and
// the ones a KIT shipped, in the data database beside them (da-gg0v).
//
// vividn, 2026-09-10: "there should some sort of internal database, but it can
// still use datum's format directly rather than having special tables" — so
// a layout is an ordinary entry of field `layout` in a second datum database,
// slug `layout:<name>`, the whole `Layout` as its data, and it syncs the way
// any database does. Saving in place is `update`, which leaves the old tree
// in the entry's history; restoring an older one is `revert`. Everything goes
// through `run(argv)`, and what comes back is read from the CLI's own JSON.
//
// TWO STORES, ONE NAME SPACE (da-gg0v). vividn, 2026-09-15 18:53: "layouts
// have to go inside the db proper, not the _internal db, yes? I guess there
// could be layouts in both; some layouts might be db specific." So there
// are: `_internal` holds the person's own, and the DATA database holds
// whatever a kit installed there (`crates/datum-core/src/db/kit_layout.rs`
// writes exactly the rows this file reads). A kit layout is db-specific by
// construction and reaches every device of that database, because the data
// syncs. A save of a kit layout's name is the person's own copy, and it
// shadows the kit's.
//
// WHERE A SAVE GOES is the layout's «Synchronize changes to this layout»
// alone (da_lir27l76; vividn, 2026-12-14: «this setting alone determines if
// changes are synchronized»): off, `_internal`, which no chain carries; on,
// the data database, a row with no `kit_id`, which its chain does. A name
// `_internal` holds is off, so turning it off there shadows the synced row
// on this device alone; one only the data database holds as the person's
// is on.
//
// The kit half is CACHED rather than read on demand, because `shippedTree`
// (shell.ts, the reset's target) has to answer synchronously while a menu
// is being built. `refreshKits` is what fills it: at boot, when
// another tab writes to the data db, and whenever the chooser is opened —
// so a kit installed at the prompt is offered without a reload. It fills
// the kits' WIDGETS beside their layouts (da-gh37k), read from each kit's
// own `kit:<name>` entry in the same database, so a database offers the
// widgets of the kits installed in it, and no other's.

import {
	deleteLayoutArgv,
	kitsArgv,
	layoutHistoryArgv,
	layoutsArgv,
	layoutRevertArgv,
	newLayoutArgv,
	updateLayoutArgv
} from '../calls.js';
import { cliError, run, type RunResult } from '../run.js';
import type { Layout } from './types.js';

/**
 * Where a layout came from: the app's own (`defaults.ts`), a kit that
 * installed it into this database, or this person's save. A save shadows
 * either of the other two under the same name.
 */
export type LayoutSource = 'builtin' | 'user' | `kit:${string}`;

/** A saved layout as the chooser lists it. */
export interface LayoutListing {
	name: string;
	designedFor?: Layout['designedFor'];
	/** Its root tab's icon, if it chose one: what More draws it with. */
	icon?: string;
	savedAt: string;
	source: LayoutSource;
}

const slug = (name: string) => `layout:${name}`;

/** Where a person's layout is kept: `--db _internal`, or the data database (none). */
type Home = string[];
const LOCAL: Home = ['--db', '_internal'];
const SYNCED: Home = [];

/** `datum --db _internal <argv>`; its stdout, or a rejection with its stderr. */
function datum(...argv: string[]): Promise<string> {
	return stdoutOf([...LOCAL, ...argv]);
}

/** `pane`: queued behind what a person asks, and held while the page is hidden, as a pane's refresh is. */
async function stdoutOf(argv: string[], pane = false): Promise<string> {
	const result = await run(argv, undefined, undefined, undefined, undefined, undefined, pane);
	if (result.code !== 0) throw cliError(result.stderr, `datum ${argv[0]} exited ${result.code}`);
	return result.stdout;
}

/** One row of `tail layout --json`. */
export interface LayoutRow {
	hid: string;
	slug: string;
	/** A kit's layout carries its kit (da-o2wm8). */
	data: Layout & { kit_id?: string };
	modify_time: string;
}

/** One version of `history --json`: an op of the entry's, and when it was made. */
export interface LayoutVersion {
	version: number;
	time: string;
}

/**
 * Every saved layout's entry: `tail --json` on the field, newest first.
 *
 * The first save of a layout also writes the TRACK document that declares
 * the `layout` field (da-c8mh). That row carries no data, and it is not a
 * layout — a saved one always has a name.
 */
async function rows(home: Home = LOCAL, pane = false): Promise<LayoutRow[]> {
	const listed = (JSON.parse(await stdoutOf([...home, ...layoutsArgv()], pane)) as { rows: LayoutRow[] }).rows;
	return listed.filter((r) => r.data?.name !== undefined && (home === LOCAL || r.data.kit_id === undefined));
}

/**
 * The person's synced layouts: the data database's rows no kit installed. A database not made yet holds none;
 * any other failure to read it is one only where `lenient`, for a listing: where the answer decides where a
 * write goes, a failed read would send a synced layout's save to this device for good, so it fails the write.
 */
const syncedRows = (lenient = false, pane = false): Promise<LayoutRow[]> =>
	rows(SYNCED, pane).catch((e: Error) => {
		if (lenient || /no database at/.test(e.message)) return [];
		throw e;
	});

/** Where `name`'s save is, or goes, and its row: the data database only where it alone holds the person's. */
async function found(name: string): Promise<{ home: Home; row?: LayoutRow }> {
	const local = (await rows()).find((r) => r.slug === slug(name));
	if (local) return { home: LOCAL, row: local };
	const row = (await syncedRows()).find((r) => r.slug === slug(name));
	return row ? { home: SYNCED, row } : { home: LOCAL };
}
const homeOf = async (name: string): Promise<Home> => (await found(name)).home;

/** Whether changes to `name` synchronize: its save is in the data database. */
export const synced = async (name: string): Promise<boolean> => (await homeOf(name)) === SYNCED;

/** A row's data as a `Layout` — the two stores hold the same shape. */
const layoutOf = ({ data: d }: LayoutRow): Layout => ({
	version: d.version,
	name: d.name,
	root: d.root,
	...(d.designedFor ? { designedFor: d.designedFor } : {})
});

// ---- the kit half (da-gg0v) -------------------------------------------

/** What a kit shipped, by name; filled by `refreshKits`. */
let kits = new Map<string, { layout: Layout; kit: string }>();

/** A kit's `[[widget]]` (`crates/datum-core/src/kit.rs`, `WidgetEntry`). */
export interface KitWidget {
	name: string;
	title?: string;
	/** Run with `--json` on every epoch: its rows are what the widget draws. */
	command: string;
	/** Run on a tap of a row, each `{column}` its value. */
	row_action?: string;
}

/** One row of `tail kit --json`: a kit's `[kit]` table, and its widgets. */
export interface KitRow {
	data: { name: string; kit_id: string; widgets?: KitWidget[] } | null;
}

/** The widgets the kits installed in this database ship, by `kit/name`. */
let widgets = new Map<string, KitWidget & { kit: string }>();

/** Every kit widget this database offers. Synchronous. */
export const kitWidgets = (): (KitWidget & { kit: string })[] => [...widgets.values()];

/** Kit `kit`'s widget `name`, if it is installed here. Synchronous. */
export const kitWidget = (kit: string, name: string): KitWidget | null => widgets.get(`${kit}/${name}`) ?? null;

/** The layout kit `name` shipped into this database, if any. Synchronous. */
export const kitLayout = (name: string): Layout | null => kits.get(name)?.layout ?? null;

/** Which kit shipped `name`, if one did. */
export const kitOf = (name: string): string | null => kits.get(name)?.kit ?? null;

/**
 * Re-read the data database's `layout` entries into the cache.
 *
 * Only rows carrying a `kit_id` — a `layout` entry without one was written
 * by something other than an install, and is not a layout this app shipped
 * anyone. A database that cannot be read (a fresh profile, a failed
 * process) leaves the cache as it was rather than emptying it.
 */
export async function refreshKits(pane = false): Promise<void> {
	// Each read on its own: one that fails leaves its half as it was.
	const rowsOf = (argv: string[]) =>
		stdoutOf(argv, pane)
			.then((out) => JSON.parse(out).rows)
			.catch(() => null);
	const [listed, kitRows] = (await Promise.all([rowsOf(layoutsArgv()), rowsOf(kitsArgv())])) as [LayoutRow[] | null, KitRow[] | null];
	if (kitRows)
		widgets = new Map(
			kitRows.flatMap(({ data: d }) => (d ? (d.widgets ?? []).map((w) => [`${d.kit_id}/${w.name}`, { ...w, kit: d.kit_id }]) : []))
		);
	if (!listed) return;
	const next = new Map<string, { layout: Layout; kit: string }>();
	for (const row of listed) {
		// `row.data` may be NULL: a field's first log writes the TRACK
		// document that declares it beside the entry (da-c8mh), and that
		// row carries no data. Nothing wrote a `layout` row into a data
		// database until `installKitLayout` did (da-o2wm8), so this list
		// had never held one and the dereference had never been reached.
		const kit = row.data?.kit_id;
		if (typeof kit !== 'string' || !row.data?.name) continue;
		if (!next.has(row.data.name)) next.set(row.data.name, { layout: layoutOf(row), kit });
	}
	kits = next;
}

/**
 * Install `layout` into the DATA database as `kit`'s (da-o2wm8).
 *
 * The same row `crates/datum-core/src/db/kit_layout.rs` writes — field
 * `layout`, slug `layout:<name>`, the tree in its data and a `kit_id`
 * naming the kit — because `refreshKits` above reads exactly that
 * and a kit layout is how a DATABASE carries a layout of its own. It is
 * how the app ships the DEBUG database its debug layout without there
 * being a kit file to install.
 *
 * Throws `cliError` when the command fails, whatever the reason; one is
 * the slug being taken, the install path's own conflict policy: an entry
 * already under the name is left alone, kit's or person's. `replace` is
 * the one exception — a new version of a kit row the caller has just read
 * as its own kit's (`kitLayout`).
 *
 * `through` runs the command: `run` by default, and the caller's own
 * where the write must run otherwise — the shell's `settingUpQuietly`,
 * which keeps the app's setup off the undo stack (`DATUM_NOT_UNDOABLE`).
 */
export async function installKitLayout(
	layout: Layout,
	kit: string,
	replace = false,
	through: (argv: string[]) => Promise<RunResult> = run
): Promise<void> {
	const argv = replace ? updateLayoutArgv(layout, kit) : newLayoutArgv(layout, kit);
	const result = await through(argv);
	if (result.code !== 0) throw cliError(result.stderr, `datum ${argv[0]} exited ${result.code}`);
}

async function row(name: string): Promise<LayoutRow> {
	const { row } = await found(name);
	if (!row) throw new Error(`no saved layout named ${name}`);
	return row;
}

/**
 * Every layout either store holds, the person's own first.
 *
 * One name space across the two: a name present in both is the USER's, as
 * a save shadows a kit's layout everywhere else. The kit's is still
 * reachable — `shippedTree` is what a reset goes back to — it is simply
 * not listed twice.
 */
export async function listLayouts(pane = false): Promise<LayoutListing[]> {
	const local = await rows(LOCAL, pane);
	const held = new Set(local.map((r) => r.slug));
	const own = [...local, ...(await syncedRows(true, pane)).filter((r) => !held.has(r.slug))];
	const mine: LayoutListing[] = own.map(({ data, modify_time }) => ({
		name: data.name,
		...(data.designedFor ? { designedFor: data.designedFor } : {}),
		...(data.root?.icon ? { icon: data.root.icon } : {}),
		savedAt: modify_time,
		source: 'user' as const
	}));
	const taken = new Set(mine.map((l) => l.name));
	const shipped: LayoutListing[] = [...kits].flatMap(([name, { layout, kit }]) =>
		taken.has(name)
			? []
			: [
					{
						name,
						...(layout.designedFor ? { designedFor: layout.designedFor } : {}),
						...(layout.root.icon ? { icon: layout.root.icon } : {}),
						savedAt: '',
						source: `kit:${kit}` as const
					}
				]
	);
	return [...mine, ...shipped];
}

/** The saved tree, as the last save (or restore) left it. */
export async function loadLayout(name: string): Promise<Layout> {
	return layoutOf(await row(name));
}

/** A layout under a name no entry has yet, where `home` keeps it. Rejects if the name is taken. */
function create(layout: Layout, home: Home = LOCAL): Promise<string> {
	return stdoutOf([...home, ...newLayoutArgv(layout)]);
}

/** Save in place — a new version of the entry — or create it if absent, where its switch keeps it. */
export async function saveLayout(layout: Layout, home?: Home): Promise<void> {
	const at = home ?? (await homeOf(layout.name));
	const updated = await run([...at, ...updateLayoutArgv(layout)]);
	if (updated.code === 0) return;
	await create(layout, at).catch((e: Error) => {
		throw new Error(`${cliError(updated.stderr).message}\n${e.message}`);
	});
}

/**
 * Turn «Synchronize changes to this layout» on or off, `tree` the layout as saved (da_lir27l76). On, its
 * local saves are written into the data database oldest first, each a version there, so ← still reaches
 * them, then `tree`, and this device's local save goes; off, it is saved locally, where it shadows the
 * synced row, which stays as the other devices have it.
 */
export async function setSynced(tree: Layout, on: boolean): Promise<void> {
	if (!on) return saveLayout(tree, LOCAL);
	const local = (await rows()).find((r) => r.slug === slug(tree.name));
	const trail = local ? await versionsIn(LOCAL, tree.name) : [];
	for (const { version } of trail.reverse()) await saveLayout(await versionIn(LOCAL, tree.name, version), SYNCED);
	// The synced rows first, then the local one goes: a failure between leaves both, the switch off, and loses nothing.
	await saveLayout(tree, SYNCED);
	if (local) await datum(...deleteLayoutArgv(local.hid));
}

/** A new layout under `newName`, leaving the original as it was; it keeps the original's switch. */
export async function saveAs(layout: Layout, newName: string): Promise<Layout> {
	const copy = { ...layout, name: newName };
	await create(copy, await homeOf(layout.name));
	return copy;
}

async function versionsIn(home: Home, name: string): Promise<{ version: number; modifyTime: string }[]> {
	const trail = JSON.parse(await stdoutOf([...home, ...layoutHistoryArgv(name)])) as LayoutVersion[];
	return trail.map((v) => ({
		version: v.version,
		modifyTime: v.time
	}));
}

const versionIn = async (home: Home, name: string, version: number): Promise<Layout> =>
	({ ...layoutOf(JSON.parse(await stdoutOf([...home, ...layoutHistoryArgv(name), '--version', String(version)]))), name });

/** The entry's versions, newest first, as `history --json` lists them. */
export const versions = async (name: string) => versionsIn(await homeOf(name), name);

/** The tree `version` of the save held, read and written nowhere: modify mode's version selector. */
export const loadVersion = async (name: string, version: number): Promise<Layout> => versionIn(await homeOf(name), name, version);

/**
 * Back to `version`, or — without one — undo the last change, which after a
 * restore is the way forward again. Either way it is a new version, so
 * nothing is lost by restoring. Resolves with the tree now saved.
 */
export async function restore(name: string, version?: number): Promise<Layout> {
	await stdoutOf([...(await homeOf(name)), ...layoutRevertArgv(name, version)]);
	return loadLayout(name);
}

/** By hid, since `del` splits its argument at commas and a name may have one. */
export async function deleteLayout(name: string): Promise<void> {
	const { home, row } = await found(name);
	if (!row) throw new Error(`no saved layout named ${name}`);
	await stdoutOf([...home, ...deleteLayoutArgv(row.hid)]);
}
