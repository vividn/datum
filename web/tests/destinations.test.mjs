// The root tabs are a bar of destinations (da_ny50xf4t): at the foot of a phone, a rail down a wide screen,
// More always last. What More opens is on the bar until it is left, and a tap on it there keeps it over a
// reload. Home shows no input bar. A device's own root tabs stay, and it is given Sync.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { ready, startApp, stopApp, withApp } from './support/app.mjs';
import { DESKTOP, PHONE, keepRoot, more, rootMenuButton, rootTab, swipe } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

/** The bar's buttons, in order: each destination's word, then More. */
const bar = (page) =>
	page.locator('nav.root-bar').evaluate((nav) =>
		[...nav.querySelectorAll('[role="tab"], .more')].map((b) => b.querySelector('.word')?.textContent.replace('•', '').trim())
	);

const openList = (page) => page.evaluate(() => JSON.parse(localStorage.getItem('datum.layout.root.v1') ?? 'null')?.names);

for (const [screen, device] of [
	['phone', PHONE],
	['desktop', DESKTOP]
])
	test(`a first visit's destinations, More last, and a tap keeping one over a reload (${screen})`, () =>
		withApp(
			async ({ page }) => {
				await until(() => bar(page), (b) => b.length === 6);
				assert.deepEqual(await bar(page), ['Home', 'Fields', 'Collect', 'Analyze', 'Account & Sync', 'More']);
				assert.equal(
					await page.locator('nav.root-bar').evaluate((nav) => getComputedStyle(nav).flexDirection),
					screen === 'phone' ? 'row' : 'column'
				);
				// `DATUM_SHOTS=<dir>` keeps the bar as drawn, Home and then Collect, for a reviewer's eyes.
				const shoot = async (name) =>
					process.env.DATUM_SHOTS && (await page.screenshot({ path: `${process.env.DATUM_SHOTS}/destinations-${screen}-${name}.png` }));
				await shoot('home');
				await rootTab(page, 'collect').click();
				await rootTab(page, 'collect').and(page.locator('[aria-selected="true"]')).waitFor();
				await shoot('collect');
				await more(page, 'settings');
				await until(() => bar(page), (b) => b.includes('settings'));
				assert.equal((await bar(page)).at(-1), 'More', 'More is last');
				assert.ok(!(await openList(page)).includes('settings'), 'not kept until asked');
				await rootMenuButton(page).filter({ hasText: 'settings' }).waitFor();
				await keepRoot(page);
				await until(() => openList(page), (names) => names.includes('settings'));
				await page.reload();
				await ready(page);
				const after = await bar(page);
				assert.ok(after.includes('settings'), `kept over a reload: ${after}`);
				assert.equal(after.at(-1), 'More', 'More is still last');
				await shoot('settings-kept');
			},
			{ ...device, home: null }
		));

test('Home shows no input bar; Collect does', () =>
	withApp(
		async ({ page }) => {
			const input = page.locator('.prompt-bar input');
			assert.equal(await input.isVisible(), false, 'no input bar on Home');
			await rootTab(page, 'collect').click();
			await input.waitFor();
			await rootTab(page, 'welcome').click();
			await input.waitFor({ state: 'hidden' });
		},
		{ ...PHONE, home: null }
	));

// da_fnhwvum4: Fields is laid out behind Home short by the input bar's room, so it lands without a jump, and
// the bar slides up into that room.
test('a swipe from Home to Fields moves nothing in Fields up or down once it is on', () =>
	withApp(
		async ({ page }) => {
			await page.evaluate(() => {
				const seen = (window.__fieldsBoxes = []);
				const look = () => {
					const box = document.querySelector('[data-widget="setup"]')?.closest('.tab-body.kept > *')?.getBoundingClientRect();
					if (box) seen.push([Math.round(box.top), Math.round(box.height)]);
					if (!window.__fieldsDone) requestAnimationFrame(look);
				};
				look();
			});
			const frame = await page.locator('main').boundingBox();
			await swipe(page, frame.x + frame.width * 0.8, frame.y + frame.height / 2, -frame.width * 0.6, 0);
			await rootTab(page, 'setup').and(page.locator('[aria-selected="true"]')).waitFor();
			await page.locator('.prompt-bar input').waitFor();
			await page.waitForTimeout(400);
			const seen = await page.evaluate(() => ((window.__fieldsDone = true), window.__fieldsBoxes));
			assert.ok(seen.length > 0, 'Fields was drawn');
			assert.deepEqual([...new Set(seen.map(String))], [String(seen[0])], 'one top and one height from its first frame');
		},
		{ ...PHONE, home: null }
	));

test("a device's own root tabs stay on the bar, and it is given Sync after dayview", () =>
	withApp(
		async ({ page }) => {
			await until(() => openList(page), (names) => names?.includes('sync'));
			assert.deepEqual(await openList(page), ['main', 'welcome', 'fieldlist', 'setup', 'collect', 'dayview', 'sync', 'nowview']);
			assert.equal((await bar(page)).at(-1), 'More');
		},
		{
			...DESKTOP,
			home: { names: ['main', 'welcome', 'setup', 'collect', 'dayview', 'nowview'], active: 0 },
			prepare: (context) =>
				context.addInitScript(() => localStorage.setItem('datum.layout.given.v1', JSON.stringify(['welcome', 'setup', 'collect', 'dayview'])))
		}
	));

/** The open tab's «Layout settings», stepped into. */
async function layoutSettings(page) {
	await rootMenuButton(page).click();
	await page.getByRole('menuitem', { name: 'Layout settings', exact: true }).click();
}

const openTab = (page) =>
	page.evaluate(() => {
		const { root } = window.datum.layout.current();
		return root.tabs[root.active];
	});

const saved = (page, name) => page.evaluate((name) => window.datum.layouts.loadLayout(name).then(() => true, () => false), name);

test("Layout settings: Name… saves under the new name and keeps the old save; an icon and the input bar held over a reload", () =>
	withApp(
		async ({ page }) => {
			const rename = async (to) => {
				await layoutSettings(page);
				await page.getByRole('menuitem', { name: 'Name…', exact: true }).click();
				const ask = page.locator('dialog.ask');
				await ask.locator('input').fill(to);
				await ask.getByRole('button', { name: 'save' }).click();
				await rootTab(page, to).waitFor();
			};
			// A built-in's name: a save of the reader's own, the built-in still in More.
			await rootTab(page, 'collect').click();
			await rootTab(page, 'collect').and(page.locator('[aria-selected="true"]')).waitFor();
			await rename('mine');
			assert.equal(await saved(page, 'mine'), true);
			// The reader's own, named again: the old save stays, for a page or device that has it open.
			await rename('ours');
			assert.deepEqual([await saved(page, 'mine'), await saved(page, 'ours')], [true, true]);

			await layoutSettings(page);
			await page.getByRole('menuitem', { name: 'Icon', exact: true }).click();
			assert.equal(await page.getByRole('menuitemradio', { name: 'default', exact: true }).getAttribute('aria-checked'), 'true');
			await page.getByRole('menuitemradio', { name: 'star', exact: true }).click();
			await until(() => openTab(page), (t) => t.icon === 'star');

			const input = page.locator('.prompt-bar input');
			await layoutSettings(page);
			await page.getByRole('menuitemcheckbox', { name: 'Input bar', exact: true }).click();
			await page.keyboard.press('Escape');
			await input.waitFor({ state: 'hidden' });

			await page.reload();
			await ready(page);
			const kept = await openTab(page);
			assert.deepEqual([kept.layout, kept.icon, kept.input], ['ours', 'star', false]);
			assert.equal(await input.isVisible(), false, 'the input bar is still off');

			await layoutSettings(page);
			await page.getByRole('menuitemcheckbox', { name: 'Input bar', exact: true }).click();
			await page.keyboard.press('Escape');
			await input.waitFor();
			assert.equal((await openTab(page)).input, undefined);
		},
		{ ...DESKTOP, home: null }
	));
