// The Analyze tab on two years of daily entries (da_7bltkksx): its charts are
// drawn within a bound, at a phone's width, from one `stats --bin` run.
//
// vividn, 2026-12-17: «the graphs don't seem to work at all--or they take so
// incredibly long to load that it is confusing».

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { HELD_AT, startApp, stopApp, withApp } from './support/app.mjs';
import { PHONE } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const DAYS = 730;
/**
 * Each chart drawn within this of the field being chosen, on two years at 91 bins: the issue's
 * «blank for more than 2 s on a phone». 133 ms on a desktop runner, 1301 ms as sixty runs before.
 */
const BOUND_MS = 2000;

/** Coffee at 9:00 and 15:00 and work 9:00 to 17:00, every day of the last two years but today. */
function backupLines(header) {
	const rows = [];
	const day0 = HELD_AT - 15 * 3_600_000;
	const row = (field, verb, state, ms, i) => {
		const at = new Date(ms).toISOString().replace('.000', '');
		return {
			hid: `${field.slice(0, 2)}${String(i).padStart(8, '0')}`,
			slug: `${field}:${at}`,
			content_hash: `${field}${i}`.padEnd(64, '0'),
			field,
			verb,
			state,
			dur: verb === 'point' ? 'MOMENT' : null,
			following_state: null,
			data: null,
			at: { utc: at, offset_minutes: 0, timezone: 'UTC' },
			create_time: at,
			modify_time: at,
			client_id: '01M281T64122KN04Z1VN626W9J',
			id_structure: '%at%',
			raw_input: `${verb} ${field}`,
			parser_version: 2
		};
	};
	for (let d = DAYS; d >= 1; d--) {
		const m = day0 - d * 86_400_000;
		rows.push(row('coffee', 'point', null, m + 9 * 3_600_000, 2 * d));
		rows.push(row('coffee', 'point', null, m + 15 * 3_600_000, 2 * d + 1));
		rows.push(row('work', 'switch', true, m + 9 * 3_600_000, 2 * d));
		rows.push(row('work', 'switch', false, m + 17 * 3_600_000, 2 * d + 1));
	}
	return [JSON.stringify({ ...header, entry_count: rows.length }), ...rows.map((r) => JSON.stringify(r))].join('\n') + '\n';
}

const bars = (page) =>
	page.locator('.analyze figure').evaluateAll((figs) =>
		Object.fromEntries(figs.map((f) => [f.dataset.chart, [...f.querySelectorAll('g.bin')].map((g) => Number(g.dataset.y))]))
	);

test(`two years of daily entries draw within ${BOUND_MS} ms at 390 px, from one stats run`, () =>
	withApp(
		async (app) => {
			const { page } = app;
			const backup = await app.run(['db', 'backup', '-']);
			assert.equal(backup.code, 0, backup.stderr);
			const restored = await app.run(['db', 'restore', '-', '--merge'], backupLines(JSON.parse(backup.stdout.split('\n')[0])));
			assert.equal(restored.code, 0, restored.stderr);
			await app.reload();
			await app.idle();
			const widget = page.locator('.host[data-widget="analyze"]');
			await widget.getByRole('group', { name: 'range' }).getByRole('button', { name: '3M' }).click();
			const seen = await app.spyOnRunner();

			// Never a blank chart: from the choice to the bars, the box always says something.
			await widget.evaluate((w) => {
				const charts = w.querySelector('.charts');
				window.blanks = 0;
				new MutationObserver(() => void (charts.textContent.trim() || charts.querySelector('svg') || window.blanks++)).observe(charts, {
					childList: true,
					subtree: true,
					characterData: true
				});
			});
			const t0 = Date.now();
			await widget.locator('button.field').click();
			await page.locator('dialog[data-field-picker] button.row[data-field="work"]').click();
			const drawn = await until(
				() => bars(page),
				(b) => b.count?.length === 91 && b.duration?.length === 91
			);
			const ms = Date.now() - t0;
			const runs = (await seen()).filter((argv) => argv[0] === 'stats' && argv.includes('--bin'));
			console.log(`work, 91 day bins over ${DAYS} days: drawn in ${ms} ms, ${runs.length} stats runs`);
			// Every day but today: two entries and eight hours.
			assert.deepEqual(drawn.count, [...Array(90).fill(2), 0]);
			assert.deepEqual(drawn.duration, [...Array(90).fill(8), 0]);
			assert.ok(ms < BOUND_MS, `drawn in ${ms} ms`);
			assert.equal(await page.evaluate(() => window.blanks), 0, 'the chart was blank while it loaded');
			assert.equal(runs.length, 1, JSON.stringify(runs));

			// No overflow at 390 px: nothing in the widget wider than it.
			const over = await page.locator('.host[data-widget="analyze"]').evaluate((w) => w.scrollWidth - w.clientWidth);
			assert.ok(over <= 0, `overflows by ${over}px`);
			if (process.env.DATUM_SHOTS) await page.screenshot({ path: `${process.env.DATUM_SHOTS}/analyze-big-phone.png` });
		},
		{ ...PHONE, home: { names: ['analyze'], active: 0 } }
	));
