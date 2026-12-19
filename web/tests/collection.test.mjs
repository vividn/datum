// The collect tab is «collection», the widget «collect» (da-jzica). vividn,
// 2026-11-03: «let's name the layout collection, and the widget collect».
// The layout's name stays `collect`, its identity, as the widget kind stayed
// `widgetbar` (da-w6437): what it is CALLED is `layoutTitle` (defaults.ts),
// so nothing saved or open migrates, and a layout saved under another name
// is called that. On the root bar it is a destination since da_ny50xf4t, whose
// word is «Collect», as More's menu calls it too (da_fm0azkyp).

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { ON_COLLECT, startApp, stopApp, withApp } from './support/app.mjs';
import { DESKTOP, titles } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

/** The root bar's tab labels, in order, the modified dot stripped. */
const rootTabs = (page) =>
	page.locator('.root-bar [role="tab"]').evaluateAll((all) => all.map((b) => b.textContent.replace('•', '').trim()));

/** The layouts the root tabs hold: their identities. */
const rootIds = (page) =>
	page.evaluate(() => window.datum.shell.rootTabs(window.datum.layout.current()).map((t) => t.layout));

/** What More's menu lists (da_fm0azkyp): each row's name. */
async function listed(page) {
	await page.locator('nav.root-bar button.swap').click();
	const items = page.locator('[role="menu"] [role="menuitem"]');
	await items.filter({ hasText: 'New layout' }).waitFor();
	const all = (await items.allInnerTexts()).map((t) => t.replace('+', '').trim());
	await page.keyboard.press('Escape');
	return all;
}

/** Open More and pick the row `name`. */
async function pick(page, name) {
	await page.locator('nav.root-bar button.swap').click();
	await page.getByRole('menuitem', { name, exact: true }).click();
	await page.locator('[role="menu"]').waitFor({ state: 'detached' });
}

test('a first visit’s third tab reads «Collect», holding the layout `collect` and its collect widget', async () => {
	await withApp(async ({ page }) => {
		// `ON_COLLECT` is a device from before `analyze` (da_xz5pu22k): its fourth tab is `dayview`, no longer a
		// destination, so it reads its own name and holds the day strip.
		await until(() => rootTabs(page), (t) => t.join() === 'Home,Fields,Collect,dayview');
		assert.deepEqual(await rootIds(page), ['welcome', 'fieldlist', 'collect', 'dayview']);
		assert.ok((await titles(page)).includes('collect'), 'the widget is still titled collect');
	}, { ...DESKTOP, home: ON_COLLECT, desk: null });
});

test('More lists the layout as «Collect», opening its own; the widget is not listed', async () => {
	await withApp(async ({ page }) => {
		// `collect` on a desktop is `main`'s tree (defaults.ts), here the suite's pinned one.
		const main = await titles(page);
		const rows = await listed(page);
		assert.ok(rows.includes('Collect') && !rows.includes('collect') && !rows.includes('collection'), `rows: ${rows}`);

		await pick(page, 'Collect');
		await until(() => rootIds(page), (ids) => ids.includes('collect'));
		assert.deepEqual(await rootTabs(page), ['main', 'Collect']);
		assert.deepEqual(await titles(page), main);
		// On the bar, it is listed no more.
		assert.ok(!(await listed(page)).includes('Collect'));
	}, DESKTOP);
});

test('a saved `collect` from before opens as it was saved, reading «Collect»; one saved as another name keeps it', async () => {
	await withApp(async (app) => {
		const { page } = app;
		const mine = { version: 1, name: 'collect', root: { id: 'c', tabs: [{ id: 'c-tab', content: { id: 'c-w', kind: 'nowview', settings: {} } }], active: 0, bar: { edge: 'top', align: 'start' } } };
		await page.evaluate((l) => window.datum.layouts.saveLayout(l), mine);
		await app.reload();
		await until(() => rootTabs(page), (t) => t.join() === 'main,Collect');
		await page.evaluate(() => window.datum.shell.activate(1));
		await until(() => titles(page), (t) => t.join() === 'nowview');

		const id = await page.evaluate(() => window.datum.shell.rootTabs(window.datum.layout.current())[1].id);
		await page.evaluate((id) => window.datum.shell.saveAs(id, 'my log'), id);
		await until(() => rootTabs(page), (t) => t.join() === 'main,my log');
	}, { ...DESKTOP, home: { names: ['main', 'collect'], active: 0 } });
});
