// The Analyze tab (da_xz5pu22k): one field's entries and hours a bin, with a
// line of their trailing mean, from `stats` a bin.
//
// vividn, 2026-12-15: «I'd love to be able to see a graph of frequency and
// duration with configurable time bin averages or whatever».
//
// A known small database: coffee twice two days ago and once yesterday;
// work on 2 h two days ago and 1.5 h yesterday.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { DESKTOP, PHONE } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const SEED = [
	'occur coffee -d -2 -t 9:00',
	'occur coffee -d -2 -t 15:00',
	'occur coffee -d -1 -t 9:00',
	'start work -d -2 -t 9:00',
	'stop work -d -2 -t 11:00',
	'start work -d -1 -t 9:00',
	'stop work -d -1 -t 10:30'
];

/** Each chart's bars, oldest first: the value each bin drew. */
const bars = (page) =>
	page.locator('.analyze figure').evaluateAll((figs) =>
		Object.fromEntries(figs.map((f) => [f.dataset.chart, [...f.querySelectorAll('g.bin')].map((g) => Number(g.dataset.y))]))
	);

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

/** A field chosen as a thumb does: the big button, then its row in the picker. */
async function choose(page, field) {
	await page.locator('.analyze button.field').click();
	await page.locator(`dialog[data-field-picker] button.row[data-field="${field}"]`).click();
	await page.locator('dialog[data-field-picker]').waitFor({ state: 'detached' });
}

/** One of the segmented controls pressed: `bin`, `range` or `average`. */
const press = (widget, group, word) => widget.getByRole('group', { name: group, exact: true }).getByRole('button', { name: word, exact: true }).click();

for (const [screen, device] of [
	['phone', PHONE],
	['desktop', DESKTOP]
])
	test(`a moment's count, a state's count and hours, a bar a day, and their mean (${screen})`, () =>
		withApp(
			async (app) => {
				const { page } = app;
				// Run, not submitted: `seedLines` waits for a CLI widget's echo, and this tab has none.
				for (const line of SEED) assert.equal((await app.runLine(line)).code, 0, line);
				// A reload reads the fields afresh, as a first open does.
				await app.reload();
				await app.idle();
				const widget = page.locator('.analyze');
				await widget.locator('p.quiet').waitFor();
				await press(widget, 'range', '1W');
				await press(widget, 'average', '3');

				// A moment: its count, and no hours.
				await choose(page, 'coffee');
				await until(() => bars(page), (b) => same(b, { count: [0, 0, 0, 0, 2, 1, 0] }));
				// The mean of each bar and the two before it, from the third on.
				assert.equal((await widget.locator('[data-chart="count"] polyline.mean').getAttribute('points')).split(' ').length, 5);
				await shoot(page, `analyze-${screen}-coffee`);

				// A state: each on and off is an entry, and its hours on.
				await choose(page, 'work');
				await until(() => bars(page), (b) => same(b, { count: [0, 0, 0, 0, 2, 2, 0], duration: [0, 0, 0, 0, 2, 1.5, 0] }));
				await shoot(page, `analyze-${screen}-work`);

				// A week a bar over three months: the same entries, however the days fall.
				await press(widget, 'range', '3M');
				await press(widget, 'bin', 'week');
				await until(
					() => bars(page),
					(b) => b.count?.length >= 13 && b.count.reduce((x, y) => x + y) === 4 && b.duration.reduce((x, y) => x + y) === 3.5
				);
				// It writes nothing: still the seven entries seeded.
				assert.equal(JSON.parse((await app.run(['tail', '-n', '100', '--json'])).stdout).rows.length, SEED.length);
			},
			{ ...device, home: { names: ['analyze'], active: 0 } }
		));

test('behind another tab, a write costs it no runs; in front again, it reads', () =>
	withApp(
		async (app) => {
			const { page } = app;
			for (const line of SEED) assert.equal((await app.runLine(line)).code, 0, line);
			await app.reload();
			await app.idle();
			const widget = page.locator('.analyze');
			await press(widget, 'range', '1W');
			await choose(page, 'coffee');
			await until(() => bars(page), (b) => same(b, { count: [0, 0, 0, 0, 2, 1, 0] }));
			const seen = await app.spyOnRunner();
			const stats = async () => (await seen()).filter((argv) => argv[0] === 'stats').length;

			// In front, a write is read again (`redraw`: announced as a write is, the epoch bumped).
			assert.equal((await app.runLine('moment coffee -y -t 12:00')).code, 0);
			await app.redraw();
			await until(() => bars(page), (b) => same(b, { count: [0, 0, 0, 0, 2, 2, 0] }));
			assert.ok((await stats()) > 0, 'a write in front read nothing');

			// Behind, none.
			await page.evaluate(() => window.datum.shell.open('collect'));
			await app.idle();
			const before = await stats();
			assert.equal((await app.runLine('moment coffee -y -t 13:00')).code, 0);
			await app.redraw();
			// A tab behind takes the page's epoch once the CLI is settled and QUIET_MS (a second) has gone by
			// (`lag`, Layout.svelte): half as long again, so that refresh has had its chance to run.
			await page.waitForTimeout(1500);
			await app.idle();
			assert.equal(await stats(), before, 'a write behind ran stats');

			// In front again, it reads what it missed.
			await page.evaluate(() => window.datum.shell.open('analyze'));
			await until(() => bars(page), (b) => same(b, { count: [0, 0, 0, 0, 2, 3, 0] }));
		},
		{ ...DESKTOP, home: { names: ['analyze', 'collect'], active: 0 } }
	));

test('at 390×844 the charts are on top and every control in the bottom two fifths; the picker moves the charts and the stats', () =>
	withApp(
		async (app) => {
			const { page } = app;
			for (const line of SEED) assert.equal((await app.runLine(line)).code, 0, line);
			await app.reload();
			await app.idle();
			const widget = page.locator('.analyze');
			await press(widget, 'range', '1W');
			await choose(page, 'coffee');
			await until(() => bars(page), (b) => same(b, { count: [0, 0, 0, 0, 2, 1, 0] }));
			const argv = widget.locator('.stats code.argv');
			await until(() => argv.textContent(), (t) => /^stats coffee --since /.test(t));

			// A third until the time controls and the rough patch took their rows under them (da_wf1dkjjt), and three eighths until the input's grew 12px (da_ljl0j4av).
			const height = page.viewportSize().height;
			const chart = await widget.locator('figure').first().boundingBox();
			for (const control of await widget.locator('.controls button').all()) {
				const box = await control.boundingBox();
				assert.ok(box.y >= (height * 3) / 5, `${await control.textContent()} at ${box.y} of ${height}`);
				assert.ok(box.y > chart.y + chart.height, 'a control above the chart');
			}
			// The field is the big one, at the left.
			const field = await widget.locator('button.field').boundingBox();
			assert.ok(field.x < 50 && field.height >= 80, JSON.stringify(field));
			await shoot(page, 'analyze-phone-controls');

			await choose(page, 'work');
			await until(() => bars(page), (b) => same(b, { count: [0, 0, 0, 0, 2, 2, 0], duration: [0, 0, 0, 0, 2, 1.5, 0] }));
			await until(() => argv.textContent(), (t) => /^stats work --since /.test(t));
			// The table's window is the charts': it moves back with them.
			const week = await argv.textContent();
			await press(widget, 'range', '1M');
			await until(() => bars(page), (b) => b.count?.length === 30);
			await until(() => argv.textContent(), (t) => t.startsWith('stats work --since ') && t < week);
			assert.deepEqual(app.errors, []);
		},
		{ ...PHONE, viewport: { width: 390, height: 844 }, resize: true, home: { names: ['analyze'], active: 0 } }
	));

/** `DATUM_SHOTS=<dir>` keeps the tab as drawn, for a reviewer's eyes. */
const shoot = (page, name) => process.env.DATUM_SHOTS && page.screenshot({ path: `${process.env.DATUM_SHOTS}/${name}.png` });
