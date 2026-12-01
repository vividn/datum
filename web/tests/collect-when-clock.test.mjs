// Collect's time section around its clock (da-34v9m), vividn, 2026-12-01:
// «move the time and dur labels out of the button and instead put it right by
// the clock button so in dim text above and below the clock button. The time
// section should have a reversed order so it's a mirror of the dur section»;
// «put a horizontal drag icon on those buttons (|||)»; «the clock button
// should be draggable left and right, as the time section get's bigger start
// showing more of the time/dur buttons»; fully open, «show the time and dur
// sections aligned with their buttons rather than in the middle of the
// section (so time on top, dur on bottom)»; and at 14:35, «fill in the clock
// button with the accent background, and put a little x next to the clock
// icon … Clicking that clears the time/dur and closes the time section again
// (if it was closed before)», «if the time section is wide enough show a
// little x button next to the time/dur indicator … which clears just that»,
// «if you select a time via clicking on an axis in the nowview, open the time
// section automatically».
//
// Each at a desktop's 1000×800, where the section is a row, and a phone's
// 390×844, where it stands as two halves.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { ON_COLLECT, startApp, stopApp, todayAt, withApp } from './support/app.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const WIDGET = 'section.pane[data-title="collect"]';
const WHEN = `${WIDGET} [data-when]`;
const CLOCK = `${WHEN} [data-when-clock]`;
const NOWVIEW = 'section.pane[data-title="nowview"]';
const SEED = ['setup mood --verb switch --states good,bad,meh', 'setup coffee --verb occur', 'switch mood bad -t 13:00'];

const SCREENS = {
	desktop: { viewport: { width: 1000, height: 800 }, home: ON_COLLECT },
	phone: { viewport: { width: 390, height: 844 }, device: { isMobile: true, hasTouch: true }, home: ON_COLLECT }
};

/**
 * Whatever the section has started gliding, done. A finished one is skipped and
 * a frame given between waits: a half closing is listed finished until Svelte
 * takes it out, which a loop of settled promises would never let it do.
 */
const glided = (page) =>
	page.locator(WHEN).evaluate(async (w) => {
		const frame = () => new Promise((done) => requestAnimationFrame(done));
		await frame();
		await frame();
		for (let a; (a = w.getAnimations({ subtree: true }).filter((x) => x.playState !== 'finished')).length; await frame()) await Promise.allSettled(a.map((x) => x.finished));
	});
const box = (page, selector) => page.locator(selector).first().evaluate((e) => JSON.parse(JSON.stringify(e.getBoundingClientRect())));
const mid = (r) => ({ x: r.left + r.width / 2, y: r.top + r.height / 2 });
const open = async (page) => {
	if ((await page.locator(`${CLOCK}[aria-expanded="false"]`).count()) > 0) await page.locator(CLOCK).click();
	await glided(page);
};
const pills = (page) => page.evaluate(() => window.datum.bar.pills().map((p) => `${p.kind}:${p.text}`));
/** The section's width, and its options' past it. */
const widths = (page) =>
	page.locator(WHEN).evaluate((w) => ({ section: w.getBoundingClientRect().width, options: w.querySelector('[data-when-more]')?.getBoundingClientRect().width ?? 0 }));

for (const [screen, options] of Object.entries(SCREENS)) {
	// Collect in front, as a first visit opens it a tap later: a phone's `main` has no collect.
	const at = (fn) =>
		withApp(
			async (app) => {
				for (const line of SEED) assert.equal((await app.run(line.split(' '))).code, 0, line);
				await app.redraw();
				await app.page.locator(CLOCK).waitFor();
				await fn(app);
			},
			{ ...options, clock: todayAt(15) }
		);

	describe(`collect's time section, ${screen}`, () => {
		test('its words stand by the clock, time over it and dur under it, and the buttons wear the grip and their triangles, no word', async () => {
			await at(async ({ page }) => {
				await open(page);
				const [clock, time, dur] = await Promise.all([CLOCK, `${WHEN} [data-when-label="time"]`, `${WHEN} [data-when-label="dur"]`].map((s) => box(page, s)));
				const say = JSON.stringify({ clock, time, dur });
				assert.ok(time.bottom <= clock.top + 0.5 && clock.top - time.bottom < 6, `time is not just over the clock: ${say}`);
				assert.ok(dur.top >= clock.bottom - 0.5 && dur.top - clock.bottom < 6, `dur is not just under the clock: ${say}`);
				for (const r of [time, dur]) assert.ok(Math.abs(mid(r).x - mid(clock).x) < 1, `a word is not centred on the clock: ${say}`);
				for (const kind of ['time', 'dur']) {
					const b = page.locator(`${WHEN} [data-part="${kind}"]`);
					assert.equal((await b.innerText()).trim(), '', `${kind}: the button still says a word`);
					assert.equal(await b.locator('[data-grip]').count(), 1, `${kind}: no grip`);
					assert.equal(await b.locator('[data-drags]').count(), 2, `${kind}: its triangles went`);
				}
			});
		});

		test("the time half mirrors the dur half about the clock: time and dur nearest it, a minute next, five furthest", async () => {
			await at(async ({ page }) => {
				await open(page);
				const c = mid(await box(page, CLOCK));
				const far = async (s) => {
					const p = mid(await box(page, `${WHEN} ${s}`));
					return Math.hypot(p.x - c.x, p.y - c.y);
				};
				const time = [await far('[data-part="time"]'), await far('[data-earlier="1"]'), await far('[data-earlier="5"]')];
				const dur = [await far('[data-part="dur"]'), await far('[data-longer="1"]'), await far('[data-longer="5"]')];
				const say = JSON.stringify({ time, dur });
				for (const side of [time, dur]) assert.ok(side[0] < side[1] && side[1] < side[2], `not going out from the clock: ${say}`);
				for (const i of [0, 1, 2]) assert.ok(Math.abs(time[i] - dur[i]) <= 2, `not a mirror: ${say}`);
			});
		});

		test('the clock dragged opens the section as it goes, more buttons the wider, and let go far it is fully open', async () => {
			await at(async ({ page }) => {
				const c = mid(await box(page, CLOCK));
				const way = (await page.locator(WHEN).evaluate((w) => w.classList.contains('right'))) ? -1 : 1;
				const seen = () =>
					page.locator(WHEN).evaluate((w) => ({
						width: w.getBoundingClientRect().width,
						buttons: [...w.querySelectorAll('.column :is(button.step, [data-part])')].filter((b) => !(b.closest('.pill') ?? b).classList.contains('hid')).length,
						options: w.querySelector('[data-when-more]')?.getBoundingClientRect().width ?? 0
					}));
				const steps = [];
				await page.mouse.move(c.x, c.y);
				await page.mouse.down();
				const room = way > 0 ? options.viewport.width - c.x - 4 : c.x - 4;
				for (let dx = 4; dx <= Math.min(320, room); dx += 4) {
					await page.mouse.move(c.x + way * dx, c.y);
					if (dx % 24 === 0) steps.push(await seen());
				}
				const say = JSON.stringify(steps);
				assert.ok(
					steps.every((s, i) => i === 0 || s.width >= steps[i - 1].width - 0.5),
					`it narrowed as it went: ${say}`
				);
				assert.ok(
					steps.every((s, i) => i === 0 || s.buttons >= steps[i - 1].buttons),
					`a button went as it widened: ${say}`
				);
				const counts = [...new Set(steps.map((s) => s.buttons))];
				assert.ok(counts.length >= 3 && counts.at(-1) === 6, `the buttons did not come a few at a time: ${say}`);
				assert.ok(steps.at(-1).options > 0, `the options did not open past the column: ${say}`);
				await page.mouse.up();
				await glided(page);
				assert.equal(await page.locator(CLOCK).getAttribute('aria-expanded'), 'true');
				await page.locator(`${WHEN} [data-when-more]`).waitFor();

				// Back past where it opens from: closed.
				const from = mid(await box(page, CLOCK));
				await page.mouse.move(from.x, from.y);
				await page.mouse.down();
				const open = (await widths(page)).section;
				const back = way > 0 ? from.x - 2 : options.viewport.width - from.x - 2;
				assert.ok(back > open / 2, `no room on screen to drag it shut: ${JSON.stringify({ from, open })}`);
				for (let dx = 4; dx <= back; dx += 4) await page.mouse.move(from.x - way * dx, from.y);
				await page.mouse.up();
				await glided(page);
				assert.equal(await page.locator(CLOCK).getAttribute('aria-expanded'), 'false', 'dragged shut, it stayed open');
				assert.equal(await page.locator(`${WHEN} [data-part]`).count(), 0);
				// A tap still opens it.
				await page.locator(CLOCK).click();
				await page.locator(`${WHEN} [data-part="time"]`).waitFor();
			});
		});

		test("fully open, the time's options stand over the dur's, each by its own button", async () => {
			await at(async ({ page }) => {
				await open(page);
				const shown = await widths(page);
				await page.locator(`${WHEN} [data-part="time"]`).click();
				await page.locator(`${WHEN} [data-when-more~="time"][data-when-more~="dur"]`).waitFor();
				await glided(page);
				const full = await widths(page);
				console.log(`${screen}: shown ${Math.round(shown.section)}px, full ${Math.round(full.section)}+${Math.round(full.options)}px`);
				const [t, d, tb, db, clock] = await Promise.all(
					[`${WHEN} [data-more="time"]`, `${WHEN} [data-more="dur"]`, `${WHEN} [data-part="time"]`, `${WHEN} [data-part="dur"]`, CLOCK].map((s) => box(page, s))
				);
				const say = JSON.stringify({ t, d, tb, db, clock });
				assert.ok(t.bottom <= d.top + 0.5, `time's options are not over dur's: ${say}`);
				// By its button: the time's end level with the time's, the dur's begin level with the dur's, never past the clock.
				if (tb.bottom < clock.top) {
					assert.ok(Math.abs(t.bottom - tb.bottom) <= 12 && t.bottom <= mid(clock).y, `time's options are not by time: ${say}`);
					assert.ok(Math.abs(d.top - db.top) <= 12 && d.top >= mid(clock).y, `dur's options are not by dur: ${say}`);
				}
			});
		});

		test('a time or a length chosen fills the clock with a ×, which clears both and closes the section if it was closed when they were chosen', async () => {
			await at(async ({ page }) => {
				const clear = page.locator(`${WHEN} [data-when-clear]`);
				const filled = () => page.locator(CLOCK).evaluate((b) => b.classList.contains('chosen') && getComputedStyle(b).backgroundColor === getComputedStyle(b).borderColor);
				assert.equal(await clear.count(), 0, 'a × with nothing chosen');
				assert.equal(await filled(), false);

				// Chosen while closed, as the bar or a picture chooses one.
				await page.evaluate(() => window.datum.cursor.point({ rel: 5 }));
				await clear.waitFor();
				assert.equal(await filled(), true, 'the clock is not filled');
				await open(page);
				await page.locator(`${WHEN} [data-longer="5"]`).click();
				assert.deepEqual((await pills(page)).sort(), ['dur:5m', 'time:-q']);
				await clear.click();
				await page.locator(`${CLOCK}[aria-expanded="false"]`).waitFor();
				assert.deepEqual(await pills(page), []);
				assert.equal(await clear.count(), 0);

				// Chosen while open: cleared, it stays open.
				await open(page);
				await page.locator(`${WHEN} [data-earlier="1"]`).click();
				await clear.click();
				await until(() => pills(page), (p) => p.length === 0);
				assert.equal(await page.locator(CLOCK).getAttribute('aria-expanded'), 'true');
			});
		});

		test('wide, a × beside each indicator clears it alone; in its column, none', async () => {
			await at(async ({ page }) => {
				await open(page);
				await page.locator(`${WHEN} [data-earlier="5"]`).click();
				await page.locator(`${WHEN} [data-longer="5"]`).click();
				assert.equal(await page.locator(`${WHEN} [data-unset]`).count(), 0, 'a × beside an indicator while narrow');
				await page.locator(`${WHEN} .pill[data-pill="time"] .said`).click();
				await page.locator(`${WHEN} [data-when-more]`).waitFor();
				await glided(page);
				for (const kind of ['time', 'dur']) {
					const [x, pill] = await Promise.all([box(page, `${WHEN} [data-unset="${kind}"]`), box(page, `${WHEN} .pill[data-pill="${kind}"]`)]);
					assert.ok(x.left >= pill.right && x.left - pill.right < 16 && Math.abs(mid(x).y - mid(pill).y) < 2, `${kind}: its × is not beside it: ${JSON.stringify({ x, pill })}`);
				}
				await page.locator(`${WHEN} [data-unset="time"]`).click();
				await until(() => pills(page), (p) => p.join() === 'dur:5m');
				await page.locator(`${WHEN} [data-unset="dur"]`).waitFor();
				await page.locator(`${WHEN} [data-unset="dur"]`).click();
				await until(() => pills(page), (p) => p.length === 0);
			});
		});

		test('a tap on the now view’s clock axis opens the closed section with the time on it, and the clock’s × closes it again', async () => {
			await at(async ({ page }) => {
				assert.equal(await page.locator(`${CLOCK}[aria-expanded="false"]`).count(), 1);
				// The line runs far past the picture: the part of it on screen.
				const [line, frame] = await Promise.all([box(page, `${NOWVIEW} svg.svg path.clock-axis`), box(page, `${NOWVIEW} .picture`)]);
				const axis = { left: Math.max(line.left, frame.left), right: Math.min(line.right, frame.right), top: Math.max(line.top, frame.top), bottom: Math.min(line.bottom, frame.bottom) };
				const vertical = axis.bottom - axis.top > axis.right - axis.left;
				// A third of the way along, just off the axis's line, as a reader's press is.
				await page.mouse.click(vertical ? axis.left - 6 : axis.left + (axis.right - axis.left) / 3, vertical ? axis.top + (axis.bottom - axis.top) / 3 : axis.bottom + 6);
				await page.locator(`${CLOCK}[aria-expanded="true"]`).waitFor();
				await page.locator(`${WHEN} .pill[data-pill="time"] .said`).waitFor();
				assert.equal(await page.evaluate(() => window.datum.cursor.of()?.from), 'nowview');
				await page.locator(`${WHEN} [data-when-clear]`).click();
				await page.locator(`${CLOCK}[aria-expanded="false"]`).waitFor();
				assert.deepEqual(await pills(page), []);
			});
		});
	});
}
