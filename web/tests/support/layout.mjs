// The layout tests' vocabulary (da-jdop): finding panes, driving the
// title's menu and the borders, and writing a layout down before the app
// loads.
//
// Shared by the `layout-*.test.mjs` files, which were one file until it
// outgrew the runner's per-file timeout (da-5xg3). The harness is still
// `app.mjs`; nothing here opens a browser.
//
// Panes are found by the id the default layout gives them
// (`#lib/layout/defaults.ts`: `tail`, `repl`, `strip`, …) or by their
// `data-title`, which is the h2 with one tab and the active tab's label
// with more.

import { devices } from 'playwright';
import { until } from './until.mjs';

export const DESKTOP = { viewport: { width: 1280, height: 900 } };
export const PHONE = { device: devices['iPhone 12'] };

/**
 * A pane of a ROOM, by the id `main` gives it (da-xamd).
 *
 * A room is `main`'s tree inlined a SECOND time — `main` itself is still a
 * root tab — and `inline` re-mints an id the tree already holds as
 * `<id>@<name>` (shell.ts), so `main`'s own `tail` is `tail@acts` inside
 * the room called `acts`.
 */
export const inRoom = (room, id) => `${id}@${room}`;

/** Every layout key this device has stored: the open list, the drafts. */
export const layoutStorage = (page) =>
	page.evaluate(() =>
		Object.fromEntries(
			Object.keys(localStorage)
				.filter((k) => k.startsWith('datum.layout.'))
				.sort()
				.map((k) => [k, localStorage.getItem(k)])
		)
	);

/**
 * The widget panes' titles, in DOM order: the layout in front's. The root
 * keeps the layouts it has opened mounted behind it (da-tajsm), hidden.
 */
export const titles = (page) =>
	page.evaluate(() =>
		[...document.querySelectorAll('section.pane')]
			.filter((p) => !p.closest('section.root > .content > .tab-body.behind'))
			// Under a maximize the tree is hidden, and the big pane alone is shown (da-x7xjg).
			.filter((p) => !p.closest('.split.maximized') || p.closest('section.big'))
			.map((p) => p.dataset.title)
	);

/** A pane, by the id the layout gives it. */
export const pane = (page, id) => page.locator(`section[data-pane="${id}"]`);

/**
 * A pane by its TITLE, which is what a copy of a layout keeps when its ids
 * are re-minted (da-xamd): `main`'s `tail` is `tail@acts` inside the room
 * called `acts`, and its title is `tail` in both.
 */
export const titledPane = (page, title) => page.locator(`section.pane[data-title="${title}"]`);

/** What opens a titled pane's menu: its title, or — with several tabs — the tab in front. */
export const titledMenuButton = (page, title) => titledPane(page, title).locator('> .titlebar .edits button.menu');

/** The id of the pane wearing `title`, for the helpers that take one. */
export const idOfTitled = (page, title) => titledPane(page, title).first().getAttribute('data-pane');

export const boxOf = (locator) => locator.boundingBox();

/**
 * Where a tabbed holder's strip lies over the panes under it (da-cesj),
 * from the boxes on the SCREEN: every inner title the strip's box meets,
 * and every inner control its BADGES meet — the `+`, and since da-efr4i
 * the `×` after it. `titles` counts
 * the inner titles looked at, so an empty holder cannot pass for a clear
 * one.
 */
export const overStrip = (page, id) =>
	pane(page, id).evaluate((holder) => {
		const box = (el) => el.getBoundingClientRect();
		const meet = (a, b) => a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;
		const strip = holder.querySelector(':scope > .titlebar');
		const badges = [...strip.querySelectorAll('button.add, button.close')].map((el) => [
			el.classList.contains('add') ? '+' : '×',
			box(el)
		]);
		const inner = [...holder.querySelectorAll(':scope > .content section.pane')];
		const overlaps = inner.flatMap((p) => [
			...[...p.querySelectorAll(':scope > .titlebar :is(.titlebox, .tabs)')]
				.filter((t) => meet(box(strip), box(t)))
				.map(() => `the strip lies over ${p.dataset.title}'s title`),
			...badges.flatMap(([mark, at]) =>
				[...p.querySelectorAll(':scope > .titlebar button')]
					.filter((b) => meet(at, box(b)))
					.map((b) => `the strip's ${mark} lies over ${p.dataset.title}'s ${b.className}`)
			)
		]);
		return { titles: inner.length, overlaps };
	});

export const activeTab = (page, id) =>
	pane(page, id).locator('[role="tab"][aria-selected="true"]').innerText();

/**
 * Wait until two animation frames in a row lay the page out the same.
 *
 * What a test waits for after an input whose effect is the layout: a drop,
 * a swipe, a press on a locked border. Playwright's input calls return once
 * the page has handled the event, and every handler here updates a store,
 * so by the second identical frame whatever the input did is on screen —
 * and whatever it did not do is not coming. Polled from node: a
 * `waitForFunction` predicate that is `async` returns a Promise, which is
 * truthy, so it never waited at all (da-1grm7).
 *
 * The frames' answer is the elements that MOVED between them, each named
 * with its box before and after, so a page that never settles times out
 * saying which element kept moving rather than `false` (da-lbkpg).
 */
export const settled = (page) =>
	until(
		() =>
			page.evaluate(async () => {
				const frame = () => new Promise((resolve) => requestAnimationFrame(resolve));
				const shape = () =>
					[...document.querySelectorAll('section, .cell, [role="separator"], [role="menu"], [role="tab"]')].map((el) => {
						const r = el.getBoundingClientRect();
						return [el, JSON.stringify([r.x, r.y, r.width, r.height, el.getAttribute('aria-selected')])];
					});
				const name = (el) =>
					el.localName +
					['data-pane', 'data-title', 'role', 'class']
						.filter((a) => el.hasAttribute(a))
						.map((a) => `[${a}=${el.getAttribute(a)}]`)
						.join('');
				await frame();
				const before = shape();
				await frame();
				const after = shape();
				if (after.length !== before.length) return [`${before.length} elements became ${after.length}`];
				return after.flatMap(([el, box], i) => (box === before[i][1] ? [] : [`${name(el)} ${before[i][1]} → ${box}`]));
			}),
		(moved) => moved.length === 0
	);

/**
 * What opens a pane's menu: the `⋯` among its edit mode's buttons
 * (da_vmp1152r). A pane not being edited has no menu: `editPane` first.
 */
export const menuButton = (page, id) => pane(page, id).locator('> .titlebar .edits button.menu');

/** A pane's `+`: the badge where the `…` was. */
export const addButton = (page, id) => pane(page, id).locator('.titlebar button.add').first();

/** The page in layout mode (da-vvcxc): the frame says so, as the root bar does. */
export const inLayoutMode = (page) => page.locator('.frame[data-layout-mode]').count().then((n) => n > 0);

/**
 * Into layout mode, by its one door: the open root tab's context menu (a
 * right click). A page already in it is left as it is.
 */
export async function enterLayoutMode(page) {
	if (await inLayoutMode(page)) return;
	await rootMenuButton(page).click({ button: 'right' });
	await page.locator('.frame[data-layout-mode]').waitFor();
}

/**
 * Modify mode's toolbar (da_ivka0y1y), over the tab bar and the input bar: the layout's icon and name boxes at
 * its left, Save and Cancel at its right while something changed, Back alone while nothing has.
 */
export const modifyBar = (page) => page.locator('.modify-bar');
export const applyButton = (page) => modifyBar(page).locator('button.exit.save, button.exit.back');
export const resetButton = (page) => modifyBar(page).locator('button.exit.cancel, button.exit.back');

/**
 * Out of modify mode, and wait for the page to say so: by the toolbar's Save (`save`, which writes the layout)
 * or Cancel (`reset`), Back where nothing changed; or `keep`, the change kept on this device and unsaved, the
 * tab wearing its dot, as a widget's ✓ keeps it (`mode.accept`, which the toolbar's ways out do not take: a test
 * of what a modified tab offers starts there).
 */
export async function leaveLayoutMode(page, how = 'keep') {
	if (!(await inLayoutMode(page))) return;
	if (how === 'keep') await page.evaluate(() => window.datum.mode.accept());
	else await (how === 'reset' ? resetButton(page) : applyButton(page)).click();
	await page.locator('.frame[data-layout-mode]').waitFor({ state: 'detached' });
}

/**
 * Into one pane's edit mode (da-k5hu5) by a right click on its maximize, the
 * desktop's twin of the hold (da_vmp1152r). True where this entered it; a
 * pane already being edited, by itself or the page, is left as it is.
 */
export async function modifyWidget(page, id) {
	const editing = pane(page, id).and(page.locator('.editing'));
	if (await editing.count()) return false;
	await maximizeButton(page, id).click({ button: 'right' });
	await editing.waitFor();
	return true;
}
export const editPane = modifyWidget;

/** Out of the edit mode `modifyWidget` entered, if it did and it still stands. */
async function unedit(page, id, entered) {
	if (id === null) return void (entered && (await leaveLayoutMode(page)));
	if (entered && (await pane(page, id).locator('> .titlebar .way-out').count())) await leaveWidget(page, id);
}

/** Out of a widget's modify mode by its own ✓ (`apply`) or ↺ (`reset`). */
export async function leaveWidget(page, id, how = 'apply') {
	const ways = pane(page, id).locator('> .titlebar .way-out');
	await (how === 'reset' ? ways.first() : ways.last()).click();
	await page.locator('.frame[data-layout-mode]').waitFor({ state: 'detached' });
}

/**
 * A pane's maximize badge (da-00am), at its upper right. Its own, not a
 * child's. Its hold enters the pane's edit mode (da_vmp1152r).
 */
export const maximizeButton = (page, id) => pane(page, id).locator('> button.maximize');

/**
 * What opens the PAGE's menu (da-wjob): the active root tab's name. The
 * root bar is the pane title bar formatted as a top bar, so this is the
 * same `PaneMenu` with the same items, less the ones the root has no use
 * for — see `menu.ts`.
 */
export const rootMenuButton = (page) => page.locator('.root-bar [role="tab"][aria-selected="true"]');

/**
 * A root tab, a destination on the bar (da_ny50xf4t), by the LAYOUT it holds: its word is the destination's
 * (`welcome` reads «Home»), so a test names it by `data-layout`.
 */
export const rootTab = (page, layout) => page.locator(`.root-bar [role="tab"][data-layout="${layout}"]`);

/** The bar's temporary tab, in its middle (da_t8tn2xum). */
export const tempTab = (page) => page.locator('.root-bar [role="tab"].temp');

/** Open the chooser for the temporary tab: from the middle's «⋯», or, with one open, a tap on it in front (da_rdhya8ik). */
export async function openLayouts(page) {
	// It draws the list held as it opens (da_txwrkvpt): a layout just written has been read again.
	await page.waitForFunction(() => !window.__datumInflight);
	const opener = page.getByRole('button', { name: 'open another layout' });
	if (await opener.count()) return opener.click();
	const temp = tempTab(page);
	if ((await temp.getAttribute('aria-selected')) !== 'true') await temp.click();
	await temp.and(page.locator('[aria-selected="true"]')).click();
}

/** The row named `label` picked in that chooser — a layout's word (`Home` for `welcome`) — which is the temporary tab. */
export async function more(page, label) {
	await openLayouts(page);
	await page.getByRole('menuitem', { name: label, exact: true }).click();
	await page.locator('[role="menu"]').waitFor({ state: 'detached' });
}

/**
 * What the gear held (da_ny50xf4t moved it into the settings widget): More's «settings», or its tab where it is on the bar, in front, then the
 * button named `label` in it — «Backups», «Sync», «Sign in with a passkey», «Reset default layouts» — if any,
 * on the sub-tab that holds it (da_quqiahd2): «App», or «Database» for the first two.
 */
export async function settingsDoor(page, label) {
	// On the bar already, its tab, but not in front, where a tap opens a menu over what it shows.
	const tab = rootTab(page, 'settings');
	if (await tab.count()) {
		if ((await tab.getAttribute('aria-selected')) !== 'true') await tab.click();
	} else await more(page, 'settings');
	const settings = page.locator('section.pane[data-title="settings"]');
	await settings.waitFor();
	// In front, and not still sliding there.
	await rootTab(page, 'settings').and(page.locator('[aria-selected="true"]')).waitFor();
	await rested(page, settings);
	await settings.getByRole('tab', { name: ['Backups', 'Sync'].includes(label) ? 'Database' : 'App', exact: true }).click();
	if (label) await settings.getByRole('button', { name: label, exact: true }).click();
}

/** Settings' word on the beta and where the data is kept, opened by its ⓘ where it is not shown (da_quqiahd2), and left open. */
export async function settingsNote(page) {
	const about = page.locator('section.pane[data-title="settings"] .about');
	const note = about.locator('.why');
	if ((await about.count()) === 0) await settingsDoor(page);
	if ((await note.count()) === 0) await about.getByRole('button').click();
	return note;
}

/**
 * Open the menu `button` opens and choose `label` from it, in whichever
 * mode the page is (da-vvcxc). In layout mode a pane's normal-mode items
 * are one step in, under `Widget options`; the root tab's are not in its
 * layout-mode menu at all, so the mode is left (✓) to reach them.
 */
export async function pickFrom(page, button, label) {
	// A function picks the button again at each press: leaving the mode can take the one pressed first away.
	const press = () => (typeof button === 'function' ? button() : Promise.resolve(button)).then((b) => b.click());
	await press();
	const item = page.getByRole('menuitem', { name: label, exact: true });
	if ((await item.count()) === 0 && (await inLayoutMode(page))) {
		const options = page.getByRole('menuitem', { name: 'Widget options', exact: true });
		if (await options.count()) await options.click();
		else {
			await page.keyboard.press('Escape');
			await leaveLayoutMode(page);
			await press();
		}
	}
	await item.click();
	await page.locator('[role="menu"]').waitFor({ state: 'detached' });
}

/** The root bar at rest: loaded, no act in flight, and the open layout's saves read (Revert waits on them). */
export const rootSettled = (page) => page.locator('nav.root-bar[aria-busy="false"]').waitFor();

/**
 * Save the open root tab's layout whether or not it is modified: the menu's
 * Save is there only while it is (da-bfqw4), and a test that captures a
 * clean tree saves it to read it back.
 */
export const saveOpenTab = (page) =>
	page.evaluate(() => {
		const { root } = window.datum.layout.current();
		return window.datum.shell.save(root.tabs[root.active].id);
	});

/** The open root tab dropped first on the bar: one of its own tabs, and no temporary one's to replace (da_t8tn2xum). */
export const placeRoot = (page) =>
	page.evaluate(() => {
		const { root } = window.datum.layout.current();
		return window.datum.shell.placeTab(root.tabs[root.active].id, 0);
	});

/** Keep the open root tab where it is a preview: a tap on it (da_1519fev6), and it is upright. A place is kept already (da_i6mpb36b). */
export async function keepRoot(page) {
	if (await rootMenuButton(page).evaluate((b) => b.classList.contains('preview'))) await rootMenuButton(page).click();
	await page.locator('.root-bar [role="tab"][aria-selected="true"]:not(.preview)').waitFor();
}

/**
 * The button opening the layout's menu: in the tab's modify mode the toolbar's `⋯` (da_ivka0y1y), which holds
 * what the open tab's menu does there and stands over the tabs on a phone; otherwise, at a widget's scope too,
 * the open tab.
 */
export const layoutMenu = async (page) =>
	(await modifyBar(page).count()) ? modifyBar(page).getByRole('button', { name: 'layout settings' }) : rootMenuButton(page);

/** What the open root tab's menu holds out of modify mode (da_xn5ocdjl). */
export const TAB_MENU = ['Modify layout', 'Choose layout'];

/**
 * The toolbar's buttons a test names as it named the tab's menu items before da_xn5ocdjl: Save writes and
 * leaves; Factory default lays out the shipped tree, and Reset the last save (the version selector's →).
 */
const TOOLBAR = {
	Save: (page) => applyButton(page),
	'Factory default': (page) => modifyBar(page).getByRole('button', { name: 'Factory default' }),
	Reset: (page) => modifyBar(page).getByRole('button', { name: 'the last save' })
};

/**
 * Choose an act on the open root tab by its name — `Modify layout`, `Save`, `Save layout as`, `split: a new
 * pane to the left`. One the tab's menu no longer holds is modify mode's: entered for it and left again with
 * the tree kept on this device (`keep`), where this entered it.
 */
export async function chooseRoot(page, label) {
	const entered = !TAB_MENU.includes(label) && !(await inLayoutMode(page));
	if (entered) await enterLayoutMode(page);
	if (TOOLBAR[label] && (await modifyBar(page).count())) await TOOLBAR[label](page).click();
	else await pickFrom(page, () => layoutMenu(page), label);
	if (entered && !(await page.locator('dialog[open]').count())) await leaveLayoutMode(page);
}

/**
 * Open a pane's menu, in its edit mode, and choose an item by its name —
 * `Save layout`, `Reset widget` — leaving the mode again where this entered it.
 */
export async function choose(page, id, label) {
	const entered = await modifyWidget(page, id);
	await pickFrom(page, menuButton(page, id), label);
	if (!(await page.locator('dialog[open]').count())) await unedit(page, id, entered);
}

/**
 * The menu holding a widget's options open (da-vvcxc): the root tab's in modify mode's `⋯` (da_xn5ocdjl),
 * a pane's in its edit mode (da_vmp1152r). True where this
 * entered that mode, for `unedit`.
 */
export async function openOptions(page, id) {
	if (id === null) {
		const entered = !(await inLayoutMode(page));
		await enterLayoutMode(page);
		await (await layoutMenu(page)).click();
		return entered;
	}
	const entered = await modifyWidget(page, id);
	await menuButton(page, id).click();
	await page.getByRole('menuitem', { name: 'Widget options', exact: true }).click();
	return entered;
}

/**
 * A widget's SWITCH in the menu its name opens (da-vhwq): pressed, waited
 * for, and the menu closed again. `id` is null for the root tab's menu.
 */
export const switchItem = (page, label, on) =>
	// By its NAME, which a glyph before the words is no part of (`aria-hidden`).
	page.getByRole('menuitemcheckbox', { name: label, exact: true, ...(on === undefined ? {} : { checked: on }) });

export async function toggleOption(page, id, label) {
	const entered = await openOptions(page, id);
	const was = (await switchItem(page, label).getAttribute('aria-checked')) === 'true';
	await switchItem(page, label).click();
	// The item stays, and says it went the other way: a switch does not
	// close the menu (PaneMenu.svelte), so this is the settle to wait for.
	await switchItem(page, label, !was).waitFor();
	await page.keyboard.press('Escape');
	await page.locator('[role="menu"]').waitFor({ state: 'detached' });
	await unedit(page, id, entered);
}

/** One of a widget's CHOICES, from the submenu its item opens; both menus close. */
export async function pickOption(page, id, label, value) {
	const entered = await openOptions(page, id);
	await page.locator('[role="menu"] > button').filter({ hasText: exactly(label) }).click();
	await page.locator('[role="menu"][aria-orientation="vertical"]').waitFor();
	await page
		.locator('[role="menu"][aria-orientation="vertical"] button')
		.filter({ hasText: new RegExp(`^\\s*${value}(\\s·\\sdefault)?\\s*$`) })
		.click();
	await page.waitForFunction(() => !document.querySelector('[role="menu"]'));
	await unedit(page, id, entered);
}

/** Whether a widget's switch reads ON, without changing it. */
export async function optionChecked(page, id, label) {
	const entered = await openOptions(page, id);
	const on = await switchItem(page, label).getAttribute('aria-checked');
	await page.keyboard.press('Escape');
	await page.locator('[role="menu"]').waitFor({ state: 'detached' });
	await unedit(page, id, entered);
	return on === 'true';
}

/** The values a widget's CHOICE offers, and which is in force. */
export async function choiceLines(page, id, label) {
	const entered = await openOptions(page, id);
	await page.locator('[role="menu"] > button').filter({ hasText: exactly(label) }).click();
	const list = page.locator('[role="menu"][aria-orientation="vertical"]');
	await list.waitFor();
	const lines = await list.locator('button').evaluateAll((bs) =>
		bs.map((b) => `${b.getAttribute('aria-checked') === 'true' ? '✓ ' : ''}${b.textContent.trim()}`)
	);
	await page.keyboard.press('Escape');
	await page.keyboard.press('Escape');
	await page.waitForFunction(() => !document.querySelector('[role="menu"]'));
	await unedit(page, id, entered);
	return lines;
}

/**
 * In layout mode, open a pane's name and choose an item — `Change Widget`,
 * `break out: this widget below`, `Close pane` (da-vvcxc).
 */
export async function manage(page, id, label) {
	await enterLayoutMode(page);
	await menuButton(page, id).click();
	await page.getByRole('menuitem', { name: label, exact: true }).click();
	await page.locator('[role="menu"]').waitFor({ state: 'detached' });
}

/** In layout mode, open the root tab's name and choose an item — `split: a new pane to the left`, `Close tab`. */
export async function manageRoot(page, label) {
	await enterLayoutMode(page);
	await chooseRoot(page, label);
}

/** In layout mode, add a tab to a pane: the `+`, then `name` in the chooser it opens. */
export async function addTab(page, id, name) {
	await enterLayoutMode(page);
	await addButton(page, id).click();
	await chooser(page).waitFor();
	await chooser(page).locator('button').filter({ hasText: exactly(name) }).click();
	await chooser(page).waitFor({ state: 'detached' });
}

/** The two lines every widget's menu ends its own slice with (da-7dflk): its tour, and its guide in the docs. */
export const HELP = ['? help', 'Documentation'];

/** The open menu, one string per line: an item's words, or a row's label and its buttons. */
export const menuLines = (page) =>
	page.locator('[role="menu"]').first().evaluate((menu) =>
		[...menu.children].map((el) =>
			el.getAttribute('role') === 'group'
				? [el.getAttribute('aria-label'), ...[...el.querySelectorAll('button')].map((b) => b.textContent.trim())].join(' ')
				: el.textContent.trim()
		)
	);

/**
 * What a pane's `Widget options ›` holds, in its edit mode: Reset widget, its
 * own options, its help, its layout's acts — what its title opened in normal
 * mode until the title went (da_vmp1152r). The mode is left again where this
 * entered it.
 */
export async function optionLines(page, id) {
	const entered = await openOptions(page, id);
	const lines = await menuLines(page);
	await closeOptions(page, id, entered);
	return lines;
}

/** Close what `openOptions` opened, submenu and all, and leave the mode it entered. */
export async function closeOptions(page, id, entered) {
	for (let i = 0; i < 3 && (await page.locator('[role="menu"]').count()); i++) await page.keyboard.press('Escape');
	await page.waitForFunction(() => !document.querySelector('[role="menu"]'));
	await unedit(page, id, entered);
}

/** A menu item's whole label. */
export const exactly = (label) => new RegExp(`^\\s*${label.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}\\s*$`);

/** The one chooser (da-uyx1): the modal that fills a tab, open. */
export const chooser = (page) => page.locator('dialog.chooser');

/** What the chooser offers, in order: the layouts, then the widgets. */
export const offers = (page) => chooser(page).locator('button').allInnerTexts();

/** Open the chooser from an empty pane's one button. */
export async function openChooser(page) {
	await page.locator('section.pane[data-title="empty"] .choose button').click();
	await chooser(page).waitFor();
}

/** Open the chooser from an empty pane and choose `name` — a layout or a widget. */
export async function fill(page, name) {
	await openChooser(page);
	await chooser(page).locator('button').filter({ hasText: exactly(name) }).click();
	await chooser(page).waitFor({ state: 'detached' });
}

/**
 * A real touch swipe from (x, y) by (dx, dy), through CDP.
 *
 * `Input.dispatchTouchEvent` is a real touch — the page's mouse cannot
 * make one, and a swipe made of mouse events would be a test of the wrong
 * handler. It moves in several steps because the gesture's axis is
 * committed at the first move that has gone far enough (da-kcmp), and
 * because the content follows the finger through those moves.
 *
 * `every` gives the gesture its OWN CLOCK (da-wucn6): its events are stamped
 * that many ms apart, however long the round trips took. Without it each is
 * stamped as the browser receives it, so the gesture's speed is the runner's
 * — a test that asserts what a speed did passes `every`. `hold` is how many
 * ms longer the finger then rests where it stopped, before it lifts: a
 * stamp as well, so without `every` it is refused and not dropped.
 */
export async function swipe(page, x, y, dx, dy, steps = 6, every, hold = 0) {
	if (hold && !every) throw new Error('swipe: `hold` is a stamp, and needs `every`');
	const cdp = await page.context().newCDPSession(page);
	const t0 = Date.now() / 1000;
	const at = (type, touchPoints, i) =>
		cdp.send('Input.dispatchTouchEvent', {
			type,
			touchPoints,
			...(every && { timestamp: t0 + (i * every) / 1000 })
		});
	await at('touchStart', [{ x, y }], 0);
	for (let i = 1; i <= steps; i++)
		await at('touchMove', [{ x: x + (dx * i) / steps, y: y + (dy * i) / steps }], i);
	await at('touchEnd', [], steps + 1 + hold / every);
	await cdp.detach();
}

/**
 * Wait out the window after a tab switch (da-d9p5m): for PaneFrame's
 * `AGAIN_MS`, a second, a swipe along the frame that switched is its own
 * whatever is under the finger, so a test of what a widget does with a drag
 * after a switch waits first. Half as long again.
 */
export const PAST_THE_WINDOW_MS = 1500;
export const pastTheWindow = (page) => page.waitForTimeout(PAST_THE_WINDOW_MS);

/** What `rested`'s read is raced against: the deadline came first. */
const HELD = Symbol('held');

/**
 * Wait until the page is AT REST (da-otqfq), which is four things:
 * - nothing is moving, for four frames running: at each, no animation runs
 *   (in `locator`'s subtree, or the document's) and `locator`'s box is where
 *   it stood before the first. Its position is read, not only its
 *   animations, so an element whose intro has not been created yet does not
 *   pass (#1891, da-rhk57), nor one a frame callback moves. An intro begun
 *   later than the four frames, from a still box, is not seen;
 * - so two frames have passed after any two still ones, and a
 *   ResizeObserver placed what it places;
 * - with `tapped`, PaneFrame's window after a tab tap has passed, so a drag
 *   is the widget's and not the frame's swipe (da-72c7z);
 * - with `app`, the CLI is idle.
 * A condition that never holds is named in the timeout's message.
 */
export async function rested(page, locator, { tapped = false, app, timeout = 30000 } = {}) {
	const deadline = Date.now() + timeout;
	if (locator) await locator.waitFor({ state: 'attached', timeout });
	if (tapped) await pastTheWindow(page);
	// Over `frames` frames; with none, what is true now, needing no frame.
	const still = async (el, frames) => {
		const frame = () => new Promise((resolve) => requestAnimationFrame(resolve));
		const box = () => (el ? JSON.stringify(el.getBoundingClientRect()) : '');
		const was = box();
		for (let i = 0; i <= frames; i++) {
			if (i) await frame();
			const moving = (el ? el.getAnimations({ subtree: true }) : document.getAnimations()).filter(
				(a) => a.playState === 'running' || a.pending
			);
			if (moving.length) return `animating: ${moving.map((a) => a.animationName ?? a.transitionProperty ?? a.id ?? 'an animation')}`;
			if (box() !== was) return `moving: ${was} → ${box()}`;
		}
		return null;
	};
	const readOver = (frames) => (locator ? locator.evaluate(still, frames) : page.evaluate(`(${still})(null, ${frames})`));
	for (let last = 'never read'; ; ) {
		if (Date.now() > deadline) throw new Error(`rested: not at rest after ${timeout} ms: ${last}`);
		if (app)
			await app.idle().catch((e) => {
				throw new Error(`rested: the CLI never went idle: ${e.message}`);
			});
		// Raced against the deadline: under `holdTimers` a frame is a held
		// timer, and the read would wait on it for good (da_c2fftfgf).
		let left;
		last = await Promise.race([
			readOver(4),
			new Promise((resolve) => (left = setTimeout(resolve, Math.max(0, deadline - Date.now()), HELD)))
		]).finally(() => clearTimeout(left));
		// No frame in time: a loaded runner's, or held timers'. Name what is
		// true at the deadline, which a read with no frame can tell (da_8m2in6f1).
		if (last === HELD)
			throw new Error(
				`rested: not at rest after ${timeout} ms: ${(await readOver(0)) ?? "no animation frame came; under holdTimers, drive the page's clock (page.clock.runFor) instead"}`
			);
		if (last === null) return;
		await new Promise((resolve) => setTimeout(resolve, 50));
	}
}

/**
 * Swipe by (dx, dy) from a point in `locator`'s box, given as fractions of
 * it — its middle unless `at` says otherwise. The element is brought on
 * screen first: a touch outside the viewport lands nowhere. Both are done
 * again while the box reads null: a widget drawn again between the two
 * replaces the element, and the locator finds its successor (da-568ac).
 */
export async function swipeOver(page, locator, dx, dy, at = { x: 0.5, y: 0.5 }) {
	const box = await until(async () => {
		await locator.evaluate((el) => el.scrollIntoView({ block: 'nearest' }));
		return locator.boundingBox();
	}, Boolean);
	await swipe(page, box.x + box.width * at.x, box.y + box.height * at.y, dx, dy);
}

/**
 * Put `locator`'s scroll at its `end` (or its start) along x, and leave it
 * there.
 *
 * What a swipe test says before it swipes: a scroller with room in the
 * finger's direction keeps the gesture and a scroller at its end yields it
 * (da-kcmp), so a test about the FRAME's half of that rule pins the scroll
 * rather than hoping the widget under the finger is narrow. A no-op where
 * nothing scrolls.
 *
 * The scroll the LAST gesture started is waited out first: a touch scroll
 * settles over several frames, and a write made while it is still running
 * is overtaken by it — which is a scroller that yielded a gesture in the
 * test's words and kept it in the browser's.
 */
export async function scrollX(locator, end) {
	let last = null;
	await until(
		() => locator.evaluate((el) => el.scrollLeft),
		(at) => {
			const stopped = at === last;
			last = at;
			return stopped;
		}
	);
	await locator.evaluate((el, end) => (el.scrollLeft = end ? el.scrollWidth : 0), end);
	await until(
		() => locator.evaluate((el) => [el.scrollLeft, el.scrollWidth - el.clientWidth]),
		([at, most]) => (end ? at >= most - 1 : at === 0)
	);
}

/**
 * Wait until the content box `locator` is at rest: nothing of the swipe
 * still in flight.
 *
 * The barrier a swipe wants, `settled` being blind to it: a transform
 * moves what is drawn and nothing that is laid out, so the page's boxes
 * are identical from one frame to the next while the strip is sliding.
 * The strip moves only while the box is `moving` (da-24fgb), and both
 * endings put that down — the tab switched, or the swipe snapped back —
 * so this is where the tab may be read, and a swipe that should have
 * moved NOTHING has had its chance to.
 */
export const atRest = (locator) =>
	until(
		() => locator.evaluate((el) => el.classList.contains('moving')),
		(moving) => !moving
	);

/**
 * Put a pane's bar on `edge`, gathered at `align`. Nothing in the page moves
 * a bar since its handle went (da_vmp1152r): a stored layout may still carry
 * one on another edge, which this writes into the tree the way one would be.
 */
export async function moveBar(page, id, edge, align = 'center') {
	await page.evaluate(
		({ id, bar }) => {
			const walk = (p) => ({
				...p,
				bar: p.id === id ? bar : p.bar,
				tabs: p.tabs.map((t) => (t.content.children ? { ...t, content: { ...t.content, children: t.content.children.map(walk) } } : t))
			});
			window.datum.layout.apply((l) => ({ ...l, root: walk(l.root) }));
		},
		{ id, bar: { edge, align } }
	);
	await pane(page, id).and(page.locator(`.edge-${edge}`)).locator(`> .titlebar > .along.align-${align}`).waitFor({ state: 'attached' });
}

/** Put a pane's bar on `word` — an edge (`left`) or an alignment (`end`), the other kept as it is. */
export async function placeBar(page, id, word) {
	const edge = (await pane(page, id).getAttribute('class')).match(/\bedge-(\w+)/)[1];
	const align = (await pane(page, id).locator('> .titlebar > .along').getAttribute('class')).match(/\balign-(\w+)/)[1];
	const edges = ['top', 'bottom', 'left', 'right'];
	await moveBar(page, id, edges.includes(word) ? word : edge, edges.includes(word) ? align : word);
}

/** The box of a pane's picture, as the picture says it (its `width`). */
export const canvasWidth = (page, id) =>
	pane(page, id).locator('svg.svg').evaluate((svg) => svg.width.baseVal.value);

/**
 * How many times each drawn command has run, from `spyOnRunner`'s list. A
 * `dayview --data-layer` is the nowview's data (da-0e06p), not the strip's.
 */
export const drawnRuns = (argvs) => ({
	dayview: argvs.filter((a) => a[0] === 'dayview' && !a.includes('--data-layer')).length,
	nowview: argvs.filter((a) => a[0] === 'nowview').length
});

/**
 * How many times `of` was run for the box it ended at. Not runs counted
 * after the drop: a pane keeps one run out and one waiting (CliPane's
 * `refresh`), so on a loaded box the run a drag's last tick asked for can
 * start after the drop, and by the clock it was the drop's (da-i1ok). The
 * drop's own run is the last box, and asking twice for it is a redraw of a
 * picture already drawn.
 */
export const finalAsks = (argvs, of) => {
	const mine = argvs.filter((a) => a[0] === of).map((a) => JSON.stringify(a));
	return mine.filter((a) => a === mine.at(-1)).length;
};

/**
 * Drag from the middle of `border` by (dx, dy) at pointer rate for
 * `ms`, and leave the button down. Time-bounded rather than counted:
 * the measurement is redraws PER SECOND of dragging, so the 16ms between
 * moves is the pointer's rate, not a wait for anything.
 */
export async function dragFor(page, border, dx, dy, ms) {
	// A border is a handle in layout mode alone (da-vvcxc).
	await enterLayoutMode(page);
	const box = await border.boundingBox();
	const x = box.x + box.width / 2;
	const y = box.y + box.height / 2;
	await page.mouse.move(x, y);
	await page.mouse.down();
	const t0 = Date.now();
	for (let i = 1; ; i++) {
		const t = Math.min(1, (Date.now() - t0) / ms);
		await page.mouse.move(x + dx * t, y + dy * t);
		if (t >= 1) break;
		await page.waitForTimeout(16);
	}
	return Date.now() - t0;
}

/**
 * Press the pointer on `border`, in layout mode (da-vvcxc): its middle, or
 * the nearest point along it that the border takes, where a pane's edit
 * buttons straddling its outline lie over the middle (da_vmp1152r); the
 * point pressed.
 */
export async function grab(page, border) {
	await enterLayoutMode(page);
	const at = await border.evaluate((el) => {
		const b = el.getBoundingClientRect();
		const across = b.width > b.height;
		for (const f of [0.5, 0.6, 0.4, 0.7, 0.3, 0.8, 0.2, 0.9, 0.1]) {
			const p = across ? { x: b.x + b.width * f, y: b.y + b.height / 2 } : { x: b.x + b.width / 2, y: b.y + b.height * f };
			if (el.contains(document.elementFromPoint(p.x, p.y))) return p;
		}
		return { x: b.x + b.width / 2, y: b.y + b.height / 2 };
	});
	await page.mouse.move(at.x, at.y);
	await page.mouse.down();
	return at;
}

/** The extent, in px, of each cell of the first split along `direction`. */
export const cellExtents = (page, direction) =>
	page.evaluate(
		(d) => [...document.querySelectorAll(`.split.${d} > .cell`)].map((c) => c.getBoundingClientRect()[d === 'row' ? 'width' : 'height']),
		direction
	);

/**
 * A top-bar widget pane's frame (Layout.svelte's `chromeOf`, da-13bc):
 * the outline, and the inside half of the title's 16px row across the
 * top (da-om9v).
 */
export const CHROME = { width: 2, height: 2 + 8 };

export const bar = { edge: 'top', align: 'start' };

export const widgetPane = (id, kind, settings = {}, edge = 'top') => ({
	id,
	tabs: [{ id: `${id}-tab`, content: { id: `${id}-widget`, kind, settings } }],
	active: 0,
	bar: { ...bar, edge }
});

/**
 * `mine`: two panes side by side, so a nested layout has an INSIDE — to
 * edit, or to maximize out of. A saved layout of one pane is lifted into
 * the tab that holds it (shell.ts), and a lifted one-widget layout has no
 * inside: splitting the pane it draws in splits the tree AROUND it.
 *
 * The second is `widgetbar`, which is the collect widget's KIND: `fields`
 * is what it is CALLED (da-850j, registry.ts), and a kind nothing is
 * registered under declares neither defaults nor options.
 */
export const MINE = {
	version: 1,
	name: 'mine',
	root: {
		id: 'm',
		active: 0,
		bar,
		tabs: [
			{
				id: 'm-tab',
				content: {
					id: 'm-split',
					direction: 'row',
					ratios: [0.5, 0.5],
					children: [widgetPane('m-a', 'nowview'), widgetPane('m-b', 'widgetbar')]
				}
			}
		]
	}
};

/** A root holder over `children` along `direction`, in equal shares. */
export const along = (direction, ...children) => ({
	version: 1,
	name: 'default',
	root: {
		id: 'root',
		tabs: [{ id: 'root-tab', content: { id: 'split', direction, ratios: children.map(() => 1 / children.length), children } }],
		active: 0,
		bar
	}
});

/**
 * A draft of one CLI pane for the `main` tab, written before the app loads.
 *
 * The CLI alone at the root, so the bar draws NO output section on it
 * (`outputless`, #lib/log.ts, da-mwp4m): for a test that reads the widget.
 */
export const ONE_PANE = JSON.stringify({
	version: 1,
	name: 'main',
	root: {
		id: 'only',
		tabs: [{ id: 'only-tab', content: { id: 'only-widget', kind: 'cli', settings: {} } }],
		active: 0,
		bar: { edge: 'top', align: 'start' }
	}
});

/**
 * The CLI beside the welcome text, for a test of the bottom bar's OUTPUT:
 * the CLI pane is there for `app.submit` to wait on, and the root is not
 * the CLI alone, so the bar's output section is drawn (da-mwp4m). Opened
 * with `prepare: withBar`.
 */
export const CLI_BESIDE = JSON.stringify(along('column', widgetPane('repl', 'cli'), widgetPane('note', 'welcome')));

/** `prepare` for an app opened on `CLI_BESIDE`, its output closed, as every load starts it (da_u6ng35af). */
export const withBarShut = (context) => context.addInitScript(draft, CLI_BESIDE);

/** And with the output open (a test's lever), for a test of what it shows. */
export const withBar = async (context) => {
	await withBarShut(context);
	await context.addInitScript(() => localStorage.setItem('datum.test.barOpen', '1'));
};

/** An init script: `json` as the `main` tab's draft. */
export function draft(json) {
	localStorage.setItem('datum.layout.draft.v1.main', json);
}
