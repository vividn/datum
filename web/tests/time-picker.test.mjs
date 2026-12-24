// A tap on the plain clock opens the time picker (da_k9wo9i8o), vividn, 2026-12-22: «tapping the clock bubble should
// open a nice time picker, which let's you quickly choose a time». On a phone, by touch, the clock held at 15:00.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { HELD_AT, ON_COLLECT, startApp, stopApp, withApp } from './support/app.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const PHONE = { viewport: { width: 375, height: 812 }, device: { isMobile: true, hasTouch: true }, home: ON_COLLECT, clock: HELD_AT };
const TIME = '.time-row [data-time-bubble]';
const PICKER = 'dialog[data-time-picker]';
const SHOTS = process.env.DATUM_SHOTS;

/** The picker, opened by a tap on the clock. */
async function open(page) {
	await page.locator(TIME).tap();
	const picker = page.locator(PICKER);
	await picker.waitFor();
	return picker;
}
const closed = (page) => page.locator(PICKER).waitFor({ state: 'detached' });
/** The time shown, as «Set» says it. */
const shown = async (picker) => (await picker.locator('[data-picker-set]').innerText()).replace('Set ', '');
const pills = (page) => page.evaluate(() => window.datum.bar.pills().map((p) => p.text));
const iso = (page, back) => page.evaluate((back) => new Date(Date.now() - back * 86_400_000).toISOString().slice(0, 10), back);

test('a tap opens it on now; bumps, the face, a typed time and now move the time shown, and Set makes it the time pill', () =>
	withApp(async ({ page }) => {
		const picker = await open(page);
		assert.equal(await shown(picker), '15:00');
		assert.equal(await picker.locator('[data-picker-typed]:focus').count(), 0, 'it brings the keyboard up');

		for (const [by, to] of [[-15, '14:45'], [-5, '14:40'], [-1, '14:39'], [1, '14:40'], [5, '14:45'], [15, '15:00']]) {
			await picker.locator(`[data-bump="${by}"]`).tap();
			assert.equal(await shown(picker), to, `after ${by}`);
		}

		// The face, an hour on its inner ring, then the minutes.
		const face = await picker.locator('svg.face').boundingBox();
		const tap = (deg, r) => page.touchscreen.tap(face.x + face.width * (0.5 + (r / 200) * Math.sin((deg * Math.PI) / 180)), face.y + face.height * (0.5 - (r / 200) * Math.cos((deg * Math.PI) / 180)));
		await tap(30, 54);
		await picker.locator('[data-picker-face="minutes"]').waitFor();
		await tap(180, 80);
		assert.equal(await shown(picker), '13:30');
		// A tap on the hour says the face sets it again.
		await picker.locator('[data-picker-mode="hours"]').tap();
		await tap(270, 80);
		assert.equal(await shown(picker), '09:30');

		await picker.locator('[data-picker-typed]').fill('yesterday 9:15pm');
		await until(() => shown(picker), (t) => t === '21:15');
		assert.match(await picker.locator('[data-picker-date]').innerText(), new RegExp(await iso(page, 1)));

		const now = picker.locator('[data-picker-now]');
		assert.equal(await now.evaluate((el) => getComputedStyle(el).backgroundColor), 'rgb(255, 204, 0)');
		await now.tap();
		assert.equal(await shown(picker), '15:00');
		assert.match(await picker.locator('[data-picker-date]').innerText(), new RegExp(await iso(page, 0)));
		assert.deepEqual(await pills(page), [], 'a time was chosen before Set');

		await picker.locator('[data-bump="-5"]').tap();
		await picker.locator('[data-picker-set]').tap();
		await closed(page);
		assert.deepEqual(await pills(page), ['-t 14:55']);
		await page.locator(`${TIME}.set`).waitFor();

		// Chosen, a tap dismisses it and opens nothing; plain again, the last time set is offered.
		await page.locator(TIME).tap();
		await page.locator(`${TIME}:not(.set)`).waitFor();
		assert.deepEqual(await pills(page), []);
		assert.equal(await page.locator(PICKER).count(), 0, 'the dismissing tap opened it');
		await open(page);
		await picker.locator('[data-recents="last set"] [data-recent]').tap();
		assert.equal(await shown(picker), '14:55');
	}, PHONE));

test('the date is picked in the browser’s own picker, at the same clock; Cancel, × and a tap outside choose nothing', () =>
	withApp(async ({ page }) => {
		const picker = await open(page);
		await page.evaluate(() => (HTMLInputElement.prototype.showPicker = () => (window.pickers = (window.pickers ?? 0) + 1)));
		await picker.locator('[data-picker-date]').tap();
		assert.equal(await page.evaluate(() => window.pickers), 1);
		const day = await iso(page, 3);
		await picker.locator('input[type="date"]').fill(day);
		await until(() => picker.locator('[data-picker-date]').innerText(), (t) => t.includes(day));
		assert.equal(await shown(picker), '15:00');

		await picker.locator('[data-picker-cancel]').tap();
		await closed(page);
		await open(page);
		await picker.locator('.close').tap();
		await closed(page);
		await open(page);
		await page.touchscreen.tap(180, 10);
		await closed(page);
		assert.deepEqual(await pills(page), []);
	}, PHONE));

test('recent times: the newest entries’, a period’s end and start, then those last edited, none twice, an entry’s seconds kept', () =>
	withApp(async (app) => {
		const { page } = app;
		const log = async (line) => {
			const got = await app.run(line.split(' '));
			assert.equal(got.code, 0, `${line}: ${got.stderr}`);
		};
		await log('moment tea -yyy -t 08:15');
		await log('record person bob');
		for (const t of ['10:10', '11:10', '12:10']) await log(`moment coffee -y -t ${t}`);
		await log('allday weather sunny -y');
		await log('on nap 1h -y -t 14:00:20');
		await log('moment coffee -y -t 14:30');
		// In both lists: said once.
		await log('moment coffee -t +2h');
		const [tea] = JSON.parse((await app.run(['tail', 'tea', '--json'])).stdout).rows;
		await log(`retime ${tea.hid} -yyy -t 08:20`);
		await app.redraw();

		const last = () => app.run(['get', '_LAST::hid']).then((r) => r.stdout);
		const before = await last();
		const picker = await open(page);
		const rows = (kind) => picker.locator(`[data-recents="${kind}"] [data-recent]`);
		const said = async (kind) => (await rows(kind).allInnerTexts()).map((t) => t.replace(/\s+/g, ' ').trim());
		await rows('edited').first().waitFor();
		assert.deepEqual(await said('last set'), []);
		assert.equal(await last(), before, 'reading them moved _LAST');
		assert.deepEqual(await said('recent'), ['-y 14:30 coffee', '-y 14:00:20 nap end', '-y 13:00:20 nap start', '-y 12:10 coffee', '-y 11:10 coffee']);
		const edited = await said('edited');
		assert.match(edited[0], /08:20 tea$/);
		assert.deepEqual(edited.slice(1), ['17:00 coffee', '-y 10:10 coffee']);
		if (SHOTS) await page.screenshot({ path: `${SHOTS}/time-picker.png` });

		await rows('edited').first().tap();
		assert.equal(await shown(picker), '08:20');
		assert.match(await picker.locator('[data-picker-date]').innerText(), new RegExp(await iso(page, 3)));
		await rows('recent').nth(1).tap();
		assert.equal(await shown(picker), '14:00:20');
		if (SHOTS) await page.screenshot({ path: `${SHOTS}/time-picker-chosen.png` });
		await picker.locator('[data-picker-set]').tap();
		await closed(page);
		assert.deepEqual(await pills(page), [`-t ${await iso(page, 1)}T14:00:20`]);
	}, PHONE));

test('the clock wears no › while no time is chosen, though it opens the picker; chosen, it wears its own', () =>
	withApp(async ({ page }) => {
		const clock = page.locator(TIME);
		const after = () => clock.evaluate((el) => getComputedStyle(el, '::after').content);
		assert.equal(await clock.getAttribute('aria-haspopup'), 'dialog');
		assert.equal(await clock.getAttribute('data-act'), 'open');
		assert.equal(await after(), 'none');
		if (SHOTS) await page.screenshot({ path: `${SHOTS}/clock-plain.png` });
		await (await open(page)).locator('[data-picker-set]').tap();
		await closed(page);
		await page.locator(`${TIME}.set`).waitFor();
		assert.match(await after(), /›/);
		if (SHOTS) await page.screenshot({ path: `${SHOTS}/clock-chosen.png` });
	}, PHONE));

test('on a wide screen the clock before the ❯ opens it, a dialog typed into at once', () =>
	withApp(async ({ page }) => {
		await page.locator('.prompt-bar [data-time-bubble]').click();
		await page.locator(`${PICKER} [data-picker-typed]:focus`).waitFor();
		await page.keyboard.type('9:15am');
		if (SHOTS) await page.screenshot({ path: `${SHOTS}/time-picker-wide.png` });
		await page.keyboard.press('Enter');
		await closed(page);
		assert.deepEqual(await pills(page), ['-t 09:15']);
	}, { viewport: { width: 1280, height: 800 }, clock: HELD_AT }));

test('on the smallest phone, before anything is logged, it fits across and Set is in reach', () =>
	withApp(async ({ page }) => {
		const picker = await open(page);
		assert.equal(await picker.evaluate((el) => el.scrollWidth <= el.clientWidth), true, 'it scrolls sideways');
		const set = await picker.locator('[data-picker-set]').boundingBox();
		assert.ok(set.height >= 44 && set.y + set.height <= 568, JSON.stringify(set));
		if (SHOTS) await page.screenshot({ path: `${SHOTS}/time-picker-320.png` });
	}, { ...PHONE, viewport: { width: 320, height: 568 } }));
