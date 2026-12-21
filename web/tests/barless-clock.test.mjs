// With no input bar (a layout's «Input bar» off), the clock still shows whole, phone and wide (da_1bnp5g0t).

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { DESKTOP, PHONE, applyButton, enterLayoutMode, modifyBar, rootTab } from './support/layout.mjs';

before(startApp);
after(stopApp);

/** The clock's box, the viewport, and whether what is drawn at each of its corners is the clock. */
const clock = (page) =>
	page.evaluate(() => {
		const c = [...document.querySelectorAll('.stamp .clock')].find((e) => e.getClientRects().length);
		if (!c) return null;
		const r = c.getBoundingClientRect();
		const inset = 2;
		const corners = [
			[r.left + inset, r.top + inset],
			[r.right - inset, r.top + inset],
			[r.left + inset, r.bottom - inset],
			[r.right - inset, r.bottom - inset]
		];
		return {
			box: { left: r.left, top: r.top, right: r.right, bottom: r.bottom, width: r.width, height: r.height },
			scroll: { width: c.scrollWidth, height: c.scrollHeight },
			view: { width: innerWidth, height: innerHeight },
			shown: corners.map(([x, y]) => c.contains(document.elementFromPoint(x, y)))
		};
	});

for (const [name, screen] of [
	['phone', PHONE],
	['wide', DESKTOP]
])
	test(`the clock shows whole with the input bar off (${name})`, () =>
		withApp(
			async ({ page }) => {
				await rootTab(page, 'collect').click();
				await rootTab(page, 'collect').and(page.locator('[aria-selected="true"]')).waitFor();
				await enterLayoutMode(page);
				await modifyBar(page).getByRole('button', { name: 'layout settings' }).click();
				await page.getByRole('menuitemcheckbox', { name: 'Input bar', exact: true }).click();
				await page.keyboard.press('Escape');
				await applyButton(page).click();
				await page.locator('.frame[data-layout-mode]').waitFor({ state: 'detached' });
				await page.locator('.prompt-bar input').waitFor({ state: 'hidden' });

				const got = await clock(page);
				assert.ok(got, 'no clock is drawn');
				const { box, scroll, view, shown } = got;
				assert.ok(box.left >= 0 && box.top >= 0 && box.right <= view.width && box.bottom <= view.height, `the clock ${JSON.stringify(box)} leaves the viewport`);
				assert.ok(Math.round(box.width) >= scroll.width && Math.round(box.height) >= scroll.height, `the clock is cut: ${JSON.stringify({ box, scroll })}`);
				assert.deepEqual(shown, [true, true, true, true], 'something is drawn over the clock');
			},
			{ ...screen, home: null }
		));
