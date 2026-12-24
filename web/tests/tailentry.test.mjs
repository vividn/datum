// The tail's side buttons while entries are selected (da_kxl8p21r, vividn): delete, retime (the retime widget),
// view and update (the entry modal on that tab), each for every entry selected, in place of the tail's own four.
// A reader's copy (#lib/readonly.ts) is offered view alone.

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
const SHEET = 'dialog[data-entry-sheet]';
const act = (page, name) => page.locator(`${PANE} .tools [data-command="${name}"]`);
/** The side buttons, by name. */
const named = (page) => page.locator(`${PANE} .tools .tool`).evaluateAll((all) => all.map((b) => b.dataset.command ?? b.textContent.trim()));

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

/** Log two coffees yesterday, of 2 cups and 3, reload, and select both. */
async function selectTwo(app, reader = false) {
	for (const line of ['moment coffee -y -t 10:00 cups=2 kind=latte', 'moment coffee -y -t 11:00 cups=3 kind=latte'])
		assert.equal((await app.runLine(line)).code, 0, line);
	await app.reload();
	await spy(app.page, reader);
	const hids = (await app.allEntries(2)).sort((a, b) => Date.parse(a.at.utc) - Date.parse(b.at.utc)).map((e) => e.hid);
	await select(app.page, hids);
	return hids;
}

async function select(page, hids) {
	for (const hid of hids) {
		const row = page.locator(`${PANE} tbody tr[data-hid="${hid}"]`);
		await row.waitFor({ timeout: 30000 });
		if (!(await row.evaluate((tr) => tr.classList.contains('selected')))) await row.click({ modifiers: ['ControlOrMeta'] });
	}
	await until(() => page.locator(`${PANE} tbody tr.selected`).count(), (n) => n === hids.length);
}

const entries = async (app, hids) => {
	const all = await app.allEntries(5);
	return hids.map((hid) => all.find((e) => e.hid === hid));
};
const ran = (page, name) => page.evaluate((name) => window.__ran.filter((argv) => argv[0] === name), name);

test('two selected: the four in place of the tail’s own, update and view reach both, and delete takes both', async () => {
	await withApp(async (app) => {
		const { page } = app;
		const hids = await selectTwo(app);
		assert.deepEqual(await until(() => named(page), (n) => n.length === 4), ['delete', 'retime', 'view', 'update']);

		await act(page, 'update').click();
		const sheet = page.locator(SHEET);
		await sheet.locator('input[aria-label="cups value"]').waitFor({ timeout: 30000 });
		assert.equal(await sheet.getByRole('tab', { name: 'update' }).getAttribute('aria-selected'), 'true');
		// What they share is in its box, and what they differ on is blank.
		assert.equal(await sheet.locator('input[aria-label="kind value"]').inputValue(), 'latte');
		assert.equal(await sheet.locator('input[aria-label="cups value"]').inputValue(), '');
		assert.equal(await sheet.locator('.line').innerText(), 'no changes');
		await sheet.locator('input[aria-label="kind value"]').fill('mocha');
		await sheet.getByRole('button', { name: 'save' }).click();
		await until(() => entries(app, hids), (all) => all.every((e) => e.data.kind === 'mocha'));
		assert.deepEqual((await entries(app, hids)).map((e) => e.data.cups), [2, 3], 'the blank box wrote');
		assert.equal((await ran(page, 'update')).length, 1, 'more than one update');
		await page.keyboard.press('Escape');
		await sheet.waitFor({ state: 'detached' });

		await select(page, hids);
		await act(page, 'view').click();
		await until(() => sheet.locator('.keys').count(), (n) => n === 2, 30000);
		await sheet.getByRole('tab', { name: /history/ }).click();
		await until(() => sheet.locator('.versions').count(), (n) => n === 2);
		await page.keyboard.press('Escape');
		await sheet.waitFor({ state: 'detached' });

		await select(page, hids);
		await act(page, 'delete').click();
		await until(() => app.allEntries(5), (all) => all.length === 0);
		assert.deepEqual(await until(() => named(page), (n) => n.length === 4 && !n.includes('delete')), ['', '', 'at', 'now']);
	}, DESKTOP);
});

test('retime opens the retime widget, and its confirm moves both by the nudge, even onto each other’s time', async () => {
	await withApp(async (app) => {
		const { page } = app;
		const hids = await selectTwo(app);
		const was = (await entries(app, hids)).map((e) => Date.parse(e.at.utc));
		await act(page, 'retime').click();
		const sheet = page.locator(`dialog[data-retime="${hids.join(',')}"]`);
		await until(() => sheet.locator('[data-nudger]').innerText(), (t) => /10:00/.test(t));
		assert.ok(await sheet.locator('[data-confirm]').isDisabled(), 'no nudge confirms');
		// An hour on, the first where the second was.
		await page.evaluate((at) => window.datum.cursor.point({ at: new Date(at), step: 1 }), was[1]);
		assert.match(await until(() => sheet.locator('[data-confirm]').innerText(), (t) => /\+/.test(t)), /^Retime 2 by \+(1h|60m?)/);
		await sheet.locator('[data-confirm]').click();
		await sheet.waitFor({ state: 'detached' });
		await until(() => entries(app, hids), (all) => all.every((e, i) => Date.parse(e.at.utc) - was[i] === 3_600_000));
	}, DESKTOP);
});

test('a reader’s copy is offered view alone', async () => {
	await withApp(async (app) => {
		const { page } = app;
		await selectTwo(app, true);
		await until(() => ran(page, 'sync'), (all) => all.length > 0);
		await app.idle();
		assert.deepEqual(await named(page), ['view']);
	}, { ...DESKTOP, desk: TAIL_ALONE });
});
