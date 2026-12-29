// «↑ new» pressed while a sync applies a long batch (da_prs82rwd): its name
// says what it waits for at once, it waits for the CLI process under way and
// not for the batch, and the rest syncs after the reload. Pressed with nothing
// but the bar's reads out, it waits for none (da_g9b2e90u).

import test, { after, before } from 'node:test';
import assert from 'node:assert/strict';
import { resolveLibAsSource } from './support/libhook.mjs';
import { startApp, stopApp } from './support/app.mjs';
import { backup, countOf, nativeCopy, pairWith, relayed, startRelay, withWallClock } from './support/sync.mjs';
import { until } from './support/until.mjs';
import { drawn, reloadedAt, SOON, watchReload } from './support/upgrade.mjs';

resolveLibAsSource();
const { fieldsArgv } = await import('../src/lib/calls.ts');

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
				const button = await deployed(page);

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

				const still = await drawn(button);
				await button.evaluate(async (b) => {
					b.click();
					await new Promise((resolve) => requestAnimationFrame(resolve));
				});
				const said = await drawn(button);
				assert.deepEqual([said.words, said.circle], [false, true]);
				assert.match(said.label, /reloads once the sync’s step under way ends \([\d,]+ of [\d,]+ applied\)/);
				assert.deepEqual(said.box, still.box, 'the button moved or changed size as it waits');
				assert.ok(await page.locator('header.top-bar .syncing').isVisible(), 'the sync status went');

				// A line typed meanwhile is waited for, and said.
				await app.page.locator('.prompt-bar input').fill('occur coffee');
				await app.page.locator('.prompt-bar input').press('Enter');
				await page.waitForFunction(() => document.querySelector('button.upgrade').ariaLabel.includes('once the command under way'));

				// The next apply is held for good, so a press that waited the batch out would never reload.
				const [released] = await Promise.all([page.evaluate(() => (window.release(), Date.now())), page.waitForEvent('load')]);
				await page.waitForFunction(() => typeof window.datum?.run === 'function');
				const waited = (await reloadedAt(page)) - released;
				assert.ok(waited < SOON, `${waited} ms from the step's end to the reload`);
				assert.equal(await countOf(app, 'coffee'), 1, 'the line typed was lost to the upgrade');
				const part = await countOf(app, 'tea');
				assert.ok(part < ENTRIES / 3, `${part}: the whole batch was waited for`);

				await page.evaluate((k) => localStorage.removeItem(k), GATE);
				await until(() => countOf(app, 'tea'), (n) => n === ENTRIES / 3, 120_000);
			},
			{ prepare: (context) => Promise.all([relayed(relay)(context), watchReload(context)]) }
		);
	} finally {
		await native.close();
	}
});

/** A newer build is deployed, and the button up. */
async function deployed(page) {
	await page.context().route('**/_app/version.json*', (r) => r.fulfill({ json: { version: 'newer' } }));
	await page.evaluate(() => dispatchEvent(new Event('focus')));
	const button = page.locator('button.upgrade');
	await button.waitFor();
	return button;
}

for (const reading of [false, true]) {
	test(`«↑ new» reloads at once ${reading ? 'though a read of the bar’s own never answers' : 'when idle'}`, async () => {
		await withWallClock(
			async (app) => {
				const button = await deployed(app.page);
				await app.idle();
				if (reading)
					await app.page.evaluate(async (argv) => {
						await new Promise((granted) => navigator.locks.request('datum-cli-files', () => (granted(), new Promise(() => {}))));
						void window.datum.runQuiet(argv);
					}, fieldsArgv());
				const [pressed] = await Promise.all([button.evaluate((b) => (b.click(), Date.now())), app.page.waitForEvent('load')]);
				const took = (await reloadedAt(app.page)) - pressed;
				assert.ok(took >= 0 && took < SOON, `${took} ms from the press to the reload`);
			},
			{ prepare: watchReload }
		);
	});
}
