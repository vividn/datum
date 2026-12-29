// `pnpm test`: the web suite, with its parallelism bounded by the box.
//
// Every test file launches its own Chromium (tests/support/app.mjs), and
// `node --test` runs one file per core minus one: 23 at once on the 24-core
// build box — 163 Chrome processes across three cans at 17:1x on 2026-09-15.
// A flat `--test-concurrency=6` fixed the box and broke CI: its runners have
// four cores, so their default was THREE, and six was a raise — twenty-one
// tests timed out under the contention (PR #213's first run). So the cap is
// the smaller of six and what the machine has AND what the machine's current
// load leaves — see `filesAtOnce`.
//
// Runs that start together each read the load before the others add to it, so
// each run also counts the files the box's other live runs took, from a
// registry in the temp dir (`claim`, da-ueire).
//
// `DATUM_TEST_CONCURRENCY` overrides the load, but not the cores: it is capped
// at the cores less two (da-dwq7g, da-gimld). `scripts/mq-check.sh` sets it on
// the refinery's run, the one that must not yield to the cans', and on a can's,
// which reading the load left at one file for hours (da-9az39).
//
// `--shard N/M` (or `DATUM_TEST_SHARD=N/M`, so a workflow can choose it
// without touching the command line) runs an M-th of the selected files by
// time instead of all of them; see `shard.mjs`. Every shard's files are
// printed before it runs. No flag is every file, as before.
//
// LONGEST FIRST (da-gqwh2). With files running side by side, a slow file that
// starts last sets the run's tail alone, so the files start in the order of
// `durations.json` — seconds per file, slowest first, from a whole run
// (`DATUM_TEST_RECORD=1 pnpm test` rewrites it; a file it does not know yet
// starts first, since it may be slow). `node --test` sorts the files it is
// given by name whatever order they come in, so the suite runs through
// `run()`, which keeps the order. It prints each file's wall time at the end,
// and a cut file by name. `--test-name-pattern=RE` is the one `node --test`
// flag it passes on (to `run()`'s `testNamePatterns`); anything else is refused.
//
// The LANE is not the host. A CI job's `availableParallelism()` and
// `loadavg()` are the host's (12 cores, load 11 on a 3-core lane), so the
// cores are capped by the cgroup's own `cpu.max`, and its `cpu.stat` is read
// before and after: the run's last line says how much CPU the suite really
// used and how often the lane throttled it.
//
// The per-file budget is FIVE minutes, and it was two until 2026-09-16. Two
// was set for a smaller suite and had fallen below what the slowest files
// honestly cost: measured alone on a 24-core box, `reachable.test.mjs` takes
// 117 s (48 tests) and `daystrip.test.mjs` 76 s. A file that needs 117 s with
// a whole box to itself cannot fit 120 s on a 2-core runner at any
// concurrency — which is how ten files came to be cut as «timed out» in a run
// that reported `# fail 0` (da-buqa). 300 s is about 2.5x the slowest measured
// standalone: still inside five minutes for a hang, and no honest file trips
// it. The number lives here alone, so GitHub's four shards and the forge's one
// job read the same budget. Making the slow files snappier is the follow-up;
// the budget is not the place to assert speed.
//
// The budget is each test's and each hook's, not the file's: `run()` hands it
// to the file's process as `--test-timeout`, and that process ends only when
// nothing is left open in it. So `after(stopApp)` timing out under load 50,
// Chromium and the server still open, left its file red and running and the
// run waiting on it for six hours (da-cvd7y). `forceExit` ends a file's
// process once its tests and hooks are done, whatever it still holds.
//
// It ends it without waiting for the pipe its events go out on, which does not
// block: when the run reads slowly, the events still queued are lost, and node
// passes the file on its exit code with the tests that arrived — 49 of
// calls-pure.test.mjs's 75 (da-aksfc). So each file's process blocks on its
// stdout, and a file is cut, ✗, unless its own `test:summary` came: a whole
// file's process sends one before it exits.
//
// `forceExit` ends it with `process.exit()`, which on node 24 can hang for
// good (nodejs/node#64274; its fix, #66171, is unreleased): it joins V8's
// worker threads with the isolate still alive, so a background Sparkplug or
// Maglev compile parked waiting for a GC that only the main thread runs is
// never let go. readcache.test.mjs hung so twice in CI, every test printed
// `ok`, until the silence below cut the run (da-iya37). So a file's process
// compiles neither in the background, upstream's workaround: readcache, six
// at once on two cores, hung at exit 17 times in 600 without it and 0 in 600
// with it, for 0 to 10% on the node-side files timed (readcache, instance,
// calls-pure).
//
// That is node 24's `run()`. Node 22's never hands the budget on, and its
// file process ignores `--test-timeout` without `--test`, so there the 300 s
// is the FILE's whole wall: `tailwatch.test.mjs`, 130 s on its own, was cut
// under load 25 with every test it had reached green (da-l5k9e). So CI runs
// the suite on node 24, and on an older node the run says so at its start.
//
// A TOP-LEVEL HOOK that fails (`after(stopApp)` throwing or timing out) is
// passed by node: its file completes as passed, and the hook is a lone
// `test:fail` named by the HOOK's file (da-schm5). Each file's events arrive
// together, ending with its `test:summary`, so the summary after such a
// failure names the file it belongs to, at any concurrency, and that file is
// failed here: ✗ in the tail, and one of the three below.
//
// FAIL FAST (da-s2g46). Once THREE files have failed the run is aborted: the
// files in flight are cut, and the ones never started are named under
// `NOT RUN:`, so a stopped suite cannot read as a pass. `DATUM_TEST_BAIL=0`
// runs everything, for the whole picture.
//
// DEBUG WIDGETS ARE NOT TESTED IN CI (da-s2g46). Their tests live in
// `tests/debug*.test.mjs`, and with `CI` set those files are skipped and
// named — vividn, 2026-09-24: "they are not important in userland". Locally,
// or with `DATUM_TEST_DEBUG=1`, they run.
//
// EVERY FAILED FILE IS RETRIED ONCE, NEVER SILENTLY (da_bop9hspo). A file
// that fails is run once more after the suite. One the known-flakes file
// lists (`scripts/known-flakes.txt`, or `DATUM_KNOWN_FLAKES`: `<test> <issue>`
// lines, a web test as `web/tests/<file>` with or without its `:line`) that
// passes its retry is logged `::warning::RETRIED web/tests/<file>
// (<issue>)`, leaving the run green; any other is logged `flaky, unlisted: web/tests/<file>` and
// the run stays red. A listed file's failure does not count toward the
// fail-fast three. A file whose retry fails is red as before.
//
// ONLY THE FILES A CHANGE REACHES, ON A PR (da-e0gtq). `DATUM_TEST_ONLY`
// names a file listing test files, one per line — `testmap.mjs select`'s
// choice — and the run takes those of its files alone. `DATUM_TEST_COVERAGE`
// names a directory, and every process of the run records into it what it
// executed (tests/support/coverage.mjs), which `testmap.mjs index` makes the
// map that choice is read from. `DATUM_TEST_RAN` names a file each test file is
// appended to as it completes, for mq-check.sh's last line (da_7zppy4gm).
//
// A SILENT RUN IS A HANG, AND SAYS WHOSE (da-jiz9q). Node 24 bounds each test
// and hook, never a file's process (its `FileTest` has no timeout), and prints
// the files in the order they started: one whose process never ends, or whose
// stdout something it started still holds, keeps every file after it unprinted.
// CI run 6755 printed nothing for an hour after `preview server close`. No
// finished run went quiet longer than 90 s (107 runs, 10-28), and a test or hook
// is cut at 300 s, so after `DATUM_TEST_SILENCE_MS` (ten minutes) with nothing
// printed the run names the file it waits on, aborts, and exits red.
//
// WHERE A FILE'S WALL GOES (da-gimld). A file's wall less its top-level
// tests' durations is what it spends outside them: its process starting, its
// imports, its `after` hooks and its exit. A root `before` hook — `startApp`
// — runs inside its first test and counts as that test's. The run prints the
// files where that is largest, and the lane's memory beside its cores.

import { availableParallelism, constants, cpus, loadavg, tmpdir, totalmem } from 'node:os';
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, relative, resolve } from 'node:path';
import { run } from 'node:test';
import { spec as Spec, tap } from 'node:test/reporters';
import { claim, filesAtOnce } from './concurrency.mjs';
import { deal, debugFile, parseShard, shardFiles, testFiles } from './shard.mjs';
import { noLevers } from './levers.mjs';

// NO TEST RUNS AGAINST A PRODUCTION BUILD (da_1tt0reyh): the one `vite preview`
// serves must have been built with the test levers, as `pnpm test`'s is.
// DATUM_KIT_OUT is the vite config's, and so the preview's.
const kitOut = resolve(fileURLToPath(new URL('..', import.meta.url)), process.env.DATUM_KIT_OUT ?? '.svelte-kit');
const refused = noLevers(join(kitOut, 'output', 'client'));
if (refused) {
	console.error(refused);
	process.exit(1);
}

// On Linux the run is a child of scripts/reap.py, which reaps what the files
// orphan and ends what the run leaves (da_iy6sxy2g): in a CI job container
// each was a zombie for good, three a file. Without python3 it runs as it is.
if (process.platform === 'linux' && !process.env.DATUM_TEST_REAPED) {
	const reaped = spawn('python3', [fileURLToPath(new URL('reap.py', import.meta.url)), process.execPath, ...process.execArgv, ...process.argv.slice(1)], {
		stdio: 'inherit',
		env: { ...process.env, DATUM_TEST_REAPED: '1' }
	});
	for (const s of ['SIGINT', 'SIGTERM', 'SIGHUP']) process.on(s, () => reaped.kill(s));
	const code = await new Promise((resolve) => {
		reaped.on('error', () => resolve(null)); // no python3: the run goes on unreaped, below
		reaped.on('exit', (code, signal) => resolve(code ?? 128 + constants.signals[signal]));
	});
	if (code !== null) process.exit(code);
	console.log('test: no python3, so what the files orphan is not reaped here (da_iy6sxy2g)');
}

const args = process.argv.slice(2);
const flag = args.indexOf('--shard');
const spec = flag === -1 ? process.env.DATUM_TEST_SHARD : args.splice(flag, 2)[1];
if (flag !== -1 && spec === undefined) throw new Error('--shard wants an N/M after it');
const pattern = '--test-name-pattern=';
const names = args.filter((a) => a.startsWith(pattern)).map((a) => a.slice(pattern.length));
const testNamePatterns = names.length ? names : undefined;
const rest = args.filter((a) => !a.startsWith(pattern));
const file = rest.find((a) => a.endsWith('.test.mjs'));
const oneFile = file ? `; to run one file, in web/:\n    only=$(mktemp) && echo tests/${file.split('tests/').pop()} > $only && DATUM_TEST_ONLY=$only pnpm test` : '';
if (rest.length) throw new Error(`test.mjs takes --shard N/M and --test-name-pattern=RE, not ${rest.join(' ')}${oneFile}`);
const shard = parseShard(spec);

const cgroup = (f) => {
	try {
		return readFileSync(`/sys/fs/cgroup/${f}`, 'utf8');
	} catch {
		return undefined;
	}
};
const cpuStat = () =>
	Object.fromEntries(
		(cgroup('cpu.stat') ?? '')
			.trim()
			.split('\n')
			.map((l) => l.split(' '))
			.map(([k, v]) => [k, Number(v)])
	);
// The box's own ticks, `/proc/stat`'s `cpu` line, which no container hides:
// on a VM ship a lane is never throttled, so a slow suite is the hypervisor's
// STEAL (vCPU time another guest ran) or the box busy with more than the suite
// (da-ywyu5): user nice system idle iowait irq softirq steal.
const boxTicks = () => {
	try {
		return /^cpu +(.*)$/m.exec(readFileSync('/proc/stat', 'utf8'))[1].split(' ').map(Number);
	} catch {
		return []; // no /proc: not Linux
	}
};
// No `cpu.max` is the host's root cgroup, whose `cpu.stat` is every process's.
const max = cgroup('cpu.max');
const [quota, period] = (max ?? 'max').trim().split(' ');
const ratio = Number(quota) / Number(period); // NaN for `max`, or a read that is not two numbers
const lane = Number.isFinite(ratio) ? ratio : undefined;
const gib = (bytes) => `${(bytes / 2 ** 30).toFixed(1)} GiB`;
const memMax = Number(cgroup('memory.max')); // NaN for `max` or none
const memory = `${gib(totalmem())}${Number.isFinite(memMax) ? ` (cgroup memory.max ${gib(memMax)})` : ''}`;
// A fork past `pids.max` fails with EAGAIN (da-rf5em: run 7104, 12 files at once).
const pidsMax = cgroup('pids.max')?.trim();

const cores = Math.max(1, Math.min(availableParallelism(), Math.floor(lane ?? Infinity)));
// Read once: a run's concurrency is fixed at its start. The files the box's
// other live runs took count as load the average has not caught up with yet.
const load = loadavg()[0];
const override = process.env.DATUM_TEST_CONCURRENCY ? Number(process.env.DATUM_TEST_CONCURRENCY) : undefined;
let others = 0;
const concurrency = claim(join(tmpdir(), 'datum-web-suites'), (n) => filesAtOnce(cores, Math.max(load, 2 * (others = n)), 6, override));
console.log(
	`test: ${cores} cores${lane ? ` (cgroup cpu.max ${lane})` : ''} of ${cpus()[0]?.model.trim() ?? 'an unnamed CPU'}, ${memory}${pidsMax ? `, pids.max ${pidsMax} (pids.current ${cgroup('pids.current')?.trim()})` : ''}, load ${load.toFixed(1)}${others && !override ? `, ${others} file${others === 1 ? '' : 's'} of other runs` : ''} → ${concurrency} file${concurrency === 1 ? '' : 's'} at once${override ? ` (override ${override}${concurrency < Math.floor(override) ? ', capped by cores' : ''})` : ''}`
);
if (Number(process.versions.node.split('.')[0]) < 24)
	console.log(`test: node ${process.versions.node} cuts each FILE at 300 s, not each test; node 24 budgets the test (da-l5k9e)`);

// The same set the old `tests/**/*.test.mjs` glob matched, listed here so the
// shard can be taken from it — and so the run SAYS what it ran.
const listed = testFiles();
const debug = debugFile;
const skipDebug = process.env.CI && process.env.DATUM_TEST_DEBUG !== '1';
const all = skipDebug ? listed.filter((f) => !debug(f)) : listed;
if (skipDebug) console.log(`test: skipped under CI (DEBUG widgets): ${listed.filter(debug).join(' ')}`);
const flakesFile = process.env.DATUM_KNOWN_FLAKES || fileURLToPath(new URL('../../scripts/known-flakes.txt', import.meta.url));
// `<test> <issue>`, the rule scripts/nextest-retry.sh holds the file to as well.
const flakes = readFileSync(flakesFile, 'utf8').split('\n').map((l) => l.trim()).filter((l) => l && !l.startsWith('#')).map((l) => l.split(/\s+/));
for (const l of flakes) if (l.length !== 2) throw new Error(`${flakesFile} wants '<test> <issue>' lines; got: ${l.join(' ')}`);
const retry = new Map(flakes.filter(([t]) => t.startsWith('web/tests/')).map(([t, issue]) => [t.slice('web/'.length).split(':')[0], issue]));
const record = new URL('durations.json', import.meta.url);
const known = JSON.parse(readFileSync(record, 'utf8'));
const onlyList = process.env.DATUM_TEST_ONLY;
// Not passed on: a run a test starts (test-runner.test.mjs) takes its own files.
delete process.env.DATUM_TEST_ONLY;
const ranList = process.env.DATUM_TEST_RAN;
delete process.env.DATUM_TEST_RAN;
const only = onlyList && new Set(readFileSync(onlyList, 'utf8').split('\n').filter(Boolean));
const selected = all.filter((f) => !only || only.has(f));
const files = shardFiles(selected, shard, known);
if (only) console.log(`test: ${selected.length} of ${all.length} files, the ones this change reaches (${onlyList})`);
// The list scripts/fail-before.sh writes: its timeouts read as a red in a running job's log (da_rfan81vj).
if (only && /fail-before-web\/only$/.test(onlyList)) console.log("test: fail-before: these run on the PR's parent, where they are expected to fail; nothing here is a red");
if (process.env.DATUM_TEST_COVERAGE) {
	// Absolute, for the processes a test spawns somewhere else.
	process.env.DATUM_TEST_COVERAGE = resolve(process.env.DATUM_TEST_COVERAGE);
	mkdirSync(process.env.DATUM_TEST_COVERAGE, { recursive: true });
	process.env.NODE_OPTIONS = `${process.env.NODE_OPTIONS ?? ''} --import=${new URL('../tests/support/coverage.mjs', import.meta.url)}`;
	console.log(`test: recording what each file executes into ${process.env.DATUM_TEST_COVERAGE}`);
}
if (shard) {
	// Every shard's hand, so each leg's log shows the whole split (da_3a27yrr8).
	deal(selected, shard.total, known).forEach((h, i) => {
		console.log(`test: shard ${i + 1}/${shard.total}${i + 1 === shard.n ? ' (this run)' : ''} — ${h.files.length} of ${selected.length} files, ${Math.round(h.seconds)} s by durations.json:`);
		for (const f of h.files) console.log(`  ${f}`);
	});
}

const before = cpuStat();
const boxBefore = boxTicks();
// `memory.peak` counts the page cache, which grows into whatever the box has
// (16.7 GiB of the staging ship's 32 at four files, run 7051), so what the
// files themselves hold, anonymous memory, is sampled each second (da-7u6ig).
let anonPeak = 0;
// `pids.peak` and `pids.events` count from the job's start, the build's forks too,
// so the suite's own are sampled, and the forks refused counted from here.
const refusedForks = () => Number(/^max (\d+)$/m.exec(cgroup('pids.events') ?? '')?.[1] ?? 0);
const refusedBefore = refusedForks();
let pidsPeak = 0;
setInterval(() => {
	anonPeak = Math.max(anonPeak, Number(/^anon (\d+)$/m.exec(cgroup('memory.stat') ?? '')?.[1] ?? 0));
	pidsPeak = Math.max(pidsPeak, Number(cgroup('pids.current') ?? 0));
}, 1000).unref();
const t0 = Date.now();
const took = {};
const inside = {}; // ms of each file's top-level tests, by absolute path
process.exitCode = 1; // until the run's own summary says it passed
const bail = process.env.DATUM_TEST_BAIL === '0' ? Infinity : 3;
const failed = [];
const healed = new Set();
// `run()` starts the first `concurrency` files at once, and on node 22 their
// `test:dequeue` is emitted before it returns, so no listener sees it.
const started = new Set(files.slice(0, concurrency));
const hooked = new Set(); // files whose top-level hook failed
let stray = false; // a hook failure whose file's summary is still to come
let notRun;
const summarized = new Set(); // files whose own summary came
const execArgv = [
	'--import=data:text/javascript,process.stdout._handle.setBlocking(true)',
	'--no-maglev',
	'--no-concurrent-sparkplug'
];
const stop = new AbortController();
const stream = run({
	files,
	concurrency,
	signal: stop.signal,
	timeout: 300_000,
	forceExit: true,
	execArgv,
	testNamePatterns
});
// An aborted run still dequeues and completes every file, so what had
// started is read up to the abort and no further.
stream.on('test:dequeue', (t) => {
	if (t.nesting === 0 && files.includes(t.name) && !notRun) started.add(t.name);
});
const fail = (f) => {
	if (!notRun && !retry.has(f) && failed.push(f) >= bail) {
		notRun = files.filter((f) => !started.has(f));
		stop.abort();
	}
};
stream.on('test:complete', (t) => {
	if (t.nesting === 0 && t.file && !files.includes(t.name)) inside[t.file] = (inside[t.file] ?? 0) + t.details.duration_ms;
	if (t.nesting !== 0 || !files.includes(t.name)) return;
	if (ranList && !notRun) appendFileSync(ranList, `${t.name}\n`);
	took[t.name] = hooked.has(t.name) ? { ...t.details, passed: false } : t.details;
	if (!took[t.name].passed) fail(t.name);
});
stream.on('test:fail', (t) => {
	if (t.nesting === 0 && t.details.error?.failureType === 'hookFailed') stray = true;
});
stream.on('test:summary', (s) => {
	if (s.file === undefined && s.success) process.exitCode = 0;
	const f = s.file && relative(process.cwd(), s.file);
	if (f) summarized.add(f);
	if (!stray || !files.includes(f)) return;
	stray = false;
	hooked.add(f);
	// Its `test:complete` may have come first, as passed.
	if (took[f]?.passed) {
		took[f] = { ...took[f], passed: false };
		fail(f);
	}
});
// After the reporter's last line, so the summary is the run's tail.
const reporter = () => (process.stdout.isTTY ? new Spec() : tap);
const out = stream.compose(reporter());
out.pipe(process.stdout);
const silence = Number(process.env.DATUM_TEST_SILENCE_MS ?? 600_000);
let quiet;
const arm = () => {
	clearTimeout(quiet);
	quiet = setTimeout(() => {
		const waiting = files.filter((f) => started.has(f) && !(f in took));
		console.log(
			`test: nothing printed for ${silence / 1000} s, ` +
				(waiting.length
					? `waiting on ${waiting[0]} (started and unprinted: ${waiting.join(' ')}). Its tests and hooks are each cut at 300 s, so it is stuck outside them: its imports, its exit, or a process holding its stdout. Aborting.`
					: 'and no started file is unprinted: the stall is in the runner itself. Aborting.')
		);
		notRun ??= files.filter((f) => !started.has(f));
		stop.abort();
		// What holds a file's stdout holds this process too.
		setTimeout(() => process.exit(1), 5_000).unref();
	}, silence);
};
arm(); // from the start, not from the reporter's first byte
out.on('data', arm);
out.on('end', async () => {
	clearTimeout(quiet);
	// A file the runner never reported as its own is a red run, and says which.
	const missing = files.filter((f) => !(f in took));
	if (notRun) {
		process.exitCode = 1;
		console.log(`test: stopped ${failed.length < bail ? 'on the silence above' : `after ${bail} failed files (${failed.join(' ')})`}${notRun.length ? '; NOT RUN:' : ''}`);
		for (const f of notRun) console.log(`  ${f}`);
	}
	if (missing.length) {
		process.exitCode = 1;
		console.log(`test: ${missing.length} file${missing.length === 1 ? '' : 's'} never completed: ${missing.join(' ')}`);
	}
	// Read at the end: a file's `test:complete` comes as it finishes, its
	// summary only once the files before it have reported.
	const cut = files.filter((f) => took[f]?.passed && !summarized.has(f));
	for (const f of cut) took[f] = { ...took[f], passed: false };
	if (cut.length) {
		process.exitCode = 1;
		console.log(`test: ${cut.length} file${cut.length === 1 ? '' : 's'} cut short, some tests never reported: ${cut.join(' ')}`);
	}
	const red = Object.keys(took).filter((f) => !took[f].passed);
	if (!notRun && !missing.length) {
		for (const f of red) {
			let passed = false;
			let whole = false;
			const again = run({ files: [f], timeout: 300_000, forceExit: true, execArgv, testNamePatterns });
			again.on('test:summary', (s) => {
				if (s.file === undefined) passed = whole && s.success;
				else whole = true;
			});
			for await (const chunk of again.compose(reporter())) process.stdout.write(chunk);
			if (!passed) console.log(`test: web/${f} failed its retry too`);
			else if (retry.has(f)) console.log(`::warning::RETRIED web/${f} (${retry.get(f)})${process.env.GITHUB_RUN_NUMBER ? ` in run ${process.env.GITHUB_RUN_NUMBER}` : ''}: failed once, passed its retry`);
			else console.log(`flaky, unlisted: web/${f} (failed once, passed its retry; not in ${relative(process.cwd(), flakesFile)}, so this run stays red)`);
			if (passed) healed.add(f);
		}
		if (red.length && red.every((f) => healed.has(f) && retry.has(f))) process.exitCode = 0;
	}
	const ran = Object.entries(took).sort(([, a], [, b]) => b.duration_ms - a.duration_ms);
	console.log(`test: ${ran.length} files, slowest first (✗ failed or cut, ↻ failed and then passed its retry):`);
	for (const [f, d] of ran) console.log(`  ${(d.duration_ms / 1000).toFixed(1).padStart(6)} s ${d.passed ? ' ' : healed.has(f) ? '↻' : '✗'} ${f}`);
	// A test's `file` is where it was declared, so a file with no top-level test
	// of its own (act-taps-*, whose tests tests/support/taps.mjs declares) is
	// left out and named.
	const counted = ran.filter(([f]) => resolve(f) in inside);
	const outside = counted.map(([f, d]) => [f, (d.duration_ms - inside[resolve(f)]) / 1000]).sort(([, a], [, b]) => b - a);
	const total = (xs) => xs.reduce((a, [, s]) => a + s, 0).toFixed(0);
	console.log(
		`test: ${total(outside)} s of ${total(counted.map(([f, d]) => [f, d.duration_ms / 1000]))} s of file walls outside top-level tests` +
			` (process start, imports, after hooks, exit), the largest first` +
			(counted.length < ran.length ? `; not counted, no top-level test declared in it: ${ran.filter(([f]) => !(resolve(f) in inside)).map(([f]) => f).join(' ')}` : '') +
			':'
	);
	for (const [f, s] of outside.slice(0, 20)) console.log(`  ${s.toFixed(1).padStart(6)} s outside ${f}`);
	const wall = (Date.now() - t0) / 1000;
	const after = cpuStat();
	const peak = cgroup('memory.peak');
	const refused = refusedForks() - refusedBefore;
	if (max !== undefined) {
		const used = (after.usage_usec - before.usage_usec) / 1e6;
		console.log(
			`test: ${wall.toFixed(0)} s wall, lane CPU ${used.toFixed(0)} s = ${((100 * used) / wall).toFixed(0)}%` +
				`, throttled ${after.nr_throttled - before.nr_throttled} of ${after.nr_periods - before.nr_periods} periods` +
				` for ${((after.throttled_usec - before.throttled_usec) / 1e6).toFixed(1)} s` +
				(peak ? `, memory peak ${gib(Number(peak))}` : '') +
				(anonPeak ? `, anon peak ${gib(anonPeak)}` : '') +
				(pidsPeak ? `, pids peak ${pidsPeak} of ${pidsMax}, ${refused} fork${refused === 1 ? '' : 's'} refused` : '')
		);
	}
	const box = boxTicks().map((t, i) => t - boxBefore[i]);
	const ticks = box.slice(0, 8).reduce((a, b) => a + b, 0);
	const pct = (t) => `${((100 * t) / ticks).toFixed(1)}%`;
	if (ticks > 0) console.log(`test: the box's ${cpus().length} CPUs over the run: busy ${pct(ticks - box[3] - box[4])}, iowait ${pct(box[4])}, steal ${pct(box[7])}`);
	if (process.env.DATUM_TEST_RECORD && !shard && !notRun && ran.length === all.length) {
		// A failed file's time is a lower bound: it keeps the larger of that and
		// what it took before, so a cut sorts first and an early failure stays put.
		// A failed file with no history stays out, unknown, so it starts first.
		const secs = ([f, d]) => [f, Math.round(Math.max(d.duration_ms / 1000, d.passed ? 0 : (known[f] ?? 0)))];
		const kept = ran.filter(([f, d]) => d.passed || f in known);
		writeFileSync(record, JSON.stringify(Object.fromEntries(kept.map(secs)), null, '\t') + '\n');
		console.log(`test: wrote ${record.pathname}`);
	}
});
