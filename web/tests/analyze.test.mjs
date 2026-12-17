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
				await widget.getByLabel('bins').selectOption('7');
				await widget.getByLabel('average').selectOption('3');

				// A moment: its count, and no hours.
				await widget.getByLabel('field').selectOption('coffee');
				await until(() => bars(page), (b) => same(b, { count: [0, 0, 0, 0, 2, 1, 0] }));
				// The mean of each bar and the two before it, from the third on.
				assert.equal((await widget.locator('[data-chart="count"] polyline.mean').getAttribute('points')).split(' ').length, 5);
				await shoot(page, `analyze-${screen}-coffee`);

				// A state: each on and off is an entry, and its hours on.
				await widget.getByLabel('field').selectOption('work');
				await until(() => bars(page), (b) => same(b, { count: [0, 0, 0, 0, 2, 2, 0], duration: [0, 0, 0, 0, 2, 1.5, 0] }));
				await shoot(page, `analyze-${screen}-work`);

				// A week a bar: the same entries, however the days fall.
				await widget.getByLabel('bin', { exact: true }).selectOption('week');
				await until(
					() => bars(page),
					(b) => b.count?.length === 7 && b.count.reduce((x, y) => x + y) === 4 && b.duration.reduce((x, y) => x + y) === 3.5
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
			await widget.getByLabel('bins').selectOption('7');
			await widget.getByLabel('field').selectOption('coffee');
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

/** `DATUM_SHOTS=<dir>` keeps the tab as drawn, for a reviewer's eyes. */
const shoot = (page, name) => process.env.DATUM_SHOTS && page.screenshot({ path: `${process.env.DATUM_SHOTS}/${name}.png` });
