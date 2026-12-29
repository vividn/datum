// datum.day syncs with every member at once (da_vyivb6v4): each up is online together, a catch-up is split over them
// by how fast each answers, and one gone mid-way costs only its chunk.

import test, { after, before } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp } from './support/app.mjs';
import { backup, countOf, nativeCopy, pairWith, relayed, startRelay, verifyOf, withWallClock } from './support/sync.mjs';
import { until } from './support/until.mjs';

let relay;
before(async () => {
	await startApp();
	relay = await startRelay();
});
after(async () => {
	await relay?.stop();
	await stopApp();
});

/** The most members online at once, sampled by the page as its sync state changes. */
const watchOnline = (app) =>
	app.page.evaluate(() => {
		window.__online = 0;
		setInterval(() => {
			const peers = Object.values(window.datum.sync.states().datum?.peers ?? {});
			window.__online = Math.max(window.__online, peers.filter((p) => p.reach === 'online').length);
		}, 20);
	});

test('three members up are all online at once', async () => {
	const copies = await Promise.all([0, 1, 2].map(() => nativeCopy(relay)));
	const [a, ...rest] = copies;
	try {
		await withWallClock(
			async (app) => {
				assert.equal((await pairWith(app, a)).verified, true);
				for (const c of rest) {
					const t = await app.page.evaluate(() => window.datum.sync.offer('datum'));
					const joined = await c.run(['sync', 'chain', 'join', t]);
					assert.equal(joined.code, 0, joined.stderr);
				}
				// Slow enough that a session with one is still open as the next begins.
				for (const c of copies) c.spawn(['sync', 'run'], { DATUM_SYNC_TEST_APPLY_DELAY_MS: '1500' });
				await until(
					() => app.page.evaluate(() => Object.values(window.datum.sync.states().datum?.peers ?? {}).filter((p) => p.reach !== 'offline').length),
					(n) => n === 3,
					60_000
				);
				await watchOnline(app);
				await app.run(['occur', 'tea', '-y', '-t', '0800']);
				await until(() => Promise.all(copies.map((c) => c.count('tea'))), (n) => n.every((x) => x === 1), 60_000);
				assert.equal(await app.page.evaluate(() => window.__online), 3);
			},
			{ prepare: relayed(relay), syncTimeout: 20 }
		);
	} finally {
		await Promise.all(copies.map((c) => c.close()));
	}
});

/** A page, and two native copies holding `n` entries it lacks, joined and down: `fn(app, a, b)`. */
async function behindTwo(n, fn) {
	const [a, b] = await Promise.all([nativeCopy(relay), nativeCopy(relay)]);
	try {
		await withWallClock(
			async (app) => {
				assert.equal((await pairWith(app, a)).verified, true);
				const t = await app.page.evaluate(() => window.datum.sync.offer('datum'));
				const joined = await b.run(['sync', 'chain', 'join', t]);
				assert.equal(joined.code, 0, joined.stderr);
				const restored = await a.run(['db', 'restore', '-', '--merge'], backup(n));
				assert.equal(restored.code, 0, restored.stderr);
				const ops = await a.run(['sync', 'pipe', 'ops', '--since', (await b.run(['sync', 'pipe', 'vector'])).stdout]);
				assert.equal((await b.run(['sync', 'pipe', 'apply'], ops.stdout)).code, 0);
				await fn(app, a, b);
			},
			{ prepare: relayed(relay), syncTimeout: 15 }
		);
	} finally {
		await Promise.all([a.close(), b.close()]);
	}
}

/** What the native copy whose `sync run` said `out` sent, its sessions summed. */
const sent = (out) => [...`${out.stdout}${out.stderr}`.matchAll(/(?:: |and )sent (\d+)/g)].reduce((n, m) => n + Number(m[1]), 0);

test('of a slow and a fast member, the fast one brings the most of a catch-up, and each op comes about once', async () => {
	const n = 3000;
	await behindTwo(n, async (app, a, b) => {
		// Both up before the page may pull from either.
		await app.run(['sync', 'pause']);
		const [slow, fast] = [a.spawn(['sync', 'run'], { DATUM_SYNC_TEST_SEND_DELAY_MS: '10' }), b.spawn(['sync', 'run'])];
		await until(() => [slow, fast].every((r) => /is up/.test(r.stderr)), Boolean);
		await app.run(['sync', 'resume']);
		await until(() => verifyOf(app), async (h) => h === (await b.verify()), 90_000);
		await until(() => sent(slow) > 0 && sent(fast) > 0, Boolean, 60_000);
		console.log(`# of ${n} ops the slow sent ${sent(slow)}, the fast ${sent(fast)}`);
		assert.ok(sent(fast) > 2 * sent(slow), `slow ${sent(slow)}, fast ${sent(fast)}`);
		assert.ok(sent(slow) + sent(fast) < 1.5 * n, `slow ${sent(slow)}, fast ${sent(fast)}`);
	});
});

test('one of two members gone mid-sync: the page finishes from the other, with nothing lost or doubled', async () => {
	const n = 3000;
	await behindTwo(n, async (app, a, b) => {
		await app.run(['sync', 'pause']);
		const runs = [a, b].map((c) => c.spawn(['sync', 'run'], { DATUM_SYNC_TEST_SEND_DELAY_MS: '3' }));
		await until(() => runs.every((r) => /is up/.test(r.stderr)), Boolean);
		await app.run(['sync', 'resume']);
		const held = async () => (await Promise.all(['tea', 'mood', 'work'].map((f) => countOf(app, f)))).reduce((x, y) => x + y);
		await until(held, (h) => h > 0, 60_000);
		runs[0].child.kill('SIGKILL');
		assert.ok((await held()) < n, 'it was still under way');
		await until(held, (h) => h === n, 90_000);
		assert.equal(await verifyOf(app), await b.verify());
	});
});
