// Collect's time section, its options' buttons turning into the bar's pills
// (da-m4w0s). vividn, 2026-12-04: «have the -y button read "yesterday", and
// then when you click it it turns into the -y pill, which adds more ys as you
// keep tapping. The pill has an x on the right just like everywhere else»;
// «have the manual time box just say "time" (and no -t), which brings up a
// standard time selection modal, with clock hands (hopefully also the ability
// to type something in that auto adjusts the clock hands to the specified
// position)»; «when a time is selected, either this way, through the slider,
// -1 -5, or any other way, replace the (select time) with a time pill»;
// «likewise ("date" and no -d) … tapping the pill again (not on the x)
// reopens the time/date modal»; «have the -m button say "moment" and then turn
// into a -m pill that toggles off if you tap it again»; «when fully open, align
// the extra buttons with the existing buttons in the small open of the time
// section»; and «consistent look and button/pill sizes are important here».
//
// At a phone's 390×844, where the section is a column and its options a second
// and a third beside it.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { ON_COLLECT, startApp, stopApp, todayAt, withApp } from './support/app.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const WIDGET = 'section.pane[data-title="collect"]';
const WHEN = `${WIDGET} [data-when]`;
const CLOCK = `${WHEN} [data-when-clock]`;
const MORE = `${WHEN} [data-when-more]`;
const PICKER = 'dialog[data-time-picker]';
const SEED = ['setup coffee --verb occur'];

const at = (fn) =>
	withApp(
		async (app) => {
			for (const line of SEED) assert.equal((await app.run(line.split(' '))).code, 0, line);
			await app.redraw();
			await app.page.locator(CLOCK).waitFor();
			await fn(app);
		},
		{ viewport: { width: 390, height: 844 }, device: { isMobile: true, hasTouch: true }, home: ON_COLLECT, clock: todayAt(15) }
	);

/** Whatever the section has started gliding, done. */
const glided = (page) =>
	page.locator(WHEN).evaluate(async (w) => {
		const frame = () => new Promise((done) => requestAnimationFrame(done));
		await frame();
		await frame();
		for (let a; (a = w.getAnimations({ subtree: true }).filter((x) => x.playState !== 'finished')).length; await frame()) await Promise.allSettled(a.map((x) => x.finished));
	});
/** The section open and its time options out, all three columns. */
const fullyOpen = async (page) => {
	if ((await page.locator(`${CLOCK}[aria-expanded="false"]`).count()) > 0) await page.locator(CLOCK).click();
	await glided(page);
	await page.locator(`${WHEN} [data-part="time"]`).first().click();
	await page.locator(`${MORE}[data-when-more~="time"]`).waitFor();
	await glided(page);
};
/** The bar's pill of `id` drawn in the options. */
const pill = (page, id) => page.locator(`${MORE} .pill[data-pill="${id}"]`);
/** What a pill says, its × left out. */
const says = (page, id) => pill(page, id).locator('button.remove').innerText();
const pills = (page) => page.evaluate(() => window.datum.bar.pills().map((p) => `${p.kind}:${p.text}`));
const cursorAt = (page) => page.evaluate(() => window.datum.cursor.at()?.getTime() ?? null);
const DAY = 24 * 60 * 60_000;
/** `ms` moved by `days` calendar days at the same clock, as the page's Date does it. */
const daysFrom = (ms, days) => {
	const d = new Date(ms);
	d.setDate(d.getDate() + days);
	return d.getTime();
};

describe("collect's time options as pills, phone", () => {
	test('yesterday is a -y pill, each tap on it a y more, and its × back to today at the same clock', async () => {
		await at(async ({ page }) => {
			await fullyOpen(page);
			const yesterday = page.locator(`${MORE} [data-yesterday]`);
			assert.equal((await yesterday.innerText()).trim(), 'yesterday');
			await yesterday.click();
			await until(() => says(page, 'when-y'), (t) => t.trim() === '-y');
			const first = await cursorAt(page);
			assert.equal(await yesterday.count(), 0, 'the button stayed beside its pill');
			assert.equal(await pill(page, 'when-y').locator('button.clear').count(), 1, 'the pill has no ×');
			for (const ys of ['-yy', '-yyy']) {
				await pill(page, 'when-y').locator('button.remove').click();
				await until(() => says(page, 'when-y'), (t) => t.trim() === ys);
			}
			assert.equal(await cursorAt(page), daysFrom(first, -2), 'three taps are not three days back');
			// The day is the -y pill's alone: no date pill beside it.
			assert.equal(await pill(page, 'when-date').count(), 0, 'a date pill beside the -y pill');
			await pill(page, 'when-y').locator('button.clear').click();
			await yesterday.waitFor();
			assert.equal(await cursorAt(page), daysFrom(first, 1), 'its × is not today at the same clock');

			// A week of ys at most: the eighth day back is the date pill's.
			await yesterday.click();
			for (let n = 2; n <= 8; n++) await pill(page, 'when-y').locator('button.remove').click();
			await pill(page, 'when-date').waitFor();
			assert.equal(await pill(page, 'when-y').count(), 0, 'eight ys');
			assert.equal(await cursorAt(page), daysFrom(first, -7));

			// Another view choosing the time takes the day from the yesterday button: two days back is the date's.
			await pill(page, 'when-date').locator('button.clear').click();
			await yesterday.click();
			await pill(page, 'when-y').waitFor();
			await page.evaluate((at) => window.datum.cursor.point({ at: new Date(at), from: 'daystrip' }), daysFrom(first, -1));
			await pill(page, 'when-date').waitFor();
			assert.equal(await pill(page, 'when-y').count(), 0, 'the -y pill said a day another view chose');
		});
	});

	test('time opens the clock: a typed time moves the hand, the hand sets the time, and set is a time pill whose tap reopens it and whose × clears it', async () => {
		await at(async ({ page }) => {
			await fullyOpen(page);
			const time = page.locator(`${MORE} [data-pick-time]`);
			assert.equal((await time.innerText()).trim(), 'time');
			await time.click();
			const picker = page.locator(PICKER);
			await picker.waitFor();
			const hand = picker.locator('[data-hand]');
			assert.deepEqual([await hand.getAttribute('data-hand'), await hand.getAttribute('data-deg')], ['hours', '90'], 'it did not open on now, 15:00');

			// Typed, read as -t reads it: the hand goes to nine, inside, for 21.
			await picker.locator('[data-picker-typed]').fill('9:40pm');
			await until(() => hand.getAttribute('data-deg'), (d) => d === '270');
			assert.equal(await picker.locator('[data-picker-mode="hours"]').innerText(), '21');
			assert.equal(await picker.locator('[data-picker-mode="minutes"]').innerText(), '40');
			if (process.env.DATUM_SHOTS) await page.screenshot({ path: `${process.env.DATUM_SHOTS}/collect-time-picker.png` });

			// The hand: an hour on the inner ring, then, let go, the minutes.
			const face = await picker.locator('svg.face').boundingBox();
			const spot = (deg, r) => ({ x: face.x + face.width / 2 + (r / 200) * face.width * Math.sin((deg * Math.PI) / 180), y: face.y + face.height / 2 - (r / 200) * face.height * Math.cos((deg * Math.PI) / 180) });
			let p = spot(60, 54);
			await page.mouse.click(p.x, p.y);
			await picker.locator('[data-picker-face="minutes"]').waitFor();
			p = spot(180, 80);
			await page.mouse.click(p.x, p.y);
			assert.equal(await picker.locator('[data-picker-typed]').inputValue(), '14:30', 'the hand did not set the time');
			await picker.locator('[data-picker-set]').click();
			await picker.waitFor({ state: 'detached' });
			await until(() => says(page, 'when-time'), (t) => t.trim() === '14:30');
			assert.equal(await cursorAt(page), todayAt(14, 30));
			assert.deepEqual(await pills(page), ['time:-t 14:30']);

			// A tap on the pill, not its ×, opens it again on its time.
			await pill(page, 'when-time').locator('button.remove').click();
			await picker.waitFor();
			assert.equal(await picker.locator('[data-picker-typed]').inputValue(), '14:30');
			await page.keyboard.press('Escape');
			await picker.waitFor({ state: 'detached' });
			assert.equal(await pill(page, 'when-time').count(), 1, 'Escape took the time');
			await pill(page, 'when-time').locator('button.clear').click();
			await time.waitFor();
			assert.deepEqual(await pills(page), []);
		});
	});

	test('a time chosen any other way, −1m and −5m, is a time pill too, as the bar says it', async () => {
		await at(async ({ page }) => {
			await fullyOpen(page);
			await page.locator(`${WHEN} [data-earlier="5"]`).click();
			await until(() => says(page, 'when-time'), (t) => t.trim() === '-q');
			await page.locator(`${WHEN} [data-earlier="1"]`).click();
			await until(() => says(page, 'when-time'), (t) => t.trim() === '-t -6');
			await pill(page, 'when-time').locator('button.clear').click();
			await page.locator(`${MORE} [data-pick-time]`).waitFor();
			assert.equal(await cursorAt(page), null);
		});
	});

	test('a date picked is a date pill, a tap on it the picker again, its × back to today at the same clock', async () => {
		await at(async ({ page }) => {
			await fullyOpen(page);
			await page.evaluate(() => {
				window.pickers = 0;
				HTMLInputElement.prototype.showPicker = function () {
					window.pickers++;
				};
			});
			const date = page.locator(`${MORE} [data-pick-date]`);
			assert.equal((await date.innerText()).trim(), 'date');
			await date.click();
			assert.equal(await page.evaluate(() => window.pickers), 1, 'date did not open the date picker');
			const then = new Date(daysFrom(todayAt(15), -5));
			const iso = `${then.getFullYear()}-${String(then.getMonth() + 1).padStart(2, '0')}-${String(then.getDate()).padStart(2, '0')}`;
			await page.locator(`${MORE} input[data-date]`).fill(iso);
			const word = then.getFullYear() === new Date(todayAt(15)).getFullYear() ? `${['jan', 'feb', 'mar', 'apr', 'may', 'jun', 'jul', 'aug', 'sep', 'oct', 'nov', 'dec'][then.getMonth()]}${then.getDate()}` : iso;
			await until(() => says(page, 'when-date'), (t) => t.trim() === word);
			assert.equal(await date.count(), 0);
			// The time is said too, by its own pill.
			await pill(page, 'when-time').waitFor();
			await pill(page, 'when-date').locator('button.remove').click();
			assert.equal(await page.evaluate(() => window.pickers), 2, 'a tap on the date pill did not open the picker again');
			assert.equal(await pill(page, 'when-date').count(), 1, 'the tap took the date');
			await pill(page, 'when-date').locator('button.clear').click();
			await date.waitFor();
			assert.equal(new Date(await cursorAt(page)).toDateString(), new Date(todayAt(15)).toDateString());
		});
	});

	test('moment is a -m pill on the bar and here, and a tap on it takes it off', async () => {
		await at(async ({ page }) => {
			await page.locator(CLOCK).click();
			await glided(page);
			await page.locator(`${WHEN} [data-part="dur"]`).first().click();
			const moment = page.locator(`${MORE} [data-moment]`);
			assert.equal((await moment.innerText()).trim(), 'moment');
			await moment.click();
			await pill(page, 'moment').waitFor();
			assert.deepEqual(await pills(page), ['moment:-m']);
			assert.equal(await moment.count(), 0);
			await pill(page, 'moment').locator('button').click();
			await moment.waitFor();
			assert.deepEqual(await pills(page), []);
		});
	});

	test('fully open, each option stands on a row of the column, a button or a pill alike, every one a step tall', async () => {
		await at(async ({ page }) => {
			await fullyOpen(page);
			const rows = async () =>
				page.locator(WHEN).evaluate((w) => {
					const top = (s) => Math.round(w.querySelector(s).getBoundingClientRect().top);
					const tall = (s) => Math.round(w.querySelector(s).getBoundingClientRect().height);
					const opts = ['[data-yesterday], .pill[data-pill="when-y"]', '[data-allday]', '[data-pick-time], .pill[data-pill="when-time"]', '[data-pick-date], .pill[data-pill="when-date"]', '[data-moment], .pill[data-pill="moment"]', '[data-type-dur]'];
					return {
						column: { five: top('[data-earlier="5"]'), one: top('[data-earlier="1"]'), time: top('[data-part="time"]'), dur: top('[data-part="dur"]') },
						at: Object.fromEntries(opts.map((s) => [s.split(',')[0], top(s)])),
						tall: Object.fromEntries([...opts, '[data-earlier="1"]'].map((s) => [s.split(',')[0], tall(s)])),
						handle: { time: tall('.half.time > :last-child'), dur: tall('.half.dur > :first-child') }
					};
				});
			const check = async (what) => {
				const r = await rows();
				const say = `${what}: ${JSON.stringify(r)}`;
				const near = (a, b) => Math.abs(a - b) <= 1;
				assert.ok(near(r.at['[data-yesterday]'], r.column.one), `yesterday is not on −1m's row: ${say}`);
				assert.ok(near(r.at['[data-allday]'], r.column.time), `-D is not on time's row: ${say}`);
				assert.ok(near(r.at['[data-pick-time]'], r.column.one), `time is not on −1m's row: ${say}`);
				assert.ok(near(r.at['[data-pick-date]'], r.column.time), `date is not on time's row: ${say}`);
				assert.ok(near(r.at['[data-moment]'], r.column.dur), `moment is not on dur's row: ${say}`);
				assert.ok(near(r.at['[data-type-dur]'], r.column.dur), `the typed length is not on dur's row: ${say}`);
				// A step tall, and the row by the clock as tall as the handle there, which a long time wraps.
				const rowOf = { '[data-allday]': 'time', '[data-pick-date]': 'time', '[data-moment]': 'dur', '[data-type-dur]': 'dur' };
				for (const [s, h] of Object.entries(r.tall)) assert.ok(near(h, rowOf[s] ? r.handle[rowOf[s]] : r.tall['[data-earlier="1"]']), `${s} is not as tall as its row: ${say}`);
			};
			await check('buttons');
			await page.locator(`${MORE} [data-yesterday]`).click();
			await page.locator(`${WHEN} [data-part="dur"]`).first().click();
			await page.locator(`${WHEN} [data-part="dur"]`).first().click();
			await page.locator(`${MORE} [data-moment]`).click();
			await pill(page, 'moment').waitFor();
			await glided(page);
			await check('pills');
			if (process.env.DATUM_SHOTS) await page.screenshot({ path: `${process.env.DATUM_SHOTS}/collect-when-pills.png` });
		});
	});

	// da-kjnbj: `-yy` and a time with seconds grew the handle to three lines, and its «time» over the seconds.
	// A KNOWN GAP: under the destination bar (da_ny50xf4t) a 390×844 phone's time column is short of the room its
	// «time» needs, until da_21v1tzdi; the assertion stands, and is held again once that lands.
	test('a -y, a -yy and a time with seconds: the handle and its buttons keep their size, and the «time» over it overlaps nothing', { todo: 'da_21v1tzdi: the «time» overlaps the handle on a 390×844 phone under the destination bar' }, async () => {
		await at(async ({ page }) => {
			await fullyOpen(page);
			await page.evaluate((at) => window.datum.cursor.point({ at: new Date(at), step: 1 }), todayAt(14, 31) + 7000);
			await pill(page, 'when-time').waitFor();
			await glided(page);
			const handle = `${WHEN} .pill[data-pill="time"]`;
			const sizes = () =>
				page.locator(WHEN).evaluate((w, handle) => {
					const r = (e) => e.getBoundingClientRect();
					const cut = (a, b) => a.left < b.right - 0.5 && b.left < a.right - 0.5 && a.top < b.bottom - 0.5 && b.top < a.bottom - 0.5;
					const label = r(w.querySelector('[data-when-label="time"]'));
					const others = [...w.querySelectorAll(':scope [data-when-clock], :scope .column :is(button.step, [data-part], .pill), :scope [data-when-label="dur"]')];
					return {
						said: document.querySelector(handle).innerText.replace(/\s|\u200b/g, ''),
						sizes: [document.querySelector(handle), ...others].map((e) => [Math.round(r(e).width), Math.round(r(e).height)]),
						under: others.filter((e) => cut(r(e), label)).map((e) => e.dataset.pill ?? e.dataset.part ?? e.dataset.whenLabel ?? e.innerText)
					};
				}, handle);
			const alone = await sizes();
			assert.equal(alone.said, '14:31:07');
			assert.deepEqual(alone.under, [], 'the «time» overlaps with a seconds time alone');
			await page.locator(`${MORE} [data-yesterday]`).click();
			for (const ys of ['-y', '-yy']) {
				if (ys !== '-y') await pill(page, 'when-y').locator('button.remove').click();
				await until(() => says(page, 'when-y'), (t) => t.trim() === ys);
				await glided(page);
				const now = await sizes();
				const say = JSON.stringify({ alone, now });
				assert.equal(now.said, '14:31:07', `${ys}: the handle says the day the pill does: ${say}`);
				assert.deepEqual(now.sizes, alone.sizes, `${ys}: the handle or a button changed size: ${say}`);
				assert.deepEqual(now.under, [], `${ys}: the «time» overlaps: ${say}`);
			}
		});
	});
});
