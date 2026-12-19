// A field's page header and its basics (da_b6sqpx7k). vividn, 2026-12-16: «put the symbol inside of a bigger square
// that is obviously tappable. That expands the header to fill the screen, and you can rename the field, change the
// symbol, color, and description … maybe we put an extra "rename" button at this stage, before the field name is
// editable», «move the data type (e.g. MOMENT) beneath the field name», and of saving: «nudging the y position 3
// times in a row shouldn't be 3 separate entries, but rather get saved when you navigate away from the page or
// after a timeout».

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { PHONE } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const W = '.host[data-widget="fieldlist"]';
const BASICS = `${W} [data-basics="coffee"]`;

async function opened(app) {
	const { page } = app;
	await app.run(['moment', 'coffee', '-y', '-t', '09:00']);
	await app.redraw();
	await page.locator(`${W} button.row[data-field="coffee"]`).click();
	await page.locator(`${W} [data-field-page="coffee"]`).waitFor();
}

/** coffee's spec as the CLI reads it. */
const specOf = async (app) => JSON.parse((await app.run(['setup', 'coffee', '--json'])).stdout);

/** Pick `nth` of a popup's options, the Swatch's or the Glyph's under `label`. */
async function pick(page, label, nth) {
	await page.locator(`${BASICS} button[aria-label^="${label}:"]`).click();
	const set = page.locator(`dialog.sheet [aria-label="${label}, choose"]`);
	await set.locator('[role="option"]').nth(nth).click();
	await set.waitFor({ state: 'detached' });
}

test("the header: the symbol's square, the name, the kind's glyph and name beneath; the square opens the basics", async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			await opened(app);
			const header = page.locator(`${W} [data-field-page="coffee"] header`);
			assert.equal(await header.locator('h3').innerText(), 'coffee');
			assert.equal((await header.locator('[data-kind]').innerText()).replace(/\s+/g, ' ').trim(), '● MOMENT');
			const square = header.locator('button[data-square]');
			assert.equal(await square.innerText(), '●');
			await square.click();
			await page.locator(BASICS).waitFor();
			// In the widget's place, not over the page (da_pdggtk45).
			assert.equal(await page.locator('dialog[open]').count(), 0);

			// The name is a word until «rename», which asks for the new name. The boxes are drawn once the spec is
			// read, after the header: count them then.
			await page.locator(`${BASICS} input.description`).waitFor();
			assert.equal(await page.locator(`${BASICS} input`).count(), 1, 'only the description is a box');
			await page.locator(`${BASICS} .rename`).click();
			const ask = page.locator('dialog.ask');
			assert.equal(await ask.locator('input').inputValue(), 'coffee');
			await ask.getByRole('button', { name: 'cancel' }).click();

			// Another kind asks first, and nothing changes when the answer is no.
			await page.locator(`${BASICS} [data-verb="start"]`).click();
			const asked = page.locator('dialog.confirm');
			assert.match(await asked.innerText(), /keep their own kind/);
			await asked.getByRole('button', { name: 'cancel' }).click();
			assert.equal(await page.locator(`${BASICS} [data-verb="occur"]`).getAttribute('aria-checked'), 'true');
			await page.locator(`${BASICS} [data-verb="start"]`).click();
			await asked.getByRole('button', { name: 'change kind' }).click();
			await page.locator(`${BASICS} [data-verb="start"][aria-checked="true"]`).waitFor();
			await page.locator(`${W} [data-back-to-page]`).click();
			await page.locator(BASICS).waitFor({ state: 'detached' });
			await until(() => specOf(app), (s) => s.verb === 'start');

			// «rename»: its dry run, then the page on the new name.
			await page.locator(`${W} button[data-square]`).click();
			await page.locator(`${BASICS} .rename`).click();
			await ask.locator('input').fill('tea');
			await ask.getByRole('button', { name: 'rename' }).click();
			await page.locator('dialog.confirm').getByRole('button', { name: 'rename' }).click();
			await page.locator(`${W} [data-field-page="tea"]`).waitFor();
			assert.deepEqual(app.errors, []);
		},
		{ ...PHONE, home: 'fieldlist' }
	);
});

test('color, then symbol, then color again, and left: ONE setup, holding all three', async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			await opened(app);
			await page.locator(`${W} button[data-square]`).click();
			await page.locator(BASICS).waitFor();
			const seen = await app.spyOnRunner();
			await pick(page, "the field's color", 2);
			await pick(page, "the field's symbol", 3);
			await pick(page, "the field's color", 4);
			const color = await page.locator(`${BASICS} button[aria-label^="the field's color:"]`).getAttribute('data-color');
			const symbol = await page.locator(`${BASICS} button[aria-label^="the field's symbol:"]`).getAttribute('data-glyph');
			await page.locator(`${W} [data-back-to-page]`).click();
			await until(() => specOf(app), (s) => s.color === color && s.symbol === symbol);
			await app.idle();
			const setups = (await seen()).filter((argv) => argv[0] === 'setup' && argv.includes('--from-json'));
			assert.equal(setups.length, 1, `wrote ${setups.length} setups`);
			// The header draws it at once.
			await until(() => page.locator(`${W} button[data-square]`).innerText(), (t) => t === symbol);
			assert.deepEqual(app.errors, []);
		},
		{ ...PHONE, home: 'fieldlist' }
	);
});

test('an edit is kept across a reload before it was written', async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			await opened(app);
			await page.locator(`${W} button[data-square]`).click();
			await page.locator(BASICS).waitFor();
			await page.locator(`${BASICS} input.description`).fill('a cup of it');
			await app.reload();
			await until(() => specOf(app), (s) => s.description === 'a cup of it');
			assert.deepEqual(app.errors, []);
		},
		{ ...PHONE, home: 'fieldlist' }
	);
});
