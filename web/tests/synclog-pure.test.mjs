// The sync logs' words and levels (da_g51rw4qh): one test a rule.

import test from 'node:test';
import assert from 'node:assert/strict';
import { resolveLibAsSource } from './support/libhook.mjs';

resolveLibAsSource();
/** The sync worker: each dial is `answer`ed, or fails with what it throws. */
let answer;
globalThis.Worker = class {
	postMessage({ id, addr }) {
		queueMicrotask(() => {
			let data;
			try {
				data = { id, ok: true, value: answer(JSON.parse(addr).id) };
			} catch (e) {
				data = { id, ok: false, error: e.message };
			}
			this.onmessage({ data });
		});
	}
};
const { dialWords, endedWords, logged, logText, servedWords, shown, LEVELS } = await import('../src/lib/syncLog.ts');
const { Leader } = await import('../src/lib/sync.ts');

const AGAIN = 'within 30 s';
const BUSY = 'refused desktop (cli) (0123456789): is in another sync session and runs one at a time; sync again once it is over';
const report = { id: 'p', label: 'phone', sent: 0, got: 0, conflicts: 0, verified: true, verify: 'verify ok', vector: {} };

/** A leader in a chain with one member, `phone`. */
function leader() {
	const l = new Leader('datum');
	l.refresh = async () => {};
	// Its post sets a minute's timer, which node would wait for.
	l.post = () => {};
	l.peers = [{ endpoint: 'p', label: 'phone', addr: '{}' }];
	return l;
}

test('a copy refused as busy reads as no failure, at every level it shows in', () => {
	const l = leader();
	l.served({ served: 'datum', error: BUSY, busy: true });
	assert.equal(l.failed, undefined);
	assert.deepEqual(shown(l.log, 'WARN'), []);
	assert.deepEqual(shown(l.log, 'INFO').map((x) => x.text), ['desktop (cli): busy here\nwill sync after']);
	for (const level of LEVELS)
		for (const line of shown(l.log, level)) {
			assert.ok(!line.error && !line.trouble, JSON.stringify(line));
			assert.doesNotMatch(line.text, /fail/);
		}
});

test('a dial a busy copy turned away is no failure either, whatever its words', () => {
	for (const why of ['refused by laptop: is in another sync session and runs one at a time', 'gave way to the session 0123456789 dialed meanwhile'])
		assert.deepEqual(dialWords('laptop', why, true, '', AGAIN), { text: 'laptop: busy\nretrying within 30 s', failure: false });
	assert.deepEqual(dialWords('laptop', '0123456789 is in a session with this copy already', true, '', AGAIN), { text: 'laptop: syncing with this device already', failure: false });
});

test('a member not reached is no failure, and says why, where it was looked for and when next', () => {
	assert.deepEqual(dialWords('laptop', 'could not reach 0123456789: timed out: 5 s', false, 'https://relay.example/', AGAIN), {
		text: 'laptop: not reached\nretrying within 30 s\ntimed out: 5 s\ntried https://relay.example/',
		failure: false
	});
});

test('members not reached are said once an absence at INFO, and their retries move one line each at DEBUG (da_l5qo86sb)', async (t) => {
	t.mock.timers.enable({ apis: ['Date'], now: 0 });
	const l = leader();
	const ids = ['a', 'b', 'c', 'd', 'e'];
	l.endpoint = 'here';
	l.peers = ids.map((id) => ({ endpoint: id, label: `copy ${id}`, addr: JSON.stringify({ id, addrs: [{ Relay: `https://${id}.example/` }] }) }));
	const up = new Set();
	answer = (id) => {
		if (!up.has(id)) throw new Error(`could not reach ${id}: timed out`);
		return { ...report, id, label: `copy ${id}` };
	};
	const round = async () => {
		t.mock.timers.tick(30_000);
		await l.push(true);
		await Promise.all(l.busy.values());
	};
	const info = () => shown(l.log, 'INFO').map((x) => x.text);
	const said = (id) => `copy ${id}: not reached\nretrying within 30 s\ntimed out\ntried https://${id}.example/`;
	for (let i = 0; i < 3; i++) await round();
	assert.deepEqual(info(), ids.map(said));
	const failures = () => l.log.filter((x) => x.level === 'DEBUG' && x.text.startsWith('could not reach')).map((x) => [x.text, x.at]);
	assert.deepEqual(failures(), ids.map((id) => [`could not reach ${id}: timed out`, 90_000]));
	assert.equal(l.log.length, 15, 'at DEBUG a member is its dial, its failure and its INFO line');

	up.add('c');
	await round();
	assert.deepEqual(info(), [...ids.map(said), 'copy c: caught up']);
	up.delete('c');
	for (let i = 0; i < 2; i++) await round();
	assert.deepEqual(info(), [...ids.map(said), 'copy c: caught up', said('c')]);
	// Its earlier absence keeps its own line and time.
	assert.deepEqual(failures().filter(([text]) => text.includes(' c:')).map(([, at]) => at), [90_000, 180_000]);

	// A session that kept changes back is a WARN line, with no INFO line between the two absences.
	l.done('c', { ...report, id: 'c', label: 'copy c', held: 1, held_why: 'its spec' });
	await round();
	assert.equal(info().filter((text) => text === said('c')).length, 3);
});

test('a failure says what failed, with whom, and what happens next; a refusal, whom and why', () => {
	assert.deepEqual(dialWords('laptop', 'disk full', false, 'x', AGAIN), { text: 'laptop: sync failed\nretrying within 30 s\ndisk full\ntried x', failure: true });
	assert.deepEqual(servedWords('laptop', 'disk full', false, AGAIN), { text: 'laptop: sync failed\nretrying within 30 s\ndisk full', failure: true });
	assert.equal(servedWords(undefined, 'disk full', false, AGAIN).text, 'a device: sync failed\nretrying within 30 s\ndisk full');
	assert.deepEqual(servedWords(undefined, 'refused old (phone) (0123456789): not a member', false, AGAIN), { text: 'old (phone): refused\nnot a member', failure: true });
	const l = leader();
	l.served({ served: 'datum', error: 'disk full', peer: 'p' });
	assert.equal(l.log.at(-1).text, 'phone: sync failed\nretrying within 30 s\ndisk full');
	assert.deepEqual([l.log.at(-1).level, l.log.at(-1).trouble], ['ERROR', 'session']);
});

test('two served sessions that end together each name their own device', () => {
	const l = leader();
	l.peers.push({ endpoint: 'q', label: 'laptop', addr: '{}' });
	for (const on of [true, false]) for (const peer of ['p', 'q']) l.serving(peer, on);
	for (const peer of ['p', 'q']) l.served({ served: 'datum', error: 'disk full', peer });
	assert.deepEqual(l.log.map((x) => x.text.split(':')[0]), ['phone', 'laptop']);
});

test('a session that ended well leads with what moved, and says only what is out of the ordinary', () => {
	assert.equal(endedWords(report), 'phone: caught up');
	assert.equal(endedWords({ ...report, got: 1024, sent: 3, sent_records: 2, rtt_ms: 84 }), 'phone: caught up\n↓1,024 ↑3\n(1 entry, 2 chain records)\nround trip 84 ms');
	assert.equal(
		endedWords({ ...report, got: 2, conflicts: 1, refused: 1, refused_why: 'not a member', held: 1, held_why: 'its spec', verified: null, verify: 'not verified: phone is 1 change ahead of this copy' }),
		'phone: synced\n↓2\nconflicts 1\nrefused 1, first: not a member\nwaiting 1, first: its spec\nnot verified: phone is 1 change ahead of this copy'
	);
	assert.equal(endedWords({ ...report, floor: 'update phone' }), 'update phone');
});

test('a join that failed names whom it dialed and where, and is an error only by a dial’s own rule', () => {
	const addr = JSON.stringify({ id: '0123456789ab', addrs: [{ Relay: 'https://relay.example/' }] });
	const joined = (...tries) => {
		const l = leader();
		l.tries.push(...tries.map((t) => ({ tried: 'datum', addr, label: 'laptop', busy: false, ...t })));
		l.joinFailed();
		return l;
	};
	const at = (l) => l.log.map((x) => [x.level, x.trouble, x.text]);
	const text = (error) => `could not join\nlaptop 0123456789: ${error}\ntried https://relay.example/`;
	const busy = { error: 'is in another sync session', busy: true };
	assert.deepEqual(at(joined(busy, busy)), [['INFO', undefined, text(busy.error)]], 'each answer once');
	assert.deepEqual(at(joined({ error: 'could not reach 0123456789: timed out' })), [['INFO', undefined, text('could not reach 0123456789: timed out')]]);
	const refused = joined(busy, { error: 'invite expired' });
	assert.deepEqual(at(refused).map((x) => x.slice(0, 2)), [['ERROR', 'session']]);
	assert.equal(refused.lastTry, 'laptop 0123456789: invite expired, tried https://relay.example/');
});

test('changes kept back are a warning, a session without any is not', () => {
	const l = leader();
	l.done('p', { ...report, got: 1 });
	l.done('p', { ...report, got: 1, held: 1, held_why: 'its spec' });
	assert.deepEqual(l.log.map((x) => [x.level, x.trouble]), [['INFO', undefined], ['WARN', 'session']]);
});

test('each level keeps its own 200 lines, and its last line again only moves its time', () => {
	let log = [];
	const add = (at, level, text) => (log = logged(log, { at, level, text }));
	add(0, 'ERROR', 'a');
	for (let i = 1; i <= 500; i++) add(i, 'DEBUG', `run ${i}`);
	assert.deepEqual(LEVELS.map((l) => shown(log, l).length), [201, 1, 1, 1]);
	add(501, 'ERROR', 'a');
	assert.deepEqual(shown(log, 'ERROR'), [{ at: 501, level: 'ERROR', text: 'a' }]);
	assert.equal(log.at(-1).at, 501);
});

test('Copy is its head and a line each', () => {
	assert.equal(logText('head', [{ at: 0, level: 'INFO', text: 'a\nb' }], () => '11:44:43'), 'head\n11:44:43 INFO a · b');
});
