// The grid's words alone (da-dxng1): the time since a device last synced,
// in one unit, and why a cell's acts are grayed for this device's role;
// and which databases a device's menu reaches, and why not the rest (da-jlyyr).

import test from 'node:test';
import assert from 'node:assert/strict';
import { resolveLibAsSource } from './support/libhook.mjs';

resolveLibAsSource();
const { ago, barred, cellActs, deviceActs, expelWords, linkOf, loginCode, table, vaultCell, vaultOf } = await import('../src/lib/syncView.ts');

const NOW = Date.UTC(2026, 10, 11, 12);
const S = 1000;

test('the time since a last sync is one whole unit: now, minutes, hours, days', () => {
	assert.equal(ago(NOW, NOW), 'now');
	assert.equal(ago(NOW - 59 * S, NOW), 'now');
	assert.equal(ago(NOW - 2 * 60 * S, NOW), '2m');
	assert.equal(ago(NOW - 59 * 60 * S - 59 * S, NOW), '59m');
	assert.equal(ago(NOW - 3 * 3600 * S - 1, NOW), '3h');
	assert.equal(ago(NOW - 4 * 86400 * S, NOW), '4d');
	// A clock behind the copy that synced reads «now», never a negative.
	assert.equal(ago(NOW + 60 * S, NOW), 'now');
});

test('a cell’s time is this pair’s last sync, or when the device wrote its newest entry held here if later, seen through any copy (da_0qytjlc9)', () => {
	const member = (last_synced, last_heard) => ({ endpoint: 'b', client: 'b', label: 'b', revoked: false, state: 'synced', to_send: 0, last_synced, last_heard });
	const cell = (m) => table([{ db: 'home', chain: 'c', members: [m] }], {}).find((r) => r.key === 'b').cells.home;
	const pair = '2026-11-01T00:00:00Z';
	const heard = '2026-11-10T00:00:00.000Z';
	assert.deepEqual([cell(member(pair, heard)).synced, cell(member(pair, heard)).heard], [Date.parse(pair), Date.parse(heard)]);
	// Heard of before this pair's last sync, or not at all: the pair's time.
	assert.equal(cell(member(heard, pair)).heard, Date.parse(heard));
	assert.equal(cell(member(pair, null)).heard, Date.parse(pair));
	assert.equal(cell(member(null, null)).heard, undefined);
});

test('a cell’s reach is the latest of this pair’s sync, the device’s own word passed on, and its newest entry (da_hovcm9gb)', () => {
	const member = (last_synced, reached, last_heard) => ({ endpoint: 'b', client: 'b', label: 'b', revoked: false, state: 'reader', to_send: 0, last_synced, reached, last_heard });
	const cell = (m) => table([{ db: 'home', chain: 'c', members: [m] }], {}).find((r) => r.key === 'b').cells.home;
	const [pair, word, wrote] = ['2026-11-01T00:00:00Z', '2026-11-12T00:00:00Z', '2026-11-05T00:00:00.000Z'];
	// A device that only reads, met by a third copy: its word, though it wrote nothing since.
	assert.equal(cell(member(pair, word, null)).reached, Date.parse(word));
	assert.equal(cell(member(pair, word, wrote)).reached, Date.parse(word));
	assert.equal(cell(member(pair, null, wrote)).reached, Date.parse(wrote));
	assert.equal(cell(member(null, null, null)).reached, undefined);
});

test('a device’s icon is its best reach here, in words; this device’s, whether it holds its relay connection (da-aw109)', () => {
	const at = (reach, ago) => ({ reach, lastSeen: ago === undefined ? undefined : NOW - ago });
	assert.deepEqual(linkOf([at('reachable', 5 * S), at('online', 1 * S)], NOW), { reach: 'online', words: 'online now' });
	assert.deepEqual(linkOf([at('offline'), at('reachable', 40 * S)], NOW), { reach: 'reachable', words: 'answered 40 s ago' });
	assert.deepEqual(linkOf([at('offline', 3 * 3600 * S + 5), null], NOW), { reach: 'offline', words: 'offline, last seen 3 h ago' });
	assert.deepEqual(linkOf([at('offline', 2 * 60 * S), at('offline', 9 * 60 * S)], NOW), { reach: 'offline', words: 'offline, last seen 2 min ago' });
	// Never seen, or no endpoint known (only in the chain's list).
	// Nothing known of it, its status not read yet included: no claim of when.
	assert.deepEqual(linkOf([at('offline')], NOW), { reach: 'offline', words: 'offline' });
	assert.deepEqual(linkOf([undefined], NOW), { reach: 'offline', words: 'offline' });
	// A dial waiting for an answer keeps the icon, and says it is tried (da-6boja).
	assert.deepEqual(linkOf([{ ...at('offline', 18 * 86400 * S), trying: true }], NOW), { reach: 'offline', words: 'offline, last seen 18 d ago, trying…' });
	assert.deepEqual(linkOf([{ ...at('reachable', 20 * S), trying: true }], NOW), { reach: 'reachable', words: 'answered 20 s ago, trying…' });
	// This device: its peers say nothing of it.
	assert.deepEqual(linkOf([], NOW, true), { reach: 'online', words: 'this device: connected' });
	assert.deepEqual(linkOf([at('online', 0)], NOW, false), { reach: 'offline', words: 'this device: not connected to its relay' });
});

test('a cell’s acts are grayed for a reader, and in a chain locked by key files alone', () => {
	const d = (more) => ({ db: 'home', this: { reader: false }, admins: [], ...more });
	assert.equal(barred(d()), '', 'an open chain: any writer may');
	assert.match(barred(d({ this: { reader: true } })), /only reads home/);
	// A writer writes no chain record (da-o5o6m): who syncs is a member's to change.
	assert.match(barred(d({ this: { reader: false, role: 'writer' } })), /only logs to home/);
	const file = { key: `ed25519:${'ab'.repeat(32)}`, label: 'laptop key' };
	assert.match(barred(d({ admins: [file] })), /locked: only its admin \(laptop key\)/);
	// A passkey is asked for as the act runs, and an account signed in here signs itself.
	assert.equal(barred(d({ admins: [file, { key: 'es256:AAAA', label: 'my phone' }] })), '');
	assert.equal(barred(d({ admins: [{ key: 'eddsa:AAAA', label: 'key' }] })), '');
	assert.equal(barred(d({ admins: [file] }), file.key), '');
});

test('a cell offers a device a role and, while it is in, its removal', () => {
	assert.deepEqual(cellActs(undefined, true), ['member', 'reader']);
	assert.deepEqual(cellActs(undefined, false), []);
	assert.deepEqual(cellActs('member', true), ['reader', 'expel', 'unjoin', 'wipe']);
	assert.deepEqual(cellActs('reader', false), ['member', 'expel', 'unjoin', 'wipe']);
	// A writer (da-o5o6m) is in it: made a member or a reader, or removed.
	assert.deepEqual(cellActs('writer', false), ['member', 'reader', 'expel', 'unjoin', 'wipe']);
});

test('a device’s menu renames and removes it where it is in, adds it where it is not, and says why it leaves any out (da-jlyyr)', () => {
	const chains = [
		{ chain: 'c-home', db: 'home', held: true },
		{ chain: 'c-work', db: 'work', held: true },
		{ chain: 'c-far', db: 'far', held: false }
	];
	const db = (name, chain, more) => ({ db: name, chain, members: [], this: chain ? { reader: false } : undefined, admins: [], ...more });
	const phone = (cells, more) => ({ device: 'dev', endpoint: null, label: 'phone', this: false, cells, ...more });
	const cell = (state, endpoint) => ({ state, endpoint, apart: null });
	const dbs = [db('home', 'c-home'), db('work', 'c-work'), db('notes', null)];
	const cells = { 'c-home': cell('member', 'e1'), 'c-work': null, 'c-far': cell('member', 'e9') };

	const open = deviceActs(phone(cells), chains, dbs);
	// Where it is in and this device holds; never a chain held nowhere here.
	assert.deepEqual(open.change, [{ db: 'home', endpoint: 'e1' }]);
	assert.equal(open.changeWhy, '');
	// Every other database here, one in no chain too, which starts its chain.
	assert.deepEqual(open.add, [{ db: 'work', chain: 'c-work' }, { db: 'notes', chain: null }]);
	assert.equal(open.addWhy, '');
	// An invite waiting is not made again; an expelled device is in nothing.
	assert.deepEqual(deviceActs(phone(cells, { grants: { 'c-work': { state: 'waiting' } } }), chains, dbs).add, [{ db: 'notes', chain: null }]);
	const out = deviceActs(phone({ 'c-home': cell('expelled', 'e1') }), chains, dbs);
	assert.deepEqual(out.change, []);
	assert.match(out.changeWhy, /^phone is in no database here yet/);
	assert.match(out.addWhy, /nothing carries an invite/);

	// A reader of what it shares with the device changes nothing, and carries no invite.
	const reads = deviceActs(phone(cells), chains, [db('home', 'c-home', { this: { reader: true } }), db('notes', null)]);
	assert.deepEqual([reads.change, reads.add], [[], []]);
	assert.match(reads.changeWhy, /only reads home/);
	assert.match(reads.addWhy, /^This device only reads what it shares with phone/);

	// A chain locked by a key file: left out and said; the rest goes on.
	const file = { key: `ed25519:${'ab'.repeat(32)}`, label: 'laptop key' };
	const locked = deviceActs(phone({ ...cells, 'c-work': cell('member', 'e2') }), chains, [db('home', 'c-home'), db('work', 'c-work', { admins: [file] }), db('notes', null)]);
	assert.deepEqual(locked.change, [{ db: 'home', endpoint: 'e1' }]);
	assert.match(locked.changeWhy, /work’s chain is locked: only its admin \(laptop key\)/);
	// In everything already, and no device key to seal an invite to.
	assert.match(deviceActs(phone(cells), chains, [db('home', 'c-home')]).addWhy, /already syncs every database here/);
	assert.match(deviceActs(phone(cells, { device: null }), chains, dbs).addWhy, /no device key/);
});

test('removing a device names each database and points a lost one to Unjoin (da-fstz5)', () => {
	assert.match(expelWords('phone', ['home']), /^Expel phone from home\? It can no longer sync home until/);
	assert.match(expelWords('phone', ['home', 'work', 'notes']), /^Expel phone from home, work and notes\? It can no longer sync them until/);
	assert.match(expelWords('phone', ['home']), /Unjoin it instead/);
});

test('a login link’s code is its device key’s first 16 hex characters, in groups of 4 (da-ntp5c)', () => {
	const A = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';
	const json = JSON.stringify({ addr: { id: `8a88e3dd7409f195${'ab'.repeat(24)}` }, nonce: 'n' });
	const bits = [...new TextEncoder().encode(json)].map((b) => b.toString(2).padStart(8, '0')).join('');
	const base32 = (bits.match(/.{1,5}/g) ?? []).map((b) => A[parseInt(b.padEnd(5, '0'), 2)]).join('');
	assert.equal(loginCode(`https://datum.day/sync/login#${base32}`), '8a88 e3dd 7409 f195');
	assert.equal(loginCode('https://datum.day/sync/login#not-a-login'), '');
});

test('each device’s sync vault access at a glance, as it said it itself; this device’s from its own last exchange (da_oi2rlnh0)', () => {
	const at = '2026-12-17T10:00:00Z';
	const member = (endpoint, vault) => ({ endpoint, label: endpoint, revoked: false, state: 'synced', to_send: 0, ...(vault === undefined ? {} : { vault }) });
	const d = {
		db: 'datum',
		chain: 'c',
		vault: null,
		members: [
			member('laptop', { store: 'dropbox', works: true, at }),
			member('phone', null),
			member('agent', { store: 's3', works: true, at }),
			member('tablet', { store: 'dropbox', works: false, at }),
			member('old')
		]
	};
	const mark = (e) => vaultOf(d, e, false)?.mark;
	assert.deepEqual(['laptop', 'phone', 'agent', 'tablet', 'old'].map(mark), ['works', 'none', 'works', 'failed', 'unknown']);
	// Another device's `at` is when its state last changed, never its last contact.
	assert.match(vaultOf(d, 'laptop', false).words, /^has a working vault grant since 2026-12-17 \d\d:\d\d$/);
	assert.match(vaultOf(d, 'tablet', false).words, /stopped working/);
	// This device holds no grant: hollow, and the vault's row still names the store its members reach.
	assert.equal(vaultOf(d, 'me', true).mark, 'none');
	assert.deepEqual(vaultCell(d), { store: 'dropbox', last: undefined, error: undefined });
	const mine = { ...d, vault: { store: 'dropbox', pulled: at, pushed: at } };
	assert.equal(vaultOf(mine, 'me', true).mark, 'works');
	// Connected, with no exchange yet: it holds the grant, and says no more than that.
	const fresh = vaultOf({ ...d, vault: { store: 'dropbox' } }, 'me', true);
	assert.equal(fresh.mark, 'works');
	assert.doesNotMatch(fresh.words, /reached/);
	assert.match(vaultOf(mine, 'me', true).words, /reached/);
	assert.equal(vaultCell(mine).last, Date.parse(at));
	assert.equal(vaultOf({ ...mine, vault: { store: 'dropbox', error: 'the vault failed' } }, 'me', true).mark, 'failed');
	// No vault anywhere: no mark, no row.
	const none = { db: 'x', chain: 'c', vault: null, members: [member('phone', null)] };
	assert.equal(vaultOf(none, 'phone', false), null);
	assert.equal(vaultCell(none), null);
});
