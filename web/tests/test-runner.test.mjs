// How many files `pnpm test` runs at once — in node, with no browser.
//
// Seven cans each ran this suite at six files on one 24-core box and the merge
// queue starved for 70 minutes (da-x38v). The cap is still six; what shrinks it
// is the load average the box already carries, read once at the run's start.

import test, { describe } from 'node:test';
import assert from 'node:assert/strict';
import { claim, filesAtOnce } from '../scripts/concurrency.mjs';
import { deal, LEG_SECONDS, parseShard, shardFiles, shardList } from '../scripts/shard.mjs';

describe('filesAtOnce', () => {
	test('an idle box gets the cap, or its cores if it has fewer', () => {
		assert.equal(filesAtOnce(24, 0, 6), 6);
		assert.equal(filesAtOnce(4, 0, 6), 2); // an idle CI runner
		assert.equal(filesAtOnce(2, 0, 6), 1);
	});

	// The defect lived only between the cap (24 cores) and the load term (a
	// loaded 3-core box): one core charged a file where the load term charges
	// two, so an idle 6-core box got five files — ten cores of work (da-j2okg).
	test('an idle box is committed to no more cores of work than it has', () => {
		const coresPerFile = 2; // a Chromium and the node driving it
		for (const [cores, files] of [
			[4, 2],
			[6, 3],
			[8, 4]
		]) {
			const got = filesAtOnce(cores, 0, 6);
			assert.equal(got, files, `${cores} cores`);
			assert.ok(got * coresPerFile <= cores, `${got} files is ${got * coresPerFile} cores of work on ${cores}`);
		}
	});

	test('the load shrinks it, and never below one', () => {
		assert.equal(filesAtOnce(24, 88, 6), 1); // the night of da-x38v
		assert.equal(filesAtOnce(24, 71.3, 6), 1);
		assert.equal(filesAtOnce(24, 34, 6), 6);
		assert.equal(filesAtOnce(24, 40, 6), 3);
		assert.equal(filesAtOnce(4, 6, 6), 1);
	});

	test('the override ignores the load', () => {
		assert.equal(filesAtOnce(24, 88, 6, 6), 6); // the queue's own run
		assert.equal(filesAtOnce(12, 8.5, 6, 3), 3); // CI's 3 on the 12-core box
	});

	// CI's 3 on the 3-core forge lane was six cores of work on three (da-dwq7g);
	// the 6-core lane measured 1.2 cores a file, so it takes four (da-gimld).
	test('the override is capped at the cores less two', () => {
		assert.equal(filesAtOnce(3, 1.9, 6, 3), 1); // the forge lane
		assert.equal(filesAtOnce(4, 0, 6, 3), 2);
		assert.equal(filesAtOnce(6, 2.3, 6, 4), 4); // the 6-core CI lane
		assert.equal(filesAtOnce(6, 0, 6, 6), 4);
		assert.equal(filesAtOnce(12, 0, 6, 8), 8);
		assert.equal(filesAtOnce(24, 0, 6, 30), 22);
	});

	test('the override is not held to the cap, which is for a shared box', () => {
		assert.equal(filesAtOnce(16, 2.5, 6, 12), 12); // the staging ship (da-7u6ig)
		assert.equal(filesAtOnce(24, 0, 6, 6), 6); // mq-check's
	});

	test('a platform without loadavg reports 0, which is idle', () => {
		assert.equal(filesAtOnce(24, 0, 6), 6);
		assert.equal(filesAtOnce(24, -1, 6), 6);
	});
});

// Runs that start together each read the load at about 0 (da-ueire), so each
// first counts the files the live runs before it took.
describe('claim', () => {
	const registry = () => mkdtempSync(join(tmpdir(), 'datum-suites-'));
	const dead = spawnSync(process.execPath, ['-e', '']).pid;

	test('counts the live runs, forgets the dead ones, and enters its own', () => {
		const dir = registry();
		writeFileSync(join(dir, String(process.ppid)), '6');
		writeFileSync(join(dir, String(dead)), '6');
		let seen;
		assert.equal(claim(dir, (n) => ((seen = n), 2)), 2);
		assert.equal(seen, 6);
		assert.deepEqual(readdirSync(dir).sort(), [String(process.pid), String(process.ppid)].sort());
		assert.equal(readFileSync(join(dir, String(process.pid)), 'utf8'), '2');
		rmSync(dir, { recursive: true, force: true });
	});

	test('a lock its run died holding is taken after five seconds', () => {
		const dir = registry();
		mkdirSync(join(dir, 'lock'));
		const old = new Date(Date.now() - 6_000);
		utimesSync(join(dir, 'lock'), old, old);
		assert.equal(claim(dir, (n) => n + 1), 1);
		rmSync(dir, { recursive: true, force: true });
	});

	test('a registry it cannot write decides on the load alone', () => {
		const dir = registry();
		writeFileSync(join(dir, 'file'), '');
		assert.equal(claim(join(dir, 'file', 'suites'), (n) => n + 3), 3);
		rmSync(dir, { recursive: true, force: true });
	});
});

// Which files a run takes — the other half of `pnpm test`'s arithmetic. The
// invariant the CI matrix rests on: the M shards, together, are the selection
// exactly once, dealt by time (da-buqa, da_3a27yrr8).

describe('shardFiles', () => {
	const files = Array.from({ length: 60 }, (_, i) => `tests/f${i}.test.mjs`);
	const durations = Object.fromEntries(files.map((f, i) => [f, (i * 37) % 200]));

	test('no shard is every file, in the order it runs', () => {
		assert.deepEqual(shardFiles(files, undefined, durations), deal(files, 1, durations)[0].files);
		assert.deepEqual(shardFiles(files, undefined, durations).sort(), [...files].sort());
	});

	test('longest first, each to the shard with the least so far, the lower on a tie', () => {
		const d = { a: 10, b: 7, c: 5, d: 4 };
		assert.deepEqual(
			deal(['d', 'c', 'b', 'a'], 2, d),
			[
				{ files: ['a', 'd'], seconds: 14 },
				{ files: ['b', 'c'], seconds: 12 }
			]
		);
	});

	test('a file with no duration goes first, weighed at the median, ties by path', () => {
		const d = { a: 1, b: 9, c: 5 };
		assert.deepEqual(deal(['z', 'y', 'a', 'b'], 2, d), [
			{ files: ['y', 'b'], seconds: 14 },
			{ files: ['z', 'a'], seconds: 6 }
		]);
	});

	test('the shards are the selection, once, balanced within the longest file, whatever its order', () => {
		const selected = files.filter((_, i) => i % 3);
		const hands = deal(selected, 2, durations);
		assert.deepEqual(hands.flatMap((h) => h.files).sort(), [...selected].sort());
		assert.ok(Math.abs(hands[0].seconds - hands[1].seconds) <= Math.max(...selected.map((f) => durations[f])));
		assert.deepEqual(deal([...selected].reverse(), 2, durations), hands);
		assert.deepEqual([1, 2].map((n) => shardFiles(selected, { n, total: 2 }, durations)), hands.map((h) => h.files));
	});

	test('more shards than files leaves the tail empty, and loses nothing', () => {
		const shards = [1, 2, 3, 4].map((n) => shardFiles(['a', 'b', 'c'], { n, total: 4 }, {}));
		assert.deepEqual(shards.flat().sort(), ['a', 'b', 'c']);
		assert.deepEqual(shards[3], []);
	});
});

describe('shardList', () => {
	const named = (n) => Array.from({ length: n }, (_, i) => `f${i}`);
	const at = (secs, fs) => Object.fromEntries(fs.map((f) => [f, secs]));

	test('a leg for each LEG_SECONDS of the selection at its concurrency, rounded up', () => {
		const fs = named(10);
		assert.deepEqual(shardList(fs, at((LEG_SECONDS * 4) / 10, fs), 4), ['1/1']);
		assert.deepEqual(shardList(fs, at((LEG_SECONDS * 4) / 10 + 1, fs), 4), ['1/2', '2/2']);
		assert.deepEqual(shardList(fs, at((LEG_SECONDS * 8 * 3) / 10, fs), 8), ['1/3', '2/3', '3/3']);
	});

	test('the whole suite: four legs at a PR ship of 4, two at staging of 8', () => {
		const fs = named(346);
		const d = at(13169 / 346, fs);
		assert.deepEqual(shardList(fs, d, 4), ['1/4', '2/4', '3/4', '4/4']);
		assert.deepEqual(shardList(fs, d, 8), ['1/2', '2/2']);
	});

	test('one leg for nothing, and never more than four', () => {
		assert.deepEqual(shardList([], {}, 4), ['1/1']);
		assert.deepEqual(shardList(['a'], { a: 1e6 }, 1), ['1/4', '2/4', '3/4', '4/4']);
	});
});

describe('parseShard', () => {
	test('N/M, and nothing at all', () => {
		assert.deepEqual(parseShard('2/4'), { n: 2, total: 4 });
		assert.deepEqual(parseShard(' 1/1 '), { n: 1, total: 1 });
		assert.equal(parseShard(undefined), undefined);
		assert.equal(parseShard(''), undefined); // an unset env var in a workflow
	});

	test('nonsense is loud, never a silently whole suite', () => {
		for (const bad of ['0/4', '5/4', '4', 'a/b', '1/0', '-1/4', '1/4/4']) {
			assert.throws(() => parseShard(bad), /--shard wants/, bad);
		}
	});
});

// The retry (da-8bmqe, da_bop9hspo), through the real runner: a temp dir holding a file
// that fails once and then passes, and one that always fails.

import { existsSync, mkdtempSync, mkdirSync, readdirSync, readFileSync, rmSync, utimesSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { spawnSync } from 'node:child_process';

/** `scripts/test.mjs` run over `files` alone; cut, with no exit code, a minute on. */
const runner = new URL('../scripts/test.mjs', import.meta.url).pathname;
const suite = (files, flakes, extra = {}, args = []) => {
	const dir = mkdtempSync(join(tmpdir(), 'datum-retry-'));
	mkdirSync(join(dir, 'tests'));
	for (const [name, body] of Object.entries(files)) writeFileSync(join(dir, 'tests', name), body);
	writeFileSync(join(dir, 'known-flakes.txt'), flakes);
	// A build with the test levers, as `pnpm test`'s, unless `extra` names another.
	mkdirSync(join(dir, 'kit', 'output', 'client'), { recursive: true });
	writeFileSync(join(dir, 'kit', 'output', 'client', 'test-levers'), '1\n');
	const env = { ...process.env, DATUM_KNOWN_FLAKES: join(dir, 'known-flakes.txt'), DATUM_TEST_CONCURRENCY: '1', DATUM_KIT_OUT: join(dir, 'kit'), ...extra };
	delete env.NODE_TEST_CONTEXT; // or the child reports to this runner instead of running
	// The run this file is in sets its own: testmap.yml's `DATUM_TEST_BAIL=0` ran
	// last.test.mjs past the three (da-c8ypa), and its `DATUM_TEST_RECORD=1`
	// wrote these temp files' times over durations.json.
	for (const k of ['DATUM_TEST_BAIL', 'DATUM_TEST_RECORD', 'DATUM_TEST_SHARD']) if (!(k in extra)) delete env[k];
	const r = spawnSync(process.execPath, [runner, ...args], { cwd: dir, env, encoding: 'utf8', timeout: 60_000 });
	rmSync(dir, { recursive: true, force: true });
	return { code: r.status, out: r.stdout + r.stderr };
};

// da_1tt0reyh: after a plain `pnpm run build` a dozen tests failed for no reason
// of their own, and the sync tests sent PUTs to the production pkarr relays.
test('a build made without the test levers runs no test', () => {
	const ran = `import test from 'node:test';\ntest('ran', () => {});\n`;
	const plain = mkdtempSync(join(tmpdir(), 'datum-plain-'));
	mkdirSync(join(plain, 'output', 'client'), { recursive: true });
	const { code, out } = suite({ 'a.test.mjs': ran }, '', { DATUM_KIT_OUT: plain });
	rmSync(plain, { recursive: true, force: true });
	assert.equal(code, 1, out);
	assert.match(out, /DATUM_TEST_LEVERS=1 pnpm run build/);
	assert.doesNotMatch(out, /a\.test\.mjs/);
	// The same file, in a build with them, runs.
	const levers = suite({ 'a.test.mjs': ran }, '');
	assert.equal(levers.code, 0, levers.out);
	assert.match(levers.out, /a\.test\.mjs/);
});

test('a file argument is refused, with the line that runs that one file', () => {
	for (const arg of ['tests/a.test.mjs', 'web/tests/a.test.mjs', 'a.test.mjs']) {
		const { code, out } = suite({}, '', {}, [arg]);
		assert.equal(code, 1, out);
		assert.match(out, /echo tests\/a\.test\.mjs > \$only && DATUM_TEST_ONLY=\$only pnpm test$/m);
	}
	assert.doesNotMatch(suite({}, '', {}, ['--nonsense']).out, /DATUM_TEST_ONLY=/);
});

// quartz's run held a can six hours (da-cvd7y): `after(stopApp)` timed out
// with Chromium and the server open, and nothing ended the file's process.
// A timer stands in for them here, and lets go of an orphan on its own.
test('a file whose hook failed holding the process open ends, red', () => {
	const held = `import { after, test } from 'node:test';
test('passes', () => {});
after(() => {
	setTimeout(() => {}, 90_000);
	throw new Error('stopApp gave up with Chromium open');
});
`;
	const { code, out } = suite({ 'held.test.mjs': held }, '');
	assert.match(out, /stopApp gave up with Chromium open/);
	assert.equal(code, 1, out);
});

// da_iy6sxy2g: what a file orphans (a browser's helper, a peer, a reaper)
// outlived the run, and under a CI container's PID 1 stayed a zombie for good.
// Two files each leave a process running and take a tmpdir that an orphan
// writes on into for 1.5 s: once the run exits none is alive, and the tmpdir
// reaper had its time to remove both.
test('a run ends what its files leave running, and its tmpdirs are gone', { skip: process.platform !== 'linux' && 'reap.py is Linux\'s' }, () => {
	const mark = `datum-orphan-${process.pid}-${Date.now()}`;
	const dirs = join(mkdtempSync(join(tmpdir(), 'datum-orphan-')), 'dirs');
	const leaves = `import '${new URL('./support/tmpdir.mjs', import.meta.url).pathname}';
import { spawn } from 'node:child_process';
import { appendFileSync } from 'node:fs';
import test from 'node:test';
test('leaves one running', () => {
	appendFileSync('${dirs}', process.env.TMPDIR + '\\n');
	spawn(process.execPath, ['-e', 'setTimeout(() => {}, 600_000)', '${mark}'], { detached: true, stdio: 'ignore' }).unref();
	// A browser orphaned by a SIGKILL, writing on into the tmpdir for a while.
	const writes = \`const d = process.argv[1]; setInterval(() => require('node:fs').mkdirSync(d, { recursive: true }), 100); setTimeout(() => process.exit(), 1500);\`;
	spawn(process.execPath, ['-e', writes, process.env.TMPDIR], { detached: true, stdio: 'ignore' }).unref();
});
`;
	const alive = () =>
		readdirSync('/proc').filter((p) => {
			try {
				return /^\d+$/.test(p) && readFileSync(`/proc/${p}/cmdline`, 'utf8').includes(mark);
			} catch {
				return false;
			}
		});
	// '': this run, under its own reaper, ends them only when it ends.
	const { code, out } = suite({ 'a.test.mjs': leaves, 'b.test.mjs': leaves }, '', { DATUM_TEST_REAPED: '' });
	const left = alive();
	for (const p of left) process.kill(Number(p), 'SIGKILL');
	const taken = readFileSync(dirs, 'utf8').split('\n').filter(Boolean);
	rmSync(dirname(dirs), { recursive: true, force: true });
	assert.equal(code, 0, out);
	assert.doesNotMatch(out, /no python3/, 'the box this runs on has python3');
	assert.deepEqual(left, [], 'still running after the run exited');
	assert.equal(taken.length, 2, out);
	assert.deepEqual(taken.filter(existsSync), [], 'tmpdirs left after the run exited');
});

// da-schm5: node passes the file whose top-level hook failed, and names the
// failure by the hook's file, so the runner reads the file's summary instead.
test('a file whose top-level hook failed is ✗ in the tail, and counts toward the three', () => {
	const hook = `import { after } from 'node:test';
export const stop = () => after(() => { throw new Error('stopApp threw'); });
`;
	const broke = `import { test } from 'node:test';
import { stop } from './hook.mjs';
test('passes', () => {});
stop();
`;
	const files = { 'hook.mjs': hook, 'last.test.mjs': `import test from 'node:test';\ntest('p', () => {});\n` };
	for (const f of ['a', 'b', 'c']) files[`${f}.test.mjs`] = broke;
	const { code, out } = suite(files, '');
	for (const f of ['a', 'b', 'c']) assert.match(out, new RegExp(`^ +[\\d.]+ s ✗ tests/${f}\\.test\\.mjs$`, 'm'), out);
	assert.match(out, /^test: stopped after 3 failed files \(tests\/a\.test\.mjs tests\/b\.test\.mjs tests\/c\.test\.mjs\); NOT RUN:\n {2}tests\/last\.test\.mjs$/m, out);
	assert.equal(code, 1, out);
});

// The claim the attribution rests on: a file's events arrive together, ending
// with its summary, however many run at once. b and d break while a, started
// first and slower, still runs, so both their failures wait behind a's events
// and must each land on their own file. Two at once is enough.
test('at concurrency 3, the files whose hook failed are ✗ and no other', (t) => {
	const hook = `import { after } from 'node:test';
export const stop = () => after(() => { throw new Error('stopApp threw'); });
`;
	const clean = (ms) => `import test from 'node:test';\ntest('p', () => new Promise((r) => setTimeout(r, ${ms})));\n`;
	const broke = `import { test } from 'node:test';
import { stop } from './hook.mjs';
test('passes', () => {});
stop();
`;
	const files = { 'hook.mjs': hook, 'a.test.mjs': clean(1500), 'b.test.mjs': broke, 'c.test.mjs': clean(0), 'd.test.mjs': broke, 'e.test.mjs': clean(0) };
	const { code, out } = suite(files, '', { DATUM_TEST_CONCURRENCY: '3' });
	// The cores cap the override: a CI lane of three or four runs one or two.
	const at = Number(out.match(/→ (\d+) files? at once/)?.[1]);
	if (at === 1) return t.skip('this box runs one file at once');
	assert.ok(at >= 2, out);
	for (const f of ['b', 'd']) assert.match(out, new RegExp(`^ +[\\d.]+ s ✗ tests/${f}\\.test\\.mjs$`, 'm'), out);
	for (const f of ['a', 'c', 'e']) assert.match(out, new RegExp(`^ +[\\d.]+ s {3}tests/${f}\\.test\\.mjs$`, 'm'), out);
	assert.equal(code, 1, out);
});

// da-aksfc: node passes a file on its exit code with whatever tests it
// reported, so a process ended mid-file is a pass of the tests before. An exit
// stands in for the events `forceExit` lost. A file whose tests another module
// declares (act-taps-*) still sends its own summary, and stays green.
test('a file cut short with exit code 0 is ✗ and red, and says so', () => {
	const cut = `import test from 'node:test';
test('reported', () => {});
test('exits', () => process.exit(0));
test('never reported', () => {});
`;
	const elsewhere = `import { declare } from './declare.mjs';\ndeclare();\n`;
	const declare = `import test from 'node:test';\nexport const declare = () => test('declared elsewhere', () => {});\n`;
	const { code, out } = suite({ 'cut.test.mjs': cut, 'elsewhere.test.mjs': elsewhere, 'declare.mjs': declare }, '');
	assert.match(out, /^ +[\d.]+ s ✗ tests\/cut\.test\.mjs$/m, out);
	assert.match(out, /^ +[\d.]+ s {3}tests\/elsewhere\.test\.mjs$/m, out);
	assert.match(out, /^test: 1 file cut short, some tests never reported: tests\/cut\.test\.mjs$/m, out);
	assert.equal(code, 1, out);
});

// da-jiz9q: node bounds a file's tests, never its process, and waits for its
// stdout to close. A process the file left running holds it here, as long as
// a run allows, so the run is silent until the silence names the file.
test('a run silent for DATUM_TEST_SILENCE_MS names the file it waits on, and ends red', () => {
	const holds = `import test from 'node:test';
import { spawn } from 'node:child_process';
test('passes', () => {
	spawn(process.execPath, ['-e', 'setTimeout(() => {}, 30_000)'], { stdio: ['ignore', 'inherit', 'ignore'] }).unref();
});
`;
	const after = `import test from 'node:test';\ntest('p', () => {});\n`;
	const t0 = Date.now();
	const { code, out } = suite({ 'after.test.mjs': after, 'holds.test.mjs': holds }, '', { DATUM_TEST_SILENCE_MS: '2000' });
	assert.match(out, /^test: nothing printed for 2 s, waiting on tests\/holds\.test\.mjs /m, out);
	assert.equal(code, 1, out);
	assert.ok(Date.now() - t0 < 25_000, `ended ${Date.now() - t0} ms on, not when the held stdout let go`);
});

describe('every failed file is retried once (scripts/known-flakes.txt)', () => {
	const once = `import test from 'node:test';
import { existsSync, writeFileSync } from 'node:fs';
const mark = new URL(import.meta.url + '.ran');
test('fails the first time', () => {
	if (existsSync(mark)) return;
	writeFileSync(mark, '');
	throw new Error('first run');
});
`;
	const always = `import test from 'node:test';
test('fails', () => { throw new Error('always'); });
`;

	test('a listed file that fails once is retried, logged, and the suite passes', () => {
		const { code, out } = suite({ 'flaky.test.mjs': once }, '# a comment\nweb/tests/flaky.test.mjs:3 da-x\nsome::rust_test da-y\n');
		assert.match(out, /^::warning::RETRIED web\/tests\/flaky\.test\.mjs \(da-x\)( in run \d+)?: failed once, passed its retry$/m);
		assert.match(out, /^ +[\d.]+ s ↻ tests\/flaky\.test\.mjs$/m); // the tail says it healed, not ✗
		assert.equal(code, 0, out);
	});

	test('an unlisted file that fails once is retried, marked flaky, and the suite stays red', () => {
		const { code, out } = suite({ 'flaky.test.mjs': once, 'other.test.mjs': once }, 'web/tests/other.test.mjs da-x\n');
		assert.match(out, /^flaky, unlisted: web\/tests\/flaky\.test\.mjs /m);
		assert.match(out, /^::warning::RETRIED web\/tests\/other\.test\.mjs \(da-x\)/m);
		assert.equal(code, 1, out);
	});

	test('a known-flakes line with no issue is refused', () => {
		const { code, out } = suite({ 'flaky.test.mjs': once }, 'web/tests/flaky.test.mjs\n');
		assert.match(out, /wants '<test> <issue>' lines; got: web\/tests\/flaky\.test\.mjs/);
		assert.notEqual(code, 0, out);
	});

	test('a file that fails its retry too is red, listed or not', () => {
		for (const flakes of ['web/tests/flaky.test.mjs da-x\n', '']) {
			const { code, out } = suite({ 'flaky.test.mjs': always }, flakes);
			assert.match(out, /^test: web\/tests\/flaky\.test\.mjs failed its retry too$/m);
			assert.doesNotMatch(out, /RETRIED|flaky, unlisted/);
			assert.equal(code, 1, out);
		}
	});

	// da-e0gtq: a PR's selection. Not passed on, or a run THIS file starts
	// would take the PR's list for its own and run nothing.
	test('DATUM_TEST_ONLY runs the files it lists alone, DATUM_TEST_RAN gets those that ran, and both stay its own', (t) => {
		const dir = mkdtempSync(join(tmpdir(), 'datum-only-'));
		t.after(() => rmSync(dir, { recursive: true, force: true }));
		const list = join(dir, 'web.tests');
		writeFileSync(list, 'tests/picked.test.mjs\n');
		const picked = `import test from 'node:test';
import assert from 'node:assert/strict';
test('sees no list', () => assert.equal(process.env.DATUM_TEST_ONLY ?? process.env.DATUM_TEST_RAN, undefined));
`;
		const ran = join(dir, 'web.ran');
		const { code, out } = suite({ 'picked.test.mjs': picked, 'other.test.mjs': always }, '', { DATUM_TEST_ONLY: list, DATUM_TEST_RAN: ran });
		assert.match(out, /^test: 1 of 2 files, the ones this change reaches/m);
		assert.match(out, /^ +[\d.]+ s +tests\/picked\.test\.mjs$/m);
		assert.doesNotMatch(out, /other\.test\.mjs/);
		assert.equal(code, 0, out);
		assert.equal(readFileSync(ran, 'utf8'), 'tests/picked.test.mjs\n');
		assert.doesNotMatch(out, /expected to fail/);
	});

	test("a fail-before list says its files run on the PR's parent and are expected to fail there", (t) => {
		const dir = join(mkdtempSync(join(tmpdir(), 'datum-only-')), 'fail-before-web');
		t.after(() => rmSync(dirname(dir), { recursive: true, force: true }));
		mkdirSync(dir);
		writeFileSync(join(dir, 'only'), 'tests/picked.test.mjs\n');
		const { out } = suite({ 'picked.test.mjs': always }, '', { DATUM_TEST_ONLY: join(dir, 'only') });
		assert.match(out, /^test: fail-before: these run on the PR's parent, where they are expected to fail/m);
	});
});
