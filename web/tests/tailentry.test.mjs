// The tail's `⋯` for a selected entry (da_q4pvbwkd, vividn): «retime to» the
// time pill, or to now without one, and then «retime to…», the retime widget (da_q24weo8n), delete, and view and edit/history, the
// entry modal on that tab. A reader's copy (#lib/readonly.ts) is offered view alone.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { until } from './support/until.mjs';
import { DESK } from './support/desk.mjs';

before(startApp);
after(stopApp);

const DESKTOP = { viewport: { width: 1280, height: 1200 } };
// The tail alone: Collect asks `sync status` as it mounts, before `spy` can answer it (da_mn7qoa2c).
const TAIL_ALONE = { ...DESK, root: { id: 'tail', tabs: [{ id: 'tail-tab', content: { id: 'tail-widget', kind: 'tail', settings: {} } }], active: 0, bar: { edge: 'top', align: 'start' } } };
const PANE = 'section.pane[data-title="tail"]';
const dots = (page) => page.locator(`${PANE} .tools button[aria-label="the selected entry's commands"]`);
const SHEET = 'dialog[data-entry-sheet]';
const items = (page) => page.locator(`${PANE} .menu [role="menuitem"]`);

/** Every argv the page runs from now on, kept on the window; `reader` answers `sync status` as a reader's copy. */
const spy = (page, reader = false) =>
	page.evaluate((reader) => {
		window.__ran = [];
		const previous = window.datum.setRunner(async (argv, ...rest) => {
			window.__ran.push(argv);
			if (reader && argv[0] === 'sync' && argv[1] === 'status') return { code: 0, stdout: JSON.stringify({ this: { reader: true } }), stderr: '' };
			return previous(argv, ...rest);
		});
	}, reader);

/** Log one coffee yesterday, reload, and select its row. */
async function selectOne(app, reader = false) {
	assert.equal((await app.runLine('moment coffee -y -t 10:00')).code, 0);
	await app.reload();
	await spy(app.page, reader);
	const [entry] = await app.allEntries(1);
	assert.ok(await dots(app.page).isDisabled(), 'the ⋯ is enabled with nothing selected');
	await open(app.page, entry.hid);
	return entry;
}

/** Select the row (a press spends an unlocked selection) and open its ⋯. */
async function open(page, hid) {
	const row = page.locator(`${PANE} tbody tr[data-hid="${hid}"]`);
	await until(() => row.count(), (n) => n === 1, 30000);
	// A tap on the entry already selected would take it away.
	if (!(await row.evaluate((tr) => tr.classList.contains('selected')))) await row.click();
	await dots(page).click();
}

const labels = (page) => items(page).allTextContents().then((all) => all.map((t) => t.trim()));
const at = async (app, hid) => (await app.allEntries(5)).find((e) => e.hid === hid)?.at?.utc;

test('retime to now, delete and view each do what they say', async () => {
	await withApp(async (app) => {
		const { page } = app;
		const entry = await selectOne(app);
		assert.deepEqual(await until(() => labels(page), (l) => l.length === 5), ['retime to now', 'retime to…', 'delete', 'view', 'edit/history']);

		await items(page).filter({ hasText: 'retime to now' }).click();
		// Now on the page's clock, which a test may hold still.
		const now = await page.evaluate(() => Date.now());
		const moved = await until(() => at(app, entry.hid), (t) => t && Math.abs(now - Date.parse(t)) < 120_000);
		assert.ok(moved, 'retime to now left the entry where it was');

		await open(page, entry.hid);
		await items(page).filter({ hasText: 'view' }).click();
		const sheet = page.locator(SHEET);
		assert.equal(await sheet.getByRole('tab', { name: 'view' }).getAttribute('aria-selected', { timeout: 30000 }), 'true');
		await page.keyboard.press('Escape');
		await sheet.waitFor({ state: 'detached' });

		await open(page, entry.hid);
		await items(page).filter({ hasText: 'delete' }).click();
		await until(() => app.allEntries(5), (all) => !all.some((e) => e.hid === entry.hid));
		assert.ok(await until(() => dots(page).isDisabled(), (d) => d), 'the ⋯ stayed enabled past the entry it deleted');
	}, DESKTOP);
});

test('a time pill makes it «retime to <time>», which moves the entry there', async () => {
	await withApp(async (app) => {
		const { page } = app;
		const entry = await selectOne(app);
		// 08:00 two days ago on the page's own clock, and the pill it makes.
		const { target, said } = await page.evaluate(() => {
			const t = new Date();
			t.setDate(t.getDate() - 2);
			t.setHours(8, 0, 0, 0);
			window.datum.cursor.point({ at: t, step: 60 });
			const pill = window.datum.bar.pills().find((p) => p.kind === 'time');
			return { target: +t, said: (pill.sections ?? [{ text: pill.text }]).map((s) => s.text).join(' ').replace(/^-t /, '') };
		});
		const [first] = await until(() => labels(page), (l) => l[0] !== 'retime to now');
		assert.equal(first, `retime to ${said}`);
		assert.ok(!(await labels(page)).includes('retime to…'), 'retime to… offered beside a time pill');
		await items(page).first().click();
		await until(() => at(app, entry.hid), (t) => Date.parse(t) === target);
	}, DESKTOP);
});

test('a shift pill makes it «retime by», which moves the entry from its own time', async () => {
	await withApp(async (app) => {
		const { page } = app;
		const entry = await selectOne(app);
		await page.evaluate(() => window.datum.bar.setPills([...window.datum.bar.pills(), { id: 'cursor', kind: 'time', text: '-t -60' }]));
		const [first] = await until(() => labels(page), (l) => l[0] !== 'retime to now');
		assert.equal(first, 'retime by -60');
		await items(page).first().click();
		await until(() => at(app, entry.hid), (t) => Date.parse(entry.at.utc) - Date.parse(t) === 3_600_000);
	}, DESKTOP);
});

test('retime to… opens the retime widget on the entry, and its confirm moves it', async () => {
	await withApp(async (app) => {
		const { page } = app;
		const entry = await selectOne(app);
		await until(() => labels(page), (l) => l.includes('retime to…'));
		await items(page).filter({ hasText: 'retime to…' }).click();
		const sheet = page.locator(`dialog[data-retime="${entry.hid}"]`);
		await until(() => sheet.locator('[data-confirm]').innerText(), (t) => /10:00/.test(t));
		await sheet.locator('[data-earlier="5"]').click();
		await sheet.locator('[data-confirm]').click();
		await sheet.waitFor({ state: 'detached' });
		await until(() => at(app, entry.hid), (t) => Date.parse(entry.at.utc) - Date.parse(t) === 300_000);
	}, DESKTOP);
});

test('edit/history opens the entry modal on its edit tab', async () => {
	await withApp(async (app) => {
		const { page } = app;
		await selectOne(app);
		await until(() => labels(page), (l) => l.includes('edit/history'));
		await items(page).filter({ hasText: 'edit/history' }).click();
		const edit = page.locator(SHEET).getByRole('tab', { name: 'edit' });
		assert.equal(await edit.getAttribute('aria-selected', { timeout: 30000 }), 'true');
	}, DESKTOP);
});

test('a reader’s copy is offered view alone', async () => {
	await withApp(async (app) => {
		const { page } = app;
		await selectOne(app, true);
		await until(() => labels(page), (l) => l.join() === 'view');
	}, { ...DESKTOP, desk: TAIL_ALONE });
});
