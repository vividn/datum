// The time menu, a mantle clock over the time controls (da_zceqyelw), vividn, 2026-12-28: «clicking the time control
// should always open the time menu», every change at once, and the now button the undo. By touch on a phone and by mouse
// on a wide screen, the clock held at 15:00.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { HELD_AT, ON_COLLECT, startApp, stopApp, withApp } from './support/app.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const PHONE = { viewport: { width: 375, height: 812 }, device: { isMobile: true, hasTouch: true }, home: ON_COLLECT, clock: HELD_AT };
const WIDE = { viewport: { width: 1280, height: 800 }, home: ON_COLLECT, clock: HELD_AT };
const TIME = '[data-time-bubble]';
const DUR = '[data-dur-bubble]';
const NOW = '[data-now-button]';
const MENU = 'dialog[data-time-picker]';
const SHOTS = process.env.DATUM_SHOTS;

const pills = (page) => page.evaluate(() => window.datum.bar.pills().map((p) => p.text));
const says = (page, want) => until(() => pills(page), (p) => p.join() === want.join());
const iso = (page, back) => page.evaluate((back) => new Date(Date.now() - back * 86_400_000).toISOString().slice(0, 10), back);
const setTime = (page, h, m) => page.evaluate(([h, m]) => window.datum.cursor.set(new Date(new Date().setHours(h, m, 0, 0))), [h, m]);
const shoot = (page, name) => SHOTS && page.screenshot({ path: `${SHOTS}/time-menu-${name}.png` });
const closed = (page) => page.locator(MENU).waitFor({ state: 'detached' });

for (const [name, how] of [['phone', PHONE], ['wide', WIDE]]) {
	const press = (locator) => (how === PHONE ? locator.tap() : locator.click());
	const pressAt = (page, x, y) => (how === PHONE ? page.touchscreen.tap(x, y) : page.mouse.click(x, y));
	const open = async (page) => {
		await press(page.locator(TIME));
		await page.locator(MENU).waitFor();
		return page.locator(MENU);
	};
	const outside = (page) => pressAt(page, how.viewport.width - 5, 60);
	const bump = (menu, kind, by) => press(menu.locator(`[data-bump="${kind}:${by}"]`));

	test(`${name}: a tap on the time always opens the menu; now shows with a time alone, between time and dur, and clears it`, () =>
		withApp(async ({ page }) => {
			await open(page);
			assert.deepEqual(await pills(page), []);
			assert.equal(await page.locator(NOW).count(), 0);
			assert.equal(await page.locator('[data-picker-typed]:focus').count(), how === WIDE ? 1 : 0);
			await shoot(page, `${name}-now`);
			await page.keyboard.press('Escape');
			await closed(page);

			await setTime(page, 14, 5);
			const menu = await open(page);
			assert.deepEqual(await pills(page), ['-t 14:05'], 'the tap cleared it');
			const [time, now, dur] = await Promise.all([TIME, NOW, DUR].map((s) => page.locator(s).boundingBox()));
			assert.ok(time.x + time.width <= now.x && now.x + now.width <= dur.x, JSON.stringify([time, now, dur]));
			assert.equal(await page.locator(NOW).innerText(), 'now →');
			assert.equal(await page.locator(NOW).evaluate((el) => getComputedStyle(el).backgroundColor), 'rgb(255, 204, 0)');
			// In reach with the menu open.
			await press(page.locator(NOW));
			await says(page, []);
			await page.locator(NOW).waitFor({ state: 'detached' });
			assert.equal(await menu.count(), 1);
		}, how));

	test(`${name}: each row of buttons moves its own control, the dur’s steps grow at 30m and 2h, and a tap outside keeps it all`, () =>
		withApp(async ({ page }) => {
			const menu = await open(page);
			await bump(menu, 'time', -5);
			await says(page, ['-t -5m']);
			await bump(menu, 'time', -1);
			await says(page, ['-t -6m']);
			await setTime(page, 14, 3);
			for (const [by, to] of [[-5, '13:58'], [-1, '13:57'], [1, '13:58'], [5, '14:03']]) {
				await bump(menu, 'time', by);
				await says(page, [`-t ${to}`]);
			}
			await bump(menu, 'date', -1);
			await says(page, [`-t ${await iso(page, 1)}T14:03`]);
			await bump(menu, 'date', 1);
			await says(page, ['-t 14:03']);

			const steps = () => menu.locator('[data-bump^="dur"]').allInnerTexts();
			assert.deepEqual(await steps(), ['←5m', '←1m', '1m→', '5m→']);
			await bump(menu, 'dur', 5);
			await says(page, ['-t 14:03', '+5m']);
			await bump(menu, 'dur', -5);
			await says(page, ['-t 14:03']);
			for (let i = 1; i <= 6; i++) await bump(menu, 'dur', -5);
			await says(page, ['-t 14:03', '30m']);
			assert.deepEqual(await steps(), ['←5m', '←1m', '1m→', '5m→'], 'at 30m');
			await bump(menu, 'dur', -1);
			await says(page, ['-t 14:03', '31m']);
			assert.deepEqual(await steps(), ['←15m', '←5m', '5m→', '15m→'], 'over 30m');
			for (let i = 1; i <= 6; i++) await bump(menu, 'dur', -15);
			await says(page, ['-t 14:03', '2h1m']);
			assert.deepEqual(await steps(), ['←30m', '←15m', '15m→', '30m→'], 'over 2h');
			await shoot(page, `${name}-length`);

			await outside(page);
			await closed(page);
			assert.deepEqual(await pills(page), ['-t 14:03', '2h1m']);
		}, how));

	test(`${name}: flip says the same span from its other end, and back`, () =>
		withApp(async ({ page }) => {
			const menu = await open(page);
			const flip = menu.locator('[data-picker-flip]');
			assert.ok(await flip.isDisabled());
			await setTime(page, 10, 0);
			for (let i = 1; i <= 6; i++) await bump(menu, 'dur', 5);
			await says(page, ['-t 10:00', '+30m']);
			await press(flip);
			await says(page, ['-t 10:30', '30m']);
			await press(flip);
			await says(page, ['-t 10:00', '+30m']);
			// With no time chosen it is relative: 5m ending now began 5m ago.
			await press(page.locator(NOW));
			await bump(menu, 'dur', -5);
			await says(page, ['5m']);
			await press(flip);
			await says(page, ['-q', '+5m']);
			await press(flip);
			await says(page, ['5m']);
		}, how));

	test(`${name}: the box takes 9:15pm, and the face an hour, then a minute`, () =>
		withApp(async ({ page }) => {
			const menu = await open(page);
			const box = menu.locator('[data-picker-typed]');
			await press(box);
			await box.fill('9:15pm');
			await says(page, ['-t 21:15']);
			await box.fill('nonsense');
			await menu.locator('[data-picker-typed][aria-invalid]').waitFor();
			await page.keyboard.press('Enter');
			assert.equal(await menu.count(), 1, 'closed on what is no time');
			// Closed at once, what was typed counts.
			await box.fill('yesterday 9:15pm');
			await page.keyboard.press('Enter');
			await closed(page);
			await says(page, [`-t ${await iso(page, 1)}T21:15`]);

			await press(page.locator(NOW));
			await open(page);
			const face = await menu.locator('svg.face').boundingBox();
			const at = (deg, r) => pressAt(page, face.x + face.width * (0.5 + (r / 200) * Math.sin((deg * Math.PI) / 180)), face.y + face.height * (0.5 - (r / 200) * Math.cos((deg * Math.PI) / 180)));
			await at(30, 54);
			await says(page, ['-t 13:00']);
			await menu.locator('[data-picker-face="minutes"]').waitFor();
			await at(180, 80);
			await says(page, ['-t 13:30']);
			await menu.locator('[data-picker-face="hours"]').waitFor();
			await at(270, 80);
			await says(page, ['-t 09:30']);
			assert.equal(await box.inputValue(), '09:30');
			await outside(page);
			await closed(page);
			assert.deepEqual(await pills(page), ['-t 09:30']);
		}, how));

	test(`${name}: «last» goes back one time set a tap, and stops at the oldest`, () =>
		withApp(async ({ page, clock }) => {
			const menu = await open(page);
			const last = menu.locator('[data-picker-last]');
			assert.ok(await last.isDisabled());
			for (const [h, m] of [[9, 0], [10, 0], [11, 0]]) {
				await setTime(page, h, m);
				await clock.forward(6000);
			}
			// One time being set is one time, however many steps.
			await bump(menu, 'time', 5);
			await bump(menu, 'time', 1);
			await says(page, ['-t 11:06']);
			for (const to of ['11:00', '10:00', '09:00']) {
				assert.match(await last.innerText(), new RegExp(`last:\\s*${to}`));
				await press(last);
				await says(page, [`-t ${to}`]);
			}
			assert.ok(await last.isDisabled());
			// Cleared, the last one used is offered first.
			await press(page.locator(NOW));
			await until(() => last.innerText(), (t) => /09:00/.test(t));
		}, how));

	test(`${name}: «at» lists recent entries, one with a length sets both, and the same corner brings the face back`, () =>
		withApp(async (app) => {
			const { page } = app;
			for (const line of ['record person bob', 'on nap 1h -y -t 14:00:20', 'moment coffee -t 08:15', 'moment tea -t +2h']) {
				const got = await app.run(line.split(' '));
				assert.equal(got.code, 0, `${line}: ${got.stderr}`);
			}
			const menu = await open(page);
			const corner = menu.locator('[data-picker-at]');
			await press(corner);
			const rows = menu.locator('[data-recent]');
			await rows.first().waitFor();
			assert.deepEqual(await rows.locator('.field').allInnerTexts(), ['nap', 'coffee']);
			await shoot(page, `${name}-list`);
			await press(rows.first());
			await says(page, [`-t ${await iso(page, 1)}T14:00:20`, '1h']);
			// One without keeps the length chosen, as any other time does.
			await press(rows.nth(1));
			await says(page, ['-t 08:15', '1h']);
			await press(corner);
			await menu.locator('svg.face').waitFor();
		}, how));
}

test('a whole day chosen is kept by its own row, and left for a time on it by the time’s', () =>
	withApp(async ({ page }) => {
		await page.locator('[data-date-bubble]').tap();
		await says(page, ['-D']);
		await page.locator(TIME).tap();
		const menu = page.locator(MENU);
		await menu.locator('[data-bump="date:-1"]').tap();
		await says(page, ['-y']);
		await shoot(page, 'phone-day');
		await menu.locator('[data-bump="time:-5"]').tap();
		await says(page, [`-t ${await iso(page, 1)}T23:55`]);
	}, PHONE));

for (const [width, height] of [[375, 812], [320, 568], [1280, 800]])
	test(`at ${width}×${height} it is on the screen whole, its rows over their controls, and nothing in it overlaps or is cut`, () =>
		withApp(async ({ page }) => {
			const plain = await page.locator(TIME).boundingBox();
			await setTime(page, 14, 5);
			await page.locator(TIME).click();
			const menu = page.locator(MENU);
			await menu.waitFor();
			for (let i = 0; i < 10; i++) await menu.locator('[data-bump^="dur"]').first().click();
			await shoot(page, `${width}`);
			// 1h20m long, with the now button beside it: the clock has not moved and the dur is on the screen.
			assert.deepEqual(await pills(page), ['-t 14:05', '1h20m']);
			assert.deepEqual(await page.locator(TIME).boundingBox(), plain);
			const dur = await page.locator(DUR).boundingBox();
			const now = await page.locator(NOW).boundingBox();
			assert.ok(plain.x + plain.width <= now.x && now.x + now.width <= dur.x && dur.x + dur.width <= width, JSON.stringify([plain, now, dur]));
			const box = await menu.boundingBox();
			assert.ok(box.x >= 0 && box.y >= 0 && box.x + box.width <= width, JSON.stringify(box));
			const [cut, over] = await menu.evaluate((el) => {
				const all = [...el.querySelectorAll('button, input')];
				const rects = all.map((b) => b.getBoundingClientRect());
				return [
					all.filter((b) => b.scrollWidth > b.clientWidth + 1).map((b) => b.textContent),
					rects.flatMap((a, i) => rects.slice(i + 1).filter((b) => a.left < b.right - 0.5 && b.left < a.right - 0.5 && a.top < b.bottom - 0.5 && b.top < a.bottom - 0.5)).length
				];
			});
			assert.deepEqual([cut, over], [[], 0]);
			// A wide screen has no date control.
			for (const [kind, control] of [...(width < 721 ? [['date', '[data-date-bubble]']] : []), ['time', TIME], ['dur', DUR]]) {
				const c = await page.locator(control).boundingBox();
				const row = await menu.locator(`[data-bump^="${kind}"]`).evaluateAll((all) => [all[0].getBoundingClientRect().left, all.at(-1).getBoundingClientRect().right]);
				const middle = c.x + c.width / 2;
				assert.ok(middle > row[0] && middle < row[1], `${kind}: ${middle} is not under ${row}`);
			}
		}, { ...(width < 721 ? PHONE : WIDE), viewport: { width, height } }));

for (const [name, how, row] of [['phone', PHONE, '.time-row'], ['wide', WIDE, '.section.input']])
	test(`${name}: with the menu open a drag of the time is on the same axis, its whole row, and the menu stays`, () =>
		withApp(async ({ page }) => {
			await page.locator(TIME).click();
			await page.locator(MENU).waitFor();
			const b = await page.locator(`${TIME} .clock`).boundingBox();
			await page.mouse.move(b.x + b.width * 0.4, b.y + b.height / 2);
			await page.mouse.down();
			await page.mouse.move(b.x + b.width * 0.4 - 40, b.y + b.height / 2);
			const [axis, whole] = await Promise.all(['[data-tick-axis]', row].map((s) => page.locator(s).boundingBox()));
			assert.ok(Math.abs(axis.x - whole.x) <= 1 && Math.abs(axis.width - whole.width) <= 1, JSON.stringify([axis, whole]));
			await page.mouse.up();
			await until(() => pills(page), (p) => p.length === 1);
			assert.equal(await page.locator(MENU).count(), 1);
		}, how));
