// Each page of a field has its own versions (da_4v2q53wd): of the one spec's history, what touched a key the page
// shows, a revert there writing back its keys alone. vividn, 2026-12-22: «each page can have it's own versioning
// system that let's you explore how it has changed reliably», and «maybe we put a warning in the version explorer
// that a given change "also changes appearance" for example».

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { sharedApp, startApp, stopApp } from './support/app.mjs';
import { BASICS, FIELD_FORM, W, openField, specOf } from './support/field.mjs';
import { PHONE } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const shared = sharedApp({ ...PHONE, viewport: { width: 375, height: 667 }, resize: true, home: 'fieldlist' });

const TAB = { basics: 'square', appearance: 'basics', data: 'data', aliases: 'aliases' };
const versions = (page, on) => page.locator(`${W} [data-versions="${on}"]`);
const row = (page, on, n) => versions(page, on).locator(`li[data-version="${n}"]`);

/** Open tea's page `on` and its versions, and wait for the newest to be `newest`. */
async function explore(page, on, newest) {
	await openField(page, 'tea', TAB[on]);
	await versions(page, on).locator('.head button').first().click();
	await row(page, on, newest).waitFor();
}
/** The versions listed, each its number and what it says it also changes. */
const listed = (page, on) =>
	versions(page, on)
		.locator('li[data-version]')
		.evaluateAll((all) => all.map((li) => `${li.dataset.version} ${li.querySelector('[data-also]')?.textContent ?? ''}`.trim()));
async function revert(page, on, n) {
	await row(page, on, n).locator('.line').click();
	await row(page, on, n).locator('[data-revert]').click();
}
/** Every `setup tea …` that has run since: a phone's folded bar has no echo to read. */
async function spied(app) {
	const seen = await app.spyOnRunner();
	return async () => (await seen()).filter((a) => a[0] === 'setup' && a.length > 2 && a[2] !== '--json').map((a) => a.join(' '));
}
async function tea(app, ...setups) {
	await app.run(['setup', 'tea', '--kind', 'moment', '--track']);
	for (const flags of setups) await app.run(['setup', 'tea', ...flags]);
	await app.redraw();
}

test("the app's edit is in its own page's versions alone; a CLI one that set two pages' keys is in both, each naming the other", () =>
	shared.solo(async (app) => {
		const { page } = app;
		await tea(app, ['--description', 'hot', '--hide'], ['--color', '#ff0000', '-k', 'cups']);
		await openField(page, 'tea', 'basics');
		await page.locator(`${FIELD_FORM} button.eye`).click();
		await page.locator(`${W} [data-back-to-page]`).click();
		await until(async () => 'render' in (await specOf(app, 'tea')), (hidden) => !hidden);

		await explore(page, 'appearance', 4);
		assert.deepEqual(await listed(page, 'appearance'), ['4', '3 also changes data', '2 also changes basics', '1 also changes basics']);
		assert.match(await row(page, 'appearance', 4).innerText(), /setup tea --draw/);
		await explore(page, 'basics', 3);
		assert.deepEqual(await listed(page, 'basics'), ['3 also changes data', '2 also changes appearance', '1']);
		await explore(page, 'data', 3);
		assert.deepEqual(await listed(page, 'data'), ['3 also changes basics, appearance', '1 also changes basics']);
		await explore(page, 'aliases', 1);
		assert.deepEqual(await listed(page, 'aliases'), ['1 also changes basics']);

		await row(page, 'aliases', 1).locator('.line').click();
		await explore(page, 'appearance', 4);
		await row(page, 'appearance', 3).locator('.line').click();
		assert.match((await row(page, 'appearance', 3).locator('dl').innerText()).replace(/\s+/g, ' '), /color #ff0000 render false/);
		assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), 375);
		assert.deepEqual(app.errors, []);
	}));

test("Appearance's revert is one setup of its keys, the description Basics' alone left; one undo takes it back, and redo walks forward", () =>
	shared.solo(async (app) => {
		const { page } = app;
		await tea(app, ['--y', '0.2'], ['--description', 'hot', '--hide'], ['--y', '0.4']);
		await explore(page, 'appearance', 4);
		const setups = await spied(app);
		const redo = versions(page, 'appearance').locator('[data-redo]');
		assert.equal(await redo.isDisabled(), true);

		await revert(page, 'appearance', 2);
		await until(() => redo.isEnabled(), Boolean);
		assert.deepEqual(await setups(), ['setup tea --y 0.2 --draw']);
		let spec = await specOf(app, 'tea');
		assert.deepEqual([spec.y, spec.render, spec.description], [0.2, undefined, 'hot']);
		// The page is drawn from it.
		await page.locator(`${FIELD_FORM} button.eye`, { hasText: 'visible' }).waitFor();

		for (const [ran, more] of [['setup tea --hide', true], ['setup tea --y 0.4', false]]) {
			await redo.click();
			await until(setups, (s) => s.at(-1) === ran);
			await until(() => redo.isEnabled(), (e) => e === more);
		}
		await app.run(['undo']);
		spec = await specOf(app, 'tea');
		assert.deepEqual([spec.y, spec.render, spec.description], [0.2, false, 'hot']);
		assert.deepEqual(app.errors, []);
	}));

test('edits held are dropped by a revert to the newest, and a version of their own before a revert to an older', () =>
	shared.solo(async (app) => {
		const { page } = app;
		await tea(app, ['--description', 'one'], ['--description', 'two', '--hide']);
		const box = page.locator(`${BASICS} input.description`);
		await explore(page, 'basics', 3);
		const setups = await spied(app);
		await box.fill('three');
		await revert(page, 'basics', 3);
		await until(() => box.inputValue(), (v) => v === 'two');
		await box.fill('four');
		await revert(page, 'basics', 2);
		await until(() => box.inputValue(), (v) => v === 'one');
		assert.deepEqual(await setups(), ['setup tea --description four', 'setup tea --description one']);
		assert.equal((await specOf(app, 'tea')).render, false);
		await versions(page, 'basics').locator('[data-redo]').click();
		await until(() => box.inputValue(), (v) => v === 'two');
		assert.deepEqual(app.errors, []);
	}));
