// The time menu, a mantle clock over the time controls (da_zceqyelw), vividn, 2026-12-28: «clicking the time control
// should always open the time menu», every change at once, and the now button the undo. Its three rings, the "M"s, flip on
// the clock and the slide are da_mh7ogh2h's; the calendar, ⇥, ⌶ and the one now button da_vlk3aa3y's. By touch on a phone and by mouse on a wide screen, the clock held at 15:00.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { HELD_AT, ON_COLLECT, startApp, stopApp, withApp } from './support/app.mjs';
import { contrast } from './support/contrast.mjs';
import { resolveLibAsSource } from './support/libhook.mjs';
import { until } from './support/until.mjs';

resolveLibAsSource();
const { SAT_MIN, SHIFT_MIN, shiftMax } = await import('../src/lib/database.ts');

before(startApp);
after(stopApp);

const PHONE = { viewport: { width: 375, height: 812 }, device: { isMobile: true, hasTouch: true }, home: ON_COLLECT, clock: HELD_AT };
const WIDE = { viewport: { width: 1280, height: 800 }, home: ON_COLLECT, clock: HELD_AT };
const TIME = '[data-time-bubble]';
const DUR = '[data-dur-bubble]';
const NOW = '[data-now-button]';
const BAR_NOW = `${NOW}:not(dialog *)`;
const FLIP = '[data-flip-button]';
const MENU = 'dialog[data-time-picker]';
const SHOTS = process.env.DATUM_SHOTS;

const pills = (page) => page.evaluate(() => window.datum.bar.pills().map((p) => p.text));
const says = (page, want) => until(() => pills(page), (p) => p.join() === want.join());
const iso = (page, back) => page.evaluate((back) => new Date(Date.now() - back * 86_400_000).toISOString().slice(0, 10), back);
const setTime = (page, h, m) => page.evaluate(([h, m]) => window.datum.cursor.set(new Date(new Date().setHours(h, m, 0, 0))), [h, m]);
const shoot = (page, name) => SHOTS && page.screenshot({ path: `${SHOTS}/time-menu-${name}.png` });
/** Slid all the way up: Svelte runs an empty animation before the slide, so wait until none is left, not for those there now. */
const risen = (page) => page.waitForFunction((menu) => !document.querySelector(menu).getAnimations().length, MENU);
const closed = (page) => page.locator(MENU).waitFor({ state: 'detached' });

for (const [name, how] of [['phone', PHONE], ['wide', WIDE]]) {
	const press = (locator) => (how === PHONE ? locator.tap() : locator.click());
	const pressAt = (page, x, y) => (how === PHONE ? page.touchscreen.tap(x, y) : page.mouse.click(x, y));
	const open = async (page) => {
		await press(page.locator(TIME));
		await page.locator(MENU).waitFor();
		await risen(page);
		return page.locator(MENU);
	};
	const outside = (page) => pressAt(page, how.viewport.width - 5, 60);
	const bump = (menu, kind, by) => press(menu.locator(`[data-bump="${kind}:${by}"]`));

	test(`${name}: a tap on the time opens the menu and another closes it; the bar’s now shows with a time alone, between time and dur, not while the clock is open, and is the clock’s`, () =>
		withApp(async ({ page }) => {
			await open(page);
			assert.deepEqual(await pills(page), []);
			assert.equal(await page.locator(BAR_NOW).count(), 0);
			assert.equal(await page.locator('[data-picker-typed]:focus').count(), how === WIDE ? 1 : 0);
			await shoot(page, `${name}-now`);
			await page.keyboard.press('Escape');
			await closed(page);

			await setTime(page, 14, 5);
			await open(page);
			assert.equal(await page.locator(BAR_NOW).count(), 0, 'in the bar under the clock');
			const face = (at) => page.locator(at).evaluate((el) => [el.textContent, getComputedStyle(el).borderRadius, getComputedStyle(el).backgroundColor]);
			const clocks = await face(NOW);
			await press(page.locator(TIME));
			await closed(page);
			await page.locator(BAR_NOW).waitFor();
			assert.deepEqual(clocks, ['now', '50%', 'rgb(255, 204, 0)']);
			assert.deepEqual(await face(BAR_NOW), clocks);
			assert.deepEqual(await pills(page), ['-t 14:05'], 'the tap cleared it');
			const [time, now, dur] = await Promise.all([TIME, NOW, DUR].map((s) => page.locator(s).boundingBox()));
			assert.ok(time.x + time.width <= now.x && now.x + now.width <= dur.x, JSON.stringify([time, now, dur]));
			assert.ok(now.x - (time.x + time.width) <= 12, `now is not beside the time: ${JSON.stringify([time, now])}`);
			await press(page.locator(NOW));
			await says(page, []);
			await page.locator(NOW).waitFor({ state: 'detached' });
		}, how));

	test(`${name}: each row of buttons moves its own control, the dur’s steps grow at 30m and 2h, and a tap outside keeps it all`, () =>
		withApp(async ({ page }) => {
			const menu = await open(page);
			assert.deepEqual(await menu.locator('[data-bump^="time"], [data-bump^="date"]').allInnerTexts(), ['−1d', '+1d', '−5m', '−1m', '+1m', '+5m']);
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

	test(`${name}: ⇄ stands in the clock alone, over the line between the time and the dur, with both set, and says the same span from its other end, and back`, () =>
		withApp(async ({ page }) => {
			const menu = await open(page);
			const flip = page.locator(FLIP);
			await bump(menu, 'dur', -5);
			await says(page, ['5m']);
			assert.equal(await flip.count(), 0, 'with no time');
			await press(menu.locator('[data-picker-length]'));
			await setTime(page, 10, 0);
			await says(page, ['-t 10:00']);
			assert.equal(await flip.count(), 0, 'with no length');
			for (let i = 1; i <= 6; i++) await bump(menu, 'dur', 5);
			await says(page, ['-t 10:00', '+30m']);
			assert.equal(await flip.innerText(), '⇄');
			assert.match(await flip.getAttribute('aria-label'), /flip/);
			assert.equal(await page.locator(`${FLIP}:not(dialog *)`).count(), 0, 'in the bar');
			const [time, mid, dur] = await Promise.all(['.base > .time', FLIP, '.base > .dur'].map((s) => menu.locator(s).boundingBox()));
			assert.ok(Math.abs(mid.x + mid.width / 2 - (time.x + time.width + dur.x) / 2) <= 1, JSON.stringify([time, mid, dur]));
			assert.deepEqual(
				await flip.evaluate((el) => { const c = getComputedStyle(el); return [el.dataset.act, c.borderTopStyle, c.backgroundColor, c.borderRadius !== '50%']; }),
				['fill', 'solid', 'rgba(0, 0, 0, 0)', true]
			);
			await press(flip);
			await says(page, ['-t 10:30', '30m']);
			await press(flip);
			await says(page, ['-t 10:00', '+30m']);
		}, how));

	test(`${name}: the middle of the time’s M clears the time; the dur’s clears a length, and with none is ●, -m, on and off`, () =>
		withApp(async ({ page }) => {
			const menu = await open(page);
			const [now, length] = [NOW, '[data-picker-length]'].map((s) => menu.locator(s));
			assert.ok(await now.isDisabled());
			assert.equal(await now.evaluate((el) => getComputedStyle(el).backgroundColor), 'rgb(255, 204, 0)');
			await setTime(page, 10, 0);
			await bump(menu, 'dur', -5);
			await says(page, ['-t 10:00', '5m']);
			assert.deepEqual([await now.innerText(), await length.innerText()], ['now', '×']);
			await press(length);
			await says(page, ['-t 10:00']);
			await press(now);
			await says(page, []);
			assert.equal(await length.innerText(), '●');
			await press(length);
			await says(page, ['-m']);
			await menu.locator('[data-picker-length][aria-pressed="true"]').waitFor();
			await press(length);
			await says(page, []);
		}, how));

	test(`${name}: the box takes 9:15pm`, () =>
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
		}, how));

	test(`${name}: the hands show through the box, and its time reads at 4.5:1 with one right behind it, in every database’s colors`, () =>
		withApp(async ({ page }) => {
			const menu = await open(page);
			await setTime(page, 9, 15);
			await says(page, ['-t 09:15']);
			await shoot(page, `${name}-hands-behind`);
			const colors = await menu.locator('[data-picker-typed]').evaluate((box, palettes) => {
				const root = document.documentElement.style;
				const knob = document.querySelector('[data-hand]');
				return palettes.flatMap(([sat, shift]) => Array.from({ length: 24 }, (_, i) => {
					root.setProperty('--hue', String(i * 15));
					root.setProperty('--sat', String(sat));
					root.setProperty('--shift', `${shift}%`);
					const { color, backgroundColor } = getComputedStyle(box);
					return { at: `hue ${i * 15} sat ${sat} shift ${shift}`, ink: color, ground: backgroundColor, hand: getComputedStyle(knob).fill };
				}));
			}, [SAT_MIN, 1].flatMap((sat) => [SHIFT_MIN, 0, shiftMax(sat)].map((shift) => [sat, shift])));
			const parts = (color) => color.match(/[\d.]+/g).map(Number);
			for (const { at, ink, ground, hand } of colors) {
				const [r, g, b, alpha = 1] = parts(ground);
				assert.ok(alpha < 1, `${at}: opaque, ${ground}`);
				// The box over a hand filling it, the brightest thing it can have behind it: the blur, not counted, only dims that.
				const under = parts(hand).map((v) => v / 255);
				const mixed = [r, g, b].map((v, i) => v * alpha + under[i] * (1 - alpha));
				const ratio = contrast(ink, `color(srgb ${mixed.join(' ')})`);
				assert.ok(ratio >= 4.5, `${at}: ${ratio.toFixed(2)}`);
			}
		}, how));

	test(`${name}: a press on the minute ring sets the minute alone, one on an hour ring the hour alone, in any order`, () =>
		withApp(async ({ page }) => {
			const menu = await open(page);
			const face = await menu.locator('svg.face').boundingBox();
			const spot = (deg, r) => [face.x + face.width * (0.5 + (r / 200) * Math.sin((deg * Math.PI) / 180)), face.y + face.height * (0.5 - (r / 200) * Math.cos((deg * Math.PI) / 180))];
			const [MIN, OUTER, INNER] = [87, 65, 44];
			for (const [deg, ring, to] of [[180, MIN, '15:30'], [42, MIN, '15:07'], [30, INNER, '13:07'], [270, OUTER, '09:07'], [330, MIN, '09:55'], [0, INNER, '00:55']]) {
				await pressAt(page, ...spot(deg, ring));
				await says(page, [`-t ${to}`]);
			}
			assert.equal(await menu.locator('[data-picker-typed]').inputValue(), '00:55');
			// The minute's circle, at its hand's end on its ring.
			const knob = await menu.locator('[data-hand="minutes"]').boundingBox();
			const [x, y] = spot(330, MIN);
			assert.ok(Math.hypot(knob.x + knob.width / 2 - x, knob.y + knob.height / 2 - y) < 1, JSON.stringify(knob));
			if (how === WIDE) {
				// A drag keeps the hand it took, over the hours too.
				await page.mouse.move(...spot(330, MIN));
				await page.mouse.down();
				await page.mouse.move(...spot(90, OUTER), { steps: 3 });
				await page.mouse.up();
				await says(page, ['-t 00:15']);
			}
			await outside(page);
			await closed(page);
			assert.equal((await pills(page)).length, 1);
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

	test(`${name}: the calendar grows the clock into a square of a month’s days, and a day keeps the time chosen; ⇥ goes back to today`, () =>
		withApp(async ({ page }) => {
			await setTime(page, 14, 5);
			const menu = await open(page);
			const [calendar, today] = ['calendar', 'today'].map((n) => menu.locator(`[data-picker-${n}]`));
			assert.ok(await today.isDisabled());
			await press(calendar);
			assert.equal(await menu.getAttribute('data-time-picker'), 'month');
			assert.match(await menu.locator('.case path').getAttribute('d'), /^M0 0H[\d.]+V[\d.]+H0Z$/);
			const days = menu.locator('[data-day]');
			assert.equal(await days.count(), 42);
			assert.deepEqual(await menu.locator('[data-day].today').evaluateAll((all) => all.map((d) => [d.dataset.day, d.ariaPressed])), [[await page.evaluate(() => String(new Date().getDate())), 'true']]);
			const month = menu.locator('[data-month-name]');
			const was = await month.innerText();
			await press(menu.locator('[data-month="-1"]'));
			await until(() => month.innerText(), (t) => t !== was);
			await press(menu.locator('[data-day="15"]:not(.out)'));
			const to = await page.evaluate(() => {
				const d = new Date();
				return new Date(Date.UTC(d.getFullYear(), d.getMonth() - 1, 15)).toISOString().slice(0, 10);
			});
			await says(page, [`-t ${to}T14:05`]);
			await shoot(page, `${name}-month`);
			await press(today);
			await says(page, ['-t 14:05']);
			assert.equal(await month.innerText(), was);
			// Turned away, it comes back to the time's month as the time moves.
			await press(menu.locator('[data-month="1"]'));
			await until(() => month.innerText(), (t) => t !== was);
			await bump(menu, 'time', -1);
			await says(page, ['-t 14:04']);
			assert.equal(await month.innerText(), was);
			await press(calendar);
			await menu.locator('svg.face').waitFor();
			// With no time chosen, a day is the whole of it.
			await press(menu.locator(NOW));
			await press(calendar);
			await press(menu.locator('[data-month="-1"]'));
			await press(menu.locator('[data-day="15"]:not(.out)'));
			await says(page, [`-d ${to}`]);
			await press(today);
			await says(page, ['-D']);
		}, how));

	test(`${name}: ⌶ makes the time the whole of its day, and gives it back, its length too`, () =>
		withApp(async ({ page }) => {
			const menu = await open(page);
			const allday = menu.locator('[data-picker-allday]');
			await press(allday);
			await says(page, ['-D']);
			assert.equal(await allday.getAttribute('aria-pressed'), 'true');
			await press(allday);
			await says(page, []);
			await setTime(page, 14, 5);
			await bump(menu, 'dur', -5);
			await press(allday);
			await says(page, ['-D']);
			await bump(menu, 'date', -1);
			await says(page, ['-y']);
			await press(allday);
			await says(page, [`-t ${await iso(page, 1)}T14:05`, '5m']);
		}, how));

	test(`${name}: a relative time is the time it stood for once its date moves`, () =>
		withApp(async ({ page }) => {
			const menu = await open(page);
			for (let i = 0; i < 4; i++) await bump(menu, 'time', -5);
			await says(page, ['-t -20m']);
			await bump(menu, 'date', -1);
			await says(page, [`-t ${await iso(page, 1)}T14:40`]);
		}, how));
}

test('each button of the clock’s base fills the line or shows, single-outlined, and runs nothing', () =>
	withApp(async ({ page }) => {
		await setTime(page, 14, 5);
		await page.locator(TIME).tap();
		const menu = page.locator(MENU);
		await menu.locator('[data-bump="dur:-5"]').tap();
		await menu.locator(FLIP).waitFor();
		const last = await page.evaluate(() => JSON.stringify(window.datum.bar.last()));
		const kinds = await menu.locator('.base button').evaluateAll((all) => all.map((b) => [b.dataset.act, getComputedStyle(b).borderTopStyle]));
		assert.equal(kinds.length, 16);
		assert.deepEqual(kinds.filter(([act, line]) => !['fill', 'show'].includes(act) || line !== 'solid'), []);
		for (const b of ['[data-picker-calendar]', '[data-picker-allday]', '[data-bump="date:-1"]', '[data-picker-today]', '[data-picker-allday]', NOW]) await menu.locator(b).tap();
		await says(page, []);
		assert.equal(await page.evaluate(() => JSON.stringify(window.datum.bar.last())), last);
	}, PHONE));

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
			await risen(page);
			// 1h20m long, with ⇄ in the clock: the time has not moved and the dur is on the screen.
			assert.deepEqual(await pills(page), ['-t 14:05', '1h20m']);
			assert.deepEqual(await page.locator(TIME).boundingBox(), plain);
			const dur = await page.locator(DUR).boundingBox();
			const line = [plain, dur, { x: width }];
			assert.ok(line.slice(1).every((b, i) => line[i].x + line[i].width <= b.x), JSON.stringify(line));
			const box = await menu.boundingBox();
			assert.ok(box.x >= 0 && box.y >= 0 && box.x + box.width <= width, JSON.stringify(box));
			const cut = await menu.evaluate((el) => [...el.querySelectorAll('button, input')].filter((b) => b.scrollWidth > b.clientWidth + 1).map((b) => b.textContent));
			assert.deepEqual(cut, []);
			// Round and all one size, none on another; each section's in an M; now is a little bigger, and ⇄ is no round.
			const rounds = await menu.locator('.base button:not([data-flip-button])').evaluateAll((all) =>
				all.map((b) => {
					const { x, y, width, height } = b.getBoundingClientRect();
					return { x: x + width / 2, y: y + height / 2, width, height, radius: getComputedStyle(b).borderRadius };
				})
			);
			assert.equal(rounds.length, 15);
			const size = rounds[0].width;
			assert.ok(rounds.every((b, i) => b.radius === '50%' && Math.abs(b.width - size - (i === 7 ? 3 : 0)) < 0.5 && Math.abs(b.height - b.width) < 0.5), JSON.stringify(rounds));
			assert.ok(rounds.every((a, i) => rounds.slice(i + 1).every((b) => Math.hypot(a.x - b.x, a.y - b.y) >= (a.width + b.width) / 2)), JSON.stringify(rounds));
			const flip = await menu.locator(FLIP).boundingBox();
			const [fx, fy] = [flip.x + flip.width / 2, flip.y + flip.height / 2];
			assert.ok(rounds.every((b) => Math.hypot(Math.max(0, Math.abs(b.x - fx) - flip.width / 2), Math.max(0, Math.abs(b.y - fy) - flip.height / 2)) >= b.width / 2), JSON.stringify([flip, rounds]));
			const low = rounds[0].y;
			assert.deepEqual(rounds.map((b) => (low - b.y > size / 2 ? 'raised' : Math.abs(low - b.y) < 1 ? 'low' : b.y)), [...Array(3).fill(['low', 'raised', 'low', 'raised', 'low']).flat()]);
			// «last» and «at» are what is under a finger in the sweeps, beside the face's foot and out to the base's corners.
			const dial = await menu.locator('.dial').boundingBox();
			const foot = dial.y + dial.height - 6;
			const hit = (x, y) => page.evaluate(([x, y]) => Object.keys(document.elementFromPoint(x, y)?.closest('button')?.dataset ?? {})[0], [x, y]);
			for (const [name, xs] of [['pickerLast', [box.x + 10, dial.x + dial.width * 0.25]], ['pickerAt', [box.x + box.width - 10, dial.x + dial.width * 0.75]]])
				for (const x of xs) assert.equal(await hit(x, foot), name, `at ${x}, ${foot}`);
			// Beside the face over 8 and 4 is outside.
			for (const x of [dial.x - 12, dial.x + dial.width + 12]) assert.equal(await page.evaluate(([x, y]) => document.elementFromPoint(x, y).matches('.backdrop'), [x, dial.y + dial.height / 2]), true);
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

test('it slides up out of the time control and back, and with reduced motion it does not', async () => {
	/** The ms of each slide under way. */
	const slides = (page) => page.locator(MENU).evaluate((el) => el.getAnimations().map((a) => a.effect.getTiming().duration));
	await withApp(async ({ page }) => {
		await page.locator(TIME).tap();
		await until(() => slides(page), (ms) => ms.includes(180));
		await risen(page);
		await page.locator(TIME).tap();
		await closed(page);
	}, { ...PHONE, holdTimers: false });
	await withApp(async ({ page }) => {
		await page.locator(TIME).tap();
		await page.locator(MENU).waitFor();
		assert.deepEqual(await slides(page), []);
		await page.locator(TIME).tap();
		await closed(page);
	}, { ...PHONE, reducedMotion: 'reduce' });
});
