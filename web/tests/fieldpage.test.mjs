// A field's own page (da_27n2qu6u), a field of the fields widget opened: its kind's log buttons, the AT
// row's −5m and −1m moving the time a press logs at, the dayview tab drawn for the field alone, and
// Analyze opening on the field's pill.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { fieldNamed, leaveField } from './support/field.mjs';
import { PHONE, settled } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const W = '.host[data-widget="fieldlist"]';

test("a field's page: its kind's buttons, a press at the time shown, the dayview of it alone, Analyze on its pill", async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			for (const argv of [
				['change', 'mood', 'happy', '-y', '-t', '08:00'],
				['change', 'mood', 'sad', '-y', '-t', '09:00'],
				['moment', 'coffee', '-y', '-t', '09:00'],
				['on', 'sleep', '-y', '-t', '22:00']
			])
				await app.run(argv);
			await app.redraw();
			const open = async (field) => {
				const back = page.locator(`${W} [data-field-page] .back`);
				if (await back.count()) await back.click();
				await page.locator(`${W} button.row[data-field="${field}"]`).click();
				await page.locator(`${W} [data-field-page="${field}"]`).waitFor();
			};
			const logs = () => page.locator(`${W} [data-log]`).evaluateAll((all) => all.map((b) => b.dataset.log));
			const dur = () => page.locator(`${W} [data-row="dur"]`).count();

			await open('sleep');
			assert.deepEqual(await logs(), ['ON', 'OFF']);
			assert.equal(await dur(), 1);
			await open('mood');
			assert.deepEqual(await logs(), ['happy', 'sad']);
			assert.equal(await dur(), 1);
			await open('coffee');
			assert.deepEqual(await logs(), ['MOMENT']);
			assert.equal(await dur(), 0, 'a moment has no length');

			// −5m and −1m sum, and the press logs there.
			const nudger = page.locator(`${W} [data-nudger="at"]`);
			await page.locator(`${W} [data-earlier="5"]`).click();
			await page.locator(`${W} [data-earlier="1"]`).click();
			assert.match(await nudger.innerText(), /−6m/);
			const pressed = await page.evaluate(() => Date.now());
			await page.locator(`${W} [data-log="MOMENT"]`).click();
			await app.idle();
			const rows = JSON.parse((await app.run(['tail', 'coffee', '--json'])).stdout).rows ?? [];
			const last = rows.at(-1);
			assert.ok(last, 'nothing logged');
			assert.ok(Math.abs(pressed - 6 * 60_000 - Date.parse(last.time)) < 60_000, `logged at ${last.time}`);

			// The dayview tab: `dayview coffee`, drawn of coffee alone.
			const seen = await app.spyOnRunner();
			await page.locator(`${W} [data-view="dayview"]`).click();
			await page.locator(`${W} [data-shows="dayview"] svg`).first().waitFor();
			assert.ok(
				(await seen()).some((argv) => argv[0] === 'dayview' && argv[1] === 'coffee'),
				'the dayview was not asked for coffee'
			);
			const drawn = await page.locator(`${W} [data-shows="dayview"]`).innerHTML();
			assert.equal(/\bmood\b|\bsleep\b/.test(drawn), false, 'another field drawn');

			// A configure row: setup on that field, at its tab; left, the field's page again.
			const front = () => page.evaluate(() => window.datum.layout.current().root.tabs[window.datum.layout.current().root.active].layout);
			await page.locator(`${W} [data-configure="aliases"]`).click();
			await until(() => fieldNamed(page), (f) => f === 'coffee');
			await page.locator('.host.setup [data-tab="aliases"][aria-selected="true"]').waitFor();
			await settled(page);
			await leaveField(page);
			await until(front, (name) => name === 'fieldlist');
			await page.locator(`${W} [data-field-page="coffee"]`).waitFor();

			// Analyze: the field's pill, on the Analyze tab.
			await page.locator(`${W} [data-analyze]`).click();
			await until(front, (name) => name === 'dayview');
			await until(() => page.locator('.prompt-bar .pill.field .label').innerText(), (t) => t === 'coffee');
			assert.deepEqual(app.errors, []);
		},
		{ ...PHONE, home: 'fieldlist' }
	);
});
