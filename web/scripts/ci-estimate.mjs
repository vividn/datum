// How long a PR's CI job should take (da_oslbc4fu), published for the town's board as a commit status that
// never gates anything: `ci/estimate/<job>`, always `success`, its description space-separated `key=value`.
//
//   fold OLD.json OUT.json COHORT=SAMPLES[,LIST]… [--tail JOB]   testmap.yml's staging run: each test's seconds
//       (a nextest JUnit .xml, or a {name: seconds} .json), the last RUNS kept a test; LIST, `cargo nextest list
//       --message-format json`, names the tests that exist, so one with no result keeps its times; with --tail, from the
//       last RUNS staging commits' `ci/actual/JOB` statuses the median tail_s, and the median scale, tests_s
//       as run over raw_s as estimated: the times come from testmap.yml's instrumented run, which runs long.
//   estimate TIMES.json PARALLEL SETUP_S COHORT=LIST[,LIST]|ALL|NONE…   prints the description
//   post JOB DESCRIPTION   posts `ci/estimate/JOB` on SHA as `success` (TOKEN, SERVER, REPO from the env)
//   actual JOB   posts `ci/actual/JOB`, the job as it ran: setup_s to the estimate (CI_TSEL, from CI_T0), the
//       test steps' CI_TESTS seconds, tail_s the rest of it to now, and the estimate's raw_s (CI_ESTIMATE)
//       (a test step adds to CI_TESTS only once CI_TSEL is set: one before the estimate is setup, which setup_s
//       measures; test seconds longer than the time since CI_TSEL are a broken measurement, and post nothing)
//
// TIMES.json is `{ tail_s, scale, cohorts: { cohort: { test: [seconds…] } } }`: a test's time is its samples'
// median, one with none yet its cohort's median. A cohort runs PARALLEL tests at once, and no faster than its
// longest; their sum, raw_s, times scale (1 with no history) is tests_s. matched= counts the picked tests
// that have a time, so a name the times spell otherwise shows as a gap between it and selected=.
//
// Under DATUM_TEST_SHARD=N/M with M>1 (the web job's matrix), the job is JOB-N, and the web pick is that
// shard's files alone, dealt as test.mjs deals them: its selection, then shard.mjs's `shardFiles` by durations.json.
import { readFileSync, readdirSync, writeFileSync, existsSync } from 'node:fs';
import { debugFile, parseShard, shardFiles } from './shard.mjs';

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
export function fold(old, runs, { tail_s = null, scale = null } = {}, listed = {}) {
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
	return { tail_s, scale, cohorts };
}

/** The test names in `cargo nextest list --message-format json`, as its JUnit names them. */
export function listedOf(text) {
	return [...new Set(Object.values(JSON.parse(text)['rust-suites'] ?? {}).flatMap((s) => Object.keys(s.testcases ?? {})))];
}

/** The job's estimate as a status description. `picks` is {cohort: [test…] | 'ALL'}. */
export function estimate(times, parallel, setup_s, picks) {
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
	const tail_s = times?.tail_s ?? null, scale = times?.scale ?? 1, tests_s = raw_s * scale;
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

const api = async (path, init = {}) => {
	const { TOKEN, SERVER, REPO } = process.env;
	const res = await fetch(`${SERVER.replace(/\/$/, '')}/api/v1/repos/${REPO}/${path}`, {
		...init,
		headers: { Authorization: `token ${TOKEN}`, 'Content-Type': 'application/json' }
	});
	if (!res.ok) throw new Error(`${path}: ${res.status}`);
	return res.json();
};

/** From `ci/actual/<job>` descriptions, the median tail_s and the median tests_s / raw_s, each null with none. */
export function historyOf(descriptions) {
	const tails = [], scales = [];
	for (const d of descriptions) {
		const kv = Object.fromEntries(d.split(' ').map((p) => p.split('=')).map(([k, v]) => [k, Number(v)]));
		if (Number.isFinite(kv.tail_s)) tails.push(kv.tail_s);
		if (kv.raw_s > 0 && kv.tests_s > 0) scales.push(kv.tests_s / kv.raw_s);
	}
	return {
		tail_s: tails.length ? median(tails) : null,
		scale: scales.length ? Math.round(median(scales) * 100) / 100 : null
	};
}

async function historyFor(job) {
	const found = [];
	for (const c of await api(`commits?sha=staging&limit=${RUNS}&stat=false&verification=false&files=false`)) {
		// The newest of each context, a shard's (`web-2`) beside the job's own.
		const seen = new Set();
		for (const st of await api(`statuses/${c.sha}?limit=50`)) {
			if (!new RegExp(`^ci/actual/${job}(-\\d+)?$`).test(st.context) || seen.has(st.context)) continue;
			seen.add(st.context);
			found.push(st.description);
		}
	}
	return historyOf(found);
}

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
		const kept = { tail_s: old?.tail_s ?? null, scale: old?.scale ?? null };
		const history = job ? await historyFor(job).catch((e) => (console.log(`history for ${job} unread, kept: ${e.message}`), kept)) : {};
		writeFileSync(out, JSON.stringify(fold(old, runs, history, listed)) + '\n');
	} else if (cmd === 'estimate') {
		const [timesPath, parallel, setup, ...specs] = args;
		const picks = {};
		for (const s of specs) {
			const [cohort, lists] = [s.slice(0, s.indexOf('=')), s.slice(s.indexOf('=') + 1)];
			if (lists === 'NONE') continue;
			picks[cohort] = lists === 'ALL' ? 'ALL' : lists.split(',').flatMap((f) => read(f).split('\n').filter(Boolean));
		}
		if (picks.web && process.env.DATUM_TEST_SHARD) picks.web = inShard(picks.web, webFiles(), process.env.DATUM_TEST_SHARD, JSON.parse(read('web/scripts/durations.json') || '{}'));
		console.log(estimate(JSON.parse(read(timesPath) || 'null'), Number(parallel), Number(setup), picks));
	} else if (cmd === 'post') {
		await post(`ci/estimate/${jobOf(args[0])}`, args[1]);
	} else if (cmd === 'actual') {
		const { CI_T0, CI_TSEL, CI_TESTS } = process.env;
		const tests = Number(CI_TESTS ?? 0), from = Number(CI_TSEL), now = Math.round(Date.now() / 1000);
		if (tests > now - from) return console.log(`::warning::CI_TESTS ${tests} s outlasts the ${now - from} s since CI_TSEL: no ci/actual`);
		const raw = /\braw_s=(\d+)/.exec(process.env.CI_ESTIMATE ?? '')?.[1];
		await post(
			`ci/actual/${jobOf(args[0])}`,
			`setup_s=${from - Number(CI_T0)} tests_s=${tests} tail_s=${Math.max(0, now - from - tests)}` + (raw ? ` raw_s=${raw}` : '')
		);
	} else throw new Error(`usage: ci-estimate.mjs fold|estimate|post|actual …`);
}

if (process.argv[1] === new URL(import.meta.url).pathname) await main(process.argv.slice(2));
