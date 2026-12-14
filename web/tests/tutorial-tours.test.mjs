// The tutorial's own tours (da_px5cnwy5): the first time this browser enters
// the tutorial, a welcome on Home; the first time each game's tab comes to the
// front, its «How to play». Each once, and never over another tour.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { lessonTab } from './support/tutorial.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const say = (page) => page.evaluate(() => document.querySelector('.tour .say p')?.textContent ?? null);
const had = (page, key) => page.evaluate((key) => localStorage.getItem(key), key);
/** A tab to the front by the DOM's click, which a tour's veil does not stop. */
const front = (page, name) => lessonTab(page, name).evaluate((el) => el.click());

/** Through the tour on screen to its end, `next` by `next`; how many stops it had. */
async function through(page) {
	let n = 0;
	for (let now; (now = await say(page)); n++) {
		await page.locator('.tour .say .next').click();
		await until(() => say(page), (s) => s !== now);
	}
	return n;
}

test('a fresh browser is welcomed on entering the tutorial, once; a lesson’s «How to play» starts on its first visit, once, and never over the welcome', async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			assert.match(await until(() => say(page), Boolean), /^Welcome to datum's tutorial/);

			// The moment tab to the front under the welcome: its tour waits.
			await front(page, 'moment');
			await page.locator('[data-pane="moment-lesson"] .game').waitFor();
			assert.match(await say(page), /^Welcome/, 'the welcome still on screen');
			assert.equal(await had(page, 'datum.tour.play.moment'), null, 'the moment lesson not yet toured');
			await page.keyboard.press('Escape');
			await page.locator('.tour').waitFor({ state: 'detached' });

			// Its next visit is its first with nothing over it.
			await front(page, 'home');
			await front(page, 'on-off');
			assert.match(await until(() => say(page), Boolean), /multitasker/, 'on/off: its How to play by itself');
			assert.ok((await through(page)) >= 3);
			await front(page, 'moment');
			assert.match(await until(() => say(page), Boolean), /croissant/, 'moment: its How to play by itself');
			await page.keyboard.press('Escape');

			// Seen, none starts again: Home, then the two lessons, nor after a reload.
			for (const tab of ['home', 'on-off', 'moment']) {
				await front(page, tab);
				await page.waitForTimeout(500);
				assert.equal(await page.locator('.tour').count(), 0, `${tab}: no tour a second time`);
			}
			await page.reload();
			await lessonTab(page, 'home').waitFor();
			await front(page, 'home');
			await page.waitForTimeout(500);
			assert.equal(await page.locator('.tour').count(), 0, 'no welcome after a reload');
			assert.deepEqual(app.errors, []);
		},
		{ query: '?db=tutorial', tour: true }
	);
});
