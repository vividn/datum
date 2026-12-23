// The first run, end to end, as a newcomer takes it on a phone (da-gy470): welcome, setup, the tour, and the
// first entry shown. Each piece has its own test (welcome, field, tour, fields-press); this one holds the PATH
// between them, which none of those can fail on: a tab no longer reached, a tour that never lets go, a first
// entry that logs and is not shown. vividn named it a standing priority: «vastly improving user onboarding flow».
//
// Every step is a tap but one: the field's name is typed, as there is no other way to give it one. No words of
// the welcome, setup or the tour are read here (bar.test.mjs drives the typed path).

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { chooseKind, nameField } from './support/field.mjs';
import { rootTab } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

/** A phone that has never been here, the first field's tour still to come. */
const NEVER_HERE = { viewport: { width: 390, height: 844 }, device: { isMobile: true, hasTouch: true }, home: null, tour: true };

/** The root tab in front, by the layout it holds. */
const front = (page) =>
	page.evaluate(() => {
		const { tabs, active } = window.datum.layout.current().root;
		return tabs[active].layout;
	});

test('a never-visited phone: Start tracking, a field named and tracked, the tour tapped through, one tap on moment, and the entry shown', async () => {
	await withApp(async (app) => {
		const { page } = app;
		const rows = async () => JSON.parse((await app.run(['tail', 'water', '--json'])).stdout).rows;

		// 1. Home in front; Start tracking brings setup, at its question.
		await until(() => front(page), (name) => name === 'welcome');
		await page.locator('.host.welcome').getByRole('button', { name: 'Start tracking', exact: true }).tap();
		await until(() => front(page), (name) => name === 'fieldlist');
		await page.locator('.host[data-widget="fieldlist"] h3', { hasText: 'What do you want to track?' }).waitFor();

		// 2. The field named: the one typed step of the flow.
		await nameField(page, 'water');

		// 3. A moment: water is tracked, its page in front, and Collect the way to log it.
		await chooseKind(page, 'occur');
		await until(async () => (await app.run(['setup', 'water', '--json'])).stdout, (s) => s.includes('"verb"'));
		assert.deepEqual(await rows(), [], 'setting a field up logged a row');

		await rootTab(page, 'collect').tap();

		// 4. The tour takes every tap until it ends: its button, until it is gone.
		const tour = page.locator('.tour');
		const said = () => page.evaluate(() => document.querySelector('.tour .say p')?.textContent ?? null);
		await tour.waitFor();
		let stops = 0;
		for (let now = await said(); now !== null; stops++) {
			assert.ok(stops < 10, 'the tour never let go');
			await tour.locator('button.next').tap();
			now = await until(said, (next) => next !== now);
		}
		assert.ok(stops > 0, 'no tour stood after the first field');
		assert.equal(await tour.count(), 0);
		assert.deepEqual(await rows(), [], 'the tour logged something');

		// 5. Collect is open on it, and one tap on «moment» logs it, and the entry is SHOWN: its row in the tail pane on screen.
		await page.locator('[data-actions="water"] [data-action="moment"]:visible').tap();
		const [logged] = await until(rows, (fresh) => fresh.length === 1);
		const row = page.locator(`section.pane[data-title="tail"] tbody tr[data-hid="${logged.hid}"]`);
		await row.waitFor(); // visible, not only in the DOM
		assert.deepEqual(app.errors, []);
	}, NEVER_HERE);
});
