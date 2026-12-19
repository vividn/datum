// A field's spec is edited in a PLACE (da-hbrfg): «a modal asks; a place is
// a tab». The place is the field widget's (da-fu29p), ONE tab whatever the
// field — opened beside the tab you were on, put on another field where it
// stands, closed when left. The tab tests run on a phone, where a place is a
// tab whatever a desktop comes to open it as (da-jozgv).

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { ON_COLLECT, sharedApp, startApp, stopApp, withApp } from './support/app.mjs';
import { DESKTOP, PHONE, rootTab } from './support/layout.mjs';
import { FIELD_FORM, NAMING, leaveField, openField, pickImage, setupCommand, setupCommands } from './support/field.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

/** The root tabs' layouts, in order: a tab's word is its destination's (da_ny50xf4t), setup's «Fields». */
const rootTabs = (page) => page.locator('.root-bar [role="tab"]').evaluateAll((all) => all.map((b) => b.dataset.layout));

const shown = (page) => page.locator('.root-bar [role="tab"][aria-selected="true"]').evaluate((b) => b.dataset.layout);

const described = async (app, field) => JSON.parse((await app.run(['setup', field, '--json'])).stdout).description;

describe('the spec place, on a phone', () => {
	const phone = sharedApp(PHONE);

	test('opens beside the tab you were on, one tab for every field, and back closes it', async () => {
		await phone.solo(async (app) => {
			const { page } = app;
			await app.run(['track', 'mood', '--verb', 'switch']);
			await app.run(['track', 'tea', '--verb', 'occur']);
			const was = await rootTabs(page);

			await openField(page, 'mood');
			await until(() => shown(page), (t) => t === 'fieldlist');
			// Last, just left of More (da_1519fev6).
			const beside = [...was, 'fieldlist'];
			assert.deepEqual(await rootTabs(page), beside);
			assert.equal((await page.locator(`${FIELD_FORM} h2`).innerText()).trim(), 'mood');

			// The same field again is the same tab, and whoever opened it first
			// is answered — nothing is left waiting (canary on #360).
			const first = page.evaluate(() => window.datum.field('mood'));
			await page.locator(FIELD_FORM).waitFor();
			await page.evaluate(() => void window.datum.field('mood'));
			assert.equal(await first, null);
			await page.locator(FIELD_FORM).waitFor();
			assert.deepEqual(await rootTabs(page), beside, 'a second open made a second tab');

			// And another field is that tab too, put on it where it stands.
			await page.evaluate(() => void window.datum.field('tea'));
			await until(async () => (await page.locator(`${FIELD_FORM} h2`).allInnerTexts()).join().trim(), (t) => t === 'tea');
			assert.deepEqual(await rootTabs(page), beside, 'a second field made a second tab');

			await page.goBack();
			await until(() => shown(page), (t) => t !== 'fieldlist');
			assert.deepEqual(await rootTabs(page), [...was, 'fieldlist'], 'left, the place stays (da_1519fev6)');
			assert.equal(await page.locator(FIELD_FORM).count(), 0);
		});
	});

	// da-hda4j: Save is a save point, and leaving saves what is not saved yet.
	test('Save saves in one `setup F` and stays; leaving returns and saves the rest', async () => {
		await phone.solo(async (app) => {
			const { page } = app;
			await app.run(['track', 'tea', '--verb', 'occur']);
			const was = await rootTabs(page);

			const { saved } = await openField(page, 'tea');
			await page.locator(`${FIELD_FORM} input.description`).fill('green');
			await setupCommand(page);
			const result = await saved;
			assert.equal(result.code, 0, result.stderr);
			assert.match(result.argv.join(' '), /^setup tea --from-json /);
			const sent = JSON.parse(result.argv[result.argv.indexOf('--from-json') + 1]);
			assert.equal(sent.description, 'green', 'what Save sent');
			assert.equal(await described(app, 'tea'), 'green');
			assert.equal(await shown(page), 'fieldlist', 'Save left the place');
			// The form is read again from the save: a save point, with nothing to save.
			await until(() => setupCommands(page), (c) => c[0].join() === 'save,false');

			await page.locator(`${FIELD_FORM} input.description`).fill('black');
			await leaveField(page);
			await until(() => shown(page), (t) => t !== 'fieldlist');
			assert.deepEqual(await rootTabs(page), [...was, 'fieldlist'], 'left, the place stays (da_1519fev6)');
			await until(() => described(app, 'tea'), (d) => d === 'black');
		});
	});
});

// A typed `setup F` is the person going there themselves (da-29s6c): only a
// hold on a field, then the setup command, BRINGS them (da-wz84y), so Save
// stays wherever the line opened the widget — its place, or the setup layout
// kept behind the tab in front (da-tajsm) — and nothing decides it by timing.
describe('a typed `setup F`', () => {
	/**
	 * Save the description `words` and see that it stayed: the person's own
	 * commands, their cancel grayed, and the form still there once it saved.
	 */
	async function saveStays(app, words) {
		const { page } = app;
		assert.deepEqual((await setupCommands(page)).find(([name]) => name === 'cancel'), ['cancel', false], 'brought');
		await page.locator(`${FIELD_FORM} input.description`).fill(words);
		await setupCommand(page);
		await until(() => described(app, 'tea'), (d) => d === words);
		assert.equal(await shown(page), 'fieldlist', 'Save left');
		assert.equal((await page.locator(`${FIELD_FORM} h2`).innerText()).trim(), 'tea');
	}

	test('opening its place: Save stays, and leaving returns', async () => {
		await withApp(async (app) => {
			const { page } = app;
			await app.run(['track', 'tea', '--verb', 'occur']);
			const was = await rootTabs(page);
			await app.submit('setup tea');
			await until(() => shown(page), (t) => t === 'fieldlist');
			await saveStays(app, 'green');
			await leaveField(page);
			await until(() => shown(page), (t) => t !== 'fieldlist');
			assert.deepEqual(await rootTabs(page), [...was, 'fieldlist'], 'left, the place stays (da_1519fev6)');
		}, PHONE);
	});

	test('the fields layout kept behind: the form opens there, and Save stays', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				await app.run(['track', 'tea', '--verb', 'occur']);
				await rootTab(page, 'fieldlist').click();
				await until(() => shown(page), (t) => t === 'fieldlist');
				await rootTab(page, 'collect').click();
				await until(() => shown(page), (t) => t === 'collect');
				// Kept behind, the fields widget: its list, the form not yet open there.
				await page.locator('.tab-body.behind .host[data-widget="fieldlist"] button.track').waitFor({ state: 'attached' });
				// Typed in the bar, which collect's page has; its CLI widget, where `submit` waits for the echo, it has not.
				await page.locator('.prompt-bar input').fill('setup tea');
				await page.locator('.prompt-bar input').press('Enter');
				await until(() => shown(page), (t) => t === 'fieldlist');
				await until(async () => (await page.locator(`${FIELD_FORM} h2`).allInnerTexts()).join().trim(), (t) => t === 'tea');
				await saveStays(app, 'green');
				assert.deepEqual(app.errors, []);
			},
			{ ...PHONE, home: ON_COLLECT }
		);
	});
});

// A refusal is the CLI's to make (da-45wgz: an icon over 4 kB), and the
// place keeps what was typed so it can be put right rather than lost.
describe('a refused save', () => {
	const phone = sharedApp(PHONE);

	test('answers with the refusal and keeps the place open with the edits', async () => {
		await phone.solo(async (app) => {
			const { page } = app;
			await app.run(['track', 'tea', '--verb', 'occur']);
			const was = await rootTabs(page);

			const { saved } = await openField(page, 'tea');
			await page.locator(`${FIELD_FORM} input.description`).fill('green');
			const big = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1"><path d="${'M0 0'.repeat(1200)}"/></svg>`;
			await pickImage(page, 'big.svg', big);
			await setupCommand(page);
			const result = await saved;
			assert.notEqual(result.code, 0);
			assert.match(result.stderr, /at most 4 kB/);

			assert.equal(await shown(page), 'fieldlist', 'the refusal left the place');
			assert.equal(await page.locator(`${FIELD_FORM} input.description`).inputValue(), 'green', 'the edit was lost');
			assert.equal(await described(app, 'tea'), null, 'the refusal wrote');

			await leaveField(page);
			await until(() => shown(page), (t) => t !== 'fieldlist');
			assert.deepEqual(await rootTabs(page), [...was, 'fieldlist'], 'left, the place stays (da_1519fev6)');
			assert.equal(await described(app, 'tea'), null, 'a refused save was written on leaving');
		});
	});
});

// On a desktop a place is a modal (da-jozgv): the same widget, the same form.
describe('the spec place, on a desktop', () => {
	const desktop = sharedApp(DESKTOP);

	test('opens in the place modal, and Save saves and answers; closing it leaves', async () => {
		await desktop.solo(async (app) => {
			const { page } = app;
			await app.run(['track', 'tea', '--verb', 'occur']);
			const was = await rootTabs(page);

			const { saved } = await openField(page, 'tea');
			const modal = page.locator('dialog.sheet[data-place="fieldlist"]');
			await modal.locator(`${FIELD_FORM} h2`).waitFor();
			assert.equal((await modal.locator(`${FIELD_FORM} h2`).innerText()).trim(), 'tea');
			assert.deepEqual(await rootTabs(page), was, 'a desktop opened a tab');

			await modal.locator(`${FIELD_FORM} input.description`).fill('green');
			await setupCommand(page);
			const result = await saved;
			assert.equal(result.code, 0, result.stderr);
			assert.equal(await described(app, 'tea'), 'green');
			await leaveField(page);
			await modal.waitFor({ state: 'detached' });
		});
	});
});

describe('the field widget in a pane', () => {
	const desktop = sharedApp(DESKTOP);

	test('«fields» picks the field, which is edited where it stands', async () => {
		await desktop.solo(async (app) => {
			const { page } = app;
			// Through the bar, as a person would, so the fields it offers have it.
			await app.submit('track tea --verb occur');
			const was = await rootTabs(page);
			const tab = await page.evaluate(() => window.datum.layout.current().root.tabs[0].content.children[0].tabs[0].id);
			await page.evaluate((tab) => window.datum.shell.widgetInto(tab, 'fieldlist'), tab);
			const pane = page.locator('section.pane[data-title="fields"]');
			await pane.locator('button.track').click();

			await pane.locator('button.track-something').click();
			await page.locator(`${NAMING} button[data-chip="tea"]`).click();
			await pane.locator(`${FIELD_FORM} h2`).waitFor();
			assert.equal((await pane.locator(`${FIELD_FORM} h2`).innerText()).trim(), 'tea');
			await pane.locator(`${FIELD_FORM} input.description`).fill('green');
			await setupCommand(page);
			await until(() => described(app, 'tea'), (d) => d === 'green');

			// No place to leave: the pane keeps the form, read again from the save.
			assert.deepEqual(await rootTabs(page), was);
			await until(() => pane.locator(`${FIELD_FORM} input.description`).inputValue(), (v) => v === 'green');
		});
	});
});
