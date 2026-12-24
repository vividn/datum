// A browser copy catching up on a long chain, and the sync logs' account of where the time went (da_1s22oxyu).
//
// Usage:  DATUM_TEST_LEVERS=1 pnpm run build && cargo build --release -p datum-cli
//         node scripts/measure-sync.mjs [chromium|firefox] [entries] [path] [ms each run is made longer by]
//
// The profile is on disk, as a person's is: a private window's OPFS is another thing. The last argument stands in for a
// slow phone, whose every CLI run costs more whatever it does.

import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import * as playwright from 'playwright';
import { preview } from 'vite';
import { backup, nativeCopy, relayed, startRelay } from '../tests/support/sync.mjs';
import { until } from '../tests/support/until.mjs';

const [engine = 'chromium', entries = '20000', path = '/', slow = '0'] = process.argv.slice(2);
const server = await preview({ root: new URL('..', import.meta.url).pathname, logLevel: 'warn', preview: { host: '127.0.0.1', port: 0 } });
const relay = await startRelay();
const native = await nativeCopy(relay);
const profile = mkdtempSync(join(tmpdir(), 'measure-sync-'));
const context = await playwright[engine].launchPersistentContext(profile, { timezoneId: 'UTC' });
try {
	const seeded = await native.run(['db', 'restore', '-', '--merge', '--yes'], backup(Number(entries)));
	if (seeded.code) throw new Error(seeded.stderr);
	const invite = native.spawn(['sync', 'chain', 'invite']);
	const [, link] = await until(() => /datum sync chain join '([^']+)'/.exec(invite.stdout), Boolean);
	await relayed(relay)(context);
	await context.addInitScript((ms) => Number(ms) && localStorage.setItem('datum.syncRunMs', ms), slow);
	const page = await context.newPage();
	await page.goto(`${server.resolvedUrls.local[0]}${path.slice(1)}`);
	await page.waitForFunction(() => window.datum);
	const { took, got, log } = await page.evaluate(async (link) => {
		let log = [];
		new BroadcastChannel('datum-sync').onmessage = ({ data }) => (log = data.state?.log ?? log);
		const began = performance.now();
		const { got } = await window.datum.sync.connect('datum', link);
		const took = performance.now() - began;
		await new Promise((r) => setTimeout(r, 500));
		return { took, got, log: log.map((l) => l.text) };
	}, link);
	console.log(`${engine} ${path}, runs +${slow} ms: ${got} ops in ${(took / 1000).toFixed(1)} s, ${Math.round((got / took) * 1000)} ops/s\n  ${log.join('\n  ')}`);
} finally {
	await context.close();
	rmSync(profile, { recursive: true, force: true });
	await native.close();
	await relay.stop();
	server.httpServer.close();
}
process.exit();
