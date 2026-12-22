// The way back (da-iw3j8). vividn, 2026-12-06: «we need better back functionality in the app. right now back
// only switches between dbs. The history stack should be more gracefully managed, like switching between tabs,
// closing modals (though there it should just pop on and off the stack)».
//
// So a root tab switched to is a history entry, and so is a modal while it is open: a back closes it, and
// closing it any other way takes its entry with it. Each walk ends with one more back leaving the app, so an
// entry left behind, a dead one a back would land on, fails it.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { DESKTOP, PHONE } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const shown = (page) =>
	page.locator('.root-bar [role="tab"][aria-selected="true"]').evaluate((b) => b.textContent.replace('•', '').trim());

/** The open list `names`, the first in front: the app's, not the blank page the last back leaves for. */
const opened = (...names) => ({
	prepare: (context) =>
		context.addInitScript(
			(json) => location.protocol !== 'about:' && localStorage.setItem('datum.layout.root.v1', json),
			JSON.stringify({ names, active: 0 })
		)
});

/** Tap the root tab `name`, and see it in front. */
async function tap(page, name) {
	const tabs = page.locator('.root-bar [role="tab"]');
	const names = await tabs.evaluateAll((all) => all.map((b) => b.textContent.replace('•', '').trim()));
	await tabs.nth(names.indexOf(name)).click();
	await until(() => shown(page), (t) => t === name);
}

/** The app's own backs landed (da-z4pd8): a closed modal's, still to come, would race a test's next navigation. */
const settled = (page) => page.evaluate(() => window.datum.history.settled());

/** Back, and see `name` in front. */
async function back(page, name) {
	await page.goBack();
	await until(() => shown(page), (t) => t === name);
}

/** The `new database` dialog, the logo's menu's. */
async function ask(page) {
	await page.locator('.root-bar .brand').click();
	await page.locator('.root-bar .more:not([inert])').click();
	await page.locator('[role="menu"][aria-label="databases"] button', { hasText: 'new database' }).click();
	const dialog = page.locator('dialog.ask[open]');
	await dialog.waitFor();
	return dialog;
}

/** The last back leaves the app: no entry was left behind. */
async function leaves(page) {
	await page.goBack();
	assert.equal(page.url(), 'about:blank');
}

test('tab A, then tab B, then back is A', async () => {
	await withApp(
		async ({ page, errors }) => {
			await until(() => shown(page), (t) => t === 'main');
			await tap(page, 'tail');
			await back(page, 'main');
			await leaves(page);
			assert.deepEqual(errors, []);
		},
		{ ...PHONE, ...opened('main', 'tail') }
	);
});

test('a modal opened, back closes it and stays on the tab', async () => {
	await withApp(
		async ({ page, errors }) => {
			await tap(page, 'tail');
			const url = page.url();
			const dialog = await ask(page);
			await page.goBack();
			await dialog.waitFor({ state: 'detached' });
			assert.equal(await shown(page), 'tail');
			assert.equal(page.url(), url, 'the back left the database');
			await back(page, 'main');
			await leaves(page);
			assert.deepEqual(errors, []);
		},
		{ ...PHONE, ...opened('main', 'tail') }
	);
});

for (const [how, open, close] of [
	['Escape', ask, (page) => page.keyboard.press('Escape')],
	[
		'its ×',
		async (page) => {
			await page.evaluate(() => window.datum.shell.openPlace('sync'));
			const sheet = page.locator('dialog.sheet[open][data-place="sync"]');
			await sheet.locator('.sync header').waitFor();
			return sheet;
		},
		(page) => page.locator('dialog.sheet[open] .sheet-head .close').click()
	]
])
	test(`a modal closed by ${how} takes its entry: back goes to the tab before`, async () => {
		await withApp(
			async ({ page, errors }) => {
				await tap(page, 'tail');
				const dialog = await open(page);
				await close(page);
				await dialog.waitFor({ state: 'detached' });
				await settled(page);
				await back(page, 'main');
				await leaves(page);
				assert.deepEqual(errors, []);
			},
			{ ...DESKTOP, ...opened('main', 'tail') }
		);
	});

// vremya on #2400: every change waits for the back before it, a database's load among them, so a back the
// browser never answers must not strand them.
test('a back the browser never answers holds nothing up: a database switch after a dialog still loads', async () => {
	await withApp(
		async ({ page, errors }) => {
			await page.evaluate(() => (history.back = () => {}));
			const dialog = await ask(page);
			await dialog.locator('input').fill('elsewhere');
			await dialog.locator('input').press('Enter');
			await page.waitForURL(/[?&]db=elsewhere\b/);
			assert.deepEqual(errors, []);
		},
		{ ...PHONE, ...opened('main', 'tail') }
	);
});

// da_ui2o5pfc, vividn on his phone: «selecting a field in fields, and then using the back button doesn't really
// go back, because the field pill isn't cleared». A field picked is a step: back takes its page and its pill
// together, and forward brings both again.
test('a field picked in Fields, back is the list with no field pill, forward the page and its pill again', async () => {
	await withApp(
		async (app) => {
			const { page, errors } = app;
			await app.run(['moment', 'coffee', '-y', '-t', '09:00']);
			await app.redraw();
			const W = '.host[data-widget="fieldlist"]';
			const pill = () => page.locator('.prompt-bar .pill.field').count();
			const tab = await shown(page);
			await page.locator(`${W} button.row[data-field="coffee"]`).click();
			await page.locator(`${W} [data-field-page="coffee"]`).waitFor();
			await until(pill, (n) => n === 1);
			await settled(page);

			await page.goBack();
			await page.locator(`${W} button.row[data-field="coffee"]`).waitFor();
			await until(pill, (n) => n === 0);
			assert.equal(await shown(page), tab);

			await page.goForward();
			await page.locator(`${W} [data-field-page="coffee"]`).waitFor();
			await until(pill, (n) => n === 1);

			// The page's own back is the same step.
			await page.locator(`${W} [data-field-page] .back`).click();
			await page.locator(`${W} button.row[data-field="coffee"]`).waitFor();
			await until(pill, (n) => n === 0);
			await settled(page);
			await leaves(page);
			assert.deepEqual(errors, []);
		},
		{ ...PHONE, ...opened('fieldlist') }
	);
});
