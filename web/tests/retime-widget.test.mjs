// The retime widget (da_o6w23w0z), what the retime button opens: the entry's time on a nowview, the nudger moving
// it, and a confirm saying the time it retimes to. A nudge and the confirm write that time; Cancel writes
// nothing and gives the page's selection back.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { DESKTOP, PHONE } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const SHEET = 'dialog[data-retime]';

for (const [screen, device] of [
	['phone', PHONE],
	['desktop', DESKTOP]
])
	test(`retime to…: a nudge and the confirm write that time, Cancel nothing (${screen})`, () =>
		withApp(async (app) => {
			const { page } = app;
			await app.run(['moment', 'coffee', '-yy', '-t', '10:00']);
			const coffee = async () => JSON.parse((await app.run(['tail', 'coffee', '--json'])).stdout).rows.at(-1);
			const { hid, time } = await coffee();
			const was = Date.parse(time);
			const open = async () => {
				await page.evaluate((h) => window.datum.retime([h]), hid);
				await until(() => page.locator(`${SHEET} [data-confirm]`).innerText(), (t) => /10:00/.test(t));
			};

			// Cancel: nothing written, and the selection the page had is back.
			await page.evaluate(() => window.datum.cursor.point({ rel: 30 }));
			await open();
			await page.locator(`${SHEET} .view svg`).first().waitFor();
			await page.locator(`${SHEET} [data-earlier="5"]`).click();
			await page.locator(`${SHEET} [data-cancel]`).click();
			await page.locator(SHEET).waitFor({ state: 'detached' });
			assert.equal(Date.parse((await coffee()).time), was, 'Cancel wrote');
			assert.equal(await page.evaluate(() => window.datum.cursor.of()?.rel), 30, 'Cancel did not give the selection back');

			// −5m −1m +5m: the confirm says 09:59, and writes it, with the page's own selection (given back) left out of it.
			await open();
			for (const b of ['[data-earlier="5"]', '[data-earlier="1"]', '[data-later="5"]']) await page.locator(`${SHEET} ${b}`).click();
			const confirm = page.locator(`${SHEET} [data-confirm]`);
			assert.match(await confirm.innerText(), /Retime to -yy 09:59/);
			process.env.DATUM_SHOTS && (await page.screenshot({ path: `${process.env.DATUM_SHOTS}/retime-widget-${screen}.png` }));
			await confirm.click();
			await page.locator(SHEET).waitFor({ state: 'detached' });
			await until(async () => Date.parse((await coffee()).time), (t) => t === was - 60_000);
			assert.deepEqual(app.errors, []);
		}, device));
