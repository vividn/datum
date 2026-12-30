// The shell (da-0a5o): the root tab bar in place of the header, layouts as
// root tabs that a URL can open, the four acts in the active tab's own
// menu (da-wjob — the icon row that held them is gone), and the fixed
// bottom bar with the brand, the prompt and the CLI's receipt.
//
// Driven through the built app in a real browser. Every assertion names
// what is on screen — tab labels, the receipt's text, a hid from the
// listing — never "more tabs than before". Where the shell talks to the
// store, the store is read back through `window.datum.layouts`, which is
// CLI commands through the seam.
//
// ONE APP behind most of this file (da-xamd). A browser context is 2.5 s of
// wasm compile, database and pane commands, and this file used to open
// thirty-one of them. What a shared app costs is shared state, and for the
// shell that state is the LAYOUT: what a test splits, saves and locks is
// what the next test opens onto. So a test that mutates takes a ROOM —
// `app.room('acts')` is `main`'s tree as a preview tab under a name of its
// own, kept (a save under that name) once modify mode is entered on it
// (da_1519fev6), which the next room's wipe takes away — and `app.solo()` puts the world back to `main`
// alone before each one. A room's panes carry the room's name (`inRoom`),
// because a second copy of one layout has its ids re-minted (shell.ts).
//
// What still opens an app of its own, and why:
//
//   - a test about ANOTHER DEVICE, which is another browser context by
//     definition — the second half of the `+` test and of the lock test;
//   - the phone, the memory-only storage prelude and the fallback-only
//     server, each of which is a different browser.
//
// The tests about `main` itself being in front are `solo`'s now, which puts
// a modified `main` back (`restoreMain`) — the ones that save `main` and
// reload onto it (the cycle guard, the lock) included, since a reload of
// `main` is not a room's to survive — and the bar tests that LOG share too:
// `solo` and `empty` start each on an empty database (da-6b3dj). A second
// TAB of the same device is `app.newTab()` on the shared context, closed
// before the test ends so nothing it runs outlives it (da-iwikb).

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium, devices } from 'playwright';
import { inWorker, sharedApp, startApp, stopApp, withApp } from './support/app.mjs';
import { until } from './support/until.mjs';
import { fold, unfold } from './support/bar.mjs';
import {
	choose as chooseIn,
	chooseRoot,
	keepRoot,
	chooser,
	enterLayoutMode,
	fill,
	leaveLayoutMode,
	offers,
	openChooser,
	idOfTitled,
	modifyWidget,
	openLayouts,
	rootMenuButton,
	rootSettled,
	rootTab,
	saveOpenTab,
	settingsNote,
	settled,
	titledPane,
	withBar
} from './support/layout.mjs';
import { ICONS } from '../src/lib/layout/icons.ts';

before(startApp);
after(stopApp);

const DESKTOP = { viewport: { width: 1280, height: 900 } };

/** The one desktop app most of this file shares (da-xamd). */
const shared = sharedApp(DESKTOP);

/**
 * The same desktop on the one-pane repl layout.
 *
 * For the tests about the BOTTOM BAR alone: the bar is drawn by the app's
 * own layout above whatever tree is in front (`+layout.svelte`), so it is
 * the same bar on every page, and the day frame behind it costs a
 * fortnight of `dayview` bands on every open — better than a second a test
 * (da-x6ea). The bar tests that DO reach into the frame — the widget-bar
 * press, the orange alarm — keep the day page.
 */
// The CLI beside a static pane, not the CLI alone, which draws no output
// section (da-mwp4m).
const BAR_ONLY = { ...DESKTOP, prepare: withBar };

/**
 * The one repl-page app the bar tests share, `empty`'d before each: the
 * PILLS, which a test that leaves one behind would hand to the next, and
 * the rows a test logged. Not `shared.solo`, which puts the root bar back
 * to `main` alone and would take the cheap page out from under them.
 */
const barShared = sharedApp(BAR_ONLY);
const onBar = async (fn) => fn(await (await barShared()).empty());

/** The root bar's tab labels, in order, the modified dot stripped. */
const rootTabs = (page) =>
	page
		.locator('.root-bar [role="tab"]')
		.evaluateAll((all) => all.map((b) => b.textContent.replace('•', '').trim()));

const activeRootTab = (page) =>
	page.locator('.root-bar [role="tab"][aria-selected="true"]').evaluate((b) => b.textContent.replace('•', '').trim());

/** Which root tabs carry the modified dot. */
const dotted = (page) =>
	page.locator('.root-bar [role="tab"].modified').evaluateAll((all) => all.map((b) => b.textContent.replace('•', '').trim()));

/** The widget panes' titles, in DOM order. */
const titles = (page) =>
	page.evaluate(() => [...document.querySelectorAll('section.pane')].map((p) => p.dataset.title));

/** A menu item's whole label — a checked one carries a ✓ before it. */
const exactly = (label) =>
	new RegExp(`^\\s*✓?\\s*${label.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}\\s*$`);

/** The root bar's More — the `+` until da_ny50xf4t, a menu of layouts since da_fm0azkyp. */
const add = (page) => page.locator('.root-bar button.opener');

/** Open More and pick the row `label`, layout `name`: a place, on the bar until it is left (da_ny50xf4t). */
async function pick(page, label, name = label) {
	await openLayouts(page);
	await page.getByRole('menuitem', { name: label, exact: true }).click();
	await page.locator('[role="menu"]').waitFor({ state: 'detached' });
	// A place slides in, the tab it left drawn beside it until it lands.
	if (name !== 'New layout') await landed(page, name);
}

/** The root tab of layout `name` in front, and the root's slide over. */
const landed = (page, name) =>
	page.waitForFunction((name) => {
		const { root } = window.datum.layout.current();
		return root.tabs[root.active]?.layout === name && !document.querySelector('section.root > .content.moving');
	}, name);

/** What More's menu offers, in order, each row its name and its icon. */
async function offered(page) {
	await openLayouts(page);
	const menu = page.locator('[role="menu"]');
	await page.locator('[role="menu"]').waitFor();
	const items = await menu.getByRole('menuitem').evaluateAll((all) => all.map((b) => b.textContent.replace('+', '').trim()));
	await page.keyboard.press('Escape');
	await menu.waitFor({ state: 'detached' });
	return items;
}

/** The layouts More lists (da_fm0azkyp): the shipped, then saves, any other on the bar (`main`), and «New layout». */
const SHIPPED = ['Home', 'Fields', 'Collect', 'Analyze', 'Sync', 'dayview', 'cli', 'docs', 'backups', 'settings'];

/**
 * Open a pane's menu — its title — and choose an item by its exact label.
 *
 * By TITLE, not by the id `main` gives the pane: inside a room the same
 * pane is `tail@<room>` (shell.ts re-mints a second copy's ids) and its
 * title is `tail` in both.
 */
const choose = async (page, title, label) => chooseIn(page, await idOfTitled(page, title), label);

/**
 * The same in layout mode (da-vvcxc): Split, Break out, Rename tab, Close.
 * By TITLE, like `choose` above, because a room's pane ids are re-minted
 * and its titles are not.
 */
async function manage(page, title, label) {
	await enterLayoutMode(page);
	await choose(page, title, label);
}

/** In layout mode, add a tab to a titled pane: the `+`, then `name` in the chooser it opens. */
async function addTab(page, title, name) {
	await enterLayoutMode(page);
	await titledPane(page, title).locator('> .titlebar button.add').first().click();
	await chooser(page).waitFor();
	await chooser(page).locator('button').filter({ hasText: exactly(name) }).click();
	await chooser(page).waitFor({ state: 'detached' });
}

/** Bring a root tab to the front by its label, and wait for it — out of layout mode, accepting. */
async function front(page, label) {
	await leaveLayoutMode(page);
	await page.locator('.root-bar [role="tab"]', { hasText: exactly(label) }).click();
	await until(() => activeRootTab(page), (t) => t === label);
}

/** The acts, as modify mode's toolbar names them (da_xn5ocdjl). */
const ACT = { save: 'Save', 'save-as': 'Save layout as' };

/** Run one of the layout's acts. */
const act = (page, name) => chooseRoot(page, ACT[name]);

/** The root menu's items in normal mode, open: label, whether it is marked, and its colour. */
async function rootItems(page) {
	await leaveLayoutMode(page);
	await page.locator('nav.root-bar[aria-busy="false"]').waitFor();
	return openItems(page, () => rootMenuButton(page).click());
}

/** The root's menu in layout mode (da-vvcxc): what is DONE to the page. */
async function rootManageItems(page) {
	await enterLayoutMode(page);
	return openItems(page, () => rootMenuButton(page).click());
}

async function openItems(page, open) {
	await open();
	const seen = await page.locator('[role="menu"]').evaluate((menu) =>
		// One entry a LINE, as `menuLines` reads it: a row of arrows is its
		// label and its glyphs, not four items.
		[...menu.children].map((el) =>
			el.getAttribute('role') === 'group'
				? {
						label: [el.getAttribute('aria-label'), ...[...el.querySelectorAll('button')].map((b) => b.textContent.trim())].join(' '),
						marked: false,
						color: getComputedStyle(el).color
					}
				: { label: el.textContent.trim(), marked: el.classList.contains('marked'), color: getComputedStyle(el).color }
		)
	);
	await page.keyboard.press('Escape');
	await page.locator('[role="menu"]').waitFor({ state: 'detached' });
	return seen;
}

/**
 * The settings widget's buttons — the page's settings, the gear's until
 * da_ny50xf4t — opened from More, of both its sub-tabs (da_quqiahd2): label and whether it is disabled; and its
 * facts, the build stamp and the beta note.
 */
async function settingsItems(page) {
	await settingsNote(page);
	const pane = page.locator('section.pane[data-title="settings"]');
	const buttons = () => pane.locator('button').evaluateAll((all) => all.map((el) => ({ label: el.textContent.trim(), disabled: el.disabled })));
	const app = await buttons();
	const facts = (await pane.locator('.about p').allTextContents()).map((t) => t.trim());
	await pane.getByRole('tab', { name: 'Database', exact: true }).click();
	await pane.locator('[data-setting="backups"]').waitFor();
	return { buttons: [...app, ...(await buttons())], facts };
}

const layouts = (app, fn, ...args) =>
	app.page.evaluate(([fn, args]) => window.datum.layouts[fn](...args), [fn, args]);

/**
 * The bar's receipt: the first line of a document section in the result
 * area since da-xfa4, where it used to be a span of its own that was
 * always in the DOM. There is none before the first command.
 */
const receipt = (page) => page.locator('.prompt-bar .group:first-child .doc .receipt');

/**
 * The output section's raw lines — what a command with no action echo shows.
 *
 * No `.result` wrapper any more: the bar's output section is ROW ONE OF THE
 * HISTORY now (da-ckw3, vividn 2026-09-21), so it is a `CliEntry` like every
 * row below it, and the raw lines are `RawLines.svelte`'s own box. The input
 * widget's receipt still has the wrapper, because it is still a `BarResult`.
 */
const rawResult = (page) => page.locator('.prompt-bar .group:first-child .raw');

describe('the shell', () => {
	test('the top bar; the root bar shows day active and the brand; the bottom bar has the prompt, an empty result area', async () => {
		await shared.solo(async ({ page, errors }) => {
			// One header, the top bar (da_ny50xf4t): the brand, the beta badge, the (?) and the status.
			assert.deepEqual(await page.locator('header').evaluateAll((all) => all.map((h) => h.className.split(' ')[0])), ['top-bar']);
			assert.equal(await page.locator('aside.beta').count(), 0, 'the beta banner is still there');
			assert.deepEqual(await rootTabs(page), ['main']);
			assert.equal(await activeRootTab(page), 'main');
			assert.deepEqual(await titles(page), ['dayview', 'cli', 'nowview', 'tail', 'custom', 'collect']);

			const bar = page.locator('.prompt-bar');
			// The mark is the database's NAME since da-y992, and this page is
			// on the default database, which is called `datum`. The `beta`
			// mark went up to the root bar (da-y992), onto the gear (da-eue7y),
			// and is the top bar's badge now (da_ny50xf4t).
			// In the root bar's middle since da_i6mpb36b, not the bottom bar.
			assert.equal(await page.locator('.root-bar .brand').innerText(), 'datum');
			assert.equal(await bar.locator('.brand').count(), 0, 'the brand is still in the bottom bar');
			assert.equal(await page.locator('.top-bar .brand .beta').evaluate((el) => el.textContent), 'beta');
			assert.equal(await bar.locator('.tag').count(), 0, 'the beta mark is still on the bottom bar');
			assert.equal(await bar.locator('input').count(), 1);
			// Nothing has run, so the result area has nothing to draw.
			assert.equal(await receipt(page).count(), 0);
			assert.equal(await rawResult(page).count(), 0);
			// The build stamp is in settings now (da_ny50xf4t), the gear's menu's
			// before it (da-pp1a): version · sha, with the word on the beta under
			// it (da-eue7y). It was the bottom bar's until da-wjob and the root
			// bar's until da-pp1a; neither bar draws it any more.
			assert.equal(await bar.locator('.build').count(), 0, 'the build stamp is still on the bottom bar');
			assert.equal(await page.locator('.root-bar .build').count(), 0, 'the build stamp is still on the root bar');
			// The gear's doors, in settings: «Backups» (da-9ow8m), «Sync»
			// (da-s9r58), signing in, signed out here (da-bdoxu), and the act
			// «Reset default layouts» (da-jbcv), which is the narrow half of the
			// «Reset all layouts…» that deleted every saved layout on every
			// device and went for it (da-luwe); among the settings that were
			// always the widget's (da-99g5q).
			await rootSettled(page);
			const settings = await settingsItems(page);
			const labels = settings.buttons.map((i) => i.label);
			for (const door of ['Backups', 'Sync', 'Sign in with a passkey', 'Reset default layouts'])
				assert.ok(labels.includes(door), `settings has no «${door}»: ${labels.join(' | ')}`);
			assert.deepEqual(settings.buttons.filter((i) => i.disabled), [], 'a settings button is disabled');
			// The stamp is the web's build, `<major>.<minor>.<height>-beta · <sha7>`, and
			// patch 0 where a shallow CI checkout cannot count (da-5172a, da-cv118).
			assert.match(settings.facts[0], /^\d+\.\d+\.\d+-beta · ([0-9a-f]{7}\+?|unknown)$/);
			assert.match(settings.facts[1], /^datum\.day is early software\./);
			// Settings is a place: left, once it has slid in, it stays in its place on the bar (da_i6mpb36b).
			await landed(page, 'settings');
			await rootTab(page, 'main').click();
			await until(() => activeRootTab(page), (t) => t === 'main');
			assert.deepEqual(await rootTabs(page), ['main', 'settings']);
			// The acts are in the active tab's own menu, no icon row.
			assert.equal(await page.locator('.root-bar .act').count(), 0, 'the icon row is still there');
			// The tab's own menu in normal mode: Modify layout and Choose layout (da_i6mpb36b).
			assert.deepEqual(
				(await rootItems(page)).map((i) => i.label),
				['Modify layout', 'Choose layout']
			);
			// Modify mode's: what is DONE to the page, no Close tab, the bar being six (da_i6mpb36b); the ways out
			// are the tab's ↺ and ✓ (da-00c29). The arrows read in vim order.
			assert.deepEqual(
				(await rootManageItems(page)).map((i) => i.label),
				['Change Widget', 'Split ← ↓ ↑ →', 'Taller than the screen']
			);
			assert.deepEqual(errors, []);
		});
	});

	test('the «…» is a menu of every layout, each with its icon, no widget; cli takes a place, kept, a reload keeps it, another device starts fresh', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			assert.deepEqual(await offered(page), [...SHIPPED, 'main', 'New layout']);
			// Each layout row wearing its icon; no chooser sheet.
			await add(page).click();
			const menu = page.locator('[role="menu"]');
			await menu.waitFor();
			assert.equal(await chooser(page).count(), 0, 'the «…» opened the chooser sheet');
			assert.equal(await menu.locator('[role="menuitem"]:has(svg.icon)').count(), SHIPPED.length + 1);
			// Dayview's is the sun, settings' the gear (da_f8ryd2xa).
			for (const [name, icon] of [['dayview', 'sun'], ['settings', 'settings']])
				assert.equal(await menu.getByRole('menuitem', { name, exact: true }).locator('svg.icon path').getAttribute('d'), ICONS[icon], name);
			if (process.env.DATUM_SHOTS) await page.screenshot({ path: `${process.env.DATUM_SHOTS}/tab-icons.png` });
			await page.keyboard.press('Escape');

			await pick(page, 'cli');
			assert.deepEqual(await rootTabs(page), ['main', 'cli']);
			assert.equal(await activeRootTab(page), 'cli');
			assert.equal(await page.locator('.root-bar [role="tab"][data-layout="cli"].preview').count(), 0, 'cli is a preview');
			assert.deepEqual(await titles(page), ['cli']);
			assert.deepEqual(await offered(page), [...SHIPPED, 'main', 'New layout']);
			// Two root tabs are the root bar's alone: the root pane draws no strip of its own.
			assert.equal(await page.locator('section.root > .titlebar').count(), 0, 'the root drew a second strip');

			// Kept at once (da_i6mpb36b).
			await app.reload();
			assert.deepEqual(await rootTabs(page), ['main', 'cli']);
			assert.equal(await activeRootTab(page), 'cli');

			// A saved layout is offered by name, after the shipped ones, with no reload.
			await layouts(app, 'saveLayout', { version: 1, name: 'mine', root: { id: 'm', icon: 'star', tabs: [{ id: 'm-tab', content: { id: 'm-w', kind: 'nowview', settings: {} } }], active: 0, bar: { edge: 'top', align: 'start' } } });
			assert.deepEqual(await offered(page), [...SHIPPED, 'mine', 'main', 'New layout']);
		});

		// Which tabs are open is per device (vividn: the selection is not synced).
		await withApp(async ({ page }) => {
			assert.deepEqual(await rootTabs(page), ['main']);
		}, DESKTOP);
	});
	// da_txwrkvpt, vividn 2026-12-24: «The menu should be preknown before hand and drawn immediately and compeletely».
	test('the «⋯» draws every layout in the frame it opens, a grid as wide as the screen, reading nothing; so does one just loaded', async () => {
		await withApp(async (app) => {
			const { page } = app;
			const root = (id) => ({ id, tabs: [{ id: `${id}-tab`, content: { id: `${id}-w`, kind: 'nowview', settings: {} } }], active: 0, bar: { edge: 'top', align: 'start' } });
			/** The menu one frame after the tap, and how many commands were asked meanwhile. */
			const first = () =>
				page.evaluate(async () => {
					let asked = 0;
					const previous = window.datum.setRunner((...args) => ((asked += 1), previous(...args)));
					document.querySelector('.root-bar button.opener').click();
					await new Promise((r) => requestAnimationFrame(r));
					window.datum.setRunner(previous);
					const menu = document.querySelector('[role="menu"]');
					const { left, right, top, bottom } = menu.getBoundingClientRect();
					const tiles = [...menu.querySelectorAll('[role="menuitem"]')].map((b) => b.textContent.replace('+', '').replace(/\s+/g, ' ').trim());
					return { tiles, asked, left, right, inside: top >= 0 && bottom <= innerHeight, scrolls: menu.scrollWidth > menu.clientWidth };
				});
			const whole = (tiles, width) => ({ tiles, asked: 0, left: 0, right: width, inside: true, scrolls: false });

			await layouts(app, 'saveLayout', { version: 1, name: 'mine', root: root('m') });
			await layouts(app, 'installKitLayout', { version: 1, name: 'theirs', root: root('t') }, 'focus');
			// A save named as a shipped layout reads is a tile of its own.
			await layouts(app, 'saveLayout', { version: 1, name: 'Home', root: root('h') });
			await app.idle();
			const every = [...SHIPPED, 'Home', 'mine', 'theirs focus', 'main', 'New layout'];
			for (const width of [360, 390]) {
				await page.setViewportSize({ width, height: 780 });
				await rootSettled(page);
				assert.deepEqual(await first(), whole(every, width));
				if (process.env.DATUM_SHOTS) await page.screenshot({ path: `${process.env.DATUM_SHOTS}/chooser-${width}.png` });
				await page.keyboard.press('Escape');
			}
			// The arrows walk it as it is drawn: down a row, and along one.
			await add(page).click();
			const focused = () => page.evaluate(() => document.activeElement.textContent.trim());
			await page.keyboard.press('ArrowRight');
			assert.equal(await focused(), 'Fields');
			await page.keyboard.press('ArrowDown');
			const [from, to] = await page.evaluate(() => [document.querySelectorAll('[role="menuitem"]')[1], document.activeElement].map((b) => b.getBoundingClientRect().toJSON()));
			assert.ok(to.x === from.x && to.y > from.y, `down went from ${from.x},${from.y} to ${to.x},${to.y}`);
			await page.keyboard.press('Escape');

			// Deleted, it goes, with no reload; and a load draws what was held.
			await layouts(app, 'deleteLayout', 'Home');
			await app.idle();
			await page.reload();
			await page.waitForFunction(() => window.datum?.setRunner && document.querySelector('.root-bar button.opener:enabled'));
			const left = every.toSpliced(SHIPPED.length, 1);
			assert.deepEqual(await first(), whole(left, 390));
			await page.keyboard.press('Escape');
			assert.deepEqual(
				await page.evaluate(() => JSON.parse(localStorage.getItem('datum.layout.saves.v1.datum')).map((l) => l.name)),
				['mine', 'theirs']
			);

			await pick(page, 'mine');
			assert.equal(await activeRootTab(page), 'mine');
			assert.equal(await page.locator('.root-bar .temp[data-layout="mine"]').count(), 1);
			assert.deepEqual(app.errors, []);
		}, { viewport: { width: 390, height: 780 } });
	});
});

describe('a new layout', () => {
	// da-1a9fh, da_xfvu699q, vividn 2026-12-14: «+ new layout, which let's you define your own. It goes
	// immediately into modify mode for making the new layout. Until there is a widget in a layout, do not
	// allow "save", just "cancel"».
	test('+ «New layout» opens a blank one in modify mode, Cancel alone: Cancel leaves nothing; a widget brings Save, which keeps it past a reload', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			const bar = page.locator('.modify-bar');
			const exits = () => bar.locator('.exits button').allTextContents();
			const mine = () => layouts(app, 'listLayouts').then((l) => l.filter((x) => x.source === 'user').map((x) => x.name));

			await pick(page, 'New layout');
			await bar.waitFor();
			assert.deepEqual(await rootTabs(page), ['main', 'New layout']);
			assert.equal((await bar.locator('.name-box .name').textContent()).trim(), 'New layout');
			assert.deepEqual(await titles(page), ['empty']);
			assert.deepEqual(await exits(), ['Cancel']);
			// Enter saves nothing while it holds no widget.
			await page.evaluate(() => document.activeElement?.blur());
			await page.keyboard.press('Enter');
			assert.deepEqual(await exits(), ['Cancel']);
			await bar.getByRole('button', { name: 'Cancel', exact: true }).click();
			await bar.waitFor({ state: 'detached' });
			await settled(page);
			assert.deepEqual(await rootTabs(page), ['main']);
			assert.deepEqual(await mine(), []);

			await pick(page, 'New layout');
			await bar.waitFor();
			const empty = page.locator('section.pane[data-title="empty"]');
			await empty.locator('> .titlebar .edits').getByRole('button', { name: 'Change Widget', exact: true }).click();
			await chooser(page).waitFor();
			await chooser(page).locator('button').filter({ hasText: exactly('nowview') }).click();
			await chooser(page).waitFor({ state: 'detached' });
			await until(exits, (e) => e.join() === 'Save,Cancel');
			await bar.getByRole('button', { name: 'Save', exact: true }).click();
			await bar.waitFor({ state: 'detached' });
			await until(mine, (m) => m.includes('New layout'));

			await app.reload();
			assert.deepEqual(await rootTabs(page), ['main', 'New layout']);
			assert.equal(await activeRootTab(page), 'New layout');
			assert.deepEqual(await titles(page), ['nowview']);
			assert.deepEqual(app.errors, []);
		});
	});
});

describe('a URL', () => {
	test('/nowview, /stats and /now open that tab; a reload on /stats lands on stats', async () => {
		await shared.wipe(async (app) => {
			const { page } = app;
			await app.goto('/nowview');
			assert.deepEqual(await rootTabs(page), ['main', 'nowview']);
			assert.equal(await activeRootTab(page), 'nowview');
			assert.equal(new URL(page.url()).pathname, '/', 'the URL did not go back to /');

			await app.goto('/stats');
			assert.equal(await activeRootTab(page), 'stats');
			await page.locator('section.pane[data-title="stats"]').waitFor();
			await app.reload();
			assert.equal(await activeRootTab(page), 'stats');

			// The old route is an alias: the same layout, the temporary tab in the last one's place (da_t8tn2xum).
			await app.goto('/now');
			assert.deepEqual(await rootTabs(page), ['main', 'nowview']);
			assert.equal(await activeRootTab(page), 'nowview');
			assert.deepEqual(app.errors, []);
		});
	});

	// Before a test that navigates first (`wipe` then `goto`): a notice page
	// draws no tree, and the next `solo` or `room` would boot `/` again to
	// get off it — a boot the navigation here pays for anyway (da-iwikb).
	test('/no-such-thing is a quiet notice with a link home', async () => {
		await shared.wipe(async (app) => {
			await app.page.goto(new URL('/no-such-thing', app.page.url()).href);
			const notice = app.page.locator('main .notice');
			await notice.waitFor();
			assert.match(await notice.innerText(), /no-such-thing/);
			assert.equal(await notice.locator('a[href="/"]').count(), 1);
			assert.deepEqual(await rootTabs(app.page), ['main']);
		});
	});

	// The widget bar became the fields widget (da-c7u8); its old name is an alias.
	test('/fields, /widgets and /widgetbar open the collect widget alone', async () => {
		await shared.wipe(async (app) => {
			const { page } = app;
			for (const path of ['/fields', '/widgets', '/widgetbar']) {
				await app.goto(path);
				assert.deepEqual(await rootTabs(page), ['main', 'fields']);
				assert.equal(await activeRootTab(page), 'fields');
				await page.locator('section.pane[data-title="collect"] .hint.empty').waitFor();
				assert.deepEqual(await titles(page), ['collect']);
			}
			assert.deepEqual(app.errors, []);
		});
	});

	// The widget's files are called Fields* now (da-850j) but its KIND ID is
	// `widgetbar` still, because that id is the key in every layout already
	// saved. This is the JSON an older build wrote: it must still draw.
	test('a layout saved under the old kind id still opens the fields widget', async () => {
		await shared.wipe(async (app) => {
			const { page } = app;
			await layouts(app, 'saveLayout', {
				version: 1,
				name: 'old',
				root: { id: 'o', tabs: [{ id: 'o-tab', content: { id: 'o-w', kind: 'widgetbar', settings: {} } }], active: 0, bar: { edge: 'top', align: 'start' } }
			});
			await app.goto('/old');
			assert.deepEqual(await titles(page), ['collect']);
			await page.locator('section.pane[data-title="collect"] .hint.empty').waitFor();
			assert.deepEqual(app.errors, []);
		});
	});

	// The kind `command` became `custom` (da-zqop), which freed the id for
	// the commands widget that took it (da-ltux). Nobody had saved a layout
	// naming it, so it was a PLAIN rename: no `RETIRED_KINDS` arm, no alias
	// — and the absence of a migration is what lets the id mean the new
	// widget now. An arm added «to be safe» would have migrated this widget
	// away the day it landed. Both names are a widget of their own here, and
	// a layout naming either opens as that one.
	test('/custom opens the custom widget and /command the commands widget, each under its own name', async () => {
		await shared.wipe(async (app) => {
			const { page } = app;
			await app.goto('/custom');
			assert.deepEqual(await rootTabs(page), ['main', 'custom']);
			assert.equal(await activeRootTab(page), 'custom');
			assert.deepEqual(await titles(page), ['custom']);
			// Alone at the root the pane draws no title strip, so its ✎ is
			// hidden; what says the widget is there is its own hint, drawn
			// while it has no command.
			await page.locator('section.pane[data-title="custom"] .body p.quiet').waitFor();


			await app.goto('/command');
			assert.deepEqual(await titles(page), ['command']);
			await page.locator('section.pane[data-title="command"] button[data-command="undo"]').waitFor();

			await layouts(app, 'saveLayout', {
				version: 1,
				name: 'a-command',
				root: { id: 'c', tabs: [{ id: 'c-tab', content: { id: 'c-w', kind: 'command', settings: {} } }], active: 0, bar: { edge: 'top', align: 'start' } }
			});
			// Through the `+`, not a third boot: which kind the saved id
			// draws is the claim, and both doors open a layout by its name.
			await pick(page, 'a-command');
			await until(() => activeRootTab(page), (t) => t === 'a-command');
			assert.deepEqual(await titles(page), ['command']);
			await page.locator('section.pane[data-title="command"] button[data-command="db"]').waitFor();
			assert.deepEqual(app.errors, []);
		});
	});

	// The deployed site serves every path from adapter-static's fallback
	// (vite.config.ts), the shape of a plain bucket — so `/stats` has to
	// work with no route file of its own, against the BUILT output. The same
	// bare server isolation.test.mjs uses: no headers, index.html for any
	// path it does not have.
	test('/stats works from the built output behind a fallback-only server', async () => {
		const build = fileURLToPath(new URL('../build', import.meta.url));
		const server = http.createServer((req, res) => {
			let file = path.join(build, decodeURIComponent(new URL(req.url, 'http://x').pathname));
			if (!file.startsWith(build) || !fs.existsSync(file) || fs.statSync(file).isDirectory()) file = path.join(build, 'index.html');
			const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm', '.json': 'application/json', '.webmanifest': 'application/manifest+json', '.png': 'image/png' };
			res.writeHead(200, { 'content-type': types[path.extname(file)] ?? 'application/octet-stream' });
			fs.createReadStream(file).pipe(res);
		});
		await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
		const browser = await chromium.launch();
		try {
			const page = await browser.newPage({ ...DESKTOP });
			await page.goto(`http://127.0.0.1:${server.address().port}/stats`);
			await page.locator('.root-bar [role="tab"][aria-selected="true"]', { hasText: 'stats' }).waitFor();
			await page.locator('section.pane[data-title="stats"]').waitFor();
		} finally {
			await browser.close();
			await new Promise((resolve) => server.close(resolve));
		}
	});
});

describe('the acts', () => {
	test('a split shows the dot; Cancel undoes it; Save keeps it', async () => {
		// In a ROOM (da-xamd): the tree is `main`'s, the name is this test's,
		// and the save this makes is nobody else's to meet.
		await shared.room('act-split', async (app, room) => {
			const { page } = app;
			// Kept first: a tap on a preview keeps it (da_1519fev6).
			await keepRoot(page);
			assert.deepEqual(await dotted(page), []);

			await manage(page, 'tail', 'split: a new pane to the right');
			assert.deepEqual(await titles(page), ['dayview', 'cli', 'nowview', 'tail', 'empty', 'custom', 'collect']);
			assert.deepEqual(await dotted(page), [room]);

			await leaveLayoutMode(page, 'reset');
			await until(() => dotted(page), (d) => d.length === 0);
			assert.deepEqual(await titles(page), ['dayview', 'cli', 'nowview', 'tail', 'custom', 'collect']);

			await manage(page, 'tail', 'split: a new pane to the right');
			await fill(page, 'nowview');
			await page.locator('section.pane[data-title="nowview"]').nth(1).locator('svg.svg').waitFor();
			await act(page, 'save');
			await until(() => dotted(page), (d) => d.length === 0);
			assert.deepEqual(
				(await layouts(app, 'listLayouts')).map((l) => l.name),
				[room]
			);
			const saved = await layouts(app, 'loadLayout', room);
			// The save is the tree as shown: the tail's row split, nowview beside it.
			const kinds = JSON.stringify(saved.root).match(/"kind":"nowview"/g);
			assert.equal(kinds.length, 2, 'the second nowview was not saved');
			assert.deepEqual(await titles(page), ['dayview', 'cli', 'nowview', 'tail', 'nowview', 'custom', 'collect']);
		});

		// A second device loads the saved tree.
		// (A second CONTEXT is a second OPFS, so the save is carried across
		// by hand: what this checks is that a saved `main` shadows the built-in.)
	});

	// da_gx4w2m32, vividn: «switching between tabs on a pane in a layout causes the layout to be marked as changed
	// when it is not on the default tab, that doesn't seem right». The open tab is viewing; moving one is an edit.
	test('switching a pane’s tab leaves a saved layout unmodified; moving a tab out modifies it', async () => {
		await shared.room('act-tabs', async (app, room) => {
			const { page } = app;
			await addTab(page, 'tail', 'aliases');
			await leaveLayoutMode(page);
			await act(page, 'save');
			await until(() => dotted(page), (d) => d.length === 0);
			const strip = page.locator('section.pane [role="tablist"] [role="tab"]');
			// The open tab's own tap renames it (da_vmp1152r): start from the other.
			for (const name of ['tail', 'aliases']) {
				await strip.filter({ hasText: exactly(name) }).click();
				await until(() => strip.filter({ hasText: exactly(name) }).getAttribute('aria-selected'), (s) => s === 'true');
				assert.deepEqual(await dotted(page), [], `on ${name}, the layout reads modified`);
			}
			await manage(page, 'aliases', 'break out: this widget below');
			await leaveLayoutMode(page);
			await until(() => dotted(page), (d) => d.includes(room));
		});
	});

	test('save as renames this copy to mine and leaves the layout it came from alone', async () => {
		// The room stands in for what `main` was here: `save as` moves THIS
		// copy to the new name, and the layout it was a copy of keeps its own.
		await shared.room('act-as', async (app) => {
			const { page } = app;
			await manage(page, 'tail', 'split: a new pane to the right');
			page.once('dialog', (dialog) => dialog.accept('mine'));
			await act(page, 'save-as');
			await until(() => rootTabs(page), (t) => t.includes('mine'));
			assert.deepEqual(await rootTabs(page), ['main', 'mine']);
			assert.deepEqual(await dotted(page), []);
			assert.deepEqual(await titles(page), ['dayview', 'cli', 'nowview', 'tail', 'empty', 'custom', 'collect']);
			// The room's own save is the keep that modify mode made on the way in (da_1519fev6).
			assert.deepEqual(
				(await layouts(app, 'listLayouts')).map((l) => l.name).sort(),
				['act-as', 'mine']
			);
			// day was never saved and keeps no draft of the edit; it is the
			// default still.
			await front(page, 'main');
			assert.deepEqual(await titles(page), ['dayview', 'cli', 'nowview', 'tail', 'custom', 'collect']);
			assert.deepEqual(await dotted(page), []);

			// Both open, both tail panes editable on their own: a split in
			// mine's tail leaves main's alone.
			await front(page, 'mine');
			await addTab(page, 'tail', 'aliases');
			assert.deepEqual(await page.locator('section.pane [role="tablist"] [role="tab"]').allInnerTexts(), ['tail', 'aliases']);
			await front(page, 'main');
			assert.equal(await page.locator('section.pane [role="tablist"]').count(), 0, 'the tab strip leaked into day');
			assert.deepEqual(await dotted(page), ['mine']);
			assert.deepEqual(app.errors, []);
		});
	});

	// Its versions are modify mode's version selector (da_wvwkgi0q), layout-mode.test.mjs.
	test('a saved day is what another device opens', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			await manage(page, 'custom', 'Close pane');
			assert.deepEqual(await titles(page), ['dayview', 'cli', 'nowview', 'tail', 'collect']);
			await act(page, 'save');
			await until(() => dotted(page), (d) => d.length === 0);
			const saved = await layouts(app, 'loadLayout', 'main');

			// Another tab of the same browser, opened fresh: no draft of its
			// own (the draft is per name, and this one was cleared by the
			// save), so what it shows is the save.
			await page.evaluate(() => localStorage.removeItem('datum.layout.root.v1'));
			const other = await app.newTab();
			try {
				assert.deepEqual(await titles(other.page), ['dayview', 'cli', 'nowview', 'tail', 'collect']);
				assert.deepEqual(await dotted(other.page), []);
				assert.deepEqual(await layouts(other, 'loadLayout', 'main'), saved);
			} finally {
				await other.page.close();
			}
		});
	});

	test('a room after a test that SAVED main is main as it ships, not the save (da-x92rt)', async () => {
		await shared.solo(async ({ page }) => {
			await manage(page, 'custom', 'Close pane');
			await act(page, 'save');
			await until(() => dotted(page), (d) => d.length === 0);
		});
		await shared.room('after-save', async ({ page }) => {
			assert.deepEqual(await titles(page), ['dayview', 'cli', 'nowview', 'tail', 'custom', 'collect']);
		});
	});

	// The review thread on #168: the cross-tab refresh decided "unmodified"
	// before its awaited load, so an edit made meanwhile was overwritten.
	test('an edit in tab A survives a save from tab B, dot and all', async () => {
		await shared.solo(async (a) => {
			const b = await a.newTab();
			try {
				await manage(a.page, 'tail', 'split: a new pane to the right');
				assert.deepEqual(await dotted(a.page), ['main']);
				assert.deepEqual(await dotted(b.page), []);

				const heard = await a.spyOnRunner();
				await manage(b.page, 'custom', 'Close pane');
				await act(b.page, 'save');
				await until(() => dotted(b.page), (d) => d.length === 0);
				// A hears the save — it reads the saved layout back from
				// `_internal` — and once that has answered, its baseline has
				// moved and its edit has not.
				await until(heard, (argvs) => argvs.some((argv) => argv[0] === '--db' && argv[1] === '_internal'));
				await a.idle();
				await settled(a.page);
				assert.deepEqual(await titles(a.page), ['dayview', 'cli', 'nowview', 'tail', 'empty', 'custom', 'collect']);
				assert.deepEqual(await dotted(a.page), ['main']);
				// And a tab that was not edited follows: a third tab, and B itself.
				assert.deepEqual(await titles(b.page), ['dayview', 'cli', 'nowview', 'tail', 'collect']);
			} finally {
				await b.page.close();
			}
		});
	});
});

describe('the bottom bar', () => {
	test('a typed line is run and receipted with the hid from the listing; a press ghosts in the field; foo is an error', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			const echoed = (await app.echoes()).length;
			// The receipt is the output's, which every load starts closed (da_u6ng35af).
			await unfold(page);
			const input = page.locator('.prompt-bar input');
			// Tracked, so the collect widget has a button to press (da-c7u8).
			await app.run(['setup', 'coffee', '--verb', 'occur']);
			await input.fill('occur coffee');
			await input.press('Enter');
			await until(() => receipt(page).textContent(), (t) => t.startsWith('MOMENT · '));
			await app.idle();
			const { rows } = await app.tailRows();
			assert.equal(rows.length, 1);
			// The entry's shape and its hid, and what the command did to it (da-hxjrk).
			const [word, hid] = (await receipt(page).textContent()).split(' · ');
			assert.equal(word, 'MOMENT');
			assert.equal(await receipt(page).locator('.action').getAttribute('title'), 'MOMENT');
			assert.ok(hid.length >= 4 && rows[0].hid.startsWith(hid), `the receipt's ${hid} is not the row's ${rows[0].hid}`);
			assert.equal(await receipt(page).evaluate((el) => el.classList.contains('error')), false);
			// As if typed at the CLI widget: it is in its scrollback.
			assert.deepEqual((await app.echoes()).slice(echoed), ['occur coffee']);

			// A widget-bar press: the bar's field GHOSTS the command — beside
			// the prompt, never as the box's value (da-jprg) — and the
			// receipt is the press's. A second on: the clock is held, and a
			// second coffee at the first one's instant is the first again.
			await app.clock.forward(1000);
			const saw = await app.watchGhosts();
			// Under a pending verb: a bare tap only opens the field (da-w6437).
			await input.fill('moment ');
			// The open output pops over collect's foot (da_u6ng35af): put away for the press, and back to read.
			await fold(page);
			await page.locator('.bar button.widget[data-field="coffee"][data-act="run"]').click();
			await saw('moment coffee');
			await unfold(page);
			assert.equal(await input.inputValue(), '', 'the press became the input\'s value');
			await until(() => receipt(page).textContent(), (t) => t.startsWith('MOMENT · ') && t !== `MOMENT · ${hid}`);
			await app.idle();
			assert.equal((await app.tailRows()).rows.length, 2);
			await page.waitForFunction(() => !document.querySelector('.prompt-bar .ghost'));
			assert.equal(await input.inputValue(), '');

			// An error echoes no document, so the result area shows the CLI's
			// own stderr lines and is marked (da-xfa4).
			await input.fill('foo');
			await input.press('Enter');
			await page.locator('.prompt-bar .group:first-child .raw.error').waitFor();
			assert.equal(await receipt(page).count(), 0, 'an error drew a document');
			const said = await app.runLine('foo');
			const firstLine = said.stderr.replace(/\x1b\[[0-9;]*m/g, '').split('\n').find((l) => l.trim()).trim();
			assert.equal((await rawResult(page).innerText()).split('\n')[0], firstLine);
			assert.equal(
				await rawResult(page).evaluate((el) => getComputedStyle(el).color),
				'rgb(244, 100, 90)'
			);
			assert.deepEqual(app.errors, []);
		});
	});

	// The page's one command line and its status line (da-rfs9): tall
	// enough to stand out — absolute heights, not "bigger than before" —
	// and the CLI widget is only the scrollback it types into. da-xfa4 gave it a
	// result area above the input row and fixed the whole thing at 6rem;
	// da-ckw3 made the two sections EQUAL (vividn: "so 50/50") at 3.6rem
	// each, and then vividn on that build: "Decrease the height of the input
	// bar. There is a lot of wasted padding" and "increase the size of the
	// font in the input bar slightly". So they are no longer equal: the
	// input is 2.9rem — one row of 1.25rem text over the 1.1rem strip the
	// ACTION words stand in — the output is still 3.6rem, and the hairline
	// between the bar and the dashboard is the odd pixel. 46.4 + 57.6 + 1.
	// da-mwp4m made the output a share of the page, «where the command
	// widget is now by default»: 15% of it between 3.6rem and 8rem, so at
	// 1280x800 the OPEN bar, which every screen starts on, was 46.4 + 114 +
	// 1. da-7xp82 made it one entry tall, «it is too tall right now»: four
	// lines of 0.8rem × 1.35, a line more, 2 × 0.25rem and its rule, so
	// 46.4 + 95.4 + 1. da-hxjrk framed the command and each entry, the time
	// and the labels on the frames' borders: three lines, the two labels
	// (1.89 × 0.8rem), the four borders, a line more, the padding and the
	// rule, so 46.4 + 106.3 + 1. da_ljl0j4av's field segment and key boxes are
	// drawn on an input of 52: 52 + 105.3 + 1. The window stays absolute.
	test('stands out at 156–162px with a ≥1.05rem prompt; the CLI has no prompt, and the bar and a chip land in its scrollback', async () => {
		// The shared desktop, resized: `home` puts its own size back for the
		// next test. The scrollback is the shared page's, so the echoes and
		// documents read are the ones past what was there when this began.
		await shared.solo(async (app) => {
			const { page } = app;
			await page.setViewportSize({ width: 1280, height: 800 });
			// Two frames, so the bar has measured the page it is a share of.
			await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
			// Its output open, which every load starts closed (da_u6ng35af).
			await unfold(page);
			const echoed = (await app.echoes()).length;
			// From the output's top to the bar's foot: the output pops over the page, outside the bar's own box (da_u6ng35af).
			const { height, font, rem } = await page.evaluate(() => ({
				height: document.querySelector('.prompt-bar').getBoundingClientRect().bottom - document.querySelector('.prompt-bar .section.output').getBoundingClientRect().top,
				font: parseFloat(getComputedStyle(document.querySelector('.prompt-bar input')).fontSize),
				rem: parseFloat(getComputedStyle(document.documentElement).fontSize)
			}));
			assert.ok(height >= 156 && height <= 162, `the bottom bar is ${height}px tall at 1280x800`);
			assert.ok(font >= 1.05 * rem, `the prompt's input is ${font}px on a ${rem}px rem`);

			const repl = page.locator('section[data-pane="repl"]');
			assert.equal(await repl.count(), 1);
			assert.equal(await repl.locator('input, .line').count(), 0, 'the CLI widget still has a prompt of its own');

			// Tracked, so the collect widget has a button to press (da-c7u8).
			await app.run(['setup', 'coffee', '--verb', 'occur']);
			const docs = await repl.locator('.doc').count();
			await app.submit('occur coffee');
			await until(() => receipt(page).textContent(), (t) => /^MOMENT · \S+$/.test(t));
			assert.deepEqual((await app.echoes()).slice(echoed), ['occur coffee']);
			// The scrollback carries the command's DOCUMENT, not its printed
			// lines: the web asks every command it runs for `--show json`
			// (da-xfa4), so both surfaces draw the same sections. This
			// command's: the pane's newest, past the ones already there.
			await until(() => repl.locator('.doc').count(), (n) => n > docs);
			assert.match(
				await repl.locator('.doc').last().innerText(),
				/MOMENT[\s\S]*coffee/,
				"the entry's shape is not in the scrollback"
			);

			// The open output pops over collect's foot (da_u6ng35af): put away for the press.
			await fold(page);
			await app.pressWidget('coffee');
			assert.deepEqual((await app.echoes()).slice(echoed), ['occur coffee', 'moment coffee']);

			await app.submit('tail');
			const input = page.locator('.prompt-bar input');
			await page.waitForFunction(() => document.querySelector('.prompt-bar input').value === '');
			await input.press('ArrowUp');
			assert.equal(await input.inputValue(), 'tail');
		});
	});

	// REFUSED rather than never settled: both leave the app in memory, and a
	// handle that never settles holds the boot for `ACQUIRE_DEADLINE_MS`
	// (5 s, #lib/cli.ts) first. That path is storage.test.mjs's (`NEVER`);
	// what this test reads is the bar once memory is where the rows are.
	test('memory-only storage turns the bar orange, and says the storage sentence over it in words', async () => {
		await withApp(
			async ({ page, bannerText }) => {
				const bar = page.locator('.prompt-bar');
				await page.waitForFunction(() => document.querySelector('.prompt-bar').classList.contains('alarm'));
				assert.equal(await bar.evaluate((el) => getComputedStyle(el).borderTopColor), 'rgb(232, 130, 12)');
				// The note's claim, one store in three places: memory.
				const title = await bar.getAttribute('title');
				assert.match(title, /\bmemory\b/);
				assert.ok((await bannerText()).endsWith(title), `the bar says ${title}`);
				// Shown, not only a title a phone never hovers (da-lkhwp).
				const line = page.locator('.prompt-bar .unsaved');
				assert.ok(await line.isVisible(), 'no line over the bar');
				assert.equal(await line.innerText(), title);
			},
			{
				...DESKTOP,
				prepare: inWorker(
					"FileSystemFileHandle.prototype.createSyncAccessHandle = () => Promise.reject(new DOMException('refused', 'SecurityError'));"
				)
			}
		);
	});

	test('a pill set programmatically shows, and a press on it removes it', async () => {
		await onBar(async (app) => {
			const { page } = app;
			await page.evaluate(() => window.datum.bar.setPills([{ id: 'when', text: '-t 0700', kind: 'time' }]));
			const pill = page.locator('.prompt-bar .pill');
			// The × beside the label is a mark inside the remove button now
			// (da-tnv3), so the pill's own text is the label's.
			assert.equal(await pill.locator('.label').textContent(), '-t 0700');
			await pill.locator('button.remove').click();
			assert.equal(await page.locator('.prompt-bar .pill').count(), 0);
			assert.deepEqual(await page.evaluate(() => window.datum.bar.pills()), []);
		});
	});

	test('a submit runs typed + pills, then an unlocked pill clears on success', async () => {
		await onBar(async (app) => {
			const { page } = app;
			const seen = await app.spyOnRunner();
			await page.evaluate(() => window.datum.bar.setPills([{ id: 'when', text: '-t 0700', kind: 'time' }]));
			const input = page.locator('.prompt-bar input');
			await input.fill('occur tea');
			await input.press('Enter');
			// After, not before: the CLI takes no flag before its verb (da-c7u8).
			await until(seen, (argvs) => argvs.some((a) => a[0] === 'occur'));
			assert.ok(
				(await seen()).some((a) => JSON.stringify(a) === JSON.stringify(['occur', 'tea', '-t', '0700'])),
				JSON.stringify(await seen())
			);
			await page.waitForFunction(() => document.querySelectorAll('.prompt-bar .pill').length === 0);
			assert.deepEqual(await page.evaluate(() => window.datum.bar.pills()), []);
		});
	});

	test('a locked pill survives a successful press; an unlocked one does not', async () => {
		await onBar(async (app) => {
			const { page } = app;
			const seen = await app.spyOnRunner();
			await page.evaluate(() =>
				window.datum.bar.setPills([{ id: 'when', text: '-t 0700', kind: 'time', locked: true }])
			);
			await page.locator('.prompt-bar .pill button.remove').click({ button: 'right' });
			assert.equal(await page.evaluate(() => window.datum.bar.pills()[0].locked), false);

			// Re-lock it, then run twice: the pill and its time survive both.
			await page.locator('.prompt-bar .pill button.remove').click({ button: 'right' });
			assert.ok((await page.locator('.prompt-bar .pill').getAttribute('class')).split(' ').includes('locked'));

			for (let i = 0; i < 2; i++) {
				const input = page.locator('.prompt-bar input');
				await input.fill('occur tea');
				await input.press('Enter');
				await until(seen, (argvs) => argvs.filter((a) => a[0] === 'occur').length === i + 1);
			}
			assert.deepEqual(
				(await seen()).filter((a) => a[0] === 'occur'),
				[
					['occur', 'tea', '-t', '0700'],
					['occur', 'tea', '-t', '0700']
				]
			);
			assert.equal(await page.locator('.prompt-bar .pill').count(), 1, 'the locked pill survives');
		});
	});

	test('a failed command leaves its pill in place', async () => {
		await onBar(async (app) => {
			const { page } = app;
			await page.evaluate(() => window.datum.bar.setPills([{ id: 'when', text: '-t 0700', kind: 'time' }]));
			const input = page.locator('.prompt-bar input');
			await input.fill('foo');
			await input.press('Enter');
			// Two links, waited for one at a time, so a timeout says which
			// broke (da-w5m40): run #649 waited 30 s on the drawn error with
			// its neighbours fast and nothing in flight after, so the command
			// was either never run or run and not drawn — one wait on the
			// drawing could not tell those apart. The CLI widget's echo is the
			// run; the bar's red line is the drawing; a submit that threw is
			// a page error, which this test never read.
			await until(
				async () => ({ echoes: await app.echoes(), errors: app.errors }),
				(seen) => seen.errors.length > 0 || seen.echoes.some((e) => e.startsWith('foo'))
			);
			assert.deepEqual(app.errors, []);
			await page.locator('.prompt-bar .group:first-child .raw.error').waitFor();
			assert.equal(await page.locator('.prompt-bar .pill').count(), 1, 'a failed command keeps the pill');
		});
	});

	// The pills moved INSIDE the prompt in da-xfa4 — vividn: "move the -t
	// pills to be just slightly to the right of the >, so that they are
	// visible as you type text" — so what "after the input" means is no
	// longer DOM order but where they are drawn: past the caret, over the
	// box, and inside it.
	test('the pills are drawn inside the box', async () => {
		await onBar(async (app) => {
			const { page } = app;
			await page.evaluate(() => window.datum.bar.setPills([{ id: 'when', text: '-t 0700', kind: 'time' }]));
			await page.locator('.prompt-bar .pill').waitFor();
			const seen = await page.evaluate(() => {
				const box = (s) => document.querySelector(s).getBoundingClientRect();
				return {
					pill: box('.prompt-bar .pill'),
					field: box('.prompt-bar .field')
				};
			});
			assert.ok(
				seen.pill.left >= seen.field.left - 1 && seen.pill.right <= seen.field.right + 1,
				'the pill is outside the box'
			);
		});
	});
});

describe('the cycle guard', () => {
	test('a layout that embeds itself loads as a notice, not a recursion', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			// A saved `main` whose tail is a tab holding `main`.
			const tree = await page.evaluate(() => window.datum.shell.extract(window.datum.layout.current().root.tabs[0]));
			const tail = JSON.stringify(tree).replace(/\{"id":"tail-tab","content":\{"id":"tail-widget","kind":"tail","settings":\{\}\}\}/, '{"id":"tail-tab","layout":"main","content":{"id":"tail-widget","kind":"empty","settings":{}}}');
			assert.notEqual(tail, JSON.stringify(tree), 'the tail tab was not found to replace');
			await layouts(app, 'saveLayout', JSON.parse(tail));
			await app.reload();
			// The tab is the `main` layout's, so it wears that name (da-9puz);
			// what it holds, since it cannot hold itself, is the notice.
			assert.deepEqual(await titles(page), ['dayview', 'cli', 'nowview', 'main', 'custom', 'collect']);
			assert.match(await app.paneText('main'), /cannot hold itself/);
			assert.deepEqual(app.errors, []);
		});
	});

	test('the chooser offers day inside a pane, and a nested layout draws', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			// mine: the nowview alone, then embedded in main's tail.
			await layouts(app, 'saveLayout', { version: 1, name: 'mine', root: { id: 'm', tabs: [{ id: 'm-tab', content: { id: 'm-w', kind: 'nowview', settings: {} } }], active: 0, bar: { edge: 'top', align: 'start' } } });
			await manage(page, 'tail', 'split: a new pane to the right');
			await openChooser(page);
			assert.deepEqual(await chooser(page).locator('button.layout').allInnerTexts(), ['collection', 'mine'], 'main, open above, must not be offered');
			await chooser(page).locator('button', { hasText: exactly('mine') }).click();
			// The pane wears the LAYOUT's name, not its one widget's (da-9puz).
			await page.locator('section.pane[data-title="mine"]').locator('svg.svg').waitFor();
			assert.deepEqual(await titles(page), ['dayview', 'cli', 'nowview', 'tail', 'mine', 'custom', 'collect']);
		});
	});
});

describe('the one chooser', () => {
	// da-uyx1: the one modal that fills a tab. More, the root's `+` until da_ny50xf4t, is a menu of layouts
	// now (da_fm0azkyp), so it is the empty pane's and Change Widget's.
	test("an empty pane offers every layout and widget, minus the pane's ancestors", async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			// A saved layout, so the Layouts section holds more than `main`.
			await layouts(app, 'saveLayout', { version: 1, name: 'mine', root: { id: 'm', tabs: [{ id: 'm-tab', content: { id: 'm-w', kind: 'nowview', settings: {} } }], active: 0, bar: { edge: 'top', align: 'start' } } });
			const every = ['main', 'collection', 'mine', 'dayview', 'cli', 'nowview', 'tail', 'custom', 'command', 'stats', 'chart', 'analyze', 'collect', 'fields', 'aliases', 'sync', 'help', 'welcome', 'docs', 'backups', 'settings', 'conflicts', 'input', 'text'];

			await manage(page, 'tail', 'split: a new pane to the right');
			assert.deepEqual(await titles(page), ['dayview', 'cli', 'nowview', 'tail', 'empty', 'custom', 'collect']);
			await openChooser(page);
			// Every layout and widget, less `main`, which is open above this pane and may not be offered inside
			// itself. More no longer opens it (da_fm0azkyp).
			const fromRoot = every.filter((n) => n !== 'main');
			assert.deepEqual(await offers(page), fromRoot);

			// The keyboard is inside the dialog, on its first item, and Tab
			// walks the rest in the order they are listed.
			const focused = () => page.evaluate(() => document.activeElement?.textContent?.trim());
			assert.equal(await page.evaluate(() => document.activeElement?.closest('dialog.chooser') !== null), true);
			assert.equal(await focused(), fromRoot[0]);
			await page.keyboard.press('Tab');
			assert.equal(await focused(), fromRoot[1]);

			// Escape closes it, hands focus back to the button that opened
			// it, and changes nothing: the pane is still empty.
			await page.keyboard.press('Escape');
			await chooser(page).waitFor({ state: 'detached' });
			assert.equal(await focused(), 'Change Widget');
			await settled(page);
			assert.deepEqual(await titles(page), ['dayview', 'cli', 'nowview', 'tail', 'empty', 'custom', 'collect']);
			assert.deepEqual(app.errors, []);
		});
	});
});

// A kind's id is a saved-layout key (docs/web-conventions.md #10), so a
// widget's id is what a device's stored layouts and drafts hold it by, and
// that is what makes a widget's RETURN safe as well as its retirement.
//
// These two tests are da-22vg's, inverted. The `input` widget went on
// 09-14 and `RETIRED_KINDS` mapped it to `repl`; vividn asked for it back on
// 09-15 (da-3zon) — he wants the box somewhere other than the foot of the
// screen — so the arm is gone and the same id draws the same kind again.
// A layout saved with an input widget BEFORE 09-14 opens as an input once
// more; one that was migrated in the fortnight between was rewritten to
// `repl` by `extract` on its next save and stays a REPL, which is what it
// says it is.
// ⛔ A SETTING NOBODY CHOSE DOES NOT SURVIVE A SAVE (da-r0ydu, canary
// qwen-3-8-2-4t on PR #73). `defaults.ts` used to write
// `dayHeight: DEFAULT_DAY_HEIGHT` into every shipped tree, and a number in
// the strip's settings is what HOLDS its day against its box for good. So
// every layout saved before the day began following its widget carries an
// 85 the reader never picked, and without an arm in `migrated` that reader
// is the one the feature never reaches. `LAYOUT_VERSION` is still 1 and
// nothing else migrates trees, so this is the seam.
describe('a layout saved with the day height the defaults used to write', () => {
	const ROOT_BAR = { edge: 'top', align: 'start' };
	const stripLayout = (settings) => ({
		version: 1,
		name: 'old',
		root: {
			id: 'o',
			active: 0,
			bar: ROOT_BAR,
			tabs: [{ id: 'o-tab', content: { id: 'o-w', kind: 'daystrip', settings } }]
		}
	});
	/** What the strip's handle says — the height actually drawn. */
	const drawn = (page) =>
		page.locator('.dayview .today-line').getAttribute('aria-valuenow').then(Number);
	/** `act` in the strip's modify mode (da-1tmd1), where its lines are handles, then ✓. */
	async function modifying(page, act) {
		await modifyWidget(page, await idOfTitled(page, 'dayview'));
		await act();
		await titledPane(page, 'dayview').locator('> .titlebar .way-out').last().click();
		await page.locator('.frame[data-layout-mode]').waitFor({ state: 'detached' });
	}

	test('the OLD DEFAULT is dropped, so the day follows the widget again', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			await layouts(app, 'saveLayout', stripLayout({ dayHeight: 85, freezeToday: true }));
			await pick(page, 'old');
			await until(() => rootTabs(page), (t) => t.includes('old'));
			await page.locator('.dayview .today-line').waitFor();

			// One widget filling the root: the box is far taller than 85, so
			// a day that followed it cannot be mistaken for the saved number.
			await until(() => drawn(page), (n) => n !== 85);
			// And it is `dayFilling` of that box — the box less its ruler,
			// clamped as the strip clamps it (panes.ts). At a whole page the
			// derivation lands past the ceiling, so the clamp is the answer.
			const box = await page.locator('section.pane[data-title="dayview"] .strip').evaluate((el) => el.clientHeight);
			assert.equal(await drawn(page), Math.min(240, Math.max(40, box - 15)), 'the day is not what the box derives');

			// And the tab is not dirty: dropping a setting nobody chose is a
			// READ of the layout, not an edit of it.
			assert.deepEqual(await dotted(page), []);
			assert.deepEqual(app.errors, []);
		});
	});

	// ⛔ AND THE DROP RUNS BOTH WAYS (da-r0ydu, canary qwen-3-8-2-4t on PR
	// #73, round 6). The handle steps by 5 and both clamps are multiples of
	// 5, so a reader whose box derives something else CAN land the day on
	// the retired literal in modify mode, which writes the tree (da-1tmd1). If only `inline` dropped it, the two
	// sides of `modified` would disagree from that instant — the tab's own
	// `extract` keeping the key, the baseline made by `baselineOf` dropping
	// it — and the dot would stay lit THROUGH a save, offering «Restore
	// layout» for a difference no reload would keep. `extract` drops it
	// too, so the tree says what the save says, and the trade stays the one
	// the note states: a chosen 85 cannot be held across a reload either.
	test('a day height dragged onto the retired literal is not saved, and does not light the dot', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			// A layout that says NOTHING about the height, so the day follows
			// and the baseline has no key for the comparison to hold onto.
			// It DOES say the label width the widget defaults to (54,
			// `DEFAULT_LABEL_WIDTH`), so the spine's move below is a change
			// from something the layout holds.
			await layouts(app, 'saveLayout', stripLayout({ freezeToday: true, labelWidth: 54 }));
			await pick(page, 'old');
			await until(() => rootTabs(page), (t) => t.includes('old'));
			const grip = page.locator('.dayview .today-line');
			await grip.waitFor();
			const box = await page.locator('section.pane[data-title="dayview"] .strip').evaluate((el) => el.clientHeight);
			const follows = Math.min(240, Math.max(40, box - 15));
			await until(() => drawn(page), (n) => n === follows);
			// The box must derive something ELSE, or the handle would hand
			// its owner `undefined` and this would test the other rule.
			assert.notEqual(follows, 85, 'the box derives 85, so nothing here is held');

			// Down onto 85 by DRAGGING the handle, which is how a reader
			// gets there. One drop is one re-render of the stack; the
			// keyboard's 5px step took thirty-one of them and was a quarter
			// of this file's time (da-31464).
			await modifying(page, async () => {
				const at = await grip.boundingBox();
				const [x, y] = [at.x + at.width / 2, at.y + at.height / 2];
				await page.mouse.move(x, y);
				await page.mouse.down();
				await page.mouse.move(x, y + follows - 85, { steps: 4 });
				await page.mouse.up();
				await until(() => drawn(page), (n) => n === 85);
			});
			await until(() => drawn(page), (n) => n === 85);

			// The key is sitting in the tree — and the tree still reads as
			// the save does, because `extract` drops it the way `inline`
			// does. Without the outbound arm the dot lights here and stays
			// lit THROUGH a save, offering «Restore layout» over a
			// difference no reload would keep.
			assert.deepEqual(await dotted(page), [], 'the tab is dirty over a key no save would keep');

			// Now move the OTHER size, which the layout DOES have a value
			// for. That gives the save something observable to carry and a
			// dot that genuinely lit — so the two assertions below are a
			// save landing and a dot CLEARING, not a pair that would read
			// the same if nothing had happened at all.
			await modifying(page, async () => {
				await page.locator('.dayview .spine').focus();
				await page.keyboard.press('ArrowRight');
			});
			await until(() => dotted(page), (d) => d.length === 1);

			// And the save carries the label width and no day height —
			// which is the whole bug in one line: without the outbound drop
			// the save writes an 85 the baseline will not have, so the dot
			// never goes out again.
			await chooseRoot(page, 'Save');
			const stored = await until(
				() => layouts(app, 'loadLayout', 'old').then((l) => l.root.tabs[0].content.settings),
				(s) => s.labelWidth === 59
			);
			assert.equal(stored.dayHeight, undefined, 'the save wrote a day height no reload can read back');
			await until(() => dotted(page), (d) => d.length === 0);

			// So a reload has the day following its widget again — which is
			// the note's «a chosen 85 cannot be saved as held», seen.
			await page.reload();
			await page.waitForFunction(() => typeof window.datum?.run === 'function');
			await grip.waitFor();
			await until(() => drawn(page), (n) => n === follows);
			assert.deepEqual(app.errors, []);
		});
	});

	test('a day height the reader actually chose is kept', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			await layouts(app, 'saveLayout', stripLayout({ dayHeight: 120, freezeToday: true }));
			await pick(page, 'old');
			await until(() => rootTabs(page), (t) => t.includes('old'));
			await page.locator('.dayview .today-line').waitFor();
			await until(() => drawn(page), (n) => n === 120);
			// Held, not derived: the box is nothing like 120 + its ruler.
			const box = await page.locator('section.pane[data-title="dayview"] .strip').evaluate((el) => el.clientHeight);
			assert.notEqual(box - 15, 120, 'the box happens to derive 120, so this proves nothing');
			assert.deepEqual(app.errors, []);
		});
	});
});

describe('a layout naming the widget that went and came back', () => {
	const ROOT_BAR = { edge: 'top', align: 'start' };

	test('a saved layout whose widget is `input` opens as an input widget, unmodified, and saves back as one', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			await layouts(app, 'saveLayout', {
				version: 1,
				name: 'mine',
				root: {
					id: 'm',
					active: 0,
					bar: ROOT_BAR,
					tabs: [{ id: 'm-tab', content: { id: 'm-w', kind: 'input', settings: {} } }]
				}
			});
			await pick(page, 'mine');
			await until(() => rootTabs(page), (t) => t.includes('mine'));
			assert.deepEqual(await titles(page), ['input']);
			// The widget itself, not just a pane wearing its name: the command
			// line is in the body, and it is not the bar's.
			await page.locator('section.pane[data-title="input"] .input-widget input').waitFor();

			// Read, not edited: no dot on the tab, and nothing logged at the page.
			assert.deepEqual(await dotted(page), []);
			assert.deepEqual(app.errors, []);

			// And `input` is still what a save writes back — nothing rewrites
			// the id on the way out any more. Unmodified, so the shell's save:
			// the menu offers none (da-bfqw4).
			await saveOpenTab(page);
			await until(
				() => layouts(app, 'loadLayout', 'mine'),
				(saved) => saved.root.tabs[0].content.kind === 'input'
			);
		});
	});

	test('/input opens the input widget (the chooser offers it again: «the one chooser» above)', async () => {
		await shared.wipe(async (app) => {
			const { page } = app;
			await app.goto('/input');
			await until(() => rootTabs(page), (t) => t.includes('input'));
			assert.equal(await activeRootTab(page), 'input');
			assert.deepEqual(await titles(page), ['input']);
			await page.locator('.input-widget input').waitFor();
		});
	});
});

describe('on a phone', () => {
	test('the bottom bar is on screen over the root bar, which scrolls sideways rather than wrapping', async () => {
		await withApp(async (app) => {
			const { page } = app;
			const screen = await page.evaluate(() => document.documentElement.clientHeight);
			const bar = await page.locator('.prompt-bar').boundingBox();
			assert.ok(bar.y >= 0 && bar.y + bar.height <= screen + 1, `the bottom bar is off-screen: ${JSON.stringify(bar)} on ${screen}`);
			// A phone starts FOLDED (da-ckw3), so the bar is the input row and
			// the hairline alone — 2.9rem + 1px — and not the open bar's 105.
			// The floor is still a fingertip: the row carries the mark, the
			// clock, the `❯`, the box and the caret, all of them 24px controls.
			assert.ok(bar.height >= 44, `the bottom bar is ${bar.height}px tall on a phone`);
			const input = await page.locator('.prompt-bar input').boundingBox();
			assert.ok(input.width >= 100, `the prompt is ${input.width}px wide`);

			// A pill must not squeeze the line away at phone width: the scrollport
			// keeps its room, and past the pill is the line's last segment, a
			// fingertip's room (conventions #12) a press puts the caret in (da-0eqgg).
			await page.evaluate(() => window.datum.bar.setPills([{ id: 'when', text: '-t 09:00', kind: 'time' }]));
			await page.locator('.prompt-bar .pill').waitFor();
			const line = await page.locator('.prompt-bar .field').boundingBox();
			assert.ok(line.width >= 100, `the line is ${line.width}px wide with a pill`);
			const past = await page.locator('.prompt-bar .segment.last').boundingBox();
			assert.ok(past.width >= 24, `the room past a pill is ${past.width}px wide`);
			await page.evaluate(() => window.datum.bar.removePill('when'));

			// Six kept through the shell's own door, the last through the «…», so its menu is still driven at phone
			// width (canary-deepseek-v4-pro on PR #239): the bar shows six and the temporary tab (da_t8tn2xum).
			const names = ['nowview', 'tail', 'stats', 'custom', 'cli'];
			for (const n of names)
				await page.evaluate(async (n) => {
					await window.datum.shell.open(n);
					await window.datum.shell.placeTab(window.datum.layout.current().root.tabs.find((t) => t.layout === n).id, 0);
				}, n);
			await pick(page, 'dayview');
			await until(() => rootTabs(page), (t) => t.includes('dayview'));
			await app.idle();
			const row = await page.locator('.root-bar').evaluate((el) => {
				return {
					height: el.getBoundingClientRect().height,
					tabs: [...el.querySelectorAll('[role="tab"]')].map((t) => Math.round(t.getBoundingClientRect().top)),
					acts: [...el.querySelectorAll('[role="tab"]')].map((t) => t.getBoundingClientRect().right),
					top: el.getBoundingClientRect().top,
					screen: document.documentElement.clientWidth
				};
			});
			assert.equal(row.tabs.length, 7, `the bar holds ${row.tabs.length}`);
			assert.equal(new Set(row.tabs).size, 1, `the tabs wrapped: ${JSON.stringify(row.tabs)}`);
			// One row of destinations, an icon over a word, at the foot under the bottom bar (da_ny50xf4t), half as tall
			// again as it was (da_fnhwvum4: 57px to 85px).
			assert.ok(row.height < 96, `the root bar is ${row.height}px tall`);
			const under = await page.locator('.prompt-bar').boundingBox();
			assert.ok(under.y + under.height <= row.top + 1, `the bottom bar ends at ${under.y + under.height}, under the root bar's top ${row.top}`);
			for (const right of row.acts) assert.ok(right <= row.screen, `a control is off-screen at ${right}`);
		}, { viewport: { width: 390, height: 844 }, resize: true, device: devices['iPhone 12'] });
	});
});

// da-fu29p: the spec widget's work went to the field widget, so a layout
// saved with one opens as the other (`RETIRED_KINDS`) — not as an untitled
// empty pane — and the field it was saved on is no setting of the new one.
// da-rgyq8: and the field widget is the setup widget, so one saved with
// either opens as setup. da_zv4oi7r4: and setup is in the fields widget, so a
// layout saved with any of them, or the premade catalog, opens as Fields:
// a pane of the setup tab's is a fields widget, nothing lost.
describe('a layout saved with the setup widget, or one it was', () => {
	for (const kind of ['setup', 'spec', 'field', 'premade']) test(`${kind} opens as the fields widget`, async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			await layouts(app, 'saveLayout', {
				version: 1,
				name: 'old',
				root: {
					id: 'o',
					active: 0,
					bar: { edge: 'top', align: 'start' },
					tabs: [{ id: 'o-tab', content: { id: 'o-w', kind, settings: { field: 'mood' } } }]
				}
			});
			await pick(page, 'old');
			await until(() => rootTabs(page), (t) => t.includes('old'));
			await page.locator('.host[data-widget="fieldlist"] button.track').waitFor();
			assert.equal(await page.locator('.host[data-widget="setup"]').count(), 0);
			assert.deepEqual(await dotted(page), [], 'reading a retired kind is not an edit');
			assert.deepEqual(app.errors, []);
		});
	});
});
