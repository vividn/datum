// The setup tab (da-asgtm): premade and manual setup in one tab again. vividn,
// 2026-11-09: «combine the premade and setup tabs back into one tab, which
// makes it easy for new people to get going, but also experienced users to
// add new fields, edit existing fields». The premade tab had been the
// examples' own (da-36whg) since 11-05.
//
// So: a first visit's tabs read Home · Fields · Collect · Analyze · Sync; the
// fields widget's «+ new field» is every example under its theme, scrolling on
// its own, over «manual setup» at the widget's foot; a click presses its row and turns the
// foot into its preview, a second click turning it back (da_jc24mw53): its options, a day of it drawn by the
// CLI, and Start tracking, which sets it up as shown and goes to its page
// (da_pv312ken; newfield.test.mjs has its × and the page). Each example, so
// set up, is a field the bar logs.
//
// The examples are premade.toml's, compiled into the CLI (da-rky8h): read here
// as the page reads them, `setup --premade --json`, through the same wasm.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { File as MemFile, OpenFile, WASI } from '../src/lib/vendor/browser_wasi_shim/index.js';
import { sharedApp, startApp, stopApp, withApp } from './support/app.mjs';
import { DESKTOP, PHONE } from './support/layout.mjs';
import { W, declared, leaveField, openField } from './support/field.mjs';
import { resolveLibAsSource } from './support/libhook.mjs';
import { exec } from './support/process.mjs';
import { until } from './support/until.mjs';
import { VERBS, chosen } from '../src/lib/track.ts';

resolveLibAsSource();
const { Sink } = await import('../src/lib/wasiFs.ts');
/** premade.toml, as `setup --premade --json` prints it from the wasm the page runs. */
const { themes: THEMES, examples: EXAMPLES } = (() => {
	const module = new WebAssembly.Module(readFileSync(new URL('../src/lib/wasm/datum-cli.wasm', import.meta.url)));
	const [stdout, stderr] = [new Sink(), new Sink()];
	const wasi = new WASI(['datum', 'setup', '--premade', '--json'], ['TZ=UTC'], [new OpenFile(new MemFile([])), stdout, stderr], { debug: false });
	assert.equal(exec(module, wasi), 0, stderr.text());
	return JSON.parse(stdout.text());
})();

before(startApp);
after(stopApp);

const SETUP = '.host[data-widget="fieldlist"]';
const row = (page, field) => page.locator(`${SETUP} button.row[data-example="${field}"]`);
/** The preview, in the widget's foot. */
const PREVIEW = '.preview:has([data-preview])';
const front = (page) => page.evaluate(() => window.datum.layout.current().root.tabs[window.datum.layout.current().root.active].layout);
/** The preview's band once the CLI has drawn `field` in it. */
const drawn = (page, field) => page.locator(`${PREVIEW} .band svg g.field[data-field="${field}"]`);

/** The presets, from a first visit's welcome, its catalog read. */
async function toSetup(page) {
	await page.evaluate(() => void window.datum.field());
	await until(() => front(page), (name) => name === 'fieldlist');
	await page.locator(`${SETUP} [data-example]`).first().waitFor();
}

describe('a first visit', () => {
	// vividn, 2026-11-10 (da-thlic): «can we get that "manual setup" section more like in the design? Right now it is just a lone button».
	for (const [device, size] of [['desktop', DESKTOP], ['phone', PHONE]]) {
		test(`on a ${device}, manual setup is a card at the widget's foot: its heading, a name and its button on one row, and no recent fields`, async () => {
			await withApp(async (app) => {
				const { page } = app;
				await toSetup(page);
				const card = page.locator(`${SETUP} form.manual`);
				assert.equal(await card.locator('h3').innerText(), 'MANUAL SETUP');
				assert.equal(await card.locator('.recent').count(), 0);
				const ground = await card.evaluate((el) => [getComputedStyle(el).backgroundColor, getComputedStyle(el).borderTopWidth]);
				const raised = await page.evaluate(() => {
					const probe = document.body.appendChild(Object.assign(document.createElement('i'), { style: 'background: var(--raised)' }));
					const color = getComputedStyle(probe).backgroundColor;
					probe.remove();
					return color;
				});
				assert.deepEqual(ground, [raised, '1px']);
				const box = (sel) => card.locator(sel).evaluate((el) => el.getBoundingClientRect().toJSON());
				const [name, button] = [await box('input.field'), await box('button.setup')];
				assert.ok(button.left >= name.right && button.top < name.bottom, 'the button is not at the right of the name');
				// vividn, 2026-12-14 (da_jc24mw53): «Let's remove recents on the manual setup»; and the card is under the catalog.
				await app.run(['moment', 'tea']);
				await app.redraw();
				await app.idle();
				assert.equal(await page.locator(`${SETUP} [data-recent], ${SETUP} .recent`).count(), 0);
				assert.ok((await card.evaluate((el) => el.getBoundingClientRect().top)) >= (await page.locator(`${SETUP} .catalog`).evaluate((el) => el.getBoundingClientRect().bottom)), 'the card is not under the catalog');
				assert.deepEqual(app.errors, []);
			}, { ...size, home: null, desk: null });
		});
	}

	// vividn, 2026-12-14 (da_jc24mw53): «move the manual setup section to the bottom of the screen, the list of presets
	// scrolls independently. if you select a preset, the manual setup section turns into preset dialog, rather than a
	// modal popping up. It can get bigger to do this. The preset in the list get highlighted. Tapping it again close
	// the preset dialog, revealing the manual setup section again».
	for (const [device, size] of [['desktop', DESKTOP], ['phone', PHONE]])
		test(`on a ${device}, the catalog scrolls over a foot that stays put; a preset tap presses its row and opens its preview there, a second tap gives manual setup back`, async () => {
			await withApp(async (app) => {
				const { page } = app;
				await toSetup(page);
				const [catalog, card, preview] = [page.locator(`${SETUP} .catalog`), page.locator(`${SETUP} form.manual`), page.locator(PREVIEW)];
				const rect = (loc) => loc.evaluate((el) => el.getBoundingClientRect().toJSON());
				const body = page.locator(SETUP).locator('.body').first();
				// The page and the pane stay; the catalog scrolls, the card with its foot at the widget's.
				const [before, bodyBox] = [await rect(card), await rect(body)];
				assert.ok(Math.abs(before.bottom - bodyBox.bottom) < 12, `the card's foot ${before.bottom} is not the widget's ${bodyBox.bottom}`);
				assert.ok(await catalog.evaluate((el) => el.scrollHeight > el.clientHeight), 'the catalog does not overflow its box');
				await catalog.evaluate((el) => (el.scrollTop = el.scrollHeight));
				assert.ok((await catalog.evaluate((el) => el.scrollTop)) > 0, 'the catalog did not scroll');
				assert.equal(await body.evaluate((el) => el.scrollTop), 0, 'the pane scrolled, not the catalog');
				assert.deepEqual(await rect(card), before, 'the card moved as the catalog scrolled');
				await catalog.evaluate((el) => (el.scrollTop = 0));

				// No preview before a tap; a tap presses the row and the foot is its preview, no dialog, no manual card.
				assert.equal(await preview.count(), 0);
				await row(page, 'weight').click();
				await page.locator(`${PREVIEW} [data-preview="weight"]`).waitFor();
				assert.equal(await row(page, 'weight').getAttribute('aria-pressed'), 'true');
				assert.equal(await page.locator('dialog[open]').count(), 0);
				assert.equal(await card.isVisible(), false);
				const [shown, catalogBox] = [await rect(preview), await rect(catalog)];
				assert.ok(shown.top >= catalogBox.bottom - 1, 'the preview is not under the catalog');
				assert.ok(Math.abs(shown.bottom - bodyBox.bottom) < 12, `the preview's foot ${shown.bottom} is not the widget's ${bodyBox.bottom}`);
				assert.ok(shown.height <= (bodyBox.height * 2) / 3 + 1, `the preview takes ${shown.height} of ${bodyBox.height}`);
				assert.ok(await catalog.isVisible());
				// Past two-thirds the foot scrolls: the day is drawn at its height, not squeezed.
				await drawn(page, 'weight').waitFor();
				assert.equal(Math.round((await rect(page.locator(`${PREVIEW} .band`))).height), 110);
				// And its buttons stay in it, whatever scrolls.
				assert.ok((await rect(page.locator(`${PREVIEW} button.start`))).bottom <= shown.bottom, 'Start tracking is below the foot');
				// Another row swaps it; the same row again closes it, and manual setup is back.
				await row(page, 'medication').click();
				await page.locator(`${PREVIEW} [data-preview="medication"]`).waitFor();
				assert.equal(await row(page, 'weight').getAttribute('aria-pressed'), 'false');
				await row(page, 'medication').click();
				await preview.waitFor({ state: 'detached' });
				assert.equal(await row(page, 'medication').getAttribute('aria-pressed'), 'false');
				await card.waitFor();
				assert.deepEqual(await rect(card), before);
				assert.deepEqual(app.errors, []);
			}, { ...size, home: null, desk: null });
		});

	test('opens Home · Fields · Collect · Analyze · Sync, and setup lists every example under its theme, icon and name', async () => {
		await withApp(async (app) => {
			const { page } = app;
			assert.deepEqual(await page.locator('.root-bar [role="tab"]').allInnerTexts(), ['Home', 'Fields', 'Collect', 'Analyze', 'Sync']);
			await toSetup(page);
			// «manual setup» is under the catalog.
			await page.locator(`${SETUP} form.manual`).waitFor();
			const shown = await page.locator(`${SETUP} section[data-theme]`).evaluateAll((all) =>
				all.map((s) => [s.dataset.theme, [...s.querySelectorAll('[data-example]')].map((e) => e.dataset.example)])
			);
			assert.deepEqual(shown, THEMES.map((theme) => [theme, EXAMPLES.filter((e) => e.theme === theme).map((e) => e.field)]));
			// A row is its icon in its color and its name: no description, no kind.
			const rgb = (hex) => `rgb(${[1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)).join(', ')})`;
			const rows = await page.locator(`${SETUP} [data-example]`).evaluateAll((all) =>
				all.map((b) => [b.querySelector('.icon').textContent, getComputedStyle(b.querySelector('.icon')).color, b.textContent.trim()])
			);
			const listed = THEMES.flatMap((theme) => EXAMPLES.filter((e) => e.theme === theme));
			assert.deepEqual(rows, listed.map((e) => [e.symbol, rgb(e.color), `${e.symbol} ${e.field}`]));
			// No preview until a click; one draws its day.
			assert.equal(await page.locator(PREVIEW).count(), 0);
			await row(page, listed[0].field).click();
			await drawn(page, listed[0].field).waitFor();
			// The chores kit is offered beside the chores.
			assert.equal(await page.locator(`${SETUP} section[data-theme="home & chores"] button.install`).count(), 1);
			assert.deepEqual(app.errors, []);
		}, { ...DESKTOP, home: null, desk: null });
	});

	test("weight's preview: lbs or kg, its label shown or not on the day the CLI draws, and nothing written", async () => {
		await withApp(async (app) => {
			const { page } = app;
			await toSetup(page);
			await row(page, 'weight').click();
			const weight = EXAMPLES.find((e) => e.field === 'weight');
			await page.locator(`${PREVIEW} [data-preview="weight"]`).waitFor();
			assert.match(await page.locator(`${PREVIEW} .kind`).innerText(), /● MOMENT/);
			assert.deepEqual(await page.locator(`${PREVIEW} [data-choice]`).allInnerTexts(), Object.keys(weight.choices));
			// The day's weighing, its value printed above it while the label is shown.
			const label = page.locator(`${PREVIEW} .band svg text.point-label`);
			await drawn(page, 'weight').waitFor();
			await until(() => label.allTextContents(), (t) => t.length === 1);
			await page.locator(`${PREVIEW} [data-label]`).click();
			await until(() => label.count(), (n) => n === 0);
			await page.locator(`${PREVIEW} [data-label]`).click();
			await page.locator(`${PREVIEW} [data-choice="kg"]`).click();
			assert.equal(await page.locator(`${PREVIEW} [data-choice="kg"]`).getAttribute('aria-pressed'), 'true');

			await app.idle();
			assert.deepEqual(await app.allEntries(), []);
			assert.deepEqual(app.errors, []);
		}, { ...DESKTOP, home: null, desk: null });
	});

	test('on a phone the presets stand in two columns, and a tap opens the preview in the foot, nothing written', async () => {
		await withApp(async (app) => {
			const { page } = app;
			await toSetup(page);
			// Two columns on a phone, and no preview until a tap.
			const lefts = await page.locator(`${SETUP} section[data-theme="body"] [data-example]`).evaluateAll((all) => new Set(all.map((b) => Math.round(b.getBoundingClientRect().left))).size);
			assert.equal(lefts, 2);
			assert.equal(await page.locator(`${PREVIEW}`).count(), 0);
			await row(page, 'medication').click();
			await page.locator(`${PREVIEW} [data-preview="medication"]`).waitFor();
			await row(page, 'medication').click();
			await page.locator(`${PREVIEW}`).waitFor({ state: 'detached' });
			await app.idle();
			assert.deepEqual(await app.allEntries(), []);
			assert.deepEqual(app.errors, []);
		}, { ...PHONE, home: null });
	});

	test("menstruation's other kind is one of its options, and Start tracking makes it that kind", async () => {
		await withApp(async (app) => {
			const { page } = app;
			await toSetup(page);
			await row(page, 'menstruation').click();
			const menstruation = EXAMPLES.find((e) => e.field === 'menstruation');
			const [own, each] = [menstruation.kind, menstruation.as[0].kind];
			assert.deepEqual(await page.locator(`${PREVIEW} [data-variant]`).evaluateAll((all) => all.map((b) => b.dataset.variant)), [own, each]);
			await page.locator(`${PREVIEW} [data-variant="${each}"]`).click();
			await page.locator(`${PREVIEW} button.start`).click();
			await page.locator(`${W} [data-field-page="menstruation"]`).waitFor();
			assert.equal(JSON.parse((await app.run(['setup', 'menstruation', '--json'])).stdout).verb, 'allday');
			assert.deepEqual(app.errors, []);
		}, { ...DESKTOP, home: null, desk: null });
	});

	test('Start tracking sets weight up as shown, its label and place included, in one command', async () => {
		await withApp(async (app) => {
			const { page } = app;
			await toSetup(page);
			await row(page, 'weight').click();
			await page.locator(`${PREVIEW} [data-choice="kg"]`).click();
			await page.locator(`${PREVIEW} button.start`).click();
			await page.locator(`${W} [data-field-page="weight"]`).waitFor();
			const spec = JSON.parse((await app.run(['setup', 'weight', '--json'])).stdout);
			const kg = EXAMPLES.find((e) => e.field === 'weight').choices.kg;
			assert.deepEqual([spec.labels, spec.keys, spec.y, spec.symbol_scale], [kg.labels, kg.spec.keys, kg.spec.y, kg.spec.symbol_scale]);
			const listed = JSON.parse((await app.run(['fields', '--json'])).stdout);
			assert.equal(listed.find((f) => f.field === 'weight')?.ignored, false, 'weight is not tracked');
			// One command: one undo takes back the whole set up.
			assert.equal((await app.run(['undo'])).code, 0);
			assert.deepEqual(await app.allEntries(), []);
			assert.deepEqual(app.errors, []);
		}, { ...DESKTOP, home: null, desk: null });
	});
});

test('the chores kit button shows what the kit brings; cancel installs nothing, install installs it and opens its chores tab', async () => {
	await withApp(async (app) => {
		const { page } = app;
		const kits = async () => (await app.run(['kit', 'list'])).stdout;
		await toSetup(page);
		const install = page.locator(`${SETUP} button.install`);
		const dialog = page.locator('dialog.confirm');
		await install.click();
		await dialog.waitFor();
		assert.match(await dialog.innerText(), /chores/, 'the dry run is not shown');
		await dialog.getByRole('button', { name: 'cancel', exact: true }).click();
		await dialog.waitFor({ state: 'detached' });
		await app.idle();
		assert.doesNotMatch(await kits(), /chores/);

		await install.click();
		await dialog.getByRole('button', { name: 'install', exact: true }).click();
		await dialog.waitFor({ state: 'detached' });
		await until(kits, (listed) => /^chores\s/m.test(listed));
		await until(() => front(page), (name) => name === 'chores');
		assert.deepEqual(app.errors, []);
	}, { ...DESKTOP, home: null, desk: null });
});

/** A line the bar logs each example with, once it is saved, the data that line stores, and the state where it stores one. */
const LOGGED = {
	sleep: ['sleep', null],
	weight: ['weight 160', { lbs: 160 }],
	water: ['water 250', { ml: 250 }],
	medication: ['medication ibuprofen 200mg', { name: 'ibuprofen', dose: '200mg' }],
	headache: ['headache', null],
	shower: ['shower', null],
	menstruation: ['menstruation', null],
	sitting: ['sitting', null],
	coffee: ['coffee', null],
	meal: ['meal food=toast', { food: 'toast' }],
	alcohol: ['alcohol', null],
	cigarette: ['cigarette', null],
	cannabis: ['cannabis', null],
	mood: ['mood -- -3', { level: -3 }],
	emotion: ['emotion calm tired', { words: ['calm', 'tired'] }],
	energy: ['energy 7', { level: 7 }],
	run: ['run 5', { distanceKm: 5 }],
	workout: ['workout swim', null],
	steps: ['steps 8000', null, 8000],
	work: ['work', null],
	project: ['project datum', null],
	meeting: ['meeting', null],
	activity: ['activity meeting', null],
	room: ['room kitchen', null],
	environment: ['environment train', null],
	laundry: ['laundry', null],
	plants: ['plants', null],
	makebed: ['makebed', null],
	dishes: ['dishes', null],
	trash: ['trash', null],
	vacuum: ['vacuum', null],
	phone: ['phone', null],
	screentime: ['screentime', null],
	watch: ['watch dune', null],
	reading: ['reading dune', null],
	floss: ['floss', null],
	stretch: ['stretch', null],
	vitamins: ['vitamins', null],
	person: ['person vr520 vremya', { id: 'vr520', name: 'vremya' }],
	place: ['place rosa Rosa Kastanienallee', { id: 'rosa', name: 'Rosa', address: 'Kastanienallee' }],
	book: ['book dune Dune Herbert', { id: 'dune', title: 'Dune', author: 'Herbert' }],
	movie: ['movie dune Dune 2021', { id: 'dune', title: 'Dune', year: 2021 }],
	series: ['series severance Severance 2', { id: 'severance', title: 'Severance', season: 2 }],
	word: ['word correr es verb run', { id: 'correr', lang: 'es', pos: 'verb', meaning: 'run' }]
};

describe('each example', () => {
	const shared = sharedApp(DESKTOP);

	test('has a line the bar logs it with', () => assert.deepEqual(Object.keys(LOGGED).sort(), EXAMPLES.map((e) => e.field).sort()));

	for (const example of EXAMPLES.map((e) => chosen(e, Object.keys(e.choices ?? {})[0]))) {
		test(`${example.field} is set up as its preview says, in one command, a field the bar logs`, async () => {
			await shared.solo(async (app) => {
				const { page } = app;
				await openField(page);
				await page.locator(`${W} button.row[data-example="${example.field}"]`).click();
				await page.locator(`${PREVIEW} [data-preview="${example.field}"]`).waitFor();
				const { spec } = example;

				// ONE `setup F --track` with the whole of it (da-2pbvd).
				const before = (await app.echoes()).length;
				await page.locator(`${PREVIEW} button.start`).click();
				await page.locator(`${W} [data-field-page="${example.field}"]`).waitFor();
				const echoes = (await app.echoes()).slice(before);
				assert.equal(echoes.length, 1, `one command, not a stream: ${echoes.join(' | ')}`);
				assert.equal(declared(echoes[0]).line, `setup ${example.field} --from-json --track`);
				// What it stores is the example's spec, its place and mood's faces included.
				const shown = JSON.parse((await app.run(['setup', example.field, '--json'])).stdout);
				for (const key of ['verb', 'color', 'symbol', 'allowed_states', 'state_colors', 'state_lookup_field', 'never_false', 'symbol_by', 'y', 'height', 'symbol_scale', 'keys'])
					assert.deepEqual(shown[key], spec[key], key);
				await leaveField(page);
				await page.evaluate(() => window.datum.bar.pills().forEach((p) => window.datum.bar.removePill(p.id)));

				// A working field: the bar logs one entry of it.
				const [line, data, state] = LOGGED[example.field];
				await app.clock.forward(1000);
				await app.submit(line);
				assert.deepEqual(app.errors, []);
				const logged = (await app.entries()).filter((e) => e.field === example.field);
				assert.equal(logged.length, 1, JSON.stringify(await app.allEntries()));
				if (data) assert.deepEqual(logged[0].data, data);
				// An all-day entry's count is its state, on the day (da-uykff).
				if (state !== undefined) assert.equal(logged[0].state, state);

				// Undo takes back the entry, and one more the field whole.
				for (const _ of [1, 2]) assert.equal((await app.run(['undo'])).code, 0);
				assert.match((await app.run(['setup', example.field, '--json'])).stdout, /No spec defined/);
				assert.deepEqual(await app.allEntries(), []);
			});
		});
	}
});
