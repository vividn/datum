// The fields widget's header (da_q28eczaw): «Fields», a sort and its reverse, list or pills, and a zoom, over the
// unfiltered list alone; each sort orders a fixture as it is defined, in either view, and every choice survives a reload.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { PHONE } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const W = '.host[data-widget="fieldlist"]';

// Days back of each field's entries, and its lane: every sort orders the four another way.
const FIXTURE = { ant: [[30, 1], 0.4], bee: [[4, 3, 2], 0.8], cat: [[10], 0.1], dog: [[60, 50, 40, 20, 5], 0.6] };
const ORDERS = {
	az: ['ant', 'bee', 'cat', 'dog'],
	recency: ['ant', 'bee', 'dog', 'cat'], // last entry first
	frequency: ['bee', 'cat', 'dog', 'ant'], // entries a week since the first, a week at least
	entries: ['dog', 'bee', 'ant', 'cat'],
	age: ['dog', 'ant', 'cat', 'bee'], // first entry, oldest first
	position: ['cat', 'ant', 'dog', 'bee'] // y, top to bottom
};

test('the header sorts, reverses, draws pills, zooms to its ends, and keeps each across a reload', async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			for (const [field, [days, y]] of Object.entries(FIXTURE)) {
				await app.run(['setup', field, '--kind', 'moment', '--y', String(y)]);
				for (const d of days) await app.run(['moment', field, '-d', `-${d}`, '-t', '09:00']);
			}
			await app.redraw();
			const header = page.locator(`${W} header`);
			await header.waitFor();
			assert.equal(await header.locator('h3').innerText(), 'Fields');
			assert.equal(await header.locator('button').count(), 4, 'sort, view, − and +');
			const line = page.locator(`${W} input.filter`);
			await line.fill('a');
			await header.waitFor({ state: 'detached' });
			await line.fill('');
			await header.waitFor();

			const shown = () => page.locator(`${W} .entries [data-field]`).evaluateAll((all) => all.map((b) => b.dataset.field));
			const sortBy = async (k) => {
				await header.locator('[aria-haspopup="menu"]').click();
				await page.locator(`${W} [role="menu"] [data-sort="${k}"]`).click();
			};
			const reverse = async () => {
				await header.locator('[aria-haspopup="menu"]').click();
				await page.locator(`${W} [role="menu"] [data-sort="reverse"]`).click();
				await header.locator('[aria-haspopup="menu"]').click();
			};
			// Frecency is the CLI's own order (`fields --sort frecency`), equals alphabetical.
			const frecency = JSON.parse((await app.run(['fields', '--json', '--sort', 'frecency'])).stdout)
				.map((f) => f.field)
				.filter((f) => f in FIXTURE);
			for (const [k, order] of Object.entries({ ...ORDERS, frecency })) {
				await sortBy(k);
				await until(shown, (s) => s.join() === order.join());
				await reverse();
				await until(shown, (s) => s.join() === [...order].reverse().join());
				await reverse();
			}

			// Pills: FieldChips in the same order, reversed too.
			await sortBy('age');
			await reverse();
			await header.locator('[aria-label="view"]').click();
			await page.locator(`${W} .entries.pills button.widget[data-field]`).first().waitFor();
			await until(shown, (s) => s.join() === [...ORDERS.age].reverse().join());

			// Zoom: each step changes the size, and the button at each end is disabled there.
			const height = () => page.locator(`${W} .entries [data-field]`).first().evaluate((b) => b.getBoundingClientRect().height);
			const smaller = header.locator('[aria-label="smaller"]');
			const bigger = header.locator('[aria-label="bigger"]');
			for (const [button, other, grows] of [[smaller, bigger, false], [bigger, smaller, true]]) {
				while (await button.isEnabled()) {
					const was = await height();
					await button.click();
					await until(height, (h) => (grows ? h > was : h < was));
					assert.ok(await other.isEnabled());
				}
			}
			const largest = await height();

			await app.reload();
			await header.waitFor();
			await page.locator(`${W} .entries.pills [data-field]`).first().waitFor();
			await until(shown, (s) => s.join() === [...ORDERS.age].reverse().join());
			assert.equal(await bigger.isDisabled(), true);
			assert.equal(await height(), largest);
			assert.deepEqual(app.errors, []);
		},
		{ ...PHONE, home: 'fieldlist' }
	);
});
