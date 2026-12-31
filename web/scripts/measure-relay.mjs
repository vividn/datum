// What a relay costs a first sync, between two native copies that reach each
// other through it alone (da_v3w6fn7k): docs/dev/relay-speed.md has the numbers
// and how to build the `datum` it needs, which binds no UDP and prints a
// `WIRE` line a round.
//
// Usage: DATUM_BIN=<that datum> node scripts/measure-relay.mjs <way>... [--entries N] [--round N]
//   a way: n0                    n0's public relays
//          local                 iroh-relay here
//          local+<ms>            the same, each connection to it that round trip away
//          local[+<ms>]@<bytes>  the same, each client limited to so many bytes/s, as a relay's own config can
// Ways run one after another, so none slows another.

import { spawn } from 'node:child_process';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { connect, createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { parseArgs } from 'node:util';
import { backup, freePort, nativeCopy, relayBinary } from '../tests/support/sync.mjs';
import { until } from '../tests/support/until.mjs';

const { values, positionals: ways } = parseArgs({
	allowPositionals: true,
	options: { entries: { type: 'string', default: '10000' }, round: { type: 'string', default: '1024' } }
});

/** `to`'s port, `ms` away there and back: each chunk goes on half of it after it came, in order, at any rate. */
function delayed(to, ms) {
	const later = (from, into) => {
		from.on('data', (chunk) => setTimeout(() => into.write(chunk), ms / 2));
		from.on('close', () => setTimeout(() => into.destroy(), ms / 2));
		from.on('error', () => {});
	};
	const server = createServer({ noDelay: true }, (a) => {
		const b = connect({ port: to, host: '127.0.0.1', noDelay: true });
		later(a, b);
		later(b, a);
	});
	return new Promise((resolve) => server.listen(0, '127.0.0.1', () => resolve(server)));
}

async function relay(way) {
	if (way === 'n0') return { stop() {} };
	const said = /^local(?:\+(\d+))?(?:@(\d+))?$/.exec(way);
	if (!said) throw new Error(`no such way: ${way}`);
	const [, ms, limit] = said;
	const dir = await mkdtemp(join(tmpdir(), 'datum-relay-'));
	const port = await freePort();
	const limits = limit ? `[limits.client.rx]\nbytes_per_second = ${limit}\n` : '';
	await writeFile(join(dir, 'relay.toml'), `http_bind_addr = "127.0.0.1:${port}"\nenable_metrics = false\n${limits}`);
	const proc = spawn(await relayBinary(), ['--dev', '--config-path', join(dir, 'relay.toml')], { stdio: 'ignore' });
	await until(() => fetch(`http://127.0.0.1:${port}`).then(() => true, () => false), Boolean);
	const far = ms && (await delayed(port, Number(ms)));
	return {
		url: `http://127.0.0.1:${far ? far.address().port : port}`,
		async stop() {
			far?.close();
			proc.kill();
			await rm(dir, { recursive: true, force: true });
		}
	};
}

for (const way of ways) {
	const at = await relay(way);
	const copies = [await nativeCopy(at), await nativeCopy(at)];
	const [a, b] = copies;
	try {
		// No bind: the patched build has no UDP, and one would give it a direct path.
		const env = { DATUM_SYNC_BIND: undefined, DATUM_SYNC_TEST_ROUND: values.round, DATUM_SYNC_TIMEOUT_S: '60' };
		const file = join(a.home, 'backup.jsonl');
		await writeFile(file, backup(Number(values.entries)));
		const restored = await a.run(['db', 'restore', file, '--yes']);
		if (restored.code) throw new Error(restored.stderr);
		const serving = a.spawn(['sync', 'chain', 'invite'], env);
		const said = await until(() => /datum sync chain join '([^']+)'/.exec(serving.stdout), Boolean, 30_000);
		const began = performance.now();
		const joined = await b.run(['sync', 'chain', 'join', said[1]], '', env);
		const took = (performance.now() - began) / 1000;
		const rounds = [...joined.stderr.matchAll(/WIRE round \d+: sent \d+ got (\d+) bytes (\d+) first (\d+) ms (\d+)/g)].map((m) => m.slice(1).map(Number));
		if (!joined.code && !rounds.length) throw new Error('no WIRE line: DATUM_BIN must name the build docs/dev/relay-speed.md makes');
		if (joined.code) throw new Error(`${joined.stdout}\n${joined.stderr}`);
		const sum = (i) => rounds.reduce((n, r) => n + r[i], 0);
		const full = rounds.filter(([got]) => got >= Number(values.round));
		const mid = (i) => full.map((r) => r[i]).sort((x, y) => x - y)[full.length >> 1];
		console.log(
			`${way}: ${sum(0)} changes, ${(sum(1) / 1e6).toFixed(1)} MB in ${rounds.length} rounds; session ${took.toFixed(1)} s, network ${(sum(3) / 1000).toFixed(1)} s, ` +
				`${Math.round(sum(1) / sum(3))} KB/s; a full round (median) ${mid(1)} bytes, first change after ${mid(2)} ms, all after ${mid(3)} ms`
		);
		// The sender's side of the path: the relay it took, the round trip between the copies, what was lost.
		for (const [, path] of serving.stderr.matchAll(/^PATH (.*)/gm))
			console.log(`  ${[/^\w+\([^)]*\)/, /\brtt: [^,]*/, /cwnd: \d+/, /congestion_events: \d+/, /lost_packets: \d+/].map((r) => r.exec(path)?.[0]).join(', ')}`);
	} finally {
		for (const c of copies) await c.close();
		await at.stop();
	}
}
