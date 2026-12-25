// LAYOUT MODE (da-vvcxc), which replaced the padlock, the per-device lock
// and every `▾`. vividn, 2026-10-14: «long pressing (and release without
// dragging to reorder the tabs) or right clicking on a primary tab name
// enters unlocked/layout mode. This should be very visually distinctive.»
//
// What this file holds the change to: a page opens in NORMAL mode, where
// nothing moves the tree and no `▾` or padlock is drawn; each way in — a
// right click, Shift+F10, a mouse's long press, a finger's — enters a mode
// the page shows; a hold that MOVES still reorders; the layout-mode menus
// hold exactly what vividn listed; and the maximize is the bar's handle.
//
// And MODIFY MODE's ways out (da-00c29), vividn, 2026-11-10: «don't show the
// [x] buttons on every tab / - instead show a check button on its right and a
// revert (circle arrow) button on it's left, which applies the changes or
// resets respectively. No buttons on other tabs, which should be dimmed. / -
// when in modify mode, disable all normal functionality of widgets», and «yes
// to esc and enter», «a "modify mode" pill along with (:arrow: revert) and
// (:check: accept) buttons down in the input bar, which should otherwise be
// disabled». So: no × on a tab, the others dim and still; a widget's mode has the bar's pill, with the rest
// of the bar inert; and a widget does nothing. The tab's ways out are its toolbar's (da_ivka0y1y, below).

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import {
	DESKTOP,
	PHONE,
	addButton,
	addTab,
	applyButton,
	enterLayoutMode,
	leaveLayoutMode,
	maximizeButton,
	menuButton,
	modifyBar,
	modifyWidget,
	moveBar,
	optionLines,
	pane,
	resetButton,
	rested,
	rootMenuButton,
	titles
} from './support/layout.mjs';
import { pageWait } from './support/press.mjs';
import { until } from './support/until.mjs';
import { HOLD_MS } from '../src/lib/hold.ts';

before(startApp);
after(stopApp);

const mode = (page) => page.locator('.frame[data-layout-mode]');
const isOn = async (page) => (await mode(page).count()) > 0;
const userLayouts = (page) =>
	page.evaluate(async () => (await window.datum.layouts.listLayouts()).filter((l) => l.source === 'user').map((l) => l.name));
/** The open menu's items by name: a row by its label, an item by its words less the glyph. */
const menuNames = (page) =>
	page.locator('[role="menu"]').first().evaluate((menu) =>
		[...menu.children].map((el) => el.getAttribute('aria-label') ?? el.textContent.replace('×', '').trim())
	);
const closeMenu = async (page) => {
	await page.keyboard.press('Escape');
	await page.locator('[role="menu"]').waitFor({ state: 'detached' });
};
/** A dialog asking anything: modify mode asks nothing on its way out. */
const asking = (page) => page.locator('dialog.confirm[open]');
/** What a press on the drawn middle of `locator` lands on, inert or not: a mouse, not an actionable click. */
const pressMiddle = async (page, locator) => {
	const box = await locator.boundingBox();
	await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
};
const TWO = { home: { names: ['main', 'cli'], active: 0 } };

/**
 * A finger's long press through CDP, `move`d by (dx, 0) before the lift when given — by (0, dx) `down`
 * a desktop's rail (da_ny50xf4t).
 */
async function fingerHold(page, locator, dx = 0, back = false, down = false) {
	const box = await locator.boundingBox();
	const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
	const cdp = await page.context().newCDPSession(page);
	try {
		await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
		// Held until the hold has fired, which picks a finger's tab up.
		await page.waitForFunction(() => !!document.querySelector('.root-bar [data-dragging]'));
		const at = (i) => (down ? { x, y: y + (dx * i) / 8 } : { x: x + (dx * i) / 8, y });
		for (let i = 1; dx && i <= 8; i++) await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [at(i)] });
		for (let i = 7; back && i >= 0; i--) await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [at(i)] });
		await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
	} finally {
		await cdp.detach();
	}
}

describe('normal mode', () => {
	test('a page opens in it: no border to drag, no + or × on a pane, and no ▾ or padlock anywhere', async () => {
		await withApp(async ({ page, errors }) => {
			assert.equal(await isOn(page), false);
			assert.equal(await page.locator('[role="separator"]').count(), 0, 'a border is a handle outside layout mode');
			assert.equal(await page.locator('section.pane button.add, section.pane button.close').count(), 0);
			assert.equal(await page.locator('button.manage, .root-bar button.lock').count(), 0);
			assert.deepEqual(
				await page.locator('button').evaluateAll((all) => all.filter((b) => b.textContent.trim() === '▾').length),
				0,
				'a ▾ is drawn'
			);
			// And no pane has a menu, its name gone with its title (da_vmp1152r).
			assert.equal(await page.locator('section.pane .titlebar button.menu').count(), 0);
			assert.deepEqual(errors, []);
		}, DESKTOP);
	});

	test('a fresh device opens in it too: no page «starts locked» or unlocked any more', async () => {
		await withApp(async ({ page }) => {
			assert.equal(await isOn(page), false);
			assert.equal(await page.locator('[role="separator"]').count(), 0);
		}, { ...DESKTOP, home: null });
	});
});

// vremya on #764 (da-hibn3): the (?) took the bar's last 13px and put
// `collect`'s × half under the `+`. The strip scrolls once a first visit's
// tabs pass a phone's width, with the open one's ↺ and ✓ in layout mode
// (da-uzi5x, vividn's dayview tab; five destinations and More since
// da_ny50xf4t): at 390 wide, and 360, a common Android width, each is
// reachable and none stands under More.
describe('on a phone', () => {
	for (const width of [390, 360]) {
		test(`${width} wide: the modify toolbar's boxes, its ⋯ and its ways out are all on the screen`, async () => {
			await withApp(async ({ page }) => {
				await enterLayoutMode(page);
				const out = await modifyBar(page).evaluate((bar) =>
					[...bar.querySelectorAll('button')]
						.filter((b) => {
							const r = b.getBoundingClientRect();
							return r.left < -0.5 || r.right > innerWidth + 0.5 || r.top < -0.5 || r.bottom > innerHeight + 0.5;
						})
						.map((b) => b.getAttribute('aria-label') ?? b.textContent.trim())
				);
				assert.deepEqual(out, []);
			}, { ...PHONE, viewport: { width, height: 640 }, resize: true, home: null });
		});
	}
});

describe('the ways in', () => {
	test('a right click on the open tab enters it, visibly: accent panes, handles in the gaps, no × on a tab, the toolbar, the others dim; Back leaves it', async () => {
		await withApp(async ({ page, errors }) => {
			await rootMenuButton(page).click({ button: 'right' });
			await mode(page).waitFor();
			assert.equal(await page.locator('[role="menu"]').count(), 0, 'the right click also opened the menu');
			assert.equal(await page.locator('.root-bar[data-layout-mode]').count(), 1);
			const panes = await page.locator('section.pane').count();
			assert.equal(await page.locator('section.pane.editing').count(), panes, 'a pane not drawn in the mode');
			assert.ok((await page.locator('[role="separator"]').count()) > 0, 'no handle between the panes');
			assert.equal(await page.locator('.root-bar .tabs button').evaluateAll((all) => all.filter((b) => b.textContent.includes('×')).length), 0, 'a tab wears a ×');
			assert.equal(await page.locator('.root-bar .tabs .way-out').count(), 0, 'a tab wears a way out');
			assert.equal(await modifyBar(page).count(), 1, 'no modify toolbar');
			const other = page.locator('.root-bar [role="tab"][aria-selected="false"]');
			assert.ok(Number(await other.evaluate((el) => getComputedStyle(el).opacity)) < 1, 'the other tab is not dimmed');
			assert.ok(Number(await rootMenuButton(page).evaluate((el) => getComputedStyle(el).opacity)) === 1, 'the open tab is dimmed');
			assert.ok(await addButton(page, 'tail').isVisible());
			await leaveLayoutMode(page, 'save');
			assert.equal(await page.locator('[role="separator"]').count(), 0);
			assert.deepEqual(errors, []);
		}, { ...DESKTOP, ...TWO });
	});

	test('the open tab menu’s Modify layout enters it, on a phone too', async () => {
		for (const device of [DESKTOP, PHONE])
			await withApp(async ({ page }) => {
				await rootMenuButton(page).click();
				await page.getByRole('menuitem', { name: 'Modify layout', exact: true }).click();
				await mode(page).waitFor();
				await modifyBar(page).waitFor();
			}, device);
	});

	test('Shift+F10 on the focused open tab enters it', async () => {
		await withApp(async ({ page }) => {
			await rootMenuButton(page).focus();
			await page.keyboard.press('Shift+F10');
			await mode(page).waitFor();
		}, DESKTOP);
	});

	test('a mouse held on the open tab and let go where it was enters it, and opens no menu', async () => {
		await withApp(async ({ page }) => {
			const box = await rootMenuButton(page).boundingBox();
			await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
			await page.mouse.down();
			// A mouse's hold draws nothing until the lift: so held on the
			// page's clock, which a timer set after `HOLD_MS`'s fires behind it.
			await pageWait(page, HOLD_MS);
			await page.mouse.up();
			await mode(page).waitFor();
			assert.equal(await page.locator('[role="menu"]').count(), 0, 'the hold also opened the menu');
		}, DESKTOP);
	});

	test('a right click on a tab NOT in front enters nothing, and leaves the browser its menu', async () => {
		await withApp(async ({ page }) => {
			await page.evaluate(() => {
				window.__menus = [];
				document.addEventListener('contextmenu', (e) => window.__menus.push(e.defaultPrevented));
			});
			await page.locator('.root-bar [role="tab"][aria-selected="false"]').click({ button: 'right' });
			// The contextmenu is handled as it is dispatched (reorder.ts's `menu`),
			// so an entry it set off is drawn by the next frame: wait out whatever moves.
			await rested(page);
			assert.equal(await isOn(page), false);
			assert.deepEqual(await page.evaluate(() => window.__menus), [false], 'the browser’s menu was eaten on a tab behind');
		}, { ...DESKTOP, ...TWO });
	});

	test('a finger held and let go enters it; held and MOVED it reorders instead', async () => {
		await withApp(
			async ({ page }) => {
				const order = () => page.locator('.root-bar [role="tab"]').evaluateAll((all) => all.map((b) => b.dataset.layout));
				const first = await order();
				const other = page.locator('.root-bar [role="tab"][aria-selected="false"]');
				// Down the desktop's rail.
				const gap = (await other.boundingBox()).y - (await rootMenuButton(page).boundingBox()).y;
				await fingerHold(page, rootMenuButton(page), gap + 20, false, true);
				await until(order, (now) => now[0] !== first[0]);
				assert.equal(await isOn(page), false, 'a hold that moved entered layout mode');
				await fingerHold(page, rootMenuButton(page));
				await mode(page).waitFor();
			},
			{ viewport: { width: 1280, height: 900 }, device: { hasTouch: true }, ...TWO }
		);
	});

	test('a finger held, dragged away and brought back to where it started moves nothing and enters nothing (da-y8ccu)', async () => {
		await withApp(
			async ({ page }) => {
				const order = () => page.locator('.root-bar [role="tab"]').evaluateAll((all) => all.map((b) => b.dataset.layout));
				const first = await order();
				await fingerHold(page, rootMenuButton(page), 120, true);
				// The lift decides at once (reorder.ts's `up`), so an entry or a
				// move it set off is drawn by the next frame: wait out whatever moves.
				await rested(page);
				assert.equal(await isOn(page), false, 'a hold that wandered and came home entered layout mode');
				assert.deepEqual(await order(), first, 'the tabs moved');
				await fingerHold(page, rootMenuButton(page));
				await mode(page).waitFor();
			},
			{ viewport: { width: 390, height: 844 }, device: { hasTouch: true }, ...TWO }
		);
	});
});

describe('the menus in layout mode', () => {
	test('a pane: Change Widget, Rename pane, Split, Break out, Widget options › what normal mode opens, Close pane', async () => {
		await withApp(async ({ page }) => {
			// What the pane IS, read in its own edit mode (da_vmp1152r).
			const normal = await optionLines(page, 'tail');
			await enterLayoutMode(page);
			await menuButton(page, 'tail').click();
			const names = await menuNames(page);
			assert.deepEqual(names, [
				'Change Widget',
				'Rename pane',
				'Split',
				'Break out',
				...(normal.length ? ['Widget options'] : []),
				'Close pane'
			]);
			assert.equal(await page.getByRole('menuitem', { name: 'Bar', exact: true }).count(), 0);
			if (normal.length) {
				await page.getByRole('menuitem', { name: 'Widget options', exact: true }).click();
				assert.deepEqual(await menuNames(page), normal, 'Widget options is not what the name opens in normal mode');
				await page.keyboard.press('ArrowLeft');
				assert.deepEqual(await menuNames(page), names, 'ArrowLeft did not go back');
			}
			await closeMenu(page);
		}, DESKTOP);
	});

	test('the open root tab: Change Widget, Split, Taller than the screen, and no Close tab (da_i6mpb36b): its ways out are its ↺ and ✓', async () => {
		await withApp(async ({ page }) => {
			await enterLayoutMode(page);
			await rootMenuButton(page).click();
			assert.deepEqual(await menuNames(page), ['Change Widget', 'Split', 'Taller than the screen']);
			await closeMenu(page);
		}, DESKTOP);
	});
});

// MODIFY MODE'S TOOLBAR (da_ivka0y1y), vividn, 2026-12-14: «modify mode's toolbar can take up the whole tabbar
// and input bar area», «the layout being modified can slide over to the left side … put boxes around the icon and
// the name of the layout … which you can tap to rename or change the icon», «a green "save" button, and a red
// "cancel" button. If nothing has been changed then just have one button "Back"». Back and Cancel discard, Save
// writes the layout entry; Escape is Cancel or Back, Enter Save or Back.
describe('the toolbar', () => {
	/** Into the mode with custom closed. */
	const closeCustom = async (page) => {
		await enterLayoutMode(page);
		await pane(page, 'custom').locator('.titlebar button.close').click();
		await until(() => titles(page), (t) => !t.includes('custom'));
	};
	const dotted = (page) => rootMenuButton(page).locator('.dot').count().then((n) => n > 0);
	const exitsOf = (page) => modifyBar(page).locator('.exits button').allTextContents();
	const box = (locator) => locator.boundingBox();
	/** Whether `outer` covers `inner`'s box, to half a pixel. */
	const covers = (outer, inner) =>
		outer.x <= inner.x + 0.5 && outer.y <= inner.y + 0.5 && outer.x + outer.width >= inner.x + inner.width - 0.5 && outer.y + outer.height >= inner.y + inner.height - 0.5;

	for (const [name, device] of [
		['desktop', DESKTOP],
		['phone', PHONE]
	])
		test(`${name}: it stands where the input bar was${name === 'phone' ? ' and the tabs were' : ''}, the page under it unmoved, the layout's icon and name at its left and Back at its right`, async () => {
			await withApp(async ({ page, errors }) => {
				const frame = page.locator('.frame');
				const [bar, nav, page0] = [await box(page.locator('.prompt-bar')), await box(page.locator('nav.root-bar')), await box(frame)];
				await enterLayoutMode(page);
				const tool = await box(modifyBar(page));
				assert.ok(covers(tool, bar), `the toolbar ${JSON.stringify(tool)} leaves the input bar ${JSON.stringify(bar)} showing`);
				if (name === 'phone') assert.ok(covers(tool, nav), `the toolbar ${JSON.stringify(tool)} leaves the tabs ${JSON.stringify(nav)} showing`);
				assert.deepEqual(await box(frame), page0, 'the page moved');
				assert.equal(await modifyBar(page).locator('.icon-box svg').count(), 1);
				assert.equal((await modifyBar(page).locator('.name-box .name').textContent()).trim(), 'main');
				assert.deepEqual(await exitsOf(page), ['Back']);
				assert.ok(await applyButton(page).evaluate((b) => b === document.activeElement), 'Back has not the focus');
				await resetButton(page).click();
				await mode(page).waitFor({ state: 'detached' });
				assert.equal(await modifyBar(page).count(), 0);
				assert.deepEqual(errors, []);
			}, device);
		});

	test('Back with no change leaves the layout as saved, nothing written', async () => {
		await withApp(async ({ page }) => {
			const before = await titles(page);
			await enterLayoutMode(page);
			await modifyBar(page).getByRole('button', { name: 'Back', exact: true }).click();
			await mode(page).waitFor({ state: 'detached' });
			assert.deepEqual(await titles(page), before);
			assert.equal(await dotted(page), false);
			assert.deepEqual(await userLayouts(page), []);
		}, DESKTOP);
	});

	for (const [how, out] of [
		['Cancel', (page) => modifyBar(page).getByRole('button', { name: 'Cancel', exact: true }).click()],
		['Escape', (page) => page.keyboard.press('Escape')]
	])
		test(`a change makes it Save and Cancel; ${how} puts the layout back as saved, asking nothing and writing nothing`, async () => {
			await withApp(async ({ page, errors }) => {
				const before = await titles(page);
				await closeCustom(page);
				assert.deepEqual(await exitsOf(page), ['Save', 'Cancel']);
				await out(page);
				await mode(page).waitFor({ state: 'detached' });
				assert.equal(await asking(page).count(), 0, 'leaving asked');
				await until(() => titles(page), (t) => JSON.stringify(t) === JSON.stringify(before));
				assert.equal(await dotted(page), false, 'the tab is marked modified');
				assert.deepEqual(await userLayouts(page), [], 'a layout entry was written');
				assert.deepEqual(errors, []);
			}, DESKTOP);
		});

	for (const [how, out] of [
		['Save', (page) => modifyBar(page).getByRole('button', { name: 'Save', exact: true }).click()],
		['Enter', (page) => page.evaluate(() => document.activeElement?.blur()).then(() => page.keyboard.press('Enter'))]
	])
		test(`${how} keeps it: the layout entry written, no dot, and a reload keeps it`, async () => {
			await withApp(async (app) => {
				const { page, errors } = app;
				await closeCustom(page);
				await out(page);
				await mode(page).waitFor({ state: 'detached' });
				await until(() => userLayouts(page), (names) => names.includes('main'));
				assert.equal(await dotted(page), false, 'the tab is marked modified');
				await app.reload();
				assert.ok(!(await titles(page)).includes('custom'), 'a reload lost what Save kept');
				assert.equal(await isOn(page), false);
				assert.deepEqual(errors, []);
			}, DESKTOP);
		});

	test('the name box renames it, as Save saves it: under the new name, the old save kept; Cancel drops the rename', async () => {
		await withApp(async ({ page }) => {
			const rename = async (to) => {
				await modifyBar(page).locator('.name-box').click();
				const ask = page.locator('dialog.ask');
				await ask.locator('input').fill(to);
				await ask.getByRole('button', { name: 'rename' }).click();
				await until(() => modifyBar(page).locator('.name-box .name').textContent(), (t) => t.trim() === to);
			};
			await enterLayoutMode(page);
			await rename('dropped');
			assert.deepEqual(await exitsOf(page), ['Save', 'Cancel']);
			await resetButton(page).click();
			await mode(page).waitFor({ state: 'detached' });
			assert.ok((await rootMenuButton(page).textContent()).includes('main'), 'Cancel kept the rename');
			assert.deepEqual(await userLayouts(page), []);

			await enterLayoutMode(page);
			await rename('mine');
			await applyButton(page).click();
			await mode(page).waitFor({ state: 'detached' });
			await until(() => userLayouts(page), (names) => names.includes('mine'));
			await until(() => rootMenuButton(page).textContent(), (t) => t.includes('mine'));
		}, DESKTOP);
	});

	test('the icon box changes the icon, a change Cancel takes back', async () => {
		await withApp(async ({ page }) => {
			const icon = () => page.evaluate(() => window.datum.layout.current().root.tabs[0].icon);
			await enterLayoutMode(page);
			await modifyBar(page).locator('.icon-box').click();
			await page.getByRole('menuitemradio', { name: 'star', exact: true }).click();
			await until(icon, (i) => i === 'star');
			assert.deepEqual(await exitsOf(page), ['Save', 'Cancel']);
			await leaveLayoutMode(page, 'reset');
			assert.equal(await icon(), undefined);
		}, DESKTOP);
	});

	const shownVersion = (page) => modifyBar(page).locator('.pick .version').textContent();

	// THE VERSION SELECTOR (da_wvwkgi0q), vividn, 2026-12-14: «show which version of the layout it is, with an
	// arrow on the left side that lets you go back to previously saved versions … lay out the version for you to
	// inspect above, and also changes the "save" button to be "revert"», and «a "factory default" button (only
	// there for non custom layouts), that restores the default version for you to see without exiting modify mode».
	test('← lays out the version saved before and Save reads Revert; Revert makes it the newest save', async () => {
		await withApp(async ({ page, errors }) => {
			await closeCustom(page);
			await leaveLayoutMode(page, 'save');
			const older = await titles(page);
			await enterLayoutMode(page);
			await page.getByRole('button', { name: 'close the tail pane' }).click();
			await until(() => titles(page), (t) => JSON.stringify(t) !== JSON.stringify(older));
			await leaveLayoutMode(page, 'save');
			const newer = await titles(page);

			await enterLayoutMode(page);
			const newest = await until(() => shownVersion(page), (v) => /^v\d+$/.test(v ?? ''));
			await modifyBar(page).getByRole('button', { name: 'an earlier version' }).click();
			await until(() => titles(page), (t) => JSON.stringify(t) === JSON.stringify(older));
			assert.notEqual(await shownVersion(page), newest);
			assert.deepEqual(await exitsOf(page), ['Revert', 'Cancel']);
			await modifyBar(page).getByRole('button', { name: 'a later version' }).click();
			await until(() => titles(page), (t) => JSON.stringify(t) === JSON.stringify(newer));
			assert.equal(await shownVersion(page), newest);

			await modifyBar(page).getByRole('button', { name: 'an earlier version' }).click();
			await until(() => exitsOf(page), (e) => e[0] === 'Revert');
			await applyButton(page).click();
			await mode(page).waitFor({ state: 'detached' });
			assert.deepEqual(await titles(page), older);
			const saved = await page.evaluate(async () => (await window.datum.layouts.loadLayout('main')).root);
			const shown = await page.evaluate(() => window.datum.layout.current().root.tabs[0].content);
			assert.equal(JSON.stringify(saved.tabs[0].content), JSON.stringify(shown), 'Revert did not save the version shown');
			await enterLayoutMode(page);
			await until(() => shownVersion(page), (v) => v !== null && v !== newest);
			assert.deepEqual(errors, []);
		}, DESKTOP);
	});

	test('Factory default lays out the shipped tree and stays in the mode, for Save to keep; a custom layout has none', async () => {
		await withApp(async ({ page, errors }) => {
			const shipped = await titles(page);
			await closeCustom(page);
			await leaveLayoutMode(page, 'save');
			await enterLayoutMode(page);
			await modifyBar(page).getByRole('button', { name: 'Factory default' }).click();
			await until(() => titles(page), (t) => JSON.stringify(t) === JSON.stringify(shipped));
			assert.equal(await isOn(page), true, 'it left the mode');
			assert.equal(await shownVersion(page), 'factory');
			await modifyBar(page).getByRole('button', { name: 'a later version' }).click();
			await until(() => titles(page), (t) => !t.includes('custom'));
			assert.match(await shownVersion(page), /^v\d+$/);
			await modifyBar(page).getByRole('button', { name: 'Factory default' }).click();
			await until(() => titles(page), (t) => JSON.stringify(t) === JSON.stringify(shipped));
			assert.deepEqual(await exitsOf(page), ['Save', 'Cancel']);
			await leaveLayoutMode(page, 'reset');
			assert.ok(!(await titles(page)).includes('custom'), 'Cancel kept the factory default');

			await enterLayoutMode(page);
			await modifyBar(page).locator('.name-box').click();
			await page.locator('dialog.ask input').fill('mine');
			await page.locator('dialog.ask').getByRole('button', { name: 'rename' }).click();
			// The rename lands once `taken` has read the stores: until then the way out is Back, which discards.
			await until(() => exitsOf(page), (e) => e[0] === 'Save');
			await leaveLayoutMode(page, 'save');
			await until(() => rootMenuButton(page).textContent(), (t) => t.includes('mine'));
			await enterLayoutMode(page);
			await until(() => shownVersion(page), (v) => /^v\d+$/.test(v ?? ''));
			assert.equal(await modifyBar(page).getByRole('button', { name: 'Factory default' }).count(), 0);
			assert.deepEqual(errors, []);
		}, DESKTOP);
	});

	test('its ⋯ holds the rest: the tab’s modify acts, the input bar, Save layout as, Reorder; no Close tab (da_i6mpb36b)', async () => {
		await withApp(async ({ page }) => {
			await enterLayoutMode(page);
			await modifyBar(page).getByRole('button', { name: 'layout settings' }).click();
			assert.deepEqual(await menuNames(page), ['Change Widget', 'Split', 'Taller than the screen', 'Input bar', 'Save layout as', 'Reorder']);
			await closeMenu(page);
		}, DESKTOP);
	});

	test('an Escape a dialog takes is the dialog’s: the chooser closes, and the mode stays', async () => {
		await withApp(async ({ page }) => {
			await closeCustom(page);
			await addButton(page, 'tail').click();
			await page.locator('dialog.chooser').waitFor();
			await page.keyboard.press('Escape');
			await page.locator('dialog.chooser').waitFor({ state: 'detached' });
			// The mode takes a key a task after it (mode.ts's `onKey`): wait out whatever it moves.
			await rested(page);
			assert.equal(await isOn(page), true, 'the chooser’s Escape also left the mode');
			assert.ok(!(await titles(page)).includes('custom'), 'the chooser’s Escape also reset');
		}, DESKTOP);
	});

	test('the other tabs are still: a press on one moves nothing', async () => {
		await withApp(async ({ page }) => {
			await closeCustom(page);
			const other = page.locator('.root-bar [role="tab"][aria-selected="false"]');
			assert.equal(await other.getAttribute('aria-disabled'), 'true');
			// aria-disabled, which Playwright would wait out: forced, as a finger is not.
			await other.click({ force: true });
			await rested(page);
			assert.equal(await isOn(page), true);
			assert.equal(await asking(page).count(), 0);
			assert.ok((await rootMenuButton(page).textContent()).includes('main'), 'the press moved to another tab');
		}, { ...DESKTOP, ...TWO });
	});
});

describe('the bar in a widget’s modify mode', () => {
	for (const [name, device] of [
		['desktop', DESKTOP],
		['phone', PHONE]
	])
		test(`${name}: a «modify mode» pill between ↺ and ✓, and the rest of the bar inert and dimmed`, async () => {
			await withApp(async ({ page }) => {
				// Text, so the × stands on the row.
				await page.locator('.prompt-bar input').fill('occur tea');
				await modifyWidget(page, device === PHONE ? 'side' : 'tail');
				const pill = page.locator('.prompt-bar .modify');
				assert.deepEqual(
					await pill.evaluate((el) => [...el.children].map((c) => c.textContent.trim())),
					['↺', 'modify mode', '✓']
				);
				const input = page.locator('.prompt-bar input');
				assert.equal(await input.evaluate((el) => el.closest('[inert]') !== null), true, 'the box is not inert');
				assert.equal(await pill.evaluate((el) => el.closest('[inert]') === null), true, 'the pill is inert');
				assert.ok(Number(await page.locator('.prompt-bar .section.input').evaluate((el) => getComputedStyle(el).opacity)) < 1, 'the input row is not dimmed');
				// The × is not left half under the ↺ (da-4ohov): hidden, or clear of it.
				const clear = page.locator('.prompt-bar button.clear');
				const reset = await pill.locator('button:not(.apply)').boundingBox();
				const under = await clear.evaluate((el, r) => {
					if (getComputedStyle(el).visibility === 'hidden') return false;
					const c = el.getBoundingClientRect();
					return c.left < r.x + r.width && r.x < c.right && c.top < r.y + r.height && r.y < c.bottom;
				}, reset);
				assert.equal(under, false, 'the × shows under the ↺');
				await input.focus();
				assert.equal(await input.evaluate((el) => el === document.activeElement), false, 'the box took the focus');
				await pill.locator('button.apply').click();
				await mode(page).waitFor({ state: 'detached' });
				assert.equal(await pill.count(), 0);
				assert.equal(await input.evaluate((el) => el.closest('[inert]') === null), true, 'the box is still inert');
				assert.equal(await clear.evaluate((el) => getComputedStyle(el).visibility), 'visible', 'the × did not come back');
			}, device);
		});
});

describe('widgets in modify mode', () => {
	test('they are inert and dimmed, and a press on collect’s field logs nothing; out of the mode the same press logs', async () => {
		await withApp(async (app) => {
			const { page } = app;
			assert.equal((await app.run(['setup', 'coffee', '--verb', 'occur'])).code, 0);
			await app.redraw();
			const field = page.locator('section.pane[data-title="collect"] .bar [data-field="coffee"]');
			await field.waitFor();
			await enterLayoutMode(page);
			assert.equal(await field.evaluate((el) => el.closest('[inert]') !== null), true, 'collect is not inert');
			// Dimmed by its tab, or by itself under its own controls (da-xi4up): the opacity drawn, every box up to the tab's.
			assert.ok(
				Number(
					await field.evaluate((el) => {
						let seen = 1;
						for (let at = el; at && !at.matches('.tab-body'); at = at.parentElement) seen *= Number(getComputedStyle(at).opacity);
						return seen * Number(getComputedStyle(el.closest('.tab-body')).opacity);
					})
				) < 1,
				'collect is not dimmed'
			);
			// The pane's own name is no widget's: it stays bright, and opens its menu.
			assert.equal(await menuButton(page, 'tail').evaluate((el) => el.closest('[inert]')), null);
			await pressMiddle(page, field);
			await rested(page);
			assert.equal((await app.allEntries()).filter((e) => e.field === 'coffee').length, 0, 'a press in modify mode logged');
			await leaveLayoutMode(page, 'reset');
			await pressMiddle(page, field);
			await until(async () => (await app.allEntries()).filter((e) => e.field === 'coffee').length, (n) => n === 1);
		}, DESKTOP);
	});
});

// A WIDGET'S MODIFY MODE (da-k5hu5), vividn, 2026-11-10: «individual widgets
// should have a modify mode too, which you can access by tapping and holding
// on the widget title, or an option "Modify" in the widget menu», and «remove
// the (x) button to remove tabs on multi tab panes, instead we can do that
// through the widget menu».
describe('a widget’s modify mode', () => {
	const scoped = (page) => page.locator('section.pane.editing');
	const ways = (page, id) => pane(page, id).locator('> .titlebar .way-out');
	/** A long press on `locator`: a finger's through CDP, or the mouse's. */
	async function hold(page, locator, finger) {
		const box = await locator.boundingBox();
		const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
		if (!finger) {
			await page.mouse.move(x, y);
			await page.mouse.down();
			await page.waitForTimeout(HOLD_MS + 150);
			await page.mouse.up();
			return;
		}
		const cdp = await page.context().newCDPSession(page);
		try {
			await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
			await page.waitForTimeout(HOLD_MS + 150);
			await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
		} finally {
			await cdp.detach();
		}
	}
	/** What the page shows at the `bar` pane's scope: asserted on every way in. */
	async function atBar(page, finger = false) {
		await mode(page).waitFor();
		assert.deepEqual(await scoped(page).evaluateAll((all) => all.map((p) => p.dataset.pane)), ['bar'], 'not the one pane worked');
		assert.deepEqual(
			await pane(page, 'bar').locator('> .titlebar .along').evaluate((el) =>
				[...el.children].filter((c) => c.matches('.way-out, .edits')).map((c) => (c.matches('.way-out') ? c.textContent.trim() : 'buttons'))
			),
			['↺', 'buttons', '✓'],
			'not ↺ before the buttons and ✓ after them'
		);
		assert.equal(await page.locator('.root-bar .way-out').count(), 0, 'the root tab wears a way out');
		// The tablist draws nothing (`display: contents`, da_i6mpb36b): its tabs are dimmed.
		assert.equal(await page.locator('.root-bar .tabs').evaluate((el) => el.inert && [...el.children].every((t) => Number(getComputedStyle(t).opacity) < 1)), true, 'the root tabs are live');
		const others = page.locator('section.pane:not(.editing) > .titlebar');
		assert.ok((await others.count()) > 0);
		assert.deepEqual(
			[...new Set(await others.evaluateAll((all) => all.map((t) => t.inert && Number(getComputedStyle(t).opacity) < 1)))],
			[true],
			'another pane’s bar is live or bright'
		);
		const body = (sel) => page.locator(`${sel} > .content > .tab-body`).first();
		// Its rows still, and its own controls over them (collect's, da-xi4up).
		assert.equal(await body('section.pane.editing').evaluate((el) => !!el.querySelector('.bar')?.closest('[inert]') && getComputedStyle(el).opacity === '1'), true, 'its widget is live, or dimmed');
		assert.equal(await body('section.pane:not(.editing)').evaluate((el) => el.inert && Number(getComputedStyle(el).opacity) < 1), true, 'another widget is live, or bright');
		assert.equal(await page.locator('[role="separator"]:not([data-modify] *)').count(), 0, 'a border outside it is a handle');
		// The ✓ has the focus, for Enter; a finger's lift gives it to the title it lifted from.
		if (!finger) await until(() => ways(page, 'bar').last().evaluate((b) => b === document.activeElement), Boolean);
		assert.equal(await page.locator('.prompt-bar .modify').count(), 1, 'no «modify mode» pill');
	}

	for (const [name, device, finger] of [
		['desktop', DESKTOP, false],
		['phone', PHONE, true]
	]) {
		test(`${name}: a long press on a widget’s maximize enters it at that widget: ↺ and ✓ about its buttons, the rest dimmed and inert`, async () => {
			await withApp(async ({ page, errors }) => {
				await hold(page, maximizeButton(page, 'bar'), finger);
				await atBar(page, finger);
				assert.equal(await page.locator('[role="menu"], dialog.chooser[open]').count(), 0, 'the hold opened something');
				assert.deepEqual(errors, []);
			}, device);
		});

		test(`${name}: a right click on a widget’s maximize enters it at that widget`, async () => {
			await withApp(async ({ page }) => {
				await maximizeButton(page, 'bar').click({ button: 'right' });
				await atBar(page);
			}, device);
		});
	}

	const dotted = (page) => rootMenuButton(page).locator('.dot').count().then((n) => n > 0);
	const into = async (page) => {
		await maximizeButton(page, 'bar').click({ button: 'right' });
		await mode(page).waitFor();
		await moveBar(page, 'bar', 'bottom');
	};
	for (const [how, out, kept] of [
		['its ✓', (page) => ways(page, 'bar').last().click(), true],
		['the bar’s ✓', (page) => page.locator('.prompt-bar .modify button.apply').click(), true],
		['Enter', (page) => page.keyboard.press('Enter'), true],
		['its ↺', (page) => ways(page, 'bar').first().click(), false],
		['the bar’s ↺', (page) => page.locator('.prompt-bar .modify button:not(.apply)').click(), false],
		['Escape', (page) => page.keyboard.press('Escape'), false]
	])
		test(`${how} ${kept ? 'applies' : 'resets'} what was done to it`, async () => {
			await withApp(async ({ page, errors }) => {
				await into(page);
				if (how === 'Enter') await ways(page, 'bar').last().focus();
				await out(page);
				await mode(page).waitFor({ state: 'detached' });
				assert.equal(await page.locator('section.pane.editing').count(), 0);
				assert.equal(await pane(page, 'bar').evaluate((el) => el.classList.contains('edge-bottom')), kept, 'the bar is not where it should be');
				assert.equal(await dotted(page), kept, 'the dot says otherwise');
				assert.deepEqual(errors, []);
			}, DESKTOP);
		});

	test('a widget scope whose pane closes widens to the tab’s', async () => {
		await withApp(async ({ page }) => {
			await maximizeButton(page, 'bar').click({ button: 'right' });
			await mode(page).waitFor();
			await pane(page, 'bar').locator('> .titlebar button.close').click();
			await until(() => titles(page), (t) => !t.includes('widgetbar'));
			assert.equal(await isOn(page), true, 'closing its pane left the mode');
			await modifyBar(page).waitFor();
			assert.equal(await scoped(page).count(), await page.locator('section.pane').count());
		}, DESKTOP);
	});

	for (const [name, device, id, setup] of [
		['desktop', DESKTOP, 'tail', (page) => addTab(page, 'tail', 'nowview')],
		['phone', PHONE, 'side', enterLayoutMode]
	])
		test(`${name}: a pane of several tabs has no ×, and its menu’s Close tab closes the one in front`, async () => {
			await withApp(async ({ page }) => {
				await setup(page);
				const tabs = pane(page, id).locator('> .titlebar [role="tab"]');
				const many = await tabs.count();
				assert.ok(many > 1);
				assert.equal(await pane(page, id).locator('> .titlebar button.close').count(), 0, 'a × on a pane of several tabs');
				await menuButton(page, id).click();
				await page.getByRole('menuitem', { name: 'Close tab', exact: true }).click();
				await until(() => tabs.count(), (n) => n === many - 1 || (many === 2 && n === 0));
			}, device);
		});
});

