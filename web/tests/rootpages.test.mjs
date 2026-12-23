// The root tab bar has pages (da_3bm7lfg2), vividn, 2026-12-21: «add pages to the tab bar, so that you can swipe left
// and right and get to more layouts easily. The last one can be the tempoary one wherever it is». The tabs, a
// page's six at a time; a swipe or PageDown/PageUp turns the page.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { PHONE, swipe } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

/** The page's places in the order drawn: each its layout, the «+» itself. */
const bar = (page) =>
	page.locator('nav.root-bar').evaluate((nav) =>
		[...nav.querySelectorAll('.tab')]
			.sort((a, b) => a.getBoundingClientRect().left - b.getBoundingClientRect().left)
			.map((t) => t.dataset.layout ?? '+')
	);

/** Seven tabs: two pages. */
const HOME = {
	names: ['welcome', 'fieldlist', 'collect', 'analyze', 'sync', 'dayview', 'cli'],
	active: 0,
	temp: null
};
const FIRST = ['welcome', 'fieldlist', 'collect', 'analyze', 'sync', 'dayview'];
const LAST = ['cli', '+'];

async function swipeBar(page, dx) {
	const box = await page.locator('nav.root-bar').boundingBox();
	await swipe(page, box.x + box.width / 2 - dx / 2, box.y + box.height / 2, dx, 0);
}

test('a swipe on the bar turns its page, each with the «⋯» in its middle', () =>
	withApp(
		async ({ page }) => {
			await page.locator('nav.root-bar[aria-busy="false"]').waitFor();
			await until(() => bar(page), (b) => b.join() === FIRST.join());
			assert.equal(await page.locator('nav.root-bar .dot').count(), 2, 'two pages, two dots');
			assert.equal(await page.locator('nav.root-bar .opener').count(), 1);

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

test('PageDown and PageUp turn the page; a pick from the «+» joins the tabs', () =>
	withApp(
		async ({ page }) => {
			await page.locator('nav.root-bar[aria-busy="false"]').waitFor();
			await until(() => bar(page), (b) => b.join() === FIRST.join());
			await page.locator('nav.root-bar [aria-selected="true"]').focus();
			await page.keyboard.press('PageDown');
			await until(() => bar(page), (b) => b.join() === LAST.join());

			await page.locator('nav.root-bar .plus').click();
			await page.getByRole('menuitem', { name: /backups/i }).click();
			await until(() => bar(page), (b) => b.join() === ['cli', 'backups', '+'].join());
			await until(
				() => page.evaluate(() => JSON.parse(localStorage.getItem('datum.layout.root.v1')).names),
				(n) => n.join() === [...HOME.names, 'backups'].join()
			);

			await page.locator('nav.root-bar [aria-selected="true"]').focus();
			await page.keyboard.press('PageUp');
			await until(() => bar(page), (b) => b.join() === FIRST.join());
		},
		{ viewport: { width: 400, height: 800 }, home: HOME }
	));

/** Five tabs and the «+»: one page, full. */
const FIVE = { names: FIRST.slice(0, 5), active: 0, temp: null };

/** The «+» tapped and `name` picked; where the «+»'s middle was across the bar at each frame till it rested. */
async function add(page, name) {
	const box = await page.locator('nav.root-bar .plus').boundingBox();
	await page.touchscreen.tap(box.x + box.width / 2, box.y + box.height / 2);
	const row = page.getByRole('menuitem', { name, exact: true });
	await row.waitFor();
	await page.evaluate(() => {
		const seen = (window.seen = []);
		const middle = () => {
			const b = document.querySelector('nav.root-bar .plus')?.getBoundingClientRect();
			if (b) seen.push(b.left + b.width / 2);
			requestAnimationFrame(middle);
		};
		middle();
	});
	await row.tap();
	await page.locator(`nav.root-bar [data-layout="${name}"], nav.root-bar .dot.on[aria-label^="page 2"]`).first().waitFor();
	return until(() => page.evaluate(() => window.seen), (s) => s.at(-1) !== s[0] && s.slice(-10).every((x) => x === s.at(-1)));
}

// da_18rftrrl, vividn, 2026-12-22: «the final entry in the tab bar list should be a + which let's you select a layout to
// go there … It should animate smoothly over the tab curve».
for (const motion of ['no-preference', 'reduce'])
	test(`the last entry is a «+»: a pick is a tab in its place, the «+» one on, and on the next page past a full one (motion: ${motion})`, () =>
		withApp(
			async ({ page, errors }) => {
				await page.emulateMedia({ reducedMotion: motion });
				const shot = async (name) => process.env.DATUM_SHOTS && motion !== 'reduce' && page.screenshot({ path: `${process.env.DATUM_SHOTS}/${name}.png` });
				/** The frames between where it was and where it rests: some, each nearer; none where motion is reduced. */
				const slid = (seen) => {
					const between = seen.filter((x) => x !== seen[0] && x !== seen.at(-1));
					const way = Math.sign(seen.at(-1) - seen[0]);
					assert.ok(seen.every((x, i) => i === 0 || (x - seen[i - 1]) * way >= 0), `it went back: ${seen}`);
					assert.equal(between.length > 0, motion !== 'reduce', `between: ${between}`);
				};
				const four = FIRST.slice(0, 4);
				await until(() => bar(page), (b) => b.join() === [...four, '+'].join());
				await shot('plus-before');
				slid(await add(page, 'docs'));
				assert.deepEqual(await bar(page), [...four, 'docs', '+']);
				await shot('plus-after');
				assert.equal(await page.locator('nav.root-bar [aria-selected="true"]').getAttribute('data-layout'), 'docs');

				// The page is full: the «+» crosses the bar to the next, and the page turns with it.
				slid(await add(page, 'backups'));
				assert.deepEqual(await bar(page), ['+']);
				assert.equal(await page.locator('nav.root-bar .dot.on').getAttribute('aria-label'), 'page 2 of 2');
				await shot('plus-next-page');
				await swipeBar(page, 200);
				await until(() => bar(page), (b) => b.join() === [...four, 'docs', 'backups'].join());
				assert.deepEqual(errors, []);
			},
			{ ...PHONE, home: { names: FIRST.slice(0, 4), active: 0, temp: null } }
		));

/** Fourteen tabs: three pages. */
const THREE = { names: [...HOME.names, 'docs', 'backups', 'settings', 'tail', 'nowview', 'chart', 'stats'], active: 0, temp: null };
const [PREV, NEXT] = ['previous page of tabs', 'next page of tabs'];

/** Waits for page `at` of `of` to show, then the arrows drawn. */
async function arrowsOn(page, at, of) {
	await page.locator(`nav.root-bar .dot.on[aria-label="page ${at} of ${of}"]`).waitFor();
	return page.locator('nav.root-bar .turn').evaluateAll((all) => all.map((b) => b.ariaLabel));
}

/** A tap where the triangle is drawn. */
async function tapArrow(page, name) {
	const box = await page.getByRole('button', { name }).locator('svg').boundingBox();
	await page.touchscreen.tap(box.x + box.width / 2, box.y + box.height / 2);
}

test('a triangle beside the dots turns to the page that way, and none stands at an end', () =>
	withApp(
		async ({ page }) => {
			assert.deepEqual(await arrowsOn(page, 1, 3), [NEXT]);
			if (process.env.DATUM_SHOTS) await page.screenshot({ path: `${process.env.DATUM_SHOTS}/arrows-first.png` });
			// In the brand's row, under the tabs (da_wf1dkjjt): every point of a tab is the tab's.
			const next = await page.getByRole('button', { name: NEXT }).boundingBox();
			assert.ok(next.width >= 44 && next.height >= 28, JSON.stringify(next));
			assert.ok(
				await page.locator('nav.root-bar .tab').last().evaluate((tab) => {
					const r = tab.getBoundingClientRect();
					return [0.05, 0.45, 0.7, 0.95].every((y) => [2, r.width / 2, r.width - 2].every((x) => tab.contains(document.elementFromPoint(r.left + x, r.top + y * r.height))));
				})
			);
			await tapArrow(page, NEXT);
			assert.deepEqual(await arrowsOn(page, 2, 3), [PREV, NEXT]);
			if (process.env.DATUM_SHOTS) await page.screenshot({ path: `${process.env.DATUM_SHOTS}/arrows-middle.png` });
			await tapArrow(page, NEXT);
			assert.deepEqual(await arrowsOn(page, 3, 3), [PREV]);
			// Off, a swipe past the end stays; the one back after it shows it did.
			await swipeBar(page, -200);
			await swipeBar(page, 200);
			await arrowsOn(page, 2, 3);
		},
		{ ...PHONE, home: THREE }
	));

test('«Wrap tabs when swiping» on, the pages go round by arrow, swipe and key', () =>
	withApp(
		async ({ page }) => {
			await page.evaluate(() => localStorage.setItem('datum.layout.wrap.v1', 'on'));
			await page.reload();
			assert.deepEqual(await arrowsOn(page, 1, 3), [PREV, NEXT]);
			await tapArrow(page, PREV);
			assert.deepEqual(await arrowsOn(page, 3, 3), [PREV, NEXT]);
			await swipeBar(page, -200);
			await arrowsOn(page, 1, 3);
			await page.locator('nav.root-bar [aria-selected="true"]').focus();
			await page.keyboard.press('PageUp');
			await arrowsOn(page, 3, 3);
		},
		{ ...PHONE, home: THREE }
	));

// da_5ysq837x: the date bubble's touch area took it.
for (const width of [320, 375])
	test(`at ${width}: a tap at the middle of either triangle is its arrow's, not the date bubble's beside it`, () =>
		withApp(
			async ({ page }) => {
				await page.evaluate(() => localStorage.setItem('datum.layout.wrap.v1', 'on'));
				await page.reload();
				await arrowsOn(page, 1, 3);
				const hit = await page.locator('nav.root-bar .turn svg').evaluateAll((all) =>
					all.map((svg) => {
						const r = svg.getBoundingClientRect();
						return document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2)?.closest('button')?.ariaLabel;
					})
				);
				assert.deepEqual(hit, [PREV, NEXT]);
			},
			{ ...PHONE, viewport: { width, height: 812 }, resize: true, home: THREE }
		));

test('one page has no arrows, wrapping or not', () =>
	withApp(
		async ({ page }) => {
			for (const wrap of ['off', 'on']) {
				await page.evaluate((w) => localStorage.setItem('datum.layout.wrap.v1', w), wrap);
				await page.reload();
				await page.locator('nav.root-bar[aria-busy="false"] .opener').waitFor();
				assert.equal(await page.locator('nav.root-bar .turn').count(), 0);
			}
		},
		{ ...PHONE, home: FIVE }
	));

test('a phone on its side has them at the top corners of the rail', () =>
	withApp(
		async ({ page }) => {
			await page.locator('nav.root-bar.rail .turn').waitFor();
			const next = page.getByRole('button', { name: NEXT });
			assert.ok((await next.boundingBox()).height >= 44);
			if (process.env.DATUM_SHOTS) await page.screenshot({ path: `${process.env.DATUM_SHOTS}/arrows-rail.png` });
			const first = await bar(page);
			await tapArrow(page, NEXT);
			await until(() => bar(page), (b) => b.join() !== first.join());
			await page.getByRole('button', { name: PREV }).waitFor();
		},
		{ ...PHONE, viewport: { width: 844, height: 390 }, resize: true, home: THREE }
	));
