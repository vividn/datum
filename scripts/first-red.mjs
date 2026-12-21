#!/usr/bin/env node
// THE FIRST RED, AS IT HAPPENS (da_pko55211; vividn, 2026-12-17: «if that test
// failed so long ago, couldn't we have been informed earlier?»). A test step
// runs its suite under this, which passes on every line the suite prints
// (stdout and stderr as one, each line ended by a newline) and, at
// the suite's first failure, posts a `ci/first-red` failure status on the head
// naming the test and where it failed, while the run goes on to its own
// verdict. Read: TAP's `not ok` (pnpm test) with its `location:`, and
// nextest's `FAIL [`, `TIMEOUT [`, `SIGSEGV [`… with the `panicked at` under
// it. CI retries every failed test once and only a test scripts/known-flakes.txt
// lists may pass green on its retry (da_bop9hspo), so any other first failure,
// `TRY 1 FAIL` too, is a red run already; a listed test is red only when its
// retry fails too, which the suite's own verdict says. A TODO or SKIP is none.
// Once a job: it appends FIRST_RED=1 to $GITHUB_ENV and does nothing where
// that is set. The command runs without RED_TOKEN, so no test reads it, and
// its exit status is this one's. ci.yml's verdict job takes the red back.
//
//   RED_TOKEN=… RED_STATUSES=<api statuses url> RED_TARGET=<run url> node scripts/first-red.mjs <cmd> [args…]
import { appendFileSync, readFileSync } from 'node:fs';
import { relative } from 'node:path';
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';

const { RED_TOKEN, RED_STATUSES, RED_TARGET = '', GITHUB_ENV } = process.env;

const post = async (state, description) => {
	if (!RED_TOKEN || !RED_STATUSES) return console.log(`first-red: ${state}: ${description} (no RED_TOKEN or RED_STATUSES, not posted)`);
	try {
		const res = await fetch(RED_STATUSES, {
			method: 'POST',
			headers: { Authorization: `token ${RED_TOKEN}`, 'Content-Type': 'application/json' },
			body: JSON.stringify({ state, context: 'ci/first-red', description: description.slice(0, 250), target_url: RED_TARGET }),
			signal: AbortSignal.timeout(20_000)
		});
		console.log(res.ok ? `first-red: posted ${state}: ${description}` : `::warning::first-red: the forge answered ${res.status} to ci/first-red`);
	} catch (e) {
		console.log(`::warning::first-red: could not post ci/first-red (${e.message})`);
	}
};

const flakesFile = process.env.DATUM_KNOWN_FLAKES || new URL('known-flakes.txt', import.meta.url);
const flakes = readFileSync(flakesFile, 'utf8').split('\n').filter((l) => !/^\s*(#|$)/.test(l)).map((l) => l.trim().split(/\s+/)[0].replace(/:\d+$/, ''));
const root = process.env.GITHUB_WORKSPACE ?? process.cwd();
let done = process.env.FIRST_RED === '1';
let pending; // { kind, name, first }: a failure whose location is still to come
let posting = Promise.resolve();

const red = (name, where) => {
	const listed = pending.kind === 'tap' ? flakes.includes(where?.replace(/(:\d+)+$/, '')) : pending.first && flakes.includes(name.split(' ').at(-1));
	pending = undefined;
	if (listed) return;
	done = true;
	if (GITHUB_ENV) appendFileSync(GITHUB_ENV, 'FIRST_RED=1\n');
	posting = post('failure', `${name}${where ? ` at ${where}` : ''} failed; the run goes on`);
};

const nextest = /^\s*(TRY (\d+) )?(FAIL|TIMEOUT|ABORT|SIG[A-Z]+) \[[^\]]*\]( \(\d+\/\d+\))? (.+)$/;
const status = /^\s*(TRY \d+ )?[A-Z][A-Z0-9]* \[ *[0-9.]+m?s\]/;
const { RED_TOKEN: _, ...env } = process.env;
const child = spawn('sh', ['-c', '"$@" 2>&1', 'sh', ...process.argv.slice(2)], { env, stdio: ['inherit', 'pipe', 'inherit'] });
const lines = createInterface({ input: child.stdout, crlfDelay: Infinity });
// A process the command left holding its stdout would hold this one too.
const exited = new Promise((ok) => child.on('exit', (code) => ok(code ?? 1)).on('error', () => ok(127)));
exited.then(() => setTimeout(() => lines.close(), 5_000).unref());
for await (const raw of lines) {
	process.stdout.write(raw + '\n');
	if (done) continue;
	const line = raw.replace(/\x1b\[[0-9;]*m/g, '');
	if (pending?.kind === 'tap') {
		const loc = /^\s*location: '(.+?)'$/.exec(line)?.[1];
		if (loc) red(pending.name, relative(root, loc));
		else if (/^\s*\.\.\.$/.test(line)) red(pending.name);
		continue;
	}
	if (pending?.kind === 'cargo') {
		const loc = / panicked at (\S+?):?$/.exec(line)?.[1];
		if (loc) red(pending.name, loc);
		else if (status.test(line)) red(pending.name);
		continue;
	}
	const tap = /^\s*not ok \d+ - (.*)$/.exec(line);
	if (tap && !/ # (TODO|SKIP)\b/i.test(tap[1])) pending = { kind: 'tap', name: tap[1] };
	const n = nextest.exec(line);
	if (n) pending = { kind: 'cargo', name: n[5].trim(), first: n[2] === '1' };
}
if (pending) red(pending.name);
await posting;
process.exit(await exited);
