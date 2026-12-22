// The bar's undo (da_l19cs81q): where Send stands, while nothing is typed and
// the output shows a newest command that wrote, it is that command's ↶.
//
// vividn, 2026-12-17: «right after doing an action that changes something in
// the database (so something where the latest output box has an undo button),
// while the latest output render still shows on the output tab, and while
// nothing is typed into the input bar, show an undo button on the input bar
// on the right hand side where the submit button normally is».

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { sharedApp, startApp, stopApp } from './support/app.mjs';
import { withBarShut } from './support/layout.mjs';
import { unfold } from './support/bar.mjs';

before(startApp);
after(stopApp);

// A layout with a CLI widget beside the dashboard, so the bar has an output section.
const shared = sharedApp({ viewport: { width: 1280, height: 900 }, prepare: withBarShut });
const onSeam = async (fn) => {
	const app = await shared();
	await app.home();
	await app.empty();
	return fn(app);
};

const BOX = '.prompt-bar input';
const UNDO = '.prompt-bar button.send.bar-undo';
const SEND = '.prompt-bar button[aria-label="run the line"]';
const SHOW = '.prompt-bar button[aria-label="show the output"]';
const HIDE = '.prompt-bar button[aria-label="hide the output"]';

describe('the bar’s undo', () => {
	test('stands for the newest write’s ↶ while the line is empty and the output shows it', async () => {
		await onSeam(async (app) => {
			const { page } = app;
			await app.submit('occur barundo -y -t 10:00');
			// The output closed: no undo.
			assert.equal(await page.locator(UNDO).count(), 0, 'an undo with the output closed');
			await page.locator(SHOW).click();
			await page.locator(UNDO).waitFor();
			assert.match(await page.locator(UNDO).innerText(), /undo/);
			assert.equal(await page.locator(`${UNDO} svg`).count(), 1, 'no icon');
			assert.equal(await page.locator(SEND).count(), 0, 'Send beside it');

			// Typed, Send is back at once; cleared, the undo again.
			await page.locator(BOX).fill('o');
			await page.locator(SEND).waitFor();
			assert.equal(await page.locator(UNDO).count(), 0, 'the undo over a typed line');
			await page.locator(BOX).fill('');
			await page.locator(UNDO).waitFor();

			// A pill is on the line too: Send, as before (vremya on #2642).
			await page.evaluate(() => window.datum.bar.setPills([{ id: 'd', kind: 'note', text: 'cups=2' }]));
			await page.locator('.prompt-bar .pill').waitFor();
			await page.locator(UNDO).waitFor({ state: 'detached' });
			assert.equal(await page.locator(SEND).count(), 1, 'no Send under a pill');
			await page.evaluate(() => window.datum.bar.setPills([]));
			await page.locator(UNDO).waitFor();

			// Hidden, it goes with the output.
			await page.locator(HIDE).click();
			await page.locator(UNDO).waitFor({ state: 'detached' });
			await page.locator(SHOW).click();
			await page.locator(UNDO).waitFor();

			// Pressed, it is the box's ↶: the entry gone, the box the undo's, and no undo left.
			await page.locator(UNDO).click();
			await page.locator('.prompt-bar .frame.struck').waitFor();
			await page.locator(UNDO).waitFor({ state: 'detached' });
			const { rows } = JSON.parse((await app.run(['tail', 'barundo', '--json'])).stdout);
			assert.equal(rows.length, 0, 'the undo left the entry');
		});
	});

	test('stands for no command that only read', async () => {
		await onSeam(async (app) => {
			const { page } = app;
			await app.submit('occur barread -y -t 11:00');
			await app.submit('tail');
			await page.locator(SHOW).click();
			await page.locator(`.prompt-bar .group:first-child`).waitFor();
			await page.evaluate(() => new Promise(requestAnimationFrame));
			assert.equal(await page.locator(UNDO).count(), 0, 'an undo after tail');
		});
	});

	// A refused undo says why where a touch screen sees it, not in a title alone: a notice over the
	// bar, on a phone, where the button is its icon alone, and on a desktop alike (da_sp2xvnjm).
	for (const viewport of [{ width: 390, height: 844 }, { width: 1280, height: 900 }])
		test(`at ${viewport.width}px, a press on a refused undo says so over the bar`, async () => {
			await onSeam(async (app) => {
				const { page } = app;
				await page.setViewportSize(viewport);
				try {
					await app.submit(`occur barrefused${viewport.width} -y -t 12:00 cups=2`);
					const [{ hid }] = JSON.parse((await app.run(['tail', `barrefused${viewport.width}`, '--json'])).stdout).rows;
					await app.run(['update', hid, 'cups=3']);
					await unfold(page);
					await page.locator(UNDO).click();
					const told = page.locator('.prompt-bar .undo-refused');
					await told.waitFor();
					assert.equal(await told.innerText(), 'cannot undo: changed elsewhere');
					assert.equal(await page.locator(UNDO).getAttribute('aria-disabled'), 'true');
					await told.waitFor({ state: 'detached' });
				} finally {
					await page.setViewportSize({ width: 1280, height: 900 });
				}
			});
		});
});
