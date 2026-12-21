// Which test files THIS run takes — the arithmetic, alone, so a test can
// import it without spawning the suite (the shape `concurrency.mjs` has).
//
// A shard is `N/M`, by file and never by test: each file is its own Chromium
// and its own `before(startApp)`, so splitting a file only adds to the sum
// (da-buqa). CI's web job runs each on a ship of its own (da_3a27yrr8).
//
// BALANCED BY TIME, not by count: the files the run selected, longest first by
// `durations.json` (a file it does not know first, weighed at the suite's
// median; ties by path), each dealt to the shard with the least total so far,
// the lower shard on a tie. A pure function of (files, durations, M), so every
// leg of a matrix deals the same hands from the same selection.
//
// HOW MANY shards is the gate's, by the same times (`shardList`): the
// selection's seconds over the leg's concurrency, a leg each LEG_SECONDS, at
// most MOST_SHARDS. Both are tuned, not derived (vividn, 2026-12-21): each leg
// pays its own checkout, install and build, so a leg's tests should stay at
// least ~3× that. #2678's `ci/estimate/web-K` and `ci/actual/web-K` are what
// to tune them by.
//
//   node scripts/shard.mjs <durations.json> <concurrency> [<web.tests>]
// prints the gate's list, `["1/2","2/2"]`: every test file, or those listed.

import { readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { median } from './median.mjs';

export const LEG_SECONDS = 15 * 60;
export const MOST_SHARDS = 4;

/** Parse `N/M`. Returns undefined for undefined/empty; throws on nonsense. */
export function parseShard(spec) {
	if (spec === undefined || spec === '') return undefined;
	const m = /^(\d+)\/(\d+)$/.exec(String(spec).trim());
	const n = m && Number(m[1]);
	const total = m && Number(m[2]);
	if (!m || n < 1 || total < 1 || n > total) {
		throw new Error(`--shard wants N/M with 1 <= N <= M, not ${JSON.stringify(spec)}`);
	}
	return { n, total };
}

/** The M hands: `{ files, seconds }` each, in the order they run. */
export function deal(files, total, durations) {
	const mid = median(Object.values(durations));
	const secs = (f) => durations[f] ?? mid;
	const first = (f) => durations[f] ?? Infinity;
	const hands = Array.from({ length: total }, () => ({ files: [], seconds: 0 }));
	const order = [...files].sort((a, b) => first(b) - first(a) || (a < b ? -1 : a > b ? 1 : 0));
	for (const f of order) {
		const hand = hands.reduce((least, h) => (h.seconds < least.seconds ? h : least));
		hand.files.push(f);
		hand.seconds += secs(f);
	}
	return hands;
}

/** The files of shard N/M, in the order they run. `undefined` shard = all of them, as 1/1. */
export function shardFiles(files, shard, durations) {
	return deal(files, shard?.total ?? 1, durations)[(shard?.n ?? 1) - 1].files;
}

/** The matrix: `N/M` for each of M = ⌈seconds ÷ concurrency ÷ LEG_SECONDS⌉ legs, 1 to MOST_SHARDS. */
export function shardList(files, durations, concurrency) {
	const { seconds } = deal(files, 1, durations)[0];
	const m = Math.min(MOST_SHARDS, Math.max(1, Math.ceil(seconds / concurrency / LEG_SECONDS)));
	return Array.from({ length: m }, (_, i) => `${i + 1}/${m}`);
}

/** Every test file, `tests/….test.mjs`, sorted. */
export const testFiles = () =>
	readdirSync('tests', { recursive: true, encoding: 'utf8' })
		.filter((f) => f.endsWith('.test.mjs'))
		.map((f) => `tests/${f}`)
		.sort();

/** A DEBUG widget's file, which CI skips. */
export const debugFile = (f) => /^tests\/debug[^/]*\.test\.mjs$/.test(f);

if (process.argv[1] === fileURLToPath(import.meta.url)) {
	const [durations, concurrency, only] = process.argv.slice(2);
	const files = only ? readFileSync(only, 'utf8').split('\n').filter(Boolean) : testFiles().filter((f) => !debugFile(f));
	console.log(JSON.stringify(shardList(files, JSON.parse(readFileSync(durations, 'utf8')), Number(concurrency))));
}
