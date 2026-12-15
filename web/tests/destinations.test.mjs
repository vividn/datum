// The root tabs are a bar of destinations (da_ny50xf4t): at the foot of a phone, a rail down a wide screen,
// More always last. What More opens is on the bar until it is left, and a tap on it there keeps it over a
// reload. Home shows no input bar. A device's own root tabs stay, and it is given Sync.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { ready, startApp, stopApp, withApp } from './support/app.mjs';
import { DESKTOP, PHONE, keepRoot, more, rootMenuButton, rootTab } from './support/layout.mjs';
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
				await more(page, 'Settings');
				await until(() => bar(page), (b) => b.includes('Settings'));
				assert.equal((await bar(page)).at(-1), 'More', 'More is last');
				assert.ok(!(await openList(page)).includes('settings'), 'not kept until asked');
				await rootMenuButton(page).filter({ hasText: 'Settings' }).waitFor();
				await keepRoot(page);
				await until(() => openList(page), (names) => names.includes('settings'));
				await page.reload();
				await ready(page);
				const after = await bar(page);
				assert.ok(after.includes('Settings'), `kept over a reload: ${after}`);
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

// da_fm0azkyp, vividn, 2026-12-14: «rather than opening the widget box have it open a menu right above. Show available
// layouts … (but not those that already exist in the bar), each one should show its icon and name».
for (const [screen, device] of [
	['phone', PHONE],
	['desktop', DESKTOP]
])
	test(`More opens a menu right above it of the layouts not on the bar, each with its icon; one picked opens as a preview (${screen})`, () =>
		withApp(
			async ({ page }) => {
				await until(() => bar(page), (b) => b.length === 6);
				const items = async () => {
					await page.locator('nav.root-bar[aria-busy="false"] button.more').click();
					const menu = page.getByRole('menu');
					await menu.waitFor();
					// The saved layouts are read as it opens.
					await page.locator('nav.root-bar[aria-busy="false"]').waitFor();
					const [box, more] = [await menu.boundingBox(), await page.locator('nav.root-bar button.more').boundingBox()];
					assert.ok(box.y + box.height <= more.y + 1, `the menu ends at ${box.y + box.height}, More starts at ${more.y}`);
					assert.equal(await page.locator('dialog.chooser').count(), 0, 'More opened the chooser');
					const rows = await menu.getByRole('menuitem').evaluateAll((all) =>
						all.map((b) => ({ word: b.textContent.trim(), icon: !!b.querySelector('svg.icon path')?.getAttribute('d') }))
					);
					await page.keyboard.press('Escape');
					await menu.waitFor({ state: 'detached' });
					return rows;
				};
				const layouts = ['CLI', 'Docs', 'Backups', 'Settings'].map((word) => ({ word, icon: true }));
				assert.deepEqual(await items(), [...layouts, { word: '+ New layout', icon: false }]);

				// Analyze and Account & Sync, closed, are offered again, in their place.
				for (const layout of ['dayview', 'sync']) {
					const at = await page.evaluate((l) => window.datum.shell.rootTabs(window.datum.layout.current()).findIndex((t) => t.layout === l), layout);
					await page.evaluate((at) => window.datum.shell.close(at), at);
				}
				await until(() => bar(page), (b) => b.length === 4);
				assert.deepEqual((await items()).map((r) => r.word), ['Analyze', 'Account & Sync', 'CLI', 'Docs', 'Backups', 'Settings', '+ New layout']);

				// A saved layout whose word is a shipped one's is listed too, saying it is saved.
				await page.evaluate(() =>
					window.datum.layouts.saveLayout({ version: 1, name: 'Docs', root: { id: 'd', tabs: [{ id: 'd-tab', content: { id: 'd-w', kind: 'tail', settings: {} } }], active: 0, bar: { edge: 'top', align: 'start' } } })
				);
				assert.deepEqual((await items()).slice(-3), [{ word: 'Settings', icon: true }, { word: 'Docs (saved)', icon: true }, { word: '+ New layout', icon: false }]);

				await more(page, 'Docs');
				await rootTab(page, 'docs').and(page.locator('[aria-selected="true"]')).waitFor();
				assert.match(await rootTab(page, 'docs').getAttribute('class'), /\bpreview\b/);
				assert.ok(!(await openList(page))?.includes('docs'), 'a preview is kept nowhere');
				assert.ok(!(await items()).some((r) => r.word === 'Docs'), 'More offers the layout on the bar');
			},
			{ ...device, home: null }
		));
