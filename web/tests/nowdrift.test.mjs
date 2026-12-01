// The nowview off now, as the clock runs (da-8vge4, vividn, 2026-12-01:
// «when you've panned away from now on the nowview, the relative times don't
// update and they should. The relative time axis should be slowly drifting.
// If you have a relative time pill selected, then the relative time axis
// should become fixed in place and instead the absolute time (and data)
// should slowly drift»).
//
// A window two hours back, from the tree's `at` (a pan, to the widget), and
// five minutes of the page's clock and timers, a minute at a time: where the
// relative labels, the clock's labels and a coffee stand on screen before and
// after, against five minutes of band read off the picture's own axis.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, todayAt, withApp } from './support/app.mjs';
import { draft } from './support/layout.mjs';
import { PANE, soloNowview } from './support/nowview.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const AT = todayAt(15);
const MINUTE = 60_000;
const SCREENS = [
	{ name: 'desktop', viewport: { width: 1000, height: 800 } },
	{ name: 'phone', viewport: { width: 390, height: 844 }, device: { isMobile: true, hasTouch: true } }
];

/** Where each relative label, each clock label, the coffee and the time pill stand along the band, and how many px a minute is. */
const reading = (page) =>
	page.locator(`${PANE} .nowview`).evaluate((w) => {
		const svg = w.querySelector('svg.svg:not(.behind svg)');
		const middle = (el) => {
			const r = el.getBoundingClientRect();
			return r.left + r.width / 2;
		};
		const frame = svg.closest('.picture').getBoundingClientRect();
		const inside = (el) => middle(el) > frame.left + 20 && middle(el) < frame.right - 20 && getComputedStyle(el).visibility !== 'hidden';
		const at = (selector) => Object.fromEntries([...svg.querySelectorAll(selector)].filter(inside).map((l) => [l.textContent, middle(l)]));
		const day = svg.querySelector('[data-lo]');
		const ctm = day.getScreenCTM();
		const units = Number(day.dataset.hi) - Number(day.dataset.lo);
		const minutes = (Date.parse(day.dataset.to) - Date.parse(day.dataset.from)) / 60_000;
		const coffee = svg.querySelector('[data-field="coffee"][data-at]');
		const pill = w.querySelector('.nowview-pills .pill.time');
		return {
			rel: at(':scope > .plot > .tick-label'),
			abs: at('.clock-label'),
			coffee: coffee && middle(coffee),
			pill: pill && middle(pill),
			pxPerMin: (units / minutes) * ctm.a
		};
	});

/** Five minutes on, a minute at a time, the timers each fires run and the pictures they ask drawn. */
async function fiveMinutes(app) {
	for (let i = 0; i < 5; i++) {
		await app.clock.forward(MINUTE);
		await app.page.clock.runFor(200);
		await app.idle();
	}
}

/** The labels both readings show, and how far each moved. */
const moved = (a, b) => Object.keys(a).filter((k) => k in b).map((k) => [k, b[k] - a[k]]);

function near(shifts, by, tolerance, what) {
	assert.ok(shifts.length > 0, `no ${what} on screen both times`);
	for (const [k, d] of shifts) assert.ok(Math.abs(d - by) <= tolerance, `${what} ${k} moved ${d.toFixed(1)}px, not ${by.toFixed(1)}`);
}

describe('the nowview off now, as the clock runs (da-8vge4)', () => {
	for (const screen of SCREENS) {
		const options = {
			clock: AT,
			holdTimers: true,
			viewport: screen.viewport,
			...(screen.device ? { device: screen.device } : {}),
			prepare: (context) => context.addInitScript(draft, soloNowview({ history: '1h', at: new Date(AT - 120 * MINUTE).toISOString() }))
		};

		test(`${screen.name}: with no pill the relative axis drifts on with the clock, and the clock's axis and the data stand still`, async () => {
			await withApp(async (app) => {
				const { page } = app;
				assert.equal((await app.run(['occur', 'coffee', '-t', '-125'])).code, 0);
				await app.reload();
				await page.locator(`${PANE} svg.svg [data-field="coffee"][data-at]`).first().waitFor({ state: 'attached' });
				await page.clock.runFor(200);
				await app.idle();
				const before = await reading(page);
				assert.ok(Object.keys(before.rel).length > 0 && before.coffee !== null, JSON.stringify(before));
				await fiveMinutes(app);
				const after = await until(
					() => reading(page),
					(r) => moved(before.rel, r.rel).some(([, d]) => d > 1)
				);
				// Later instants each: a label stands five minutes of band on.
				near(moved(before.rel, after.rel), 5 * before.pxPerMin, 1.5, 'the relative label');
				near(moved(before.abs, after.abs), 0, 0.5, 'the clock label');
				assert.ok(Math.abs(after.coffee - before.coffee) <= 0.5, `the coffee moved ${after.coffee - before.coffee}px`);
				assert.deepEqual(app.errors, []);
			}, options);
		});

		test(`${screen.name}: with a relative pill the relative axis and the pill hold, and the clock's axis and the data drift`, async () => {
			await withApp(async (app) => {
				const { page } = app;
				assert.equal((await app.run(['occur', 'coffee', '-t', '-115'])).code, 0);
				await app.reload();
				await page.locator(`${PANE} svg.svg [data-field="coffee"][data-at]`).first().waitFor({ state: 'attached' });
				await page.evaluate(() => window.datum.cursor.point({ rel: 120 }));
				await page.locator(`${PANE} .nowview-pills .pill.time`).waitFor();
				await page.clock.runFor(200);
				await app.idle();
				const before = await reading(page);
				assert.ok(before.pill !== null && before.coffee !== null, JSON.stringify(before));
				await fiveMinutes(app);
				const after = await until(
					() => reading(page),
					(r) => Math.abs(r.coffee - before.coffee) > 1
				);
				near(moved(before.rel, after.rel), 0, 0.5, 'the relative label');
				assert.ok(Math.abs(after.pill - before.pill) <= 0.5, `the pill moved ${after.pill - before.pill}px`);
				// The window moved on five minutes: what it shows stands five minutes of band back.
				near(moved(before.abs, after.abs), -5 * before.pxPerMin, 1.5, 'the clock label');
				assert.ok(Math.abs(after.coffee - before.coffee + 5 * before.pxPerMin) <= 1.5, `the coffee moved ${after.coffee - before.coffee}px`);
				// Its going leaves the window where it stands.
				await page.evaluate(() => window.datum.cursor.point(null));
				await page.locator(`${PANE} .nowview-pills .pill.time`).waitFor({ state: 'detached' });
				await page.clock.runFor(200);
				await app.idle();
				const left = await until(
					() => reading(page),
					(r) => r.pill === null
				);
				assert.ok(Math.abs(left.coffee - after.coffee) <= 0.5, `the coffee moved ${left.coffee - after.coffee}px as the pill went`);
				assert.deepEqual(app.errors, []);
			}, options);
		});
	}
});
