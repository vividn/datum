// datum.day on Firefox (da_r50fo0he). vividn's Firefox PWA never synced: it
// applied its first round, 256 ops, and stopped, the Sync pane saying «iroh
// relay not connected» and no reason anywhere, where his Brave synced the same
// chains. Nothing in the suite ran Firefox. So a fresh Firefox copy joins a
// chain of a few thousand entries and must hold every one, and whatever stops
// a sync is said in the Sync pane in words: an apply that fails, a relay the
// endpoint does not hold.

import test, { after, before } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp } from './support/app.mjs';
import { backup, countOf, nativeCopy, pairWith, relayed, startRelay, withWallClock } from './support/sync.mjs';
import { FIREFOX, noFirefox } from './support/firefox.mjs';
import { until } from './support/until.mjs';

const ENTRIES = 3000;
const PANE = 'section.pane[data-title="sync"]';
/** The sync logs' newest line of trouble `what` (da_xjct6cm1): the logs opened, if they are not. */
async function trouble(app, what) {
	const logs = app.page.locator(`${PANE} .logs`);
	if (!(await logs.count())) await app.page.locator(`${PANE} header`).getByRole('button', { name: /^sync logs/ }).click();
	return logs.locator(`[data-sync-trouble="${what}"]`).last();
}
/** The logs closed again, on the widget. */
const back = (app) => app.page.locator(`${PANE} .logs`).getByRole('button', { name: 'Back' }).click();

let relay;
before(async () => {
	await startApp();
	relay = await startRelay();
});
after(async () => {
	await relay?.stop();
	await stopApp();
});

test(`Firefox: a fresh copy joining a chain of ${ENTRIES} entries holds every one`, { skip: noFirefox }, async () => {
	const native = await nativeCopy(relay);
	try {
		const restored = await native.run(['db', 'restore', '-', '--merge', '--yes'], backup(ENTRIES));
		assert.equal(restored.code, 0, restored.stderr);
		await withWallClock(
			async (app) => {
				const joined = await pairWith(app, native);
				assert.equal(joined.verified, true, JSON.stringify(joined));
				assert.ok(joined.got > 256, `got ${joined.got}: more than the first round`);
				assert.equal(await countOf(app, 'tea'), ENTRIES / 3);
				assert.equal(await app.run(['sync', 'pipe', 'verify']).then((r) => r.stdout), await native.verify());
			},
			{ prepare: relayed(relay), ...FIREFOX }
		);
	} finally {
		await native.close();
	}
});

for (const [name, engine] of [['chromium', {}], ['Firefox', FIREFOX]])
	test(`${name}: an apply that fails, and a relay not held, say why in the Sync pane`, { skip: engine.engine && noFirefox }, async () => {
		// A relay of its own, which the test takes down.
		const own = await startRelay();
		const native = await nativeCopy(own);
		try {
			await withWallClock(
				async (app) => {
					await app.page.evaluate(() => localStorage.setItem('datum.syncReachableMs', '2000'));
					assert.equal((await pairWith(app, native)).verified, true);
					await app.goto('/sync?db=datum');
					await app.page.locator(`${PANE} .links li.relay[data-relay="connected"]`).waitFor();
					assert.equal(await app.page.locator(`${PANE} header .alarm`).count(), 0, 'nothing wrong, no «!»');

					// A session's apply fails, as a phone's might: the session it ends says why, in the logs, and the «!» says to look.
					native.spawn(['sync', 'run']);
					await app.page.evaluate(() => localStorage.setItem('datum.syncFailApply', ''));
					await native.run(['occur', 'tea', '-y', '-t', '0800']);
					await app.page.locator(`${PANE} header .alarm`).waitFor({ timeout: 60_000 });
					const failed = await trouble(app, 'session');
					assert.match(await failed.innerText(), /^last sync (with \S+ )?failed: .*failed by datum\.syncFailApply/);
					assert.equal(await countOf(app, 'tea'), 0);

					// A session that ends well is the newest line then: the page's write pushes.
					await app.page.evaluate(() => (localStorage.setItem('datum.syncRunMs', '1200'), localStorage.removeItem('datum.syncFailApply')));
					await app.run(['occur', 'coffee', '-y', '-t', '0900']);
					await until(() => app.page.locator(`${PANE} .logs li`).last().innerText(), (t) => / sent \d+.*, got \d+/.test(t), 60_000);
					await until(() => countOf(app, 'tea'), (n) => n === 1);
					// A round that took a second says where its time went (da_1s22oxyu).
					assert.match((await app.page.locator(`${PANE} .logs li`).allInnerTexts()).join('\n'), /round 1: got \d+ \([\d.]+ MB\), sent \d+ in [\d.]+ s, \d+ ops\/s, \d+ runs: .*queue 1\.\d s/);
					await app.page.evaluate(() => localStorage.removeItem('datum.syncRunMs'));
					await back(app);

					await own.stop();
					await app.page.locator(`${PANE} .links li.relay[data-relay="not connected"]`).waitFor({ timeout: 60_000 });
					const relayLine = await trouble(app, 'relay');
					await relayLine.waitFor({ timeout: 60_000 });
					const said = await relayLine.innerText();
					console.log(`# ${name}: ${said}`);
					assert.match(said, /^relay: \S/);
				},
				{ prepare: relayed(own), ...engine }
			);
		} finally {
			await native.close();
			await own.stop();
		}
	});

// da_cnxxgkab: vividn's copy stalled in round 0, its `sync handshake` unrun for 300 s. A session's run
// waited behind the panes, and panes that ask again as fast as they are drawn (a big history, a phone)
// never let the queue drain. Here four of them ask without end, each argv new so no answer is kept.
test('Firefox: a session goes on while the panes keep asking', { skip: noFirefox }, async () => {
	const native = await nativeCopy(relay);
	try {
		assert.equal((await native.run(['db', 'restore', '-', '--merge', '--yes'], backup(300))).code, 0);
		await withWallClock(
			async (app) => {
				assert.equal((await pairWith(app, native)).verified, true);
				await app.page.evaluate(() => {
					window.asking = true;
					for (let i = 0, n = 0; i < 4; i++)
						(async () => {
							// run.ts's `run(argv, stdin, onStderr, key, stage, env, pane)`: a pane's refresh, keyed.
							while (window.asking) await window.datum.runQuiet(['tail', 'tea', '--json', '-n', String(10 + (n++ % 50))], undefined, undefined, `asks:${i}`, undefined, undefined, true);
						})();
				});
				native.spawn(['sync', 'run']);
				await native.run(['occur', 'tea', '-y', '-t', '0800']);
				await until(() => countOf(app, 'tea'), (n) => n === 101, 60_000);
				await app.page.evaluate(() => (window.asking = false));
			},
			{ prepare: relayed(relay), ...FIREFOX }
		);
	} finally {
		await native.close();
	}
});

// da_t1l3aj6d: vividn's phone stopped at 257 ops, a first round's 256 and a purge's word. Each op made after
// `sync chain purge --data` names every member's purged ops, and the copy waited for good on those of a
// member that has written nothing since. Any browser, and a native copy too, did: here the panes ask meanwhile.
for (const [name, engine] of [['chromium', {}], ['Firefox', FIREFOX]])
	test(`${name}: a copy joining after a purge holds what was logged since, past 257 ops`, { skip: engine.engine && noFirefox }, async () => {
		const [native, silent] = [await nativeCopy(relay), await nativeCopy(relay)];
		const ok = async (copy, argv) => {
			const r = await copy.run(argv);
			assert.equal(r.code, 0, r.stderr);
		};
		try {
			const invite = native.spawn(['sync', 'chain', 'invite']);
			const [, link] = await until(() => /datum sync chain join '([^']+)'/.exec(invite.stdout), Boolean);
			await ok(silent, ['sync', 'chain', 'join', link]);
			await ok(silent, ['occur', 'gone', '-y', '-t', '0800']);
			const run = native.spawn(['sync', 'run']);
			await ok(silent, ['sync']);
			await until(() => native.count('gone'), (n) => n === 1);
			run.child.kill();
			await ok(native, ['sync', 'chain', 'purge', '--data', '--yes']);
			const fields = Array.from({ length: 50 }, (_, i) => `f${i}`);
			for (let h = 0; h < 20; h++) await ok(native, ['occur', fields.join(','), '-y', '-t', `${h}:00`]);
			await withWallClock(
				async (app) => {
					await app.page.evaluate(() => {
						window.asking = true;
						(async () => {
							for (let n = 0; window.asking; n++) await window.datum.runQuiet(['tail', '--json', '-n', String(10 + (n % 50))], undefined, undefined, 'asks', undefined, undefined, true);
						})();
					});
					const joined = await pairWith(app, native);
					await app.page.evaluate(() => (window.asking = false));
					console.log(`# joined: ${JSON.stringify(joined)}`);
					assert.equal(joined.verified, true, JSON.stringify(joined));
					assert.ok(joined.got > 1000, `got ${joined.got}`);
					assert.equal(await countOf(app, 'f0'), 20);
					assert.equal(await app.run(['sync', 'pipe', 'verify']).then((r) => r.stdout), await native.verify());
				},
				{ prepare: relayed(relay), ...engine }
			);
		} finally {
			await native.close();
			await silent.close();
		}
	});
