// «↑ new» pressed while a sync applies a long batch (da_prs82rwd): it says
// what it waits for at once, waits for the CLI process under way and not for
// the batch, and the rest syncs after the reload.

import test, { after, before } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp } from './support/app.mjs';
import { backup, countOf, nativeCopy, pairWith, relayed, startRelay, withWallClock } from './support/sync.mjs';
import { until } from './support/until.mjs';

/** Some ten applies, of 64 ops each. */
const ENTRIES = 600;
const GATE = 'datum.syncGateApplyAfter';

let relay;
before(async () => {
	await startApp();
	relay = await startRelay();
});
after(async () => {
	await relay?.stop();
	await stopApp();
});

test('«↑ new» cuts a sync between two processes, says its wait, and the sync resumes after the reload', async () => {
	const native = await nativeCopy(relay);
	try {
		await withWallClock(
			async (app) => {
				const { page } = app;
				assert.equal((await pairWith(app, native)).verified, true);
				assert.equal((await native.run(['sync'])).code, 0);
				await page.context().route('**/_app/version.json*', (r) => r.fulfill({ json: { version: 'newer' } }));
				await page.evaluate(() => dispatchEvent(new Event('focus')));
				const button = page.locator('button.upgrade');
				await button.waitFor();

				// The batch, held before its first apply.
				await page.evaluate((k) => localStorage.setItem(k, '0'), GATE);
				const restored = await native.run(['db', 'restore', '-', '--merge', '--yes'], backup(ENTRIES));
				assert.equal(restored.code, 0, restored.stderr);
				native.spawn(['sync', 'run']);
				await page.locator('header.top-bar .syncing').waitFor();
				// One apply let go and held in the CLI by the files' lock, which every command takes; the next is held again.
				await page.evaluate(
					() => new Promise((granted) => navigator.locks.request('datum-cli-files', () => (granted(), new Promise((release) => (window.release = release)))))
				);
				await page.evaluate(async (k) => {
					const post = Worker.prototype.postMessage;
					const sent = new Promise((resolve) => {
						Worker.prototype.postMessage = function (m, ...rest) {
							if (m?.op === 'cli' && m.argv.includes('apply')) resolve();
							return post.call(this, m, ...rest);
						};
					});
					localStorage.removeItem(k);
					await sent;
					Worker.prototype.postMessage = post;
					localStorage.setItem(k, '0');
				}, GATE);

				const said = await button.evaluate(async (b) => {
					b.click();
					await new Promise((resolve) => requestAnimationFrame(resolve));
					return [b.textContent.trim(), b.title];
				});
				assert.match(said[0], /^↑ after sync: [\d,]+ of [\d,]+$/);
				assert.match(said[1], /reloads once the sync’s step under way ends/);

				// A line typed meanwhile is waited for, and said.
				await app.page.locator('.prompt-bar input').fill('occur coffee');
				await app.page.locator('.prompt-bar input').press('Enter');
				await page.waitForFunction(() => document.querySelector('button.upgrade').textContent.trim() === '↑ after a command');

				// The next apply is held for good, so a press that waited the batch out would never reload.
				await Promise.all([page.waitForEvent('load'), page.evaluate(() => window.release())]);
				await page.waitForFunction(() => typeof window.datum?.run === 'function');
				assert.equal(await countOf(app, 'coffee'), 1, 'the line typed was lost to the upgrade');
				const part = await countOf(app, 'tea');
				assert.ok(part < ENTRIES / 3, `${part}: the whole batch was waited for`);

				await page.evaluate((k) => localStorage.removeItem(k), GATE);
				await until(() => countOf(app, 'tea'), (n) => n === ENTRIES / 3, 120_000);
			},
			{ prepare: relayed(relay) }
		);
	} finally {
		await native.close();
	}
});
