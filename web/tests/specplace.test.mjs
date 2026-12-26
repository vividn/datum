// The fields widget is a PLACE where none is on the page (da-hbrfg): «a modal asks; a place is
// a tab». ONE tab whatever the field — opened beside the tab you were on, put on another field where it
// stands, closed when left. The tab tests run on a phone, where a place is a
// tab whatever a desktop comes to open it as (da-jozgv): there it is a modal the bar stays live beside
// (da-njt0f), vividn, 2026-11-12: «Bar live over setup».

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { ON_COLLECT, sharedApp, startApp, stopApp, withApp } from './support/app.mjs';
import { DESKTOP, PHONE, rootTab } from './support/layout.mjs';
import { BASICS, FIELD_FORM, W, leaveField, openField, pickImage, saveField, specOf } from './support/field.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

/** The root tabs' layouts, in order: a tab's word is its destination's (da_ny50xf4t). */
const rootTabs = (page) => page.locator('.root-bar [role="tab"]').evaluateAll((all) => all.map((b) => b.dataset.layout));

const shown = (page) => page.locator('.root-bar [role="tab"][aria-selected="true"]').evaluate((b) => b.dataset.layout);

const pageOf = (page, field) => page.locator(`${W} [data-field-page="${field}"]`);

describe('the fields place, on a phone', () => {
	const phone = sharedApp(PHONE);

	test('opens beside the tab you were on, one tab for every field, and back closes it', async () => {
		await phone.solo(async (app) => {
			const { page } = app;
			await app.run(['track', 'mood', '--verb', 'switch']);
			await app.run(['track', 'tea', '--verb', 'occur']);
			await app.redraw();
			const was = await rootTabs(page);

			await openField(page, 'mood');
			await until(() => shown(page), (t) => t === 'fieldlist');
			// Last, just left of More (da_1519fev6).
			const beside = [...was, 'fieldlist'];
			assert.deepEqual(await rootTabs(page), beside);
			await pageOf(page, 'mood').waitFor();

			// The same field again is the same tab, and another field is that tab too, put on it where it stands.
			for (const field of ['mood', 'tea']) {
				await page.evaluate((f) => void window.datum.field(f), field);
				await pageOf(page, field).waitFor();
				assert.deepEqual(await rootTabs(page), beside, 'a second open made a second tab');
			}
			await leaveField(page);
			await until(() => shown(page), (t) => t !== 'fieldlist');
			assert.deepEqual(await rootTabs(page), beside, 'left, the place stays (da_1519fev6)');

			// A new field asked for twice: whoever asked first is answered, nothing left waiting (canary on #360).
			const first = page.evaluate(() => window.datum.field('nap'));
			await page.locator(BASICS).waitFor();
			await page.evaluate(() => void window.datum.field('nap'));
			assert.equal(await first, null);
			await page.locator(BASICS).waitFor();
			await page.goBack();
			await until(() => page.locator(BASICS).count(), (n) => n === 0);
			assert.deepEqual(app.errors, []);
		});
	});

	// A refusal is the CLI's to make (da-45wgz: an icon over 4 kB): it writes nothing.
	test('an edit the CLI refuses writes nothing, and says so in the bar', async () => {
		await phone.solo(async (app) => {
			const { page } = app;
			await app.run(['track', 'tea', '--verb', 'occur']);
			await openField(page, 'tea', 'basics');
			await pickImage(page, 'big.svg', `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1"><path d="${'M0 0'.repeat(1200)}"/></svg>`);
			const result = await saveField(page);
			assert.notEqual(result.code, 0);
			assert.match(result.stderr, /at most 4 kB/);
			assert.equal((await specOf(app, 'tea')).icon, undefined, 'the refusal wrote');
		});
	});

	// da_vcv7l0p4: one slot for every field lost tea's refused image to mood's edit.
	test('a refused edit outlives an edit to another field and a reload: tried again, and shown to be corrected', async () => {
		await phone.solo(async (app) => {
			const { page } = app;
			for (const field of ['tea', 'mood']) await app.run(['track', field, '--verb', 'occur']);
			const held = () => page.evaluate(() => [JSON.parse(localStorage.getItem('datum-field-basics') ?? '[]')].flat().map((h) => h.argv[1]));
			const image = page.locator(`${FIELD_FORM} .tile[aria-label="the field's symbol: image"]`);
			await openField(page, 'tea', 'basics');
			await pickImage(page, 'big.svg', `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1"><path d="${'M0 0'.repeat(1200)}"/></svg>`);
			assert.notEqual((await saveField(page)).code, 0);

			await openField(page, 'mood', 'square');
			await page.locator(`${BASICS} input.description`).fill('how it is');
			assert.equal((await saveField(page)).code, 0);
			// Mood's goes once it is written, and tea's stays.
			await until(held, (h) => h.join() === 'tea');

			await app.reload();
			await openField(page);
			await until(() => page.evaluate(() => window.datum.bar.last()?.result?.stderr ?? ''), (said) => /at most 4 kB/.test(said));
			assert.deepEqual(await held(), ['tea']);

			// Shown in either form, where another edit joins it and taking it back drops it.
			await openField(page, 'tea', 'square');
			await page.locator(`${BASICS} input.description`).fill('green');
			assert.notEqual((await saveField(page)).code, 0);
			await openField(page, 'tea', 'basics');
			await image.click();
			await page.locator(`${FIELD_FORM} .picker [role="option"]`).first().click();
			await image.waitFor({ state: 'detached' });
			assert.equal((await saveField(page)).code, 0);
			const spec = await specOf(app, 'tea');
			assert.deepEqual([spec.icon, spec.description], [undefined, 'green']);
			await until(held, (h) => h.length === 0);

			// An older version's, a lone object its form can't show, is not dropped by opening the form.
			await page.evaluate(() => localStorage.setItem('datum-field-basics', JSON.stringify({ db: 'datum', argv: ['setup', 'mood', '--icon', 'x'] })));
			await openField(page, 'mood', 'square');
			await leaveField(page);
			assert.deepEqual(await held(), ['mood']);
			assert.deepEqual(app.errors, []);
		});
	});
});

// da-tajsm: a line typed on another tab brings the fields layout kept behind it.
test('a typed `setup F` with the fields layout kept behind opens its page there', async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			await app.run(['track', 'tea', '--verb', 'occur']);
			await app.redraw();
			await rootTab(page, 'fieldlist').click();
			await until(() => shown(page), (t) => t === 'fieldlist');
			await rootTab(page, 'collect').click();
			await until(() => shown(page), (t) => t === 'collect');
			await page.locator('.tab-body.behind .host[data-widget="fieldlist"] button.track').waitFor({ state: 'attached' });
			await page.locator('.prompt-bar input').fill('setup tea');
			await page.locator('.prompt-bar input').press('Enter');
			await until(() => shown(page), (t) => t === 'fieldlist');
			await pageOf(page, 'tea').waitFor();
			assert.deepEqual(app.errors, []);
		},
		{ ...PHONE, home: ON_COLLECT }
	);
});

describe('on a desktop: a modal, the bar live beside it', () => {
	const desktop = sharedApp(DESKTOP);
	const sheet = (page, place) => page.locator(`dialog.sheet[open][data-place="${place}"]`);
	const input = (page) => page.locator('.prompt-bar input');
	/** Whether the bar's box takes the focus: an inert one does not. */
	const live = (page) =>
		input(page).evaluate((el) => {
			el.focus();
			return document.activeElement === el;
		});

	test('the bar takes typing over it, and Escape in it closes it', async () => {
		await desktop.solo(async (app) => {
			const { page } = app;
			await app.run(['track', 'tea', '--verb', 'occur']);
			await openField(page, 'tea', 'square');
			assert.equal(await sheet(page, 'fieldlist').evaluate((d) => d.matches(':modal')), false, 'the sheet is modal');
			await input(page).click();
			await page.keyboard.type('tail tea');
			assert.equal(await input(page).inputValue(), 'tail tea');
			await input(page).fill('');
			await page.locator(`${BASICS} input.description`).focus();
			await page.keyboard.press('Escape');
			await sheet(page, 'fieldlist').waitFor({ state: 'detached' });
			assert.deepEqual(app.errors, []);
		});
	});

	// vremya on #2041: a sheet shown, not shown modal, leaves the page behind its veil focusable; so all but the bar is inert.
	test('with the fields sheet open, Tab reaches only the sheet and the bar, and nothing behind the veil takes the focus', async () => {
		await desktop.solo(async (app) => {
			const { page } = app;
			await app.run(['track', 'tea', '--verb', 'occur']);
			await openField(page, 'tea', 'square');
			const behind = page.locator('main button, .root-bar button').first();
			await behind.waitFor({ state: 'attached' });
			assert.equal(await behind.evaluate((el) => (el.focus(), document.activeElement === el)), false, 'a button behind the veil took the focus');

			await page.locator(`${BASICS} input.description`).focus();
			const where = new Set();
			for (let i = 0; i < 150; i++) {
				await page.keyboard.press('Tab');
				where.add(
					await page.evaluate(() => {
						const el = document.activeElement;
						if (!el || el === document.body) return 'nowhere';
						if (el.closest('dialog.sheet[data-place="fieldlist"]')) return 'sheet';
						if (el.closest('.prompt-bar')) return 'bar';
						return el.outerHTML.slice(0, 80);
					})
				);
			}
			assert.ok(where.has('sheet') && where.has('bar'), `Tab never reached both: ${[...where]}`);
			assert.deepEqual([...where].filter((w) => !['sheet', 'bar', 'nowhere'].includes(w)), [], 'Tab reached past the veil');
			// Closed by its ×.
			await sheet(page, 'fieldlist').locator('.sheet-head button.close').click();
			await sheet(page, 'fieldlist').waitFor({ state: 'detached' });
			assert.deepEqual(app.errors, []);
		});
	});

	test('another place\'s modal still makes the bar inert', async () => {
		await desktop.solo(async (app) => {
			const { page } = app;
			assert.equal(await live(page), true, 'the bar is inert with no modal');
			await page.evaluate(() => window.datum.shell.openPlace('docs'));
			await sheet(page, 'docs').waitFor();
			assert.equal(await sheet(page, 'docs').evaluate((d) => d.matches(':modal')), true);
			assert.equal(await live(page), false, 'the bar took the focus under the docs modal');
			await page.keyboard.press('Escape');
			await sheet(page, 'docs').waitFor({ state: 'detached' });
			assert.deepEqual(app.errors, []);
		});
	});
});
