// The root tab bar keeps the tab in front in view (da-i0hbs).
//
// vividn, 2026-10-27: «as you're swiping through the tabs, the tab bar at
// the top should scroll with the active tab, so that it is visible. and
// also possible to see what the next and previous tabs are». The strip
// scrolled sideways until da_i6mpb36b; now the bar draws the first tabs
// that fit and, where the tab in front is past them, draws it in its last
// place, so a swipe never leaves it off screen.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { PHONE, rootTab, swipeOver } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

/** This device's open list, written once over the harness's `main`. */
const opened = (names, active) => ({
	...PHONE,
	reducedMotion: 'reduce',
	prepare: (context) =>
		context.addInitScript((json) => {
			if (sessionStorage.getItem('rootscroll.seeded')) return;
			sessionStorage.setItem('rootscroll.seeded', '1');
			localStorage.setItem('datum.layout.root.v1', json);
		}, JSON.stringify({ names, active }))
});

const MANY = ['main', 'tail', 'cli', 'aliases', 'stats', 'sync', 'fieldlist', 'welcome'];

/**
 * The tabs the bar draws, by the layout each holds (a destination's word is not its name, da_ny50xf4t), which of
 * them lie wholly inside the bar, the one in front, and whether the bar overflows. The strip no longer scrolls: the
 * bar draws the first that fit and the tab in front in its last place (da_i6mpb36b).
 */
const inView = (page) =>
	page.locator('nav.root-bar').evaluate((bar) => {
		const b = bar.getBoundingClientRect();
		const all = [...bar.querySelectorAll('[role="tab"]')];
		return {
			names: all.map((t) => t.dataset.layout),
			shown: all
				.filter((t) => {
					const r = t.getBoundingClientRect();
					return r.left >= b.left - 0.5 && r.right <= b.right + 0.5 && r.width > 0;
				})
				.map((t) => t.dataset.layout),
			front: all.find((t) => t.getAttribute('aria-selected') === 'true')?.dataset.layout,
			overflows: bar.scrollWidth > bar.clientWidth + 0.5
		};
	});

/** Waits until `name` is in front, drawn whole on the bar. */
const framed = (page, name) => until(() => inView(page), ({ front, shown }) => front === name && shown.includes(name));

describe('the root bar keeps the tab in front in view', () => {
	test('a click on a far tab, a swipe past the bar to the end of the list, and back to the first', async () => {
		await withApp(async (app) => {
			const { page } = app;
			const start = await inView(page);
			assert.deepEqual(start.names, MANY.slice(0, 6), 'the bar draws the first six');
			assert.ok(!start.overflows, 'the bar overflows');

			await rootTab(page, 'sync').click();
			await framed(page, 'sync');

			// Swipes onward past the bar to the last tab: each is drawn in the slot on its way.
			for (let i = MANY.indexOf('sync') + 1; i < MANY.length; i++) {
				await swipeOver(page, page.locator('section.root > .content'), -120, 0, { x: 0.5, y: 0.97 });
				await framed(page, MANY[i]);
				assert.deepEqual((await inView(page)).names, [...MANY.slice(0, 5), MANY[i]]);
			}

			// The arrow keys walk the bar back to its first tab.
			for (let i = 5; i > 0; i--) {
				await page.locator('.root-bar [role="tab"][aria-selected="true"]').press('ArrowLeft');
				await framed(page, MANY[i - 1]);
			}
		}, opened(MANY, 0));
	});

	// A first visit's five destinations fit the bar at the foot (da_ny50xf4t), the brand among them (da_i6mpb36b).
	test('a first visit’s tabs fit a phone: each in view as the page opens and at each change', async () => {
		const FIRST = ['welcome', 'fieldlist', 'collect', 'dayview', 'sync'];
		for (const width of [390, 360])
			for (const open of [4, 2]) {
				await withApp(async (app) => {
					const { page } = app;
					const start = await framed(page, FIRST[open]);
					assert.ok(!start.overflows, `the five destinations overflow ${width}px`);
					assert.deepEqual(start.shown, FIRST);
					for (const at of [0, 4, 1, 2]) {
						await rootTab(page, FIRST[at]).click();
						await framed(page, FIRST[at]);
					}
				}, { ...opened(FIRST, open), viewport: { width, height: 844 }, resize: true });
			}
	});
});
