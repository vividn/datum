// THE OPEN ROOT TAB'S MENU IN NORMAL MODE (da-bfqw4, da_xn5ocdjl). vividn, 2026-12-14: «on the tab
// buttons remove "choose another" / "modify" -> "modify layout" / remove "reorder" / actually remove
// everything except for "modify layout" and "close"». The rest is modify mode's toolbar.

import test, { after, before, describe } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { DESKTOP, PHONE, chooseRoot, enterLayoutMode, inLayoutMode, manageRoot, menuLines, modifyBar, rootMenuButton, rootSettled } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const SIZES = [
	['a phone', PHONE],
	['a desktop', DESKTOP]
];

/** The open tab's menu, its lines read once the bar is at rest, and closed again. */
async function lines(page) {
	await rootSettled(page);
	await rootMenuButton(page).click();
	const all = await menuLines(page);
	await page.keyboard.press('Escape');
	await page.locator('[role="menu"]').waitFor({ state: 'detached' });
	return all;
}

/** The layouts of the root tabs, in order: a destination's word is not its name (da_ny50xf4t). */
const tabs = (page) => page.locator('.root-bar [role="tab"]').evaluateAll((all) => all.map((t) => t.dataset.layout));

for (const [name, size] of SIZES) {
	describe(name, () => {
		test('the menu is Modify layout and Choose layout, modified or not (da_i6mpb36b)', async () => {
			await withApp(async ({ page, errors }) => {
				assert.deepEqual(await lines(page), ['Modify layout', 'Choose layout']);
				await manageRoot(page, 'split: a new pane to the left');
				await page.evaluate(() => window.datum.mode.accept());
				await page.locator('.frame[data-layout-mode]').waitFor({ state: 'detached' });
				assert.deepEqual(await lines(page), ['Modify layout', 'Choose layout']);
				assert.deepEqual(errors, []);
			}, size);
		});

		test('Modify layout enters modify mode, as a long press does', async () => {
			await withApp(async ({ page }) => {
				assert.equal(await inLayoutMode(page), false);
				await chooseRoot(page, 'Modify layout');
				await page.locator('.frame[data-layout-mode]').waitFor();
			}, size);
		});

		test('three presses of modify mode’s → move the tab three places, the menu open and still throughout', async () => {
			await withApp(
				async ({ page, errors }) => {
					await rootSettled(page);
					await enterLayoutMode(page);
					await modifyBar(page).getByRole('button', { name: 'layout settings' }).click();
					const menu = page.locator('[role="menu"]');
					const right = menu.getByRole('menuitem', { name: 'move this tab right', exact: true });
					assert.equal(await menu.getByRole('menuitem', { name: 'move this tab left', exact: true }).isDisabled(), true);
					const at = await menu.boundingBox();
					const orders = [];
					for (let i = 0; i < 3; i++) {
						await right.click();
						orders.push(await until(() => tabs(page), (t) => t.indexOf('main') === i + 1));
						assert.equal(await menu.count(), 1, `the menu closed after press ${i + 1}`);
						assert.deepEqual(await menu.boundingBox(), at, `the menu moved after press ${i + 1}`);
					}
					assert.deepEqual(orders, [
						['cli', 'main', 'tail', 'stats'],
						['cli', 'tail', 'main', 'stats'],
						['cli', 'tail', 'stats', 'main']
					]);
					// At the end, → has nowhere to go, and the tab in front is still `main`.
					assert.equal(await right.isDisabled(), true);
					assert.equal(await page.locator('.root-bar [role="tab"][aria-selected="true"]').innerText(), 'main');
					await page.keyboard.press('Escape');
					assert.deepEqual(errors, []);
				},
				{ ...size, home: { names: ['main', 'cli', 'tail', 'stats'], active: 0 } }
			);
		});
	});
}
