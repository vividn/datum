// Settings' two sub-tabs (da_quqiahd2): every setting the one page held is on exactly one of them, and what each
// does is said by its ⓘ alone. What each control does is its own file's (timezone, factoryreset, layout-defaults,
// layout-swipe, backups, syncaccount).

import test, { after, before } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { DESKTOP, PHONE, settingsDoor } from './support/layout.mjs';

before(startApp);
after(stopApp);

/** Every `data-setting` of SettingsWidget.svelte at a5cf806ae, the last page before the tabs, by where its value is; `signed-in` stands in for `sign-in` once signed in. */
const HELD = { App: ['sign-in', 'wrap', 'word-pills', 'layouts', 'reset'], Database: ['sync', 'backups', 'timezone'] };

for (const [name, screen] of [['desktop', DESKTOP], ['phone', PHONE]])
	test(`every setting is on one sub-tab, with an icon and an ⓘ that says what it does, at ${name}`, () =>
		withApp(async ({ page }) => {
			await settingsDoor(page);
			const pane = page.locator('section.pane[data-title="settings"]');
			for (const [tab, ids] of Object.entries(HELD)) {
				await pane.getByRole('tab', { name: tab, exact: true }).click();
				await pane.locator(`[data-setting="${ids[0]}"]`).waitFor();
				const settings = pane.locator('[data-setting]');
				assert.deepEqual(await settings.evaluateAll((all) => all.map((el) => el.dataset.setting)), ids);
				assert.equal(await pane.locator('.why').count(), 0, 'nothing is explained unasked');
				for (const id of ids) {
					const row = pane.locator('.row').filter({ has: page.locator(`[data-setting="${id}"]`) });
					assert.equal(await row.locator('[data-setting] svg').count(), 1, `${id} has an icon`);
					assert.ok((await row.boundingBox()).height >= 44, `${id} is a thumb high`);
					await row.locator('.info').click();
					assert.ok(await row.locator('.why').innerText());
					await row.locator('.info').click();
				}
			}
		}, screen));
