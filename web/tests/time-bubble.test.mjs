// The clock bubble is the time pill (da_utq2we9i), vividn, 2026-12-22: «when you have a time pill selected the clock
// essentially becomes the time pill / nudgers». On a phone, by touch.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { HELD_AT, ON_COLLECT, startApp, stopApp, withApp } from './support/app.mjs';
import { finger } from './support/press.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const phone = (width) => ({ viewport: { width, height: 812 }, device: { isMobile: true, hasTouch: true }, home: ON_COLLECT });
const PHONE = phone(375);
const TIME = '.time-row [data-time-bubble]';
const INPUT = '.prompt-bar input:not([type="date"])';
const SECOND = 1000;
const MINUTE = 60 * SECOND;

const pills = (page) => page.evaluate(() => window.datum.bar.pills().map((p) => ({ text: p.text, locked: !!p.locked })));
const reads = (page) => page.locator(`${TIME} .clock`).textContent();
/** The box, less the stand-in a touch screen's holds for a pill. */
const typed = async (page) => (await page.locator(INPUT).inputValue()).replaceAll('\u200b', '');
const isSet = (page) => page.locator(`${TIME}.set`).count();
const setTime = async (page, text) => {
	const at = await page.evaluate((text) => {
		const [h, m, s = 0] = text.split(':').map(Number);
		return new Date().setHours(h, m, s, 0);
	}, text);
	await page.evaluate((at) => window.datum.cursor.set(new Date(at)), at);
	await page.locator(`${TIME}.set`).waitFor();
};

/** The middle of character `i` of the digits drawn, HH:MM:SS. */
const on = (page, i) =>
	page.locator(`${TIME} .clock`).evaluate((el, i) => {
		const r = el.getBoundingClientRect();
		return { x: r.left + (r.width * (i + 0.5)) / 8, y: (r.top + r.bottom) / 2 };
	}, i);
const drag = async (page, i, dx) => {
	const from = await on(page, i);
	await finger(page, from, { x: from.x + dx, y: from.y });
};
/** A finger down and still on the digits for `ms`. */
async function press(page, ms = 0) {
	const at = await on(page, 3);
	const cdp = await page.context().newCDPSession(page);
	await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [at] });
	if (ms) await page.waitForTimeout(ms);
	await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
}
const HOLD = 700;

test('with no time chosen the clock ticks, plain; chosen, it is the time, stopped, in the same box, and the bar draws no pill', () =>
	withApp(async ({ page, clock }) => {
		assert.equal(await reads(page), '15:00:00');
		assert.equal(await isSet(page), 0);
		await clock.forward(SECOND);
		await until(() => reads(page), (t) => t === '15:00:01');
		const plain = await page.locator(TIME).boundingBox();

		await setTime(page, '14:05');
		assert.equal(await reads(page), '14:05:00');
		assert.deepEqual(await page.locator(TIME).boundingBox(), plain, 'the pill and the clock differ in size');
		assert.equal(await page.locator('.prompt-bar .pill').count(), 0, 'the bar draws the time too');
		await clock.forward(SECOND);
		assert.equal(await reads(page), '14:05:00');
	}, { ...PHONE, clock: HELD_AT }));

test('a drag starts a time from now and nudges one chosen, by a step set by the digit it starts on', () =>
	withApp(async ({ page }) => {
		// From the ticking clock, a minute at a time.
		await drag(page, 3, -30);
		const [{ text }] = await pills(page);
		assert.match(text, /^-t 14:(4|5)\d$/);
		assert.equal(await page.locator('.root-bar [role="tab"][aria-selected="true"]').getAttribute('data-layout'), 'collect', 'the drag changed the tab');

		const moved = [];
		for (const i of [0, 1, 3, 4, 6, 7]) {
			await setTime(page, '12:00');
			await drag(page, i, 30);
			moved.push(await page.evaluate(() => +window.datum.cursor.at() - new Date().setHours(12, 0, 0, 0)));
		}
		const steps = moved[2] / MINUTE;
		assert.ok(steps > 1, `${steps} steps`);
		assert.deepEqual(moved.map((ms) => ms / steps), [15 * MINUTE, 5 * MINUTE, MINUTE, MINUTE, 10 * SECOND, SECOND]);
	}, { ...PHONE, clock: HELD_AT }));

test('a tap dismisses it; a still hold locks it, a run keeps it, a drag moves it locked, and a tap unlocks it', () =>
	withApp(async (app) => {
		const { page } = app;
		await setTime(page, '14:05');
		await press(page);
		await until(() => isSet(page), (n) => n === 0);
		assert.deepEqual(await pills(page), []);
		assert.equal(await reads(page), '15:00:00');

		await setTime(page, '14:05');
		await press(page, HOLD);
		await page.locator(`${TIME}.locked .lock`).waitFor();
		assert.deepEqual(await pills(page), [{ text: '-t 14:05', locked: true }]);

		await page.locator(INPUT).fill('moment coffee');
		await page.locator(INPUT).press('Enter');
		await until(() => page.evaluate(() => window.datum.bar.last()?.line), (line) => line?.startsWith('moment coffee'));
		await app.idle();
		const { rows } = JSON.parse((await app.run(['tail', 'coffee', '--json'])).stdout);
		assert.match(JSON.stringify(rows), /14:05/);
		assert.deepEqual(await pills(page), [{ text: '-t 14:05', locked: true }], 'the run spent it');

		await drag(page, 1, 30);
		const [dragged] = await pills(page);
		assert.ok(dragged.locked && dragged.text !== '-t 14:05', JSON.stringify(dragged));

		await press(page);
		await page.locator(`${TIME}.set:not(.locked)`).waitFor();
		await press(page);
		await until(() => isSet(page), (n) => n === 0);
	}, { ...PHONE, clock: HELD_AT }));

test('a typed -t and a space move into the clock, and Backspace right after brings it back as text', () =>
	withApp(async ({ page }) => {
		const input = page.locator(INPUT);
		const line = () => typed(page);
		await input.pressSequentially('moment coffee -t 9:15am');
		assert.equal(await isSet(page), 0);
		await input.press('Space');
		await page.locator(`${TIME}.set`).waitFor();
		assert.equal(await reads(page), '09:15:00');
		assert.equal(await line(), 'moment coffee ');

		await input.press('Backspace');
		await until(() => isSet(page), (n) => n === 0);
		assert.equal(await line(), 'moment coffee -t 9:15am');
		// Corrected, and in again, the rest typed on.
		for (let i = 0; i < 6; i++) await input.press('Backspace');
		await input.pressSequentially("'yesterday 10am' ");
		await page.locator(`${TIME}.set`).waitFor();
		assert.equal(await reads(page), '10:00:00');
		await until(line, (said) => said === 'moment coffee ');
		await input.pressSequentially('x');
		assert.equal(await line(), 'moment coffee x');
		// The day it is on is the date bubble's to say.
		const day = await page.evaluate(() => new Date(Date.now() - 86_400_000).toISOString().slice(0, 10));
		assert.equal(await page.locator('.time-row .date .set').textContent(), day);
		await input.press('Backspace');
		assert.equal(await line(), 'moment coffee ', 'Backspace took more than the x');
	}, { ...PHONE, clock: HELD_AT }));

test('what -t cannot say as a time stays on the line: a whole day, no time at all, a shift, a -t in quotes', () =>
	withApp(async (app) => {
		const { page } = app;
		const input = page.locator(INPUT);
		for (const line of ['moment coffee -t yesterday ', 'moment coffee -t nonsense ', 'retime abc -r -t 14:05 ', 'note jot "at -t 14:05 ']) {
			await input.fill('');
			await input.pressSequentially(line);
			await app.idle();
			assert.equal(await typed(page), line);
			assert.equal(await isSet(page), 0, line);
		}
	}, { ...PHONE, clock: HELD_AT }));

// da_5ysq837x, vividn, 2026-12-22: «if you tap on the date bubble it automatically changes the time bubble to say (full
// day), but then you can drag the full day bubble to then manually select a time».
const DATE = '.time-row [data-date-bubble]';
const isoDay = (page, back = 0) => page.evaluate((back) => new Date(Date.now() - back * 86_400_000).toISOString().slice(0, 10), back);
const fullDay = async (page, says = 'full day') => {
	await page.locator(DATE).tap();
	await until(() => reads(page), (t) => t === says);
};

test('a tap on the date is the whole day, run as --full-day; a tap on the clock puts it back to now', () =>
	withApp(async (app) => {
		const { page } = app;
		const plain = await page.locator(TIME).boundingBox();
		await setTime(page, '14:05');
		await fullDay(page);
		assert.deepEqual(await pills(page), [{ text: '-D', locked: false }]);
		assert.equal(await page.locator('.time-row .set').count(), 2, 'a bubble without its ring');
		assert.deepEqual(await page.locator(TIME).boundingBox(), plain, 'full day and the clock differ in size');
		assert.equal(await page.locator('.prompt-bar .pill').count(), 0, 'the bar draws the day too');
		await page.locator(TIME).tap();
		await until(() => page.locator('.time-row .set').count(), (n) => n === 0);
		assert.deepEqual(await pills(page), []);
		assert.equal(await reads(page), '15:00:00');
		assert.equal(await page.locator('[data-time-picker]').count(), 0, 'the dismissing tap opened the picker');

		await fullDay(page);
		await page.locator(INPUT).fill('moment coffee');
		await page.locator(INPUT).press('Enter');
		await until(() => page.evaluate(() => window.datum.bar.last()?.line), (line) => line === 'moment coffee -D');
		await app.idle();
		const { rows } = JSON.parse((await app.run(['tail', 'coffee', '--json'])).stdout);
		assert.match(JSON.stringify(rows), /P1D/);
		await until(() => pills(page), (p) => p.length === 0);
	}, { ...PHONE, clock: HELD_AT }));

test('«full day» drags left from the end of its day and right from its start, and is then a time on it', () =>
	withApp(async ({ page }) => {
		for (const back of [0, 1]) {
			for (const [dx, near] of [[-12, /^23:5\d:00$/], [12, /^00:0\d:00$/]]) {
				if (back) {
					await page.evaluate(() => window.datum.cursor.set(new Date(Date.now() - 86_400_000)));
					await page.locator(`${DATE}.set`).waitFor();
				}
				await fullDay(page, back ? 'yesterday' : undefined);
				assert.equal((await pills(page))[0].text, back ? '-y' : '-D');
				await drag(page, 3, dx);
				assert.match(await reads(page), near);
				assert.equal(await page.locator(DATE).textContent(), await isoDay(page, back));
				const said = await pills(page);
				assert.ok(said.length === 1 && said[0].text.startsWith('-t '), JSON.stringify(said));
				await press(page);
				await until(() => isSet(page), (n) => n === 0);
			}
		}
	}, { ...PHONE, clock: HELD_AT }));

test('a hold locks «full day», and a time dragged from it stays locked', () =>
	withApp(async ({ page }) => {
		await fullDay(page);
		await press(page, HOLD);
		await page.locator(`${TIME}.locked .lock`).waitFor();
		assert.deepEqual(await pills(page), [{ text: '-D', locked: true }]);
		await drag(page, 3, 12);
		const [dragged] = await pills(page);
		assert.ok(dragged.locked && dragged.text.startsWith('-t 00:0'), JSON.stringify(dragged));
	}, { ...PHONE, clock: HELD_AT }));

// da_zkz52765, vividn, 2026-12-24: «if you drag left/right on the date bar it should allow you to select days in the past,
// fairly course so it is easy to select 1 and 2 (maybe 3) days in the past without over shooting».
const NOTCH = 20;
/** The date dragged by `notches` days' worth of px, left under none. */
const dragDate = async (page, notches) => {
	const { x, y, width, height } = await page.locator(DATE).boundingBox();
	const from = { x: x + width / 2, y: y + height / 2 };
	await finger(page, from, { x: from.x + notches * NOTCH, y: from.y });
};
const said = async (page) => [await reads(page), await page.locator(DATE).textContent(), (await pills(page)).map((p) => p.text).join()];

test('the date drags left a day a notch and right again, no further than today, and the clock names the day', () =>
	withApp(async ({ page }) => {
		const plain = await page.locator(TIME).boundingBox();
		const day = (back) => isoDay(page, back);
		const at = async (notches, back, word, pill) => {
			await dragDate(page, notches);
			assert.deepEqual(await said(page), [word, await day(back), pill]);
			assert.deepEqual(await page.locator(TIME).boundingBox(), plain, `«${word}» and the clock differ in size`);
			assert.ok(await page.locator(`${TIME} .clock`).evaluate((el) => el.firstElementChild.getBoundingClientRect().width <= el.getBoundingClientRect().width + 0.5), `«${word}» is wider than the clock`);
		};
		await at(-1, 1, 'yesterday', '-y');
		await at(1, 0, 'full day', '-D');
		await at(-2, 2, '-2d', '-yy');
		// A finger a little off its notch is on it still.
		await at(-1.3, 3, '-3d', '-yyy');
		await at(-2, 5, '-5d', `-d ${await day(5)}`);
		await at(-2, 7, '-7d', `-d ${await day(7)}`);
		const eighth = await page.evaluate(() => new Date(Date.now() - 8 * 86_400_000).toLocaleDateString('en', { month: 'short', day: 'numeric' }).toLowerCase().replace(' ', ''));
		await at(-1, 8, eighth, `-d ${await day(8)}`);
		await at(2, 6, '-6d', `-d ${await day(6)}`);
		await at(9, 0, 'full day', '-D');
		assert.equal(await page.locator('.root-bar [role="tab"][aria-selected="true"]').getAttribute('data-layout'), 'collect', 'the drag changed the tab');
	}, { ...PHONE, clock: HELD_AT }));

test('from «yesterday» the clock drags back from its end, a tap clears it, and a locked day dragged stays locked', () =>
	withApp(async ({ page }) => {
		await dragDate(page, -1);
		await drag(page, 3, -12);
		assert.match(await reads(page), /^23:5\d:00$/);
		assert.equal(await page.locator(DATE).textContent(), await isoDay(page, 1));
		await dragDate(page, -1);
		assert.equal(await reads(page), '-2d');
		await press(page, HOLD);
		await page.locator(`${TIME}.locked`).waitFor();
		await dragDate(page, 1);
		assert.deepEqual(await pills(page), [{ text: '-y', locked: true }]);
		await press(page);
		await page.locator(`${TIME}.set:not(.locked)`).waitFor();
		await press(page);
		await until(() => isSet(page), (n) => n === 0);
		assert.deepEqual(await said(page), ['15:00:00', await isoDay(page), '']);
	}, { ...PHONE, clock: HELD_AT }));

test('a tap on the date already chosen opens the browser’s date picker, and the day picked is chosen; a mouse’s drag opens none', () =>
	withApp(async ({ page }) => {
		await page.evaluate(() => {
			window.pickers = [];
			HTMLInputElement.prototype.showPicker = function () {
				window.pickers.push(this.value);
			};
		});
		await fullDay(page);
		assert.deepEqual(await page.evaluate(() => window.pickers), []);
		await page.locator(DATE).tap();
		assert.deepEqual(await page.evaluate(() => window.pickers), [await isoDay(page)]);
		assert.equal(await reads(page), 'full day');
		const day = await isoDay(page, 4);
		await page.locator('.time-row .date input').fill(day);
		await until(() => reads(page), (t) => t === '-4d');
		assert.deepEqual(await pills(page), [{ text: `-d ${day}`, locked: false }]);

		const { x, y, width, height } = await page.locator(DATE).boundingBox();
		await page.mouse.move(x + width - 4, y + height / 2);
		await page.mouse.down();
		await page.mouse.move(x + width - 4 - NOTCH, y + height / 2, { steps: 4 });
		await page.mouse.up();
		assert.equal(await reads(page), '-5d');
		assert.equal(await page.evaluate(() => window.pickers.length), 1, 'the drag opened the picker');
	}, { ...PHONE, clock: HELD_AT }));

for (const width of [320, 375])
	test(`at ${width}: the clock is drawn over 24px tall and touched 44px tall, clear of the input under it, the date beside it, centered, and touched 44px tall too`, () =>
		withApp(async ({ page }) => {
			await page.evaluate(() => window.datum.bar.setPills([{ id: 'field', kind: 'field', text: 'coffee' }]));
			await page.locator('.prompt-bar .pill').waitFor();
			const seen = await page.evaluate((TIME) => {
				const box = (s) => document.querySelector(s).getBoundingClientRect().toJSON();
				const time = box(TIME);
				const x = (time.left + time.right) / 2;
				const y = (time.top + time.bottom) / 2;
				const date = box('.time-row .date > button');
				const mid = (date.left + date.right) / 2;
				return {
					time,
					date,
					pill: box('.prompt-bar .pill'),
					dur: box('.time-row .dur'),
					touched: [[x, y - 21], [x, y + 21], [time.left - 3, y], [time.right + 3, y]].map(([x, y]) => !!document.elementFromPoint(x, y)?.closest('[data-time-bubble]')),
					dated: [[mid, y - 21], [mid, y + 21], [date.left - 1, y]].map(([x, y]) => !!document.elementFromPoint(x, y)?.closest('[data-date-bubble]'))
				};
			}, TIME);
			const say = JSON.stringify(seen);
			assert.ok(seen.time.height >= 32 && seen.date.height > 24, say);
			assert.deepEqual(seen.touched, [true, true, true, true]);
			assert.deepEqual(seen.dated, [true, true, true]);
			assert.ok(seen.time.bottom <= seen.pill.top, `over the pill: ${say}`);
			assert.ok(seen.date.left >= 2 && seen.date.right <= seen.time.left - 2, say);
			const mid = (r) => (r.left + r.right) / 2;
			assert.ok(Math.abs(mid(seen.dur) - mid(seen.time) - (mid(seen.time) - mid(seen.date))) <= 0.5, `not even: ${say}`);
			assert.ok(Math.abs(seen.date.left - (seen.time.left - seen.date.right)) <= 1, `not centered: ${say}`);
		}, phone(width)));
