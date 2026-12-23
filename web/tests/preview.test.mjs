// A PREVIEW root tab (da-xamd): `/<name>?from=<layout>`.
//
// vividn, 2026-09-16 22:17: "we have this /layout_name functionality. Maybe
// we can somehow exploit that, so that each test gets its own layout for
// playing around in? maybe we can have a query string like ?from=other_layout
// so that it could load some predefined layout, that might also be useful
// for users but at least not actively harmful" — and at 22:26, on the trap
// of adding it to the root bar for good: "Maybe don't add it as a tab on
// the root layout until a user requests it, similar to vs code, it could be
// in italics until a user says keep tab after opening from a link, 'keep
// tab' could appear in the menu in this case."
//
// So a preview is a tab that is none of this device's business. It is drawn
// in italics, it is written NOWHERE — not the open list, not a draft, not
// the store — and a reload has never heard of it. A tap on its open tab
// (da_1519fev6) is the one door out, and it is a save under the name.
//
// Every assertion here is about a WRITE: what this device's layout storage
// holds, byte for byte, and what the layout store lists. The italics are
// the reader's half of the same fact.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { devices } from 'playwright';
import { sharedApp, startApp, stopApp, withApp } from './support/app.mjs';
import { until } from './support/until.mjs';
import {
	cellExtents,
	grab,
	keepRoot,
	layoutStorage,
	leaveLayoutMode,
	rootTab,
	settled,
	titles
} from './support/layout.mjs';

before(startApp);
after(stopApp);

const DESKTOP = { viewport: { width: 1280, height: 900 } };

/** The day frame's panes, which is what a room seeded from `main` draws. */
const DAY = ['dayview', 'cli', 'nowview', 'tail', 'custom', 'collect'];

// By the layout each holds, which a destination's word is not (da_ny50xf4t).
const rootTabs = (page) =>
	page
		.locator('.root-bar [role="tab"]')
		.evaluateAll((all) => all.map((b) => b.dataset.layout));

const activeRootTab = (page) =>
	page
		.locator('.root-bar [role="tab"][aria-selected="true"]')
		.evaluate((b) => b.dataset.layout);

/** The root tabs drawn in ITALICS, as the browser resolves the style. */
const italic = (page) =>
	page
		.locator('.root-bar [role="tab"]')
		.evaluateAll((all) =>
			all
				.filter((b) => getComputedStyle(b).fontStyle === 'italic')
				.map((b) => b.dataset.layout)
		);

const layouts = (app, fn, ...args) =>
	app.page.evaluate(([fn, args]) => window.datum.layouts[fn](...args), [fn, args]);

/** This device's open layouts and the one in front, as the shell wrote them (`draft.ts`); not how many the bar places. */
const openList = (page) =>
	page.evaluate(() => {
		const root = JSON.parse(localStorage.getItem('datum.layout.root.v1') ?? 'null');
		return root && { names: root.names, active: root.active };
	});

const app = sharedApp(DESKTOP);

describe('a preview tab', () => {
	test('/t-1?from=main is main’s tree in italics, and this device is not told about it', async () => {
		const a = await app();
		await a.solo();
		const { page } = a;

		// The URL itself, a real navigation: the door a reader comes in by.
		await a.goto('/t-1?from=main');
		assert.deepEqual(await rootTabs(page), ['main', 't-1']);
		assert.equal(await activeRootTab(page), 't-1');
		assert.deepEqual(await italic(page), ['t-1'], 'the preview is not the one italic tab');
		// Seeded from `main`: what it draws is the day frame, under its own name.
		assert.deepEqual(await titles(page), DAY);

		// And nothing about it is written down.
		assert.deepEqual(await openList(page), { names: ['main'], active: 0 });
		assert.deepEqual(
			(await layouts(a, 'listLayouts')).map((l) => l.name),
			[],
			'the preview was saved'
		);
		// Nowhere but as the preview in front, which the app opens again (da_1519fev6).
		const { 'datum.layout.preview.v1.datum': front, ...rest } = await layoutStorage(page);
		assert.deepEqual(JSON.parse(front), { name: 't-1', from: 'main' });
		assert.ok(!JSON.stringify(rest).includes('t-1'), 'the preview is written on this device somewhere');

		// A reload opens it again, as it was in front (da_1519fev6), still italic and still written nowhere.
		await a.reload();
		await until(() => rootTabs(page), (t) => t.join() === 'main,t-1');
		assert.equal(await activeRootTab(page), 't-1');
		assert.deepEqual(await italic(page), ['t-1']);
		assert.deepEqual(await openList(page), { names: ['main'], active: 0 });

		// And so does the app closed and opened again: a new page of the same device (vividn: «you should
		// still be looking at it when you reopen the app»).
		const reopened = await a.newTab();
		try {
			await until(() => rootTabs(reopened.page), (t) => t.join() === 'main,t-1');
			assert.equal(await activeRootTab(reopened.page), 't-1');
		} finally {
			await reopened.page.close();
		}

		// Behind, it is gone with the page.
		await rootTab(page, 'main').click();
		await until(() => activeRootTab(page), (t) => t === 'main');
		await a.reload();
		assert.deepEqual(await rootTabs(page), ['main']);
		assert.deepEqual(await italic(page), []);
		assert.deepEqual(a.errors, []);
	});

	test('an existing name wins, a second link brings the preview forward, and a from that is nothing is the notice', async () => {
		const a = await app();
		await a.solo();
		const { page } = a;

		// `main` is a name something answers to, so `?from=` is ignored and it
		// opens exactly as `/day` does — no second tab, nothing italic, and
		// the repl tree it was pointed at nowhere in sight.
		await a.goto('/main?from=repl');
		assert.deepEqual(await rootTabs(page), ['main']);
		assert.deepEqual(await italic(page), []);
		assert.deepEqual(await titles(page), DAY);

		// A link to a name nothing answers to, twice: the second finds the
		// preview rather than opening a second copy of it. The
		// second one is followed WITHOUT a navigation, which is the only way
		// to ask the question — a real one boots the app afresh, and a fresh
		// app has no preview to find.
		await a.goto('/t-2?from=main');
		assert.deepEqual(await rootTabs(page), ['main', 't-2']);
		assert.equal(await page.evaluate(() => window.datum.shell.openPreview('t-2', 'main')), null);
		assert.deepEqual(await rootTabs(page), ['main', 't-2']);
		assert.equal(await activeRootTab(page), 't-2');

		// An EMPTY `?from=` is no `from`: the name opens plainly, so a name
		// that means something opens as itself and nothing is seeded. (The app
		// opened again reopens `t-2`, in front as it was left, da_1519fev6.)
		await a.goto('/main?from=');
		assert.deepEqual(await rootTabs(page), ['main', 't-2']);
		assert.equal(await activeRootTab(page), 'main');
		assert.deepEqual(await italic(page), ['t-2']);
		assert.deepEqual(await titles(page), DAY);

		// A `from` that is nothing is the notice every other missing name
		// gets, naming the one that is missing — not the tab's own name.
		const before = await layoutStorage(page);
		await a.goto('/t-3?from=no-such-layout');
		const notice = page.locator('main .notice');
		await notice.waitFor();
		assert.match(await notice.innerText(), /no-such-layout/);
		assert.doesNotMatch(await notice.innerText(), /t-3/);

		// And an empty one on a name that is nothing is that name's own
		// notice — never «nothing is called “”».
		await a.goto('/t-3?from=');
		await notice.waitFor();
		assert.match(await notice.innerText(), /t-3/);
		// A navigation is a fresh app, and a fresh app has never heard of a
		// preview: `t-2` is gone with the page that held it, which is the
		// whole of what «written nowhere» buys.
		assert.deepEqual(await rootTabs(page), ['main']);
		assert.deepEqual(await layoutStorage(page), before, 'a refused link wrote to this device');
		assert.deepEqual(a.errors, []);
	});

	test('modifying a preview keeps it first (da_1519fev6): the edit is that layout’s, and main is untouched', async () => {
		const a = await app();
		await a.solo();
		const { page } = a;
		const day = await cellExtents(page, 'column');

		await a.room('t-4');
		// Drag the border under the room's day strip, a good way down.
		const at = await grab(page, page.locator('.split.column > [role="separator"]').first());
		await page.mouse.move(at.x, at.y + 120);
		await page.mouse.up();
		await leaveLayoutMode(page);
		await settled(page);
		const moved = await cellExtents(page, 'column');
		assert.notDeepEqual(moved, day, 'the drag moved nothing');
		// Modify mode kept it on the way in, as the tap does: never modified while a preview.
		assert.deepEqual(await italic(page), []);
		assert.deepEqual(await openList(page), { names: ['main', 't-4'], active: 1 });

		// `main` itself, behind the other tab, is the tree it always was.
		await rootTab(page, 'main').click();
		await until(() => activeRootTab(page), (t) => t === 'main');
		assert.deepEqual(await titles(page), DAY);
		assert.deepEqual(await cellExtents(page, 'column'), day, 'the drag moved main’s own border');
		// Nor is there a save of `main` to have moved: the one save is the kept `t-4`'s.
		assert.deepEqual(
			(await layouts(a, 'listLayouts')).map((l) => l.name),
			['t-4']
		);

		// The kept tab still holds the edit.
		await rootTab(page, 't-4').click();
		await until(() => activeRootTab(page), (t) => t === 't-4');
		assert.deepEqual(await cellExtents(page, 'column'), moved);
		await a.solo();
	});

	// kimi-k3, reviewing #23: `saveAs` renames the copy and the chooser
	// replaces it, and neither took the old name out of the preview set — so
	// a layout that later came to exist under that name would have been
	// drawn italic, kept out of the open list and passed over by
	// `followSaves`. A preview is a name a TAB CARRIES; `settle` prunes.
	test('a preview saved under another name gives its own name back', async () => {
		const a = await app();
		const { page } = a;
		await a.room('t-9');

		// Through the shell: a tap on a preview keeps it, so no menu offers this on one (da_1519fev6).
		await page.evaluate(() => {
			const { root } = window.datum.layout.current();
			return window.datum.shell.saveAs(root.tabs[root.active].id, 'mine');
		});
		await until(() => rootTabs(page), (t) => t.includes('mine'));
		// The copy moved to the new name, and it is real: italic nowhere, and
		// in this device's open list.
		assert.deepEqual(await rootTabs(page), ['main', 'mine']);
		assert.deepEqual(await italic(page), []);
		assert.deepEqual(await openList(page), { names: ['main', 'mine'], active: 1 });

		// And `t-9` is a name like any other again: a layout saved under it
		// opens as itself, not as the preview it used to be.
		await page.evaluate(() =>
			window.datum.layouts.saveLayout({
				version: 1,
				name: 't-9',
				root: {
					id: 't9',
					tabs: [{ id: 't9-tab', content: { id: 't9-w', kind: 'nowview', settings: {} } }],
					active: 0,
					bar: { edge: 'top', align: 'start' }
				}
			})
		);
		await page.evaluate(() => window.datum.shell.open('t-9'));
		await until(() => rootTabs(page), (t) => t.includes('t-9'));
		assert.deepEqual(await italic(page), [], 'a real layout was drawn as a preview');
		// Open and in front, the temporary tab in the place of `mine` (da_t8tn2xum), which is saved.
		const { names, active } = await openList(page);
		assert.deepEqual([...names].sort(), ['main', 't-9']);
		assert.equal(names[active], 't-9');
		assert.deepEqual(await titles(page), ['nowview']);
		await a.solo();
	});

	test('closing a preview writes nothing at all', async () => {
		const a = await app();
		await a.solo();
		const { page } = a;
		const before = await layoutStorage(page);

		await a.room('t-5');
		assert.deepEqual(await rootTabs(page), ['main', 't-5']);
		// Closed from the shell: modify mode, where Close tab is, would keep it first (da_1519fev6).
		await page.evaluate(() => window.datum.shell.close(1));
		await until(() => rootTabs(page), (t) => !t.includes('t-5'));
		assert.deepEqual(await layoutStorage(page), before, 'closing a preview wrote to this device');
		assert.deepEqual(
			(await layouts(a, 'listLayouts')).map((l) => l.name),
			[]
		);
		assert.deepEqual(a.errors, []);
	});
});

describe('keeping a preview', () => {
	test('makes the preview real: a layout of the reader’s own, in the open list, past a reload, and the italics go', async () => {
		const a = await app();
		await a.solo();
		const { page } = a;
		await a.room('t-6');
		assert.deepEqual(await italic(page), ['t-6']);

		await keepRoot(page);
		assert.deepEqual(await italic(page), []);

		const listed = (await layouts(a, 'listLayouts')).filter((l) => l.name === 't-6');
		assert.deepEqual(listed.map((l) => l.source), ['user']);
		assert.deepEqual(await openList(page), { names: ['main', 't-6'], active: 1 });
		// And what was saved is the tree that was on screen.
		assert.deepEqual(await titles(page), DAY);

		await a.reload();
		assert.deepEqual(await rootTabs(page), ['main', 't-6']);
		assert.equal(await activeRootTab(page), 't-6');
		assert.deepEqual(await italic(page), [], 'a kept tab is still italic after a reload');
		assert.deepEqual(await titles(page), DAY);

		await a.solo();
	});

	test('a tap on the open preview keeps it with no menu, the next opens its menu, and one at a time, staying when left (da_1519fev6)', async () => {
		const a = await app();
		await a.solo();
		const { page } = a;
		const menus = () => page.locator('[role="menu"]').count();
		const tab = (name) => page.locator(`.root-bar [role="tab"][data-layout="${name}"]`);

		// Left, a preview stays, italic at the end of the bar; a tap on it behind only brings it forward.
		await a.room('t-8');
		await tab('main').click();
		await until(() => activeRootTab(page), (t) => t === 'main');
		assert.deepEqual(await rootTabs(page), ['main', 't-8']);
		await tab('t-8').click();
		await until(() => activeRootTab(page), (t) => t === 't-8');
		assert.deepEqual(await italic(page), ['t-8']);
		assert.equal(await menus(), 0);

		// One at a time: the next takes its place.
		await page.evaluate(() => window.datum.shell.openPreview('t-7', 'main'));
		await until(() => rootTabs(page), (t) => t.join() === 'main,t-7');

		// In front: a tap keeps it, upright, and opens no menu.
		await tab('t-7').click();
		await until(() => italic(page), (i) => i.length === 0);
		assert.equal(await menus(), 0, 'the keeping tap opened a menu');
		assert.deepEqual(await openList(page), { names: ['main', 't-7'], active: 1 });

		// Kept, the next tap opens its menu, with no keeping left in it.
		await tab('t-7').click();
		const menu = await page
			.locator('[role="menu"]')
			.evaluate((m) => [...m.children].map((el) => el.textContent.trim()));
		assert.ok(!menu.some((item) => /keep/i.test(item)), `${menu}`);
		// Modify layout and Choose layout (da_i6mpb36b).
		assert.equal(menu[0], 'Modify layout', `${menu}`);
		assert.match(menu.at(-1), /Choose layout/, `${menu}`);
		assert.deepEqual(a.errors, []);
		await a.solo();
	});
});

describe('on a phone', () => {
	// An italic tab is a TAB: `reachable.test.mjs`'s rules hold for it, and
	// the root bar's one scrolling row is still one row (da-0a5o).
	test('the preview tab is on screen, a fingertip tall, and in the one row', async () => {
		await withApp(
			async (a) => {
				const { page } = a;
				await a.goto('/t-8?from=main');
				assert.deepEqual(await rootTabs(page), ['main', 't-8']);
				assert.deepEqual(await italic(page), ['t-8']);
				const row = await page.locator('.root-bar').evaluate((el) => ({
					tabs: [...el.querySelectorAll('[role="tab"]')].map((t) => {
						const r = t.getBoundingClientRect();
						// Its top less its place on the arch (da_ni8yfynq): one row, however the arch bends it.
						return { top: Math.round(r.top - parseFloat(getComputedStyle(t).marginBlockStart)), height: r.height, right: r.right };
					}),
					screen: document.documentElement.clientWidth
				}));
				assert.equal(new Set(row.tabs.map((t) => t.top)).size, 1, 'the tabs wrapped');
				for (const tab of row.tabs) {
					assert.ok(tab.height >= 24, `a root tab is ${tab.height}px tall`);
					assert.ok(tab.right <= row.screen, `a root tab is off-screen at ${tab.right}`);
				}
			},
			{ viewport: { width: 390, height: 844 }, resize: true, device: devices['iPhone 12'] }
		);
	});
});
