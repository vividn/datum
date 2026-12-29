// The swipe, whole (da-kcmp): whose a gesture is, and what it looks like.
//
// vividn, on the deployed build: "let's add smooth swipe animations when
// swiping between tabs, and also allow swiping between tabs at the root
// level (so between layouts). Some widgets allow scrolling horizontally or
// vertically, so they should get precedence, but when they reach the end
// then allow swiping. Or always allow swiping when swiping in the margins
// or along the frame."
//
// So there are four claims to hold, and each is a test below: the ROOT
// swipes between layouts; a SCROLLER keeps the gesture only while it can
// still go the finger's way; the INNERMOST frame that can move takes it
// and a frame on its last tab lets it through; and the content MOVES with
// the finger and slides the rest of the way on release.
//
// Every case is a real touch through CDP (`swipe`, support/layout.mjs) on
// Playwright's iPhone 12 profile, and every one that swipes over a widget
// pins that widget's scroll first (`scrollX`): the rule under test is
// about where a scroller IS, so a test that left it wherever the widget
// happened to draw it would be asserting about the widget.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { sharedApp, startApp, stopApp, withApp } from './support/app.mjs';
import {
	PHONE,
	activeTab,
	addTab,
	atRest,
	bar,
	placeBar,
	fill,
	manage,
	maximizeButton,
	pane,
	pastTheWindow,
	rested,
	rootTab,
	settingsDoor,
	scrollX,
	settled,
	swipe,
	swipeOver,
	titles,
	widgetPane
} from './support/layout.mjs';
import { FRAME_MS, liftFinger, touchDrag } from './support/pans.mjs';
import { until } from './support/until.mjs';
import { unfold } from './support/bar.mjs';
import { FIRST_TABS } from '../src/lib/layout/firstTabs.ts';

before(startApp);
after(stopApp);

// ONE phone app for the tests that start from `main` alone or from a draft
// of it (da-6b3dj, sharedApp in support/app.mjs): `solo` puts `main` back
// after a swipe moved its tabs. What still opens an app of its own starts
// with a second layout open (`twoLayouts`, which `solo` would close), or on
// another screen or with reduced motion.
const phone = sharedApp(PHONE);

/** This device's open layouts: `main` in front, the built-in `tail` behind it. */
const twoLayouts = (context) =>
	context.addInitScript(
		(json) => localStorage.setItem('datum.layout.root.v1', json),
		JSON.stringify({ names: ['main', 'tail'], active: 0 })
	);

/** The layout in front, as the root bar holds it: by its name, which a destination's word is not (da_ny50xf4t). */
const shown = (page) => page.locator('.root-bar [role="tab"][aria-selected="true"]').getAttribute('data-layout');

/**
 * Report every transform the strip in the content box `locator` takes
 * from now on.
 *
 * The motion is over in 150ms, so a test that reads the transform after
 * the swipe is a test of how fast the runner is. The box is watched
 * instead — its tab in front takes an inline transform while the box is
 * `moving` (da-24fgb, da-7etnf), and none otherwise — and what it took is
 * read once the tab has landed.
 */
const watch = (locator) =>
	locator.evaluate((el) => {
		window.__transforms = [];
		window.__boxStyles = new Set([el.style.cssText]);
		const front = () => el.querySelector(':scope > .tab-body:not(.behind)')?.style.transform ?? '';
		new MutationObserver(() => {
			window.__transforms.push(el.classList.contains('moving') ? front() : '');
			window.__boxStyles.add(el.style.cssText);
		}).observe(el, {
			attributes: true,
			attributeFilter: ['style', 'class'],
			subtree: true
		});
	});
const moved = async (page) => (await page.evaluate(() => window.__transforms ?? [])).filter(Boolean);

/**
 * The CLI widget, scrolling sideways: a `tail` of a sixty-character
 * field name printed into it.
 *
 * The finger has to start over a scroller for this to be a test of
 * anything. A widget with nothing to scroll was always the root's — it
 * is a widget whose body is WIDER than its box that made the root's
 * swipe dead on a phone, since every pane's body scrolls and a picture
 * arriving is briefly wider than the box it is drawn for.
 */
async function wideRepl(app) {
	await app.submit(`occur ${'x'.repeat(60)}`);
	await app.submit('tail');
	const body = pane(app.page, 'repl').locator('.body:not(.behind .body)');
	assert.ok(
		await body.evaluate((el) => el.scrollWidth > el.clientWidth),
		'the CLI widget does not scroll sideways — this case needs a wider line'
	);
	return body;
}

// vividn, 2026-10-30: «the space between the output section and the
// bottommost widget be the dedicated intertab swiping space» (da-k5kwu).
describe('the swipe strip', () => {
	const STRIP = '.swipe-strip';
	/** A wide touch screen, whose output tab stands in the strip; a phone's is in a strip of its own (da_su5inevc). */
	const TABLET = { ...PHONE, viewport: { width: 744, height: 900 }, resize: true };
	/** PaneFrame's `STRIP_REACH_PX`. */
	const STRIP_REACH = 16;
	const box = (page, selector) => page.locator(selector).boundingBox();

	/** The output open or shut, as Open CLI's column says it. */
	const opened = (page, open) => page.locator('.prompt-bar .ends').waitFor({ state: open ? 'attached' : 'detached' });

	/** Close the bar, and wait for it to get there: the last command's words then, at rest in the strip. */
	const closeBar = async (page) => {
		await page.locator('.prompt-bar input').press('PageDown');
		await opened(page, false);
		await page.locator('.prompt-bar .section.output').waitFor({ state: 'detached' });
		// A phone's sweeps in with the answer (da_s9g93cv5).
		const tab = page.getByRole('button', { name: 'show the output' });
		if (await tab.count()) await rested(page, tab);
		return tab;
	};

	test('stands between the widgets and the time controls (da_su5inevc), says nothing at rest, and a swipe from it moves the tab', async () => {
		await withApp(
			async ({ page }) => {
				assert.equal(await shown(page), 'main');
				const [strip, bar] = await Promise.all([STRIP, '.prompt-bar'].map((s) => box(page, s)));
				assert.ok(Math.abs(strip.height - 24) <= 1, `the strip is ${strip.height}px tall`);
				assert.equal(strip.width, bar.width, 'edge to edge');
				assert.ok(Math.abs(strip.y + strip.height - bar.y) <= 0.5, `the strip ends at ${strip.y + strip.height}, the bar starts at ${bar.y}`);
				assert.equal((await page.locator(STRIP).textContent()).trim(), '', 'the strip has words at rest');
				const y = strip.y + strip.height / 2;
				await swipe(page, 230, y, -220, 0);
				await until(() => shown(page), (name) => name === 'tail');
				await pastTheWindow(page);
				await swipe(page, 60, y, 220, 0);
				await until(() => shown(page), (name) => name === 'main');
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	});

	test('a swipe from it moves the tab with the root scrolled, and a maximized pane stops above the bar', async () => {
		await withApp(
			async ({ page }) => {
				const strip = await box(page, STRIP);
				await page.locator('.root > .content').evaluate((el) => {
					el.firstElementChild.style.minHeight = '2000px';
					el.scrollTop = 300;
				});
				const still = await box(page, STRIP);
				assert.deepEqual(still, strip, 'the strip scrolled with the page');
				const taken = await page.evaluate(({ x, y }) => !!document.elementFromPoint(x, y)?.closest('.swipe-strip'), { x: 195, y: strip.y + 2 });
				assert.ok(taken, 'what scrolled lies over the strip');
				await page.locator('.root > .content').evaluate((el) => {
					el.firstElementChild.style.minHeight = '';
					el.scrollTop = 0;
				});
				await page.locator('.cell.collect').getByRole('button', { name: /^maximize/ }).click();
				const [big, bar] = await Promise.all([box(page, 'section.big'), box(page, '.prompt-bar')]);
				assert.ok(big.y + big.height <= bar.y + 1, `the big pane ends at ${big.y + big.height}, the bar starts at ${bar.y}`);
				await swipe(page, 230, strip.y + strip.height / 2, -220, 0);
				await until(() => shown(page), (name) => name === 'tail');
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	});

	// vividn, 2026-12-15: «yes it should be on the swipe strip», «yes by axis sounds right» (da_u6ng35af).
	test('closed, a swipe across the output tab moves the root tab, as beside it', async () => {
		await withApp(
			async ({ page, submit }) => {
				await submit('occur coffee');
				const handle = await closeBar(page);
				const [strip, tab] = await Promise.all([box(page, STRIP), handle.boundingBox()]);
				const y = strip.y + strip.height / 2;
				// At the left edge since da_yzp8l5zj.
				assert.ok(Math.abs(tab.x - strip.x) <= 1 && tab.x + tab.width < 370, `the tab spans ${tab.x}..${tab.x + tab.width}`);
				await swipe(page, 380, y, -200, 0);
				await until(() => shown(page), (name) => name === 'tail');
				await pastTheWindow(page);
				await swipe(page, tab.x + 8, y, 220, 0);
				await until(() => shown(page), (name) => name === 'main');
			},
			{ ...TABLET, prepare: twoLayouts }
		);
	});

	test('on a phone a swipe across the last command, under the input, moves no tab and opens nothing (da_su5inevc)', async () => {
		await withApp(
			async ({ page, submit }) => {
				await submit('occur coffee');
				const tab = await (await closeBar(page)).boundingBox();
				await swipe(page, tab.x + tab.width - 8, tab.y + tab.height / 2, -90, 0);
				await swipe(page, 380, tab.y + tab.height / 2, -200, 0);
				await rested(page, page.locator('.root > .content'));
				assert.equal(await shown(page), 'main');
				assert.equal(await page.locator('.prompt-bar .section.output').count(), 0, 'it opened the output');
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	});

	// vividn, 2026-12-24: «it might be to easy to accidnetally grab the time control and swipe that instead» (da_su5inevc).
	for (const width of [360, 390])
		test(`at ${width}: a swipe is what it started on's, the patch's page or the clock's time, though it ends over the other`, async () => {
			await withApp(
				async ({ page }) => {
					const clock = '.time-row [data-time-bubble]';
					const strip = await box(page, STRIP);
					assert.ok(Math.abs(strip.height - 29) <= 1, `the strip is ${strip.height}px tall`);
					const time = await box(page, clock);
					const [patch, row] = [strip.y + strip.height / 2, time.y + time.height / 2];
					const x = width / 2;
					const clear = await page.evaluate(([x, top, foot]) => {
						let n = 0;
						for (let y = Math.ceil(top); y < foot; y++) if (document.elementFromPoint(x, y)?.closest('.swipe-strip')) n++;
						return n;
					}, [x, strip.y, time.y]);
					assert.ok(clear >= 23, `${clear}px of the patch over the clock are its own`);
					const pills = () => page.evaluate(() => window.datum.bar.pills().map((p) => p.text));

					await swipe(page, x, row, -100, patch - row);
					await page.locator(`${clock}.set`).waitFor();
					assert.match((await pills()).join(), /^-t /);
					assert.equal(await shown(page), 'main', 'a drag of the clock moved the tab');

					const before = await pills();
					await swipe(page, x, patch, -150, row - patch);
					await until(() => shown(page), (name) => name === 'tail');
					assert.deepEqual(await pills(), before, 'a swipe on the patch moved the time');
				},
				{ ...PHONE, viewport: { width, height: 740 }, resize: true, prepare: twoLayouts }
			);
		});

	// vividn, 2026-12-21: «on firefox pwa … (maybe because it is significantly zoomed out), it is really easy to
	// accidentally open the ouput bar when swiping between tabs on the rough patch» (da_2q12legr). Zoomed out, a
	// thumb's first wobble is many CSS px: here it goes 12px up before it goes across, inside the rough patch.
	test('zoomed out, a swipe across the output tab that wobbles up first moves the root tab and leaves the output shut', async () => {
		await withApp(
			async ({ page, submit }) => {
				await submit('occur coffee');
				const handle = await closeBar(page);
				const [strip, tab] = await Promise.all([box(page, STRIP), handle.boundingBox()]);
				const [x, y] = [tab.x + tab.width - 10, strip.y + strip.height - 4];
				const cdp = await page.context().newCDPSession(page);
				const touch = (type, points) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: points });
				await touch('touchStart', [{ x, y }]);
				for (const [dx, dy] of [[-2, -6], [-4, -12], [-10, -13], [-40, -13], [-90, -14], [-150, -14], [-200, -15]])
					await touch('touchMove', [{ x: x + dx, y: y + dy }]);
				await touch('touchEnd', []);
				await cdp.detach();
				await until(() => shown(page), (name) => name === 'tail');
				await rested(page, page.locator('.prompt-bar'));
				assert.equal(await page.getByRole('button', { name: 'show the output' }).count(), 1, 'the swipe opened the output');
			},
			{ ...TABLET, device: { ...PHONE.device, deviceScaleFactor: 0.5 }, prepare: twoLayouts }
		);
	});

	test('on a phone the output tab is its strip’s height, and its word fits in it', async () => {
		await withApp(
			async ({ page, submit }) => {
				await page.locator('.prompt-bar input').press('PageDown');
				await submit('occur alfa , switch mood happy');
				await page.waitForFunction(() => /mood/.test(document.querySelector('.reopen .said')?.textContent));
				const seen = await page.evaluate(() => {
					const tab = document.querySelector('.reopen');
					// The line's own box, which cuts what does not fit (da_u6ng35af).
					const [t, w] = [tab.getBoundingClientRect(), tab.querySelector('.said').getBoundingClientRect()];
					return { height: t.height === document.querySelector('.last-strip').getBoundingClientRect().height, font: parseFloat(getComputedStyle(tab).fontSize), inside: w.left >= t.left && w.right <= t.right && w.top >= t.top && w.bottom <= t.bottom };
				});
				assert.deepEqual(seen, { height: true, font: 0.91 * 16, inside: true });
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	});

	test('a drag up on the output tab opens the output, one down on the output shuts it, and neither reloads', async () => {
		await withApp(
			async (app) => {
				const { page, submit } = app;
				await submit('occur coffee');
				const show = await closeBar(page);
				await mark(page);
				const from = async (tab) => {
					const b = await tab.boundingBox();
					return [b.x + b.width / 2, b.y + b.height / 2];
				};
				await swipe(page, ...(await from(show)), 0, -40);
				await opened(page, true);
				assert.equal(await shown(page), 'main', 'a drag up the tab moved the root tab');
				await until(() => page.locator('.prompt-bar .section.output').boundingBox(), (b) => b && b.height > 40);
				await swipe(page, ...(await from(page.locator('.prompt-bar .section.output'))), 0, 70);
				await opened(page, false);
				await stillHere(app, 'a drag on the tab reloaded', '.prompt-bar');
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	});

	// vividn, 2026-12-22: «sometimes the output section opens by accident. I would only open the output section with a
	// very clear up swipe» (da_esg5w8hb): `OUTPUT_SWIPE_DEG` (#lib/grip.ts), 20 degrees from vertical.
	test('only a swipe close to vertical opens or closes the output, and on a phone a sideways one is nothing', async () => {
		await withApp(
			async ({ page, submit }) => {
				await submit('occur coffee');
				const show = await closeBar(page);
				const output = page.locator('.prompt-bar .section.output');
				/** A swipe of `px` from `[x, y]`, `deg` from straight up (from straight down, `px` negative). */
				const lean = (at, deg, px) => {
					const a = (deg * Math.PI) / 180;
					return swipe(page, ...at, Math.round(-Math.abs(px) * Math.sin(a)), Math.round(-px * Math.cos(a)));
				};
				const tab = await show.boundingBox();
				const onTab = [tab.x + 135, tab.y + tab.height / 2];
				const input = await box(page, '.prompt-bar .section.input');
				const onInput = [input.x + input.width / 2, input.y + input.height / 2];

				for (const [where, at] of [['tab', onTab], ['input', onInput]]) {
					await lean(at, 30, 120);
					await rested(page, page.locator('.prompt-bar .section.input'));
					assert.equal(await output.count(), 0, `30 degrees from vertical on the ${where} opened the output`);
					await lean(at, 10, 60);
					await opened(page, true);
					await rested(page, output);
					const open = await output.boundingBox();
					const onOutput = [open.x + open.width / 2, open.y + open.height * 0.7];
					await lean(onOutput, 30, -80);
					await rested(page, output);
					assert.equal((await output.boundingBox()).height, open.height, '30 degrees from vertical moved the open output');
					await lean(onOutput, 10, -80);
					await opened(page, false);
					await until(() => output.count(), (n) => n === 0);
				}
				assert.equal(await shown(page), 'main', 'a swipe up or down moved the root tab');

				await lean(onTab, 60, 130);
				await rested(page, page.locator('.root > .content'));
				assert.equal(await shown(page), 'main', 'a swipe on the last command moved the tab');
				assert.equal(await output.count(), 0, '60 degrees from vertical opened the output');
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	});

	test('a short phone keeps the strip whole, and it still swipes', async () => {
		await withApp(
			async ({ page }) => {
				const strip = await box(page, STRIP);
				assert.ok(Math.abs(strip.height - 24) <= 1, `the strip is ${strip.height}px tall at 412×563`);
				await swipe(page, 250, strip.y + strip.height / 2, -220, 0);
				await until(() => shown(page), (name) => name === 'tail');
			},
			{ ...PHONE, viewport: { width: 412, height: 563 }, resize: true, prepare: twoLayouts }
		);
	});

	// vividn, 2026-10-31 (da-sz4f6), and what follows; gone 2026-12-17 (da_gtzitng3), back 2026-12-19 (da_yzp8l5zj).
	test('a tap shows the words in white, they fade, and the tab stays', async () => {
		await withApp(
			async ({ page }) => {
				const strip = await box(page, STRIP);
				await page.touchscreen.tap(300, strip.y + strip.height / 2);
				const words = page.locator(`${STRIP} .told`);
				await words.waitFor();
				assert.equal(await words.evaluate((el) => getComputedStyle(el).color), 'rgb(255, 255, 255)');
				assert.equal(await words.evaluate((el) => getComputedStyle(el).animationName.includes('told-fade')), true, 'nothing fades them');
				await words.waitFor({ state: 'detached' });
				assert.equal(await shown(page), 'main', 'a tap moved the tab');
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	});

	/** After a tap on the bare strip, right of the last command where that shows: the words drawn, and whether they lie clear of it. */
	async function toldBeside(page) {
		const strip = await box(page, STRIP);
		const x = await page.evaluate(() => Math.min(innerWidth - 2, (document.querySelector('.reopen')?.getBoundingClientRect().right ?? 100) + 4));
		await page.touchscreen.tap(x, strip.y + strip.height / 2);
		await page.locator(`${STRIP} .free`).waitFor();
		return page.evaluate(() => {
			const shows = (el) => el.getClientRects().length > 0;
			const told = document.querySelector('.swipe-strip .told');
			const last = document.querySelector('.reopen')?.getBoundingClientRect();
			const strip = document.querySelector('.swipe-strip').getBoundingClientRect();
			const words = told.getBoundingClientRect();
			const free = document.querySelector('.swipe-strip .free').getBoundingClientRect();
			return {
				said: shows(told) ? [...told.children].filter(shows).map((el) => el.textContent.trim() || '→').join(' ') : '',
				clear: !shows(told) || (words.left >= (last?.right ?? strip.left) - 0.5 && words.right <= strip.right + 0.5 && told.scrollWidth <= Math.ceil(words.width)),
				centered: !shows(told) || Math.abs(words.left + words.width / 2 - (free.left + free.width / 2)) <= 1
			};
		});
	}

	// vividn, 2026-12-19 (da_yzp8l5zj): «centered in the remaining space on the
	// rough strip, and then truncated … so eventually, it just says <-- swipe -->,
	// then eventually just has just arrows <---->».
	for (const [width, said] of [
		[600, '→ swipe between tabs →'],
		[320, '→ swipe between tabs →']
	]) {
		test(`at ${width}px with no command to show, the strip’s words are whole and in its middle`, async () => {
			await withApp(
				async ({ page }) => {
					assert.deepEqual(await toldBeside(page), { said, clear: true, centered: true });
				},
				{ ...PHONE, viewport: { width, height: 844 }, resize: true, prepare: twoLayouts }
			);
		});
	}

	test('while the output tab shows a long command, the words step down to fit beside it, or go', async () => {
		await withApp(
			async ({ page, submit }) => {
				await page.locator('.prompt-bar input').press('PageDown');
				await submit('occur alfa , switch mood ecstatically-happy-and-then-some');
				await page.waitForFunction(() => /mood/.test(document.querySelector('.reopen .said')?.textContent));
				const seen = await toldBeside(page);
				assert.ok(['→ swipe →', '→ →', ''].includes(seen.said), `the words say «${seen.said}»`);
				assert.deepEqual({ ...seen, said: '' }, { said: '', clear: true, centered: true });
			},
			{ ...TABLET, prepare: twoLayouts }
		);
	});

	/** A finger on the strip off the tab: `moves` are where it goes in turn, `during` reads at each. */
	async function onStrip(page, moves, during = async () => {}, where = (strip) => strip.y + strip.height / 2) {
		const strip = await box(page, STRIP);
		const x = 195;
		const y = where(strip);
		const cdp = await page.context().newCDPSession(page);
		const at = (type, touchPoints) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints });
		await at('touchStart', [{ x, y }]);
		for (const [dx, dy] of moves) {
			await at('touchMove', [{ x: x + dx, y: y + dy }]);
			await during(dx, dy);
		}
		await at('touchEnd', []);
		await cdp.detach();
	}
	// A pull down the strip syncs at once (da-si4bw); outside a chain it says
	// it does not, and a lift does nothing. The round itself is sync.test.mjs's.
	const PULL = '.sync-pull';
	// A reload is seen from the moment it is asked for (`beforeunload`), so
	// what a gesture set off need only have come to rest: the CLI idle, as
	// the old pull's reload waited on it, and nothing under the finger moving.
	const mark = (page) =>
		page.evaluate(() => {
			window.__notReloaded = true;
			addEventListener('beforeunload', () => (window.__notReloaded = false));
		});
	const stillHere = async (app, why, where = STRIP) => {
		// A reload leaves the CLI's count behind, and rest is never reached: the reload is the failure.
		const restless = await rested(app.page, app.page.locator(where), { app }).catch((e) => e);
		assert.equal(await app.page.evaluate(() => window.__notReloaded), true, why);
		if (restless) throw restless;
	};
	/**
	 * Whether the pull's mark is bright, read at each move as drawn: a move is
	 * handled before CDP answers it, so the mark is there or it is not, and a
	 * move that drew none reads `null` rather than waiting out the test (da-qxhe1).
	 */
	const brightAt = (page, seen) => async () =>
		seen.push(await page.evaluate((sel) => document.querySelector(sel)?.classList.contains('bright') ?? null, PULL));

	test('a long pull down says «not syncing» outside a chain and reloads nothing; a short one, or one gone sideways, leaves no mark', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				const input = page.locator('.prompt-bar input');
				await input.fill('moment half');
				await closeBar(page);
				await mark(page);
				await onStrip(page, [[0, 12], [0, 38]]);
				assert.equal(await page.locator(PULL).count(), 0, 'a short pull left its mark');

				// Closed on a phone, the input and the destinations under it leave the
				// whole 80px for the line (da_ny50xf4t).
				const bright = [];
				const words = [];
				await onStrip(page, [[0, 30], [0, 84], [0, 30], [0, 84]], async () => {
					await brightAt(page, bright)();
					words.push(await page.locator(PULL).innerText());
				});
				assert.deepEqual(bright, [false, true, false, true]);
				assert.deepEqual([...new Set(words)], ['not syncing']);
				assert.equal(await page.locator(PULL).count(), 0, 'the lift left its mark');
				await stillHere(app, 'a pull reloaded');
				assert.equal(await input.inputValue(), 'moment half', 'a pull took the line');

				// Begun down, gone sideways: past the line, and no longer a pull.
				await onStrip(page, [[0, 30], [-150, 50]]);
				assert.equal(await page.locator(PULL).count(), 0, 'a pull that went sideways left its mark');

				const texture = () => page.locator(STRIP).evaluate((el) => el.style.backgroundPosition);
				const before = await texture();
				const moved = [];
				await onStrip(page, [[0, 30], [0, 84]], async () => moved.push(await texture()));
				assert.deepEqual(moved, [before, before], 'a pull moved the texture');
				await stillHere(app, 'a pull reloaded');
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	});

	test('with the output open a pull goes further: 60px is short of the line, 84px past it', async () => {
		await withApp(
			async ({ page }) => {
				const bright = [];
				await onStrip(page, [[0, 40], [0, 60], [0, 84]], brightAt(page, bright));
				assert.deepEqual(bright, [false, false, true]);
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	});

	// The closed bar leaves the input's height under the strip on every screen,
	// so the lowest place to begin, and the last pixel to reach, is the least room.
	for (const viewport of [PHONE.device.viewport, { width: 412, height: 563 }, { width: 390, height: 844 }])
		test(`closed at ${viewport.width}×${viewport.height}, a pull from the strip's foot to the screen's is past the line`, async () => {
			await withApp(
				async (app) => {
					const { page } = app;
					await closeBar(page);
					// closeBar is done a pixel short of the glide's end: the finger goes
					// down on its foot pixel once the strip is still (da-qxhe1).
					await rested(page, page.locator(STRIP), { app });
					const strip = await box(page, STRIP);
					// Its last 5px are the clock's reach over its row (da_su5inevc).
					const foot = strip.y + strip.height - 6;
					const under = await page.evaluate(([x, y]) => document.elementFromPoint(x, y)?.className, [195, foot]);
					const bright = [];
					await onStrip(page, [[0, 20], [0, viewport.height - 1 - foot]], brightAt(page, bright), () => foot);
					assert.deepEqual(bright, [false, true], `the mark at each move, null for none; the finger went down on «${under}»`);
				},
				{ ...PHONE, viewport, resize: true, prepare: twoLayouts }
			);
		});

	test('the texture is printed on the tab: it moves as far as the tab, in the glide too, and never up or down', async () => {
		await withApp(
			async ({ page }) => {
				// Both as drawn this frame, the tab's from its transform and the texture's from its position.
				const read = () =>
					page.locator(STRIP).evaluate((el) => {
						const tab = document.querySelector('section.root > .content > .tab-body:not(.beside):not(.behind)');
						const [x, y] = getComputedStyle(el).backgroundPosition.split(', ').at(-1).split(' ').map(parseFloat);
						// The page's texture behind the panes too (da_hq80exnz).
						const [px, py] = getComputedStyle(document.querySelector('.frame')).backgroundPosition.split(', ').at(-1).split(' ').map(parseFloat);
						return { tab: new DOMMatrix(getComputedStyle(tab).transform).m41, x, y, px, py };
					});
				// No tab on this side: the tab gives, and the texture with it, and both go back.
				const gave = [];
				await onStrip(page, [[60, 0], [150, 0]], async () => gave.push(await read()));
				assert.ok(gave[0].tab > 0 && gave[1].tab > gave[0].tab, `the tab did not give: ${JSON.stringify(gave)}`);
				assert.ok(gave.every((s) => Math.abs(s.x - s.tab) < 0.01 && s.y === 0), `the texture left the tab: ${JSON.stringify(gave)}`);
				assert.ok(gave.every((s) => Math.abs(s.px - s.tab) < 0.01 && s.py === 0), `the page's texture left the tab: ${JSON.stringify(gave)}`);
				await atRest(page.locator('section.root > .content'));
				assert.deepEqual(await read(), { tab: 0, x: 0, y: 0, px: 0, py: 0 }, 'they did not go back');
				const seen = [];
				const look = async () => seen.push(await read());
				await onStrip(page, [[-30, 0], [-60, 0], [-150, 0], [-60, 0], [-60, 30], [-20, 0]], look);
				assert.deepEqual(seen.map((s) => s.tab), [0, -20, -110, -20, -20, 0], 'the tab did not move as this test takes it to');
				assert.deepEqual(seen.map((s) => s.x), seen.map((s) => s.tab), 'the texture left the tab');
				assert.deepEqual(seen.map((s) => s.px), seen.map((s) => s.tab), "the page's texture left the tab");
				assert.ok(seen.every((s) => s.y === 0), 'the texture moved up or down');

				// The lift glides the tab the rest of the way, the texture on it frame by frame.
				const main = await box(page, 'main');
				await onStrip(page, [[-60, 0], [-150, 0]], async (dx) => {
					if (dx === -150)
						await page.locator(STRIP).evaluate((el) => {
							const tab = document.querySelector('section.root > .content > .tab-body:not(.beside):not(.behind)');
							const frames = (window.__frames = []);
							const frame = () => {
								const x = parseFloat(getComputedStyle(el).backgroundPosition.split(', ').at(-1));
								const px = parseFloat(getComputedStyle(document.querySelector('.frame')).backgroundPosition.split(', ').at(-1));
								const t = new DOMMatrix(getComputedStyle(tab).transform).m41;
								if (t > -110 || frames.length > 600) return;
								if (t < -110 && t > -innerWidth) frames.push({ t, gap: Math.max(Math.abs(x - t), Math.abs(px - t)) });
								if (t > -innerWidth) requestAnimationFrame(frame);
							};
							frame();
						});
				});
				await until(() => shown(page), (name) => name === 'tail');
				const frames = await page.evaluate(() => window.__frames);
				assert.ok(frames.length >= 2, `the glide was not seen: ${frames.length} frames`);
				assert.ok(frames.every((f) => f.gap < 1), `the texture left the tab in its glide: ${JSON.stringify(frames)}`);
				assert.equal((await read()).x, -main.width, 'it did not go the whole way with the tab');
				assert.equal((await read()).px, -main.width, "the page's texture did not go the whole way with the tab");
				assert.ok(await page.locator(STRIP).evaluate((el) => !el.classList.contains('gripped')));
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	});

	// vividn, 2026-11-17 (da-2rk14): «Increase the swiping hit box of the
	// [swipe] strip downward a bit, when swiping in that region better to
	// switch tabs then scroll the output section». PaneFrame's
	// `STRIP_REACH_PX`, 16: a sideways swipe begun in it moves the tab, and a
	// tap or a drag up or down there is the output's, as under it.
	// On a phone the time controls stand between the two, so this is a wide touch screen's.
	test('on a tablet, its reach over the output: a swipe across moves the tab, a tap and a drag down are the output\'s, and under it a swipe scrolls the output', async () => {
		await withApp(
			async ({ page, submit }) => {
				for (const n of [1, 2, 3, 4, 5, 6, 7, 8]) await submit(`occur reach${n}`);
				await unfold(page);
				const roll = page.locator('.prompt-bar .section.output .roll');
				assert.ok(await roll.evaluate((el) => el.scrollWidth > el.clientWidth + 100), 'the output does not scroll sideways: this case needs more commands');
				const open = async () => {
					await page.getByRole('button', { name: 'hide the output' }).waitFor();
					// The section itself: laid over the bar, it opens by a glide of its own
					// height, which the bar's box does not show (da_y794rsiq).
					await rested(page, page.locator('.prompt-bar .section.output'));
					// It opens over the panes and their strip (da_u6ng35af): the strip's height down from the output's top.
					return (await box(page, '.prompt-bar .section.output')).y + (await box(page, STRIP)).height;
				};
				let foot = await open();
				const inReach = () => foot + 8;
				// How far the row is scrolled, read off the newest command, its first (da_y794rsiq, da_y1ey0y09).
				const left = () =>
					roll.evaluate((el) => Math.round(el.getBoundingClientRect().left - el.querySelector('.track').firstElementChild.getBoundingClientRect().left));
				const groups = () => roll.locator('.group').count();

				// A tap in the reach is the output's: between its commands, not on one, whose ↶ a tap presses and whose
				// entry a tap selects.
				// `step` -1 looks leftward, so a swipe left from it stays on the screen; never on Open CLI and Clear's
				// column, at the left end and outside the reach (da_y1ey0y09).
				const clear = (from, step = 5) =>
					page.evaluate(([from, step, y]) => {
						for (const x of [...Array(380).keys()].map((k) => (from + k * step + 380 * 5) % 380))
							if (!document.elementFromPoint(x, y)?.closest('.group, button, .ends')) return x;
						return from;
					}, [from, step, inReach()]);
				const x = await clear(195);
				const tapped = await page.evaluate(({ x, y }) => {
					const el = document.elementFromPoint(x, y);
					window.__tapped = false;
					el.addEventListener('click', () => (window.__tapped = true), { once: true });
					return !!el.closest('[data-strip-reach]');
				}, { x, y: inReach() });
				assert.ok(tapped, 'the reach is not over the output section');
				await page.touchscreen.tap(x, inReach());
				await until(() => page.evaluate(() => window.__tapped), (t) => t === true);
				assert.equal(await page.locator(`${STRIP} .told`).count(), 0, 'a tap in the reach told the strip\'s words');

				// A drag down from it closes the output, as from anywhere on it.
				await swipe(page, x, inReach(), 0, 70);
				await page.getByRole('button', { name: 'show the output' }).waitFor();
				assert.equal(await shown(page), 'main', 'a drag down moved the tab');
				await page.locator('.prompt-bar input').press('PageUp');
				foot = await open();

				// Under the reach a swipe across scrolls the output, as it always did: rightward, to the older commands.
				const before = await left();
				const under = { x: 300, y: foot + STRIP_REACH + 6 };
				const landed = await page.evaluate(({ x, y }) => {
					const el = document.elementFromPoint(x, y);
					return el && `${el.tagName.toLowerCase()}.${[...el.classList].join('.')}${el.closest('.roll') ? ' in .roll' : ''}`;
				}, under);
				await swipe(page, under.x, under.y, 160, 0);
				const settled = async () => {
					const was = await left();
					await page.waitForTimeout(150);
					return was === (await left()) ? was : null;
				};
				const scrolled = await until(settled, (at) => at !== null && at < before - 50).catch((e) => {
					throw new Error(`a swipe under the reach left the output at ${before}: the finger went down on «${landed}»; ${e.message}`);
				});
				assert.equal(await shown(page), 'main', 'a swipe under the reach moved the tab');

				// In it, a swipe the other way moves the tab, and the output stays where it was.
				const from = await clear(230, -1);
				await swipe(page, from, inReach(), 10 - from, 0);
				await until(() => shown(page), (name) => name === 'tail');
				assert.equal(await left(), scrolled, 'the swipe in the reach scrolled the output too');
				assert.equal(await groups(), 8, 'the swipe in the reach cleared the output');
			},
			{ ...PHONE, viewport: { width: 744, height: 900 }, resize: true, prepare: twoLayouts }
		);
	});

	test('none with one tab to swipe, and none where there is no finger', async () => {
		await phone(async ({ page }) => {
			assert.equal(await page.locator(STRIP).count(), 0, 'one tab, and the strip offers a swipe to nowhere');
		});
		await withApp(
			async ({ page }) => {
				assert.equal(await page.locator(STRIP).count(), 0, 'a mouse, and the strip offers a swipe');
			},
			{ prepare: twoLayouts }
		);
	});
});

describe('the root swipes between layouts', () => {
	test('a swipe over the page moves to the next layout, and back', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				assert.deepEqual(await page.locator('.root-bar [role="tab"]').evaluateAll((all) => all.map((t) => t.dataset.layout)), ['main', 'tail']);
				// Over a widget, not the page's margin: the pane under the
				// finger has one tab and no swipe of its own, so the gesture is
				// the root's — and its body is at its end, so it has nowhere to
				// take the finger and yields.
				const body = await wideRepl(app);
				await scrollX(body, true);
				await swipeOver(page, body, -120, 0);
				await until(() => shown(page), (name) => name === 'tail');
				assert.deepEqual(await titles(page), ['tail'], 'the second layout is not what is on screen');

				const back = page.locator('section.pane .body:not(.behind .body)').first();
				await scrollX(back, false);
				await swipeOver(page, back, 120, 0);
				await until(() => shown(page), (name) => name === 'main');
				assert.deepEqual(await titles(page), ['dayview', 'cli', 'tail', 'collect']);

				// And the page it came back to does not hang off its own edge:
				// the root's content is the page's scroller, and a box moved
				// across it would leave it scrolled sideways.
				assert.deepEqual(
					await page.locator('section.root > .content').evaluate((el) => [el.scrollLeft, el.scrollWidth - el.clientWidth]),
					[0, 0]
				);
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	});

	test('with reduced motion the layout still changes, and nothing is ever moved', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				const body = await wideRepl(app);
				await watch(page.locator('section.root > .content'));
				await scrollX(body, true);
				await swipeOver(page, body, -120, 0);
				await until(() => shown(page), (name) => name === 'tail');
				assert.deepEqual(await moved(page), [], 'the content was transformed for a reader who asked for no motion');
			},
			{ ...PHONE, reducedMotion: 'reduce', prepare: twoLayouts }
		);
	});
});

// vividn, 2026-12-19: «when you're zoomed in on a page, like analysis, trying to pan around often accidentally
// switches tabs» (da_qy7a92jo). Pinch-zoomed, a drag in a pane's content pans the page; the strip still swipes.
// The zoom is CDP's `Emulation.setPageScaleFactor`, Chromium's alone: WebKit has no CDP and Playwright no pinch,
// so it is not covered there; PaneFrame reads `visualViewport.scale`, which WebKit has too.
describe('a pinch-zoomed page pans, it does not switch', () => {
	// Zoomed, the browser pans the view under the finger and the content point under it hardly moves, until the
	// view meets its edge: so the drag goes right from the view's left edge, where it has no room to pan, as a
	// phone's pan does when it reaches the end of the page.
	test('zoomed, a drag in the content keeps the layout and one on the strip moves it; at scale 1 the content moves it', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				const cdp = await page.context().newCDPSession(page);
				// Nothing behind the app: the drag right was seen to go back to `about:blank` in local runs (da_38m2uxnf).
				await cdp.send('Page.resetNavigationHistory');
				const zoom = async (pageScaleFactor) => {
					await cdp.send('Emulation.setPageScaleFactor', { pageScaleFactor });
					await page.waitForFunction((s) => visualViewport.scale === s && visualViewport.offsetLeft === 0, pageScaleFactor);
				};
				const content = page.locator('section.pane .body:not(.behind .body)').first();
				await scrollX(content, false);
				await zoom(2);
				await swipeOver(page, content, 120, 0);
				await pastTheWindow(page);
				assert.equal(await shown(page), 'tail', 'a drag in the zoomed content switched the layout');

				const strip = await page.locator('.swipe-strip').boundingBox();
				await swipe(page, 60, strip.y + strip.height / 2, 220, 0);
				await until(() => shown(page), (name) => name === 'main');

				await zoom(1);
				await pastTheWindow(page);
				const body = await wideRepl(app);
				await scrollX(body, true);
				await swipeOver(page, body, -120, 0);
				await until(() => shown(page), (name) => name === 'tail');
				await cdp.detach();
			},
			{
				...PHONE,
				prepare: (context) =>
					context.addInitScript(
						(json) => localStorage.setItem('datum.layout.root.v1', json),
						JSON.stringify({ names: ['main', 'tail'], active: 1 })
					)
			}
		);
	});
});

// vividn, 2026-12-22: «yes I zoom in, and can pan left/right. I seem to be completely unable to pan up and down though
// on any page» (da_b90rexya). CDP's zoom and touches are Chromium's, so the iPhone is the check of WebKit.
describe('a pinch-zoomed page pans up and down', () => {
	for (const name of ['fieldlist', 'analyze', 'sync', 'tail'])
		test(`${name}: a drag up pans the zoomed view down, and one down pans it back`, async () => {
			const names = [...new Set([...FIRST_TABS, name])];
			await withApp(
				async ({ page }) => {
					const cdp = await page.context().newCDPSession(page);
					const top = () => page.evaluate(() => visualViewport.offsetTop);
					const zoom = async (pageScaleFactor) => {
						await cdp.send('Emulation.setPageScaleFactor', { pageScaleFactor });
						await page.waitForFunction((s) => visualViewport.scale === s, pageScaleFactor);
					};
					const overscroll = () => page.evaluate(() => getComputedStyle(document.querySelector('.pages')).overscrollBehaviorY);
					await rested(page, page.locator('.shell'));
					await zoom(2);
					await rested(page, page.locator('.shell'));
					// The finger rests before it lifts: `rested` does not see the view's momentum, and would read it mid-fling.
					await swipe(page, 100, 200, 0, -100, 6, 16, 200);
					await rested(page, page.locator('.shell'));
					const panned = await top();
					assert.ok(panned > 50, `a drag up left the view at ${panned}`);
					await swipe(page, 100, 100, 0, 100, 6, 16, 200);
					await rested(page, page.locator('.shell'));
					const back = await top();
					assert.ok(back < panned - 50, `a drag down left the view at ${back}, from ${panned}`);
					await zoom(1);
					await until(overscroll, (v) => v === 'none');
					await cdp.detach();
				},
				{ ...PHONE, desk: null, home: { names, active: names.indexOf(name) } }
			);
		});
});

describe('a scroller keeps the gesture until its end', () => {
	/**
	 * A column of [repl | a pane whose middle tab is a CLI widget of its own].
	 *
	 * The CLI widget is the wide line: the tail's table wraps a long field name
	 * rather than overflowing (`overflow-wrap: anywhere`, TailTable.svelte),
	 * where a `tail` PRINTED into the scrollback is as wide as it is.
	 */
	const threeTabs = () => ({
		version: 1,
		name: 'main',
		root: {
			id: 'root',
			active: 0,
			bar,
			tabs: [
				{
					id: 'root-tab',
					content: {
						id: 'col',
						direction: 'column',
						ratios: [0.5, 0.5],
						children: [
							widgetPane('tail', 'tail'),
							{
								id: 'wide',
								active: 1,
								bar,
								tabs: [
									{ id: 'wide-aliases', content: { id: 'wide-aliases-w', kind: 'aliases', settings: {} } },
									{ id: 'wide-repl', content: { id: 'wide-repl-w', kind: 'cli', settings: {} } },
									{ id: 'wide-custom', content: { id: 'wide-custom-w', kind: 'custom', settings: {} } }
								]
							}
						]
					}
				}
			]
		}
	});

	test('at its start it takes a swipe left and yields one right; at its end it yields both', async () => {
		await phone.solo(
			async (app) => {
				const { page } = app;
				// A field whose name is sixty characters, listed: the line the
				// pane has to scroll to show.
				await app.submit(`occur ${'x'.repeat(60)}`);
				await app.submit('tail');
				const body = pane(page, 'wide').locator('.body:not(.behind .body)');
				assert.ok(
					await body.evaluate((el) => el.scrollWidth > el.clientWidth),
					'the CLI widget does not scroll sideways — this case needs a wider line'
				);

				// At its start, a finger going left has somewhere to take it.
				await scrollX(body, false);
				await swipeOver(page, body, -120, 0, { x: 0.8, y: 0.5 });
				await atRest(pane(page, 'wide').locator('> .content'));
				assert.equal(await activeTab(page, 'wide'), 'cli', 'a swipe over a scroller with room changed the tab');

				// The other way it has not: the line is already at its start,
				// so the frame takes the gesture and the tab before it arrives.
				await scrollX(body, false);
				await swipeOver(page, body, 120, 0, { x: 0.2, y: 0.5 });
				await until(() => activeTab(page, 'wide'), (t) => t === 'aliases');

				// And at its end, a swipe left is the frame's too.
				await pane(page, 'wide').locator('[role="tab"]', { hasText: 'cli' }).click();
				await scrollX(body, true);
				await swipeOver(page, body, -120, 0, { x: 0.8, y: 0.5 });
				await until(() => activeTab(page, 'wide'), (t) => t === 'custom');
				assert.deepEqual(app.errors, []);
			},
			JSON.stringify(threeTabs())
		);
	});
});

// vividn, 2026-12-24: «trying to select text or pan around in the cli often
// switches tabs instead which is annoying» (da_7uxf3xht).
describe('a sideways drag in the CLI widget is the CLI’s first', () => {
	/** Run `act` on the wide CLI widget with `tail` the next root tab: one finger at mid-box, and where its body is. */
	const onCli = (act) =>
		withApp(
			async (app) => {
				const { page } = app;
				const body = await wideRepl(app);
				await body.evaluate((el) => el.scrollIntoView({ block: 'nearest' }));
				const box = await body.boundingBox();
				const cdp = await page.context().newCDPSession(page);
				const from = { x: box.x + box.width * 0.9, y: box.y + box.height / 2 };
				const room = await body.evaluate((el) => el.scrollWidth - el.clientWidth);
				const left = (at) => body.evaluate((el, at) => (el.scrollLeft = at), at);
				await act({ page, body, cdp, from, room, left, at: () => body.evaluate((el) => el.scrollLeft) });
				assert.deepEqual(app.errors, []);
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	const root = (page) => page.locator('section.root > .content');

	test('with room it pans the output and the tab stays; on past the edge it turns the tab', async () => {
		await onCli(async ({ page, body, cdp, from, room, left, at }) => {
			assert.ok(room > 150, `only ${room}px to scroll: this case needs a wider line`);
			await scrollX(body, false);
			await touchDrag(cdp, from, { x: -5, y: 0 }, 20);
			await atRest(root(page));
			assert.ok((await at()) > 40, 'the output did not pan');
			assert.equal(await shown(page), 'main', 'a pan with room turned the tab');

			await scrollX(body, true);
			await left(room - 60);
			await touchDrag(cdp, from, { x: -5, y: 0 }, 50);
			await until(() => shown(page), (name) => name === 'tail');
		});
	});

	test('past the edge and back again, the output has the drag again and the tab stays', async () => {
		await onCli(async ({ page, body, cdp, from, room, left, at }) => {
			await scrollX(body, true);
			await left(room - 60);
			await touchDrag(cdp, from, { x: -5, y: 0 }, 45, { lift: false });
			await until(() => root(page).evaluate((el) => el.classList.contains('moving')), Boolean);
			for (let x = from.x - 225; x <= from.x; x += 5) {
				await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x, y: from.y }] });
				await page.waitForTimeout(FRAME_MS);
			}
			await liftFinger(cdp);
			await atRest(root(page));
			assert.equal(await shown(page), 'main');
			assert.ok((await at()) < room - 1, 'the output did not pan back');
		});
	});

	test('a drag from text a long press selected keeps the selection and the tab, at the edge too, and so does a later drag from it', async () => {
		await onCli(async ({ page, body, cdp, room }) => {
			await scrollX(body, true);
			// The end of the longest line, in view with the body at its edge.
			const word = await body.evaluate((el) => {
				const walk = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
				const box = el.getBoundingClientRect();
				for (let n; (n = walk.nextNode()); ) {
					const i = n.data.indexOf('xxxxxxxxxx');
					if (i < 0) continue;
					const range = document.createRange();
					range.setStart(n, i);
					range.setEnd(n, n.data.lastIndexOf('x') + 1);
					const r = [...range.getClientRects()].at(-1);
					const y = r.top + r.height / 2;
					const x = Math.min(r.right, box.right) - 20;
					if (el.contains(document.elementFromPoint(x, y))) return { x, y };
				}
			});
			assert.ok(word && room > 0, 'no word of the output is in view');
			const selected = () => page.evaluate(() => String(getSelection()));
			const drag = async (hold) => {
				await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [word] });
				// The phone selects the word under a held finger; headless Chromium does not until the lift, so the test does.
				if (hold)
					await page.evaluate(({ x, y }) => {
						const at = document.caretRangeFromPoint(x, y);
						getSelection().setBaseAndExtent(at.startContainer, at.startOffset - 1, at.startContainer, at.startOffset + 1);
					}, word);
				for (let i = 1; i <= 24; i++) {
					await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x: word.x - 5 * i, y: word.y }] });
					await page.waitForTimeout(FRAME_MS);
				}
				await liftFinger(cdp);
				await atRest(root(page));
				assert.equal(await shown(page), 'main', 'the drag turned the tab');
				assert.match(await selected(), /x/, 'nothing is selected');
			};
			await drag(true);
			await scrollX(body, true);
			await drag(false);
			// With nothing selected, the same drag is the tab's.
			await page.evaluate(() => getSelection().removeAllRanges());
			await scrollX(body, true);
			await touchDrag(cdp, word, { x: -5, y: 0 }, 24);
			await until(() => shown(page), (name) => name === 'tail');
		});
	});

	test('with nothing to scroll, a sideways swipe turns the tab', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				const body = pane(page, 'repl').locator('.body:not(.behind .body)');
				assert.ok(await body.evaluate((el) => el.scrollWidth <= el.clientWidth), 'the empty CLI widget scrolls');
				await swipeOver(page, body, -120, 0, { x: 0.8, y: 0.5 });
				await until(() => shown(page), (name) => name === 'tail');
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	});
});

describe('the innermost frame that can move takes the gesture', () => {
	test("a tabbed pane moves its own tab; on its last it lets the root move the layout", async () => {
		await withApp(
			async ({ page }) => {
				const body = pane(page, 'side').locator('.body:not(.behind .body)');
				await scrollX(body, true);
				await swipeOver(page, body, -120, 0);
				await until(() => activeTab(page, 'side'), (t) => t === 'nowview');
				assert.equal(await shown(page), 'main', 'the swipe moved the layout as well as the tab');

				// On the pane's LAST tab there is nowhere for it to go, so the
				// same swipe reaches the root and moves the whole layout.
				await pane(page, 'side').locator('[role="tab"]', { hasText: 'custom' }).click();
				const last = pane(page, 'side').locator('.body:not(.behind .body)');
				await scrollX(last, true);
				await swipeOver(page, last, -120, 0);
				await until(() => shown(page), (name) => name === 'tail');

				// And the pane it left is as it was: the root moved, not it.
				const back = page.locator('section.pane .body:not(.behind .body)').first();
				await scrollX(back, false);
				await swipeOver(page, back, 120, 0);
				await until(() => shown(page), (name) => name === 'main');
				assert.equal(await activeTab(page, 'side'), 'custom');
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	});
});

describe('the frame always swipes', () => {
	test('a touch on a nested pane’s inset moves its tab, over a scroller mid-scroll', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				// A layout of two panes, put in a tab of its own beside another:
				// the frame it draws insets its panes from it (da-9puz), and
				// that inset is the margin vividn's rule is about.
				await page.evaluate((l) => window.datum.layouts.saveLayout(l), {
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
									direction: 'column',
									ratios: [0.5, 0.5],
									children: [widgetPane('m-tail', 'tail'), widgetPane('m-aliases', 'aliases')]
								}
							}
						]
					}
				});
				await app.submit(`occur ${'x'.repeat(60)}`);
				await manage(page, 'repl', 'split: a new pane below');
				await fill(page, 'mine');
				const frame = page.locator('section.pane[data-title="mine"]');
				await frame.waitFor();
				const id = await frame.getAttribute('data-pane');
				await addTab(page, id, 'aliases');
				await pane(page, id).locator('[role="tab"]', { hasText: 'mine' }).click();
				await settled(page);

				// The widget inside is a scroller, and mid-scroll: it would keep
				// a gesture that started over it. The finger does not.
				const inner = pane(page, 'm-tail').locator('.body:not(.behind .body)');
				await inner.evaluate((el) => (el.scrollLeft = Math.floor(el.scrollWidth / 2)));
				const content = pane(page, id).locator('> .content');
				await swipeOver(page, content, -120, 0, { x: 0.01, y: 0.5 });
				await until(() => activeTab(page, id), (t) => t === 'aliases');
				assert.deepEqual(app.errors, []);
			},
			{ ...PHONE, viewport: { width: 500, height: 900 }, resize: true, prepare: twoLayouts }
		);
	});
});

describe('the motion', () => {
	test('the content follows the finger, slides on, and comes back to rest', async () => {
		await phone.solo(async ({ page }) => {
			const content = pane(page, 'side').locator('> .content');
			const body = pane(page, 'side').locator('.body:not(.behind .body)');
			const rows = await pane(page, 'side').locator('tbody tr').count();
			await scrollX(body, true);
			await watch(content);
			await swipeOver(page, body, -120, 0);
			await until(() => activeTab(page, 'side'), (t) => t === 'nowview');
			const seen = await moved(page);
			assert.ok(seen.length > 1, `the content never moved: ${JSON.stringify(seen)}`);
			assert.ok(
				seen.some((t) => /translateX\(-\d/.test(t)),
				`nothing followed the finger the way it went: ${JSON.stringify(seen)}`
			);
			// Moved on the tab bodies alone: a style on the content box is
			// inherited by both layouts, and restyled all of them on every
			// move of the finger (da-7etnf).
			const box = await page.evaluate(() => [...window.__boxStyles]);
			assert.equal(box.length, 1, `the content box's own style changed as it moved: ${JSON.stringify(box)}`);
			await atRest(content);
			// And the tail behind it counted its rows in the same box it had:
			// a transform moves what is drawn, never what is laid out, and the
			// tail asks for as many rows as its box holds (da-zfkx).
			await pane(page, 'side').locator('[role="tab"]', { hasText: 'tail' }).click();
			await until(() => pane(page, 'side').locator('tbody tr').count(), (n) => n === rows);
		});
	});

	test('a swipe too short moves nothing, and the tab does not move', async () => {
		await phone.solo(async ({ page }) => {
			const content = pane(page, 'side').locator('> .content');
			const body = pane(page, 'side').locator('.body:not(.behind .body)');
			await scrollX(body, true);
			await watch(content);
			// Past COMMIT_PX, so the frame claims it; short of SWIPE_PX, so it
			// is a touch and the strip stays where it is (da-24fgb).
			await swipeOver(page, body, -35, 0);
			await atRest(content);
			assert.deepEqual(await moved(page), [], 'a drag shorter than a swipe moved the strip');
			assert.equal(await activeTab(page, 'side'), 'tail');
			// The control: the same drag a little longer does move it.
			await swipeOver(page, body, -60, 0);
			await until(() => activeTab(page, 'side'), (t) => t === 'nowview');
			assert.ok((await moved(page)).length > 0, 'a swipe past SWIPE_PX never moved the strip');
		});
	});
});

describe('the strip: never a blank between two tabs', () => {
	// vividn, 2026-09-23: "swiping between tabs or widgets still has an
	// awkward nomans land between them, the swiping should go immediately
	// between the two widgets without the blank space" (da-24fgb). The claim
	// is about FRAMES, so it is read from frames: a sampler on
	// requestAnimationFrame measures, every frame the box draws, how much of
	// its extent along the swipe nothing visible covers. A synthetic drag's
	// moves arrive in one burst and draw nothing between them, so the drag
	// here waits two frames after every move, and the test asserts that
	// mid-motion frames WERE drawn before it believes any of them.

	/** Start sampling `box`: the gap along `axis` that the visible `drawn` leave. */
	const sample = (box, drawn, axis) =>
		box.evaluate(
			(el, [drawn, axis]) => {
				const frames = (window.__frames = []);
				const span = (r) => (axis === 'x' ? [r.left, r.right] : [r.top, r.bottom]);
				// How far a box is drawn from where it is laid out.
				const shift = (d) => {
					const m = new DOMMatrix(d ? getComputedStyle(d).transform : 'none');
					return axis === 'x' ? m.m41 : m.m42;
				};
				const tick = () => {
					if (window.__frames !== frames) return;
					// The window is where the box is LAID OUT: the box itself
					// may be what moves (it was, before the strip).
					const [lo, hi] = span(el.getBoundingClientRect()).map((v) => v - shift(el));
					const spans = [...el.querySelectorAll(drawn)]
						.filter((d) => getComputedStyle(d).visibility === 'visible' && !d.closest('.tab-body.kept.behind:not(.beside)'))
						.map((d) => span(d.getBoundingClientRect()))
						.map(([a, b]) => [Math.max(a, lo), Math.min(b, hi)])
						.filter(([a, b]) => b > a)
						.sort((p, q) => p[0] - q[0]);
					let covered = 0;
					let reach = lo;
					for (const [a, b] of spans) {
						if (b > reach) covered += b - Math.max(a, reach);
						reach = Math.max(reach, b);
					}
					// How far the tab in front is drawn from home, whichever box
					// carries the transform: the strip's, or the box's own.
					const at = shift(el) + shift(el.querySelector(':scope > .tab-body:not(.behind)'));
					frames.push({ moving: el.classList.contains('moving'), at, gap: hi - lo - covered });
					requestAnimationFrame(tick);
				};
				requestAnimationFrame(tick);
			},
			[drawn, axis]
		);
	const sampled = (page) =>
		page.evaluate(() => {
			const frames = window.__frames;
			window.__frames = null;
			return frames;
		});

	/** A finger that lets the page draw a frame after every move. */
	async function drag(page, locator, dx, dy) {
		await locator.evaluate((el) => el.scrollIntoView({ block: 'nearest' }));
		const box = await locator.boundingBox();
		const x = box.x + box.width / 2;
		const y = box.y + box.height / 2;
		const frame = () => page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
		const cdp = await page.context().newCDPSession(page);
		await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
		for (let i = 1; i <= 12; i++) {
			await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x: x + (dx * i) / 12, y: y + (dy * i) / 12 }] });
			await frame();
		}
		await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
		await cdp.detach();
	}

	/**
	 * Swipe over `over` by (dx, dy) until `landed`, and hold every frame of
	 * the content box `content` to the rest's gap: while the strip moves,
	 * nothing is uncovered that was not uncovered with one tab standing
	 * still.
	 */
	async function unbroken(page, content, drawn, label, landed, dx, dy, over) {
		await sample(content, drawn, dx ? 'x' : 'y');
		await drag(page, over, dx, dy);
		await until(landed, Boolean);
		await atRest(content);
		await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
		const frames = await sampled(page);
		const rest = Math.max(...frames.filter((f) => !f.moving).map((f) => f.gap));
		const moving = frames.filter((f) => f.moving && Math.abs(f.at) >= 20);
		assert.ok(moving.length >= 3, `${label}: too few frames drawn mid-motion to judge: ${JSON.stringify(frames)}`);
		const blank = frames.filter((f) => f.moving && f.gap > rest + 1);
		assert.deepEqual(blank, [], `${label}: frames with a blank the tabs at rest do not leave (${rest}px)`);
	}

	/** The side pane's body in front: the finger's start. */
	const front = (page) => pane(page, 'side').locator('.body:not(.behind .body)');
	/** Swipe the side pane from tab `from` and wait for `to`. */
	const side = (page, from, to, dx, dy) =>
		unbroken(
			page,
			pane(page, 'side').locator('> .content'),
			'.body',
			`${from} → ${to}`,
			async () => (await activeTab(page, 'side')) === to,
			dx,
			dy,
			front(page)
		);

	test('side to side, both ways: some tab covers the box in every frame', async () => {
		await phone.solo(async ({ page }) => {
			await scrollX(front(page), true);
			await side(page, 'tail', 'nowview', -150, 0);
			await pane(page, 'side').locator('[role="tab"]', { hasText: 'custom' }).click();
			await scrollX(front(page), false);
			await side(page, 'custom', 'nowview', 150, 0);
		});
	});

	test('up and down, under a bar on the left: the same', async () => {
		await phone.solo(async ({ page }) => {
			await placeBar(page, 'side', 'left');
			await side(page, 'tail', 'nowview', 0, -150);
			await pane(page, 'side').locator('[role="tab"]', { hasText: 'custom' }).click();
			await side(page, 'custom', 'nowview', 0, 150);
		});
	});

	test('the root brings the next layout on beside the one it leaves', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				// The next layout is not mounted until a gesture brings it on.
				assert.deepEqual(await titles(page), ['dayview', 'cli', 'tail', 'collect']);
				const body = await wideRepl(app);
				await scrollX(body, true);
				await unbroken(
					page,
					page.locator('section.root > .content'),
					'.body',
					'main → tail',
					async () => (await shown(page)) === 'tail',
					-150,
					0,
					body
				);
				// Kept, clipped and refusing (da-tajsm, da-p77nk): a return shows it
				// drawn, and nothing in it is seen, pressed, focused or read meanwhile.
				const left = page.locator('section.root > .content > .tab-body.behind');
				assert.deepEqual(
					await left.evaluateAll((els) =>
						els.map((el) => {
							const button = el.querySelector('button');
							button?.focus();
							const box = el.getBoundingClientRect();
							const hit = document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2);
							return {
								clip: getComputedStyle(el).clipPath,
								hidden: el.getAttribute('aria-hidden'),
								focused: button !== null && document.activeElement === button,
								hit: el.contains(hit),
								titles: [...el.querySelectorAll('section.pane')].map((p) => p.dataset.title)
							};
						})
					),
					[{ clip: 'inset(50%)', hidden: 'true', focused: false, hit: false, titles: ['dayview', 'cli', 'tail', 'collect'] }],
					'the layout left behind is kept, clipped, and takes no focus or press'
				);
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	});

	test('a return to a layout once opened asks the CLI nothing and builds nothing (da-tajsm)', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				const root = async (name) => {
					await rootTab(page, name).click();
					await until(() => shown(page), (shownName) => shownName === name);
					await app.idle();
				};
				await root('tail');
				await root('main');
				const panes = page.locator('section.root > .content > .tab-body:not(.behind) section.pane');
				await panes.evaluateAll((els) => els.forEach((el) => (el.dataset.kept = 'yes')));
				const seen = await app.spyOnRunner();
				await root('tail');
				await root('main');
				assert.deepEqual(await seen(), [], 'a switch with nothing changed ran a command');
				assert.deepEqual(
					await panes.evaluateAll((els) => els.map((el) => el.dataset.kept ?? 'new')),
					['yes', 'yes', 'yes', 'yes'],
					'the layout came back built anew'
				);
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	});

	// da-p77nk: an inherited change reaching a dayview's SVG has Chrome lay
	// it out again, so a switch that flipped `visibility` and `inert` on the
	// layout going behind and the one coming on laid out the whole of `main`
	// twice (63–80 ms on a phone at 4×, from 4 dirty boxes). A layout behind
	// is skipped instead, and everything in it keeps what it inherited in front.
	test('a root switch changes nothing any element of a layout inherits (da-p77nk)', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				const root = async (name) => {
					await rootTab(page, name).click();
					await until(() => shown(page), (shownName) => shownName === name);
					await app.idle();
				};
				await root('tail');
				await root('main');
				const mainBody = page.locator('section.root > .content > .tab-body:not(.behind)');
				await mainBody.evaluate((el) => (el.dataset.probe = 'main'));
				const inherited = () =>
					page.locator('section.root > .content > .tab-body[data-probe="main"]').evaluate((el) =>
						[...el.querySelectorAll('*')].map((d) => {
							const style = getComputedStyle(d);
							return `${style.visibility} ${style.pointerEvents} ${d.closest('[inert]') !== null}`;
						})
					);
				const front = await inherited();
				assert.ok(front.length > 100, `too few elements in main to judge: ${front.length}`);
				await root('tail');
				const behind = await inherited();
				const changed = behind.filter((v, i) => v !== front[i]);
				assert.deepEqual([behind.length, changed.length, changed.slice(0, 3)], [front.length, 0, []], 'main behind inherits otherwise than in front');
				// What `inert` kept out, the keyboard included: Tab and Shift+Tab
				// pass over main, and still go everywhere else.
				const stops = [];
				for (const key of [...Array(40).fill('Tab'), ...Array(40).fill('Shift+Tab')]) {
					await page.keyboard.press(key);
					stops.push(
						await page.evaluate(() =>
							document.activeElement?.closest('[data-probe="main"]') ? 'main' : (document.activeElement?.tagName ?? 'none')
						)
					);
				}
				assert.ok(!stops.includes('main'), `a key stopped in main behind: ${stops.join(' ')}`);
				assert.ok(new Set(stops).size > 2, `the keys went nowhere: ${stops.join(' ')}`);
				await root('main');
				assert.deepEqual(await inherited(), front, 'main back in front inherits otherwise than before');
				// And focus inside main as it goes behind by a switch that moves no
				// focus (a swipe, a script) is let go, as `inert` let it go.
				const held = await page.evaluate(() => {
					const button = document.querySelector('[data-probe="main"] button');
					button?.focus();
					return button !== null && document.activeElement === button;
				});
				assert.ok(held, 'no control in main took focus to begin with');
				await page.evaluate(() =>
					[...document.querySelectorAll('.root-bar [role="tab"]')].find((t) => t.dataset.layout === 'tail').click()
				);
				await until(() => shown(page), (shownName) => shownName === 'tail');
				assert.equal(
					await page.evaluate(() => document.activeElement?.closest('[data-probe="main"]') !== null && document.activeElement !== null),
					false,
					'focus stayed in main behind'
				);
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	});

	// da-obvkq: a class toggled over a `> *` rule has Chrome restyle every
	// element under the box that wears it, and `grown` went on `main` at
	// every switch to a single-pane root: about 50 ms of each on a phone at
	// 4×, booked as Layout. Chrome's trace names such an invalidation.
	test('a root switch restyles no layout whole (da-obvkq)', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				const root = async (name) => {
					await rootTab(page, name).click();
					await until(() => shown(page), (shownName) => shownName === name);
					await app.idle();
				};
				await root('tail');
				await root('main');
				const cdp = await page.context().newCDPSession(page);
				const events = [];
				cdp.on('Tracing.dataCollected', (e) => events.push(...e.value));
				await cdp.send('Tracing.start', {
					categories: 'disabled-by-default-devtools.timeline.invalidationTracking',
					transferMode: 'ReportEvents'
				});
				await root('tail');
				await root('main');
				const done = new Promise((resolve) => cdp.once('Tracing.tracingComplete', resolve));
				await cdp.send('Tracing.end');
				await done;
				await cdp.detach();
				const invalidations = events.filter((e) => e.name === 'StyleInvalidatorInvalidationTracking').map((e) => e.args.data);
				assert.ok(invalidations.length > 0, 'the trace held no style invalidation at all');
				const whole = invalidations.filter((d) => /subtree/.test(d.reason) && /tab-body/.test(d.nodeName));
				assert.deepEqual(whole.map((d) => d.nodeName), [], 'a switch restyled everything under a tab');
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	});

	// da-1acrc: the tab in front was `display: contents`, so going behind
	// built the layout's boxes again. As a box it must still let the page
	// scroll to the split's far edge and the content's padding past it,
	// which an absolute box in front lost (638 → 630 at 560×420).
	test('the layout in front is a box, and the page scrolls past its split by the padding (da-1acrc)', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				await page.setViewportSize({ width: 300, height: 300 });
				for (const name of ['tail', 'main']) {
					await rootTab(page, name).click();
					await until(() => shown(page), (shownName) => shownName === name);
				}
				await app.idle();
				const seen = await page.evaluate(() => {
					const content = document.querySelector('section.root > .content');
					const front = content.querySelector(':scope > .tab-body:not(.behind)');
					const split = front.querySelector(':scope > .split').getBoundingClientRect();
					const box = content.getBoundingClientRect();
					const pad = getComputedStyle(content);
					return {
						display: getComputedStyle(front).display,
						client: [content.clientWidth, content.clientHeight],
						scroll: [content.scrollWidth, content.scrollHeight],
						reach: [
							split.right - box.left - content.clientLeft + content.scrollLeft + parseFloat(pad.paddingRight),
							split.bottom - box.top - content.clientTop + content.scrollTop + parseFloat(pad.paddingBottom)
						]
					};
				});
				assert.equal(seen.display, 'flex', 'the tab in front is not a box');
				assert.ok(
					seen.scroll.some((s, i) => s > seen.client[i]),
					`main fits ${seen.client.join('x')}, so nothing here overflows: ${seen.scroll.join('x')}`
				);
				assert.ok(
					seen.scroll.every((s, i) => Math.abs(s - seen.reach[i]) <= 1),
					`the page scrolls ${seen.scroll.join('x')}, the split and its padding reach ${seen.reach.join('x')}`
				);
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	});

	// vremya on #1188: a run cannot be stopped once started, so a layout
	// behind that refreshed the moment a write landed kept the next line
	// typed waiting. It refreshes once every command has answered and a
	// beat has gone by.
	test('a layout behind takes a write once the page has gone quiet, and comes back with it', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				const root = async (name) => {
					await rootTab(page, name).click();
					await until(() => shown(page), (shownName) => shownName === name);
					await app.idle();
				};
				await root('tail');
				await root('main');
				const kept = page.locator('section.root > .content > .tab-body.behind');
				const hidden = () => kept.evaluate((el) => el.textContent.includes('coffee'));
				await app.submit('occur coffee');
				await app.idle();
				assert.equal(await hidden(), false, 'the layout behind refreshed with the write');
				await until(hidden, (has) => has);
				const seen = await app.spyOnRunner();
				await root('tail');
				assert.deepEqual(await seen(), [], 'the return ran a command');
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	});
});

describe('a layout left in the moment after a write', () => {
	// vremya on #1188: the tab left before the layouts behind caught up was
	// drawn at their older epoch, a change, and its panes ran at it and
	// again as it caught up. Each tail here runs once: `main`'s for the
	// write, and `tail`'s as it comes forward; their boxes tell them apart.
	test('runs nothing more as it goes behind', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				for (const name of ['tail', 'main']) {
					await rootTab(page, name).click();
					await until(() => shown(page), (shownName) => shownName === name);
					await app.idle();
				}
				const seen = await app.spyOnRunner();
				await app.submit('occur coffee');
				await page.evaluate(() =>
					[...document.querySelectorAll('.root-bar [role="tab"]')].find((t) => t.dataset.layout === 'tail').click()
				);
				await until(() => shown(page), (shownName) => shownName === 'tail');
				await app.idle();
				// Not a wait for rest: a layout behind takes the page's epoch
				// once the CLI is settled and QUIET_MS (web/src/lib/run.ts, a
				// second) has gone by (`lag`, Layout.svelte). Half as long again,
				// so that refresh has had its chance to run a tail.
				await page.waitForTimeout(1500);
				await app.idle();
				const tails = {};
				for (const argv of await seen())
					if (argv[0] === 'tail' && argv.includes('--json')) {
						const n = argv[argv.indexOf('-n') + 1];
						tails[n] = (tails[n] ?? 0) + 1;
					}
				assert.equal(Object.keys(tails).length, 2, `not two tails: ${JSON.stringify(tails)}`);
				assert.deepEqual(Object.values(tails), [1, 1], `a tail ran more than once: ${JSON.stringify(tails)}`);
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	});
});

describe('a maximize keeps every layout mounted', () => {
	// da-x7xjg, after vremya on #1188: the maximized pane is the tree's own,
	// laid over it, so a restore shows the layout in front still drawn and
	// mounts nothing, the layouts kept behind it included.
	test('the restore mounts no pane and no layout', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				const bodies = () => page.locator('section.root > .content > .tab-body').count();
				for (const name of ['tail', 'main']) {
					await rootTab(page, name).click();
					await until(() => shown(page), (shownName) => shownName === name);
					await app.idle();
				}
				assert.equal(await bodies(), 2, 'tail was not kept behind main');
				const mark = () => page.evaluate(() => document.querySelectorAll('section.pane').forEach((p) => (p.__kept = true)));
				const unkept = () => page.evaluate(() => [...document.querySelectorAll('section.pane')].filter((p) => !p.__kept).length);
				await mark();
				await maximizeButton(page, 'side').click();
				await page.locator('section[data-pane="side"] > button.maximize[aria-pressed="true"]').waitFor();
				assert.equal(await bodies(), 2, 'the maximize let the kept layout go');
				await maximizeButton(page, 'side').click();
				await until(() => titles(page), (seen) => seen.join() === 'dayview,cli,tail,collect');
				assert.equal(await bodies(), 2, 'the restore let the kept layout go');
				assert.equal(await unkept(), 0, 'the restore mounted a pane again');
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	});
});

describe('the layout brought on is drawn at the size it lands at', () => {
	// da-466lv: the root's frame is a box of another size for each kind of
	// layout in front — a split's on its frame, a single pane's inside its
	// 1px outline — and the layout a swipe brings on was laid out in the
	// one in front, so every widget that measures its box drew twice: once
	// beside, 2px off, and again as it landed.

	/** The first widget body of the layout in front, or of the one beside it: its laid-out size. */
	const body = (page, which) =>
		page
			.locator(`section.root > .content > .tab-body${which === 'beside' ? '.beside' : ':not(.behind)'} .body`)
			.first()
			.evaluate((el) => [el.getBoundingClientRect().width, el.getBoundingClientRect().height]);

	/** Put a finger on `over`, drag it `dx` and hold it there while `read` runs; then let go. */
	async function holding(page, over, dx, read) {
		await over.evaluate((el) => el.scrollIntoView({ block: 'nearest' }));
		const box = await over.boundingBox();
		const x = box.x + box.width / 2;
		const y = box.y + box.height / 2;
		const cdp = await page.context().newCDPSession(page);
		const at = (type, touchPoints) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints });
		await at('touchStart', [{ x, y }]);
		for (let i = 1; i <= 6; i++) await at('touchMove', [{ x: x + (dx * i) / 6, y }]);
		try {
			return await read();
		} finally {
			await at('touchEnd', []);
			await cdp.detach();
		}
	}

	/** Swipe from the layout in front to `to` over `over`: the body's size beside, and at rest. */
	async function across(page, over, dx, to) {
		const beside = await holding(page, over, dx, async () => {
			await until(() => page.locator('section.root > .content > .tab-body.beside .body').count(), (n) => n > 0);
			return body(page, 'beside');
		});
		await until(() => shown(page), (t) => t === to);
		await atRest(page.locator('section.root > .content'));
		return { beside, rest: await body(page, 'front') };
	}

	const same = ({ beside, rest }, label) =>
		assert.ok(
			beside.every((v, i) => Math.abs(v - rest[i]) < 0.5),
			`${label}: laid out at ${beside.join('x')} beside and ${rest.join('x')} where it lands`
		);

	test('a split root brought on from a single pane, and a single pane from a split', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				const repl = await wideRepl(app);
				await scrollX(repl, true);
				same(await across(page, repl, -120, 'tail'), 'tail, beside main');
				const tail = page.locator('section.root > .content .body').first();
				await scrollX(tail, false);
				same(await across(page, tail, 120, 'main'), 'main, beside tail');
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	});
});

describe('a widget that takes the axis itself', () => {
	test('a one-finger drag across the nowview band leaves the tab alone', async () => {
		await phone.solo(async ({ page }) => {
			await pane(page, 'side').locator('[role="tab"]', { hasText: 'nowview' }).click();
			await pastTheWindow(page);
			// The BAND declares the axis, not the widget: the margin above it
			// is room a swipe may start in (da-rskp).
			const band = pane(page, 'side').locator('.nowview-band');
			await band.locator('svg.svg').waitFor();
			assert.equal(await band.getAttribute('data-pans'), 'x');
			assert.equal(await pane(page, 'side').locator('.nowview').getAttribute('data-pans'), null);
			const content = pane(page, 'side').locator('> .content');
			await swipeOver(page, band, -120, 0);
			await atRest(content);
			assert.equal(await activeTab(page, 'side'), 'nowview', 'a drag across the band moved the tab');
			await swipeOver(page, band, 120, 0);
			await atRest(content);
			assert.equal(await activeTab(page, 'side'), 'nowview', 'a drag back across the band moved the tab');
		});
	});
});

describe('a run of swipes: the window after a switch', () => {
	// vividn, 2026-10-25 (da-d9p5m): «when switching between tabs there
	// should be a certain brief time window where a swipe anywhere on the new
	// tab keeps switching tabs, even if otherwise a widget would have taken
	// that swipe internally» — «this goes for both inner pane tabs and global
	// tabs».
	test('inside the window a swipe over the nowview band moves the tab; after it the band keeps it', async () => {
		await phone.solo(async ({ page }) => {
			const side = pane(page, 'side');
			const content = side.locator('> .content');
			const band = side.locator('.nowview-band');
			const tab = (name) => side.locator('[role="tab"]', { hasText: name }).click();
			await tab('nowview');
			await band.locator('svg.svg').waitFor();
			await tab('tail');
			await pastTheWindow(page);

			// A swipe lands on the nowview, and the next one over its band,
			// which a drag across is otherwise the band's own, moves on.
			const body = side.locator('.body:not(.behind .body)');
			await scrollX(body, true);
			await swipeOver(page, body, -120, 0);
			await until(() => activeTab(page, 'side'), (t) => t === 'nowview');
			const pan = await band.evaluate((el) => el.querySelector('.slide')?.style.translate);
			await swipeOver(page, band, -120, 0);
			await until(() => activeTab(page, 'side'), (t) => t === 'custom');
			assert.equal(await band.evaluate((el) => el.querySelector('.slide')?.style.translate), pan, 'the band panned under the tab’s swipe');

			// A tap on the tab opens the window as well.
			await tab('nowview');
			await swipeOver(page, band, 120, 0);
			await until(() => activeTab(page, 'side'), (t) => t === 'tail');

			// And past it the band takes the drag, as it always did.
			await tab('nowview');
			await pastTheWindow(page);
			await swipeOver(page, band, -120, 0);
			await atRest(content);
			assert.equal(await activeTab(page, 'side'), 'nowview', 'a drag across the band moved the tab after the window');
		});
	});

	test('a swipe the window passes on ends it: the next one over a scroller is the scroller’s', async () => {
		// da-bgve9: a swipe the frame does not take, with no tab that way, is
		// the reader working in the tab, and the run is over. Under the
		// tail, a pane whose FIRST tab is a CLI widget with a line wider than it.
		const replFirst = {
			version: 1,
			name: 'main',
			root: {
				id: 'root',
				active: 0,
				bar,
				tabs: [
					{
						id: 'root-tab',
						content: {
							id: 'col',
							direction: 'column',
							ratios: [0.5, 0.5],
							children: [
								widgetPane('tail', 'tail'),
								{
									id: 'wide',
									active: 0,
									bar,
									tabs: [
										{ id: 'wide-repl', content: { id: 'wide-repl-w', kind: 'cli', settings: {} } },
										{ id: 'wide-custom', content: { id: 'wide-custom-w', kind: 'custom', settings: {} } }
									]
								}
							]
						}
					}
				]
			}
		};
		await phone.solo(
			async (app) => {
				const { page } = app;
				await app.submit(`occur ${'x'.repeat(60)}`);
				await app.submit('tail');
				const wide = pane(page, 'wide');
				const body = wide.locator('.body:not(.behind .body)');
				const tab = (name) => wide.locator('[role="tab"]', { hasText: name }).click();
				await tab('custom');
				await tab('cli');
				// `cli` is the first tab: a swipe right has no tab to go to.
				await swipeOver(page, body, 120, 0, { x: 0.2, y: 0.5 });
				const [at, most] = await body.evaluate((el) => [el.scrollLeft, el.scrollWidth - el.clientWidth]);
				assert.ok(at < most, 'the CLI widget does not scroll sideways — this case needs a wider line');
				await swipeOver(page, body, -120, 0, { x: 0.8, y: 0.5 });
				await atRest(wide.locator('> .content'));
				assert.equal(await activeTab(page, 'wide'), 'cli', 'the window took a swipe after one it passed on');
				assert.ok((await body.evaluate((el) => el.scrollLeft)) > at, 'the scroller under the finger did not take the swipe');
			},
			JSON.stringify(replFirst)
		);
	});

	test('after a layout switch a swipe over a tabbed pane moves the layout; after the window, the pane’s tab', async () => {
		await withApp(
			async ({ page }) => {
				const root = (name) => rootTab(page, name).click();
				const body = () => pane(page, 'side').locator('.body:not(.behind .body)');
				await root('tail');
				await until(() => shown(page), (name) => name === 'tail');
				await root('main');
				await until(() => shown(page), (name) => name === 'main');
				await scrollX(body(), true);
				await swipeOver(page, body(), -120, 0);
				await until(() => shown(page), (name) => name === 'tail');

				await root('main');
				await until(() => shown(page), (name) => name === 'main');
				assert.equal(await activeTab(page, 'side'), 'tail', 'the inner pane moved its tab in the root’s window');
				await pastTheWindow(page);
				await scrollX(body(), true);
				await swipeOver(page, body(), -120, 0);
				await until(() => activeTab(page, 'side'), (t) => t === 'nowview');
				assert.equal(await shown(page), 'main', 'the swipe after the window moved the layout');
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	});
});

// vividn, 2026-10-31: «on the first and last tab, add an elastic effect for
// trying to swipe further», and «maybe we have wrap be an option you can
// enable» (da-25qs9). `main` is the first layout here and `tail` the last.
describe('past the first or last tab', () => {
	const ROOT = 'section.root > .content';
	const STRIP = '.swipe-strip';

	/** A finger on the page: where it goes, what it reads there, and its lift. */
	async function finger(page, x, y) {
		const cdp = await page.context().newCDPSession(page);
		const at = { x, y, dx0: 0, dy0: 0 };
		await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [at] });
		return {
			/** Move by small steps, as a finger does, to `dx` along x, or `dy` down. */
			async to(dx, dy = 0) {
				for (let i = 1; i <= 6; i++)
					await cdp.send('Input.dispatchTouchEvent', {
						type: 'touchMove',
						touchPoints: [{ x: at.x + at.dx0 + ((dx - at.dx0) * i) / 6, y: at.y + at.dy0 + ((dy - at.dy0) * i) / 6 }]
					});
				at.dx0 = dx;
				at.dy0 = dy;
			},
			async lift() {
				await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
				await cdp.detach();
			}
		};
	}

	/** The tab in front's offset in `content`, in px: 0 with no transform. */
	const offsetOf = (page, content = ROOT) =>
		page.locator(content).evaluate((el) => {
			const t = el.querySelector(':scope > .tab-body:not(.behind)')?.style.transform ?? '';
			return Number(/translate[XY]\((-?[\d.]+)px\)/.exec(t)?.[1] ?? 0);
		});
	const texture = (page) => page.locator(STRIP).evaluate((el) => parseFloat(el.style.backgroundPosition));
	const stripMiddle = async (page) => {
		const box = await page.locator(STRIP).boundingBox();
		return box.y + box.height / 2;
	};
	/** The root tabs' names, in order. */
	const tabNames = (page) => page.locator('.root-bar [role="tab"]').evaluateAll((all) => all.map((t) => t.dataset.layout));
	/**
	 * Turn «Wrap tabs when swiping» over where it lives (da-99g5q): More's
	 * «settings» opens the settings place, a tab at the end of the bar,
	 * which back leaves and this closes, so the swipes meet only the tabs
	 * they had (da_1519fev6). Resolves with whether it was on before.
	 */
	const wrap = async (page) => {
		const before = await tabNames(page);
		await settingsDoor(page);
		const box = page.locator('section.pane[data-title="settings"]').getByRole('checkbox', { name: 'Wrap tabs when swiping' });
		await box.waitFor();
		await until(() => shown(page), (name) => name === 'settings');
		const was = await box.isChecked();
		await box.click();
		await page.goBack();
		await until(() => shown(page), (name) => name !== 'settings');
		await page.evaluate(() => window.datum.shell.close(window.datum.layout.current().root.tabs.findIndex((t) => t.layout === 'settings')));
		await until(() => tabNames(page), (t) => t.join() === before.join());
		await atRest(page.locator(ROOT));
		return was;
	};

	/** Pull past an end, and see the tab give, less for each px, and go home with no tab changed. */
	async function gives(page, x, dir, name) {
		const y = await stripMiddle(page);
		// Where earlier swipes left it: the texture stands at that plus the tab's offset.
		const worn = await texture(page);
		const held = await finger(page, x, y);
		await held.to(dir * 100);
		const first = await offsetOf(page);
		const textureFirst = await texture(page);
		await held.to(dir * 160);
		const second = await offsetOf(page);
		await held.to(dir * 220);
		const third = await offsetOf(page);
		assert.ok(dir * first > 0 && dir * first < 60, `60px past the swipe's start moved it ${first}px: no give, or no resistance`);
		assert.ok(third * dir > second * dir && second * dir > first * dir, `it does not follow the finger: ${first}, ${second}, ${third}`);
		assert.ok(dir * (third - second) < dir * (second - first), `no less for each px: ${first}, ${second}, ${third}`);
		assert.ok(Math.abs(textureFirst - worn - first) < 0.01, `the texture left the tab: ${textureFirst}, ${first}`);
		await held.lift();
		await atRest(page.locator(ROOT));
		assert.equal(await offsetOf(page), 0, 'it did not go back');
		assert.equal(await texture(page), worn, 'the texture did not go back');
		assert.equal(await shown(page), name, 'a give changed the tab');
	}

	test('on the first tab and the last a drag gives, less the further, and goes back; the open way follows the finger whole', async () => {
		await withApp(
			async ({ page }) => {
				await gives(page, 60, 1, 'main');
				// The open way, from the first tab: with no resistance.
				const y = await stripMiddle(page);
				let held = await finger(page, 230, y);
				await held.to(-140);
				assert.equal(await offsetOf(page), -100, 'the open way has resistance');
				await held.lift();
				await until(() => shown(page), (name) => name === 'tail');
				await pastTheWindow(page);

				await gives(page, 230, -1, 'tail');
				held = await finger(page, 60, y);
				await held.to(140);
				assert.equal(await offsetOf(page), 100, 'the open way has resistance');
				await held.lift();
				await until(() => shown(page), (name) => name === 'main');
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	});

	test('a drag past an end and back the open way goes on as a swipe, and a short one moves nothing', async () => {
		await withApp(
			async ({ page }) => {
				const y = await stripMiddle(page);
				const held = await finger(page, 200, y);
				await held.to(30);
				assert.equal(await offsetOf(page), 0, 'a drag short of a swipe moved the tab');
				await held.to(100);
				assert.ok((await offsetOf(page)) > 0);
				await held.to(-140);
				assert.equal(await offsetOf(page), -100);
				await held.lift();
				await until(() => shown(page), (name) => name === 'tail');
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	});

	test('over a tabbed pane on its end, the root gives, and the pane stays', async () => {
		await withApp(
			async ({ page }) => {
				const body = pane(page, 'side').locator('.body:not(.behind .body)');
				await scrollX(body, false);
				const tab = await activeTab(page, 'side');
				const box = await body.boundingBox();
				const held = await finger(page, box.x + box.width * 0.2, box.y + box.height / 2);
				await held.to(140);
				assert.ok((await offsetOf(page)) > 0, 'the root did not give');
				assert.equal(await offsetOf(page, '[data-pane="side"] > .content'), 0, 'the pane moved as well');
				await held.lift();
				await atRest(page.locator(ROOT));
				assert.equal(await activeTab(page, 'side'), tab);
				assert.equal(await shown(page), 'main');
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	});

	/** A column taller than the phone, so the root scrolls, with a two-tab pane barred at the left. */
	const tall = {
		version: 1,
		name: 'main',
		root: {
			id: 'root',
			active: 0,
			bar,
			tabs: [
				{
					id: 'root-tab',
					content: {
						id: 'col',
						direction: 'column',
						// Five, so the root scrolls with the output closed and taking no room (da_u6ng35af).
						ratios: [0.2, 0.2, 0.2, 0.2, 0.2],
						children: [
							{
								id: 'wide',
								active: 0,
								bar,
								tabs: [
									{ id: 'wide-tail', content: { id: 'wide-tail-w', kind: 'tail', settings: {} } },
									{ id: 'wide-custom', content: { id: 'wide-custom-w', kind: 'custom', settings: {} } }
								]
							},
							{
								id: 'upright',
								active: 1,
								bar: { ...bar, edge: 'left' },
								tabs: [
									{ id: 'up-tail', content: { id: 'up-tail-w', kind: 'custom', settings: {} } },
									{ id: 'up-custom', content: { id: 'up-custom-w', kind: 'custom', settings: {} } }
								]
							},
							widgetPane('one', 'tail'),
							widgetPane('two', 'tail'),
							widgetPane('three', 'tail')
						]
					}
				}
			]
		}
	};

	test('with nothing above a nested pane it gives itself; along an axis the page scrolls, the page scrolls', async () => {
		await phone.solo(
			async ({ page }) => {
				const wide = pane(page, 'wide');
				const box = await wide.locator('.body:not(.behind .body)').boundingBox();
				const held = await finger(page, box.x + 40, box.y + box.height / 2);
				await held.to(140);
				const gave = await offsetOf(page, '[data-pane="wide"] > .content');
				assert.ok(gave > 0 && gave < 100, `the only frame with tabs gave ${gave}px`);
				await held.lift();
				await atRest(wide.locator('> .content'));
				assert.equal(await activeTab(page, 'wide'), 'tail');

				// A pane barred at the left swipes up and down, on its last tab
				// with no tab that way, and the page has room: it is the page's.
				const scroller = page.locator(ROOT);
				const room = await scroller.evaluate((el) => el.scrollHeight - el.clientHeight);
				assert.ok(room > 0, 'the root does not scroll — this case needs a taller layout');
				const upright = pane(page, 'upright');
				await upright.evaluate((el) => el.scrollIntoView({ block: 'start' }));
				await scroller.evaluate((el) => (el.scrollTop = 0));
				const at = await upright.boundingBox();
				await swipe(page, at.x + at.width / 2, Math.min(at.y + at.height / 2, 500), 0, -120);
				await until(() => scroller.evaluate((el) => el.scrollTop), (top) => top > 0);
				assert.equal(await offsetOf(page, '[data-pane="upright"] > .content'), 0, 'the pane gave where the page could scroll');
			},
			JSON.stringify(tall)
		);
	});

	test('with reduced motion nothing moves and the tab stays', async () => {
		await withApp(
			async ({ page }) => {
				await watch(page.locator(ROOT));
				await swipe(page, 60, await stripMiddle(page), 220, 0);
				await rested(page, page.locator(ROOT));
				assert.deepEqual(await moved(page), []);
				assert.equal(await shown(page), 'main');
			},
			{ ...PHONE, reducedMotion: 'reduce', prepare: twoLayouts }
		);
	});

	test('with «Wrap tabs when swiping» on, a swipe past each end lands on the other, coming from the way the finger went, and it survives a reload', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				assert.equal(await wrap(page), false, 'it starts on');

				// Past the first, toward the right: the last tab comes on from the left.
				const y = await stripMiddle(page);
				const beside = () =>
					page.locator(ROOT).evaluate((el) => {
						const [front, next] = [':scope > .tab-body:not(.behind)', ':scope > .tab-body.behind.beside'].map((s) => el.querySelector(s));
						const [f, n] = [front, next].map((b) => b.getBoundingClientRect());
						return { frontLeft: f.left, frontRight: f.right, nextLeft: n.left, nextRight: n.right };
					});
				let held = await finger(page, 60, y);
				await held.to(140);
				let at = await beside();
				assert.equal(await offsetOf(page), 100, 'a wrap has resistance');
				assert.ok(at.nextRight <= at.frontLeft + 2 && at.frontLeft - at.nextRight < 20, `the last tab is not on the left: ${JSON.stringify(at)}`);
				await held.lift();
				await until(() => shown(page), (name) => name === 'tail');
				await pastTheWindow(page);

				// Past the last, toward the left: the first comes on from the right.
				held = await finger(page, 230, y);
				await held.to(-140);
				at = await beside();
				assert.ok(at.nextLeft >= at.frontRight - 2 && at.nextLeft - at.frontRight < 20, `the first tab is not on the right: ${JSON.stringify(at)}`);
				await held.lift();
				await until(() => shown(page), (name) => name === 'main');

				await app.reload();
				await pastTheWindow(page);
				await swipe(page, 60, await stripMiddle(page), 220, 0);
				await until(() => shown(page), (name) => name === 'tail');

				// Off again: the same swipe stays.
				await pastTheWindow(page);
				assert.equal(await wrap(page), true, 'the reload lost it');
				await swipe(page, 230, await stripMiddle(page), -220, 0);
				await atRest(page.locator(ROOT));
				await rested(page, page.locator(ROOT));
				assert.equal(await shown(page), 'tail', 'with it off a swipe past the end changed the tab');
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	});

	test('wrapping among three, each end goes to the other, not to the tab beside it', async () => {
		await withApp(
			async ({ page }) => {
				assert.deepEqual(await page.locator('.root-bar [role="tab"]').evaluateAll((all) => all.map((t) => t.dataset.layout)), ['main', 'tail', 'dayview']);
				await wrap(page);
				const y = await stripMiddle(page);
				await swipe(page, 60, y, 220, 0);
				await until(() => shown(page), (name) => name === 'dayview');
				await pastTheWindow(page);
				await swipe(page, 230, await stripMiddle(page), -220, 0);
				await until(() => shown(page), (name) => name === 'main');
			},
			{
				...PHONE,
				prepare: (context) =>
					context.addInitScript(
						(json) => localStorage.setItem('datum.layout.root.v1', json),
						JSON.stringify({ names: ['main', 'tail', 'dayview'], active: 0 })
					)
			}
		);
	});

	test('wrapping, a swipe over a tabbed pane on its end goes round the root, and the pane stays', async () => {
		await withApp(
			async ({ page }) => {
				await wrap(page);
				const body = pane(page, 'side').locator('.body:not(.behind .body)');
				await scrollX(body, false);
				const tab = await activeTab(page, 'side');
				await swipeOver(page, body, 120, 0, { x: 0.2, y: 0.5 });
				await until(() => shown(page), (name) => name === 'tail');
				await pastTheWindow(page);
				await rootTab(page, 'main').click();
				assert.equal(await activeTab(page, 'side'), tab, 'the pane wrapped as well as the root');
			},
			{ ...PHONE, prepare: twoLayouts }
		);
	});
});
