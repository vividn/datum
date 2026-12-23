// A field made in the fields widget (da_pv312ken), vividn, 2026-12-22: «when selecting a prebuilt field, let's just
// remove the "configure" button, it leads to the old setup widget … if you hit "start tracking", then stay in the
// fields widget and just go to that fields page … put an x on the popup», and of manual setup: «put a text input box
// that says "field name" to the left of the button, which then just says setup. It is disabled until you type in text
// / if the text you enter is identical to an existing field, it can say edit / route this "setup" button to the basics
// tab of the not yet existing field, where you can choose the color etc. to create the field, the user selects the
// kind, which creates the field and dumps you to the main view for that field in the fields widget».

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { BASICS, W, color, leaveField, openField, specOf } from './support/field.mjs';
import { DESKTOP, PHONE } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const pill = (page) => page.evaluate(() => window.datum.bar.pills().find((p) => p.kind === 'field')?.text ?? null);
const front = (page) => page.evaluate(() => window.datum.layout.current().root.tabs[window.datum.layout.current().root.active].layout);
const ON_FIELDS = { ...PHONE, home: 'fieldlist' };
const names = async (app) => JSON.parse((await app.run(['fields', '--json'])).stdout).map((f) => f.field);
const PREVIEW = `${W} .preview`;
/** No form of old, and no dialog, on the page. */
const noForm = async (page) => assert.equal(await page.locator('.field-form [role="tab"], .field-form .verbs, dialog[open]').count(), 0);

/** «+ new field», from the list. */
async function toPresets(page) {
	await page.locator(`${W} button.track`).click();
	await page.locator(`${W} [data-example]`).first().waitFor();
}

test("a premade's preview: no Configure, a × that closes it, and Start tracking lands on the field's page, its pill set; tracked, its button opens the page", async () => {
	await withApp(async (app) => {
		const { page } = app;
		await toPresets(page);
		await page.locator(`${W} [data-example="weight"]`).click();
		await page.locator(`${PREVIEW} [data-preview="weight"]`).waitFor();
		assert.equal(await page.locator(`${PREVIEW} .configure`).count(), 0);
		assert.deepEqual(await page.locator(`${PREVIEW} .acts button`).allInnerTexts(), ['Start tracking']);

		// The ×, in the top corner and a thumb's size, closes it as a second tap on its row does.
		const close = page.locator(`${PREVIEW} button.close`);
		const [x, box] = [await close.boundingBox(), await page.locator(PREVIEW).boundingBox()];
		assert.ok(x.width >= 44 && x.height >= 44, JSON.stringify(x));
		assert.ok(x.y - box.y < 12 && box.x + box.width - (x.x + x.width) < 12, `not in the corner: ${JSON.stringify([x, box])}`);
		await close.click();
		await page.locator(PREVIEW).waitFor({ state: 'detached' });
		assert.equal(await page.locator(`${W} [data-example="weight"]`).getAttribute('aria-pressed'), 'false');
		await page.locator(`${W} form.manual`).waitFor();

		await page.locator(`${W} [data-example="weight"]`).click();
		await page.locator(`${PREVIEW} button.start`).click();
		await page.locator(`${W} [data-field-page="weight"]`).waitFor();
		assert.equal(await pill(page), 'weight');
		assert.equal(await front(page), 'fieldlist');
		assert.equal((await specOf(app, 'weight')).verb, 'occur');
		await noForm(page);

		// A back is the list again, and the preset says the field is there.
		await page.goBack();
		await toPresets(page);
		await page.locator(`${W} [data-example="weight"]`).click();
		await page.locator(`${PREVIEW} .taken`).waitFor();
		assert.equal(await page.locator(`${PREVIEW} button.start`).count(), 0);
		await page.locator(`${PREVIEW} button.yours`).click();
		await page.locator(`${W} [data-field-page="weight"]`).waitFor();
		assert.equal(await pill(page), 'weight');
		assert.deepEqual(app.errors, []);
	}, ON_FIELDS);
});

test('manual setup is a name and a button: disabled with none, setup for a new name, edit for a field there is, Enter its press', async () => {
	await withApp(async (app) => {
		const { page } = app;
		await app.run(['moment', 'coffee', '-y', '-t', '09:00']);
		await app.redraw();
		await toPresets(page);
		const [card, name, button] = [page.locator(`${W} form.manual`), page.locator(`${W} form.manual input`), page.locator(`${W} form.manual button.setup`)];
		assert.deepEqual([await card.locator('h3').count(), await card.locator('p').count()], [1, 0]);
		assert.equal(await name.getAttribute('placeholder'), 'field name');
		const [n, b] = [await name.boundingBox(), await button.boundingBox()];
		assert.ok(n.x + n.width <= b.x && Math.abs(n.y - b.y) < 2, 'the button is not at the right of the box');
		for (const blank of ['', '   ']) {
			await name.fill(blank);
			assert.equal(await button.isDisabled(), true);
		}
		await name.fill('hike');
		assert.deepEqual([await button.innerText(), await button.isDisabled()], ['setup', false]);
		// A name nothing can log to: why, and the nearest one that works, a tap away.
		await name.fill('my hike:');
		assert.equal(await button.isDisabled(), true);
		await card.locator('.hint button').click();
		assert.equal(await button.isDisabled(), false);
		// A field there is, whatever its case.
		await name.fill('Coffee');
		assert.equal(await button.innerText(), 'edit');
		await name.press('Enter');
		await page.locator(`${W} [data-field-page="coffee"]`).waitFor();
		assert.equal(await pill(page), 'coffee');
		await noForm(page);
		assert.deepEqual(app.errors, []);
	}, ON_FIELDS);
});

test("setup opens the new field's Basics with nothing written; a color, then a kind, makes it in one command, on its page; one Undo takes it back", async () => {
	await withApp(async (app) => {
		const { page } = app;
		await app.run(['moment', 'coffee', '-y', '-t', '09:00']);
		await app.redraw();
		await toPresets(page);
		await page.locator(`${W} form.manual input`).fill('hike');
		await page.locator(`${W} form.manual button.setup`).click();
		await page.locator(BASICS).waitFor();
		assert.equal(await page.locator(`${BASICS} input.field`).inputValue(), 'hike');
		assert.equal(await page.locator(`${BASICS} [aria-checked="true"]`).count(), 0, 'a kind is chosen already');
		const seen = await app.spyOnRunner();
		const chosen = await color(page, 3);
		await page.locator(`${BASICS} input.description`).fill('up a hill');
		await app.idle();
		assert.deepEqual((await seen()).filter((argv) => argv[0] === 'setup'), [], 'written before its kind');
		assert.deepEqual(await names(app), ['coffee']);

		// The name is still to choose; one a field has would write over that field, so no kind takes it.
		await page.locator(`${BASICS} input.field`).fill('coffee');
		await page.locator(`${BASICS} [data-there]`).waitFor();
		assert.equal(await page.locator(`${BASICS} [data-verb]:enabled`).count(), 0);
		await page.locator(`${BASICS} input.field`).fill('walk');
		// The ? by the kinds goes to the docs, and its ‹ comes back to all that was filled in.
		await page.locator(`${BASICS} button.what`).click();
		await page.locator('.host[data-widget="docs"] button.back', { hasText: '‹ walk' }).click();
		await page.locator(BASICS).waitFor();
		assert.equal(await page.locator(`${BASICS} input.field`).inputValue(), 'walk');
		await page.locator(`${BASICS} [data-verb="start"]`).click();
		await page.locator(`${W} [data-field-page="walk"]`).waitFor();
		assert.equal(await pill(page), 'walk');
		const made = (await seen()).filter((argv) => argv[0] === 'setup' && argv.includes('--from-json'));
		assert.deepEqual(made.map((argv) => [argv[1], argv.at(-1)]), [['walk', '--track']]);
		const spec = await specOf(app, 'walk');
		assert.deepEqual([spec.color, spec.description, spec.verb], [chosen, 'up a hill', 'start']);
		assert.equal((await app.run(['undo'])).code, 0);
		assert.deepEqual(await names(app), ['coffee']);
		assert.deepEqual(app.errors, []);
	}, ON_FIELDS);
});

test("in a desktop's modal, the docs' ‹ from the ? by the kinds comes back to the new field as filled in", async () => {
	await withApp(async (app) => {
		const { page } = app;
		await openField(page, 'hike');
		await page.locator(`dialog[data-place="fieldlist"] ${BASICS}`).waitFor();
		const swatch = page.locator(`${BASICS} button[aria-label^="the field's color:"]`);
		const symbol = page.locator(`${BASICS} button[aria-label^="the field's symbol:"]`);
		const chosen = await color(page, 3);
		await symbol.click();
		await page.locator(`${BASICS} .picker [role="option"]`).nth(3).click();
		const drawn = await symbol.getAttribute('aria-label');
		await page.locator(`${BASICS} input.description`).fill('up a hill');
		await page.locator(`${BASICS} input.field`).fill('walk');
		await page.locator(`${BASICS} button.what`).click();
		await page.locator('dialog[data-place="docs"] button.back', { hasText: '‹ walk' }).click();
		await page.locator(BASICS).waitFor();
		assert.deepEqual(
			[await page.locator(`${BASICS} input.field`).inputValue(), await swatch.getAttribute('data-color'), await symbol.getAttribute('aria-label'), await page.locator(`${BASICS} input.description`).inputValue()],
			['walk', chosen, drawn, 'up a hill']
		);
		assert.deepEqual(app.errors, []);
	}, DESKTOP);
});

test("leaving a new field's Basics before a kind leaves no field, and nothing for the next load to write", async () => {
	await withApp(async (app) => {
		const { page } = app;
		await toPresets(page);
		await page.locator(`${W} form.manual input`).fill('hike');
		await page.locator(`${W} form.manual input`).press('Enter');
		await page.locator(BASICS).waitFor();
		await color(page, 3);
		await page.locator(`${W} [data-back-from-setup]`).click();
		await page.locator(BASICS).waitFor({ state: 'detached' });
		await app.reload();
		await app.idle();
		assert.deepEqual(await names(app), []);
		assert.deepEqual(app.errors, []);
	}, ON_FIELDS);
});

for (const [device, options] of [['a phone', PHONE], ['a desktop', DESKTOP]])
	test(`on ${device} every door opens the presets, a field's page or a new one's Basics, never a form: setup typed, with a name or none, and a bare track refused`, async () => {
		await withApp(async (app) => {
			const { page } = app;
			await app.run(['moment', 'coffee', '-y', '-t', '09:00']);
			await app.redraw();
			// Not `submit`: a line that opens the widget echoes nothing until a kind is chosen.
			const type = async (line) => {
				await page.locator('.prompt-bar input').fill(line);
				await page.locator('.prompt-bar input').press('Enter');
			};
			const at = (sel) => page.locator(`:is(${W}, dialog[data-place="fieldlist"]):not(.beside *, .behind *) ${sel}`).first().waitFor();
			await type('setup');
			await at('form.manual');
			await leaveField(page);
			await type('setup coffee');
			await at('[data-field-page="coffee"]');
			await noOldForm(page);
			await leaveField(page);
			await page.evaluate(() => window.datum.bar.removePill(window.datum.bar.pills()[0].id));
			// `setup F` and the CLI's «which kind?» refusal, on a name of no field.
			for (const [line, name, verb] of [['setup tea', 'tea', 'occur'], ['track nap', 'nap', 'start']]) {
				await type(line);
				await at(`[data-basics] input.field`);
				assert.equal(await page.locator('[data-basics]:not(.beside *, .behind *) input.field').inputValue(), name);
				await noOldForm(page);
				await page.locator(`[data-basics]:not(.beside *, .behind *) [data-verb="${verb}"]`).click();
				await at(`[data-field-page="${name}"]`);
				assert.equal((await specOf(app, name)).verb, verb);
				await leaveField(page);
				await page.evaluate(() => window.datum.bar.removePill(window.datum.bar.pills()[0].id));
			}
			assert.deepEqual(app.errors.filter((e) => !/is new/.test(e)), []);
		}, options);
	});
const noOldForm = async (page) => assert.equal(await page.locator('.field-form [role="tab"], .field-form .verbs').count(), 0);
