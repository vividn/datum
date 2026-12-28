// The now view's past (da_frlgyamz). vividn, 2026-12-28: «stay on the "now"
// part until the selected time is about 90% of the way to the left, and then
// after that, just keep the selected time centered and smoothly pan the nowview
// as you keep scrubbin backwards with the selected time».
//
// What is asserted is where the band draws one instant, frame by frame, and
// where the selected time stands on it.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { ON_COLLECT, startApp, stopApp, todayAt, withApp } from './support/app.mjs';
import { longPressed } from './support/press.mjs';

before(startApp);
after(stopApp);

const NOW = todayAt(15);
const MINUTE = 60_000;
const CLOCK = '[data-time-bubble] .clock';
const NOWVIEW = 'section.pane[data-title="nowview"]';

const SCREENS = {
	desktop: { viewport: { width: 1000, height: 800 }, home: ON_COLLECT },
	phone: { viewport: { width: 390, height: 844 }, device: { isMobile: true, hasTouch: true }, home: ON_COLLECT }
};

/** Each frame from now on: the selected time, where it is drawn, and where ten minutes before now is, whichever picture is on screen. */
const record = (page) =>
	page.evaluate(
		([sel, ref]) => {
			const seen = (window.__past = []);
			window.__pastRead = () => {
				const svg = document.querySelector(`${sel} svg.svg:not(.behind svg)`);
				const [box, view, frame] = [svg.getBoundingClientRect(), svg.viewBox.baseVal, svg.closest('.picture').getBoundingClientRect()];
				const all = [...svg.querySelectorAll('[data-lo]')].map((g) => ({ lo: +g.dataset.lo, hi: +g.dataset.hi, from: Date.parse(g.dataset.from), to: Date.parse(g.dataset.to) }));
				const xOf = (t) => {
					const s = all.find((s) => t >= s.from && t <= s.to);
					return s ? box.left + ((s.lo + ((t - s.from) / (s.to - s.from)) * (s.hi - s.lo) - view.x) * box.width) / view.width : NaN;
				};
				const c = window.datum.cursor.of();
				const at = c && Date.parse(c.at);
				return { at, x: c ? xOf(at) : NaN, band: xOf(ref), left: frame.left, right: frame.right, pxPerMin: xOf(ref) - xOf(ref - 60_000) };
			};
			const read = () => (seen.push(window.__pastRead()), requestAnimationFrame(read));
			requestAnimationFrame(read);
		},
		[NOWVIEW, NOW - 10 * MINUTE]
	);

/** Where the band stands once it has stood still six frames, and the frames since the last look. */
const still = (page) =>
	page.evaluate(async () => {
		const [seen, from, since] = [window.__past, performance.now(), window.__pastLooked ?? 0];
		const xs = () => seen.slice(-6).map((f) => f.band);
		do await new Promise(requestAnimationFrame);
		while (performance.now() - from < 3000 && !(seen.length - since > 6 && Math.max(...xs()) - Math.min(...xs()) < 0.25));
		window.__pastLooked = seen.length;
		return { ...seen.at(-1), frames: seen.slice(Math.max(0, since - 1)).map((f) => f.band) };
	});

/** Where each way of moving the selected time presses, and how far each of its moves goes: the clock's minutes run faster than the band's. */
const WAYS = {
	'collect’s clock': async (page) => {
		const r = await page.locator(CLOCK).boundingBox();
		return { x: r.x + r.width / 2, y: r.y + r.height / 2, by: 4 };
	},
	'a scrub of the clock’s axis': async (page) =>
		page.evaluate((sel) => {
			const svg = document.querySelector(`${sel} svg.svg:not(.behind svg)`);
			const [b, a] = [svg.closest('.picture').getBoundingClientRect(), svg.querySelector('path.clock-axis').getBoundingClientRect()];
			return { x: b.left + b.width / 2, y: (b.top + a.bottom) / 2, by: 12 };
		}, NOWVIEW),
	'a long press dragged': async (page) => {
		const r = await page.locator(`${NOWVIEW} .picture`).first().boundingBox();
		return { x: r.x + r.width / 2, y: r.y + r.height / 2, by: 12, hold: true };
	}
};

/** An app on its window on now, a state in it, each frame recorded. */
const opened = (options, fn) =>
	withApp(
		async (app) => {
			const { page } = app;
			assert.equal((await app.run(['switch', 'mood', 'bad', '-t', '13:00'])).code, 0);
			await app.redraw();
			await page.locator(CLOCK).waitFor();
			await page.locator(`${NOWVIEW} svg.svg .gridline`).first().waitFor({ state: 'attached' });
			await app.idle();
			await record(page);
			await fn(app);
			assert.deepEqual(app.errors, []);
		},
		{ ...options, clock: NOW }
	);

for (const [screen, options] of Object.entries(SCREENS))
	describe(`the now view's past, ${screen}`, { concurrency: true }, () => {
		for (const [way, aim] of Object.entries(WAYS))
			test(`${way} going back leaves the window on now until near its far end, then keeps the time centered, and forward again rests on now`, async () => {
				await opened(options, async (app) => {
					const { page } = app;
					const { x, y, by, hold } = await aim(page);
					await page.mouse.move(x, y);
					await page.mouse.down();
					if (hold) await longPressed(page);
					const home = await still(page);
					const wide = home.right - home.left;
					let dx = 0;
					const go = async (d) => {
						await page.mouse.move(x + (dx += d), y);
						return { dx, ...(await still(page)) };
					};
					const back = [];
					while (back.length < 60 && x + dx - by > 2 && !(back.at(-1)?.band - home.band > wide / 2 + 30)) back.push(await go(-by));
					const forth = [];
					while (dx < 0) forth.push(await go(by));
					await page.mouse.up();
					await app.idle();
					const end = await still(page);
					const said = (s) => `at ${s.dx}px, the time ${(s.at - NOW) / MINUTE}m at ${Math.round(s.x)}px, the band slid ${s.frames.map((f) => Math.round(f - home.band)).join(' ')}`;

					// Where the window on now would draw each time: the far tenth is where it goes with it.
					const onNow = (s) => home.band + ((s.at - (NOW - 10 * MINUTE)) / MINUTE) * home.pxPerMin - home.left;
					const slid = (s) => s.band - home.band;
					const went = back.findIndex((s) => Math.abs(slid(s)) > 0.5);
					assert.ok(went > 0, `the window never went: ${said(back.at(-1))}`);
					for (const s of back.slice(0, went)) {
						assert.ok(s.frames.every((f) => Math.abs(f - home.band) <= 0.5), `the band moved before the far tenth, ${said(s)}`);
						assert.ok(s.at === null || onNow(s) > wide * 0.05, `the band stood still past the far tenth, ${said(s)}`);
					}
					assert.ok(onNow(back[went]) < wide * 0.15, `the band went before the far tenth, ${said(back[went])}`);

					// Its middle, short of the now section the window on now keeps at its end.
					const middle = back[went].x;
					assert.ok(middle > home.left + wide * 0.4 && middle < home.left + wide * 0.5 + 1, `the time was not centered, ${said(back[went])}`);
					const steps = back.slice(went);
					assert.ok(steps.length > 3, `the drag ended ${steps.length} moves after the window went`);
					for (const s of steps) assert.ok(Math.abs(s.x - middle) <= 1.5, `the time left the middle, ${said(s)}`);
					// Forward again it stays there until the window is on now.
					for (const s of forth.filter((s) => s.at !== null)) {
						const want = Math.max(middle, onNow(s) + home.left);
						assert.ok(Math.abs(s.x - want) <= 1.5, `coming forward the time was not at ${Math.round(want)}px, ${said(s)}`);
					}
					assert.ok(Math.abs(slid(forth.at(-1))) <= 0.5 && Math.abs(slid(end)) <= 0.5, `the window did not rest on now, ${said(forth.at(-1))}`);

					for (const [i, s] of [...back, ...forth].entries()) {
						const jumps = s.frames.slice(1).map((f, k) => f - s.frames[k]);
						const total = s.frames.at(-1) - s.frames[0];
						// The glide covers 23% of what is left in a 16 ms frame and 41% in the slowest it counts; a jump covers it all.
						const most = Math.max(0, ...jumps.map(Math.abs));
						assert.ok(most <= Math.max(2, Math.abs(total) / 2), `${Math.round(total)}px came ${Math.round(most)}px in one frame, ${said(s)}`);
						// And it only ever goes on: a fly begun again came back first.
						assert.ok(jumps.every((j) => j * Math.sign(total) >= -0.5), `the band came back, ${said(s)}`);
						// Only the first is most of half a window: after it, each is as long as the time's own step.
						const before = [...back, ...forth][i - 1];
						if (i !== went && before?.at && s.at) assert.ok(Math.abs(total) <= (Math.abs(s.at - before.at) / MINUTE) * home.pxPerMin + 1, `the band went further than the time, ${said(s)}`);
					}
				});
			});

		test('a scrub let go of past the far end keeps its time in the middle as datum’s picture lands, and the time cleared brings the window back on now', async () => {
			await opened(options, async (app) => {
				const { page } = app;
				const home = await still(page);
				const { x, y } = await WAYS['a scrub of the clock’s axis'](page);
				await page.mouse.move(x, y);
				await page.mouse.down();
				// The picture of each window asked for waits for the lift: the band slides the one under the finger.
				for (let to = x - 12; to > home.left - 40 && to > 2; to -= 12) await page.mouse.move(to, y);
				const down = await still(page);
				assert.ok(down.band - home.band > (home.right - home.left) * 0.4, `the window did not go back: ${Math.round(down.band - home.band)}px`);
				await app.idle();
				await page.mouse.up();
				await app.idle();
				const up = await still(page);
				assert.equal(up.at, down.at, 'the lift moved the time');
				for (const f of up.frames) assert.ok(Math.abs(f - down.band) <= 1.5, `the lift moved the band ${Math.round(f - down.band)}px`);
				await page.evaluate(() => window.datum.cursor.point(null));
				await app.idle();
				const cleared = await still(page);
				assert.ok(Math.abs(cleared.band - home.band) <= 0.5, `the window came back ${Math.round(cleared.band - home.band)}px off now`);
			});
		});
	});
