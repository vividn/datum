// What a passkey sign-in says of the account record it read (da-0u543): what
// it listed and what became of each chain, in one line, and whether each is
// here or on its way. A record with nothing to join is never silent.

import test from 'node:test';
import assert from 'node:assert/strict';
import { resolveLibAsSource } from './support/libhook.mjs';

resolveLibAsSource();
const { signInWords, NO_CHAIN_LIST, NO_CHAINS_LISTED } = await import('../src/lib/sync.ts');

const listed = (chain, db, here = null) => ({ chain, db, here });

test('no record on the relay says so, a failure', () => {
	assert.deepEqual(signInWords({ held: false, listed: [], joined: [] }), { said: NO_CHAIN_LIST, ok: false });
});

test('a record listing no chain says how to list one, a failure', () => {
	const r = signInWords({ held: true, listed: [], joined: [] });
	assert.deepEqual(r, { said: NO_CHAINS_LISTED, ok: false });
	assert.match(r.said, /lists no chains/);
	assert.match(r.said, /Use login key as admin/);
});

test('every chain already here is said by the name it has here', () => {
	const r = signInWords({ held: true, listed: [listed('c1', 'datum', 'datum'), listed('c2', 'instinct', 'mine')], joined: [] });
	assert.deepEqual(r, { said: 'Your account lists 2 chains: datum is already here; mine is already here.', ok: true });
});

test('a chain joined, and one held, each in the order listed', () => {
	const r = signInWords({
		held: true,
		listed: [listed('c1', 'datum'), listed('c2', 'instinct', 'instinct')],
		joined: [{ chain: 'c1', db: 'datum', report: { verified: true } }]
	});
	assert.deepEqual(r, { said: 'Your account lists 2 chains: joined datum; instinct is already here.', ok: true });
});

test('a join waiting on an unreachable member says it syncs once one is online, and what a member answered', () => {
	const pending = signInWords({ held: true, listed: [listed('c1', 'datum')], joined: [{ chain: 'c1', db: 'datum', report: { pending: true, said: null } }] });
	assert.deepEqual(pending, { said: 'Your account lists 1 chain: joined datum (it syncs once another device in it is online).', ok: true });
	const paused = signInWords({ held: true, listed: [listed('c1', 'datum')], joined: [{ chain: 'c1', db: 'datum-2', report: { pending: true, said: 'sync is paused' } }] });
	assert.equal(paused.said, 'Your account lists 1 chain: joined datum-2 (it syncs once another device in it is online: sync is paused).');
});

test('a join refused says why, and the sign-in is a failure though the rest joined', () => {
	const r = signInWords({
		held: true,
		listed: [listed('c1', 'datum'), listed('c2', 'instinct')],
		joined: [
			{ chain: 'c1', db: 'datum', refused: 'invite expired' },
			{ chain: 'c2', db: 'instinct', report: {} }
		]
	});
	assert.deepEqual(r, { said: 'Your account lists 2 chains: datum was not joined: invite expired; joined instinct.', ok: false });
});
