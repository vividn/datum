// THE TOP BAR AND THE BAR OF DESTINATIONS (da_ny50xf4t, which supersedes da-mt32t's tab bar at the top).
// vividn, 2026-12-11: «datum v3.2.xxxx with the [beta] badge below it / then put the help button next
// to it», and the tabs a bar of destinations at a phone's foot, under the input bar, a rail down a wide
// screen's left, More always last.
//
// On a phone, top to bottom: the top bar, the dashboard, the input, the destinations, nothing between
// them and nothing past them. On a desktop the rail stands at the left of the dashboard and the input,
// under the top bar. Either way the dashboard is what the bars leave of the screen, and what opens from
// a bar stays on screen.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { ON_COLLECT, startApp, stopApp, withApp } from './support/app.mjs';
import { DESKTOP, chooseRoot, enterLayoutMode, layoutMenu, rootMenuButton, saveOpenTab } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const PHONE = { viewport: { width: 390, height: 844 }, device: { isMobile: true, hasTouch: true } };
const SIZES = [
	['a phone', PHONE, false],
	['a desktop', DESKTOP, true]
];

const TOP = 'header.top-bar';
const BAR = 'nav.root-bar';
const edges = (page, selector) =>
	page.locator(selector).first().evaluate((el) => {
		const { top, bottom, left, right } = el.getBoundingClientRect();
		return { top, bottom, left, right };
	});
const near = (a, b) => Math.abs(a - b) <= 0.5;

/** `selector` drawn whole inside the viewport. */
async function onScreen(page, selector, what) {
	await page.locator(selector).first().waitFor();
	const box = await edges(page, selector);
	const screen = await page.evaluate(() => ({ width: innerWidth, height: innerHeight }));
	assert.ok(
		box.top >= 0 && box.left >= 0 && box.bottom <= screen.height && box.right <= screen.width,
		`${what} is at ${JSON.stringify(box)} on ${JSON.stringify(screen)}`
	);
	return box;
}

const close = async (page, selector) => {
	await page.keyboard.press('Escape');
	await page.locator(selector).waitFor({ state: 'detached' });
};

for (const [name, size, rail] of SIZES) {
	describe(name, () => {
		test(rail ? 'the top bar over everything, the rail at the left of the panes and the input' : 'the top bar on the screen’s top, the destinations on its foot under the input', async () => {
			await withApp(async ({ page }) => {
				const screen = await page.evaluate(() => ({ width: innerWidth, height: innerHeight }));
				const [main, prompt, top, bar, pane] = await Promise.all(
					['main', '.prompt-bar', TOP, BAR, 'main section[data-title]'].map((s) => edges(page, s))
				);
				assert.ok(near(top.top, 0), `the top bar's top is ${top.top}`);
				assert.ok(near(main.top, top.bottom), `the dashboard starts at ${main.top}, the top bar ends at ${top.bottom}`);
				assert.ok(pane.top >= main.top - 0.5 && pane.bottom <= prompt.top + 0.5, `a pane is ${pane.top}–${pane.bottom}, the dashboard starts at ${main.top}, the input at ${prompt.top}`);
				assert.ok(near(main.bottom, prompt.top), `the dashboard ends at ${main.bottom}, the input bar starts at ${prompt.top}`);
				if (rail) {
					assert.ok(near(bar.left, 0) && near(bar.top, top.bottom) && near(bar.bottom, screen.height), `the rail is at ${JSON.stringify(bar)}`);
					assert.ok(near(main.left, bar.right) && near(prompt.left, bar.right), `the dashboard starts at ${main.left}, the input at ${prompt.left}, the rail ends at ${bar.right}`);
					assert.ok(near(prompt.bottom, screen.height), `the input bar's bottom ${prompt.bottom} is not the screen's ${screen.height}`);
				} else {
					assert.ok(near(prompt.bottom, bar.top), `the input bar ends at ${prompt.bottom}, the destinations start at ${bar.top}`);
					assert.ok(near(bar.bottom, screen.height) && near(bar.left, 0) && near(bar.right, screen.width), `the destinations are at ${JSON.stringify(bar)}`);
				}
			}, size);
		});

		test('the brand, then the help; the «⋯» stands between the middle two tabs, level with them (da_t8tn2xum)', async () => {
			await withApp(async ({ page }) => {
				await page.locator(`${BAR} [role="tab"]`).first().waitFor();
				const [brand, help, tabs, opener] = await Promise.all([
					edges(page, `${TOP} .brand`),
					edges(page, `${TOP} button.help`),
					page.locator(`${BAR} .tab`).evaluateAll((all) => all.map((t) => t.getBoundingClientRect().toJSON()).sort((a, b) => a.left - b.left || a.top - b.top)),
					edges(page, `${BAR} button.opener`)
				]);
				assert.ok(brand.right <= help.left, `brand ${brand.right}, help ${help.left}`);
				assert.ok(
					rail
						? opener.top >= tabs[2].bottom - 1 && opener.bottom <= tabs[3].top + 1 && near(opener.left, tabs[2].left)
						: opener.left >= tabs[2].right - 1 && opener.right <= tabs[3].left + 1 && near(opener.top, tabs[2].top),
					`«⋯» ${JSON.stringify(opener)} is not between ${JSON.stringify(tabs.slice(2, 4))}`
				);
			}, { ...size, home: ON_COLLECT });
		});

		test('each menu opens inside the viewport', async () => {
			await withApp(async ({ page }) => {
				await rootMenuButton(page).click();
				await onScreen(page, '[role="menu"]', 'the tab’s menu');
				await close(page, '[role="menu"]');

				await page.locator(`${BAR} button.opener`).click();
				await onScreen(page, '[role="menu"]', 'the chooser');
				await close(page, '[role="menu"]');

				await enterLayoutMode(page);
				await (await layoutMenu(page)).click();
				await onScreen(page, '[role="menu"]', 'the layout-mode menu');
			}, size);
		});
	});
}

/** The visible viewport `height` tall with no window resized, as a keyboard leaves it on iOS. */
const visible = (page, height) =>
	page.evaluate((height) => {
		Object.defineProperty(visualViewport, 'height', { configurable: true, get: () => height });
		visualViewport.dispatchEvent(new Event('resize'));
	}, height);

/** What a keyboard hides: the destinations, the middle's «⋯» and the wordmark. */
const under = (page) => page.locator(`${BAR} :is([role="tab"], .plus, .opener, .brand)`).filter({ visible: true }).count();
const CLOCK = `${BAR} .stamp`;
const INPUT = '.prompt-bar input';

// da_qk7ed55i, vividn, 2026-12-22: «can we hide all the stuff below the input bar (or rather clock) while the
// keyboard is open?»
for (const [os, shrink, full] of [
	['iOS, the visible viewport alone', visible, 844],
	['Android, the window too', (page, height) => page.setViewportSize({ width: 390, height }), 844]
])
	test(`a phone’s keyboard hides all but the clock and the date, and its going brings it back (${os})`, async () => {
		await withApp(async ({ page }) => {
			const cdp = await page.context().newCDPSession(page);
			await cdp.send('Emulation.setSafeAreaInsetsOverride', { insets: { bottom: 34 } });
			await until(() => edges(page, BAR), (box) => near(box.bottom, full - 34));
			const shown = await under(page);
			assert.ok(shown >= 8, `${shown} drawn with no keyboard`);

			await page.locator(INPUT).focus();
			await shrink(page, 480);
			await until(() => under(page), (n) => n === 0);
			const [top, prompt, bar, clock] = await Promise.all([TOP, '.prompt-bar', BAR, CLOCK].map((s) => edges(page, s)));
			assert.ok(near(top.top, 0), 'the top bar left the top');
			assert.ok(near(prompt.bottom, bar.top), 'the input is not on the clock’s room');
			assert.ok(near(bar.bottom, 480), `a band of ${480 - bar.bottom}px over the keyboard`);
			assert.ok(await page.locator(CLOCK).isVisible(), 'the clock went');
			// vividn, 2026-12-22: «keep all these bubbles visible please / just hide the tabs and db selector».
			assert.ok(await page.locator(`${BAR} .date`).isVisible(), 'the date went');
			const date = await edges(page, `${BAR} .date > button`);
			assert.ok(Math.abs(date.left - (clock.left - date.right)) <= 1, `the date is at ${date.left}–${date.right}, the clock starts at ${clock.left}`);
			assert.ok(Math.abs(clock.top + clock.bottom - date.top - date.bottom) <= 1, `the date is at ${JSON.stringify(date)}, the clock at ${JSON.stringify(clock)}`);
			assert.ok(clock.bottom <= 480.5 && bar.bottom - clock.bottom < 4, `the clock ends at ${clock.bottom}`);

			await page.locator(INPUT).blur();
			await shrink(page, full);
			await until(() => under(page), (n) => n === shown);
			assert.ok(near((await edges(page, BAR)).bottom, full - 34));
		}, { ...PHONE, home: ON_COLLECT });
	});

test('focusing the input hides nothing on a phone with no keyboard, nor on a small desktop window made shorter', async () => {
	for (const [size, height] of [[PHONE, 744], [{ viewport: PHONE.viewport }, 480]])
		await withApp(async ({ page }) => {
			const shown = await until(() => under(page), (n) => n >= 8);
			await page.locator(INPUT).focus();
			await visible(page, height);
			await until(() => edges(page, BAR), (box) => near(box.bottom, height));
			assert.equal(await under(page), shown);
		}, { ...size, home: ON_COLLECT });
});

test('focusing the input on a desktop hides nothing', async () => {
	await withApp(async ({ page }) => {
		const shown = await until(() => under(page), (n) => n >= 6);
		await page.locator(INPUT).focus();
		// Tall enough for the rail's six, its middle and the brand.
		await visible(page, 500);
		await until(() => edges(page, '.shell'), (box) => near(box.bottom, 500));
		assert.equal(await under(page), shown);
	}, { ...DESKTOP, home: ON_COLLECT });
});

// da_768vsrv1, vividn, 2026-12-22: «can we make the tab bar curves an S curve, so it goes down reasonably fast after
// the db selector … so that the button shape seems to match the curve exactly». da_k6s1nekc, the same day: «let's
// make the s about twice as steep, let's have only on the bottom too. so the upper curve is just flat».
const SIX = ['welcome', 'fieldlist', 'collect', 'analyze', 'sync', 'dayview'];
for (const width of [375, 390]) {
	test(`at ${width}: the bar’s top is flat, its foot flat over the brand and lower at its ends by a short S, and each tab is what is between the two`, async () => {
		await withApp(async ({ page }) => {
			await page.locator(`${BAR} .tab`).nth(5).waitFor();
			const seen = await page.evaluate((BAR) => {
				// The two drawn lines, on the screen.
				const drawn = [...document.querySelectorAll(`${BAR} .arch path`)].flatMap((path) => {
					const at = path.getScreenCTM();
					const length = path.getTotalLength();
					return Array.from({ length: 4001 }, (_, k) => path.getPointAtLength((length * k) / 4000).matrixTransform(at));
				});
				const lines = (x) => {
					const ys = drawn.filter((p) => Math.abs(p.x - x) < 0.3).map((p) => p.y);
					return [Math.min(...ys), Math.max(...ys)];
				};
				// A tab's shape at `x`: where a point is in it, its cut and its box together.
				const shape = (tab, x) => {
					const ys = [];
					for (let y = innerHeight - 120; y < innerHeight; y += 0.25) if (document.elementsFromPoint(x, y).includes(tab)) ys.push(y);
					return [ys[0], ys.at(-1)];
				};
				const tabs = [...document.querySelectorAll(`${BAR} .tab`)].map((tab) => {
					const { left, right } = tab.getBoundingClientRect();
					return [left + 0.5, left + (right - left) / 4, (left + right) / 2, right - (right - left) / 4, right - 0.5].map((x) => ({ x, tab: shape(tab, x), line: lines(x) }));
				});
				const brand = document.querySelector(`${BAR} .brand-block`).getBoundingClientRect();
				// Where the left S is between a twentieth and all but a twentieth of the way down, of the bar's width.
				const foot = [...Array(innerWidth / 2 - 8 | 0).keys()].map((k) => [k + 6, lines(k + 6)[1]]);
				const [low, high] = [foot[0][1], foot.at(-1)[1]];
				const slope = foot.filter(([, y]) => y < low - (low - high) / 20 && y > high + (low - high) / 20).length / (innerWidth - 8);
				return { tabs, slope, over: [brand.left, (brand.left + brand.right) / 2, brand.right].map(lines), ends: [5, innerWidth - 5].map(lines) };
			}, BAR);
			assert.equal(seen.tabs.length, 6);
			const off = seen.tabs.flatMap((points, tab) => points.filter((p) => !p.line.every((y, k) => Math.abs(y - p.tab[k]) <= 1)).map((p) => ({ tab, ...p })));
			assert.deepEqual(off, [], 'a tab’s edge is off the drawn line');
			for (const k of [0, 1]) {
				const [left, middle, right] = seen.over.map((l) => l[k]);
				assert.ok(Math.abs(left - middle) <= 1 && Math.abs(right - middle) <= 1, `not flat over the brand: ${[left, middle, right]}`);
				for (const end of seen.ends)
					assert.ok(k ? end[k] > middle + 10 : Math.abs(end[k] - middle) <= 0.5, `line ${k}: the bar's end is at ${end[k]}, its middle at ${middle}`);
			}
			// 0.073 as drawn; twice that before da_k6s1nekc.
			assert.ok(seen.slope > 0.05 && seen.slope < 0.1, `the S is ${seen.slope} of the bar wide`);
		}, { ...PHONE, viewport: { width, height: 812 }, home: { names: SIX.slice(0, 5), active: 0, temp: null } });
	});
}

test('a two-line name stands whole in its place, over the foot', async () => {
	await withApp(async ({ page }) => {
		await page.locator(`${BAR} .tab .word`).nth(5).waitFor();
		const cut = await page.evaluate((BAR) => {
			const words = [...document.querySelectorAll(`${BAR} .tab .word`)];
			for (const word of words) word.textContent = 'Morning pages';
			return words.flatMap((word, tab) => {
				const range = document.createRange();
				range.selectNodeContents(word);
				const rects = [...range.getClientRects()];
				const corners = rects.flatMap((r) => [[r.left + 1, r.bottom - 1], [r.right - 1, r.bottom - 1]]);
				const out = corners.filter(([x, y]) => !document.elementsFromPoint(x, y).includes(word.closest('.tab')));
				return rects.length === 2 && out.length === 0 ? [] : [{ tab, lines: rects.length, out }];
			});
		}, BAR);
		assert.deepEqual(cut, []);
	}, { ...PHONE, viewport: { width: 375, height: 812 }, home: { names: SIX, active: 0, temp: null } });
});

// vividn, 2026-12-22: «make the clock just a little bit bigger. to the left of the clock, show the iso date as
// another similarly drawn bubble».
for (const width of [320, 375, 390]) {
	test(`at ${width}: the ISO date is a bubble left of a bigger clock, both on screen and clear of the input`, async () => {
		await withApp(async ({ page }) => {
			await page.evaluate(() => window.datum.bar.setPills([{ id: 'when', text: '-t 09:00', kind: 'time' }]));
			await page.locator('.prompt-bar .pill').waitFor();
			const seen = await page.evaluate((BAR) => {
				const clock = document.querySelector(`${BAR} .stamp`);
				const date = document.querySelector(`${BAR} .date > button`);
				const box = (el) => el.getBoundingClientRect().toJSON();
				const face = (el) => (({ backgroundColor, color, outline, borderRadius, fontFamily }) => ({ backgroundColor, color, outline, borderRadius, fontFamily }))(getComputedStyle(el));
				const d = new Date();
				return {
					reads: date.textContent,
					today: [d.getFullYear(), d.getMonth() + 1, d.getDate()].map((n) => String(n).padStart(2, '0')).join('-'),
					clock: box(clock),
					date: box(date),
					faces: [face(date), face(clock)],
					pill: box(document.querySelector('.prompt-bar .pill')),
					size: parseFloat(getComputedStyle(clock).fontSize) / parseFloat(getComputedStyle(document.documentElement).fontSize)
				};
			}, BAR);
			const say = JSON.stringify(seen);
			assert.equal(seen.reads, seen.today);
			assert.deepEqual(seen.faces[0], seen.faces[1], 'the two bubbles are drawn differently');
			assert.ok(seen.date.left >= 0 && seen.clock.right <= width, `off the screen: ${say}`);
			// da_utq2we9i, vividn: «evenly space these bubbles».
			assert.ok(Math.abs(seen.date.left - (seen.clock.left - seen.date.right)) <= 1, `not evenly spaced: ${say}`);
			assert.ok(Math.abs(seen.clock.top + seen.clock.bottom - seen.date.top - seen.date.bottom) <= 1, `not level: ${say}`);
			assert.ok(seen.size > 1.05, `the clock is ${seen.size}rem`);
			assert.ok(seen.pill.bottom <= seen.clock.top, `the clock is over the pill: ${say}`);
		}, { ...PHONE, viewport: { width, height: 700 } });
	});
}
