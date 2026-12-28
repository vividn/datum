// The nowview follows the bar's pills (da-2v3mr, vividn, 2026-11-06: «when
// you are entering in time or duration pills, the nowview should
// automatically pan and zoom (smoothly animated, but quick) so that you can
// see the time or the full extent of the duration. if the pills are
// dismissed, then return the previous zoom level and pan position», and
// «likewise if you add a quickid pill … pan to where that entry was logged.
// If the entry has a duration also zoom out (if needed)»).
//
// What is asserted is the window the picture on screen draws, read off its
// own attributes, never the widget's state.
//
// Only a dayview click centres it (da-nwf1h, vividn, 2026-11-06: «If the
// selected time is still visible in the nowview set now mode, it can just
// show up without centering it … So now stays on the right side of the
// screen.»): a time from collect's section moves it only to show the time.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, sharedApp } from './support/app.mjs';
import { rested } from './support/layout.mjs';
import { drag } from './support/press.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const NOW = Date.UTC(2026, 8, 10, 15, 0, 0);
const MINUTE = 60_000;
const NOWVIEW = 'section.pane[data-title="nowview"]';
const desktop = sharedApp({ clock: NOW });

/** The instants the nowview's window shows, from its picture's left edge to its now-line or right edge, and its band's middle. */
const shown = (page) =>
	page.evaluate((sel) => {
		const svg = document.querySelector(`${sel} svg.svg:not(.behind svg)`);
		const box = svg.getBoundingClientRect();
		const view = svg.viewBox.baseVal;
		const px = (u) => box.left + ((u - view.x) * box.width) / view.width;
		const s = svg.querySelector('[data-lo]');
		const [lo, hi] = ['data-lo', 'data-hi'].map((a) => px(Number(s.getAttribute(a))));
		const [from, to] = ['data-from', 'data-to'].map((a) => Date.parse(s.getAttribute(a)));
		const at = (x) => from + ((x - lo) / (hi - lo)) * (to - from);
		const frame = svg.closest('.picture').getBoundingClientRect();
		const ahead = svg.querySelector('.flow') && svg.querySelector('.current-time-line')?.getAttribute('data-now');
		const end = Math.min(frame.right, ahead ? px(Number(ahead)) : Infinity);
		return { from: at(frame.left), to: at(end), y: box.top + box.height / 2, x: (frame.left + end) / 2, pxPerMin: (hi - lo) / ((to - from) / 60_000) };
	}, NOWVIEW);

/** Wait for the window to show `a` … `b`, a second either side to spare: what it shows. */
const showing = (page, a, b) =>
	until(
		() => shown(page),
		(w) => w.from <= a + 1000 && w.to >= b - 1000
	);

/** Wait for the window to be `w` again, to a thirtieth of it at each end. */
const back = (page, w) =>
	until(
		() => shown(page),
		(now) => Math.abs(now.from - w.from) < (w.to - w.from) / 30 && Math.abs(now.to - w.to) < (w.to - w.from) / 30
	);

/** A field on. */
async function oneOn(app) {
	const logged = await app.run(['switch', 'mood', 'bad', '-t', '2026-09-10T14:00:00+00:00']);
	assert.equal(logged.code, 0, logged.stderr);
	await app.redraw();
}

/** The clock dragged `dx` px sideways from its minutes, or from `part` of the way across it: the instant it then points at. */
async function dragTime(app, dx, part = 0.5) {
	const { page } = app;
	const r = await page.locator('[data-time-bubble] .clock').boundingBox();
	const [x, y] = [r.x + r.width * part, r.y + r.height / 2];
	await page.mouse.move(x, y);
	await page.mouse.down();
	for (let d = 4; d <= Math.abs(dx); d += 4) await page.mouse.move(x + Math.sign(dx) * d, y);
	await page.mouse.up();
	const c = await page.evaluate(() => window.datum.cursor.of());
	assert.ok(c, 'no time');
	return Date.parse(c.at);
}

/**
 * What the window shows once a fly it may have started has landed: a fly
 * scales the picture each frame for `FLY_MS` (NowviewWidget.svelte) and then
 * asks datum for the window it landed on, so the picture standing still with
 * the CLI idle is a fly landed or none started. A follow starts its fly as the
 * pill is put or taken, so one is in the air by the time this is called.
 */
async function landed(app) {
	await rested(app.page, app.page.locator(`${NOWVIEW} svg.svg:not(.behind svg)`).first(), { app });
	return shown(app.page);
}

async function ready(app) {
	await app.page.locator(`${NOWVIEW} svg.svg .gridline`).first().waitFor({ state: 'attached' });
	await app.idle();
}

describe('the nowview follows the bar’s pills', () => {
	test('a −1h time pill brings now−1h into view, a 2h length from it the whole span, and dismissing them returns the window', async () => {
		await desktop.fresh(async (app) => {
			const { page } = app;
			await ready(app);
			const was = await shown(page);
			assert.ok(was.from > NOW - 60 * MINUTE, 'the window showed now−1h before the pill');

			await page.evaluate(() => window.datum.cursor.point({ rel: 60 }));
			await showing(page, NOW - 60 * MINUTE, NOW - 60 * MINUTE);

			// It flies there: the band is scaled part of the way on a frame between.
			const scales = page.evaluate(
				(sel) =>
					new Promise((done) => {
						const seen = [];
						const band = document.querySelector(`${sel} .nowview-band`);
						const end = performance.now() + 600;
						const frame = () => {
							seen.push(Number(band.style.getPropertyValue('--zoom') || 1));
							if (performance.now() < end) requestAnimationFrame(frame);
							else done(seen);
						};
						requestAnimationFrame(frame);
					}),
				NOWVIEW
			);
			await page.evaluate(() => window.datum.cursor.point({ rel: 60, span: 120 }));
			const seen = await scales;
			assert.ok(seen.some((s) => s < 0.95 && s > 0.15), `no frame scaled part way: ${seen.join(' ')}`);
			await showing(page, NOW - 180 * MINUTE, NOW - 60 * MINUTE);
			await app.idle();

			await page.evaluate(() => window.datum.bar.removePill('cursor'));
			await back(page, was);
			assert.equal(await page.evaluate(() => window.datum.cursor.of()), null);
		});
	});

	test('a second pill dropped while the first still flies: their going returns the window from before both', async () => {
		await desktop.fresh(async (app) => {
			const { page } = app;
			await ready(app);
			const was = await shown(page);
			// The first changes the window's length, and the second comes a frame into its fly.
			await page.evaluate(
				() =>
					new Promise((done) => {
						window.datum.cursor.point({ rel: 60, span: 120 });
						requestAnimationFrame(() => requestAnimationFrame(() => (window.datum.cursor.point({ rel: 300 }), done())));
					})
			);
			await showing(page, NOW - 300 * MINUTE, NOW - 300 * MINUTE);
			await app.idle();

			await page.evaluate(() => window.datum.bar.removePill('cursor'));
			await back(page, was);
		});
	});

	test('a tail row’s id pill shows the whole block of its entry', async () => {
		await desktop.fresh(async (app) => {
			const { page } = app;
			const logged = await app.run(['start', 'walk', '2h', '-t', '2026-09-10T11:00:00+00:00']);
			assert.equal(logged.code, 0, logged.stderr);
			await app.redraw();
			await ready(app);
			const was = await shown(page);
			assert.ok(was.from > Date.UTC(2026, 8, 10, 9, 0), 'the block was in view before the tap');

			const row = page.locator('section.pane[data-title="tail"] tbody tr', { hasText: 'walk' }).first();
			await row.click();
			await until(
				() => page.evaluate(() => window.datum.bar.pills().filter((p) => p.kind === 'hid').length),
				(n) => n === 1
			);
			await showing(page, Date.UTC(2026, 8, 10, 9, 0), Date.UTC(2026, 8, 10, 11, 0));
			await app.idle();

			await page.evaluate(() => window.datum.bar.removePill('hid'));
			await back(page, was);
		});
	});

	test('a pan of the reader’s own while a pill stands is kept when the pill goes', async () => {
		await desktop.fresh(async (app) => {
			const { page } = app;
			await ready(app);
			await page.evaluate(() => window.datum.cursor.point({ rel: 60 }));
			const flown = await showing(page, NOW - 60 * MINUTE, NOW - 60 * MINUTE);
			await app.idle();

			// Ten minutes back, by hand.
			await drag(page, { x: flown.x, y: flown.y }, { x: flown.x + 10 * flown.pxPerMin, y: flown.y });
			const panned = await until(
				() => shown(page),
				(w) => w.from < flown.from - 8 * MINUTE
			);
			await app.idle();

			await page.evaluate(() => window.datum.bar.removePill('cursor'));
			const after = await landed(app);
			assert.ok(Math.abs(after.from - panned.from) < MINUTE, `the window moved ${(after.from - panned.from) / MINUTE}m when the pill went`);
		});
	});

	test('a time dragged in collect to where the window shows already leaves it on now, now at its right edge', async () => {
		await desktop.fresh(async (app) => {
			const { page } = app;
			await oneOn(app);
			await ready(app);
			const was = await shown(page);
			const at = await dragTime(app, -60);
			assert.ok(at > was.from + MINUTE && at < NOW - MINUTE, `in view: ${new Date(at).toISOString()}`);
			const after = await landed(app);
			// The same left edge at the same scale is the same window, on now: a time pill hides the flow `to` is read off, so it is not compared.
			assert.ok(Math.abs(was.to - NOW) < MINUTE, 'the window was on now');
			assert.ok(Math.abs(after.from - was.from) < MINUTE, `the window moved ${(after.from - was.from) / MINUTE}m`);
			assert.ok(Math.abs(after.pxPerMin / was.pxPerMin - 1) < 0.01, `the window was zoomed: ${was.pxPerMin} → ${after.pxPerMin} px a minute`);
		});
	});

	test('a time dragged from now, relative, moves neither its line nor the window as it turns into its instant (da_xrp4pjsc)', async () => {
		await desktop.fresh(async (app) => {
			const { page, clock } = app;
			await oneOn(app);
			await ready(app);
			/** The instant its line is drawn at, and the window's left edge. */
			const drawn = async () => {
				await landed(app);
				return page.evaluate((sel) => {
					const svg = document.querySelector(`${sel} svg.svg:not(.behind svg)`);
					const s = svg.querySelector('[data-lo]');
					const [lo, hi, from, to] = [s.dataset.lo, s.dataset.hi, Date.parse(s.dataset.from), Date.parse(s.dataset.to)].map(Number);
					const x = (el) => el.getBoundingClientRect().left;
					const px = ((hi - lo) * svg.getBoundingClientRect().width) / svg.viewBox.baseVal.width / (to - from);
					const start = svg.getBoundingClientRect().left + ((lo - svg.viewBox.baseVal.x) * svg.getBoundingClientRect().width) / svg.viewBox.baseVal.width;
					return { line: from + (x(svg.querySelector('line.cursor')) - start) / px, left: from + (x(svg.closest('.picture')) - start) / px };
				}, NOWVIEW);
			};
			const text = () => page.evaluate(() => window.datum.bar.pills().find((p) => p.kind === 'time').text);
			/** `ms` on, and the page's clocks ticked there now, not up to ten real seconds later. */
			const forward = async (ms) => {
				await clock.forward(ms);
				await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')));
			};
			await forward(20_000);
			const at = await dragTime(app, -60);
			assert.match(await text(), /^-t -\d+m$/);
			// A second short of the minute, then a second past it.
			const first = await drawn();
			await forward(59_000);
			// The window is on now, so it goes on with the minute, whatever is chosen: that first, then the switch alone.
			const was = await until(drawn, (w) => w.left - first.left > 30_000);
			assert.match(await text(), /^-t -\d+m$/);
			await forward(2000);
			await until(text, (t) => /^-t \d\d:\d\d$/.test(t));
			const is = await drawn();
			for (const { line } of [was, is]) assert.ok(Math.abs(line - at) < 10_000, `the line is ${(line - at) / 1000} s off its instant`);
			assert.ok(Math.abs(is.left - was.left) < 15_000, `the window moved ${(is.left - was.left) / 1000} s`);
		});
	});

	test('a time dragged in collect out of the window brings it into view', async () => {
		await desktop.fresh(async (app) => {
			const { page } = app;
			await oneOn(app);
			await ready(app);
			const was = await shown(page);
			const at = await dragTime(app, -100, 0.05);
			assert.ok(at < was.from - MINUTE, `out of view: ${new Date(at).toISOString()}`);
			await showing(page, at, at);
		});
	});

	test('a dayview click centres the window on its instant, in view or not', async () => {
		await desktop.fresh(async (app) => {
			const { page } = app;
			await ready(app);
			const was = await shown(page);
			const g = await page.locator('.strip .band[data-days-ago="0"]').evaluate((band) => {
				const day = band.querySelector('svg.svg [data-lo]');
				const ctm = band.querySelector('svg.svg').getScreenCTM();
				const px = (u) => new DOMPoint(u, 0).matrixTransform(ctm).x;
				const box = band.getBoundingClientRect();
				return { from: Date.parse(day.getAttribute('data-from')), to: Date.parse(day.getAttribute('data-to')), lo: px(Number(day.getAttribute('data-lo'))), hi: px(Number(day.getAttribute('data-hi'))), y: box.top + box.height / 2 };
			});
			const x = Math.round(g.lo + ((NOW - 7 * MINUTE - g.from) / (g.to - g.from)) * (g.hi - g.lo));
			await page.mouse.click(x, g.y);
			const c = await until(
				() => page.evaluate(() => window.datum.cursor.of()),
				(c) => c !== null
			);
			const at = Date.parse(c.at);
			assert.ok(at > was.from && at < NOW, `in view: ${new Date(at).toISOString()}`);
			const length = was.to - was.from;
			await until(
				() => shown(page),
				(w) => Math.abs(w.from - (at - length / 2)) < length / 30
			);
		});
	});
});
