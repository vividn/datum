// The root tabs are a bar of destinations (da_ny50xf4t): at the foot of a phone, a rail down a wide screen.
// One ordered list, the bar showing its first that fit (da_i6mpb36b): six at a phone's foot, the brand in their
// middle, as many as fit down the rail under it; anything opened from elsewhere is a temporary tab (temptab.test.mjs).
// Home and the fields list hide the control panel (da_3lfcvrct), and a person's «Input bar» switch hides or shows it on any.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { ready, startApp, stopApp, withApp } from './support/app.mjs';
import { DESKTOP, PHONE, applyButton, enterLayoutMode, keepRoot, modifyBar, more, openLayouts, rested, rootMenuButton, rootTab, swipe, tempTab } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const FIELDS = '.host[data-widget="fieldlist"]';

/** The bar's places in the order drawn, each its word (the «+» has none). */
const bar = (page) =>
	page.locator('nav.root-bar').evaluate((nav) => {
		const cells = [...nav.querySelectorAll('.tab')].sort((a, b) => {
			const [p, q] = [a.getBoundingClientRect(), b.getBoundingClientRect()];
			return p.left - q.left || p.top - q.top;
		});
		return cells.map((c) => c.querySelector('.word')?.textContent.replace('•', '').trim() ?? '+');
	});

/**
 * Where the brand stands: on a phone at the bar's foot, at the left under the tabs (da_wf1dkjjt); down the rail under
 * its last tab (da_3ly03xq7).
 */
async function brandPlaced(page, rail) {
	const got = await page.locator('nav.root-bar').evaluate((nav) => {
		const box = (e) => e.getBoundingClientRect();
		const tabs = [...nav.querySelectorAll('.tab')].map(box).sort((a, b) => a.left - b.left || a.top - b.top);
		const brand = box(nav.querySelector('.brand-block'));
		return { nav: box(nav), brand, tabs };
	});
	const { nav, brand, tabs } = got;
	if (rail) {
		assert.ok(brand.top >= tabs.at(-1).bottom - 1, `the brand at ${brand.top} is not under the last tab at ${tabs.at(-1).bottom}`);
		return;
	}
	assert.ok(brand.left - nav.left <= 12, `the brand starts at ${brand.left}, not at the left of ${nav.left}`);
	assert.ok(Math.abs(brand.bottom - nav.bottom) <= 2.5, `the brand ends at ${brand.bottom}, the bar at ${nav.bottom}`);
	for (const tab of tabs) assert.ok(tab.bottom <= brand.top, `a tab ends at ${tab.bottom}, in the brand at ${brand.top}`);
}

const openList = (page) => page.evaluate(() => JSON.parse(localStorage.getItem('datum.layout.root.v1') ?? 'null')?.names);

const FIRST = ['Home', 'Fields', 'Collect', 'Analyze', 'Sync', '+'];

// da_i6mpb36b: six tabs, no More; da_3ly03xq7: the brand under the middle two on a phone, at the rail's foot.
for (const [width, rail] of [
	[375, false],
	[600, false],
	[1200, true]
])
	test(`six tabs and the brand among them, no More, the brand not in the input bar (${width}px)`, () =>
		withApp(
			async ({ page }) => {
				await page.locator('nav.root-bar[aria-busy="false"]').waitFor();
				const words = FIRST.slice();
				await until(() => bar(page), (b) => b.length === 6);
				assert.deepEqual(await bar(page), words);
				await brandPlaced(page, rail);
				assert.equal(await page.locator('nav.root-bar .more').count(), 0, 'no More');
				assert.equal(await page.locator('.prompt-bar [aria-label^="database:"]').count(), 0, 'the brand left the input bar');
				assert.equal(await page.locator('nav.root-bar [aria-label^="database:"]').count(), 1, 'the brand is on the bar');
				if (process.env.DATUM_SHOTS) await page.screenshot({ path: `${process.env.DATUM_SHOTS}/destinations-${width}.png` });
			},
			{ viewport: { width, height: 800 }, home: null }
		));

test('below the breakpoint each tab is its icon, its name its label; above, its word shows', () =>
	withApp(
		async ({ page }) => {
			await page.locator('nav.root-bar[aria-busy="false"]').waitFor();
			const word = page.locator('nav.root-bar [data-layout="fieldlist"] .word');
			assert.equal(await word.isVisible(), false, 'no word at 320px');
			await page.getByRole('tab', { name: 'Fields', exact: true }).waitFor();
			await page.setViewportSize({ width: 375, height: 700 });
			await word.waitFor();
		},
		{ viewport: { width: 320, height: 700 }, home: null }
	));

test('a window resized across the rail breakpoint keeps the same six in the same order', () =>
	withApp(
		async ({ page }) => {
			await page.locator('nav.root-bar[aria-busy="false"]').waitFor();
			const order = () => page.locator('nav.root-bar').evaluate((nav) => [...nav.querySelectorAll('.tab')].map((t) => t.getAttribute('title')));
			const wide = await order();
			assert.equal(wide.length, 6);
			await page.setViewportSize({ width: 500, height: 800 });
			await until(() => page.locator('nav.root-bar').evaluate((n) => n.classList.contains('rail')), (r) => r === false);
			assert.deepEqual(await order(), wide);
			await page.setViewportSize({ width: 1200, height: 800 });
			await until(() => page.locator('nav.root-bar').evaluate((n) => n.classList.contains('rail')), (r) => r === true);
			assert.deepEqual(await order(), wide);
		},
		{ viewport: { width: 1200, height: 800 }, home: null }
	));

test('the «⋯» opens a pick as the temporary tab, and another takes its place, the chooser marking what is on it, a pick of which goes to its tab', () =>
	withApp(
		async ({ page }) => {
			await more(page, 'settings');
			await rootTab(page, 'settings').and(page.locator('[aria-selected="true"]')).waitFor();
			await until(() => openList(page), (n) => n?.join() === 'welcome,fieldlist,collect,settings,analyze,sync');
			await more(page, 'docs');
			await rootTab(page, 'docs').and(page.locator('[aria-selected="true"]')).waitFor();
			assert.equal(await rootTab(page, 'settings').count(), 0, 'settings swapped out');
			await until(() => openList(page), (n) => n?.join() === 'welcome,fieldlist,collect,docs,analyze,sync');
			await openLayouts(page);
			await page.getByRole('menuitem', { name: 'settings', exact: true }).waitFor();
			const onBar = await page.locator('[role="menu"] .on').allInnerTexts();
			assert.deepEqual(onBar.map((t) => t.trim()), ['Home', 'Fields', 'Collect', 'Analyze', 'Sync', 'docs']);
			await page.getByRole('menuitem', { name: 'Analyze', exact: true }).click();
			await rootTab(page, 'analyze').and(page.locator('[aria-selected="true"]')).waitFor();
			// No second copy, and docs still the temporary tab.
			assert.deepEqual(await shownTabs(page), ['welcome', 'fieldlist', 'collect', 'docs', 'analyze', 'sync']);
		},
		{ ...PHONE, home: null }
	));

// A slide (a back, a place) lands by id: a tab opened during its glide moves the tabs' indices, and a switch
// made meanwhile wins (da_i6mpb36b's revert: widget-tour found another tab in front).
test('a tab opened during a slide is left in front, never one an index now names', () =>
	withApp(
		async ({ page }) => {
			await page.evaluate(() => window.datum.shell.open('tail'));
			await until(() => openList(page), (n) => n?.join() === 'welcome,fieldlist,collect,tail,analyze,sync');
			await page.evaluate(async () => {
				const { shell, layout } = window.datum;
				const analyze = layout.current().root.tabs.find((t) => t.layout === 'analyze').id;
				shell.sliding.set(analyze);
				await new Promise((r) => setTimeout(r, 60));
				await shell.open('settings');
			});
			// The slide landed (no tab beside): settings is in front, in tail's place.
			await page.locator('.tab-body.beside').waitFor({ state: 'detached' });
			const { tabs, active } = await page.evaluate(() => window.datum.layout.current().root);
			assert.equal(tabs[active].layout, 'settings');
		},
		{ ...PHONE, home: null }
	));

test('«Choose layout» swaps the tab it was opened from; no «Close» in its menu', () =>
	withApp(
		async ({ page }) => {
			await rootTab(page, 'fieldlist').click();
			await rootTab(page, 'fieldlist').and(page.locator('[aria-selected="true"]')).waitFor();
			await rootMenuButton(page).click();
			assert.deepEqual(await page.getByRole('menuitem').allTextContents().then((t) => t.map((x) => x.replace(/[›▸]/g, '').trim())), ['Modify layout', 'Choose layout']);
			await page.getByRole('menuitem', { name: 'Choose layout' }).click();
			await page.getByRole('menuitem', { name: 'backups', exact: true }).click();
			await rootTab(page, 'backups').and(page.locator('[aria-selected="true"]')).waitFor();
			await until(() => openList(page), (n) => n?.join() === 'welcome,backups,collect,analyze,sync');
		},
		{ ...PHONE, home: null }
	));

const NINE = { names: ['welcome', 'fieldlist', 'collect', 'analyze', 'sync', 'dayview', 'cli', 'backups', 'docs'], active: 7 };
const shownTabs = (page) => page.locator('nav.root-bar').evaluate((nav) => [...nav.querySelectorAll('[role="tab"]')].map((t) => t.dataset.layout));

// What a device wrote before the temporary tab: five on the bar and the last place's, the rest off it.
test('a list stored before the temporary tab: the bar keeps its six, the one in front past them is the temporary tab, and the rest are in the chooser', () =>
	withApp(
		async ({ page }) => {
			await tempTab(page).and(rootTab(page, 'backups')).and(page.locator('[aria-selected="true"]')).waitFor();
			const bar = ['welcome', 'fieldlist', 'collect', 'backups', 'analyze', 'sync', 'dayview'];
			assert.deepEqual(await shownTabs(page), bar);
			await openLayouts(page);
			for (const name of ['cli', 'docs']) await page.getByRole('menuitem', { name, exact: true }).waitFor();
			await page.getByRole('menuitem', { name: 'cli', exact: true }).click();
			await rootTab(page, 'cli').and(page.locator('[aria-selected="true"]')).waitFor();
			assert.deepEqual(await shownTabs(page), bar.with(3, 'cli'));
		},
		{ ...PHONE, home: NINE }
	));

// vividn, 2026-12-19: «maybe leaving the number dynamic based on screen size is a good idea in general».
// Pages (da_3bm7lfg2): the tabs, a page's room at a time.
const PLACED = { ...NINE, temp: null };

test('how many a page shows is by the room: the rail shows every placed one that fits, a resize changes only the count, the bar’s is even', () =>
	withApp(
		async ({ page }) => {
			// The rail has room for all nine, so the one in front stays where it is in the list.
			const all = NINE.names;
			await rootTab(page, 'backups').and(page.locator('[aria-selected="true"]')).waitFor();
			const rail = (on) => until(() => page.locator('nav.root-bar').evaluate((n) => n.classList.contains('rail')), (r) => r === on);
			await until(() => shownTabs(page), (t) => t.length === 9);
			assert.deepEqual(await shownTabs(page), all, 'a tall rail shows the whole list, in its order');
			// A short rail: fewer a page, the page of the one in front, in the list's order.
			await page.setViewportSize({ width: 1200, height: 460 });
			await until(() => shownTabs(page), (t) => t.length < 9);
			const short = await shownTabs(page);
			assert.ok(short.includes('backups'), `the page in front: ${short}`);
			assert.deepEqual(short, all.filter((n) => short.includes(n)), 'the order is the list’s');
			for (const [width, height] of [
				[375, 700],
				[600, 800]
			]) {
				await page.setViewportSize({ width, height });
				await rail(false);
				await until(() => shownTabs(page), (t) => t.join() === 'cli,backups,docs');
				assert.equal(await page.locator('nav.root-bar .tab').count(), 4, 'the three, and the «+»');
				await brandPlaced(page, false);
			}
			await page.setViewportSize({ width: 1200, height: 800 });
			await rail(true);
			await until(() => shownTabs(page), (t) => t.length === 9);
			assert.deepEqual(await openList(page), all, 'a resize moved none');
		},
		{ viewport: { width: 1200, height: 800 }, home: PLACED }
	));

// da_3lfcvrct, vividn, 2026-12-24: «hide the control panel on the home screen again. hide the control panel on the root
// fields tab. However, when a field is selected on the fields tab, show the control panel again».
for (const [name, screen] of [['phone', PHONE], ['desktop', DESKTOP]])
	test(`Home and the fields list have no control panel and give the page its room; a field's page slides it in (${name})`, () =>
		withApp(
			async (app) => {
				const { page } = app;
				await app.run(['setup', 'coffee', '--kind', 'moment']);
				await app.redraw();
				const bar = page.locator('.prompt-bar');
				const clocks = page.locator('[data-time-bubble]').filter({ visible: true });
				const strip = page.locator('.last-strip');
				const spare = () =>
					page.evaluate(() => document.querySelector('.pages').getBoundingClientRect().bottom - document.querySelector('main').getBoundingClientRect().bottom);
				const hidden = async (on) => {
					await bar.waitFor({ state: 'hidden' });
					assert.equal(await clocks.count(), 0, `time controls on ${on}`);
					assert.equal(await strip.count(), 0, `the output's strip on ${on}`);
					assert.ok(Math.abs(await spare()) < 1, `the page on ${on} leaves ${await spare()}px`);
				};
				await page.locator('.host.welcome').waitFor();
				await hidden('Home');

				await rootTab(page, 'fieldlist').click();
				await rootTab(page, 'fieldlist').and(page.locator('[aria-selected="true"]')).waitFor();
				await hidden('the fields list');

				await page.evaluate(() => {
					window.__slides = [];
					const animate = Element.prototype.animate;
					Element.prototype.animate = function (frames, timing) {
						if (this.matches('.prompt-bar')) window.__slides.push(frames.at(0).transform);
						return animate.call(this, frames, timing);
					};
				});
				await page.locator(`${FIELDS} button.row[data-field="coffee"]`).click();
				await page.locator(`${FIELDS} [data-field-page="coffee"]`).waitFor();
				await page.locator('.prompt-bar input').waitFor();
				await clocks.first().waitFor();
				assert.equal(await strip.count(), 1);
				assert.ok((await spare()) > 20, 'the control panel lies over the page');

				await page.locator(`${FIELDS} [data-field-page="coffee"] .back`).click();
				await hidden('the list again');
				assert.deepEqual(await page.evaluate(() => window.__slides), ['translateY(100%)', 'none'], 'it slides up, then down');
				assert.deepEqual(app.errors, []);
			},
			{ ...screen, home: null }
		));

test('with «Input bar» turned on on Fields, the bar is the list\'s filter and no command line', () =>
	withApp(
		async (app) => {
			const { page } = app;
			for (const f of ['coffee', 'mood']) await app.run(['setup', f, '--kind', 'moment']);
			await app.redraw();
			await modifying(page, inputBar(page));
			const line = page.locator('.prompt-bar input');
			await line.waitFor();
			assert.match(await line.getAttribute('placeholder'), /filter fields/);
			assert.equal(await page.locator(`${FIELDS} input`).count(), 0, 'a second text box');
			const seen = await app.spyOnRunner();
			await line.fill('co');
			const rows = page.locator(`${FIELDS} button.row[data-field]`);
			await until(() => rows.evaluateAll((all) => all.map((b) => b.dataset.field).join()), (f) => f === 'coffee');
			// ↑ recalls no history over it, and a space completes nothing.
			await line.press('ArrowUp');
			assert.equal(await line.inputValue(), 'co');
			await line.press('End');
			await line.press('Space');
			assert.equal(await line.inputValue(), 'co ');
			await app.idle();
			assert.deepEqual(await seen(), [], 'the line ran a command');
		},
		{
			...PHONE,
			home: 'fieldlist',
			prepare: (context) =>
				context.addInitScript(() => localStorage.setItem('datum.repl.v1', JSON.stringify({ scrollback: [], history: ['moment recalled'] })))
		}
	));

// da_fnhwvum4, vividn, 2026-12-14: «The tabs should be prerendered at the correct height … the input bar slides up
// into place (quickly 200ms …)». Collect, swiped in from Fields (no control panel either), keeps one box from the first
// frame it shows to the last, and the bar slides up from under the page and down again.
test("a tab coming in front of one with no input bar is drawn at its height already, and the bar slides", () =>
	withApp(
		async ({ page }) => {
			const bar = page.locator('.prompt-bar');
			await rootTab(page, 'fieldlist').click();
			await rootTab(page, 'fieldlist').and(page.locator('[aria-selected="true"]')).waitFor();
			await bar.waitFor({ state: 'hidden' });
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

			await rootTab(page, 'fieldlist').click();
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
test("a device's own root tabs stay in its list, its setup tab as Fields, and it is given Analyze and Sync at their places", () =>
	withApp(
		async ({ page }) => {
			await until(() => openList(page), (names) => names?.includes('sync'));
			assert.deepEqual(await openList(page), ['main', 'welcome', 'fieldlist', 'collect', 'analyze', 'sync', 'dayview', 'nowview']);
			assert.equal(await page.locator('[data-layout="setup"], .host[data-widget="setup"]').count(), 0, 'no setup tab, nor widget');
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

/** Modify mode's «Input bar» switch, turned over. */
const inputBar = (page) => (bar) =>
	bar
		.getByRole('button', { name: 'layout settings' })
		.click()
		.then(() => page.getByRole('menuitemcheckbox', { name: 'Input bar', exact: true }).click())
		.then(() => page.keyboard.press('Escape'));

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
			await modifying(page, inputBar(page));
			await input.waitFor({ state: 'hidden' });

			await page.reload();
			await ready(page);
			const kept = await openTab(page);
			assert.deepEqual([kept.layout, kept.icon, kept.input], ['ours', 'star', false]);
			assert.equal(await input.isVisible(), false, 'the input bar is still off');

			await modifying(page, inputBar(page));
			await input.waitFor();
			assert.equal((await openTab(page)).input, undefined);
		},
		{ ...DESKTOP, home: null }
	));
