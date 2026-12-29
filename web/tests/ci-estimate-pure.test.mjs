// A CI job's estimate (da_oslbc4fu): the selected tests' median times over the job's parallelism, a test with
// no time its suite's median, no tail without history, and a status that is only ever `success`.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createServer } from 'node:http';
import { fileURLToPath } from 'node:url';
import { RUNS, VERDICT_S, estimate, fold, historyOf, inShard, jobOf, listedOf, runEstimate, samplesOf, scalesOf } from '../scripts/ci-estimate.mjs';
import { parseShard, shardFiles } from '../scripts/shard.mjs';

// A web leg runs these under its own DATUM_TEST_SHARD, which would name every context `-N` here.
delete process.env.DATUM_TEST_SHARD;
// And its runner's name, which `actual` writes as ship=.
delete process.env.RUNNER_NAME;
delete process.env.SHIP;

const script = fileURLToPath(new URL('../scripts/ci-estimate.mjs', import.meta.url));
const times = { tail_s: 200, cohorts: { web: { a: [10, 30, 20], b: [20], c: [60] } } };
const kv = (s) => Object.fromEntries(s.split(' ').map((p) => p.split('=')));

test('an estimate from a fixed selection, durations and parallelism', () => {
	const e = kv(estimate(times, 2, 100, { web: ['a', 'b'] }));
	// a's median 20 and b's 20, two at a time: 20
	assert.deepEqual(e, {
		estimate_s: '320', setup_s: '100', tests_s: '20', tail_s: '200', raw_s: '20', scale: '1',
		selected: '2', matched: '2', of: '3', parallel: '2'
	});
	assert.equal(kv(estimate(times, 2, 0, { web: 'ALL' })).tests_s, '60', 'the longest test bounds a cohort');
	assert.equal(kv(estimate(times, 8, 0, {})).tests_s, '0', 'no cohort run, no tests');
});

test('a test with no duration takes its suite median', () => {
	// the suite's medians are 20, 20, 60: a new test takes 20
	const e = kv(estimate(times, 1, 0, { web: ['a', 'new'] }));
	assert.equal(e.tests_s, '40');
	assert.equal(e.matched, '1', 'matched counts the picked tests with a time');
});

test('scale calibrates the instrumented times against how staging ran', () => {
	const e = kv(estimate({ ...times, scale: 0.5 }, 2, 100, { web: 'ALL' }));
	assert.equal(e.raw_s, '60');
	assert.equal(e.tests_s, '30');
	assert.equal(e.estimate_s, '330');
	assert.deepEqual(historyOf(['setup_s=1 tests_s=50 tail_s=100 raw_s=100', 'tests_s=30 tail_s=300 raw_s=100', 'tests_s=9 tail_s=200']), {
		tail_s: 200,
		setup_s: 1,
		total_s: 151,
		scale: 0.4
	});
	assert.deepEqual(historyOf([]), { tail_s: null, setup_s: null, total_s: null, scale: null });
});

test("a parallelism's own scale wins, learned from the runs at it", () => {
	const t = { ...times, scale: 3, scales: { 2: 1.5 } };
	assert.equal(kv(estimate(t, 2, 0, { web: 'ALL' })).tests_s, '90');
	assert.equal(kv(estimate(t, 1, 0, { web: 'ALL' })).scale, '3', 'none at 1: the overall scale');
	assert.equal(kv(runEstimate(t, {}, ['c'], 1, 2, 0, {}, {})).web_s, '90', "the run's too");
	assert.deepEqual(
		scalesOf([
			'tests_s=764 raw_s=260 parallel=16', 'tests_s=1000 raw_s=690 parallel=6',
			'tests_s=120 raw_s=5 parallel=6', 'tests_s=120 raw_s=6 parallel=6', 'tests_s=9 raw_s=1', 'tests_s=0 raw_s=9 parallel=6'
		]),
		{ 6: 1.77, 16: 2.94 },
		'two small picks barely move it'
	);
});

test('fold learns the tail from staging alone, and the scales from PRs too', async () => {
	const on = { s1: 'tests_s=300 tail_s=10 raw_s=100 parallel=16', p1: 'tests_s=150 tail_s=99 raw_s=100 parallel=6' };
	const server = createServer((req, res) => {
		const sha = /statuses\/(\w+)/.exec(req.url)?.[1];
		const body = sha ? [{ context: 'ci/actual/cargo', description: on[sha] }] : req.url.includes('/pulls?') ? [{ head: { sha: 'p1' } }] : [{ sha: 's1' }];
		res.setHeader('Content-Type', 'application/json').end(JSON.stringify(body));
	});
	await new Promise((r) => server.listen(0, '127.0.0.1', r));
	const dir = mkdtempSync(join(tmpdir(), 'fold-')), old = join(dir, 'old.json'), out = join(dir, 'out.json');
	writeFileSync(old, JSON.stringify({ scales: { 4: 2, 6: 9 }, cohorts: {} }));
	const env = { ...process.env, TOKEN: 't0k', SERVER: `http://127.0.0.1:${server.address().port}`, REPO: 'o/r' };
	const code = await new Promise((r) => spawn(process.execPath, [script, 'fold', old, out, '--tail', 'cargo'], { env, stdio: 'ignore' }).on('exit', r));
	server.close();
	assert.equal(code, 0);
	assert.deepEqual(JSON.parse(readFileSync(out, 'utf8')), { tail_s: 10, scale: 3, scales: { 4: 2, 6: 1.5, 16: 3 }, cohorts: {} });
});

test("the run's estimate waits for the slowest web leg, never their sum", () => {
	// Five files dealt into 3 legs by durations: 90 | 60+40 | 50+45, so the slowest hand, the second, is 100 s.
	const secs = { 'tests/a': 90, 'tests/b': 60, 'tests/c': 50, 'tests/d': 45, 'tests/e': 40 };
	const t = { scale: 2, cohorts: { web: Object.fromEntries(Object.entries(secs).map(([f, s]) => [f, [s]])) } };
	const web = { setup_s: 100, tail_s: 50, total_s: 999 }, cargo = { total_s: 300 };
	const e = kv(runEstimate(t, secs, Object.keys(secs), 3, 1, 20, cargo, web));
	assert.equal(e.legs, '3');
	assert.equal(e.web_s, '200', 'the slowest hand, 100 s, at scale 2');
	// gate 20 + the web leg's 100 + 200 + 50 over cargo's 300 + the verdict
	assert.equal(e.estimate_s, `${20 + 350 + VERDICT_S}`);
	for (const k of ['cargo_history', 'web_history', 'times']) assert.equal(e[k], undefined, k);
	const slowCargo = kv(runEstimate(t, secs, Object.keys(secs), 3, 1, 20, { total_s: 900 }, web));
	assert.equal(slowCargo.estimate_s, `${20 + 900 + VERDICT_S}`, 'cargo slower than every leg');
	const noWeb = kv(runEstimate(t, secs, [], 3, 1, 20, { total_s: 100 }, web));
	assert.equal(noWeb.estimate_s, `${20 + 100 + VERDICT_S}`, 'no web selection adds no web setup or tail');
	const none = kv(runEstimate(null, {}, [], 1, 4, 5, {}, {}));
	assert.equal(none.estimate_s, `${5 + VERDICT_S}`);
	assert.deepEqual([none.cargo_history, none.web_history, none.times], ['none', 'none', 'none']);
	const halfKnown = kv(runEstimate(t, secs, Object.keys(secs), 3, 1, 20, cargo, {}));
	assert.deepEqual([halfKnown.cargo_history, halfKnown.web_history], [undefined, 'none'], 'each side says its own');
	// The longest it says: four legs, five-digit times, under the forge's 250.
	const long = runEstimate(null, {}, [], 4, 8, 99999, {}, {});
	assert.ok(long.length < 250, long);
});

test('no tail history says tail=none', () => {
	const e = estimate({ ...times, tail_s: null }, 1, 5, { web: ['a'] });
	assert.match(e, /\btail_s=0\b/);
	assert.match(e, /\btail=none\b/);
	assert.match(estimate(null, 4, 5, { web: 'ALL' }), /^estimate_s=5 .*tail=none durations=none$/);
	assert.match(estimate(null, 4, 5, { web: 'ALL' }), /\bselected=ALL\b/, 'a full run with no times is no empty selection');
	assert.match(estimate(times, 4, 5, { web: 'ALL', e2e: ['x'] }), /\bselected=4\b/);
});

test('fold keeps the last runs of the tests the run had, and JUnit times add across binaries', () => {
	const junit = `<testsuites><testsuite name="x::a"><testcase name="t1" classname="x::a" time="1.5"/>
		<testcase name="t2" classname="x::a" time="2"></testcase></testsuite>
		<testsuite name="x::b"><testcase name="t1" classname="x::b" time="0.25"/></testsuite></testsuites>`;
	assert.deepEqual(samplesOf(junit), { t1: 1.75, t2: 2 });
	const old = { tail_s: 9, cohorts: { w: { t1: Array(RUNS).fill(1), gone: [3] }, e: { z: [1] } } };
	const now = fold(old, { w: { t1: 2, t2: 3 } }, { tail_s: 7, scale: 0.6 });
	assert.equal(now.tail_s, 7);
	assert.equal(now.scale, 0.6);
	assert.deepEqual(now.cohorts.e, { z: [1] }, 'a cohort not run keeps its history');
	assert.deepEqual(Object.keys(now.cohorts.w), ['t1', 't2']);
	assert.equal(now.cohorts.w.t1.length, RUNS);
	assert.equal(now.cohorts.w.t1.at(-1), 2);
});

test('a missing or empty JUnit keeps the cohort history, and says so', () => {
	const dir = mkdtempSync(join(tmpdir(), 'fold-'));
	const old = join(dir, 'old.json'), out = join(dir, 'out.json'), empty = join(dir, 'empty.xml');
	writeFileSync(old, JSON.stringify({ tail_s: 9, scale: null, cohorts: { w: { t1: [1] }, e: { z: [2] } } }));
	writeFileSync(empty, '<testsuites></testsuites>');
	const r = spawnSync(process.execPath, [script, 'fold', old, out, `w=${join(dir, 'missing.xml')}`, `e=${empty}`], { encoding: 'utf8' });
	assert.equal(r.status, 0, r.stderr);
	assert.deepEqual(JSON.parse(readFileSync(out, 'utf8')).cohorts, { w: { t1: [1] }, e: { z: [2] } });
	assert.equal((r.stdout.match(/::warning::/g) ?? []).length, 2, r.stdout);
});

test('with the tests listed, one with no result keeps its times and one not listed is dropped', () => {
	const old = { cohorts: { w: { a: [1], b: [2], gone: [3] }, e: { z: [4] } } };
	// w's report cut short (b has no result), e's missing altogether
	const now = fold(old, { w: { a: 5 }, e: {} }, {}, { w: ['a', 'b', 'new'], e: ['z'] });
	assert.deepEqual(now.cohorts, { w: { a: [1, 5], b: [2] }, e: { z: [4] } });
	const list = { 'rust-suites': { 'x::a': { testcases: { t1: {}, t2: {} } }, 'x::b': { testcases: { t1: {} } } } };
	assert.deepEqual(listedOf(JSON.stringify(list)), ['t1', 't2']);
});

test('a cohort whose list names no test is not folded: the step fails', () => {
	const dir = mkdtempSync(join(tmpdir(), 'fold-'));
	const old = join(dir, 'old.json'), out = join(dir, 'out.json'), list = join(dir, 'list.json');
	writeFileSync(old, JSON.stringify({ cohorts: { w: { t1: [1] } } }));
	writeFileSync(list, JSON.stringify({ 'rust-suites': {} }));
	const r = spawnSync(process.execPath, [script, 'fold', old, out, `w=${join(dir, 'missing.xml')},${list}`], { encoding: 'utf8' });
	assert.notEqual(r.status, 0);
	assert.throws(() => readFileSync(out), 'nothing written');
});

/** Runs the script against a fake forge, answering what it posted. */
async function posted(args, extra = {}) {
	const got = [];
	const server = createServer((req, res) => {
		let body = '';
		req.on('data', (c) => (body += c)).on('end', () => {
			got.push({ url: req.url, auth: req.headers.authorization, body: JSON.parse(body) });
			res.setHeader('Content-Type', 'application/json').end('{}');
		});
	});
	await new Promise((r) => server.listen(0, '127.0.0.1', r));
	const env = { ...process.env, TOKEN: 't0k', SERVER: `http://127.0.0.1:${server.address().port}/`, REPO: 'o/r', SHA: 'abc', ...extra };
	const code = await new Promise((r) => spawn(process.execPath, [script, ...args], { env, stdio: 'ignore' }).on('exit', r));
	server.close();
	assert.equal(code, 0);
	return got;
}

test('post sends success, and only success', async () => {
	assert.deepEqual(await posted(['post', 'web', 'estimate_s=1 tail=none']), [
		{
			url: '/api/v1/repos/o/r/statuses/abc',
			auth: 'token t0k',
			body: { state: 'success', context: 'ci/estimate/web', description: 'estimate_s=1 tail=none' }
		}
	]);
});

test('actual posts the job as it ran, as success', async () => {
	const now = Math.round(Date.now() / 1000);
	const [{ body }] = await posted(['actual', 'cargo'], { CI_T0: `${now - 1000}`, CI_TSEL: `${now - 700}`, CI_TESTS: '500', CI_ESTIMATE: 'estimate_s=9 raw_s=800 scale=1 parallel=6' });
	assert.equal(body.state, 'success');
	assert.equal(body.context, 'ci/actual/cargo');
	const d = kv(body.description);
	assert.equal(d.setup_s, '300');
	assert.equal(d.tests_s, '500');
	assert.ok(Math.abs(Number(d.tail_s) - 200) <= 2, body.description);
	assert.equal(d.raw_s, '800');
	assert.equal(d.parallel, '6');
	assert.equal(d.ship, undefined, 'no SHIP or RUNNER_NAME, no ship=');
});

test("actual names its ship, and stays under the forge's 250 characters", async () => {
	const now = Math.round(Date.now() / 1000);
	const ship = 'ship-2-1797858734';
	const [{ body }] = await posted(['actual', 'web'], {
		CI_T0: `${now - 99999}`, CI_TSEL: `${now - 99998}`, CI_TESTS: '99990', CI_ESTIMATE: 'raw_s=99999 parallel=16', RUNNER_NAME: ship, DATUM_TEST_SHARD: '4/4'
	});
	assert.equal(body.context, 'ci/actual/web-4');
	assert.equal(kv(body.description).ship, ship);
	assert.ok(body.description.length < 250, body.description);
	const [{ body: named }] = await posted(['actual', 'cargo'], { CI_T0: `${now - 10}`, CI_TSEL: `${now - 5}`, SHIP: 'ship-1-2', RUNNER_NAME: 'other' });
	assert.equal(kv(named.description).ship, 'ship-1-2', "the step's runner.name wins over RUNNER_NAME");
});

test('actual posts nothing when the test seconds outlast the time since the estimate', async () => {
	const now = Math.round(Date.now() / 1000);
	assert.deepEqual(await posted(['actual', 'cargo'], { CI_T0: `${now - 1000}`, CI_TSEL: `${now - 100}`, CI_TESTS: '500' }), []);
});

test('a shard of the web matrix is its own job, with its own files', () => {
	assert.equal(jobOf('web', undefined), 'web');
	assert.equal(jobOf('web', '1/1'), 'web');
	assert.equal(jobOf('web', '2/3'), 'web-2');
	const files = ['tests/a', 'tests/b', 'tests/c', 'tests/d'];
	const durations = { 'tests/a': 40, 'tests/b': 30, 'tests/c': 20, 'tests/d': 10 };
	assert.deepEqual(inShard('ALL', files, '2/2', durations), ['tests/b', 'tests/c']);
	assert.deepEqual(inShard(['tests/a', 'tests/b'], files, '1/2', durations), ['tests/a']);
	assert.equal(inShard('ALL', files, '1/1', durations), 'ALL');
});

test("the estimate's hand is the one test.mjs runs", () => {
	// Both cut the list to the selection, then deal it by shard.mjs's `shardFiles` with durations.json.
	const src = readFileSync(fileURLToPath(new URL('../scripts/test.mjs', import.meta.url)), 'utf8');
	assert.match(src, /const selected = all\.filter\(\(f\) => !only \|\| only\.has\(f\)\);\nconst files = shardFiles\(selected, shard, known\);/);
	const files = Array.from({ length: 9 }, (_, i) => `tests/f${i}.test.mjs`);
	const only = ['tests/f1.test.mjs', 'tests/f4.test.mjs', 'tests/f5.test.mjs', 'tests/f8.test.mjs'];
	const durations = Object.fromEntries(files.map((f, i) => [f, i * 10]));
	for (const spec of ['1/3', '2/3', '3/3'])
		assert.deepEqual(inShard(only, files, spec, durations), shardFiles(files.filter((f) => only.includes(f)), parseShard(spec), durations), spec);
});

test('a history that cannot be read keeps the old tail and scale', () => {
	const dir = mkdtempSync(join(tmpdir(), 'ci-estimate-'));
	writeFileSync(join(dir, 'old.json'), JSON.stringify({ tail_s: 120, scale: 0.5, cohorts: {} }));
	writeFileSync(join(dir, 'run.json'), JSON.stringify({ 'tests/a.test.mjs': 3 }));
	const env = { ...process.env, TOKEN: 'x', SERVER: 'http://127.0.0.1:9', REPO: 'o/r' };
	const r = spawnSync(process.execPath, [script, 'fold', join(dir, 'old.json'), join(dir, 'new.json'), `web=${join(dir, 'run.json')}`, '--tail', 'web'], { env });
	assert.equal(r.status, 0, String(r.stderr));
	const now = JSON.parse(readFileSync(join(dir, 'new.json'), 'utf8'));
	assert.equal(now.tail_s, 120);
	assert.equal(now.scale, 0.5);
	assert.deepEqual(now.cohorts.web, { 'tests/a.test.mjs': [3] });
});
