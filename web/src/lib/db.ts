// The main thread's handle on the database worker.
//
// The CLI itself runs in #lib/db.worker.ts, because OPFS is reachable only
// from a dedicated worker (da-5iqw). This file is the client side of that:
// one command out, one process's outcome back, and the storage it ran on.

import type { CliResult, DbCommand, DbMessage, DbRequest, DbResponse, Stage, StorageKind } from './dbProtocol.js';
import { announceChange, announceMoved, forgetMoves, renamedAway } from './changes.js';
import { forgetWhole } from './cliStore.js';
import { answered, blocked, upgrading } from './waiting.js';
import { DAMAGED, damaged } from './damaged.js';
import { currentDb, DEFAULT_DB } from './database.js';
import { dbFlag } from './dbFlag.js';
import { forgetIcons } from './dbPool.js';
import { dbOf } from './run.js';
import { echoedFields } from './echo.js';
import { forgetDays, moveDays } from './heldDays.js';
import { forgetCopies, moveShell } from './layout/draft.js';

export type { StorageKind };

let worker: Worker | null = null;
let nextId = 0;
const pending = new Map<number, (response: DbResponse) => void>();
/** The `pending` that are panes' refreshes. */
const panes = new Set<number>();
/** Who hears a running request's stderr, by request id. */
const listeners = new Map<number, (text: string) => void>();
let storage: StorageKind | null = null;
let opened: Promise<void> | null = null;

const watchers = new Set<(kind: StorageKind, said?: string) => void>();
const durableWatchers = new Set<() => void>();

/**
 * Called when storage changes underneath the page — which happens when a tab
 * that opened in memory gets the file and moves its entries there, `said`
 * `moved`, or gets it and cannot move them, `said` why. Returns its own
 * unsubscribe.
 */
export function onStorageChange(watcher: (kind: StorageKind, said?: string) => void): () => void {
	watchers.add(watcher);
	return () => watchers.delete(watcher);
}

/**
 * Called after each write that lands in durable storage — never for one held
 * in memory, where there is nothing a browser could be asked to keep
 * (da-frg2). Returns its own unsubscribe.
 */
export function onDurableWrite(watcher: () => void): () => void {
	durableWatchers.add(watcher);
	return () => durableWatchers.delete(watcher);
}

/**
 * Whether entries survive a reload. Null before the database is open.
 *
 * The UI states this rather than assuming it — see #lib/BetaBanner.svelte.
 */
export function storageKind(): StorageKind | null {
	return storage;
}

function setStorage(kind: StorageKind, said?: string): void {
	if (kind === storage && said === undefined) return;
	storage = kind;
	for (const watcher of watchers) watcher(kind, said);
}

/**
 * Start the worker, lazily.
 *
 * Lazily, at the first command: every caller reaches the database from
 * `onMount` or a later event.
 */
function ensureWorker(): Worker {
	if (worker) return worker;
	const started = new Worker(new URL('./db.worker.ts', import.meta.url), { type: 'module' });
	started.onmessage = (event: MessageEvent<DbMessage>) => {
		const message = event.data;
		if ('notice' in message) {
			if (message.notice === 'stderr') return listeners.get(message.id)?.(message.text);
			// From the first: one process may snapshot more than one database.
			if (message.notice === 'upgrading') return upgrading.update((since) => since ?? performance.now());
			// Dated from when the wait BEGAN, so the line changes its words in
			// place and keeps counting, rather than blink back to 0 s (kimi-k3 on #493).
			if (message.notice === 'blocked')
				return blocked.set(message.waited === null ? null : performance.now() - message.waited);
			// A tab that was in memory just moved its rows onto the file,
			// which is news for every other tab.
			setStorage(message.storage, message.said);
			return announceChange();
		}
		const settle = pending.get(message.id);
		pending.delete(message.id);
		settle?.(message);
	};
	// A worker that fails to load answers nothing, so its requests would
	// hang forever. Fail them loudly and drop the worker, so the next call
	// gets a fresh one instead of talking to a corpse.
	started.onerror = (event) => {
		for (const [id, settle] of [...pending]) {
			pending.delete(id);
			settle({ id, ok: false, error: `database worker failed: ${event.message}` });
		}
		if (worker === started) worker = null;
		// Its wait for the files, if it was in one, is not this page's any more.
		blocked.set(null);
	};
	worker = started;
	if (!watchingVisibility) {
		watchingVisibility = true;
		document.addEventListener('visibilitychange', tellHidden);
	}
	if (document.hidden) tellHidden();
	return started;
}

let watchingVisibility = false;

/**
 * Tell the worker whether the page is hidden (da-tavhb): while it is, the
 * panes' refreshes wait until it shows, and a sync session's runs, a write's
 * push among them, go next after the commands typed or pressed. Unanswered: nothing waits on it.
 */
function tellHidden(): void {
	worker?.postMessage({ op: 'hidden', hidden: document.hidden || leaving, id: ++nextId } satisfies DbRequest);
}

let leaving = false;

/** The page is about to reload itself (#lib/upgrade.ts), or no longer is: the worker holds the panes' refreshes as a hidden page's. */
export function leave(now: boolean): void {
	leaving = now;
	tellHidden();
}

/**
 * Nothing this page still holds is written again (da_pbub977r): a factory reset clears every store, a sign-out
 * its databases' (`forgetAll`), and what saves on a timer or on `pagehide` would write the old state back.
 * At the stores and the worker, not in each module that saves, so one added later is held too. There is no
 * way back but a load.
 */
function latch(): void {
	Storage.prototype.setItem = () => {};
	IDBFactory.prototype.open = () => {
		throw new Error('datum.day is being reset');
	};
	// Kept in `worker`, so what is asked of it from here is never answered, and starts no other.
	ensureWorker().terminate();
}

const resets = typeof document === 'undefined' ? null : new BroadcastChannel('datum-reset');
resets?.addEventListener('message', ({ data: { home, dbs } }: MessageEvent<{ home: string; dbs?: string[] }>) => {
	// A tab on a database that stays goes on as it was.
	if (dbs && !dbs.includes(currentDb())) return;
	// Here too: this tab may have saved after the clearing one did, and before it heard.
	const gone = dbs && forgetKept(dbs);
	latch();
	// The clearing tab holds the files until its page goes: this tab loads once all is cleared.
	void navigator.locks.request('datum-cli-files', async () => {
		await gone;
		sessionStorage.clear();
		location.replace(home);
	});
});

/** `latch` this tab and every other, which then loads `home` once this one lets the files go. */
export function latchAll(home: string): void {
	resets?.postMessage({ home });
	latch();
}

/**
 * What this browser keeps by database beside the files, gone for `dbs`. Called before `latch`, which refuses
 * the store of days its open.
 */
async function forgetKept(dbs: string[]): Promise<void> {
	dbs.forEach(forgetWhole);
	forgetCopies(dbs);
	forgetIcons(dbs);
	forgetMoves(dbs);
	await forgetDays(dbs).catch(() => {});
}

/**
 * Nothing kept of `dbs`, whose files «Sign out and clear this device» removed (da_g9ye1pyb): this tab, which
 * loads next, and every other tab on one of them, which then loads `home`, forget them and are latched.
 */
export async function forgetAll(dbs: string[], home: string): Promise<void> {
	resets?.postMessage({ home, dbs });
	const gone = forgetKept(dbs);
	latch();
	await gone;
	if (dbs.includes(currentDb())) sessionStorage.clear();
}

/** Whether nothing is out: every request sent to the worker has answered. */
export const dry = (): boolean => pending.size === 0;

/** Whether nothing is out but panes' refreshes, which only read. */
export const dryButPanes = (): boolean => pending.size === panes.size;

/** Send one request to the worker and resolve with its answer. */
function request(
	command: DbCommand,
	onStderr?: (text: string) => void
): Promise<Extract<DbResponse, { ok: true }>> {
	const id = ++nextId;
	const started = ensureWorker();
	if (onStderr) listeners.set(id, onStderr);
	if (command.op === 'cli' && command.pane) panes.add(id);
	return new Promise((resolve, reject) => {
		pending.set(id, (response) => {
			listeners.delete(id);
			panes.delete(id);
			// One process at a time: an answer is the end of any upgrade it ran.
			if (command.op === 'cli') answered(pending.size === 0);
			if (!response.ok) return reject(new Error(response.error));
			setStorage(response.storage);
			resolve(response);
		});
		started.postMessage({ ...command, id });
	});
}

/**
 * Find out where the database lives (idempotent). `memory`, asked first: every
 * database this tab opens is held in memory and never touches the files, which
 * a widget's demo plays on (#lib/demo.ts).
 */
export function initDb(memory = false): Promise<void> {
	opened ??= request({ op: 'open', memory }).then(
		() => {},
		(e) => {
			opened = null;
			throw e;
		}
	);
	return opened;
}

/**
 * Run `datum <argv>` in the worker (#lib/cli.ts).
 *
 * A process that wrote is news: for every other tab, which re-runs its panes
 * on it, and — when the write is durable — for the persistence request.
 * `null` when a newer command with the same `key` superseded it unrun.
 * `session`: a sync session's own run, announced as one (`announceChange`)
 * and queued behind the panes (#lib/cli.ts).
 */
export async function runCli(
	argv: string[],
	env: string[],
	stdin?: string,
	onStderr?: (text: string) => void,
	key?: string,
	stage?: Stage,
	session?: boolean,
	pane?: boolean
): Promise<CliResult | null> {
	const named = dbFlag(argv)?.db ?? env.findLast((v) => v.startsWith('DATUM_DB='))?.slice(9) ?? DEFAULT_DB;
	// The page is leaving, so no answer ever: `null` reads as superseded, and
	// #lib/dayLayers.ts asks a superseded day again, in microtasks that no task,
	// the navigation's commit included, could then get between (da-mbxq5).
	if (renamedAway.has(named)) return new Promise(() => {});
	const cli = (await request({ op: 'cli', argv, env, stdin, key, stage, pane, session }, onStderr)).cli;
	if (!cli) return null;
	// A file SQLite cannot read fails every command on it, `db purge` too:
	// the page offers the way out that does not go through SQLite (da-0v940).
	if (cli.code !== 0 && DAMAGED.test(cli.stderr)) damaged.set(dbOf(argv, DEFAULT_DB));
	// What the page keeps by a renamed database's name goes with it (da-rktt6).
	for (const [from, to] of cli.moved ?? []) {
		if (from === currentDb()) renamedAway.add(from);
		moveShell(from, to);
		void moveDays(from, to)
			.catch(() => {})
			.then(() => announceMoved(from, to));
	}
	if (cli.changed.length) {
		// A pane's read writes no entry: what it changed is a cache (a past day's picture kept).
		announceChange(cli.changed, session, pane ? [] : echoedFields(cli.stdout));
		if (cli.storage === 'opfs') {
			// Each watcher on its own: the command has already run, and a hook
			// that throws (the persistence prompt, or any later one) must not
			// turn a written row into a rejected promise (review thread on #160).
			for (const watcher of durableWatchers) {
				try {
					watcher();
				} catch (error) {
					console.error('durable-write watcher failed', error);
				}
			}
		}
	}
	return cli;
}
