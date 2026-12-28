// The fields widget's bar (da_q28eczaw, at its foot since da_cink4b6z): a sort, its reverse, list or pills, and a
// zoom, under the unfiltered list alone, with the one button at their right; each sort orders a fixture as it is defined, in either view, and every choice survives a reload.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { DESKTOP, PHONE } from './support/layout.mjs';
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
			assert.equal(await bar.locator('button').count(), 6, 'sort, reverse, view, smaller, bigger and the one button');
			const line = page.locator(`${W} input.filter`);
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
				const button = bar.locator('[aria-label="reverse"]');
				const was = await button.getAttribute('aria-pressed');
				await button.click();
				await until(() => button.getAttribute('aria-pressed'), (p) => p !== was);
			};
			await sort.click();
			assert.equal(await page.locator(`${W} [role="menu"] button`).count(), 7, 'the menu holds more than the sorts');
			await sort.click();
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
			await page.locator(`${W} form.manual`).waitFor();
			assert.deepEqual(app.errors, []);
		},
		{ ...PHONE, home: 'fieldlist' }
	);
});

test('⤒ and ⤓ jump to the ends, each disabled at its own, none with nothing to scroll; the place outlives a field’s page, a tab and a reverse, not a reload (da_ywo1y38h)', async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			for (let i = 10; i < 50; i++) await app.run(['setup', `field${i}`, '--kind', 'moment']);
			await app.redraw();
			const row = (f) => page.locator(`${W} button.row[data-field="${f}"]`);
			await row('field49').waitFor();
			const list = page.locator(`${W} .list`);
			const [up, down] = ['top', 'bottom'].map((end) => page.locator(`${W} [aria-label="to the ${end}"]`));
			const enabled = (u, d) => until(async () => [await up.isEnabled(), await down.isEnabled()].join(), (s) => s === `${u},${d}`);
			/** The field at the list's top edge, and how far under it. */
			const top = () =>
				list.evaluate((el) => {
					const edge = el.getBoundingClientRect().top;
					const r = [...el.querySelectorAll('[data-field]')].find((b) => b.getBoundingClientRect().bottom > edge);
					return r && `${r.dataset.field} ${Math.round(r.getBoundingClientRect().top - edge)}`;
				});

			await enabled(false, true);
			await down.click();
			await enabled(true, false);
			await up.click();
			await enabled(false, true);
			assert.match(await top(), /^field10 /);

			// A filter that leaves nothing to scroll takes both; the place is back once it goes.
			await list.evaluate((el) => el.scrollTo(0, 700));
			await enabled(true, true);
			const left = await top();
			assert.doesNotMatch(left, /^field10 /);
			const line = page.locator(`${W} input.filter`);
			await line.fill('field49');
			await up.waitFor({ state: 'detached' });
			assert.equal(await down.count(), 0);
			await line.fill('');
			await enabled(true, true);
			assert.equal(await top(), left);

			// Into a field and back, by its page's ‹ and by the browser's back.
			const field = left.split(' ')[0];
			const next = `field${Number(field.slice(5)) + 2}`;
			for (const back of [() => page.locator(`${W} [data-field-page] .back`).click(), () => page.goBack()]) {
				await row(next).click();
				await page.locator(`${W} [data-field-page="${next}"]`).waitFor();
				await back();
				await row(next).waitFor();
				await enabled(true, true);
				assert.equal(await top(), left);
			}

			// Another tab and back.
			await page.evaluate(() => window.datum.shell.open('collect'));
			await page.locator(`section.root > .content > .tab-body.behind ${W}`).waitFor({ state: 'attached' });
			await page.evaluate(() => window.datum.shell.open('fieldlist'));
			await page.locator(`section.root > .content > .tab-body:not(.behind) ${W}`).waitFor({ state: 'attached' });
			assert.equal(await top(), left);

			// Reversed, the same field is at the top; unscrolled, the list stays at its top.
			const reverse = page.locator(`${W} [aria-label="reverse"]`);
			await reverse.click();
			await until(() => page.locator(`${W} [data-field]`).first().getAttribute('data-field'), (f) => f === 'field49');
			assert.equal(await top(), left);
			await up.click();
			await enabled(false, true);
			await reverse.click();
			await until(top, (t) => t.startsWith('field10 '));

			await list.evaluate((el) => el.scrollTo(0, 700));
			await enabled(true, true);
			await app.reload();
			await row('field49').waitFor();
			await enabled(false, true);
			assert.deepEqual(app.errors, []);
		},
		{ ...PHONE, home: 'fieldlist' }
	);
});

test('in a desktop’s modal the place outlives a field’s page and the modal shut (da_ywo1y38h)', async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			for (let i = 10; i < 60; i++) await app.run(['setup', `field${i}`, '--kind', 'moment']);
			await app.redraw();
			const sheet = page.locator('dialog[data-place="fieldlist"]');
			const open = () => page.evaluate(() => window.datum.shell.openPlace('fieldlist'));
			const list = sheet.locator('.list');
			const at = () => list.evaluate((el) => el.scrollTop);
			await open();
			await sheet.locator('[data-field="field59"]').waitFor();
			await list.evaluate((el) => el.scrollTo(0, 500));
			await until(() => sheet.locator('[aria-label="to the top"]').isEnabled(), Boolean);
			const left = await at();
			assert.ok(left > 100, 'the list does not scroll');

			await sheet.locator('[data-field="field25"]').click();
			await sheet.locator('[data-field-page="field25"] .back').click();
			await sheet.locator('[data-field="field25"]').waitFor();
			await until(at, (t) => t === left);

			await page.evaluate(() => window.datum.history.settled());
			await page.keyboard.press('Escape');
			await sheet.waitFor({ state: 'detached' });
			await open();
			await sheet.locator('[data-field="field25"]').waitFor();
			await until(at, (t) => t === left);
			assert.deepEqual(app.errors, []);
		},
		{ ...DESKTOP, home: 'collect' }
	);
});
