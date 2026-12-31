// «Factory reset…» in Settings (da_ojmb8d8s): this browser's datum.day back
// to a first visit. vividn, 2026-12-10: «It should clear all data from all
// dbs, withdraw from all sync chains … That way I can try again on firefox».
//
// Each chained database leaves its chain as the Sync widget's Stop syncing
// does, its departure delivered by this page's sync, and forced once no
// member is reached in `deliverMs`, so an offline chain never holds the reset.
// Withdrawing what this device wrote from the other copies is not offered:
// the chain's fold refuses a copy unjoining itself («a copy does not unjoin
// itself», `chain.rs`).

import { get } from 'svelte/store';
import { account } from './account.js';
import { countArgv, leaveArgv } from './calls.js';
import { confirm } from './confirm.js';
import { HELD, wipeAll } from './damaged.js';
import { INTERNAL_DB } from './database.js';
import { listDatabases } from './databases.js';
import { latchAll } from './db.js';
import { cliError, run, type RunResult } from './run.js';
import { deliverMs, syncedSince, unheld } from './sync.js';
import { readSync, syncAct } from './syncView.js';

interface Held {
	db: string;
	/** None where they could not be counted. */
	entries: number | null;
	chain: string | null;
	/** Why its sync state could not be read: `chain` then says nothing (da_a4w01ldx). */
	unread?: string;
	/** Every live member holds all it was sent: as close as a count of what no other holds comes yet. */
	synced: boolean;
}

async function inventory(): Promise<Held[]> {
	const dbs = await readSync((await listDatabases()).filter((db) => db !== INTERNAL_DB));
	return Promise.all(
		dbs.map(async (d) => {
			const live = d.members.filter((m) => !m.revoked);
			const count = await run(['--db', d.db, ...countArgv()]);
			return {
				db: d.db,
				entries: count.code === 0 ? Number(count.stdout.trim()) : null,
				chain: d.chain,
				unread: d.unread,
				synced: !!d.chain && live.length > 0 && live.every((m) => !m.to_send)
			};
		})
	);
}

function words(held: Held[], signedIn: boolean): string {
	const many = (n: number) => `${n} ${n === 1 ? 'entry' : 'entries'}`;
	const sync = (h: Held) => (h.unread ? `; couldn’t read its sync state: ${h.unread}` : h.chain ? `; leaves sync chain ${h.chain.slice(0, 8)}` : '');
	const lines = held.map((h) => `• ${h.db}: ${h.entries === null ? 'entries not counted' : many(h.entries)}, deleted${sync(h)}`);
	if (signedIn) lines.push('• your account: signed out');
	lines.push('• layouts, settings and the tutorial’s progress on this device');
	const lost = held.filter((h) => !h.chain && !h.unread).reduce((n, h) => n + (h.entries ?? 0), 0);
	const unsure = held.filter((h) => (h.unread || h.chain) && !h.synced && h.entries !== 0).map((h) => h.db);
	if (lost) lines.push(`WARNING: ${many(lost)} ${lost === 1 ? 'is' : 'are'} not synced and will be lost`);
	if (unsure.length) lines.push(`WARNING: ${unsure.join(', ')} may not be synced`);
	return `Reset datum.day in this browser to a first visit? Everything goes:\n${lines.join('\n')}`;
}

/** `db`'s `argv`, or a failure once `ms` pass unanswered: a command stuck behind the files never holds the reset (da_fxx3ky6v). */
function within(db: string, argv: string[], ms: number): Promise<RunResult> {
	const silent = { argv, code: -1, stdout: '', stderr: `error: no answer in ${Math.round(ms / 1000)} s` } as RunResult;
	return Promise.race([syncAct(db, argv), new Promise<RunResult>((done) => setTimeout(() => done(silent), Math.max(ms, 0)))]);
}

/** `db` out of its chain, and how: told a member, or forced with none reached. */
async function leave(db: string): Promise<string> {
	const until = Date.now() + deliverMs();
	let r: RunResult;
	for (;;) {
		const since = Date.now();
		r = await within(db, leaveArgv(), until - Date.now());
		if (!unheld(r) || !(await syncedSince(db, since, until - Date.now()))) break;
	}
	const forced = unheld(r);
	if (forced) r = await within(db, leaveArgv(true), deliverMs());
	if (r.code !== 0) return `${db}: could not leave its chain: ${cliError(r.stderr).message}`;
	return forced ? `${db}: left its chain, forced: no device of it was reached to hear the departure` : `${db}: left its chain cleanly`;
}

/** Ask, leave every chain, then delete everything and load `home`, telling `say` each step; a failure rejects, saying what was deleted. */
export async function factoryReset(home: string, say: (step: string) => void): Promise<void> {
	const held = await inventory();
	if (!(await confirm(words(held, !!get(account)), 'Reset everything', 'reset'))) return;
	const said: string[] = [];
	for (const h of held) {
		// Read again where it could not be: it may be in a chain to leave.
		const { chain, unread } = h.unread ? (await readSync([h.db]))[0] : h;
		if (unread) said.push(`${h.db}: could not leave any sync chain it is in, its sync state unread: ${unread}`);
		if (!chain) continue;
		say(`Leaving ${h.db}'s sync chain ${chain.slice(0, 8)}… (up to ${Math.round((2 * deliverMs()) / 1000)} s in all)`);
		said.push(await leave(h.db));
	}
	say('');
	// A chain not left at all never hears this copy went: deleting it then is its own, explicit choice.
	const stuck = said.some((s) => s.includes('could not leave'));
	const then = stuck ? 'The other devices of a chain not left will not know this one is gone. Delete anyway?' : 'Delete everything now?';
	if (said.length && !(await confirm(`${said.join('\n')}\n\n${then}`, stuck ? 'delete anyway' : 'delete everything', '', 'keep the data'))) return;
	say('Deleting everything…');
	// Signed out with the rest: `wipeAll` clears the storage the account is kept in.
	await wipeAll(home, latchAll).catch((e: Error) => {
		throw e.message === HELD ? new Error(`The reset stopped, nothing deleted: ${HELD}`) : e;
	});
}
