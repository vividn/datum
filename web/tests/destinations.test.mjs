// The root tabs are a bar of destinations (da_ny50xf4t): at the foot of a phone, a rail down a wide screen,
// More always last. What More opens is on the bar until it is left, and a tap on it there keeps it over a
// reload. Home shows no input bar. A device's own root tabs stay, and it is given Sync.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { ready, startApp, stopApp, withApp } from './support/app.mjs';
import { DESKTOP, PHONE, applyButton, enterLayoutMode, keepRoot, modifyBar, more, rested, rootMenuButton, rootTab, swipe } from './support/layout.mjs';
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
				assert.deepEqual(await bar(page), ['Home', 'Fields', 'Collect', 'Analyze', 'Sync', 'More']);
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

// da_fnhwvum4, vividn, 2026-12-14: «The tabs should be prerendered at the correct height … the input bar slides up
// into place (quickly 200ms …)». Collect, swiped in from Fields (no input bar either), keeps one box from the first
// frame it shows to the last, and the bar slides up from under the page and down again.
test("a tab coming in front of one with no input bar is drawn at its height already, and the bar slides", () =>
	withApp(
		async ({ page }) => {
			const bar = page.locator('.prompt-bar');
			await rootTab(page, 'fieldlist').click();
			await rootTab(page, 'fieldlist').and(page.locator('[aria-selected="true"]')).waitFor();
			await rested(page, page.locator('main'), { tapped: true });
			// Each frame from here: the box of Collect's layout (the split its widget bar is in), however far a slide has
			// moved it across. Its tab's own box is not it: behind, that is padded as its frame is.
			// And each animation the bar starts, as it starts: a loaded runner can be past a 200ms one before it looks.
			await page.evaluate(() => {
				window.__slides = [];
				const animate = Element.prototype.animate;
				Element.prototype.animate = function (frames, timing) {
					if (this.matches('.prompt-bar')) window.__slides.push([frames.at(0).transform, timing.duration]);
					return animate.call(this, frames, timing);
				};
				window.__boxes = [];
				window.__sampling = true;
				const frame = () => {
					const body = document.querySelector('.host[data-widget="widgetbar"]')?.closest('.tab-body');
					const r = body?.querySelector(':scope > [data-split]')?.getBoundingClientRect();
					const seen = r && r.right > 0 && r.left < innerWidth && !body.matches('.behind:not(.beside)');
					if (seen) window.__boxes.push(`${Math.round(r.top)} ${Math.round(r.bottom)}`);
					if (window.__sampling) requestAnimationFrame(frame);
				};
				requestAnimationFrame(frame);
			});
			const main = await page.locator('main').boundingBox();
			await swipe(page, main.x + main.width * 0.85, main.y + main.height / 2, -250, 0);
			await rootTab(page, 'collect').and(page.locator('[aria-selected="true"]')).waitFor();
			await bar.waitFor();
			await rested(page, page.locator('main'));
			const boxes = await page.evaluate(() => ((window.__sampling = false), window.__boxes));
			assert.ok(boxes.length > 0, 'Collect was never on screen');
			assert.deepEqual([...new Set(boxes)], [boxes.at(-1)], 'Collect moved up or down as it came in');

			await rootTab(page, 'welcome').click();
			await bar.waitFor({ state: 'hidden' });
			assert.deepEqual(
				await page.evaluate(() => window.__slides),
				[['translateY(100%)', 200], ['none', 200]],
				'the bar slides up from under the page, then down'
			);
		},
		{ ...PHONE, home: null }
	));

// Its setup tab is gone into Fields (da_zv4oi7r4): the tab opens as Fields, in its place, once.
test("a device's own root tabs stay on the bar, its setup tab as Fields, and it is given Analyze and Sync at their places", () =>
	withApp(
		async ({ page }) => {
			await until(() => openList(page), (names) => names?.includes('sync'));
			assert.deepEqual(await openList(page), ['main', 'welcome', 'fieldlist', 'collect', 'analyze', 'sync', 'dayview', 'nowview']);
			assert.equal(await page.locator('[data-layout="setup"], .host[data-widget="setup"]').count(), 0, 'no setup tab, nor widget');
			assert.equal((await bar(page)).at(-1), 'More');
		},
		{
			...DESKTOP,
			home: { names: ['main', 'welcome', 'setup', 'collect', 'dayview', 'nowview'], active: 0 },
			prepare: (context) =>
				context.addInitScript(() => localStorage.setItem('datum.layout.given.v1', JSON.stringify(['welcome', 'setup', 'collect', 'dayview'])))
		}
	));

/** In modify mode, a setting changed on its toolbar (da_ivka0y1y), then saved. */
async function modifying(page, change) {
	await enterLayoutMode(page);
	await change(modifyBar(page));
	await applyButton(page).click();
	await page.locator('.frame[data-layout-mode]').waitFor({ state: 'detached' });
}

const openTab = (page) =>
	page.evaluate(() => {
		const { root } = window.datum.layout.current();
		return root.tabs[root.active];
	});

const saved = (page, name) => page.evaluate((name) => window.datum.layouts.loadLayout(name).then(() => true, () => false), name);

test("modify mode's toolbar: a new name saves under it and keeps the old save; an icon and the input bar held over a reload", () =>
	withApp(
		async ({ page }) => {
			const rename = (to) =>
				modifying(page, async (bar) => {
					await bar.getByRole('button', { name: 'rename the layout' }).click();
					const ask = page.locator('dialog.ask');
					await ask.locator('input').fill(to);
					await ask.getByRole('button', { name: 'rename' }).click();
					await bar.locator('.name-box .name', { hasText: to }).waitFor();
				}).then(() => rootTab(page, to).waitFor());
			// A built-in's name: a save of the reader's own, the built-in still in More.
			await rootTab(page, 'collect').click();
			await rootTab(page, 'collect').and(page.locator('[aria-selected="true"]')).waitFor();
			await rename('mine');
			assert.equal(await saved(page, 'mine'), true);
			// The reader's own, named again: the old save stays, for a page or device that has it open.
			await rename('ours');
			assert.deepEqual([await saved(page, 'mine'), await saved(page, 'ours')], [true, true]);

			await modifying(page, async (bar) => {
				await bar.getByRole('button', { name: 'change the icon' }).click();
				assert.equal(await page.getByRole('menuitemradio', { name: 'default', exact: true }).getAttribute('aria-checked'), 'true');
				await page.getByRole('menuitemradio', { name: 'star', exact: true }).click();
				await until(() => openTab(page), (t) => t.icon === 'star');
				if (await page.locator('[role="menu"]').count()) await page.keyboard.press('Escape');
			});

			const input = page.locator('.prompt-bar input');
			const inputBar = (bar) =>
				bar
					.getByRole('button', { name: 'layout settings' })
					.click()
					.then(() => page.getByRole('menuitemcheckbox', { name: 'Input bar', exact: true }).click())
					.then(() => page.keyboard.press('Escape'));
			await modifying(page, inputBar);
			await input.waitFor({ state: 'hidden' });

			await page.reload();
			await ready(page);
			const kept = await openTab(page);
			assert.deepEqual([kept.layout, kept.icon, kept.input], ['ours', 'star', false]);
			assert.equal(await input.isVisible(), false, 'the input bar is still off');

			await modifying(page, inputBar);
			await input.waitFor();
			assert.equal((await openTab(page)).input, undefined);
		},
		{ ...DESKTOP, home: null }
	));
