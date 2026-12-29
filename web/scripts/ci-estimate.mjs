// How long a PR's CI job should take (da_oslbc4fu), published for the town's board as a commit status that
// never gates anything: `ci/estimate/<job>`, always `success`, its description space-separated `key=value`.
//
//   fold OLD.json OUT.json COHORT=SAMPLES[,LIST]… [--tail JOB]   testmap.yml's staging run: each test's seconds
//       (a nextest JUnit .xml, or a {name: seconds} .json), the last RUNS kept a test; LIST, `cargo nextest list
//       --message-format json`, names the tests that exist, so one with no result keeps its times; with --tail, from the
//       last RUNS staging commits' `ci/actual/JOB` statuses the median tail_s, and the median scale, tests_s
//       as run over raw_s as estimated: the times come from testmap.yml's instrumented run, which runs long.
//       That ratio also moves with how many tests run at once, so `scales` keeps one a parallelism, from those
//       commits and the heads of the last RUNS PRs updated (da_22fpfwpr)
//   estimate TIMES.json PARALLEL SETUP_S COHORT=LIST[,LIST]|ALL|NONE…   prints the description
//   run TIMES.json DURATIONS.json PARALLEL GATE_S SHARDS LIST[,LIST]|ALL|NONE   the gate's, from the repo's
//       root: the whole run's description, `ci/estimate/run` (see `runEstimate`), SHARDS the gate's JSON list of
//       legs, with cargo's and web's medians from staging's runs
//   post JOB DESCRIPTION   posts `ci/estimate/JOB` on SHA as `success` (TOKEN, SERVER, REPO from the env)
//   actual JOB   posts `ci/actual/JOB`, the job as it ran: setup_s to the estimate (CI_TSEL, from CI_T0), the
//       test steps' CI_TESTS seconds, tail_s the rest of it to now, the estimate's raw_s and parallel (CI_ESTIMATE), and
//       ship= the runner that ran it ($SHIP, set in the runner's env, else $RUNNER_NAME), by which the board
//       learns a factor per ship type
//       (a test step adds to CI_TESTS only once CI_TSEL is set: one before the estimate is setup, which setup_s
//       measures; test seconds longer than the time since CI_TSEL are a broken measurement, and post nothing)
//
// TIMES.json is `{ tail_s, scale, scales: { parallel: scale }, cohorts: { cohort: { test: [seconds…] } } }`: a test's time is its samples'
// median, one with none yet its cohort's median. A cohort runs PARALLEL tests at once, and no faster than its
// longest; their sum, raw_s, times its parallelism's scale (else `scale`, else 1) is tests_s. matched= counts the picked tests
// that have a time, so a name the times spell otherwise shows as a gap between it and selected=.
//
// Under DATUM_TEST_SHARD=N/M with M>1 (the web job's matrix), the job is JOB-N, and the web pick is that
// shard's files alone, dealt as test.mjs deals them: its selection, then shard.mjs's `shardFiles` by durations.json.
import { readFileSync, readdirSync, writeFileSync, existsSync } from 'node:fs';
import { deal, debugFile, parseShard, shardFiles } from './shard.mjs';

export const RUNS = 20;

export const median = (xs) => {
	if (!xs.length) return 0;
	const s = [...xs].sort((a, b) => a - b);
	const m = s.length >> 1;
	return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2;
};

/** A run's {test: seconds}: nextest's JUnit (a name in several binaries runs in each, so their times add) or JSON. */
export function samplesOf(text) {
	if (!text.trimStart().startsWith('<')) return JSON.parse(text);
	const out = {};
	for (const [, attrs] of text.matchAll(/<testcase\b([^>]*)>/g)) {
		const name = /\bname="([^"]*)"/.exec(attrs)?.[1], time = /\btime="([^"]*)"/.exec(attrs)?.[1];
		if (name != null && time != null) out[name] = (out[name] ?? 0) + Number(time);
	}
	return out;
}

/** The job's name in its contexts: `web-2` for shard 2/3, `web` for 1/1 or none. */
export function jobOf(job, spec = process.env.DATUM_TEST_SHARD) {
	const shard = parseShard(spec);
	return shard && shard.total > 1 ? `${job}-${shard.n}` : job;
}

/** The pick cut to shard N/M's hand: `files` (test.mjs's sorted list) cut to the pick, dealt by `shardFiles` as test.mjs deals it. */
export function inShard(pick, files, spec, durations = {}) {
	const shard = parseShard(spec);
	if (!shard || shard.total === 1) return pick;
	const only = pick === 'ALL' ? undefined : new Set(pick);
	return shardFiles(files.filter((f) => !only || only.has(f)), shard, durations);
}

/** The history with this run's samples added, the last RUNS kept a test. With `listed`, {cohort: [test…]}, the
 * tests that exist at this commit (da_m9rwipbq): a listed test with a result takes it, one without keeps its
 * samples (a report missing, or cut short), and one not listed is dropped. A cohort with no list drops what its
 * run lacks, unless its run is empty: then it keeps its history. */
export function fold(old, runs, { tail_s = null, scale = null, scales = {} } = {}, listed = {}) {
	const cohorts = { ...(old?.cohorts ?? {}) };
	for (const [cohort, run] of Object.entries(runs)) {
		const names = listed[cohort] ?? (Object.keys(run).length ? Object.keys(run) : null);
		if (!names) continue;
		const had = cohorts[cohort] ?? {};
		cohorts[cohort] = Object.fromEntries(
			names
				.map((t) => [t, t in run ? [...(had[t] ?? []), Math.round(run[t] * 100) / 100].slice(-RUNS) : had[t]])
				.filter(([, xs]) => xs?.length)
		);
	}
	return { tail_s, scale, scales, cohorts };
}

/** The test names in `cargo nextest list --message-format json`, as its JUnit names them. */
export function listedOf(text) {
	return [...new Set(Object.values(JSON.parse(text)['rust-suites'] ?? {}).flatMap((s) => Object.keys(s.testcases ?? {})))];
}

/** The picked tests' seconds at PARALLEL, unscaled, and how many of them have a time. */
function rawOf(times, parallel, picks) {
	let raw_s = 0, selected = 0, matched = 0, of = 0;
	for (const [cohort, pick] of Object.entries(picks)) {
		const known = Object.fromEntries(Object.entries(times?.cohorts?.[cohort] ?? {}).map(([t, xs]) => [t, median(xs)]));
		const fallback = median(Object.values(known));
		const names = pick === 'ALL' ? Object.keys(known) : [...new Set(pick)];
		const secs = names.map((t) => known[t] ?? fallback);
		const sum = secs.reduce((a, b) => a + b, 0);
		raw_s += Math.max(sum / Math.max(1, parallel), ...secs, 0);
		selected += names.length;
		matched += names.filter((t) => t in known).length;
		of += Object.keys(known).length;
	}
	return { raw_s, selected, matched, of };
}

/** What turns raw_s at PARALLEL into seconds as run. */
const scaleOf = (times, parallel) => times?.scales?.[parallel] ?? times?.scale ?? 1;

/** The job's estimate as a status description. `picks` is {cohort: [test…] | 'ALL'}. */
export function estimate(times, parallel, setup_s, picks) {
	const { raw_s, selected, matched, of } = rawOf(times, parallel, picks);
	const tail_s = times?.tail_s ?? null, scale = scaleOf(times, parallel), tests_s = raw_s * scale;
	const r = Math.round;
	return [
		`estimate_s=${r(setup_s + tests_s + (tail_s ?? 0))}`,
		`setup_s=${r(setup_s)}`,
		`tests_s=${r(tests_s)}`,
		`tail_s=${r(tail_s ?? 0)}`,
		`raw_s=${r(raw_s)}`,
		`scale=${scale}`,
		// A full run says so, though no times yet name its tests.
		`selected=${Object.values(picks).length && Object.values(picks).every((p) => p === 'ALL') ? 'ALL' : selected}`,
		`matched=${matched}`,
		`of=${of}`,
		`parallel=${parallel}`,
		...(tail_s == null ? ['tail=none'] : []),
		...(times?.cohorts ? [] : ['durations=none'])
	].join(' ');
}

/** The verdict job's few steps, which post no `ci/actual` to learn it from. */
export const VERDICT_S = 30;

/**
 * The whole run's wall time: the gate so far, then the slowest of cargo (its median as staging ran it) and
 * the web legs, each setup + its tests × scale + tail, then the verdict. `files` is the web selection, dealt
 * into LEGS hands as test.mjs deals them; the slowest hand is the web's, never their sum. `cargo` and `web`
 * are `historyOf` their `ci/actual`s.
 */
export function runEstimate(times, durations, files, legs, parallel, gate_s, cargo, web) {
	const hands = deal(files, legs, durations).map((h) => rawOf(times, parallel, { web: h.files }).raw_s);
	const scale = scaleOf(times, parallel), r = Math.round;
	const web_s = Math.max(0, ...hands) * scale, setup_s = web.setup_s ?? 0, tail_s = web.tail_s ?? times?.tail_s ?? 0;
	// With no web selection a leg only builds what cargo's job builds too, so cargo's is the run's.
	const cargo_s = cargo.total_s ?? 0, leg_s = files.length ? setup_s + web_s + tail_s : 0;
	return [
		`estimate_s=${r(gate_s + Math.max(cargo_s, leg_s) + VERDICT_S)}`,
		`gate_s=${r(gate_s)}`,
		`legs=${legs}`,
		`web_s=${r(web_s)}`,
		`cargo_s=${r(cargo_s)}`,
		`setup_s=${r(setup_s)}`,
		`tail_s=${r(tail_s)}`,
		`scale=${scale}`,
		`verdict_s=${VERDICT_S}`,
		// Which side is a guess: no ci/actual to learn from, or no per-test times on `testmap` yet.
		...(cargo.total_s == null ? ['cargo_history=none'] : []),
		...(web.setup_s == null ? ['web_history=none'] : []),
		...(times?.cohorts?.web ? [] : ['times=none'])
	].join(' ');
}

const api = async (path, init = {}) => {
	const { TOKEN, SERVER, REPO } = process.env;
	const res = await fetch(`${SERVER.replace(/\/$/, '')}/api/v1/repos/${REPO}/${path}`, {
		...init,
		headers: { Authorization: `token ${TOKEN}`, 'Content-Type': 'application/json' }
	});
	if (!res.ok) throw new Error(`${path}: ${res.status}`);
	return res.json();
};

/** A status description's numbers, by key. */
const numbersOf = (d) => Object.fromEntries(d.split(' ').map((p) => p.split('=')).map(([k, v]) => [k, Number(v)]));

/** From `ci/actual/<job>` descriptions, each parallelism's tests_s over raw_s. Of the sums, not a median: in a
 * PR that picks few tests a fixed cost and raw_s's rounding make the ratio, which says little of a longer run. */
export function scalesOf(descriptions) {
	const sums = {};
	for (const { parallel, raw_s, tests_s } of descriptions.map(numbersOf)) {
		if (!(parallel > 0 && raw_s > 0 && tests_s > 0)) continue;
		const sum = (sums[parallel] ??= { raw_s: 0, tests_s: 0 });
		sum.raw_s += raw_s;
		sum.tests_s += tests_s;
	}
	return Object.fromEntries(Object.entries(sums).map(([p, s]) => [p, Math.round((s.tests_s / s.raw_s) * 100) / 100]));
}

/** From `ci/actual/<job>` descriptions, the medians of tail_s, setup_s and the whole (total_s), and of
 * tests_s / raw_s (scale), each null with none. */
export function historyOf(descriptions) {
	const tails = [], setups = [], totals = [], scales = [];
	for (const d of descriptions) {
		const kv = numbersOf(d);
		if (Number.isFinite(kv.tail_s)) tails.push(kv.tail_s);
		if (Number.isFinite(kv.setup_s)) setups.push(kv.setup_s);
		if ([kv.setup_s, kv.tests_s, kv.tail_s].every(Number.isFinite)) totals.push(kv.setup_s + kv.tests_s + kv.tail_s);
		if (kv.raw_s > 0 && kv.tests_s > 0) scales.push(kv.tests_s / kv.raw_s);
	}
	const m = (xs) => (xs.length ? median(xs) : null);
	return {
		tail_s: m(tails),
		setup_s: m(setups),
		total_s: m(totals),
		scale: scales.length ? Math.round(median(scales) * 100) / 100 : null
	};
}

/** Each job's `ci/actual` descriptions on these commits, in one walk. */
async function actualsOn(shas, jobs) {
	const found = Object.fromEntries(jobs.map((j) => [j, []]));
	for (const sha of shas) {
		// The newest of each context, a shard's (`web-2`) beside the job's own.
		const seen = new Set();
		for (const st of await api(`statuses/${sha}?limit=50`)) {
			const job = jobs.find((j) => new RegExp(`^ci/actual/${j}(-\\d+)?$`).test(st.context));
			if (!job || seen.has(st.context)) continue;
			seen.add(st.context);
			found[job].push(st.description);
		}
	}
	return jobs.map((j) => found[j]);
}

/** Staging's last RUNS commits. */
const stagingShas = async () => (await api(`commits?sha=staging&limit=${RUNS}&stat=false&verification=false&files=false`)).map((c) => c.sha);

/** The heads of the last RUNS PRs updated. */
const prShas = async () => (await api(`pulls?state=all&sort=recentupdate&limit=${RUNS}`)).map((p) => p.head.sha);

/** A status that never gates: `success`, whatever it says. */
async function post(context, description) {
	await api(`statuses/${process.env.SHA}`, { method: 'POST', body: JSON.stringify({ state: 'success', context, description }) });
	console.log(`${context}: ${description}`);
}

/** test.mjs's list of the web suite's files, run from the repo's root: sorted, the DEBUG files left out under CI. */
const webFiles = () =>
	readdirSync('web/tests', { recursive: true, encoding: 'utf8' })
		.filter((f) => f.endsWith('.test.mjs'))
		.map((f) => `tests/${f}`)
		.sort()
		.filter((f) => !(process.env.CI && process.env.DATUM_TEST_DEBUG !== '1' && debugFile(f)));

/** `ALL`, or the tests the comma-separated list files name. */
const pickOf = (lists) => (lists === 'ALL' ? 'ALL' : lists.split(',').flatMap((f) => read(f).split('\n').filter(Boolean)));

const read = (p) => (existsSync(p) ? readFileSync(p, 'utf8') : '');

async function main([cmd, ...args]) {
	if (cmd === 'fold') {
		const [oldPath, out, ...rest] = args;
		const job = rest.includes('--tail') ? rest[rest.indexOf('--tail') + 1] : null;
		const runs = {}, listed = {};
		for (const a of rest.filter((a) => a.includes('='))) {
			const [cohort, paths] = [a.slice(0, a.indexOf('=')), a.slice(a.indexOf('=') + 1)];
			const [path, list] = paths.split(',');
			runs[cohort] = samplesOf(read(path) || '{}');
			if (!Object.keys(runs[cohort]).length) console.log(`::warning::${path} holds no test: cohort ${cohort} keeps its times`);
			if (list == null) continue;
			// Without the list, a test with no result could be gone or only unreported: fold nothing.
			listed[cohort] = listedOf(read(list) || '{}');
			if (!listed[cohort].length) throw new Error(`${list} lists no test: cohort ${cohort} not folded`);
		}
		const old = JSON.parse(read(oldPath) || 'null');
		// A history that cannot be read keeps the old one: none is only for no runs yet.
		const kept = { tail_s: old?.tail_s ?? null, scale: old?.scale ?? null, scales: old?.scales ?? {} };
		const learn = async () => {
			const [staging] = await actualsOn(await stagingShas(), [job]), [prs] = await actualsOn(await prShas(), [job]);
			return { ...historyOf(staging), scales: { ...kept.scales, ...scalesOf([...staging, ...prs]) } };
		};
		const history = job ? await learn().catch((e) => (console.log(`history for ${job} unread, kept: ${e.message}`), kept)) : {};
		writeFileSync(out, JSON.stringify(fold(old, runs, history, listed)) + '\n');
	} else if (cmd === 'estimate') {
		const [timesPath, parallel, setup, ...specs] = args;
		const picks = {};
		for (const s of specs) {
			const [cohort, lists] = [s.slice(0, s.indexOf('=')), s.slice(s.indexOf('=') + 1)];
			if (lists !== 'NONE') picks[cohort] = pickOf(lists);
		}
		if (picks.web && process.env.DATUM_TEST_SHARD) picks.web = inShard(picks.web, webFiles(), process.env.DATUM_TEST_SHARD, JSON.parse(read('web/scripts/durations.json') || '{}'));
		console.log(estimate(JSON.parse(read(timesPath) || 'null'), Number(parallel), Number(setup), picks));
	} else if (cmd === 'run') {
		const [timesPath, durationsPath, parallel, gate, shards, lists] = args;
		const legs = JSON.parse(shards || '["1/1"]').length;
		const pick = lists === 'NONE' ? [] : pickOf(lists), all = webFiles();
		const files = pick === 'ALL' ? all : all.filter((f) => new Set(pick).has(f));
		const none = { tail_s: null, setup_s: null, total_s: null };
		const [cargo, web] = await stagingShas().then((shas) => actualsOn(shas, ['cargo', 'web'])).then((found) => found.map(historyOf)).catch((e) => (console.error(`no history: ${e.message}`), [none, none]));
		const durations = JSON.parse(read(durationsPath) || '{}');
		console.log(runEstimate(JSON.parse(read(timesPath) || 'null'), durations, files, legs, Number(parallel), Number(gate), cargo, web));
	} else if (cmd === 'post') {
		await post(`ci/estimate/${jobOf(args[0])}`, args[1]);
	} else if (cmd === 'actual') {
		const { CI_T0, CI_TSEL, CI_TESTS } = process.env;
		const tests = Number(CI_TESTS ?? 0), from = Number(CI_TSEL), now = Math.round(Date.now() / 1000);
		if (tests > now - from) return console.log(`::warning::CI_TESTS ${tests} s outlasts the ${now - from} s since CI_TSEL: no ci/actual`);
		const ship = process.env.SHIP || process.env.RUNNER_NAME;
		const estimated = (process.env.CI_ESTIMATE ?? '').match(/\b(raw_s|parallel)=\d+/g) ?? [];
		await post(
			`ci/actual/${jobOf(args[0])}`,
			`setup_s=${from - Number(CI_T0)} tests_s=${tests} tail_s=${Math.max(0, now - from - tests)}` +
				estimated.map((p) => ` ${p}`).join('') +
				(ship ? ` ship=${ship}` : '')
		);
	} else throw new Error(`usage: ci-estimate.mjs fold|estimate|run|post|actual …`);
}

if (process.argv[1] === new URL(import.meta.url).pathname) await main(process.argv.slice(2));
