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
// vividn, 2026-12-04 (da-t5n4h): the triangles inside the time and dur handles
// and the section narrower for it, the words «a little bit further out from the
// clock button» and «a bit brighter», the buttons «in towards the middle», «the
// slide open doesn't work at all, it jumps around and then always goes back to
// what it was», «an accent outline even when closed», and «when a time or dur
// is active, turn the clock button into an x button rather than having the x
// off to the side … make a nice animation where the clock hands turn into an
// x», the other ×s and `clear`s gone; a time with seconds and a 2-digit length
// either way inside their handles.
//
// Each at a desktop's 1000×800, where the section is a row, a phone's
// 390×844, where it stands as one column, its options a second and a third,
// and an iPhone SE's 375×667, where the column is taller than the section and
// scrolls under its clock (da-z8dmg: it fell back to two halves side by side).

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { ON_COLLECT, startApp, stopApp, todayAt, withApp } from './support/app.mjs';
import { until } from './support/until.mjs';
import { PHONE } from './support/layout.mjs';
import { lessonTab } from './support/tutorial.mjs';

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

/** WCAG's contrast of two `rgb()` colors, the first `alpha` over the second. */
const contrast = (fg, bg, alpha = 1) => {
	const [f, b] = [fg, bg].map((c) => c.match(/[\d.]+/g).slice(0, 3).map(Number));
	const mixed = f.map((v, i) => v * alpha + b[i] * (1 - alpha));
	const lum = (rgb) => rgb.map((v) => ((v /= 255) <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)).reduce((sum, v, i) => sum + v * [0.2126, 0.7152, 0.0722][i], 0);
	const [x, y] = [lum(mixed), lum(b)].sort((p, q) => q - p);
	return (x + 0.05) / (y + 0.05);
};
/** The page's accent, as a computed `rgb()`. */
const accent = (page) =>
	page.evaluate(() => {
		const probe = Object.assign(document.createElement('i'), { style: 'color: var(--accent)' });
		document.body.append(probe);
		const c = getComputedStyle(probe).color;
		probe.remove();
		return c;
	});
/** Each hand's turn, in degrees, as drawn. */
const hands = (page) =>
	page.locator(CLOCK).evaluate((b) =>
		[...b.querySelectorAll('.hand')].map((h) => {
			const m = new DOMMatrix(getComputedStyle(h).transform);
			return Math.round((Math.atan2(m.b, m.a) * 180) / Math.PI);
		})
	);
/** Every element of each indicator or button in the column that stands out of its border box: none, where nothing bleeds. */
const bleeding = (page) =>
	page.locator(WHEN).evaluate((w) =>
		[...w.querySelectorAll('.column :is(button.step, button.word, .pill)')].flatMap((b) => {
			const r = b.getBoundingClientRect();
			return [...b.querySelectorAll('*')]
				.map((k) => [k, k.getBoundingClientRect()])
				.filter(([, q]) => q.width && (q.left < r.left - 0.5 || q.right > r.right + 0.5 || q.top < r.top - 0.5 || q.bottom > r.bottom + 0.5))
				.map(([k]) => `${b.dataset.pill ?? b.dataset.part ?? b.innerText}: ${k.tagName} «${k.textContent}»`);
		})
	);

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
		test('its words stand by the clock, time over it and dur under it, a little out from it and legible, and the buttons wear the grip and their triangles inside them, no word', async () => {
			await at(async ({ page }) => {
				await open(page);
				const [clock, time, dur] = await Promise.all([CLOCK, `${WHEN} [data-when-label="time"]`, `${WHEN} [data-when-label="dur"]`].map((s) => box(page, s)));
				const say = JSON.stringify({ clock, time, dur });
				// Out from the clock (da-t5n4h: it was 1px), still by it.
				assert.ok(clock.top - time.bottom >= 3 && clock.top - time.bottom < 8, `time is not just over the clock, a little out: ${say}`);
				assert.ok(dur.top - clock.bottom >= 3 && dur.top - clock.bottom < 8, `dur is not just under the clock, a little out: ${say}`);
				for (const r of [time, dur]) assert.ok(Math.abs(mid(r).x - mid(clock).x) < 1, `a word is not centred on the clock: ${say}`);
				// Brighter: legible on the section's ground (WCAG AA), as `--muted` at 0.8 was not.
				const seen = await page.locator(WHEN).evaluate((w) => ({ ground: getComputedStyle(w).backgroundColor, words: [...w.querySelectorAll('[data-when-label]')].map((l) => ({ color: getComputedStyle(l).color, opacity: +getComputedStyle(l).opacity })) }));
				for (const word of seen.words) assert.ok(contrast(word.color, seen.ground, word.opacity) >= 4.5, `a word is too dim: ${JSON.stringify({ ...seen, ratio: contrast(word.color, seen.ground, word.opacity) })}`);
				for (const kind of ['time', 'dur']) {
					const b = page.locator(`${WHEN} [data-part="${kind}"]`);
					assert.equal((await b.innerText()).trim(), '', `${kind}: the button still says a word`);
					assert.equal(await b.locator('[data-grip]').count(), 1, `${kind}: no grip`);
					assert.equal(await b.locator('[data-drags]').count(), 2, `${kind}: its triangles went`);
				}
				assert.deepEqual(await bleeding(page), [], 'a triangle or a grip stands out of its button');
			});
		});

		// «the slide open doesn't work at all, it jumps around and then always goes back to what it was»: a finger's drag
		// was the browser's pan, which cancelled it a few pixels in, and the cancel settled it where it was.
		test('a finger dragging the clock opens the section as it goes, and let go it stays open', async (t) => {
			if (!PHONES.has(screen)) return t.skip('a finger: the phones');
			await at(async ({ page }) => {
				const c = mid(await box(page, CLOCK));
				const way = (await page.locator(WHEN).evaluate((w) => w.classList.contains('right'))) ? -1 : 1;
				await page.evaluate(() => {
					window.cancels = 0;
					addEventListener('pointercancel', () => window.cancels++, true);
				});
				const cdp = await page.context().newCDPSession(page);
				const touch = (type, x) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: type === 'touchEnd' ? [] : [{ id: 1, x, y: c.y }] });
				const steps = [];
				await touch('touchStart', c.x);
				for (let dx = 4; dx <= 60; dx += 4) {
					await touch('touchMove', c.x + way * dx);
					steps.push((await drawn(page)).width);
				}
				await touch('touchEnd');
				await glided(page);
				const say = JSON.stringify(steps);
				assert.equal(await page.evaluate(() => window.cancels), 0, `the browser took the drag: ${say}`);
				assert.ok(steps.every((w, i) => i === 0 || w >= steps[i - 1] - 0.5), `it narrowed as it went: ${say}`);
				assert.ok(steps.at(-1) > 2 * steps[1], `it did not follow the finger: ${say}`);
				assert.equal(await page.locator(CLOCK).getAttribute('aria-expanded'), 'true', `let go, it did not stay open: ${say}`);
				await page.waitForTimeout(400);
				assert.equal(await page.locator(CLOCK).getAttribute('aria-expanded'), 'true', 'it went back closed');
				// Let go, it rests at the stop nearest, its column at least: 60px is nearer one column than two since `yesterday` widened the second (da-m4w0s).
				const column = await page.locator(`${WHEN} .column`).evaluate((c) => c.getBoundingClientRect().width);
				assert.ok((await drawn(page)).width >= column, `let go, it narrowed past its column: ${say}`);
			});
		});

		// «if you have a time with seconds it bleeds out of the time nudger», «make the dur arrow on the duration nudger a
		// little smaller so that it can fit all on one line for 2 digit durations in both - and + directions».
		test('nothing bleeds out of the time and dur handles: a time with seconds, and a 2-digit length either way on one line', async () => {
			await at(async ({ page }) => {
				await open(page);
				const one = await box(page, `${WHEN} [data-earlier="1"]`);
				const cases = [
					{ point: { at: todayAt(14, 31) + 7000, span: 15 }, time: '14:31:07', dur: '15m' },
					{ point: { rel: 15, span: 15, ahead: true }, time: '−15m', dur: '+15m' },
					{ point: { rel: 15, span: 15 }, time: '−15m', dur: '15m' }
				];
				for (const c of cases) {
					await page.evaluate(({ at, ...p }) => window.datum.cursor.point(at ? { at: new Date(at), step: 1, ...p } : p), c.point);
					const [time, dur] = ['time', 'dur'].map((kind) => page.locator(`${WHEN} .pill[data-pill="${kind}"]`));
					await until(() => Promise.all([time.innerText(), dur.innerText()]), (t) => t[0].replace(/\s|\u200b/g, '') === c.time && t[1].trim() === c.dur);
					assert.deepEqual(await bleeding(page), [], `${c.time} ${c.dur}`);
					// One line, as tall as a step, where it is a length or a sum.
					const tall = { dur: (await dur.boundingBox()).height, time: (await time.boundingBox()).height };
					assert.ok(Math.abs(tall.dur - one.height) <= 1, `${c.dur} is not one line: ${JSON.stringify({ tall, one })}`);
					if (!c.time.includes(':')) assert.ok(Math.abs(tall.time - one.height) <= 1, `${c.time} is not one line: ${JSON.stringify({ tall, one })}`);
				}
			});
		});

		// «move the three buttons in towards the middle a bit more too, so that they can all fit on smaller screen heights».
		test('in its column, each half’s three buttons stand by the clock at any height, all in the section from the column’s height up', async (t) => {
			await at(async ({ page }) => {
				await open(page);
				if ((await drawn(page)).row) return t.skip('a row: the halves stand beside the clock');
				const seen = [];
				for (const h of [216, 233, 300, 420]) {
					const m = await page.locator(WHEN).evaluate(async (w, h) => {
						w.style.bottom = 'auto';
						w.style.height = `${h}px`;
						await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(done, 80))));
						const s = w.getBoundingClientRect();
						const c = w.querySelector('[data-when-clock]').getBoundingClientRect();
						const rs = [...w.querySelectorAll('.column :is(button.step, [data-part])')].map((b) => b.getBoundingClientRect());
						const reveal = w.querySelector('.reveal');
						return { h, up: c.top + c.height / 2 - Math.min(...rs.map((r) => r.top)), down: Math.max(...rs.map((r) => r.bottom)) - (c.top + c.height / 2), inside: rs.every((r) => r.top >= s.top - 0.5 && r.bottom <= s.bottom + 0.5), scrolls: reveal.scrollHeight > reveal.clientHeight + 1 };
					}, h);
					seen.push(m);
				}
				const say = JSON.stringify(seen);
				for (const m of seen) {
					assert.ok(m.inside && !m.scrolls, `${m.h}px: a button is out of the section, or it scrolls: ${say}`);
					assert.ok(Math.abs(m.up - seen[0].up) <= 1 && Math.abs(m.down - seen[0].down) <= 1, `${m.h}px: the buttons spread from the clock: ${say}`);
					assert.ok(Math.abs(m.up - m.down) <= 1, `${m.h}px: the halves are not a mirror: ${say}`);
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
				// In a column, row for row with its buttons at every height, an SE's too, scrolled with it (da-m4w0s: «align the
				// extra buttons with the existing buttons in the small open»; they closed up on the clock there, da-z8dmg).
				if (!(await drawn(page)).row) {
					assert.ok(Math.abs(t.bottom - tb.bottom) <= 1 && Math.abs(d.top - db.top) <= 1, `the options are not on their buttons' rows: ${say}`);
				} else if (tb.bottom < clock.top) {
					assert.ok(Math.abs(t.bottom - tb.bottom) <= 12 && t.bottom <= mid(clock).y, `time's options are not by time: ${say}`);
					assert.ok(Math.abs(d.top - db.top) <= 12 && d.top >= mid(clock).y, `dur's options are not by dur: ${say}`);
				}
			});
		});

		test('the clock wears an accent outline closed and open; a time or a length chosen turns it into the ×, filled, its hands crossed, which clears both and closes the section if it was closed when they were chosen', async () => {
			await at(async ({ page }) => {
				const clear = page.locator(`${WHEN} [data-when-clear]`);
				const ring = () => page.locator(CLOCK).evaluate((b) => getComputedStyle(b).borderTopColor);
				const filled = () => page.locator(CLOCK).evaluate((b) => getComputedStyle(b).backgroundColor === getComputedStyle(b).borderTopColor);
				const way = (await page.locator(WHEN).evaluate((w) => w.classList.contains('right'))) ? -1 : 1;
				const hue = await accent(page);
				assert.equal(await ring(), hue, 'closed, the clock has no accent outline');
				assert.equal(await clear.count(), 0, 'a × with nothing chosen');
				assert.equal(await filled(), false);
				assert.deepEqual(await hands(page), [0, 122], 'not a clock');

				// Chosen while closed, as the bar or a picture chooses one.
				await page.evaluate(() => window.datum.cursor.point({ rel: 5 }));
				await clear.waitFor();
				await glided(page);
				assert.equal(await filled(), true, 'the clock is not filled');
				assert.deepEqual(await hands(page), [45, 135], 'its hands are not an ×');
				assert.equal(await page.locator(WHEN).evaluate((w) => [...w.querySelectorAll('button')].filter((b) => b.innerText.trim() === '×').length), 0, 'a × besides the clock');
				// Opened by its drag: a tap is the ×'s now.
				await dragClock(page, 80, way);
				assert.equal(await page.locator(CLOCK).getAttribute('aria-expanded'), 'true');
				await page.locator(`${WHEN} [data-longer="5"]`).click();
				assert.deepEqual((await pills(page)).sort(), ['dur:5m', 'time:-q']);
				await clear.click();
				await page.locator(`${CLOCK}[aria-expanded="false"]`).waitFor();
				assert.deepEqual(await pills(page), []);
				assert.equal(await clear.count(), 0);
				await glided(page);
				assert.deepEqual(await hands(page), [0, 122], 'cleared, not a clock again');

				// Chosen while open: cleared, it stays open, its outline the accent.
				await open(page);
				assert.equal(await ring(), hue, 'open, the clock has no accent outline');
				await page.locator(`${WHEN} [data-earlier="1"]`).click();
				await clear.click();
				await until(() => pills(page), (p) => p.length === 0);
				assert.equal(await page.locator(CLOCK).getAttribute('aria-expanded'), 'true');

				// No turning where motion is reduced.
				await page.emulateMedia({ reducedMotion: 'reduce' });
				assert.deepEqual(await page.locator(CLOCK).evaluate((b) => [...b.querySelectorAll('.hand, circle')].map((h) => getComputedStyle(h).transitionDuration)), ['0s', '0s', '0s']);
			});
		});

		// Canary 60879 on #1796, the mayor on da_dzpz17s7: the clock's tap is its ×, the one clear; its drag only sizes the
		// section, so a drag that closes it keeps the time and the length, the page's cursor the now view shares.
		test('dragged closed, the section keeps a time and a length chosen: only the clock’s tap clears them', async () => {
			await at(async ({ page }) => {
				const way = (await page.locator(WHEN).evaluate((w) => w.classList.contains('right'))) ? -1 : 1;
				await dragClock(page, 80, way);
				assert.equal(await page.locator(CLOCK).getAttribute('aria-expanded'), 'true');
				await page.locator(`${WHEN} [data-earlier="1"]`).click();
				await page.locator(`${WHEN} [data-longer="5"]`).click();
				const chosen = (await pills(page)).sort();
				assert.equal(chosen.length, 2, `a time and a length: ${chosen}`);
				await dragClock(page, -400, way);
				assert.equal(await page.locator(CLOCK).getAttribute('aria-expanded'), 'false', 'dragged back, it did not close');
				assert.deepEqual((await pills(page)).sort(), chosen, 'closed by its drag, the time and the length went');
				assert.equal(await page.locator(`${WHEN} [data-when-clear]`).count(), 1, 'closed with them chosen, the clock is not their ×');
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

		// «remove the clear button and the x next to the time and dur nudgers since they can now be dismissed with the pill or the clock -> x button».
		// The options' pills are the bar's, each with its × (da-m4w0s, vividn, 2026-12-04: «replace the (select time) with a
		// time pill like everywhere else that can be dismissed with the x»): every other × is the clock's.
		test('no × beside an indicator and no clear among the options but their pills’, in its column or fully open: the clock is the one ×', async () => {
			await at(async ({ page }) => {
				await open(page);
				await page.locator(`${WHEN} [data-earlier="5"]`).click();
				await page.locator(`${WHEN} [data-longer="5"]`).click();
				const clears = () =>
					page.locator(WHEN).evaluate((w) =>
						[...w.querySelectorAll('button')]
							.filter((b) => !b.closest('.options .pill'))
							.filter((b) => /×|clear/.test(b.innerText) || /clear/.test(b.getAttribute('aria-label') ?? ''))
							.map((b) => (b.matches('[data-when-clock]') ? 'clock' : b.innerText))
					);
				assert.deepEqual(await clears(), ['clock']);
				await page.locator(`${WHEN} .pill[data-pill="time"] .said`).click();
				await page.locator(`${WHEN} [data-when-more]`).waitFor();
				await glided(page);
				assert.deepEqual(await clears(), ['clock']);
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
					// Its widest button, the triangles inside it, and little more (da-t5n4h: 66px with them outside).
					const widest = Math.max(...got.buttons.map((b) => b.width));
					assert.ok(got.width - widest < 12, `wider than its buttons: ${say}`);
					assert.ok(got.width <= 62, `not narrower for its triangles inside: ${say}`);
					const steps = got.buttons.slice(1).map((b) => Math.round(b.width));
					assert.equal(new Set(steps).size, 1, `its buttons are not one width: ${say}`);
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

// A collect with no session to keep its clock's open (canary 60878 on #1796): the
// `tutorial` kind's `part: 'fields'`, a tab saved before the tutorial's collect was
// the collect widget's own pane, which hands no `onchange`. The section keeps it, an
// overridable `$derived` over `shown`.
test('a collect with no session opens and closes by its clock', async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			const old = await page.evaluate(() => {
				const tree = window.datum.layouts.kitLayout('moment');
				const walk = (node) => {
					if (node.content?.id === 'moment-fields-widget') Object.assign(node.content, { kind: 'tutorial', settings: { lesson: 'moment', part: 'fields' } });
					for (const child of Object.values(node)) if (child && typeof child === 'object') walk(child);
				};
				walk(tree);
				return tree;
			});
			assert.match(JSON.stringify(old), /"part":"fields"/, 'no moment-fields-widget to make sessionless');
			await page.evaluate((l) => window.datum.layouts.saveLayout(l), old);
			await app.reload();
			await lessonTab(page, 'moment').click();
			const clock = page.locator('[data-pane="moment-fields"] .tutorial [data-when-clock]');
			await clock.waitFor();
			assert.equal(await clock.getAttribute('aria-expanded'), 'false');
			await clock.click();
			await until(() => clock.getAttribute('aria-expanded'), (e) => e === 'true');
			await clock.click();
			await until(() => clock.getAttribute('aria-expanded'), (e) => e === 'false');
			assert.deepEqual(app.errors, []);
		},
		{ ...PHONE, query: '?db=tutorial' }
	);
});
