// The welcome scrolls after swiping away from it and back (da-y7k1m, vividn on an iPhone SE, 2026-12-02: «after swiping
// away from the welcome screen and back, I'm unable to scroll inside of it»).
//
// What broke it is iOS's and not reproduced here: no engine this suite drives scrolls by a finger as iOS does, where a
// scroller is a view of its own. The swipe made the page's scroller, the root's content, `overflow: hidden` both ways
// for as long as the strip moved, so no scroller at all, and iOS took its view down and built it again around the
// welcome's own. So the rule is held as its shape, in every engine that launches: while the strip moves, the page's
// scroller is still one across the swipe. The whole gesture, away and back and a drag up, is a real touch in
// Chromium, the one engine whose touch the suite drives.

import test, { after, before, describe } from 'node:test';
import assert from 'node:assert/strict';
import { chromium, devices, webkit } from 'playwright';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { pastTheWindow, rested, swipe } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

/** A first visit, which opens on welcome, on the second SE: 375×667, as the first iPhone SE's Safari is near. */
const PHONE = { device: devices['iPhone SE (3rd gen)'], home: null };
const PAGE = 'section.root > .content';
const TEXT = '[data-title="welcome"] .body';

/** The layout the root tab in front holds: its word is a destination's (da_ny50xf4t). */
const front = (page) => page.evaluate(() => document.querySelector('.root-bar [role="tab"][aria-selected="true"]')?.dataset.layout);

/** The welcome's text: its scroll, and how far it goes. */
const scrolled = (page) => page.locator(TEXT).first().evaluate((el) => ({ at: el.scrollTop, most: el.scrollHeight - el.clientHeight }));

/**
 * A finger put down at `from` and drawn `by` px across in ten moves, not lifted. Dispatched in the page, as no engine
 * but Chromium takes a real touch from here: PaneFrame reads `touches`, which these carry.
 */
const holdSwipe = (page, from, by) =>
	page.evaluate(
		async ([from, by]) => {
			const target = document.elementFromPoint(from.x, from.y);
			window.__lift = () => fire('touchend', 1);
			function fire(type, k) {
				const touch = { identifier: 7, target, clientX: from.x + by * k, clientY: from.y };
				const event = new Event(type, { bubbles: true, cancelable: true });
				Object.defineProperty(event, 'touches', { value: type === 'touchend' ? [] : [touch] });
				Object.defineProperty(event, 'changedTouches', { value: [touch] });
				target.dispatchEvent(event);
			}
			fire('touchstart', 0);
			for (let i = 1; i <= 10; i++) {
				fire('touchmove', i / 10);
				await new Promise((r) => requestAnimationFrame(r));
			}
		},
		[from, by]
	);

async function launchable(engine) {
	try {
		await (await engine.launch()).close();
		return true;
	} catch {
		return false;
	}
}
// CI launches chromium only; a webkit leg that cannot launch is skipped with the reason on record (viewport.test.mjs).
const available = new Map(await Promise.all([chromium, webkit].map(async (engine) => [engine, await launchable(engine)])));

for (const engine of [chromium, webkit]) {
	describe(engine.name(), { skip: !available.get(engine) && `${engine.name()} cannot be launched here` }, () => {
		test('the page scrolls across a swipe as it moves, so no scroller in it is built again', async () => {
			await withApp(
				async ({ page }) => {
					await rested(page, page.locator(TEXT).first());
					assert.equal(await front(page), 'welcome');
					const box = await page.locator(TEXT).first().boundingBox();
					await holdSwipe(page, { x: box.x + box.width * 0.8, y: box.y + box.height / 2 }, -150);
					const seen = await page.locator(PAGE).evaluate((el) => {
						const style = getComputedStyle(el);
						return { moving: el.classList.contains('moving'), x: style.overflowX, y: style.overflowY };
					});
					await page.evaluate(() => window.__lift());
					// The finger has moved the strip: else there is nothing here to judge.
					assert.ok(seen.moving, 'the strip did not move under the finger');
					assert.equal(seen.y, 'auto', `the page's scroller stopped being one while the strip moved: overflow ${seen.x} ${seen.y}`);
					assert.notEqual(seen.x, 'auto', 'the page scrolls sideways to the tab hanging out while the strip moves');
					await until(() => front(page), (name) => name !== 'welcome');
				},
				{ ...PHONE, ...(engine === webkit && { engine }) }
			);
		});
	});
}

test('welcome scrolls under a finger after any number of swipes away and back (chromium)', async () => {
	await withApp(async ({ page }) => {
		const text = page.locator(TEXT).first();
		await rested(page, text);
		assert.ok((await scrolled(page)).most > 0, 'the welcome fits the screen: nothing here to scroll');
		const box = await text.boundingBox();
		const mid = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
		for (let round = 1; round <= 3; round++) {
			await text.evaluate((el) => (el.scrollTop = 0));
			await swipe(page, mid.x, mid.y, -200, 0);
			await until(() => front(page), (name) => name !== 'welcome');
			await rested(page, page.locator(PAGE));
			await swipe(page, mid.x, mid.y, 200, 0);
			await until(() => front(page), (name) => name === 'welcome');
			await rested(page, text);
			await pastTheWindow(page);
			await swipe(page, mid.x, mid.y, 0, -150);
			const { at } = await until(() => scrolled(page), (s) => s.at > 0);
			assert.ok(at > 0, `round ${round}: a drag up did not scroll the welcome`);
		}
	}, PHONE);
});
