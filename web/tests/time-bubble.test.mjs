// The clock bubble is the time pill (da_utq2we9i), vividn, 2026-12-22: «when you have a time pill selected the clock
// essentially becomes the time pill / nudgers». On a phone, by touch.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { axisAt, spot } from '../src/lib/ticks.ts';
import { HELD_AT, ON_COLLECT, startApp, stopApp, withApp } from './support/app.mjs';
import { finger } from './support/press.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const phone = (width) => ({ viewport: { width, height: 812 }, device: { isMobile: true, hasTouch: true }, home: ON_COLLECT });
const PHONE = phone(375);
const TIME = '.time-row [data-time-bubble]';
const NOW = '.time-row [data-now-button]';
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
		assert.match(text, /^-t -\d+m$/);
		assert.equal(await page.locator('.root-bar [role="tab"][aria-selected="true"]').getAttribute('data-layout'), 'collect', 'the drag changed the tab');

		const moved = [];
		for (const i of [0, 1, 3, 4, 6, 7]) {
			await setTime(page, '12:00');
			await drag(page, i, 24);
			moved.push(await page.evaluate(() => +window.datum.cursor.at() - new Date().setHours(12, 0, 0, 0)));
		}
		assert.deepEqual(moved, [15 * MINUTE, 5 * MINUTE, MINUTE, MINUTE, 10 * SECOND, SECOND]);
	}, { ...PHONE, clock: HELD_AT }));

test('now clears it; a still hold locks it, a run keeps it, a drag moves it locked, and a hold unlocks it', () =>
	withApp(async (app) => {
		const { page } = app;
		await setTime(page, '14:05');
		await page.locator(NOW).tap();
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

		await press(page, HOLD);
		await page.locator(`${TIME}.set:not(.locked)`).waitFor();
		assert.equal(await page.locator('[data-time-picker]').count(), 0, 'the hold opened the menu');
		await page.locator(NOW).tap();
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

// da_ml33pn1s, vividn, 2026-12-28: a drag is on an axis of notches, the time being set over it in the rough patch.
const AXIS = '.time-row [data-tick-axis]';
const OVER = '.time-row [data-time-over]';
/** A finger put down on character `i`: `to(n)` takes it to notch `n`, `by(dx)` px from where it landed, `up()` lifts it. */
async function finds(page, i) {
	const at = await on(page, i);
	const { left, width, wide } = await page.locator(`${TIME} .clock`).evaluate((el) => ({ left: el.getBoundingClientRect().left, width: el.getBoundingClientRect().width, wide: innerWidth }));
	const axis = axisAt(at.x, { left, width }, wide);
	const cdp = await page.context().newCDPSession(page);
	const send = (type, touchPoints) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints });
	await send('touchStart', [at]);
	const by = (dx) => send('touchMove', [{ x: at.x + dx, y: at.y }]);
	return { axis, by, to: (n) => by(spot({ scale: axis.thumb }, n)), up: () => send('touchEnd', []) };
}
const over = (page) => page.locator(OVER).textContent();
const vibrations = (page) => page.evaluate(() => (Object.defineProperty(navigator, 'vibrate', { value: (ms) => window.buzzed.push(ms) }), (window.buzzed = [])));

test('a drag from now reads how far, to 30 minutes, then the time, over an axis that hides the date and dur until the lift', () =>
	withApp(async ({ page }) => {
		await vibrations(page);
		/** Which bubbles a finger finds. */
		const shown = () =>
			page.evaluate(() => ['[data-date-bubble]', '[data-dur-bubble]'].map((s) => {
				const el = document.querySelector(`.time-row ${s}`);
				const r = el.getBoundingClientRect();
				// The axis hears no pointer, so it is asked for by what covers.
				const axis = document.querySelector('.time-row [data-tick-axis]')?.getBoundingClientRect();
				return !(axis && axis.left <= r.left && axis.right >= r.right);
			}));
		const plain = await page.locator(TIME).boundingBox();
		const five = await finds(page, 1);
		await five.by(-8);
		await page.locator(AXIS).waitFor();
		assert.deepEqual(await pills(page), [], 'a notch before the thumb had travelled');
		assert.deepEqual(await shown(), [false, false]);
		assert.deepEqual(await page.locator(`${AXIS} [data-label="-1"], ${AXIS} [data-label="1"]`).allTextContents(), ['5m', '5m']);
		const read = [];
		for (const n of [-1, -3, -6, -7, -30, 2, 0]) {
			await five.to(n);
			await until(() => page.locator(`${AXIS} .on`).evaluate((el) => el.style.left), (x) => Math.abs(parseFloat(x) - five.axis.zero - spot(five.axis, n)) < 1);
			read.push(await over(page));
		}
		assert.deepEqual(read, ['-5m', '-15m', '-30m', '14:25', '12:30', '+10m', '15:00:00']);
		assert.deepEqual(await page.evaluate(() => window.buzzed), [8, 25, 25, 8, 25, 8, 8]);
		assert.deepEqual(await pills(page), [], 'back at 0 a time is chosen');
		const box = await page.locator(OVER).boundingBox();
		assert.ok(box.y + box.height <= plain.y + 4 && box.y > 0, `not over the control: ${JSON.stringify(box)}`);
		await five.to(-3);
		await five.up();
		await page.locator(AXIS).waitFor({ state: 'detached' });
		assert.equal(await page.locator(OVER).count(), 0);
		assert.deepEqual(await shown(), [true, true]);
		assert.deepEqual(await pills(page), [{ text: '-t -15m', locked: false }]);
	}, { ...PHONE, clock: HELD_AT }));

// da_2lnoxzdh, vividn, 2026-12-28: «extend it all the way to an hour for the central ticks and make the ticks go all the way to the edge of the screen».
for (const [on, options, bar] of [['a phone', PHONE, '.time-row'], ['a wider phone', phone(430), '.time-row'], ['a wide screen', { viewport: { width: 1280, height: 800 }, home: ON_COLLECT }, '.section']])
	test(`on ${on} the minutes reach an hour each way, drawn ${bar === '.section' ? 'as far as a phone’s' : 'to both edges'}`, () =>
		withApp(async ({ page }) => {
			const bubble = page.locator('[data-time-bubble]:visible');
			const box = await bubble.locator('.clock').boundingBox();
			const from = { x: box.x + box.width * 0.4, y: box.y + box.height / 2 };
			const left = await bubble.evaluate((el, bar) => el.closest(bar).getBoundingClientRect().left, bar);
			const { width } = page.viewportSize();
			await page.mouse.move(from.x, from.y);
			await page.mouse.down();
			for (const [x, says] of [[1, '14:00'], [width - 1, '16:00']]) {
				await page.mouse.move(x, from.y);
				await until(() => page.locator('[data-time-over]').textContent(), (t) => t === says);
			}
			const drawn = await page.locator('[data-tick-axis]').evaluate((axis) => {
				const clip = axis.getBoundingClientRect();
				return [-60, 60, 0].map((n) => {
					const r = axis.querySelector(`[data-notch="${n}"]`).getBoundingClientRect();
					return r.left >= clip.left && r.right <= clip.right ? (r.left + r.right) / 2 : null;
				});
			});
			if (process.env.SHOT) await page.screenshot({ path: `${process.env.SHOT}/${width}.png` });
			await page.mouse.up();
			assert.ok(Math.abs(drawn[0] - left - 16) <= 1 && Math.abs(drawn[1] - (bar === '.section' ? drawn[2] + 171.5 : width - 16)) <= 1, `${drawn} of ${left} to ${width}`);
		}, { ...options, clock: HELD_AT }));

// da_xrp4pjsc, vividn, 2026-12-28: «it should show and use relative time, but after a minute or so, it should switch to
// absolute time. if you ever start using seconds, it should go to absolute time immediately».
/** The clock's digit `i` dragged to notch `n` and let go: the pill it leaves. */
const dragTo = async (page, i, n) => {
	const finger = await finds(page, i);
	await finger.to(n);
	await page.locator(`${TIME}.set`).waitFor();
	await finger.up();
	return (await pills(page))[0].text;
};
/** `moment coffee` run: its line, and the instant it is logged at. */
const runs = async (app) => {
	const { page } = app;
	await page.locator(INPUT).fill('moment coffee');
	await page.locator(INPUT).press('Enter');
	const line = await until(() => page.evaluate(() => window.datum.bar.last()?.line), (line) => line?.startsWith('moment coffee'));
	await app.idle();
	return [line, Date.parse((await app.entries()).find((e) => e.field === 'coffee').at.utc)];
};

test('a time dragged from now is relative, and a command run within the minute counts from when it runs', () =>
	withApp(async (app) => {
		const { page, clock } = app;
		assert.equal(await dragTo(page, 3, -12), '-t -12m');
		assert.equal(await reads(page), '−12m');
		// Past the turn of the minute, 50 s after the drag.
		await clock.forward(50 * SECOND);
		await until(() => page.evaluate(() => Date.now()), (t) => t === HELD_AT + 70 * SECOND);
		const [line, at] = await runs(app);
		assert.equal(line, 'moment coffee -t -12m');
		assert.equal(Math.floor(at / MINUTE), Math.floor((HELD_AT + 70 * SECOND) / MINUTE) - 12);
	}, { ...PHONE, clock: HELD_AT + 20 * SECOND }));

test('a minute after the drag with nothing run, it is the instant it stood for, its length kept, and a command writes that', () =>
	withApp(async (app) => {
		const { page, clock } = app;
		assert.equal(await dragTo(page, 3, -12), '-t -12m');
		const at = await page.evaluate(() => +window.datum.cursor.at());
		await clock.forward(50 * SECOND);
		// A length dragged meanwhile sets no time.
		const { x, y, width, height } = await page.locator('.time-row [data-dur-bubble]').boundingBox();
		const from = { x: x + width / 2, y: y + height / 2 };
		await finger(page, from, { x: from.x - 24, y: from.y });
		const length = (await pills(page))[1].text;
		await clock.forward(20 * SECOND);
		await until(async () => (await pills(page))[0]?.text, (text) => text === '-t 14:48');
		assert.equal(await reads(page), '14:48:00');
		assert.equal(await page.evaluate(() => +window.datum.cursor.at()), at);
		assert.equal((await pills(page))[1].text, length);
		const [line, logged] = await runs(app);
		assert.ok(line.startsWith('moment coffee -t 14:48 '), line);
		assert.equal(logged, at);
	}, { ...PHONE, clock: HELD_AT + 20 * SECOND }));

// da_9m4ia9lc, vividn, 2026-12-28: «second drag should still keep relative time».
test('a second drag within the minute stays relative, and its own minute starts at its last notch', () =>
	withApp(async (app) => {
		const { page, clock } = app;
		assert.equal(await dragTo(page, 3, -12), '-t -12m');
		await clock.forward(30 * SECOND);
		assert.equal(await dragTo(page, 3, -1), '-t -13m');
		// 80 s after the first drag, 50 s after the second, past the turn of the minute.
		await clock.forward(50 * SECOND);
		await until(() => page.evaluate(() => Date.now()), (t) => t === HELD_AT + 80 * SECOND);
		const [line, at] = await runs(app);
		assert.equal(line, 'moment coffee -t -13m');
		assert.equal(Math.floor(at / MINUTE), Math.floor((HELD_AT + 80 * SECOND) / MINUTE) - 13);
	}, { ...PHONE, clock: HELD_AT }));

test('a minute after the second drag it is that drag’s instant, and a drag from there is absolute', () =>
	withApp(async ({ page, clock }) => {
		await dragTo(page, 3, -12);
		await clock.forward(40 * SECOND);
		assert.equal(await dragTo(page, 3, -1), '-t -13m');
		await clock.forward(65 * SECOND);
		// The second was at 15:00:50.
		await until(async () => (await pills(page))[0]?.text, (text) => text === '-t 14:47');
		assert.equal(await dragTo(page, 3, -1), '-t 14:46');
	}, { ...PHONE, clock: HELD_AT + 10 * SECOND }));

test('a second drag by 5m lands on its marks, forward to now is none, and past 30m, by 15m or by seconds it is the time', () =>
	withApp(async ({ page }) => {
		for (const [i, n, says] of [[1, -1, '-t -15m'], [1, 1, '-t -10m'], [3, -18, '-t -30m'], [3, -19, '-t 14:29'], [3, 13, '-t +1m'], [0, -1, '-t 14:45'], [7, -1, '-t 14:47:59']]) {
			await dragTo(page, 3, -12);
			assert.equal(await dragTo(page, i, n), says);
			await page.locator(NOW).tap();
			await until(() => isSet(page), (n) => n === 0);
		}
		await dragTo(page, 3, -12);
		const back = await finds(page, 3);
		await back.to(12);
		await until(() => over(page), (t) => t === 'now');
		await back.up();
		assert.deepEqual(await pills(page), []);
	}, { ...PHONE, clock: HELD_AT }));

test('a drag on the seconds is the time from its first notch', () =>
	withApp(async ({ page }) => {
		// Over and over: a now button tapped away once took no click after (da_zceqyelw).
		for (const [i, says] of [[6, '-t 14:59:50'], [7, '-t 14:59:59'], [6, '-t 14:59:50'], [7, '-t 14:59:59']]) {
			assert.equal(await dragTo(page, i, -1), says);
			await page.locator(NOW).tap();
			await until(() => isSet(page), (n) => n === 0);
		}
		await page.locator(TIME).tap();
		await page.locator('[data-time-picker]').waitFor();
	}, { ...PHONE, clock: HELD_AT }));

test('an entry selected after the drag makes it a shift from the entry’s time, which no minute turns', () =>
	withApp(async ({ page, clock }) => {
		await dragTo(page, 3, -12);
		await page.evaluate(() => window.datum.bar.setPills([...window.datum.bar.pills(), { id: 'hid', kind: 'hid', text: 'abcdefgh' }]));
		await clock.forward(70 * SECOND);
		// Two ticks of the page's clock, each of which would have turned it.
		await page.waitForTimeout(2100);
		assert.ok((await pills(page)).some((p) => p.text === '-t -12m'));
		await page.evaluate(() => window.datum.bar.removePill('hid'));
		await until(async () => (await pills(page))[0]?.text, (text) => text === '-t 14:48');
	}, { ...PHONE, clock: HELD_AT }));

test('a time lands on its unit’s marks, whose full hours and quarters are the majors, and 15m is the time from the first notch', () =>
	withApp(async ({ page }) => {
		const reads = async (i, notches) => {
			const finger = await finds(page, i);
			const read = [];
			for (const n of notches) {
				await finger.to(n);
				read.push(await until(() => over(page), (t) => t !== read.at(-1)));
			}
			const majors = await page.locator(`${AXIS} i.major`).evaluateAll((all) => all.map((el) => +el.dataset.notch));
			await finger.to(0);
			await finger.up();
			return [read, majors.filter((n) => Math.abs(n) <= 8)];
		};
		assert.deepEqual((await reads(0, [-1, 1]))[0], ['14:45', '15:15'], 'from now');
		await setTime(page, '20:43');
		assert.deepEqual(await reads(1, [-1, -2, 1]), [['20:40', '20:35', '20:45'], [-6, -3, 1, 4, 7]]);
		assert.deepEqual(await reads(0, [-1, -2, -3, 1]), [['20:30', '20:15', '20:00', '20:45'], [-7, -3, 2, 6]]);
	}, { ...PHONE, clock: HELD_AT }));

test('a mouse’s drag let go before a notch, or back at 0, chooses nothing and opens no menu', () =>
	withApp(async ({ page }) => {
		const { x, y } = await on(page, 3);
		for (const moves of [[8], [40, 0]]) {
			await page.mouse.move(x, y);
			await page.mouse.down();
			for (const dx of moves) await page.mouse.move(x + dx, y);
			await page.locator(AXIS).waitFor();
			await page.mouse.up();
			await page.locator(AXIS).waitFor({ state: 'detached' });
			assert.equal(await page.locator('[data-time-picker]').count(), 0);
			assert.deepEqual(await pills(page), []);
		}
	}, { ...PHONE, clock: HELD_AT }));

test('a press held flashes its unit and no axis, a quick tap opens the menu with no flash', () =>
	withApp(async ({ page }) => {
		await page.evaluate(() => {
			window.flashed = 0;
			new MutationObserver(() => document.querySelector('[data-time-over]') && window.flashed++).observe(document.querySelector('.time-row'), { childList: true, subtree: true });
		});
		for (const [i, unit] of [[0, '15m'], [1, '5m'], [3, '1m'], [6, '10s'], [7, '1s']]) {
			const finger = await finds(page, i);
			await page.locator(`${OVER}.flash`).waitFor({ state: 'attached' });
			assert.equal(await over(page), unit);
			assert.equal(await page.locator(AXIS).count(), 0);
			await finger.by(30);
			await page.locator(AXIS).waitFor();
			assert.equal(await page.locator(`${OVER}.flash`).count(), 0, 'the flash outlived the drag');
			await finger.by(0);
			await finger.up();
			await page.locator(OVER).waitFor({ state: 'detached' });
		}
		const before = await page.evaluate(() => window.flashed);
		await page.locator(TIME).tap();
		await page.locator('[data-time-picker]').waitFor();
		assert.equal(await page.evaluate(() => window.flashed), before);
	}, { ...PHONE, clock: HELD_AT }));

// da_5ysq837x, vividn, 2026-12-22: «if you tap on the date bubble it automatically changes the time bubble to say (full
// day), but then you can drag the full day bubble to then manually select a time».
const DATE = '.time-row [data-date-bubble]';
const isoDay = (page, back = 0) => page.evaluate((back) => new Date(Date.now() - back * 86_400_000).toISOString().slice(0, 10), back);
const fullDay = async (page, says = 'full day') => {
	await page.locator(DATE).tap();
	await until(() => reads(page), (t) => t === says);
};

test('a tap on the date is the whole day, run as --full-day; now puts it back to now', () =>
	withApp(async (app) => {
		const { page } = app;
		const plain = await page.locator(TIME).boundingBox();
		await setTime(page, '14:05');
		await fullDay(page);
		assert.deepEqual(await pills(page), [{ text: '-D', locked: false }]);
		assert.equal(await page.locator('.time-row .set').count(), 2, 'a bubble without its ring');
		assert.deepEqual(await page.locator(TIME).boundingBox(), plain, 'full day and the clock differ in size');
		assert.equal(await page.locator('.prompt-bar .pill').count(), 0, 'the bar draws the day too');
		await page.locator(NOW).tap();
		await until(() => page.locator('.time-row .set').count(), (n) => n === 0);
		assert.deepEqual(await pills(page), []);
		assert.equal(await reads(page), '15:00:00');
		assert.equal(await page.locator('[data-time-picker]').count(), 0, 'now opened the menu');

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
			for (const [dx, near] of [[-30, /^23:5\d:00$/], [30, /^00:0\d:00$/]]) {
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
				await page.locator(NOW).tap();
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
		await drag(page, 3, 30);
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
		// `dec25`, and the ISO date while the eighth day back is last year's, until January 9.
		const eighth = await page.evaluate(() => {
			const d = new Date(Date.now() - 8 * 86_400_000);
			if (d.getFullYear() !== new Date().getFullYear()) return d.toISOString().slice(0, 10);
			return d.toLocaleDateString('en', { month: 'short', day: 'numeric' }).toLowerCase().replace(' ', '');
		});
		await at(-1, 8, eighth, `-d ${await day(8)}`);
		await at(2, 6, '-6d', `-d ${await day(6)}`);
		await at(9, 0, 'full day', '-D');
		assert.equal(await page.locator('.root-bar [role="tab"][aria-selected="true"]').getAttribute('data-layout'), 'collect', 'the drag changed the tab');
	}, { ...PHONE, clock: HELD_AT }));

test('from «yesterday» the clock drags back from its end, now clears it, and a locked day dragged stays locked', () =>
	withApp(async ({ page }) => {
		await dragDate(page, -1);
		await drag(page, 3, -30);
		assert.match(await reads(page), /^23:5\d:00$/);
		assert.equal(await page.locator(DATE).textContent(), await isoDay(page, 1));
		await dragDate(page, -1);
		assert.equal(await reads(page), '-2d');
		await press(page, HOLD);
		await page.locator(`${TIME}.locked`).waitFor();
		await dragDate(page, 1);
		assert.deepEqual(await pills(page), [{ text: '-y', locked: true }]);
		await press(page, HOLD);
		await page.locator(`${TIME}.set:not(.locked)`).waitFor();
		assert.equal(await page.locator('[data-time-picker]').count(), 0, 'the hold opened the menu');
		await page.locator(NOW).tap();
		await until(() => isSet(page), (n) => n === 0);
		assert.deepEqual(await said(page), ['15:00:00', await isoDay(page), '']);
	}, { ...PHONE, clock: HELD_AT }));

test('a tap on the date already chosen opens the clock on its month, from its list too, and a day picked is chosen; a mouse’s drag opens none', () =>
	withApp(async ({ page }) => {
		const menu = page.locator('[data-time-picker]');
		const shows = (what) => page.locator(`[data-time-picker="${what}"]`).waitFor();
		await fullDay(page);
		assert.equal(await menu.count(), 0, 'the first tap opened it');
		await page.locator(DATE).tap();
		await shows('month');
		assert.equal(await page.locator('.time-row input[type="date"]').count(), 0);
		assert.equal(await reads(page), 'full day');
		await menu.locator('[data-month="-1"]').tap();
		await menu.locator('[data-day="15"]:not(.out)').tap();
		const day = await page.evaluate(() => {
			const d = new Date();
			return new Date(Date.UTC(d.getFullYear(), d.getMonth() - 1, 15)).toISOString().slice(0, 10);
		});
		await until(() => pills(page), (p) => p[0]?.text === `-d ${day}`);
		assert.equal(await page.locator(DATE).textContent(), day);

		await menu.locator('[data-picker-at]').tap();
		await shows('face');
		await menu.locator('[data-picker-at]').tap();
		await shows('list');
		await page.locator(DATE).tap();
		await shows('month');
		await page.keyboard.press('Escape');
		await menu.waitFor({ state: 'detached' });
		// The time's own tap opens it on the face again.
		await page.locator(TIME).tap();
		await shows('face');
		await page.keyboard.press('Escape');
		await menu.waitFor({ state: 'detached' });

		const { x, y, width, height } = await page.locator(DATE).boundingBox();
		await page.mouse.move(x + width - 4, y + height / 2);
		await page.mouse.down();
		await page.mouse.move(x + width - 4 - NOTCH, y + height / 2, { steps: 4 });
		await page.mouse.up();
		await until(() => page.locator(DATE).textContent(), (t) => t.endsWith('-14'));
		assert.equal(await menu.count(), 0, 'the drag opened it');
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
