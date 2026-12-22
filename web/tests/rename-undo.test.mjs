// A rename made in the app is undone from where it was made (da_oygk2b8e, layout/RenameUndo.svelte). vividn,
// 2026-12-22: «after renaming a field in the app, it doesn't seem to be possible to undo that action? I would hope
// that that would be undoable (even with a merge)».

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { PHONE } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const W = '.host[data-widget="fieldlist"]';
const OFFER = '[data-rename-undo]';
const OPTIONS = { ...PHONE, home: 'fieldlist' };

const json = async (app, ...argv) => JSON.parse((await app.run([...argv, '--json'])).stdout);
/** A field's entries, `tail`'s, by hid. */
const rows = async (app, field) => (await json(app, 'tail', field)).rows.map((r) => `${r.hid} ${r.field} ${r.state}`).sort();
const specOf = (app, field) => json(app, 'setup', field);

async function open(app, lines, field) {
	for (const line of lines) assert.equal((await app.runLine(line)).code, 0, line);
	await app.redraw();
	await app.page.locator(`${W} button.row[data-field="${field}"]`).tap();
	await app.page.locator(`${W} [data-field-page="${field}"]`).waitFor();
}

/** `from` renamed to `to` in its basics, the last dialog answered with `answer`. */
async function rename(page, from, to, answer) {
	await page.locator(`${W} button[data-square]`).tap();
	await page.locator(`${W} [data-basics="${from}"] .rename`).tap();
	const ask = page.locator('dialog.ask');
	await ask.locator('input').fill(to);
	await ask.getByRole('button', { name: 'rename' }).tap();
	await page.locator('dialog.confirm').getByRole('button', { name: answer }).tap();
	await page.locator(`${W} [data-field-page="${to}"]`).waitFor();
}

/** The offer, whole on the screen, tapped. */
async function undo(page, within = W) {
	const button = page.locator(`${within} ${OFFER} button`);
	await button.waitFor();
	const [box, screen] = [await button.boundingBox(), page.viewportSize()];
	assert.ok(box.height >= 44 && box.y >= 0 && box.y + box.height <= screen.height && box.x + box.width <= screen.width, JSON.stringify(box));
	await button.tap();
	await page.locator(OFFER).first().waitFor({ state: 'detached' });
}

test('a field renamed from its settings, its undo tapped: its page, pill, entries and spec are under the old name', async () => {
	await withApp(async (app) => {
		const { page } = app;
		await open(app, ['moment coffee -y -t 09:00', 'moment coffee -y -t 10:00', 'setup coffee --color "#aa3300"'], 'coffee');
		const [entries, spec] = [await rows(app, 'coffee'), await specOf(app, 'coffee')];
		await rename(page, 'coffee', 'kaffee', 'rename');
		assert.equal((await rows(app, 'kaffee')).length, 2);

		await undo(page);
		await page.locator(`${W} [data-field-page="coffee"]`).waitFor();
		assert.equal(await page.locator('.prompt-bar .pill.field .label').textContent(), 'coffee');
		assert.deepEqual(await rows(app, 'coffee'), entries);
		assert.deepEqual(await specOf(app, 'coffee'), spec);
		// The list too, in one row, the new name gone.
		await page.locator(`${W} .back`).tap();
		await page.locator(`${W} button.row[data-field="coffee"]`).waitFor();
		assert.equal(await page.locator(`${W} button.row[data-field="kaffee"]`).count(), 0);
		assert.deepEqual(app.errors, []);
	}, OPTIONS);
});

test("a field merged into another, its undo tapped: both fields' entries and both specs are back", async () => {
	await withApp(async (app) => {
		const { page } = app;
		// One tea is coffee's own entry over again, which the merge makes one with it.
		await open(
			app,
			['moment coffee -y -t 09:00', 'moment tea -y -t 09:00', 'moment tea -y -t 10:00', 'setup tea --color "#00aa33"', 'setup coffee --color "#aa3300"'],
			'tea'
		);
		const state = async () => [await rows(app, 'tea'), await rows(app, 'coffee'), await specOf(app, 'tea'), await specOf(app, 'coffee')];
		const was = await state();
		await rename(page, 'tea', 'coffee', 'merge');
		assert.equal((await rows(app, 'coffee')).length, 2);

		await undo(page);
		await page.locator(`${W} [data-field-page="tea"]`).waitFor();
		assert.deepEqual(await state(), was);
		assert.deepEqual(app.errors, []);
	}, OPTIONS);
});

/** The bar's field pill once it names `field`, its color once it is `color`. */
const pillIs = async (page, field, color) => {
	const pill = page.locator('.prompt-bar .pill.field');
	const read = async () => [await pill.locator('.label').textContent(), await pill.evaluate((e) => e.style.getPropertyValue('--pill'))];
	assert.deepEqual(await until(read, (r) => r[0] === field && r[1] === color), [field, color]);
};

test("a field merged into another: the pill is in the other's color, and in its own again once undone", async () => {
	await withApp(async (app) => {
		const { page } = app;
		await open(app, ['moment coffee -y -t 09:00', 'moment tea -y -t 10:00', 'setup tea --color "#00aa33"', 'setup coffee --color "#aa3300"'], 'tea');
		await pillIs(page, 'tea', '#00aa33');
		await rename(page, 'tea', 'coffee', 'merge');
		// The offer stands once the merge has landed.
		await page.locator(`${W} ${OFFER}`).waitFor();
		await pillIs(page, 'coffee', '#aa3300');
		await undo(page);
		await pillIs(page, 'tea', '#00aa33');
		assert.deepEqual(app.errors, []);
	}, OPTIONS);
});

const MOOD = ['change mood happy -y -t 08:00', 'change mood sad -y -t 09:00', 'setup mood --states happy,sad'];

test("a state renamed in a change's list, its undo tapped there: the list, the entries and the spec say the old state", async () => {
	await withApp(async (app) => {
		const { page } = app;
		await open(app, MOOD, 'mood');
		const was = [await rows(app, 'mood'), await specOf(app, 'mood')];
		await page.locator(`${W} [data-log="change"] button`).tap();
		const sheet = page.locator('dialog[data-change-sheet="mood"]');
		await sheet.locator('.edit').tap();
		await sheet.locator('[data-defined="sad"] input.name').fill('blue');
		await sheet.locator('[data-defined="sad"] input.name').press('Enter');
		await sheet.locator('[data-defined="blue"]').waitFor();
		assert.deepEqual((await specOf(app, 'mood')).allowed_states, ['happy', 'blue']);

		await undo(page, 'dialog[data-change-sheet="mood"]');
		await sheet.locator('[data-defined="sad"]').waitFor();
		assert.deepEqual([await rows(app, 'mood'), await specOf(app, 'mood')], was);
		assert.deepEqual(app.errors, []);
	}, OPTIONS);
});

test("a state renamed in a field's Appearance, its undo tapped: the form reads the old state, and an edit after it keeps it", async () => {
	await withApp(async (app) => {
		const { page } = app;
		await open(app, MOOD, 'mood');
		await page.locator(`${W} [data-configure="basics"]`).tap();
		const section = page.locator(`${W} [data-section="basics"]`);
		await section.locator('[aria-label="the options of sad"]').tap();
		await section.locator('input[aria-label="rename sad to"]').fill('blue');
		const button = section.locator('.options button.at-once', { hasText: 'rename' });
		await button.tap();
		await until(() => button.innerText(), (t) => t.trim() === 'confirm rename');
		await button.tap();
		await section.locator('[aria-label="the options of blue"]').waitFor();

		await undo(page);
		await section.locator('[aria-label="the options of sad"]').tap();
		// The next save is the whole spec: read again since the undo, it holds the old state.
		await section.locator('input[aria-label="what sad means"]').fill('low');
		await page.locator(`${W} [data-back-to-page]`).tap();
		const spec = await until(() => specOf(app, 'mood'), (s) => JSON.stringify(s).includes('"low"'));
		assert.deepEqual(spec.allowed_states, ['happy', 'sad']);
		assert.deepEqual(app.errors, []);
	}, OPTIONS);
});

test('the offer goes with the next change, which an undo would take instead', async () => {
	await withApp(async (app) => {
		const { page } = app;
		await open(app, ['moment coffee -y -t 09:00'], 'coffee');
		await rename(page, 'coffee', 'kaffee', 'rename');
		await page.locator(`${W} ${OFFER}`).waitFor();
		await page.locator(`${W} [data-log="moment"] button`).tap();
		await page.locator(OFFER).waitFor({ state: 'detached' });
		assert.equal((await rows(app, 'kaffee')).length, 2);
		assert.deepEqual(app.errors, []);
	}, OPTIONS);
});
