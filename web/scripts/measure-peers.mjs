// What several senders bring one copy at once (da_vyivb6v4): docs/dev/relay-speed.md has the numbers, and how to
// build the `datum` it needs. The senders hold the same history, the last copy none, in one chain.
//
// Usage: DATUM_BIN=<that datum> node scripts/measure-peers.mjs <way> [senders] [entries]
//   a way: n0       n0's public relays
//          direct   over UDP on this machine

import { writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { backup, freePort, nativeCopy } from '../tests/support/sync.mjs';
import { until } from '../tests/support/until.mjs';

const [way, senders = '2', entries = '1000'] = process.argv.slice(2);
if (way !== 'n0' && way !== 'direct') throw new Error(`${way}: n0 or direct`);
const copies = [];
/** `argv` run by copy `c`, or started; `direct`, on its own port. */
const env = (c) => ({ DATUM_SYNC_TIMEOUT_S: '60', ...(way === 'direct' ? { DATUM_SYNC_BIND: `127.0.0.1:${c.port}` } : {}) });
const ok = async (c, argv, stdin = '') => {
	const r = await c.run(argv, stdin, env(c));
	if (r.code) throw new Error(`${argv.join(' ')}: ${r.stdout}\n${r.stderr}`);
	return r;
};
try {
	for (let i = 0; i <= Number(senders); i++) copies.push(Object.assign(await nativeCopy({}), { port: await freePort() }));
	const [first, ...rest] = copies;
	for (const c of rest) {
		const serving = first.spawn(['sync', 'chain', 'invite'], env(first));
		const said = await until(() => /datum sync chain join '([^']+)'/.exec(serving.stdout), Boolean);
		await ok(c, ['sync', 'chain', 'join', said[1]]);
		await until(() => serving.child.exitCode, (code) => code !== null, 60_000);
	}
	const file = join(first.home, 'backup.jsonl');
	await writeFile(file, backup(Number(entries)));
	await ok(first, ['db', 'restore', file, '--merge', '--yes']);
	const last = rest.pop();
	for (const c of rest) {
		const since = (await ok(c, ['sync', 'pipe', 'vector'])).stdout;
		await ok(c, ['sync', 'pipe', 'apply'], (await ok(first, ['sync', 'pipe', 'ops', '--since', since])).stdout);
	}
	const runs = [first, ...rest].map((c) => c.spawn(['sync', 'run'], env(c)));
	await until(() => runs.every((r) => /is up/.test(r.stderr)), Boolean);
	// Time for each to reach the first, which tells the last where they are.
	await new Promise((r) => setTimeout(r, 3000));
	const began = performance.now();
	const { stdout, stderr } = await ok(last, ['sync']);
	const took = (performance.now() - began) / 1000;
	const bytes = [...stderr.matchAll(/WIRE round \d+: sent \d+ got \d+ bytes (\d+)/g)].reduce((n, m) => n + Number(m[1]), 0);
	console.log(`${way}, ${senders} sending: ${took.toFixed(1)} s, ${(bytes / 1e6).toFixed(2)} MB received; got ${[...stdout.matchAll(/got (\d+)/g)].map((m) => m[1]).join(' + ')}`);
} finally {
	for (const c of copies) await c.close();
}
process.exit(0);
