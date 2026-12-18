// A member's reach as the leader posts it (da-6boja): online only while a
// session with it is connected — served, or dialed past its handshake — never
// while a dial still waits for an answer; its last seen from the record's
// last sync too, not only from this page's sessions.

import test from 'node:test';
import assert from 'node:assert/strict';
import { resolveLibAsSource } from './support/libhook.mjs';

resolveLibAsSource();
const { Leader, tried } = await import('../src/lib/sync.ts');

const DAY = 86_400_000;

function leader(member = {}) {
	const l = new Leader('datum');
	Object.assign(l, { read: true, endpoint: 'e', peers: [{ endpoint: 'p', label: 'laptop', addr: '{}', ...member }] });
	l.post = () => {};
	return l;
}

test('a dial waiting for an answer is no session: the member stays offline, tried', () => {
	const l = leader();
	l.busy.set('p', new Promise(() => {}));
	assert.equal(l.state().peers.p.reach, 'offline');
	assert.equal(l.state().peers.p.trying, true);
});

test('a dial past its handshake is online until it ends, then answered', () => {
	const l = leader();
	l.busy.set('p', new Promise(() => {}));
	l.carrying('p', true);
	assert.deepEqual([l.state().peers.p.reach, l.state().peers.p.trying], ['online', undefined]);
	l.carrying('p', false);
	l.busy.delete('p');
	l.seen.set('p', Date.now());
	assert.equal(l.state().peers.p.reach, 'reachable');
});

test('a session the member dialed, served here, is online', () => {
	const l = leader();
	l.serving('p', true);
	assert.equal(l.state().peers.p.reach, 'online');
});

test('a member last synced days ago says so before this page has seen it', () => {
	const at = Date.now() - 18 * DAY;
	const l = leader({ last_synced: new Date(at).toISOString() });
	assert.deepEqual([l.state().peers.p.reach, l.state().peers.p.lastSeen], ['offline', at]);
	// This page's own session is later, and wins.
	const now = Date.now();
	l.seen.set('p', now);
	assert.equal(l.state().peers.p.lastSeen, now);
});

test('a member answered posts again as its minute lapses, with nothing else posting (da-cn3qz)', (t) => {
	t.mock.timers.enable({ apis: ['setTimeout', 'Date'], now: 1_000_000 });
	const l = leader();
	delete l.post;
	const posted = [];
	const post = l.post.bind(l);
	l.post = () => (post(), posted.push(l.state().peers.p.reach));
	l.seen.set('p', Date.now() - 50_000);
	l.post();
	t.mock.timers.tick(9_999);
	assert.deepEqual(posted, ['reachable']);
	t.mock.timers.tick(2);
	assert.deepEqual(posted, ['reachable', 'offline']);
	// Offline, nothing is left to lapse.
	t.mock.timers.tick(600_000);
	assert.equal(posted.length, 2);
});

test('a failed dial says the address it tried: its relays and direct addresses (da_0qytjlc9)', () => {
	assert.equal(tried(JSON.stringify({ id: 'e', addrs: [{ Relay: 'https://r.example/' }, { Ip: '10.0.0.2:4' }] })), 'https://r.example/, 10.0.0.2:4');
	assert.equal(tried(JSON.stringify({ id: 'e', addrs: [] })), 'no address');
	assert.equal(tried('not json'), 'not json');
});
