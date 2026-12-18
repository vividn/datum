// The fields list as a popup that chooses a field (da_lib652vs): `pickField` opens it read only, the line
// filters, a tap returns the field and closes it, Escape or a back returns nothing, and no button creates one.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { PHONE } from './support/layout.mjs';

before(startApp);
after(stopApp);

const SHEET = 'dialog[data-field-picker]';

test('pickField: read only, filters, a tap returns the field, Escape and back return nothing', async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			for (const argv of [
				['moment', 'coffee', '-y', '-t', '09:00'],
				['switch', 'mood', 'happy', '-y', '-t', '08:00'],
				['start', 'reading', '-y', '-t', '20:00']
			])
				await app.run(argv);
			await app.redraw();
			const open = () => page.evaluate(() => void (window.__picked = window.datum.pickField()));
			const picked = () => page.evaluate(() => window.__picked);
			const rows = page.locator(`${SHEET} button.row[data-field]`);

			await open();
			await page.locator(`${SHEET} button.row[data-field="reading"]`).waitFor();
			assert.deepEqual(await rows.evaluateAll((all) => all.map((b) => b.dataset.field)), ['coffee', 'mood', 'reading']);
			await page.locator(`${SHEET} input.filter`).fill('slee');
			assert.equal(await rows.count(), 0);
			assert.equal(await page.locator(`${SHEET} button.track, ${SHEET} [data-preset]`).count(), 0, 'read only offers to create');
			await page.locator(`${SHEET} input.filter`).fill('oo');
			assert.deepEqual(await rows.evaluateAll((all) => all.map((b) => b.dataset.field)), ['mood']);
			await rows.first().click();
			assert.equal(await picked(), 'mood');
			await page.locator(SHEET).waitFor({ state: 'detached' });

			// Enter on the one row left chooses it.
			await open();
			await page.locator(`${SHEET} input.filter`).fill('cof');
			await page.locator(`${SHEET} input.filter`).press('Enter');
			assert.equal(await picked(), 'coffee');

			await open();
			await rows.first().waitFor();
			await page.keyboard.press('Escape');
			assert.equal(await picked(), null);
			await page.locator(SHEET).waitFor({ state: 'detached' });

			await page.evaluate(() => window.datum.history.settled());
			await open();
			await rows.first().waitFor();
			await page.evaluate(() => window.datum.history.settled());
			await page.goBack();
			assert.equal(await picked(), null);
			await page.locator(SHEET).waitFor({ state: 'detached' });
			assert.deepEqual(app.errors, []);
		},
		{ ...PHONE, home: 'fieldlist' }
	);
});
