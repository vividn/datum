// The bar in the URL's #fragment (da_gb8m39zo). vividn, 2026-12-16: «if someone was on the field page for sleep
// and they refreshed that it should stay on that page for example. Time pills are probably not as important, but
// maybe should be too for consistency». So a reload keeps the field's page and every pill, time pills too.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { PHONE } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const W = '.host[data-widget="fieldlist"]';
const FIELDS = {
	...PHONE,
	prepare: (context) =>
		context.addInitScript(() => localStorage.setItem('datum.layout.root.v1', JSON.stringify({ names: ['fieldlist'], active: 0 })))
};
const fieldPill = (page) => page.evaluate(() => window.datum.bar.pills().flatMap((p) => (p.kind === 'field' ? [p.text] : [])));
const timePill = (page) => page.evaluate(() => window.datum.bar.pills().find((p) => p.kind === 'time')?.text ?? null);
/** The fragment the app has written. */
const fragment = async (page) => new URL(page.url()).hash;

/** A field picked in Fields: its page and its pill, before and after a reload. */
async function picks(app, field) {
	const { page } = app;
	await app.run(['moment', field, '-y', '-t', '09:00']);
	await app.redraw();
	await page.locator(`${W} button.row[data-field="${field}"]`).click();
	await page.locator(`${W} [data-field-page="${field}"]`).waitFor();
	await until(() => fieldPill(page), (p) => p.join() === field);
	await until(() => fragment(page), (h) => h !== '');
	await app.reload();
	await page.locator(`${W} [data-field-page="${field}"]`).waitFor();
	await until(() => fieldPill(page), (p) => p.join() === field);
}

test('a field’s page in Fields and its pill are there again after a reload', async () => {
	await withApp(async (app) => {
		await picks(app, 'sleep');
		assert.deepEqual(app.errors, []);
	}, FIELDS);
});

test('a field named with a space, a # and ü round-trips through a reload', async () => {
	await withApp(async (app) => {
		await picks(app, 'a b#ü');
		assert.deepEqual(app.errors, []);
	}, FIELDS);
});

test('a time pill is there again after a reload', async () => {
	await withApp(async (app) => {
		const { page } = app;
		await page.evaluate(() => window.datum.cursor.set(new Date(Date.now() - 86_400_000)));
		const pill = await until(() => timePill(page), (t) => t !== null);
		await until(() => fragment(page), (h) => h !== '');
		await app.reload();
		await until(() => timePill(page), (t) => t === pill);
		assert.deepEqual(app.errors, []);
	}, FIELDS);
});

test('a fragment naming a field this database lacks drops it quietly and keeps the rest; one that does not parse is replaced', async () => {
	await withApp(async (app) => {
		const { page } = app;
		await page.evaluate(() => window.datum.cursor.set(new Date(Date.now() - 86_400_000)));
		const pill = await until(() => timePill(page), (t) => t !== null);
		const held = JSON.parse(decodeURIComponent((await until(() => fragment(page), (h) => h !== '')).slice(1)));
		held.page = 'nowhere';
		held.bar.pills.push({ id: 'field', kind: 'field', text: 'nowhere' });
		const opens = async (hash) => {
			await page.evaluate((h) => history.replaceState(history.state, '', h), hash);
			await app.reload();
		};

		await opens(`#${encodeURIComponent(JSON.stringify(held))}`);
		await until(() => timePill(page), (t) => t === pill);
		await page.locator(`${W} .fields .list`).waitFor();
		await until(() => fieldPill(page), (p) => p.length === 0);
		await until(() => fragment(page), (h) => !decodeURIComponent(h).includes('nowhere'));
		assert.equal(await page.locator(`${W} [data-field-page]`).count(), 0);

		await opens('#not%20ours');
		await until(() => fragment(page), (h) => h === '');
		assert.equal(await timePill(page), null);
		assert.deepEqual(app.errors, []);
	}, FIELDS);
});
