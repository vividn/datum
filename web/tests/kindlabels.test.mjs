// A field kind's name, wherever datum.day shows it as a label, reads in capitals (da_oixmsfvj; vividn,
// 2026-12-16: «also data type should be capitalized for consistency: MOMENT ON/OFF, etc»): the Fields
// list's rows and presets, the setup home's preview and the field form's kind cards.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { FIELD_FORM, leaveField, nameField, openField } from './support/field.mjs';

before(startApp);
after(stopApp);

const LABELS = ['MOMENT', 'ON/OFF', 'CHANGE', 'RECORD', 'ALL DAY'];
const named = (text) => LABELS.find((l) => text.startsWith(l));

test('every kind label in the Fields list, the setup home and the kind cards is one of the five capitalized names', async () => {
	await withApp(async (app) => {
		const { page } = app;
		await openField(page);
		await nameField(page, 'thing');
		assert.deepEqual(await page.locator(`${FIELD_FORM} button.verb .name`).allInnerTexts(), LABELS, 'the kind cards');
		await leaveField(page);

		for (const argv of [
			['moment', 'coffee', '-y', '-t', '09:00'],
			['start', 'reading', '-y', '-t', '20:00'],
			['switch', 'mood', 'happy', '-y', '-t', '08:00'],
			['track', 'book', '--kind', 'record'],
			['allday', 'outside', '-y']
		])
			await app.run(argv);
		await app.redraw();

		await page.evaluate(() => window.datum.shell.open('fieldlist'));
		const W = '.host[data-widget="fieldlist"]';
		await page.locator(`${W} button.row[data-field="outside"]`).waitFor();
		const about = (f) => page.locator(`${W} button.row[data-field="${f}"] .about`).innerText();
		assert.deepEqual(
			await Promise.all(['coffee', 'reading', 'mood', 'book', 'outside'].map(async (f) => named(await about(f)))),
			LABELS,
			'the Fields list'
		);
		await page.locator('.prompt-bar input').fill('a');
		const presets = await page.locator(`${W} [data-preset] .about`).allInnerTexts();
		assert.ok(presets.length > 0);
		assert.deepEqual(presets.filter((t) => !named(t)), [], 'the presets');

		await page.evaluate(() => void window.datum.field());
		const rows = await page.locator('.host[data-widget="fieldlist"] button.row[data-example]').evaluateAll((all) => all.slice(0, 6).map((b) => b.dataset.example));
		for (const e of rows) {
			await page.locator(`.host[data-widget="fieldlist"] button.row[data-example="${e}"]`).click();
			const kind = (await page.locator(`.preview [data-preview="${e}"] .kind`).innerText()).replace(/^\S+\s+/, '');
			assert.ok(named(kind), `${e}'s preview: ${kind}`);
		}
	});
});
