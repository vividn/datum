// The tail's column of buttons (da_1xef1n3k, vividn): the filter, whether the
// field pill narrows the tail, which with no pill opens the fields to pick
// one; the target, whether the selection moves it; and the time it lists
// by, «at», «modify time» or «create time». Each is the pane's setting and
// outlives a reload. And the column, under the maximize, lets the header be
// the body's top line.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { ON_COLLECT, startApp, stopApp, withApp } from './support/app.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const DESKTOP = { viewport: { width: 1280, height: 1200 } };
const PANE = 'section.pane[data-title="tail"]';
const button = (page, name) => page.locator(`${PANE} .tools button[aria-label^="${name}"]`);

/** The rows' fields and hids, and whether nothing is in flight. */
const rows = (page) =>
	page.evaluate((pane) => {
		const trs = [...document.querySelectorAll(`${pane} tbody tr`)];
		return {
			inflight: window.__datumInflight,
			hids: trs.map((tr) => tr.dataset.hid),
			fields: [...new Set(trs.map((tr) => tr.querySelector('td.field')?.textContent?.trim()))].sort()
		};
	}, PANE);

const COUNT = 300;
const T0 = Date.UTC(2026, 8, 10, 5, 0);
/** The i-th oldest seed's instant: one a minute. */
const at = (i) => new Date(T0 + i * 60_000);
const seedHid = (i) => 'seed' + i.toString().padStart(8, '0');
/**
 * Each made and last changed at its instant, but two: seed 1 made after
 * every other's instant, and seed 0 changed after that.
 */
const created = (i) => (i === 1 ? at(COUNT + 2) : at(i));
const modified = (i) => (i === 0 ? at(COUNT + 3) : created(i));

/** `COUNT` entries of `seed` restored in one command, as tailfollow.test.mjs seeds them. */
async function seed(app) {
	const backup = await app.run(['db', 'backup', '-']);
	assert.equal(backup.code, 0, backup.stderr);
	const header = JSON.parse(backup.stdout.split('\n')[0]);
	const lines = [JSON.stringify({ ...header, backup_time: at(COUNT + 3).toISOString(), source_db: 'seed', entry_count: COUNT })];
	for (let i = 0; i < COUNT; i++) {
		const t = at(i).toISOString();
		lines.push(
			JSON.stringify({
				hid: seedHid(i),
				slug: `seed:${t}`,
				content_hash: i.toString(16).padStart(64, '0'),
				field: 'seed',
				verb: 'point',
				state: null,
				dur: 'MOMENT',
				following_state: null,
				data: null,
				at: { utc: t, offset_minutes: 0, timezone: 'UTC' },
				create_time: created(i).toISOString(),
				modify_time: modified(i).toISOString(),
				client_id: '01M281T64122KN04Z1VN626W9J',
				id_structure: '%at%',
				raw_input: 'occur seed',
				parser_version: 2
			})
		);
	}
	const result = await app.run(['db', 'restore', '-', '--merge'], lines.join('\n') + '\n');
	assert.equal(result.code, 0, result.stderr);
	await app.reload();
}

/** Where the header is against the body's top, and against the maximize. */
const head = (page) =>
	page.evaluate((pane) => {
		const section = document.querySelector(pane);
		const body = section?.querySelector('.body:not(.behind .body)');
		const ths = body?.querySelectorAll('thead th');
		if (!ths?.length) return null;
		const b = body.getBoundingClientRect();
		const max = section.querySelector(':scope > button.maximize').getBoundingClientRect();
		const tools = body.querySelector('.tools .column').getBoundingClientRect();
		return {
			head: ths[0].getBoundingClientRect().top,
			top: b.top + body.clientTop,
			right: ths[ths.length - 1].getBoundingClientRect().right,
			maxLeft: max.left,
			maxBottom: max.bottom,
			toolsLeft: tools.left,
			toolsTop: tools.top
		};
	}, PANE);

for (const [name, options] of [
	['390x844', { viewport: { width: 390, height: 844 }, home: ON_COLLECT }],
	['1280x900', { viewport: { width: 1280, height: 900 } }]
]) {
	test(`${name}: the header is the body's top line, the maximize over the button column`, async () => {
		await withApp(async (app) => {
			assert.equal((await app.runLine('moment coffee -y -t 10:00')).code, 0);
			await app.reload();
			const h = await until(() => head(app.page), (h) => h !== null, 30000);
			assert.ok(Math.abs(h.head - h.top) <= 0.5, `the header is pushed down: ${JSON.stringify(h)}`);
			assert.ok(h.right <= h.maxLeft + 0.5 || h.right <= h.toolsLeft + 0.5, `the maximize lies over the header: ${JSON.stringify(h)}`);
			assert.ok(h.toolsTop >= h.maxBottom - 0.5, `the buttons start under the maximize: ${JSON.stringify(h)}`);
		}, options);
	});
}

test('the filter: off with a pill lists every field, and outlives a reload; with no pill it picks one', async () => {
	await withApp(async (app) => {
		const { page } = app;
		for (const line of ['moment coffee -y -t 10:00', 'moment tea -y -t 11:00']) assert.equal((await app.runLine(line)).code, 0, line);
		await app.reload();
		await until(() => rows(page), (r) => r.fields.join() === 'coffee,tea', 30000);

		// No pill: the fields to pick from, which a press outside closes, and the one picked is the pill.
		await button(page, 'pick a field').click();
		await page.locator(`${PANE} tbody tr`).first().click();
		await until(() => page.locator(`${PANE} .menu`).count(), (n) => n === 0);
		await button(page, 'pick a field').click();
		await page.locator(`${PANE} .menu [role="menuitem"]`, { hasText: 'tea' }).click();
		await until(() => rows(page), (r) => r.inflight === 0 && r.fields.join() === 'tea');
		assert.deepEqual(
			(await page.evaluate(() => window.datum.bar.pills())).filter((p) => p.kind === 'field').map((p) => p.text),
			['tea']
		);

		// With it: off lists every field, struck through.
		const filter = button(page, 'filter by the field pill');
		assert.equal(await filter.getAttribute('aria-pressed'), 'true');
		await filter.click();
		await until(() => rows(page), (r) => r.inflight === 0 && r.fields.join() === 'coffee,tea');
		assert.equal(await filter.getAttribute('aria-pressed'), 'false');
		assert.equal(await filter.locator('path').count(), 2, 'off is not struck through');

		// A reload clears an unlocked pill; the filter stays off for the next one.
		await app.reload();
		await page.evaluate(() => window.datum.bar.setPills([{ id: 'field', kind: 'field', text: 'tea' }]));
		await until(() => button(page, 'filter by the field pill').getAttribute('aria-pressed'), (p) => p === 'false', 30000);
		await until(() => rows(page), (r) => r.inflight === 0 && r.fields.join() === 'coffee,tea');

		await button(page, 'filter by the field pill').click();
		await until(() => rows(page), (r) => r.inflight === 0 && r.fields.join() === 'tea');
	}, DESKTOP);
});

test('the target: off, a selected time leaves the tail where it was, and outlives a reload', async () => {
	await withApp(async (app) => {
		const { page } = app;
		await seed(app);
		const live = await until(() => rows(page), (r) => r.inflight === 0 && r.hids.at(-1) === seedHid(COUNT - 1), 30000);
		assert.ok(!live.hids.includes(seedHid(20)), 'the time is held already, which tests nothing');

		const target = button(page, 'follow the selection');
		assert.equal(await target.getAttribute('aria-pressed'), 'true');
		await target.click();
		assert.equal(await target.getAttribute('aria-pressed'), 'false');
		await app.reload();
		assert.equal(await until(() => button(page, 'follow the selection').getAttribute('aria-pressed'), (p) => p === 'false', 30000), 'false');
		await until(() => rows(page), (r) => r.inflight === 0 && r.hids.at(-1) === seedHid(COUNT - 1), 30000);

		await page.evaluate((t) => window.datum.cursor.point({ at: new Date(t), step: 1 }), +at(20) + 30_000);
		await new Promise((resolve) => setTimeout(resolve, 1000));
		const after = await rows(page);
		assert.equal(after.inflight, 0);
		// Still the live end, the page above it laid in or not: nothing listed around the time.
		assert.equal(after.hids.at(-1), seedHid(COUNT - 1), 'the tail moved to the selected time');
		assert.ok(!after.hids.includes(seedHid(20)), 'the tail moved to the selected time');

		// On again, it follows.
		await button(page, 'follow the selection').click();
		await until(() => rows(page), (r) => r.inflight === 0 && r.hids.includes(seedHid(20)));
	}, DESKTOP);
});

test('the time: «at», «modify time» and «create time» each list in their order, and outlive a reload', async () => {
	await withApp(async (app) => {
		const { page } = app;
		await seed(app);
		const ends = (r) => [r.hids.at(-2), r.hids.at(-1)];
		await until(() => rows(page), (r) => r.inflight === 0 && ends(r).join() === [seedHid(COUNT - 2), seedHid(COUNT - 1)].join(), 30000);

		const pick = async (label) => {
			await button(page, 'time').click();
			await page.locator(`${PANE} .menu`).getByRole('menuitemradio', { name: label, exact: true }).click();
		};
		// Seed 1 was made last: newest by create time; seed 0 changed after it: newest by modify time.
		await pick('create time');
		await until(() => rows(page), (r) => r.inflight === 0 && ends(r).join() === [seedHid(COUNT - 1), seedHid(1)].join());
		assert.equal(await button(page, 'time').getAttribute('aria-label'), 'time: create time');

		await pick('modify time');
		await until(() => rows(page), (r) => r.inflight === 0 && ends(r).join() === [seedHid(1), seedHid(0)].join());
		await app.reload();
		await until(() => rows(page), (r) => r.inflight === 0 && ends(r).join() === [seedHid(1), seedHid(0)].join(), 30000);
		assert.equal(await button(page, 'time').innerText(), 'modify');

		await pick('at');
		await until(() => rows(page), (r) => r.inflight === 0 && ends(r).join() === [seedHid(COUNT - 2), seedHid(COUNT - 1)].join());
	}, DESKTOP);
});

// da_eabc9xz9 (vividn): the four fill the tail's height and are wide enough to tap; `⋯` is always
// there, disabled until a selection, then filled with the accent.
test('390x844: the buttons fill the body, 44px wide, over no cell; the ⋯ disabled, then filled', async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			assert.equal((await app.runLine('moment coffee -y -t 10:00')).code, 0);
			await app.reload();
			const box = () =>
				page.evaluate((pane) => {
					const body = document.querySelector(pane)?.querySelector('.body:not(.behind .body)');
					const tools = [...(body?.querySelectorAll('.tools .column .tool') ?? [])].map((b) => b.getBoundingClientRect());
					const cells = [...(body?.querySelectorAll('thead th, tbody td') ?? [])].map((c) => c.getBoundingClientRect()).filter((r) => r.width > 0);
					if (tools.length !== 4 || !cells.length) return null;
					const b = body.getBoundingClientRect();
					const under = parseFloat(getComputedStyle(body.querySelector('.tools .column')).top) || 0;
					return {
						top: b.top + body.clientTop + under,
						bottom: b.top + body.clientTop + body.clientHeight,
						first: tools[0].top,
						last: tools[3].bottom,
						widths: tools.map((t) => t.width),
						left: tools[0].left,
						cellsRight: Math.max(...cells.map((c) => c.right))
					};
				}, PANE);
			const b = await until(box, (b) => b !== null, 30000);
			assert.ok(Math.abs(b.first - b.top) <= 3 && Math.abs(b.last - b.bottom) <= 3, `the buttons do not span the body: ${JSON.stringify(b)}`);
			assert.ok(b.widths.every((w) => w >= 44), `a button is narrower than 44px: ${JSON.stringify(b)}`);
			assert.ok(b.cellsRight <= b.left + 0.5, `the column lies over a cell: ${JSON.stringify(b)}`);

			const dots = page.locator(`${PANE} .tools button[aria-label="the selected entry's commands"]`);
			assert.ok(await dots.isDisabled(), 'the ⋯ is enabled with nothing selected');
			assert.equal(await dots.getAttribute('title'), 'select an entry for its commands');
			await page.locator(`${PANE} tbody tr[data-hid]`).first().click();
			await until(() => dots.isEnabled(), (e) => e);
			const [bg, accent] = await dots.evaluate((el) => {
				const probe = document.createElement('i');
				probe.style.color = 'var(--accent)';
				el.append(probe);
				const accent = getComputedStyle(probe).color;
				probe.remove();
				return [getComputedStyle(el).backgroundColor, accent];
			});
			assert.equal(bg, accent, 'the ⋯ is not filled with the accent once an entry is selected');
		},
		{ viewport: { width: 390, height: 844 }, home: ON_COLLECT }
	);
});
