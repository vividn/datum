// A field's page header and its basics (da_b6sqpx7k). vividn, 2026-12-16: «put the symbol inside of a bigger square
// that is obviously tappable. That expands the header to fill the screen, and you can rename the field, change the
// symbol, color, and description … maybe we put an extra "rename" button at this stage, before the field name is
// editable», «move the data type (e.g. MOMENT) beneath the field name», and of saving: «nudging the y position 3
// times in a row shouldn't be 3 separate entries, but rather get saved when you navigate away from the page or
// after a timeout», and since da_xf1obsvv only when it is left (fieldsave.test.mjs).

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { contrast } from './support/contrast.mjs';
import { PHONE } from './support/layout.mjs';
import { until } from './support/until.mjs';
import { VERBS } from '../src/lib/track.ts';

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
			const setups = (await seen()).filter((argv) => argv[0] === 'setup' && argv.includes('--color'));
			assert.deepEqual(setups, [['setup', 'coffee', '--color', color, '--symbol', symbol]]);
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

// da_bcxqqszq, vividn, 2026-12-22: «the kind icon in the header should be the color of the field … the kind selector
// should be the field color … make sure that all text and icons are legible», «if the field name would wrap …
// make the font size a bit smaller», «ALLDAY should be one word», «remove the "saved as you go." message», «remove
// the app accent color on the main action button».
test("at 375 wide a field's page and basics are in its color, legible, the name on one line", async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			// Light, mid, a green whose YIQ ink would be white at 1.9:1, dark, and all but the page's ground.
			const FIELDS = { cigarette: '#ffe680', walk: '#2a7fd0', tea: '#20df20', wine: '#5a1010', night: '#0b0b1a' };
			for (const [field, color] of Object.entries(FIELDS))
				assert.equal((await app.run(['setup', field, '--kind', field === 'walk' ? 'allday' : 'moment', '--color', color, '--track'])).code, 0);
			await app.redraw();

			/** Each `sel`'s computed `props` inside the widget, and whether its text is one line. */
			const looks = (sel) =>
				page.locator(`${W} ${sel}`).evaluateAll((all) =>
					all.map((el) => {
						const { color, backgroundColor, borderTopColor, boxShadow } = getComputedStyle(el);
						const range = document.createRange();
						range.selectNodeContents(el);
						const lines = new Set([...range.getClientRects()].map((r) => Math.round(r.top))).size;
						return { color, backgroundColor, borderTopColor, boxShadow, lines, mark: getComputedStyle(el, '::before').color };
					})
				);
			const [accent, ground, raised] = await page.evaluate(() => {
				const probe = document.body.appendChild(document.createElement('i'));
				const all = ['--accent', '--ground', '--raised'].map((t) => ((probe.style.color = `var(${t})`), getComputedStyle(probe).color));
				probe.remove();
				return all;
			});
			const reads = (ink, on, least, what) => assert.ok(contrast(ink, on) >= least, `${what}: ${ink} on ${on} is ${contrast(ink, on).toFixed(2)}:1`);

			for (const [field, hex] of Object.entries(FIELDS)) {
				const rgb = `rgb(${[1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)).join(', ')})`;
				const own = ['cigarette', 'walk', 'tea'].includes(field);
				await page.locator(`${W} button.row[data-field="${field}"]`).click();
				await page.locator(`${W} [data-field-page="${field}"]`).waitFor();

				const [glyph] = await looks('header .kind .glyph');
				if (own) assert.equal(glyph.color, rgb, `${field}: the header's kind icon is not the field's color`);
				assert.notEqual(glyph.color, accent, field);
				reads(glyph.color, ground, 3, `${field}'s kind icon`);
				reads((await looks('header .kind'))[0].color, ground, 4.5, `${field}'s kind label`);
				reads((await looks('[data-square]'))[0].color, (await looks('[data-square]'))[0].backgroundColor, 3, `${field}'s symbol`);
				assert.equal((await looks('h3'))[0].lines, 1, `${field} wraps on its page`);

				const [button] = await looks('[data-primary] button');
				assert.equal(button.backgroundColor, rgb, `${field}'s action button`);
				assert.notEqual(button.borderTopColor, accent, `${field}'s action button is outlined in the accent`);
				assert.equal(button.boxShadow, 'none');
				if (own) assert.equal(button.borderTopColor, rgb, `${field}'s action button is its color alone`);
				reads(button.borderTopColor, ground, 3, `${field}'s action button's edge`);
				reads(button.mark, rgb, 3, `${field}'s action button's mark`);
				for (const { color } of await looks('[data-log] .name')) reads(color, ground, 4.5, `${field}'s action's name`);

				await page.locator(`${W} [data-square]`).click();
				await page.locator(`${W} [data-verb][aria-checked="true"]`).waitFor();
				assert.equal((await looks('h2'))[0].lines, 1, `${field} wraps in the basics`);
				assert.equal((await looks('header .kind .glyph'))[0].color, glyph.color);
				const [picked] = await looks('[data-verb][aria-checked="true"]');
				assert.equal(picked.borderTopColor, glyph.color, `${field}'s chosen kind`);
				for (const { color } of await looks('[data-verb] span')) reads(color, raised, color === glyph.color ? 3 : 4.5, `${field}'s kind selector`);
				if (field === 'walk') assert.match(await page.locator(`${W} header .kind`).innerText(), /ALLDAY$/);
				assert.doesNotMatch(await page.locator(W).innerText(), /saved as you go/i);
				await page.locator(`${W} [data-back-to-page]`).click();
				if (field === 'walk') {
					await page.locator(`${W} [data-configure="basics"]`).click();
					await page.locator(`${W} [data-section="basics"] > *`).first().waitFor();
					assert.doesNotMatch(await page.locator(W).innerText(), /saved as you go/i);
					await page.locator(`${W} [data-back-to-page]`).click();
				}
				await page.locator(`${W} [data-field-page] .back`).click();
			}
			assert.deepEqual(app.errors, []);
		},
		{ ...PHONE, viewport: { width: 375, height: 667 }, resize: true, home: 'fieldlist' }
	);
});

// da_4w7f0v9y, vividn, 2026-12-22: «remove the "(no state)" thing on the description of MOMENT (and likwise the other
// parentheticals …)», «next to the kind header in the basics section, we put a ? that links to the docs».
const LINES = [
	'a point in time',
	'events that start and stop',
	'transition through distinct states',
	'values with no time attached',
	'single value for an entire day'
];

test("the kinds say vividn's five lines, in the basics and in `help setup`", async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			await opened(app);
			await page.locator(`${W} button[data-square]`).click();
			await page.locator(`${BASICS} .verb`).first().waitFor();
			assert.deepEqual(await page.locator(`${BASICS} .verb .line`).allInnerTexts(), LINES);
			assert.doesNotMatch(await page.locator(`${BASICS} .verbs`).innerText(), /[()]/);
			const help = (await app.run(['help', 'setup'])).stdout;
			for (const { what, line } of VERBS) assert.match(help, new RegExp(`^  ${what.replace(' ', '')} +${line}  `, 'm'));
			assert.deepEqual(app.errors, []);
		},
		{ ...PHONE, home: 'fieldlist' }
	);
});

test("the ? by the kind header opens the docs at the kinds, docs open already or not, and ‹ returns to the basics", async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			await opened(app);
			await page.locator(`${W} button[data-square]`).click();
			const docs = page.locator('.host[data-widget="docs"] > section');
			for (const already of [false, true]) {
				await page.locator(BASICS).getByRole('button', { name: 'what the kinds are' }).click();
				// The heading under the docs' own row, its ‹ on the screen, and the moment's picture whole on the screen.
				const seen = () =>
					docs.evaluate((s) => {
						const top = (sel) => s.querySelector(sel)?.getBoundingClientRect();
						const [h, img, nav] = [top('#kinds-of-data'), top('img[alt^="coffee"]'), top('.docs-nav')];
						if (!h || !img || !nav) return null;
						const body = s.querySelector('article').parentElement.getBoundingClientRect();
						return { heading: h.top - nav.bottom, back: nav.top >= body.top - 1, left: Math.round(body.left), picture: img.height > 0 && img.top >= body.top && img.bottom <= body.bottom };
					});
				await docs.locator('#kinds-of-data').waitFor();
				await until(seen, (at) => at && at.left >= 0 && at.left < 40 && at.heading >= -1 && at.heading < 40 && at.back && at.picture);
				await docs.locator('button.back', { hasText: '‹ coffee' }).click();
				await until(
					() => page.locator(BASICS).evaluate((b) => Math.round(b.getBoundingClientRect().left)),
					(left) => left >= 0 && left < 40
				);
				await page.locator('[role="tab"][aria-selected="true"]', { hasText: 'Fields' }).first().waitFor();
				assert.equal(await page.locator(BASICS).count(), 1, `docs open already: ${already}`);
			}
			assert.deepEqual(app.errors, []);
		},
		{ ...PHONE, home: 'fieldlist' }
	);
});
