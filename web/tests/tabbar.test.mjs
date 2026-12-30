// THE TOP BAR AND THE BAR OF DESTINATIONS (da_ny50xf4t, which supersedes da-mt32t's tab bar at the top).
// vividn, 2026-12-11: «datum v3.2.xxxx with the [beta] badge below it / then put the help button next
// to it», and the tabs a bar of destinations at a phone's foot, under the input bar, a rail down a wide
// screen's left, More always last.
//
// On a phone, top to bottom: the top bar, the dashboard with the rough patch at its foot, the time controls, the input, the last command's strip, the
// destinations, the brand (da_wf1dkjjt, da_su5inevc), nothing between them and nothing past them. On a desktop the rail stands at the left of the dashboard and the input,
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
					const [widgets, patch, time, input, strip, tab, brand] = await Promise.all(
						['main .tab-body:not(.behind) .cell:last-child', '.swipe-strip', '.time-row', '.prompt-bar .section.input', '.last-strip', `${BAR} .tab`, `${BAR} .brand-block`].map((s) => edges(page, s))
					);
					const rows = { widgets, patch, time, input, strip, tab, brand };
					assert.ok(near(strip.top, prompt.bottom) && near(strip.bottom, bar.top), `the input bar ends at ${prompt.bottom}, the destinations start at ${bar.top}: ${JSON.stringify(rows)}`);
					for (const [above, below] of [[widgets, patch], [patch, time], [time, input], [input, strip], [strip, tab], [tab, brand]])
						assert.ok(above.bottom <= below.top + 0.5, `out of order: ${JSON.stringify(rows)}`);
					assert.ok(near(bar.bottom, screen.height) && near(bar.left, 0) && near(bar.right, screen.width), `the destinations are at ${JSON.stringify(bar)}`);
				}
			}, { ...size, home: ON_COLLECT });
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

test('on a phone the modify toolbar covers the input bar, the strip under it and the destinations', async () => {
	await withApp(async ({ page }) => {
		const [prompt, bar] = await Promise.all(['.prompt-bar', BAR].map((s) => edges(page, s)));
		await enterLayoutMode(page);
		await page.locator('.modify-bar').waitFor();
		const tools = await edges(page, '.modify-bar');
		assert.ok(near(tools.top, prompt.top) && near(tools.bottom, bar.bottom), `the toolbar is ${JSON.stringify(tools)}, the input ${JSON.stringify(prompt)}, the destinations ${JSON.stringify(bar)}`);
	}, { ...PHONE, home: ON_COLLECT });
});

/** The visible viewport `height` tall with no window resized, as a keyboard leaves it on iOS. */
const visible = (page, height) =>
	page.evaluate((height) => {
		Object.defineProperty(visualViewport, 'height', { configurable: true, get: () => height });
		visualViewport.dispatchEvent(new Event('resize'));
	}, height);

/** What a keyboard hides: the destinations, the middle's «⋯» and the wordmark. */
const under = (page) => page.locator(`${BAR} :is([role="tab"], .plus, .opener, .brand)`).filter({ visible: true }).count();
const ROW = '.time-row';
const INPUT = '.prompt-bar input';

// da_qk7ed55i, vividn, 2026-12-22: «can we hide all the stuff below the input bar (or rather clock) while the
// keyboard is open?», and «keep all these bubbles visible please / just hide the tabs and db selector».
for (const [os, shrink, full] of [
	['iOS, the visible viewport alone', visible, 844],
	['Android, the window too', (page, height) => page.setViewportSize({ width: 390, height }), 844]
])
	test(`a phone’s keyboard hides the tabs and the brand, keeps the time controls, and its going brings them back (${os})`, async () => {
		await withApp(async ({ page }) => {
			const cdp = await page.context().newCDPSession(page);
			await cdp.send('Emulation.setSafeAreaInsetsOverride', { insets: { bottom: 34 } });
			await until(() => edges(page, BAR), (box) => near(box.bottom, full - 34));
			const shown = await under(page);
			assert.ok(shown >= 8, `${shown} drawn with no keyboard`);

			await page.locator(INPUT).focus();
			await shrink(page, 480);
			await until(() => under(page), (n) => n === 0);
			const [top, prompt, strip] = await Promise.all([TOP, '.prompt-bar', '.last-strip'].map((s) => edges(page, s)));
			assert.ok(near(top.top, 0), 'the top bar left the top');
			assert.ok(near(prompt.bottom, strip.top) && near(strip.bottom, 480), `a band of ${480 - strip.bottom}px over the keyboard`);
			for (const bubble of ['.date > button', '.stamp', '.dur']) await onScreen(page, `${ROW} ${bubble}`, bubble);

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

// da_wf1dkjjt, vividn, 2026-12-23: «make all the tabs in the root bar now just level there doesn't need to be any
// cuve anymore», the db selector moved to the left below them.
const SIX = ['welcome', 'fieldlist', 'collect', 'analyze', 'sync', 'dayview'];
for (const width of [360, 390]) {
	test(`at ${width}: every tab is level, one height, and the brand is a small-cornered box at the left under them, as wide as its name asks`, async () => {
		await withApp(async ({ page }) => {
			await page.locator(`${BAR} .tab`).nth(5).waitFor();
			const seen = await page.evaluate((BAR) => {
				const box = (el) => el.getBoundingClientRect().toJSON();
				const brand = document.querySelector(`${BAR} .brand-block`);
				return {
					tabs: [...document.querySelectorAll(`${BAR} :is(.tab, .opener)`)].map(box),
					clips: [...document.querySelectorAll(`${BAR} .tab`)].map((t) => getComputedStyle(t).clipPath),
					brand: box(brand),
					name: box(brand.querySelector('.brand')),
					radius: parseFloat(getComputedStyle(brand).borderRadius)
				};
			}, BAR);
			const say = JSON.stringify(seen);
			assert.equal(seen.tabs.length, 7);
			for (const tab of seen.tabs) assert.ok(near(tab.top, seen.tabs[0].top) && near(tab.bottom, seen.tabs[0].bottom), `not level: ${say}`);
			assert.deepEqual([...new Set(seen.clips)], ['none']);
			assert.ok(seen.brand.left <= 12 && seen.brand.top >= seen.tabs[0].bottom, `not at the left under the tabs: ${say}`);
			assert.ok(seen.brand.width < width / 4 && seen.name.left - seen.brand.left < 16 && seen.brand.right - seen.name.right < 16, `wide of its name: ${say}`);
			assert.ok(seen.radius <= 4, say);
		}, { ...PHONE, viewport: { width, height: 812 }, home: { names: SIX.slice(0, 5), active: 0, temp: null } });
	});
}

test('at 360×640 the now strip stands whole in its pane, and a tab is still 44px tall', async () => {
	await withApp(async ({ page }) => {
		const strip = page.locator('section.pane[data-title="nowview"]');
		await until(
			() => strip.evaluate((pane) => Math.max(...[...pane.querySelectorAll('svg')].map((s) => s.getBoundingClientRect().bottom)) - pane.getBoundingClientRect().bottom),
			(over) => over <= 0
		);
		const tab = await page.locator(`${BAR} .tab`).first().boundingBox();
		assert.ok(tab.height >= 44, `a tab is ${tab.height}px tall`);
	}, { ...PHONE, viewport: { width: 360, height: 640 }, home: ON_COLLECT });
});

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

// Pixels, at a phone's density: `scrollHeight` leaves out what stands above the box, and at 1x the cut doesn't show.
test('no tab’s word has its top cut (da_6hi3u1wj)', async () => {
	await withApp(async ({ page }) => {
		const words = page.locator(`${BAR} .tab .word`);
		await words.nth(5).waitFor();
		const cut = [];
		for (const word of await words.all()) {
			const { x, y, width, height } = await word.boundingBox();
			const shot = () => page.screenshot({ animations: 'disabled', clip: { x, y: y - 2, width, height } });
			const clipped = await shot();
			await word.evaluate((el) => (el.style.overflow = 'visible'));
			if (!clipped.equals(await shot())) cut.push(await word.textContent());
		}
		assert.deepEqual(cut, []);
	}, { ...PHONE, device: { ...PHONE.device, deviceScaleFactor: 3 }, home: { names: SIX, active: 0, temp: null } });
});

for (const width of [375, 390, 430]) {
	test(`at ${width}px the tutorial’s «Conclusion» is whole in its tab (da_nkwc5fw1)`, async () => {
		await withApp(async ({ page }) => {
			const words = page.locator(`${BAR} .tab .word`);
			await words.filter({ hasText: 'Conclusion' }).waitFor();
			// Until: a tab is narrower while it slides in.
			await until(
				() => words.evaluateAll((all) => all.filter((w) => w.scrollWidth > w.clientWidth || w.scrollHeight > w.clientHeight).map((w) => w.textContent)),
				(cut) => cut.length === 0
			);
		}, { ...PHONE, viewport: { width, height: 812 }, query: '?db=tutorial' });
	});
}

// vividn, 2026-12-22: «make the clock just a little bit bigger. to the left of the clock, show the iso date as
// another similarly drawn bubble».
for (const width of [320, 375, 390]) {
	test(`at ${width}: the ISO date is a bubble left of a bigger clock, both on screen and over the input`, async () => {
		await withApp(async ({ page }) => {
			await page.evaluate(() => window.datum.bar.setPills([{ id: 'when', text: '-t 09:00', kind: 'time' }]));
			await page.locator('.prompt-bar .pill').waitFor();
			const seen = await page.evaluate((ROW) => {
				const clock = document.querySelector(`${ROW} .stamp`);
				const date = document.querySelector(`${ROW} .date > button`);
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
			}, ROW);
			const say = JSON.stringify(seen);
			assert.equal(seen.reads, seen.today);
			assert.deepEqual(seen.faces[0], seen.faces[1], 'the two bubbles are drawn differently');
			assert.ok(seen.date.left >= 0 && seen.clock.right <= width, `off the screen: ${say}`);
			// da_utq2we9i, vividn: «evenly space these bubbles».
			assert.ok(Math.abs(seen.date.left - (seen.clock.left - seen.date.right)) <= 1, `not evenly spaced: ${say}`);
			assert.ok(Math.abs(seen.clock.top + seen.clock.bottom - seen.date.top - seen.date.bottom) <= 1, `not level: ${say}`);
			assert.ok(seen.size > 1.05, `the clock is ${seen.size}rem`);
			assert.ok(seen.clock.bottom <= seen.pill.top, `the clock is not over the pill: ${say}`);
		}, { ...PHONE, viewport: { width, height: 700 } });
	});
}
