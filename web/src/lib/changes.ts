/**
 * "The database changed" — one channel, whoever caused it.
 *
 * SQLite gives consistency, not notification: with every tab on one
 * database (see #lib/db.worker.ts), tab B's write is durable and tab A
 * does not know it happened. vividn hit that within a minute of the site
 * going up, and it reads as data loss even when nothing was lost.
 *
 * This is deliberately in FRONT of the storage layer rather than inside it,
 * because the same signal is wanted for a change that arrives from a sync
 * peer later. A listener should not have to care which it was.
 *
 * BroadcastChannel is same-origin and needs no isolation, so this works
 * whether the tabs share the owner's connection or fell back to one
 * database each.
 */
import { browser } from '$app/env';
import { currentDb, withDb } from './database.js';
import { leave } from './back.js';

const CHANNEL = 'datum-db-changes';

/**
 * The databases renamed (`db rename`, da-u2jjc), oldest first, for a tab that
 * was not listening as one moved: one loading then, one the browser froze or
 * discarded, a page in the back/forward cache.
 */
const MOVED_KEY = 'datum.db.moved';
const MOVED_KEPT = 32;
/** How long before a tab began listening a move recorded still counts: what a tab reloading through it takes to load. */
const MOVED_SLACK_MS = 30_000;
/**
 * The database this tab is on and since when, `{db, since}`. A tab that was on
 * a name as it moved follows it however late, while a new navigation there gets
 * only the slack, so a person can make a database of that name again (vividn,
 * 2026-10-30, da-jwdbd). Per tab, and it survives a discard (Chromium, checked).
 */
const TAB_KEY = 'datum.db.tab';

let channel: BroadcastChannel | null = null;
/** A tab's own id, so it can ignore the echo of its own write. */
let self_ = '';
/** This tab's own hearers: of its own writes (`onAnyChange`), and of a
 * sync's (`announceHere`). The channel never delivers to its sender. */
const own = new Set<(dbs?: string[], session?: boolean, fields?: string[]) => void>();
const here = new Set<(dbs?: string[]) => void>();

function open(): BroadcastChannel | null {
	if (channel) return channel;
	// Not "does the constructor exist": node has a global BroadcastChannel
	// too, and one opened during the server render is a live handle that
	// keeps the preview process alive after the last test has passed — the
	// Web job hung on exactly this on 2026-09-09. Outside a browser there is
	// no other tab to hear from, so nothing is opened. The constructor check
	// stays for the few older engines the app still runs on; its absence
	// costs live updates, never correctness.
	if (!browser || typeof BroadcastChannel === 'undefined') return null;
	self_ = crypto.randomUUID();
	channel = new BroadcastChannel(CHANNEL);
	channel.addEventListener('message', (e) => e.data?.moved && follow(...(e.data.moved as [string, string])));
	// From here every move is heard; one before it may have been missed.
	catchUp();
	// A page from the back/forward cache heard nothing while it was in there.
	addEventListener('pageshow', (e) => e.persisted && catchUp());
	return channel;
}

/** The moves recorded. A record from before the log is one move, and reads as one. */
function moves(): { from: string; to: string; at: number }[] {
	try {
		return [JSON.parse(localStorage.getItem(MOVED_KEY) ?? '[]')].flat();
	} catch {
		return [];
	}
}

/** The moves from or to `dbs` dropped: the databases cleared from this device (`forgetAll`, #lib/db.ts). */
export function forgetMoves(dbs: string[]): void {
	try {
		const kept = moves().filter((m) => !dbs.includes(m.from) && !dbs.includes(m.to));
		if (kept.length) localStorage.setItem(MOVED_KEY, JSON.stringify(kept));
		else localStorage.removeItem(MOVED_KEY);
	} catch {
		// Refused: nothing was kept.
	}
}

/**
 * Follow every move of this tab's database it missed, one after another, to where they lead.
 * Not in a frame (a guide's demo, da-2fxiz), which is no tab and shares the tab's record.
 */
function catchUp(): void {
	if (window !== window.top) return;
	const db = currentDb();
	let since = Date.now() - MOVED_SLACK_MS;
	try {
		const tab = JSON.parse(sessionStorage.getItem(TAB_KEY) ?? 'null');
		if (tab?.db === db) since = Math.min(since, tab.since);
		else sessionStorage.setItem(TAB_KEY, JSON.stringify({ db, since: Date.now() }));
	} catch {
		// No storage: this tab gets the slack alone.
	}
	let to = db;
	for (const move of moves()) if (move.from === to && move.at > since) to = move.to;
	if (to !== db) follow(db, to);
}

/**
 * Say that this tab wrote to `dbs` (by name: `datum`, `_internal`, or
 * whatever `?db=` named), or to all of them when unsaid. `session`: it was
 * a sync session's own run, which this tab's leader started (da-df6cb).
 * `fields`: those its echo names (da-2ylmj), unsaid where it names none.
 * Safe to call when nobody is listening.
 */
export function announceChange(dbs?: string[], session = false, fields?: string[]): void {
	open()?.postMessage({ from: self_, dbs, fields, session });
	for (const hear of own) hear(dbs, session, fields);
}

/**
 * Say that database `from` is now `to` (`db rename`, da-rktt6): every tab on
 * it, this one too, goes to `to`. A load, as the logo's menu does
 * (#lib/Brand.svelte), so every listener and the sync leader's lock are keyed
 * to the new name.
 */
export function announceMoved(from: string, to: string): void {
	try {
		// `Date`, the clock two documents share: `performance.now()` stops while the system sleeps.
		localStorage.setItem(MOVED_KEY, JSON.stringify([...moves(), { from, to, at: Date.now() }].slice(-MOVED_KEPT)));
	} catch {
		// As above.
	}
	open()?.postMessage({ from: self_, dbs: [to], moved: [from, to] });
	follow(from, to);
}

/**
 * The database this tab is leaving, renamed away: nothing more runs on it
 * here (#lib/db.ts), since a pane's read or the sync leader's next session
 * would make it again under the old name.
 */
export const renamedAway = new Set<string>();

function follow(from: string, to: string): void {
	if (currentDb() !== from) return;
	renamedAway.add(from);
	// In its place: the way back would be a new navigation to the old name, and make it again.
	void leave(withDb(location.pathname, to), true);
}

/**
 * Tell THIS tab's readers of `dbs` that it changed under them — ops a sync
 * peer sent, which no command on this page wrote (da-6kpj5). The other tabs
 * heard already: the process that applied them announced its write.
 */
export function announceHere(dbs: string[]): void {
	for (const hear of here) hear(dbs);
}

/**
 * Run `handler` on EVERY write to `db`, this tab's own and every other
 * tab's: what the syncing tab pushes on (da-6kpj5). Not coalesced — the
 * handler owns its own economy. It is told whether the write was a sync
 * session's own (`announceChange`), and the fields it wrote where its echo
 * names them; none said, any may have changed. Returns an unsubscribe.
 */
export function onAnyChange(handler: (session: boolean, fields?: string[]) => void, db: string): () => void {
	const hear = (dbs?: string[], session = false, fields?: string[]) => {
		if (!dbs || dbs.includes(db)) handler(session, fields);
	};
	own.add(hear);
	const listener = (e: MessageEvent) => hear(e.data?.dbs, false, e.data?.fields);
	const c = open();
	c?.addEventListener('message', listener);
	return () => {
		own.delete(hear);
		c?.removeEventListener('message', listener);
	};
}

/** Run `handler` at once on each write another tab's own commands make to `db`: no sync's, and none coalesced. */
export function onOtherTab(handler: () => void, db: string): void {
	open()?.addEventListener('message', ({ data }) => {
		if (data?.from !== self_ && !data?.session && (!data?.dbs || data.dbs.includes(db))) handler();
	});
}

/**
 * Run `handler` when ANOTHER tab writes to `db`. Returns an unsubscribe.
 *
 * The `from` check is what stops a write echoing back into the tab that made
 * it and refreshing it a second time — harmless but wasteful, and it would
 * make the refresh count a poor witness in any test. The `db` check is the
 * same economy across databases: a saved layout does not re-run the panes,
 * and a write in a `?db=other` tab does not re-run a `datum` one (da-vk1x).
 * So a caller that reads the page's database passes it — the default here is
 * the default database, not "whichever this page is on".
 *
 * COALESCED, on the handler's own promise (da-s3pt): a refresh here costs a
 * process per pane, and a BURST next door — forty entries logged in the
 * other tab, or a sync peer handing over a night of changesets — bought one
 * refresh each, so the pile of processes grew with the burst and the next
 * read the reader asked for queued behind all of it. While a refresh is
 * outstanding, further changes mark ONE more after it rather than one each,
 * so the cost of a burst is how long a refresh takes rather than how many
 * writes there were — twelve next door measured three refreshes, not twelve
 * (tests/burst.test.mjs). The last of them is after the last write, so what
 * the panes settle on is still what the database now holds.
 *
 * So the handler must be the whole refresh — `ran().then(settled)`, the
 * panes it set off included (+page.svelte), not `() => void ran()`, whose
 * promise nothing can wait for.
 */
export function onExternalChange(handler: () => unknown, db = 'datum'): () => void {
	const c = open();
	if (!c) return () => {};
	let outstanding = false;
	let again = false;
	async function refresh(): Promise<void> {
		if (outstanding) return void (again = true);
		outstanding = true;
		do {
			again = false;
			// A refresh that failed is not a reason to stop hearing the next
			// change: the handler owns its own errors, this owns the beat.
			try {
				await handler();
			} catch {
				// Kept quiet, as a missed refresh is.
			}
		} while (again);
		outstanding = false;
	}
	const listener = (e: MessageEvent) => {
		if (e.data?.from !== self_ && (!e.data?.dbs || e.data.dbs.includes(db))) void refresh();
	};
	const synced = (dbs?: string[]) => {
		if (!dbs || dbs.includes(db)) void refresh();
	};
	c.addEventListener('message', listener);
	here.add(synced);
	return () => {
		c.removeEventListener('message', listener);
		here.delete(synced);
	};
}

// Listening from the first moment, so a tab on a database renamed as it
// loaded follows it before any command of its own makes it again.
open();
