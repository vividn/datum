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
const TIME = '.root-bar [data-time-bubble]';
const INPUT = '.prompt-bar input';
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
		assert.equal(await page.locator('.root-bar .date .set').textContent(), day);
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

for (const width of [320, 375])
	test(`at ${width}: the clock is drawn over 24px tall and touched 44px tall, clear of the input and of the tabs' icons, the date centered beside it`, () =>
		withApp(async ({ page }) => {
			await page.evaluate(() => window.datum.bar.setPills([{ id: 'field', kind: 'field', text: 'coffee' }]));
			await page.locator('.prompt-bar .pill').waitFor();
			const seen = await page.evaluate((TIME) => {
				const box = (s) => document.querySelector(s).getBoundingClientRect().toJSON();
				const time = box(TIME);
				const x = (time.left + time.right) / 2;
				const y = (time.top + time.bottom) / 2;
				return {
					time,
					date: box('.root-bar .date > span'),
					pill: box('.prompt-bar .pill'),
					icons: [...document.querySelectorAll('.root-bar .tab .icon path')].map((i) => i.getBoundingClientRect().top),
					touched: [[x, y - 21], [x, y + 21], [time.left - 3, y], [time.right + 3, y]].map(([x, y]) => !!document.elementFromPoint(x, y)?.closest('[data-time-bubble]'))
				};
			}, TIME);
			const say = JSON.stringify(seen);
			assert.ok(seen.time.height >= 32 && seen.date.height > 24, say);
			assert.deepEqual(seen.touched, [true, true, true, true]);
			assert.ok(seen.pill.bottom <= seen.time.top, `over the pill: ${say}`);
			assert.ok(Math.min(...seen.icons) >= seen.time.bottom - 0.5, `over an icon: ${say}`);
			assert.ok(seen.date.left >= 2 && seen.date.right <= seen.time.left - 2, say);
			assert.ok(Math.abs(seen.date.left - (seen.time.left - seen.date.right)) <= 1, `not centered: ${say}`);
		}, phone(width)));
