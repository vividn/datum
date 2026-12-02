// A pull down begun in a pane never reaches the browser (da-q8n7f).
//
// vividn, 2026-12-02, on an iPhone SE: «if I get it to the end and then try
// dragging down again it start trying to refresh the page. ipHOne in general
// seems more eager to do the page refresh on downward swipes». iOS hands a
// drag nothing under the finger can scroll to the page, whose pull refreshes
// it; `holdPage` (#lib/pans.ts) cancels such a move when it began in a pane.
//
// No engine here refreshes on a pull, and Playwright's mobile WebKit makes no
// touch (`new Touch()` is an illegal constructor, its touchscreen only taps:
// da-atwj6), so each drag is a touchstart and a touchmove dispatched at the
// element under a point, the move cancelable, and what is asserted is whether
// the page cancelled it, which is what keeps iOS from taking it. That the
// cancel stops the refresh is the phone's to say.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { chromium, devices, webkit } from 'playwright';
import { startApp, stopApp, withApp } from './support/app.mjs';

before(startApp);
after(stopApp);

/** The phone it was seen on, a 375×667 iPhone SE: chromium as a mobile device, webkit as the iPhone. */
const SE = devices['iPhone SE (3rd gen)'];
const onSE = (engine) => ({
	engine,
	...(engine === chromium && { viewport: SE.viewport, device: { isMobile: true, hasTouch: true } }),
	...(engine === webkit && { device: SE }),
	home: { names: ['tail', 'collect'], active: 0 }
});

const TAIL = 'section.pane[data-title="tail"] .body:not(.behind .body)';

/**
 * Drag by (dx, dy) from the middle of `selector`, the tail scrolled to
 * `scrollTop` first if given: whether the move was cancelled, and where the
 * document and the shell stand after it.
 */
const drag = (page, selector, dx, dy, scrollTop) =>
	page.evaluate(
		([selector, dx, dy, scrollTop]) => {
			if (scrollTop !== undefined) document.querySelector(selector).scrollTop = scrollTop;
			const r = document.querySelector(selector).getBoundingClientRect();
			const [x, y] = [r.left + r.width / 2, r.top + r.height / 2];
			const target = document.elementFromPoint(x, y);
			const touch = (type, at) => {
				const event = new Event(type, { bubbles: true, cancelable: true });
				const touches = at ? [{ identifier: 1, target, clientX: at[0], clientY: at[1] }] : [];
				Object.defineProperty(event, 'touches', { value: touches });
				Object.defineProperty(event, 'changedTouches', { value: [{ identifier: 1, target, clientX: x + dx, clientY: y + dy }] });
				return !target.dispatchEvent(event);
			};
			touch('touchstart', [x, y]);
			const cancelled = touch('touchmove', [x + dx, y + dy]);
			touch('touchend');
			return { cancelled, scrollY, shell: document.querySelector('.shell').getBoundingClientRect().top };
		},
		[selector, dx, dy, scrollTop]
	);

// CI launches chromium only; a webkit leg that cannot launch is skipped with
// the reason on record, as in viewport.test.mjs.
const launchable = (engine) =>
	engine.launch().then(
		(browser) => browser.close().then(() => true),
		() => false
	);

for (const engine of [chromium, webkit]) {
	const skip = !(await launchable(engine)) && `${engine.name()} cannot be launched here`;
	describe(engine.name(), { skip }, () => {
		test('a pull down in a pane with nothing to scroll up is cancelled; one that something takes, or outside every pane, is not', async () => {
			await withApp(
				async (app) => {
					const { page } = app;
					for (let i = 1; i <= 40; i++) assert.equal((await app.runLine(`occur coffee -t -${5 * i}`)).code, 0);
					await page.reload();
					await page.waitForFunction((s) => {
						const body = document.querySelector(s);
						return body && body.scrollHeight > body.clientHeight + 100;
					}, TAIL);
					const still = { scrollY: 0, shell: 0 };
					// The tail at its top: nothing above can go up. The case vividn met.
					assert.deepEqual(await drag(page, TAIL, 0, 40, 0), { cancelled: true, ...still }, 'down at the top');
					// Scrolled down, the tail takes it; at the top, so does a drag up.
					assert.deepEqual(await drag(page, TAIL, 0, 40, 200), { cancelled: false, ...still }, 'down, scrolled');
					assert.deepEqual(await drag(page, TAIL, 0, -40, 0), { cancelled: false, ...still }, 'up at the top');
					// The root tab bar is in no pane: the browser may have it.
					assert.deepEqual(await drag(page, '.root-bar', 0, 40), { cancelled: false, ...still }, 'on the root bar');
					// The collect pane, which scrolls nowhere.
					await page.locator('.root-bar [role="tab"]').filter({ hasText: 'collect' }).click();
					const collect = 'section.pane[data-title="collect"]';
					await page.locator(collect).waitFor();
					assert.deepEqual(await drag(page, collect, 0, 40), { cancelled: true, ...still }, 'down on collect');
				},
				onSE(engine)
			);
		});
	});
}
