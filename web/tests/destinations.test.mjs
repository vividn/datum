// The root tabs are a bar of destinations (da_ny50xf4t): at the foot of a phone, a rail down a wide screen.
// One ordered list, the bar showing its first that fit (da_i6mpb36b): six at a phone's foot, the brand in their
// middle, as many as fit down the rail under it; the last a slot the «…» and anything opened from elsewhere swap.
// Every one shows the input bar (da_8yxtotzd), unless a person turns it off on a tab.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { ready, startApp, stopApp, withApp } from './support/app.mjs';
import { DESKTOP, PHONE, applyButton, enterLayoutMode, keepRoot, modifyBar, more, rested, rootMenuButton, rootTab, swipe } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

/** The bar's places in the order drawn, each its word (an empty place «Choose»). */
const bar = (page) =>
	page.locator('nav.root-bar').evaluate((nav) => {
		const cells = [...nav.querySelectorAll('.tab')].sort((a, b) => {
			const [p, q] = [a.getBoundingClientRect(), b.getBoundingClientRect()];
			return p.left - q.left || p.top - q.top;
		});
		return cells.map((c) => c.querySelector('.word')?.textContent.replace('•', '').trim());
	});

/**
 * Where the brand stands (da_3ly03xq7): on a phone a quarter of the bar at its very foot, centred, under the third
 * and fourth tabs, where the arch is highest (da_ni8yfynq); down the rail under its last tab.
 */
async function brandPlaced(page, rail) {
	const got = await page.locator('nav.root-bar').evaluate((nav) => {
		const box = (e) => e.getBoundingClientRect();
		const tabs = [...nav.querySelectorAll('.tab')].map(box).sort((a, b) => a.left - b.left || a.top - b.top);
		const face = (t) => [t.querySelector('.word'), t.querySelector('.icon')].find((e) => e?.offsetParent) ?? t;
		const words = [...nav.querySelectorAll('.tab')].sort((a, b) => box(a).left - box(b).left || box(a).top - box(b).top).map(face).map(box);
		// The tabs' own shapes, not their boxes: each is cut to the arch (da_768vsrv1).
		const brand = box(nav.querySelector('.brand-block'));
		const over = [];
		for (let x = brand.left; x <= brand.right; x += 2)
			for (let y = brand.top + 1.5; y < brand.bottom; y += 2) over.push(...document.elementsFromPoint(x, y).filter((e) => e.matches('.tab')).map((e) => e.dataset.layout ?? 'empty'));
		return { nav: box(nav), brand, tabs, words, over: [...new Set(over)] };
	});
	const { nav, brand, tabs, over } = got;
	if (rail) {
		assert.ok(brand.top >= tabs.at(-1).bottom - 1, `the brand at ${brand.top} is not under the last tab at ${tabs.at(-1).bottom}`);
		return;
	}
	assert.ok(Math.abs(brand.left + brand.right - nav.left - nav.right) <= 2, `the brand ${brand.left}–${brand.right} is not centred on ${nav.left}–${nav.right}`);
	assert.ok(Math.abs(brand.bottom - nav.bottom) <= 2, `the brand ends at ${brand.bottom}, the bar at ${nav.bottom}`);
	assert.ok(Math.abs(brand.width / nav.width - 0.25) < 0.03, `the brand is ${brand.width} of ${nav.width}`);
	// Under the arch's middle (da_ni8yfynq): clear of every tab, the middle two over it.
	assert.deepEqual(over, [], 'a tab runs into the brand');
	for (const i of [2, 3]) assert.ok(tabs[i].left < brand.right && tabs[i].right > brand.left && got.words[i].bottom <= brand.top + 1, `tab ${i} is not over the brand`);
}

const openList = (page) => page.evaluate(() => JSON.parse(localStorage.getItem('datum.layout.root.v1') ?? 'null')?.names);

const FIRST = ['Home', 'Fields', 'Collect', 'Analyze', 'Sync', 'Choose'];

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

test('the «…» swaps the last tab, and what it held goes first past the bar, first in the chooser', () =>
	withApp(
		async ({ page }) => {
			await more(page, 'settings');
			await rootTab(page, 'settings').and(page.locator('[aria-selected="true"]')).waitFor();
			await until(() => openList(page), (n) => n?.[5] === 'settings');
			await more(page, 'docs');
			await rootTab(page, 'docs').and(page.locator('[aria-selected="true"]')).waitFor();
			assert.equal(await rootTab(page, 'settings').count(), 0, 'settings swapped out');
			await until(() => openList(page), (n) => n?.length === 7 && n[5] === 'docs' && n[6] === 'settings');
			await page.getByRole('button', { name: 'choose the last tab' }).click();
			await page.getByRole('menuitem', { name: 'settings', exact: true }).waitFor();
			assert.equal((await page.getByRole('menuitem').first().textContent()).trim(), 'settings', 'the list’s own past the bar come first');
			await page.keyboard.press('Escape');
		},
		{ ...PHONE, home: null }
	));

test('docs opened from elsewhere lands in the last place', () =>
	withApp(
		async ({ page }) => {
			await page.locator('nav.root-bar[aria-busy="false"]').waitFor();
			await page.evaluate(() => window.datum.shell.openPlace('docs'));
			await rootTab(page, 'docs').and(page.locator('[aria-selected="true"]')).waitFor();
			await until(() => openList(page), (n) => n?.length === 6 && n[5] === 'docs');
		},
		{ ...PHONE, home: null }
	));

// A slide (a back, a place) lands by id: a swap into the slot during its glide moves the tabs' indices, and a switch
// made meanwhile wins (da_i6mpb36b's revert: widget-tour found another tab in front).
test('a swap into the slot during a slide leaves the tab it opened in front, never one an index now names', () =>
	withApp(
		async ({ page }) => {
			for (const name of ['settings', 'docs', 'tail']) await page.evaluate((n) => window.datum.shell.open(n), name);
			await until(() => openList(page), (n) => n?.slice(5).join() === 'tail,docs,settings');
			await page.evaluate(async () => {
				const { shell, layout } = window.datum;
				const docs = layout.current().root.tabs.find((t) => t.layout === 'docs').id;
				shell.sliding.set(docs);
				await new Promise((r) => setTimeout(r, 60));
				await shell.open('settings');
			});
			// The slide landed (no tab beside): settings is in front, where the slide's index now names tail.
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
			// What it held goes first past the bar, here the free sixth place: the bar is a first visit's five.
			await until(() => openList(page), (n) => n?.join() === 'welcome,backups,collect,analyze,sync,fieldlist');
		},
		{ ...PHONE, home: null }
	));

const NINE = { names: ['welcome', 'fieldlist', 'collect', 'analyze', 'sync', 'dayview', 'cli', 'backups', 'docs'], active: 7 };
const shownTabs = (page) => page.locator('nav.root-bar').evaluate((nav) => [...nav.querySelectorAll('[role="tab"]')].map((t) => t.dataset.layout));

test('a stored list of nine: the slot draws the one in front, nothing is lost or moved, and the rest past the bar are in the chooser', () =>
	withApp(
		async ({ page }) => {
			await rootTab(page, 'backups').and(page.locator('[aria-selected="true"]')).waitFor();
			assert.deepEqual(await openList(page), NINE.names);
			assert.deepEqual(await shownTabs(page), ['welcome', 'fieldlist', 'collect', 'analyze', 'sync', 'backups']);
			await page.getByRole('button', { name: 'choose the last tab' }).click();
			for (const name of ['dayview', 'cli', 'docs']) await page.getByRole('menuitem', { name, exact: true }).waitFor();
			// The pick takes the place of the one the slot draws, which goes first past it.
			await page.getByRole('menuitem', { name: 'cli', exact: true }).click();
			await rootTab(page, 'cli').and(page.locator('[aria-selected="true"]')).waitFor();
			await until(() => openList(page), (n) => n?.join() === 'welcome,fieldlist,collect,analyze,sync,dayview,cli,backups,docs');
			assert.deepEqual(await shownTabs(page), ['welcome', 'fieldlist', 'collect', 'analyze', 'sync', 'cli']);
		},
		{ ...PHONE, home: NINE }
	));

// vividn, 2026-12-19: «maybe leaving the number dynamic based on screen size is a good idea in general».
// Pages (da_3bm7lfg2): the tabs placed on the bar, a page's room at a time, the slot the last page's last place.
const PLACED = { ...NINE, placed: 8 };

test('how many a page shows is by the room: the rail shows every placed one that fits, a resize changes only the count, the bar’s is even', () =>
	withApp(
		async ({ page }) => {
			// The rail has room for all nine, so the one in front stays where it is in the list.
			const all = NINE.names;
			await rootTab(page, 'backups').and(page.locator('[aria-selected="true"]')).waitFor();
			const rail = (on) => until(() => page.locator('nav.root-bar').evaluate((n) => n.classList.contains('rail')), (r) => r === on);
			await until(() => shownTabs(page), (t) => t.length === 9);
			assert.deepEqual(await shownTabs(page), all, 'a tall rail shows the whole list, in its order');
			// A short rail: fewer a page, the page of the one in front, in the list's order, the slot last.
			await page.setViewportSize({ width: 1200, height: 460 });
			await until(() => shownTabs(page), (t) => t.length < 9);
			const short = await shownTabs(page);
			assert.ok(short.includes('backups') && short.at(-1) === 'docs', `the page in front: ${short}`);
			assert.deepEqual(short, all.filter((n) => short.includes(n)), 'the order is the list’s');
			for (const [width, height] of [
				[375, 700],
				[600, 800]
			]) {
				await page.setViewportSize({ width, height });
				await rail(false);
				await until(() => shownTabs(page), (t) => t.join() === 'cli,backups,docs');
				assert.equal(await page.locator('nav.root-bar .tab').count(), 6, 'six places, three of them empty');
				await brandPlaced(page, false);
			}
			await page.getByRole('button', { name: 'choose the last tab' }).click();
			await page.getByRole('menuitem', { name: 'settings', exact: true }).waitFor();
			await page.keyboard.press('Escape');
			await page.setViewportSize({ width: 1200, height: 800 });
			await rail(true);
			await until(() => shownTabs(page), (t) => t.length === 9);
			assert.deepEqual(await openList(page), all, 'a resize moved none');
		},
		{ viewport: { width: 1200, height: 800 }, home: PLACED }
	));

// da_8yxtotzd, vividn, 2026-12-21: «let's show the input bar again on every screen».
test('every built-in screen shows the input bar, Home and Fields too', () =>
	withApp(
		async ({ page }) => {
			const input = page.locator('.prompt-bar input');
			for (const tab of ['welcome', 'fieldlist', 'collect']) {
				await rootTab(page, tab).click();
				await rootTab(page, tab).and(page.locator('[aria-selected="true"]')).waitFor();
				await input.waitFor();
				assert.ok(await input.isVisible(), `no input bar on ${tab}`);
			}
		},
		{ ...PHONE, home: null }
	));

// da_fnhwvum4, vividn, 2026-12-14: «The tabs should be prerendered at the correct height … the input bar slides up
// into place (quickly 200ms …)». Collect, swiped in from Fields with its input bar turned off, keeps one box from the first
// frame it shows to the last, and the bar slides up from under the page and down again.
test("a tab coming in front of one with no input bar is drawn at its height already, and the bar slides", () =>
	withApp(
		async ({ page }) => {
			const bar = page.locator('.prompt-bar');
			await rootTab(page, 'fieldlist').click();
			await rootTab(page, 'fieldlist').and(page.locator('[aria-selected="true"]')).waitFor();
			await modifying(page, inputBar(page));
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
