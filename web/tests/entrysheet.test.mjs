// The entry modal (da_0ruluai2): the tail's column opens the entry selected,
// its data readable; Update saves its keys as one update; History lists each
// version with what it changed, and reverts to one.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const PANE = 'section.pane[data-title="tail"]';
const SHEET = 'dialog[data-entry-sheet]';

test('view, one update, and revert to a past version', async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			assert.equal((await app.runLine('moment coffee -y -t 10:00 cups=2 kind=latte')).code, 0);
			await app.reload();
			// Opened on «view» from the tail's side button (da_kxl8p21r).
			const row = page.locator(`${PANE} tbody tr`).first();
			await until(() => row.count(), (n) => n === 1, 30000);
			await row.click();
			await page.locator(`${PANE} .tools [data-command="view"]`).click();

			const sheet = page.locator(SHEET);
			await until(() => sheet.locator('.keys').innerText(), (t) => t.includes('latte'), 30000);

			await sheet.getByRole('tab', { name: 'update' }).click();
			await sheet.locator('input[aria-label="cups value"]').fill('3');
			assert.equal(await sheet.locator('input[aria-label="state"]').count(), 0, 'a moment with no state shows a state box');
			await sheet.getByRole('button', { name: 'take out kind' }).click();
			assert.equal(await sheet.locator('.line').innerText(), `update ${await sheet.getAttribute('data-entry-sheet')} cups=3 kind=`);
			await sheet.getByRole('button', { name: 'save' }).click();
			const data = async () => JSON.parse((await app.run(['get', 'coffee:_::data'])).stdout);
			await until(data, (d) => JSON.stringify(d) === '{"cups":3}');

			// A refused save is said above the form, which keeps its edits: `at` is no data key.
			await sheet.getByRole('button', { name: '+ key' }).click();
			await sheet.locator('input[placeholder="key"]').last().fill('at');
			await sheet.locator('input[aria-label="at value"]').fill('x');
			await sheet.getByRole('button', { name: 'save' }).click();
			await until(() => sheet.locator('.error').count(), (n) => n === 1);
			assert.equal(await sheet.locator('input[aria-label="at value"]').inputValue(), 'x');

			await sheet.getByRole('tab', { name: /history/ }).click();
			await until(() => sheet.locator('.versions > li').count(), (n) => n === 2);
			const v2 = await sheet.locator('[data-version="2"] ul').innerText();
			assert.ok(v2.includes('cups: 2 → 3') && v2.includes('− kind: latte'), v2);
			await sheet.locator('[data-version="1"]').getByRole('button', { name: 'revert to this' }).click();
			await until(data, (d) => JSON.stringify(d) === '{"cups":2,"kind":"latte"}');
			await until(() => sheet.locator('.versions > li').count(), (n) => n === 3);
		},
		{ viewport: { width: 1280, height: 1200 } }
	);
});

test('opening an entry’s sheet leaves `_LAST` where it was', async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			assert.equal((await app.runLine('moment coffee -y -t 10:00 kind=latte')).code, 0);
			assert.equal((await app.runLine('moment tea -y -t 11:00')).code, 0);
			await app.reload();
			const last = async () => (await app.run(['get', '_LAST::hid'])).stdout.trim();
			const was = await last();
			const row = page.locator(`${PANE} tbody tr`, { hasText: 'coffee' });
			await until(() => row.count(), (n) => n === 1, 30000);
			await row.click();
			await page.locator(`${PANE} .tools [data-command="view"]`).click();
			const sheet = page.locator(SHEET);
			await until(() => sheet.locator('.keys').innerText(), (t) => t.includes('latte'), 30000);
			assert.notEqual(await sheet.getAttribute('data-entry-sheet'), was);
			assert.equal(await last(), was);
		},
		{ viewport: { width: 1280, height: 1200 } }
	);
});
