// The Fields tab's open page is the field pill (da_69ufnlrt). vividn, 2026-12-17: «selecting a field in the fields
// widget should 1-1 correspond with the field pill … if I click on caffeine in fields, navigate to a different tab and
// dismiss the pill and then go back to the fields tab, it still is on the caffeine page. Worse, if I select another
// field in the collect widget, like environment for example, and then go back to the fields tab, I'm still on the
// caffeine page with it's actions, but the tail widget still shows environment».

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { beforeField } from './support/bar.mjs';
import { PHONE } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const W = '.host[data-widget="fieldlist"]';
const COLLECT = '.host[data-widget="widgetbar"]';
const opened = { home: { names: ['fieldlist', 'collect'], active: 0 } };

/** Bring the root tab `name` to the front. */
const tap = (page, name) => page.evaluate((n) => window.datum.shell.open(n), name);

/** caffeine and environment logged, caffeine's page open on Fields, then Collect in front. */
async function onCaffeine(app) {
	const { page } = app;
	await app.run(['moment', 'caffeine', '-y', '-t', '09:00']);
	await app.run(['switch', 'environment', 'outside', '-y', '-t', '10:00']);
	await app.redraw();
	await page.locator(`${W} button.row[data-field="caffeine"]`).click();
	await page.locator(`${W} [data-field-page="caffeine"]`).waitFor();
	await tap(page, 'collect');
}

test('the pill taken away on another tab, Fields is its list again', async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			await onCaffeine(app);
			await page.locator('.prompt-bar .pill.field button.remove').click();
			await tap(page, 'fieldlist');
			await page.locator(`${W} button.row[data-field="caffeine"]`).waitFor();
			assert.equal(await page.locator(`${W} [data-field-page]`).count(), 0);
			assert.deepEqual(app.errors, []);
		},
		{ ...PHONE, ...opened }
	);
});

test('another field chosen in Collect, Fields is its page, its tail that field', async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			await onCaffeine(app);
			// Collect is open on caffeine, its pill's field: its Back, then a hold on environment.
			await page.locator(`${COLLECT} [data-open-field="caffeine"]`).waitFor();
			await page.locator('.prompt-bar input').first().focus();
			await page.keyboard.press('Escape');
			await page.locator('.prompt-bar .pill.field').waitFor({ state: 'detached' });
			await page.locator(`${COLLECT} button[data-field="environment"]`).click({ button: 'right' });
			await until(() => page.locator('.prompt-bar .pill.field .label').innerText(), (t) => t === 'environment');
			await tap(page, 'fieldlist');
			await page.locator(`${W} [data-field-page="environment"]`).waitFor();
			const rows = page.locator(`${W} [data-field-page] tbody tr[data-hid]`);
			const text = await until(() => rows.allInnerTexts(), (all) => all.length > 0);
			assert.ok(text.every((t) => t.includes('environment')), text.join('\n'));
			assert.deepEqual(app.errors, []);
		},
		{ ...PHONE, ...opened }
	);
});

// da_pku64t76: a rename or a spec delete moves the pill, or takes it, as part of its own success, not a listing's.
test('the field renamed, its pill and Fields follow to the new name; its spec deleted, the pill goes and Fields is its list', async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			await app.run(['moment', 'caffeine', '-y', '-t', '09:00']);
			await app.redraw();
			await page.locator(`${W} button.row[data-field="caffeine"]`).click();
			await page.locator(`${W} [data-field-page="caffeine"]`).waitFor();
			const pill = () => page.locator('.prompt-bar .pill.field .label').innerText();
			// Typed at the bar, done once its receipt names the line (no CLI widget here for `submit`'s echo).
			const type = async (line) => {
				await beforeField(page);
				await page.locator('.prompt-bar input').fill(line);
				await page.locator('.prompt-bar input').press('Enter');
				await page.waitForFunction((l) => window.datum.bar.last()?.line === l, line);
			};

			// Typed on Collect, whose tab has the input bar.
			await tap(page, 'collect');
			await type('rename caffeine coffee');
			assert.equal(await pill(), 'coffee');
			await tap(page, 'fieldlist');
			await page.locator(`${W} [data-field-page="coffee"]`).waitFor();

			await tap(page, 'collect');
			const typed = type('setup coffee --delete');
			await page.locator('dialog.confirm').getByRole('button', { name: 'delete', exact: true }).click();
			await typed;
			await page.locator('.prompt-bar .pill.field').waitFor({ state: 'detached' });
			await tap(page, 'fieldlist');
			await page.locator(`${W} button.row[data-field="coffee"]`).waitFor();
			assert.equal(await page.locator(`${W} [data-field-page]`).count(), 0);
			assert.deepEqual(app.errors, []);
		},
		{ ...PHONE, ...opened }
	);
});
