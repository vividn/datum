// The first field's tour (da-ii8lo). vividn, 2026-10-15: «after saving their
// first field, let's automatically change tabs to the collect tab and pulse
// the field button that was created. Then pulse the nowview … Finally pulse
// the dayview».
//
// So, on a phone and on a desktop, from a first visit's tabs with setup in
// front: the first time collect comes to the front after the first field is
// made (making it lands on its page, da_pv312ken), it rings the field's button, the nowview and the dayview in that order, each with its sentence;
// a second field shows none of it. Where a collect widget is on the
// page already, the tour stays there.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { ON_COLLECT, startApp, stopApp, withApp } from './support/app.mjs';
import { chooseKind, leaveField, nameField, openField } from './support/field.mjs';
import { pickOption, rootTab } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const ON_SETUP = { ...ON_COLLECT, active: ON_COLLECT.names.indexOf('fieldlist') };
const FRESH = { home: ON_SETUP, desk: null, tour: true };
const PHONE = { ...FRESH, viewport: { width: 390, height: 844 }, device: { isMobile: true, hasTouch: true } };
const DESKTOP = { ...FRESH, viewport: { width: 1280, height: 900 }, reducedMotion: 'reduce' };

/** The root tab in front, by the layout it holds. */
const front = (page) =>
	page.evaluate(() => {
		const { tabs, active } = window.datum.layout.current().root;
		return tabs[active].layout;
	});

/** The sentence on screen (checked for what it names, never word for word), and whether the ring stands round the drawn element `selector` names. */
const stop = (page, selector) =>
	page.evaluate((selector) => {
		const ring = document.querySelector('.tour .ring')?.getBoundingClientRect();
		const el = [...document.querySelectorAll(selector)].map((e) => e.getBoundingClientRect()).find((r) => r.width > 0);
		const round = !!ring && !!el && [ring.left - el.left, ring.top - el.top, el.right - ring.right, el.bottom - ring.bottom].every((d) => Math.abs(d + 4) < 1);
		return { say: document.querySelector('.tour .say p')?.textContent ?? null, round };
	}, selector);

/** Make a new field in the fields widget: its name, its kind. */
async function make(page, field, verb) {
	await nameField(page, field);
	await chooseKind(page, verb);
}

describe('the first field\'s tour', () => {
	for (const [what, options, field, verb, pulse] of [
		['a phone', PHONE, 'coffee', 'occur', true],
		['a desktop', DESKTOP, 'sleep', 'start', false]
	])
		test(`${what}: the first field, and collect opened, tours it open there, the nowview and any dayview there; the second's shows nothing`, async () => {
			await withApp(async (app) => {
				const { page } = app;
				// Fields in front: its «+ new field» opens the form in the list's place (da_zv4oi7r4).
				await page.locator('.host[data-widget="fieldlist"] button.track').click();
				await make(page, field, verb);
				// On its page, no tour yet: it waits for collect.
				assert.equal(await page.locator('.tour').count(), 0);
				await rootTab(page, 'collect').click();

				// 1. Collect in front, open on the field, as its pill is on: the pill ringed.
				const button = `[data-widget="widgetbar"] [data-open-field="${field}"]`;
				await until(() => stop(page, button), (s) => s.round && !!s.say?.includes(field));
				assert.equal(await front(page), 'collect');
				// A pulse, or a still ring where motion is reduced.
				const animation = await page.locator('.tour .ring').evaluate((el) => getComputedStyle(el, '::after').animationName);
				assert.equal(animation.includes('pulse'), pulse, animation);

				// 2. A tap on the ringed pill itself: the nowview, and nothing logged.
				const rows = async () => JSON.parse((await app.run(['tail', field, '--json'])).stdout).rows;
				const saved = await rows();
				const at = await page.locator(button).evaluate((el) => {
					const r = el.getBoundingClientRect();
					return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
				});
				await page.mouse.click(at.x, at.y);
				await until(() => stop(page, '[data-widget="nowview"] > section'), (s) => s.round && !!s.say);
				await app.idle();
				assert.deepEqual(await rows(), saved);

				// 3. «next»: the dayview, where collect draws one (a phone's has
				// its own tab, da-uzi5x), and «done» or Escape ends it.
				if (!pulse) {
					await page.locator('.tour button.next').click();
					await until(() => stop(page, '[data-widget="daystrip"] > section'), (s) => s.round && !!s.say);
				}
				assert.equal((await page.locator('.tour button.next').innerText()).trim(), 'done');
				if (pulse) await page.locator('.tour button.next').click();
				else await page.keyboard.press('Escape');
				await page.locator('.tour').waitFor({ state: 'detached' });
				assert.equal(await front(page), 'collect', 'Escape did more than end the tour');

				// A second field: saved, and no tour.
				await openField(page);
				await make(page, 'tea', 'occur');
				await rootTab(page, 'collect').click();
				await until(() => front(page), (name) => name === 'collect');
				await app.idle();
				assert.equal(await page.locator('.tour').count(), 0);
				assert.deepEqual(app.errors, []);
			}, options);
		});

	// The button's stop says what a tap does as the press decides it, by the
	// widget's `clicks` (da-x0xpp): in 1-click, the default, a tap logs a
	// moment; in 2-click it opens it. Checked for the act it names, and then
	// that the tap after the tour does that act.
	for (const [clicks, choice, says, does] of [
		['1-click', null, /\blogs\b/, 'logs'],
		['2-click', 'opens and chooses, 2-click', /\bopens\b/, 'opens']
	])
		test(`${clicks}: the moment's stop says a tap ${does} it, and a tap after the tour ${does} it`, async () => {
			await withApp(async (app) => {
				const { page } = app;
				if (choice) await pickOption(page, 'bar', 'a tap', choice);
				await openField(page);
				await make(page, 'coffee', 'occur');
				// Collect on its list, no field open.
				await page.evaluate(() => window.datum.bar.setPills([]));
				await leaveField(page);
				const button = '[data-widget="widgetbar"] button[data-field="coffee"]';
				const { say } = await until(() => stop(page, button), (s) => s.round && !!s.say?.includes('coffee'));
				assert.match(say, says);
				assert.doesNotMatch(say, does === 'logs' ? /\bopens\b/ : /\blogs\b/);
				await page.keyboard.press('Escape');
				await page.locator('.tour').waitFor({ state: 'detached' });

				const rows = async () => JSON.parse((await app.run(['tail', 'coffee', '--json'])).stdout).rows.length;
				const saved = await rows();
				await app.clock.forward(60_000);
				await page.locator(button).click();
				if (does === 'opens') await page.locator('[data-widget="widgetbar"] [data-open-field="coffee"]').waitFor();
				else await until(rows, (n) => n === saved + 1);
				await app.idle();
				assert.equal(await rows(), saved + (does === 'logs' ? 1 : 0));
				assert.deepEqual(app.errors, []);
			}, { viewport: { width: 1280, height: 900 }, tour: true });
		});

	test('the first field undone before its tour: collect in front has none, and none is owed', async () => {
		await withApp(async (app) => {
			const { page } = app;
			await page.locator('.host[data-widget="fieldlist"] button.track').click();
			await make(page, 'coffee', 'occur');
			assert.equal((await app.run(['undo'])).code, 0);
			await app.redraw();
			await rootTab(page, 'collect').click();
			await until(() => page.evaluate(() => sessionStorage.getItem('datum.tour.first')), (owed) => owed === null);
			assert.equal(await page.locator('.tour').count(), 0);
			assert.deepEqual(app.errors, []);
		}, PHONE);
	});

	test('a fields widget on the page already: the tour waits for the place to shut, and stays on that page', async () => {
		await withApp(async (app) => {
			const { page } = app;
			await openField(page);
			await make(page, 'coffee', 'occur');
			assert.equal(await page.locator('.tour').count(), 0, 'the tour stood over the place');
			await leaveField(page);
			await until(() => stop(page, '[data-widget="widgetbar"] [data-open-field="coffee"]'), (s) => s.round && !!s.say?.includes('coffee'));
			assert.equal(await front(page), 'main');
			assert.equal(await page.locator('dialog[data-place="fieldlist"]').count(), 0);
			await page.keyboard.press('Escape');
			await page.locator('.tour').waitFor({ state: 'detached' });
			assert.deepEqual(app.errors, []);
		}, { viewport: { width: 1280, height: 900 }, tour: true });
	});
});
