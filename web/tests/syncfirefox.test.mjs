// datum.day on Firefox (da_r50fo0he). vividn's Firefox PWA never synced: it
// applied its first round, 256 ops, and stopped, the Sync pane saying «iroh
// relay not connected» and no reason anywhere, where his Brave synced the same
// chains. Nothing in the suite ran Firefox. So a fresh Firefox copy joins a
// chain of a few thousand entries and must hold every one, and whatever stops
// a sync is said in the Sync pane in words: an apply that fails, a relay the
// endpoint does not hold. Since da_xjct6cm1 those words are lines of the
// pane's «sync logs», its button wearing a red «!» while one is recent.

import test, { after, before } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp } from './support/app.mjs';
import { backup, countOf, nativeCopy, pairWith, relayed, startRelay, withWallClock } from './support/sync.mjs';
import { FIREFOX, noFirefox } from './support/firefox.mjs';
import { until } from './support/until.mjs';

const ENTRIES = 3000;
const PANE = 'section.pane[data-title="sync"]';
const trouble = (app, what) => app.page.locator(`${PANE} .logs [data-sync-trouble="${what}"]`).first();
/** The pane's sync logs, or its normal view again. */
const logs = (app) => app.page.locator(`${PANE} header`).getByRole('button', { name: /^sync logs/ }).click();
const back = (app) => app.page.locator(`${PANE} .logs`).getByRole('button', { name: '‹ Back' }).click();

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
					assert.equal(await app.page.locator(`${PANE} header [data-alarm]`).count(), 0, 'nothing wrong, no «!»');
					await logs(app);
					assert.equal(await app.page.locator(`${PANE} [data-sync-trouble]`).count(), 0, 'nothing wrong, nothing said');

					// A session's apply fails, as a phone's might: the session it ends says why.
					native.spawn(['sync', 'run']);
					await app.page.evaluate(() => localStorage.setItem('datum.syncFailApply', ''));
					await native.run(['occur', 'tea', '-y', '-t', '0800']);
					await trouble(app, 'session').waitFor({ timeout: 60_000 });
					assert.match(await trouble(app, 'session').locator('.line').innerText(), /^last sync (with \S+ )?failed: .*failed by datum\.syncFailApply/);
					assert.equal(await countOf(app, 'tea'), 0);

					// A session that ends well is logged over it: the page's write pushes.
					await app.page.evaluate(() => localStorage.removeItem('datum.syncFailApply'));
					await app.run(['occur', 'coffee', '-y', '-t', '0900']);
					const newest = app.page.locator(`${PANE} .logs li`).first();
					await until(() => newest.getAttribute('data-sync-trouble'), (t) => t === null, 60_000);
					await until(() => countOf(app, 'tea'), (n) => n === 1);
					await back(app);
					await app.page.locator(`${PANE} header [data-alarm]`).waitFor();

					await own.stop();
					await app.page.locator(`${PANE} .links li.relay[data-relay="not connected"]`).waitFor({ timeout: 60_000 });
					await logs(app);
					await trouble(app, 'relay').waitFor({ timeout: 60_000 });
					const said = await trouble(app, 'relay').locator('.line').innerText();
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
