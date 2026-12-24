// Where a sync session's time went, as the sync logs say it (da_1s22oxyu).

import test from 'node:test';
import assert from 'node:assert/strict';
import { SyncTimes } from '../src/lib/syncTimes.ts';

/** A session of `steps`, each `[argv's tail, ms before it, its result]`: the lines noted. */
function lines(steps) {
	const said = [];
	const times = new SyncTimes((text) => said.push(text));
	let now = 0;
	for (const [step, idle, ran = {}] of steps) {
		const argv = ['--db', 'sync', 'sync', '--as', 'apply', ...step];
		now += idle;
		times.begin(argv, now);
		now += ran.wall ?? 0;
		times.end({ argv, stdout: '', wall: 0, ...ran }, now);
	}
	return said;
}
const ms = (run, io) => ({ compile: 0, acquire: 100, instantiate: 200, run, flush: 50, tries: 1, io });

test('a round’s line says its ops, its rate and each stage’s time, and the session’s sums them', () => {
	const said = lines([
		[['handshake', 'peer'], 0, { wall: 1000 }],
		[['pipe', 'ops', '--since', '{}'], 0],
		[['pipe', 'apply', '--json'], 2000, { stdin: 'op1\nop2\nop3', wall: 8000, ms: ms(6000, { read: 500, write: 1500, sync: 250 }) }],
		[['pipe', 'vector'], 0],
		[['pipe', 'ops'], 0],
		[['pipe', 'verify'], 0, { wall: 3000, ms: ms(2650, { read: 0, write: 0, sync: 0 }) }],
		[['record-session', 'peer'], 0]
	]);
	assert.equal(said.length, 2, said.join('\n'));
	assert.equal(
		said[0],
		'round 1: got 3 (0.00 MB), sent 0 in 10.0 s, 0 ops/s, 3 runs: network 2.0 s, queue 1.6 s, start 0.2 s, files 0.1 s, OPFS read 0.5 s, OPFS write 1.5 s, OPFS sync 0.3 s, apply 3.8 s'
	);
	assert.match(said[1], /^session of 2 rounds: got 3 .* in 14\.0 s, .*verify 2\.[67] s/);
});

test('a session that moves nothing or is quick says nothing, and a failed one still sums its rounds', () => {
	assert.deepEqual(lines([[['handshake', 'p'], 0], [['pipe', 'ops'], 0], [['pipe', 'verify'], 5000], [['record-session', 'p'], 0]]), []);
	assert.deepEqual(lines([[['handshake', 'p'], 0], [['pipe', 'ops'], 0, { stdout: 'a' }], [['pipe', 'verify'], 500], [['record-session', 'p'], 0]]), []);
	const said = lines([[['handshake', 'p'], 0], [['pipe', 'ops'], 0, { stdout: 'a\nb' }], [['record-session', 'p', '--error', 'x'], 5000]]);
	assert.match(said[0], /^round 1: got 0 .*sent 2 in 5\.0 s, .*network 5\.0 s$/);
	assert.match(said[1], /^session of 1 round: /);
});
