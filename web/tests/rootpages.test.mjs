// The root tab bar has pages (da_3bm7lfg2), vividn, 2026-12-21: «add pages to the tab bar, so that you can swipe left
// and right and get to more layouts easily. The last one can be the tempoary one wherever it is». The placed tabs a
// page's six at a time, the slot the last page's last place; a swipe or PageDown/PageUp turns the page.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { PHONE, swipe } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

/** The page's places in the order drawn: each its layout, an empty place «-», the slot's marked `*`. */
const bar = (page) =>
	page.locator('nav.root-bar').evaluate((nav) =>
		[...nav.querySelectorAll('.tab')]
			.sort((a, b) => a.getBoundingClientRect().left - b.getBoundingClientRect().left)
			.map((t) => (t.dataset.layout ?? '-') + (t.classList.contains('slot') ? '*' : ''))
	);

/** Seven placed, `docs` in the slot, `backups` past the bar. */
const HOME = {
	names: ['welcome', 'fieldlist', 'collect', 'analyze', 'sync', 'dayview', 'cli', 'docs', 'backups'],
	active: 0,
	placed: 7
};
const FIRST = ['welcome', 'fieldlist', 'collect', 'analyze', 'sync', 'dayview'];
const LAST = ['cli', '-', '-', '-', '-', 'docs*'];

async function swipeBar(page, dx) {
	const box = await page.locator('nav.root-bar').boundingBox();
	await swipe(page, box.x + box.width / 2 - dx / 2, box.y + box.height / 2, dx, 0);
}

test('a swipe on the bar turns its page, the last holding the slot', () =>
	withApp(
		async ({ page }) => {
			await page.locator('nav.root-bar[aria-busy="false"]').waitFor();
			await until(() => bar(page), (b) => b.join() === FIRST.join());
			assert.equal(await page.locator('nav.root-bar .dot').count(), 2, 'two pages, two dots');
			assert.equal(await page.locator('nav.root-bar .swap').count(), 0, 'the first page has no slot');

			await swipeBar(page, -200);
			await until(() => bar(page), (b) => b.join() === LAST.join());
			assert.equal(await page.locator('nav.root-bar .dot.on').getAttribute('aria-label'), 'page 2 of 2');
			if (process.env.DATUM_SHOTS) await page.screenshot({ path: `${process.env.DATUM_SHOTS}/rootpages.png` });
			assert.equal(await page.locator('nav.root-bar [aria-selected="true"]').count(), 0, 'a swipe opens nothing: the tab in front is on the first page');

			await swipeBar(page, 200);
			await until(() => bar(page), (b) => b.join() === FIRST.join());
		},
		{ ...PHONE, home: HOME }
	));

test('PageDown and PageUp turn the page; an empty place joins the pages, and the slot stays last', () =>
	withApp(
		async ({ page }) => {
			await page.locator('nav.root-bar[aria-busy="false"]').waitFor();
			await until(() => bar(page), (b) => b.join() === FIRST.join());
			await page.locator('nav.root-bar [aria-selected="true"]').focus();
			await page.keyboard.press('PageDown');
			await until(() => bar(page), (b) => b.join() === LAST.join());

			// An empty place's pick joins the pages before the slot, which keeps its tab.
			await page.locator('nav.root-bar .empty').first().click();
			await page.getByRole('menuitem', { name: /backups/i }).click();
			await until(() => bar(page), (b) => b.join() === ['cli', 'backups', '-', '-', '-', 'docs*'].join());
			await until(
				() => page.evaluate(() => JSON.parse(localStorage.getItem('datum.layout.root.v1')).placed),
				(n) => n === 8
			);

			await page.locator('nav.root-bar [aria-selected="true"]').focus();
			await page.keyboard.press('PageUp');
			await until(() => bar(page), (b) => b.join() === FIRST.join());
		},
		{ viewport: { width: 400, height: 800 }, home: HOME }
	));
