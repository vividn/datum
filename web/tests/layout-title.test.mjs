// THE `×` ON A PANE, AND THE HOLD THAT ENTERS ITS EDIT MODE (da-efr4i,
// da_vmp1152r).
//
// vividn, 2026-09-22: «in unlocked mode, add an x to the widget titles that
// let's you close it.» The title is gone since 2026-12-11 («we remove the
// titles of the widget»), the `×` stays among edit mode's buttons, and the
// hold the title had is the maximize's now.
//
// What this file holds the change to:
//
//   - the `×` is there in layout mode, gone in normal mode, and CLOSES — writing the
//     DRAFT and nothing else, which is the answer to a mis-tap: this
//     device's saved layouts are byte for byte what they were, `Restore
//     layout` is the way back, and the last pane closes to an EMPTY pane
//     and never to nothing. The database is never touched at all; a widget
//     is a view of it.
//   - a right click on the maximize enters that pane's edit mode and eats
//     the browser's own menu; a right click on the pane's CONTENT does
//     neither, because that is where a reader selects and copies text.
//   - a long press by a FINGER does what the right click does, over real
//     milliseconds — the gesture is a timer (#lib/hold.ts), so a
//     synthesised pair would be a test of the test.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { sharedApp, startApp, stopApp, withApp } from './support/app.mjs';
import {
	DESKTOP,
	along,
	chooser,
	layoutStorage,
	draft,
	enterLayoutMode,
	leaveLayoutMode,
	menuLines,
	pane,
	rested,
	rootMenuButton,
	settled,
	titles,
	widgetPane
} from './support/layout.mjs';

before(startApp);
after(stopApp);

/**
 * Two panes, and the second one deliberately declares nothing: the
 * `aliases` widget has neither defaults nor options, so its name opens
 * only its tour and guide (da-z8klv, da-7dflk). The hold has to reach it anyway. (`command`
 * stood here until it declared an option, da-u79wl.)
 */
const PAGE = JSON.stringify(along('row', widgetPane('repl', 'cli'), widgetPane('cmd', 'aliases')));

// ONE APP for the file (da-6b3dj, sharedApp in support/app.mjs), each test
// on `main` opened from the PAGE draft (`solo(fn, PAGE)`), locks put back
// between them. The finger's test alone opens its own: a touch context.
const shared = sharedApp(DESKTOP);
const onPage = (fn) => shared.solo(fn, PAGE);

/**
 * A right click given its chance to open the chooser, before a test says it
 * did not: `choose` mounts it only once `layoutsFor`'s CLI reads answer
 * (layout/chooser.ts), so this waits for the CLI to go idle and the page to
 * stand still, not for a guess at how long the reads take (da-0v8tj).
 */
const answered = (app) => rested(app.page, null, { app });

const closeButton = (page, id) => pane(page, id).locator('> .titlebar button.close');

/** The page menu's items, opened and closed again. */
async function rootMenuLines(page) {
	await rootMenuButton(page).click();
	const lines = await menuLines(page);
	await page.keyboard.press('Escape');
	await page.locator('[role="menu"]').waitFor({ state: 'detached' });
	return lines;
}
const content = (page, id) => pane(page, id).locator('> .content');

/**
 * Every `contextmenu` the document sees, and whether the page had already
 * eaten it by the time it got there.
 *
 * A listener on `document` in the BUBBLE phase is the last thing on the
 * path, so `defaultPrevented` there is the whole page's answer — which is
 * the claim: eaten on a title, untouched on a pane's content, where the
 * browser's own menu is how text is copied.
 */
const watchMenus = (page) =>
	page.evaluate(() => {
		window.__menus = [];
		// Once a page: a shared app's next test watches again, and a second
		// listener would record every menu twice.
		if (window.__menusWatched) return;
		window.__menusWatched = true;
		document.addEventListener('contextmenu', (e) => window.__menus.push(e.defaultPrevented));
	});
const menusSeen = (page) => page.evaluate(() => window.__menus);

/**
 * A long press with a FINGER, over real milliseconds.
 *
 * `fieldpill.test.mjs`'s instrument and its reason: Playwright's
 * touchscreen only taps, and `page.mouse` on a touch-capable context is
 * still a mouse, so a coarse arm driven by the mouse would be the fine arm
 * under another name. Held until `opened`, what the hold shows, is there:
 * a lift timed on Node's clock can beat `HOLD_MS`'s timer on the page's
 * (da-mtsgy).
 */
async function longPress(page, locator, opened) {
	const box = await locator.boundingBox();
	const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
	const cdp = await page.context().newCDPSession(page);
	try {
		await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
		await opened.waitFor();
		await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
	} finally {
		await cdp.detach();
	}
}

describe('the × on the widget title', () => {
	test('it closes what the title names, and writes only the draft doing it', async () => {
		await onPage(async ({ page }) => {
			await enterLayoutMode(page);
			assert.deepEqual(await titles(page), ['cli', 'aliases']);
			const before = await layoutStorage(page);

			// The act is named after the thing, as the menu's Close is.
			assert.match(await closeButton(page, 'repl').getAttribute('aria-label'), /\bcli\b/);
			await closeButton(page, 'repl').click();
			await settled(page);
			assert.deepEqual(await titles(page), ['aliases'], 'the × did not close the pane');

			// A MIS-TAP IS NOT A LOSS. The × writes the DRAFT and only the
			// draft, as every other layout act does: whatever this device has
			// SAVED is byte for byte what it was, so `Reset` — which
			// the menu still offers — is the way back, and the database was
			// never touched at all, a widget being a view of it. (Nor is the
			// copy of the tree the next load draws first a save, da-bhudz.)
			const after = await layoutStorage(page);
			const saves = (all) => Object.fromEntries(Object.entries(all).filter(([k]) => !/\.(draft|shell)\./.test(k)));
			assert.deepEqual(saves(after), saves(before), 'the × wrote something other than the draft');
			assert.notDeepEqual(after, before, 'the × did not write the draft either');
			await leaveLayoutMode(page);
			assert.ok((await rootMenuLines(page)).includes('Reset'));
		});
	});

	test('normal mode takes it away, with the `+`', async () => {
		await onPage(async ({ page }) => {
			await enterLayoutMode(page);
			assert.equal(await page.locator('section.pane button.close').count(), 2);

			await leaveLayoutMode(page);
			await settled(page);
			assert.equal(await page.locator('section.pane button.close').count(), 0, 'normal mode kept its `×`');
			assert.equal(await page.locator('section.pane button.add').count(), 0);

			await enterLayoutMode(page);
			await settled(page);
			assert.equal(await page.locator('section.pane button.close').count(), 2, 'layout mode did not give it back');
		});
	});

	test('the last pane of a layout closes to an EMPTY pane, never to nothing', async () => {
		await onPage(async ({ page }) => {
			await enterLayoutMode(page);
			await closeButton(page, 'cmd').click();
			await settled(page);
			assert.deepEqual(await titles(page), ['cli']);

			// The × is the menu's `Close pane` and nothing else, so it ends
			// where that ends: a layout is never left with no pane in it, and
			// the pane it leaves is the question `Change Widget` answers.
			// Which is the whole of what a mis-tap costs here — one press.
			await closeButton(page, 'repl').click();
			await settled(page);
			assert.deepEqual(await titles(page), ['empty'], 'the × left the layout with nothing at all');
			await page.locator('.choose button').click();
			await chooser(page).waitFor();
			assert.match(await chooser(page).innerText(), /Change Widget/);
		});
	});
});

// THE HOLD MOVED TO THE MAXIMIZE (da_vmp1152r): the title is gone, and a
// long press on the maximize, or the right click that is its desktop twin,
// enters THAT pane's edit mode, maximizing nothing.
describe('the hold on the maximize', () => {
	const maximize = (page, id) => pane(page, id).locator('> button.maximize');
	const edited = (page) => page.locator('section.pane.editing').evaluateAll((all) => all.map((p) => p.dataset.pane));

	test('a right click enters that pane’s edit mode and eats the browser’s menu; on the content it does neither', async () => {
		await onPage(async (app) => {
			const { page } = app;
			await watchMenus(page);

			await content(page, 'repl').click({ button: 'right', position: { x: 20, y: 20 } });
			await answered(app);
			assert.deepEqual(await edited(page), [], 'a right click in the content entered edit mode');
			assert.deepEqual(await menusSeen(page), [false], 'the browser’s menu was eaten in the pane’s content');

			await maximize(page, 'repl').click({ button: 'right' });
			await page.locator('.frame[data-layout-mode]').waitFor();
			await answered(app);
			assert.deepEqual(await menusSeen(page), [false, true], 'the hold left the browser its menu');
			assert.deepEqual(await edited(page), ['repl']);
			assert.equal(await page.locator('button.maximize[aria-pressed="true"]').count(), 0, 'it maximized too');
			assert.equal(await chooser(page).count(), 0, 'it opened the chooser');
		});
	});

	test('a long press by a finger does what the right click does', async () => {
		await withApp(
			async ({ page }) => {
				await longPress(page, maximize(page, 'cmd'), page.locator('section.pane.editing'));
				assert.deepEqual(await edited(page), ['cmd']);
				// The press that held is not also the tap that maximizes (#lib/hold.ts swallows the click behind it).
				await page.locator('section.pane > .titlebar button.apply').click();
				await page.locator('.frame[data-layout-mode]').waitFor({ state: 'detached' });
				assert.equal(await page.locator('button.maximize[aria-pressed="true"]').count(), 0, 'the hold also maximized');
			},
			{
				viewport: { width: 1280, height: 900 },
				device: { hasTouch: true, isMobile: false },
				prepare: (context) => context.addInitScript(draft, PAGE)
			}
		);
	});
});
