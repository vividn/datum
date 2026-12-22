// The fields widget's bar (da_q28eczaw, at its foot since da_cink4b6z): a sort and its reverse, list or pills, and a
// zoom, under the unfiltered list alone, with the one button at their right; each sort orders a fixture as it is defined, in either view, and every choice survives a reload.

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

test('the bar sorts, reverses, draws pills, zooms to its ends, and keeps each across a reload', async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			for (const [field, [days, y]] of Object.entries(FIXTURE)) {
				await app.run(['setup', field, '--kind', 'moment', '--y', String(y)]);
				for (const d of days) await app.run(['moment', field, '-d', `-${d}`, '-t', '09:00']);
			}
			await app.redraw();
			const bar = page.locator(`${W} .bar`);
			const sort = bar.locator('[aria-label="sort"]');
			await sort.waitFor();
			assert.equal(await bar.locator('button').count(), 5, 'sort, view, smaller, bigger and the one button');
			const line = page.locator('.prompt-bar input');
			await line.fill('a');
			await sort.waitFor({ state: 'detached' });
			assert.equal(await bar.locator('button').count(), 1, 'over a filtered list, the one button');
			await line.fill('');
			await sort.waitFor();

			const shown = () => page.locator(`${W} .entries [data-field]`).evaluateAll((all) => all.map((b) => b.dataset.field));
			const sortBy = async (k) => {
				await sort.click();
				await page.locator(`${W} [role="menu"] [data-sort="${k}"]`).click();
			};
			const reverse = async () => {
				await sort.click();
				await page.locator(`${W} [role="menu"] [data-sort="reverse"]`).click();
				await sort.click();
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
			await bar.locator('[aria-label="view"]').click();
			await page.locator(`${W} .entries.pills button.widget[data-field]`).first().waitFor();
			await until(shown, (s) => s.join() === [...ORDERS.age].reverse().join());

			// Zoom: each step changes the size, and the button at each end is disabled there.
			const height = () => page.locator(`${W} .entries [data-field]`).first().evaluate((b) => b.getBoundingClientRect().height);
			const smaller = bar.locator('[aria-label="smaller"]');
			const bigger = bar.locator('[aria-label="bigger"]');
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
			await sort.waitFor();
			await page.locator(`${W} .entries.pills [data-field]`).first().waitFor();
			await until(shown, (s) => s.join() === [...ORDERS.age].reverse().join());
			assert.equal(await bigger.isDisabled(), true);
			assert.equal(await height(), largest);
			assert.deepEqual(app.errors, []);
		},
		{ ...PHONE, home: 'fieldlist' }
	);
});

test('on a phone the bar stays under the scrolling list, its sort menu opens above it on screen, and its button opens setup (da_cink4b6z)', async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			await page.setViewportSize({ width: 375, height: 667 });
			for (let i = 10; i < 40; i++) await app.run(['setup', `field${i}`, '--kind', 'moment']);
			await app.redraw();
			await page.locator(`${W} button.row[data-field="field39"]`).waitFor();
			const bar = page.locator(`${W} .bar`);
			const list = page.locator(`${W} .list`);
			const [host, b, l] = [await page.locator(`${W} > section`).boundingBox(), await bar.boundingBox(), await list.boundingBox()];
			assert.ok(b.y >= l.y + l.height, 'the bar is not below the list');
			assert.ok(b.y + b.height <= host.y + host.height && b.x >= host.x && b.x + b.width <= host.x + host.width, 'the bar is not inside the widget');
			const scrolled = await list.evaluate((el) => ((el.scrollTop = el.scrollHeight), el.scrollTop));
			assert.ok(scrolled > 100, 'the list does not scroll');
			assert.deepEqual(await bar.boundingBox(), b, 'the bar moved with the list');

			// One row, the button at its right, each circle a thumb's size; the zooms a lens, one stroke apart.
			const boxes = await bar.locator('button').evaluateAll((all) => all.map((e) => e.getBoundingClientRect().toJSON()));
			assert.ok(boxes.every((r) => r.top === boxes[0].top && r.height >= 44), JSON.stringify(boxes));
			assert.ok(Math.abs(boxes.at(-1).right - (b.x + b.width)) < 1, 'the button is not at the right');
			const drawn = (label) => bar.locator(`[aria-label="${label}"] svg path`).getAttribute('d');
			const [out, into] = [await drawn('smaller'), await drawn('bigger')];
			assert.ok(into.startsWith(out) && into !== out, 'the zooms are not one lens, + adding a stroke to −');

			await bar.locator('[aria-label="sort"]').click();
			const menu = await page.locator(`${W} [role="menu"]`).boundingBox();
			assert.ok(menu.y >= 0 && menu.y >= host.y && menu.x >= 0, 'the menu runs off the top or side');
			assert.ok(menu.y + menu.height <= b.y, 'the menu is not above the bar');
			await page.locator(`${W} [role="menu"] [data-sort="az"]`).click();

			await bar.locator('button.track').click();
			await page.locator(`${W} .field-form button.track-something`).waitFor();
			assert.deepEqual(app.errors, []);
		},
		{ ...PHONE, home: 'fieldlist' }
	);
});
