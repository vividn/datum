// Where a sync session's time went, as the sync logs say it (da_1s22oxyu).

import test from 'node:test';
import assert from 'node:assert/strict';
import { SyncTimes } from '../src/lib/syncTimes.ts';

/** A session of `steps`, each `[argv's tail, ms before it, its result]`: the lines noted at `level`; `left` ops to come throughout. */
function lines(steps, level = 'INFO', left = 0) {
	const said = [];
	const times = new SyncTimes((text, l) => l === level && said.push(text));
	let now = 0;
	for (const [step, idle, ran = {}] of steps) {
		const argv = ['--db', 'sync', 'sync', '--as', 'apply', ...step];
		now += idle;
		times.begin(argv, now);
		times.left = left;
		now += ran.wall ?? 0;
		times.end({ argv, stdout: '', wall: 0, ...ran }, now);
	}
	return said;
}
const ms = (run, io) => ({ compile: 0, acquire: 100, instantiate: 200, run, flush: 50, tries: 1, io });

const TWO_ROUNDS = [
	[['handshake', 'peer', '--label', 'laptop'], 0, { wall: 1000 }],
	[['pipe', 'ops', '--since', '{}'], 0],
	[['pipe', 'apply', '--json'], 2000, { stdin: 'op1\nop2\nop3', wall: 8000, ms: ms(6000, { read: 500, write: 1500, sync: 250 }) }],
	[['pipe', 'vector'], 0],
	[['pipe', 'ops'], 0],
	[['pipe', 'verify'], 0, { wall: 3000, ms: ms(2650, { read: 0, write: 0, sync: 0 }) }],
	[['record-session', 'peer'], 0]
];

test('a round’s line says its ops, its rate and each stage’s time, and the session’s sums them', () => {
	const said = lines(TWO_ROUNDS);
	assert.equal(said.shift(), 'laptop: connected');
	assert.equal(said.length, 2, said.join('\n'));
	assert.equal(
		said[0],
		'#1 ↓3 (0.0 kB) 10.0 s 0/s\nnet\u00a02.0 · queue\u00a01.6 · start\u00a00.2 · files\u00a00.1 · apply\u00a03.8\nOPFS r\u00a00.5 w\u00a01.5 sync\u00a00.3\n3 runs'
	);
	assert.match(said[1], /^laptop: 2 rounds\n↓3 .* 14\.0 s [\s\S]*verify\s2\.[67]/);
});

test('a session that moves nothing says nothing, a quick one only whom it connected to, and a failed one still sums its rounds', () => {
	assert.deepEqual(lines([[['handshake', 'p'], 0], [['pipe', 'ops'], 0], [['pipe', 'verify'], 5000], [['record-session', 'p'], 0]]), []);
	assert.deepEqual(lines([[['handshake', 'p', '--label', 'laptop'], 0], [['pipe', 'ops'], 0, { stdout: 'a' }], [['pipe', 'verify'], 500], [['record-session', 'p'], 0]]), ['laptop: connected']);
	const said = lines([[['handshake', 'p'], 0], [['pipe', 'ops'], 0, { stdout: 'a\nb' }], [['record-session', 'p', '--error', 'x'], 5000]]);
	assert.match(said.shift(), /: connected$/);
	assert.match(said[0], /^#1 ↑2 5\.0 s 0\/s\nnet\s5\.0\n1 run$/);
	assert.match(said[1], /: 1 round\n/);
});

test('a round with ops to come says how many, and how long at its rate', () => {
	assert.match(lines(TWO_ROUNDS, 'INFO', 540)[1], /^#1 ↓3 .*\n540 left, ~30 min\n/);
});

test('a session that moves nothing says no connection, and each run at DEBUG', () => {
	assert.deepEqual(lines([[['handshake', 'p', '--label', 'laptop'], 0], [['pipe', 'ops'], 0], [['record-session', 'p'], 0]], 'INFO'), []);
	const runs = lines(TWO_ROUNDS, 'DEBUG');
	assert.deepEqual(runs.map((r) => r.split(' ')[1]), ['handshake', 'ops', 'apply', 'vector', 'ops', 'verify', 'record-session']);
	assert.match(runs[2], /^run apply ↓3 \(0\.0 kB\) 8\.0 s\nqueue\s1\.6 · /);
});
