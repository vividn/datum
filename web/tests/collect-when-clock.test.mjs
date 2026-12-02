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
// vividn, 2026-12-02 (da-3bm9x), of the phone's two halves: «it should be one
// column, it also doesn't seem resizable/smaller», «on larger widths the extra
// buttons for the time and dur sections can then fill in the space (like -D,
// the exact time/date, etc)», «3 columns even».
//
// Each at a desktop's 1000×800, where the section is a row, a phone's
// 390×844, where it stands as one column, its options a second and a third,
// and an iPhone SE's 375×667, where the column is taller than the section and
// scrolls under its clock (da-z8dmg: it fell back to two halves side by side).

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
	phone: { viewport: { width: 390, height: 844 }, device: { isMobile: true, hasTouch: true }, home: ON_COLLECT },
	se: { viewport: { width: 375, height: 667 }, device: { isMobile: true, hasTouch: true }, home: ON_COLLECT }
};
const PHONES = new Set(['phone', 'se']);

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
/** Each of an element's own box and its children's, as one: a part's options are `display: contents` in columns. */
const boxAll = (page, selector) =>
	page
		.locator(selector)
		.first()
		.evaluate((e) => {
			const rs = [e, ...e.children].map((x) => x.getBoundingClientRect()).filter((r) => r.width && r.height);
			const [left, top, right, bottom] = [Math.min(...rs.map((r) => r.left)), Math.min(...rs.map((r) => r.top)), Math.max(...rs.map((r) => r.right)), Math.max(...rs.map((r) => r.bottom))];
			return { left, top, right, bottom, width: right - left, height: bottom - top };
		});
/**
 * The section as drawn: its width, whether it is a row, and the columns its
 * controls stand in, the x-ranges of every button and input inside its edges
 * and not hidden, merged where they overlap.
 */
const drawn = (page) =>
	page.locator(WHEN).evaluate((w) => {
		const s = w.getBoundingClientRect();
		const shown = [...w.querySelectorAll('button, input')]
			.filter((b) => !b.closest('.hid, [inert]') && getComputedStyle(b).visibility !== 'hidden')
			.map((b) => b.getBoundingClientRect())
			.filter((r) => r.width > 0 && r.left >= s.left - 1 && r.right <= s.right + 1)
			.sort((a, b) => a.left - b.left);
		const columns = [];
		for (const r of shown) {
			const last = columns.at(-1);
			if (last && r.left < last.right) last.right = Math.max(last.right, r.right);
			else columns.push({ left: r.left, right: r.right });
		}
		return { width: s.width, row: w.classList.contains('row'), columns: columns.length, open: w.querySelector('[data-when-clock]').getAttribute('aria-expanded') === 'true' };
	});
/** The clock dragged `dx` toward the rows (negative, back toward the strip), returning the section's width at the far end of the drag. */
const dragClock = async (page, dx, way) => {
	const c = mid(await box(page, CLOCK));
	await page.mouse.move(c.x, c.y);
	await page.mouse.down();
	const step = Math.sign(dx) * 4;
	for (let d = step; Math.abs(d) <= Math.abs(dx); d += step) await page.mouse.move(c.x + way * d, c.y);
	const at = (await drawn(page)).width;
	await page.mouse.up();
	await glided(page);
	return at;
};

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
					steps.push(await seen());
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

				// Back as far as the screen lets it, again while it is open: narrower each time, and closed.
				const shut = [];
				for (let i = 0; i < 4 && (await page.locator(CLOCK).getAttribute('aria-expanded')) === 'true'; i++) {
					const from = mid(await box(page, CLOCK));
					const open = (await widths(page)).section;
					const back = way > 0 ? from.x - 2 : options.viewport.width - from.x - 2;
					const narrowest = await dragClock(page, -back, way);
					shut.push({ open, mid: narrowest, rest: (await widths(page)).section });
				}
				const told = JSON.stringify(shut);
				assert.ok(shut.every((s) => s.mid < s.open && s.rest < s.open), `a drag back did not narrow it: ${told}`);
				assert.equal(await page.locator(CLOCK).getAttribute('aria-expanded'), 'false', `dragged shut, it stayed open: ${told}`);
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
				const [t, d, tb, db, clock] = await Promise.all([
					boxAll(page, `${WHEN} [data-more="time"]`),
					boxAll(page, `${WHEN} [data-more="dur"]`),
					...[`${WHEN} [data-part="time"]`, `${WHEN} [data-part="dur"]`, CLOCK].map((s) => box(page, s))
				]);
				const say = JSON.stringify({ t, d, tb, db, clock });
				assert.ok(t.bottom <= d.top + 0.5, `time's options are not over dur's: ${say}`);
				// By its button: the time's end level with the time's, the dur's begin level with the dur's, never past the clock.
				// An SE's section is shorter than the column, with no room above the clock for the time's: they close up on it (da-z8dmg).
				if (screen === 'se') {
					assert.ok(Math.abs(t.bottom - mid(clock).y) <= 6 && Math.abs(d.top - mid(clock).y) <= 6, `the options are not closed up on the clock: ${say}`);
				} else if (tb.bottom < clock.top) {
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

		// vremya on da-fp5e5: a drag's own click told from a tap by its time, 300 ms, toggled the section on a device
		// busy between the lift and the click. A busy device here: each lift holds the main thread 400 ms after its
		// pointerup and mouseup, before the click.
		test('a drag’s own click, late behind a busy lift, is still the drag’s: the clock’s and a pill’s toggle nothing', async () => {
			await at(async ({ page }) => {
				await page.evaluate(() => {
					window.clicked = [];
					addEventListener('click', (e) => {
						const on = e.target.closest('[data-when-clock], [data-part]');
						window.clicked.push(on ? (on.getAttribute('data-part') ?? 'clock') : e.target.className || e.target.tagName);
					}, true);
					addEventListener('mouseup', () => {
						for (const t = performance.now(); performance.now() - t < 400; );
					});
				});
				/** Pressed on `selector` and moved `dx`, or back to it where it stops following the finger, so the lift is on it. */
				const drag = async (selector, dx) => {
					const c = mid(await box(page, selector));
					await page.evaluate(() => (window.clicked = []));
					await page.mouse.move(c.x, c.y);
					await page.mouse.down();
					for (let d = 4; d <= Math.abs(dx); d += 4) {
						const x = c.x + Math.sign(dx) * d;
						await page.mouse.move(x, c.y);
						const on = mid(await box(page, selector)).x;
						if (d > 8 && Math.abs(on - x) > 2) {
							await page.mouse.move(on, c.y);
							break;
						}
					}
					await page.mouse.up();
					await glided(page);
					return page.evaluate(() => window.clicked);
				};
				const way = (await page.locator(WHEN).evaluate((w) => w.classList.contains('right'))) ? -1 : 1;
				assert.equal(await page.locator(CLOCK).getAttribute('aria-expanded'), 'false');
				// As far as the clock follows, which opens it: a phone's column at its full width, a desktop's past half of it.
				const clicks = await drag(CLOCK, way * 160);
				assert.ok(clicks.includes('clock'), `the drag's click did not reach the clock, so nothing here is tested: ${clicks}`);
				assert.equal(await page.locator(CLOCK).getAttribute('aria-expanded'), 'true', 'the drag opened it, and its late click closed it again');

				await page.evaluate(() => window.datum.cursor.point({ rel: 5 }));
				const pill = `${WHEN} .pill[data-pill="time"] .said`;
				await page.locator(pill).waitFor();
				const full = await page.locator(pill).getAttribute('aria-expanded');
				// Just past the slop: the pill is narrow, and a lift off it clicks no button.
				const pillClicks = await drag(pill, 8);
				assert.ok(pillClicks.includes('time'), `the drag's click did not reach the pill, so nothing here is tested: ${pillClicks}`);
				assert.equal(await page.locator(pill).getAttribute('aria-expanded'), full, 'the pill dragged, its late click toggled the options');
				assert.notEqual((await pills(page)).join(), 'time:-q', 'the drag moved no time');

				// A tap is still a tap after a drag.
				await page.locator(pill).click();
				await until(() => page.locator(pill).getAttribute('aria-expanded'), (e) => e !== full);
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

		test('narrow, it is one column, every button on the clock’s center and as narrow as its widest; on a desktop, a row', async () => {
			await at(async ({ page }) => {
				await open(page);
				const got = await page.locator(WHEN).evaluate((w) => ({
					width: w.getBoundingClientRect().width,
					buttons: [...w.querySelectorAll('.column :is(button.step, [data-part]), [data-when-clock]')].map((b) => {
						const r = b.getBoundingClientRect();
						return { x: r.left + r.width / 2, y: r.top + r.height / 2, width: r.width };
					})
				}));
				const say = JSON.stringify(got);
				assert.equal(got.buttons.length, 7, say);
				const along = PHONES.has(screen) ? 'x' : 'y';
				for (const b of got.buttons) assert.ok(Math.abs(b[along] - got.buttons[0][along]) <= 2, `not one ${PHONES.has(screen) ? 'column' : 'row'}: ${say}`);
				if (PHONES.has(screen)) {
					// Its widest button and the triangles out of its sides, no more.
					const widest = Math.max(...got.buttons.map((b) => b.width));
					assert.ok(got.width - widest < 32, `wider than its buttons: ${say}`);
					assert.equal((await drawn(page)).columns, 1, say);
				}
			});
		});

		test('a column taller than the section scrolls under its clock, which stays on its gap', async () => {
			await at(async ({ page }) => {
				await open(page);
				if ((await drawn(page)).row) return;
				const gapped = async () => {
					const [t, d, c, w] = await Promise.all([`${WHEN} [data-part="time"]`, `${WHEN} [data-part="dur"]`, CLOCK, WHEN].map((s) => box(page, s)));
					return { mid: (t.bottom + d.top) / 2 - mid(c).y, t, d, c, w };
				};
				const scroll = (to) =>
					page.locator(`${WHEN} .column`).evaluate(async (c, to) => {
						const r = c.parentElement;
						r.scrollTop = to === 'top' ? 0 : r.scrollHeight;
						for (let i = 0; i < 3; i++) await new Promise((done) => requestAnimationFrame(done));
						return r.scrollHeight - r.clientHeight;
					}, to);
				const at0 = await gapped();
				assert.ok(Math.abs(at0.mid) <= 2, `opened, the clock is not on the column's gap: ${JSON.stringify(at0)}`);
				for (const to of ['top', 'bottom']) {
					const room = await scroll(to);
					if (screen === 'se') assert.ok(room > 0, 'the column fits the SE: nothing to scroll');
					const g = await gapped();
					assert.ok(Math.abs(g.mid) <= 2, `scrolled to its ${to}, the clock left the gap: ${JSON.stringify(g)}`);
					const far = await box(page, `${WHEN} [data-${to === 'top' ? 'earlier' : 'longer'}="5"]`);
					assert.ok(far.top >= g.w.top - 0.5 && far.bottom <= g.w.bottom + 0.5, `scrolled to its ${to}, its last button is not in the section: ${JSON.stringify({ far, w: g.w })}`);
				}
			});
		});

		test('widened by the clock’s drag, its options come as a second column and then a third, never a fourth; dragged back it narrows, and past one column closes', async (t) => {
			await at(async ({ page }) => {
				await open(page);
				if ((await drawn(page)).row) return t.skip('a row: its options stand out over the rows, as #2255 left them');
				const way = (await page.locator(WHEN).evaluate((w) => w.classList.contains('right'))) ? -1 : 1;
				const c = mid(await box(page, CLOCK));
				await page.mouse.move(c.x, c.y);
				await page.mouse.down();
				const room = way > 0 ? options.viewport.width - c.x - 4 : c.x - 4;
				const out = [];
				for (let dx = 4; dx <= room; dx += 4) {
					await page.mouse.move(c.x + way * dx, c.y);
					out.push(await drawn(page));
				}
				await page.mouse.up();
				await glided(page);
				const say = JSON.stringify(out.map((s) => [Math.round(s.width), s.columns]));
				assert.ok(
					out.every((s, i) => i === 0 || (s.width >= out[i - 1].width - 0.5 && s.columns >= out[i - 1].columns)),
					`it narrowed, or a column went, as it widened: ${say}`
				);
				assert.deepEqual([...new Set(out.map((s) => s.columns))].filter((n) => n > 1), [2, 3], `not a second column, then a third: ${say}`);
				const rest = await drawn(page);
				assert.equal(rest.columns, 3, `let go far, it is not three columns: ${JSON.stringify(rest)}`);
				assert.ok(rest.width <= (await box(page, WIDGET)).width, 'three columns are wider than the pane');
				// Every option inside the section and on the screen, none scrolled or cut away (da-z8dmg).
				const off = await page.locator(WHEN).evaluate((w) => {
					const s = w.getBoundingClientRect();
					const inside = (x, y) => x >= Math.max(s.left, 0) && x <= Math.min(s.right, innerWidth) && y >= Math.max(s.top, 0) && y <= Math.min(s.bottom, innerHeight);
					return [...w.querySelectorAll('[data-when-more] :is(button, input)')]
						.map((b) => [b.dataset, b.getBoundingClientRect()])
						.filter(([, r]) => !inside(r.left + r.width / 2, r.top + r.height / 2))
						.map(([d, r]) => ({ ...d, x: Math.round(r.left), y: Math.round(r.top) }));
				});
				assert.deepEqual(off, [], `options off the section or the screen, of ${JSON.stringify(await box(page, WHEN))}`);

				// Back, a column at a time: each drag narrows it, and the last closes it.
				const seen = [rest.columns];
				for (const back of [90, 50, 40]) {
					const before = (await drawn(page)).width;
					const during = await dragClock(page, -back, way);
					const after = await drawn(page);
					assert.ok(during < before, `dragged back ${back}px, it did not narrow: ${JSON.stringify({ before, during })}`);
					seen.push(after.open ? after.columns : 0);
				}
				assert.deepEqual(seen, [3, 2, 1, 0], 'dragged back, it did not rest at two columns, then one, then closed');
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
