// The fields widget (da_efcuavj2), the Fields destination: every field alphabetical with its count and
// last entry, the input bar filtering it and running nothing (da_8yxtotzd), presets under their header, and the one button at the
// foot, each of whose words opens the setup widget its own way.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { fieldNamed } from './support/field.mjs';
import { DESKTOP, PHONE } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const W = '.host[data-widget="fieldlist"]';

test('every field alphabetical, its count and last entry; the input bar filters and runs nothing; each button opens the setup form in its place', async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			// The tally held: until it answers, a row claims no count.
			await page.evaluate(async () => {
				await window.datum.runQuiet(['tail']);
				window.__tally = new Promise((r) => (window.__releaseTally = r));
				const previous = window.datum.setRunner((argv, ...rest) =>
					argv[0] === 'count' ? window.__tally.then(() => previous(argv, ...rest)) : previous(argv, ...rest)
				);
			});
			for (const argv of [
				['switch', 'mood', 'happy', '-y', '-t', '08:00'],
				['moment', 'coffee', '-yy', '-t', '09:00'],
				['moment', 'coffee', '-y', '-t', '09:00'],
				['start', 'reading', '-y', '-t', '20:00']
			])
				await app.run(argv);
			await app.redraw();
			const rows = page.locator(`${W} button.row[data-field]`);
			await page.locator(`${W} button.row[data-field="reading"]`).waitFor();
			assert.deepEqual(await rows.evaluateAll((all) => all.map((b) => b.dataset.field)), ['coffee', 'mood', 'reading']);
			const about = (f) => page.locator(`${W} button.row[data-field="${f}"] .about`).innerText();
			assert.equal(await about('coffee'), 'MOMENT', 'a count shown before the tally read it');
			await page.evaluate(() => window.__releaseTally());
			await until(() => about('coffee'), (t) => /\d/.test(t));
			// The kind, the count and how long ago the last was (a day and some hours, at the held clock).
			assert.deepEqual((await about('coffee')).match(/^MOMENT\D+(\d+)\D+(\d+)/)?.slice(1), ['2', '1']);
			assert.deepEqual((await about('mood')).match(/^CHANGE\D+(\d+)\D+(\d+)/)?.slice(1), ['1', '1']);

			const front = () => page.evaluate(() => window.datum.layout.current().root.tabs[window.datum.layout.current().root.active].layout);
			// The form takes the list's place in the widget (da_zv4oi7r4), and its ‹ gives it back.
			const back = async () => {
				await page.locator(`${W} [data-back-from-setup]`).click();
				await page.locator(`${W} [data-back-from-setup]`).waitFor({ state: 'detached' });
				assert.equal(await front(), 'fieldlist');
			};
			const button = page.locator(`${W} button.track`);
			// The input bar is the list's filter (da_8yxtotzd): shown, saying so, and the widget has no box of its own.
			const line = page.locator('.prompt-bar input');
			assert.ok(await line.isVisible(), 'no input bar on Fields');
			assert.match(await line.getAttribute('placeholder'), /filter fields/);
			assert.equal(await page.locator(`${W} input`).count(), 0, 'a second text box');
			const empty = await button.innerText();

			// Typing narrows, under its header, and lists the presets holding it that are not tracked.
			const seen = await app.spyOnRunner();
			await line.fill('co');
			assert.deepEqual(await rows.evaluateAll((all) => all.map((b) => b.dataset.field)), ['coffee']);
			assert.deepEqual(await page.locator(`${W} h4`).allInnerTexts().then((h) => h.map((t) => t.match(/\d+/g).join())), ['1,3', '1']);
			assert.deepEqual(await page.locator(`${W} [data-preset]`).evaluateAll((all) => all.map((b) => b.dataset.preset)), ['alcohol']);
			assert.match(await button.innerText(), /\bco$/);
			assert.equal(await button.getAttribute('data-edit'), null);
			// A filter is no command line: ↑ recalls no history over it, and a space completes nothing.
			await line.press('ArrowUp');
			assert.equal(await line.inputValue(), 'co');
			await line.press('End');
			await line.press('Space');
			assert.equal(await line.inputValue(), 'co ');
			await line.fill('co');
			await line.press('Escape');
			await app.idle();
			assert.deepEqual(await seen(), [], 'the line ran a command');

			// An exact name edits it, whatever its case.
			await line.fill('Mood');
			assert.match(await button.innerText(), /\bmood$/);
			assert.equal(await button.getAttribute('data-edit'), 'mood');
			await button.click();
			await until(() => fieldNamed(page), (f) => f === 'mood');
			await back();
			// Setup left mood's pill, and the pill is the page Fields shows (da_69ufnlrt): its ‹ Fields is the list.
			await page.locator(`${W} [data-field-page="mood"] .back`).click();

			// A name of no field: Enter is the button, manual setup, the name filled in, nothing written.
			await line.fill('sleep');
			assert.match(await button.innerText(), /\bsleep$/);
			assert.equal(await button.getAttribute('data-edit'), null);
			await line.press('Enter');
			await until(() => fieldNamed(page), (f) => f === 'sleep');
			assert.equal(JSON.parse((await app.run(['fields', '--json'])).stdout).some((f) => f.field === 'sleep'), false, 'sleep was made');
			await back();

			// A preset: setup with its preview in the foot.
			await line.fill('slee');
			await page.locator(`${W} [data-preset="sleep"]`).click();
			await page.locator('.host[data-widget="fieldlist"] [data-preview="sleep"]').waitFor();
			await back();

			// Nothing typed: setup with nothing chosen.
			await line.fill('');
			assert.equal(await button.innerText(), empty);
			await button.click();
			await page.locator('.host[data-widget="fieldlist"] h3', { hasText: 'What do you want to track?' }).waitFor();
			assert.equal(await page.locator('.host[data-widget="fieldlist"] [data-preview]').count(), 0);
			assert.deepEqual(app.errors, []);
		},
		{
			...PHONE,
			home: 'fieldlist',
			// A recall history for ↑ to bring back, were the filter still a command line.
			prepare: (context) =>
				context.addInitScript(() => localStorage.setItem('datum.repl.v1', JSON.stringify({ scrollback: [], history: ['moment recalled'] })))
		}
	);
});

test('a field with no symbol shows its kind’s glyph, the CLI’s; a symbol set wins (da_2phqitig)', async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			const kinds = { a: ['moment', '●'], b: ['on/off', '▬'], c: ['change', '▨'], d: ['record', '¢'], e: ['allday', '▤'] };
			for (const [field, [kind]] of Object.entries(kinds)) await app.run(['setup', field, '--kind', kind]);
			await app.run(['setup', 'f', '--kind', 'on/off', '--symbol', '◆']);
			await app.redraw();
			await page.locator(`${W} button.row[data-field="f"]`).waitFor();
			// A change's ▨ is drawn, its label the character (da_1ktj8m9m).
			const glyphs = await page.locator(`${W} button.row[data-field] .glyph`).evaluateAll((els) => els.map((e) => e.querySelector('svg')?.getAttribute('aria-label') ?? e.textContent));
			assert.deepEqual(glyphs, [...Object.values(kinds).map(([, g]) => g), '◆']);
			assert.deepEqual(app.errors, []);
		},
		{ ...PHONE, home: 'fieldlist' }
	);
});

test('a change with no symbol draws ▨ outlined in its color, striped in its states’ in order; a symbol set draws itself (da_1ktj8m9m)', async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			await app.run(['setup', 'c', '--kind', 'change', '--states', 'r,g,b', '--color', '#808080', '--state-color', 'r=#ff0000', '--state-color', 'g=#00ff00', '--state-color', 'b=#0000ff']);
			await app.run(['setup', 's', '--kind', 'change', '--states', 'r,g', '--symbol', '◆']);
			await app.redraw();
			const mark = page.locator(`${W} button.row[data-field="c"] .glyph > svg`);
			const drawn = () =>
				mark.evaluate((svg) => ({
					outline: getComputedStyle(svg.querySelector('[data-outline]')).stroke,
					stripes: [...svg.querySelectorAll('[data-stripe]')].map((r) => r.getAttribute('fill'))
				}));
			await mark.waitFor();
			assert.deepEqual(await drawn(), { outline: 'rgb(128, 128, 128)', stripes: ['#ff0000', '#00ff00', '#0000ff'] });
			await app.run(['setup', 'c', '--state-color', 'g=#ffff00']);
			await app.redraw();
			await until(drawn, (d) => d.stripes[1] === '#ffff00');
			const own = page.locator(`${W} button.row[data-field="s"] .glyph`);
			assert.equal(await own.locator('svg').count(), 0);
			assert.equal(await own.innerText(), '◆');
			assert.deepEqual(app.errors, []);
		},
		{ ...PHONE, home: 'fieldlist' }
	);
});

// A short list sits at the pane's foot under a finger, near the thumbs, and at its top under a mouse (da_s0h6rbnq).
for (const [where, device] of [
	['foot', PHONE],
	['top', DESKTOP]
])
	test(`filtered to two, the fields sit at the list's ${where} (${where === 'foot' ? 'coarse' : 'fine'} pointer, da_s0h6rbnq)`, async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				for (const f of ['zqa', 'zqb', 'mood', 'reading', 'walk']) await app.run(['setup', f, '--kind', 'moment']);
				await app.redraw();
				await page.locator(`${W} button.row[data-field="zqb"]`).waitFor();
				// The widget's own line, or the input bar where it filters the list (da_8yxtotzd).
				const own = page.locator(`${W} input.filter`);
				await ((await own.count()) ? own : page.locator('.prompt-bar input')).fill('zq');
				const rows = page.locator(`${W} button.row[data-field]`);
				await until(() => rows.count(), (n) => n === 2);
				const list = await page.locator(`${W} .list`).boundingBox();
				const first = await rows.first().boundingBox();
				const last = await rows.last().boundingBox();
				const gap = list.y + list.height - (last.y + last.height);
				if (where === 'foot') assert.ok(Math.abs(gap) <= 4, `the last row ends ${gap}px above the list's foot`);
				else {
					assert.ok(first.y - list.y < 40, `the first row starts ${first.y - list.y}px under the list's top`);
					assert.ok(gap > 100, 'the short list sits at the foot under a mouse');
				}
				assert.deepEqual(app.errors, []);
			},
			{ ...device, home: 'fieldlist' }
		);
	});
