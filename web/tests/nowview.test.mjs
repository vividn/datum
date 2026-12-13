// The nowview widget's HANDLES (da-57vj4): the outermost label of each of
// its two time axes is one (da-b9glf) — the relative axis's far label, and the
// clock's first. Hover it, or press a finger on it, and a wheel of the
// ladder's steps opens around it (down to 30s and up to 12h, never to the
// snapshot, which is the widget's «show history» turned off, da-hklaz); a
// step keeps the handle's place and gives it the step's time, so the window
// rescales by their ratio, and a drag along the axis moves the handle's
// time under the finger, to a window of any length. They replaced the − / +
// beside the far label (da-ndzl). The window is the widget's setting, kept
// in the session and in a saved layout when asked. The snapshot, which
// draws no axis, has none: nothing lies over its chips.
//
// Delta-blind on purpose: each step is held to the `--history` the seam was
// handed and to the handles' words, never to "the picture changed".
//
// One of 3 files split from nowview.test.mjs by topic, so each stays well
// inside test.mjs's 300 s file cap (da-5rpcr); the helpers they share are
// support/nowview.mjs.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { ON_COLLECT, sharedApp, startApp, stopApp, todayAt, withApp } from './support/app.mjs';
import { DESKTOP, activeTab, choose, chooseRoot, draft, pane, pastTheWindow, rested, settled, swipe } from './support/layout.mjs';
import { until } from './support/until.mjs';
import { PANE, handle, handleWords, notch, asked, handled, beside, hover, farIs, onTicks, soloNowview, TOUCH } from './support/nowview.mjs';
import { registerHooks } from 'node:module';

// panes.ts imports its neighbours as `.js`, as Vite resolves them.
registerHooks({
	resolve(specifier, context, next) {
		if (/^\.\/.*\.js$/.test(specifier) && context.parentURL?.includes('/src/lib/'))
			return next(specifier.replace(/\.js$/, '.ts'), context);
		return next(specifier, context);
	}
});

const { historyArg, ladderAround, stepMinutes } = await import('../src/lib/panes.ts');

before(startApp);
after(stopApp);

// ONE APP for the two tests on the default screen (da-6b3dj, sharedApp in
// support/app.mjs); the one that steps the window does it in a room, the
// step being a session setting of `main`'s nowview. Every other test opens
// its own: a screen, clock, touch or seeded draft of its own, or a reload.
const shared = sharedApp();

/** The open wheel's notches, the longer (up) then the shorter, nearest first, and how clear each is. */
const wheelOf = (page) =>
	page.locator('.nowview-wheel').evaluate((w) => {
		const of = (sign) =>
			[...w.querySelectorAll('.notch')]
				.filter((n) => Math.sign(Number(n.style.getPropertyValue('--k'))) === sign)
				.sort((a, b) => Math.abs(a.style.getPropertyValue('--k')) - Math.abs(b.style.getPropertyValue('--k')))
				.map((n) => [n.dataset.step, Number(getComputedStyle(n).opacity)]);
		return { at: w.querySelector('.notch.held').dataset.at, up: of(1), down: of(-1) };
	});

/**
 * The window `n` rungs of the ladder up (down, for `n` < 0) from a handle saying
 * `words` makes of a window `w` minutes long: the window scaled about the
 * anchor by the rung over the handle's time. A handle stands on its axis's
 * rightmost tick (da-273ug), so its words are that tick's.
 */
const steppedFrom = (w, words, n) => {
	const h = stepMinutes(words.replace(/^t?[-+]/, ''));
	const { up, down } = ladderAround(h);
	const rung = n > 0 ? up[n - 1] : down[-n - 1];
	return { rung, window: historyArg((w * stepMinutes(rung)) / h) };
};

/** Every nowview widget's settings in a layout tree. */
function nowviewSettings(node, out = []) {
	if (node?.kind === 'nowview') out.push(node.settings);
	for (const child of [...(node?.tabs ?? []), ...(node?.children ?? [])]) {
		nowviewSettings(child.content ?? child, out);
	}
	return out;
}

describe('the nowview widget', () => {
	test('a diamond on each axis, over no label, and no − / +', async () => {
		await shared.solo(async ({ page }) => {
			const where = await beside(page, PANE);
			// On the 30m window's rightmost relative tick (da-273ug).
			assert.equal(where.far, '-10m');
			assert.deepEqual(where.wrong, []);
			assert.deepEqual(await handled(page), ['-10m']);
			const clock = await page.locator(`${PANE} .nowview-handles .handle[data-axis="abs"]`).getAttribute('data-at');
			assert.match(clock, /^\d\d:\d\d(:\d\d)?$/);
			assert.equal(await page.locator(`${PANE} .nowview-steps, ${PANE} .step`).count(), 0, 'the − / + are still drawn');
		});
	});

	// da-9hmqg, vividn: «make the outline of the handles a bit higher
	// contrast so that it's more clear they are clickable/draggable». The
	// ratio of what is painted, against the first ancestor that paints, beside
	// the axis rules' `--rule` against the same ground.
	test('a handle is drawn at a clearly higher contrast than a rule', async () => {
		await shared.solo(async ({ page }) => {
			await page.locator(`${PANE} .nowview-handles .handle`).first().waitFor();
			const m = await page.locator(`${PANE} .nowview-handles .handle`).first().evaluate((h) => {
				const parse = (color) => (color.match(/[\d.]+/g) ?? []).map(Number);
				const channel = (c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
				const lum = ([r, g, b]) => 0.2126 * channel(r / 255) + 0.7152 * channel(g / 255) + 0.0722 * channel(b / 255);
				const ratio = (a, b) => {
					const [light, dark] = [lum(a), lum(b)].sort((x, y) => y - x);
					return Math.round(((light + 0.05) / (dark + 0.05)) * 100) / 100;
				};
				let ground = [0, 0, 0];
				for (let node = h.parentElement; node; node = node.parentElement) {
					const bg = parse(getComputedStyle(node).backgroundColor);
					if (bg[3] === undefined || bg[3] > 0) {
						ground = bg.slice(0, 3);
						break;
					}
				}
				const probe = document.createElement('span');
				probe.style.color = 'var(--rule)';
				h.parentElement.append(probe);
				const rule = parse(getComputedStyle(probe).color).slice(0, 3);
				probe.remove();
				const fill = parse(getComputedStyle(h, '::before').backgroundColor).slice(0, 3);
				return { border: ratio(fill, ground), rule: ratio(rule, ground), ground: `rgb(${ground})` };
			});
			assert.ok(m.border >= 2.5 && m.border >= 1.75 * m.rule, `handle ${m.border}:1, rule ${m.rule}:1 on ${m.ground}`);
		});
	});

	// da-5whsm: the diamonds stay where they stand. On its tick near now
	// (da-273ug), the relative one stands past the pill the window centres on,
	// so it counts from the pill: a pill standing under it is what counts from
	// the window's right edge.
	test('with the cursor set the window centres on it, and the diamonds stay, counting from the pill', async () => {
		await withApp(
			async ({ page }) => {
				const rel = page.locator(`${PANE} .nowview-handles .handle[data-axis="rel"]`);
				await rel.waitFor();
				const was = await rel.boundingBox();
				await page.evaluate((ms) => window.datum.cursor.set(new Date(ms)), todayAt(9, 0));
				// Centred: the window's −15m to +15m, and its surroundings on to ±45m.
				await page.waitForFunction(
					(pane) => [...document.querySelectorAll(`${pane} svg.svg .tick-label`)].some((l) => l.textContent === 't+45m'),
					PANE
				);
				const where = await beside(page, PANE);
				assert.match(where.far, /^t\+\d+m$/);
				assert.deepEqual(where.wrong, []);
				const now = await rel.boundingBox();
				assert.ok(Math.abs(now.x - was.x) <= 0.5 && Math.abs(now.y - was.y) <= 0.5, `the diamond went from ${was.x} to ${now.x}`);
			},
			{ clock: todayAt(12, 0) }
		);
	});

	test('click the handle of a 30m window, on its tick: a number steps it a rung over the tick and closes them, and the handle opens them again about its new time', async () => {
		await shared.room('steps', async (app) => {
			const { page } = app;
			await beside(page, PANE);
			const words = await handleWords(page);
			await hover(page, '-30m');
			// The next step either way clear, those beyond it fading: the ladder about the tick's time.
			const wheel = await wheelOf(page);
			const { up, down } = ladderAround(stepMinutes(words.slice(1)));
			assert.equal(wheel.at, words);
			assert.deepEqual(wheel.up.map(([s]) => s), up.slice(0, 4));
			assert.deepEqual(wheel.down.map(([s]) => s), down.slice(0, 4));
			for (const side of [wheel.up, wheel.down]) {
				assert.equal(side[0][1], 1, `the next step is not clear: ${JSON.stringify(side)}`);
				assert.ok(side[1][1] < 1 && side[2][1] < side[1][1] && side[3][1] < side[2][1], `the steps beyond do not fade: ${JSON.stringify(side)}`);
			}
			const seen = await app.spyOnRunner();

			const one = steppedFrom(30, words, 1);
			await notch(page, one.rung).click();
			await asked(page, one.window);
			// A number taken closes them (da-ux1h8, vividn: «After selecting one, close the menu»).
			await page.locator('.nowview-wheel').waitFor({ state: 'detached' });
			// The redrawn picture moves the handles, and lands after the CLI is idle (da-4e35a).
			await farIs(page, `-${one.window}`);
			const again = await handleWords(page);
			await hover(page, again);
			const two = steppedFrom(stepMinutes(one.window), again, 1);
			assert.deepEqual((await wheelOf(page)).up.map(([s]) => s), ladderAround(stepMinutes(again.slice(1))).up.slice(0, 4));
			await notch(page, two.rung).click();
			await asked(page, two.window);
			await page.locator('.nowview-wheel').waitFor({ state: 'detached' });
			await farIs(page, `-${two.window}`);

			// Leaving the handle closes the wheel.
			await hover(page, two.window);
			await page.mouse.move(1, 1);
			await page.locator('.nowview-wheel').waitFor({ state: 'detached' });
			assert.ok(
				!(await seen()).some((a) => a[0] === 'nowview' && a[a.indexOf('--history') + 1] === '0'),
				'a step reached the snapshot'
			);
			assert.deepEqual(app.errors, []);
		});
	});

	// vividn, on the clock's handle: «sensible round absolute times that you can
	// pick that scale in a similar fashion. does not have to be powers of two».
	test('on the clock’s 14:50 tick in a 30m window to 15:00, 14:40 makes the window 60m; the relative numbers end at 30s and 12h', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				await beside(page, PANE);
				await app.spyOnRunner();
				assert.equal(await page.locator(`${PANE} .nowview-handles .handle[data-axis="abs"]`).getAttribute('data-at'), '14:50');
				await hover(page, '14:50');
				const wheel = await wheelOf(page);
				assert.deepEqual(wheel.up.map(([s]) => s), ['14:45', '14:40', '14:30', '14:15']);
				assert.deepEqual(wheel.down.map(([s]) => s), ['14:55', '14:58', '14:59', '14:59:30']);
				await notch(page, '14:40').click();
				await asked(page, '60m');
				await app.idle();
				assert.deepEqual(app.errors, [], 'datum did not take a window off the ladder');
			},
			{ viewport: { width: 460, height: 700 }, prepare: (context) => context.addInitScript(draft, soloNowview({ history: '30m' })) }
		);
		// Past the ladder's ends a handle's wheel has no step that way (da-wd6h5):
		// its steps that way are the ladder's past the tick's time, to its end.
		for (const [history, far, side, end] of [
			['24h', '-24h', 'up', '12h'],
			['1m', '-1m', 'down', '30s']
		]) {
			await withApp(
				async ({ page }) => {
					await beside(page, PANE);
					const ladder = ladderAround(stepMinutes((await handleWords(page)).slice(1)))[side];
					await hover(page, far);
					const steps = (await wheelOf(page))[side].map(([s]) => s);
					assert.deepEqual(steps, ladder.slice(0, 4), `${history}'s wheel goes on ${side}`);
					assert.ok(ladder.length <= 4 && (!ladder.length || ladder.at(-1) === end), `${history}'s ladder ${side}: ${ladder}`);
				},
				{ ...DESKTOP, prepare: (context) => context.addInitScript(draft, soloNowview({ history })) }
			);
		}
	});

	test('a finger: hold the far handle and drag down two notches, the numbers going down with it, and the window steps two longer', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				await beside(page, PANE);
				await app.spyOnRunner();
				const words = await handleWords(page);
				const box = await handle(page, '-30m').boundingBox();
				await swipe(page, box.x + box.width / 2, box.y + box.height / 2, 0, 68);
				await asked(page, steppedFrom(30, words, 2).window);
				// A swipe's lift takes its notch and puts the wheel away.
				await page.locator('.nowview-wheel').waitFor({ state: 'detached' });
				assert.deepEqual(app.errors, []);
			},
			{ ...TOUCH, prepare: (context) => context.addInitScript(draft, soloNowview({ history: '30m' })) }
		);
	});

	// da-x9mzc, vividn: «Make these a bit bigger font so that you can see
	// them better … offset the times some to the left so they are not
	// obscured by the thumb … right now the transparency doesn't change, so
	// trying to change more than 3 steps becomes invisible».
	test('a wheel turned four steps shows the pick clear and fades from it, in words bigger than 11px', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				await beside(page, PANE);
				const ladder = ladderAround(stepMinutes((await handleWords(page)).slice(1))).up;
				const box = await handle(page, '-30m').boundingBox();
				const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
				await hover(page, '-30m');
				// A step's turn is the notches' spacing, as drawn.
				const notchPx = await page.locator('.nowview-wheel').evaluate((w) => {
					const y = (k) => w.querySelector(`.notch[data-k="${k}"]`).getBoundingClientRect().y;
					return y(1) - y(2);
				});
				await page.mouse.down();
				// Down, the way the longer ones come under the pointer (da-ux1h8).
				await page.mouse.move(x, y + 4 * notchPx, { steps: 8 });
				await page.locator('.nowview-wheel .notch.picked[data-k="4"]').waitFor();
				const { up, down } = await wheelOf(page);
				const clear = Object.fromEntries([...up, ...down]);
				// The tick's longer steps, as many as show around the pick: picked the fourth.
				assert.deepEqual(up.map(([s]) => s), ladder.slice(0, 8));
				assert.equal(clear[ladder[3]], 1, `the pick is not clear: ${JSON.stringify(up)}`);
				assert.ok(clear[ladder[2]] === 1 && clear[ladder[4]] === 1, `its neighbours are not clear: ${JSON.stringify(up)}`);
				assert.ok(clear[ladder[1]] < 1 && clear[ladder[0]] < clear[ladder[1]], `no fade below the pick: ${JSON.stringify(up)}`);
				assert.ok(clear[ladder[5]] < 1 && clear[ladder[6]] < clear[ladder[5]], `no fade above the pick: ${JSON.stringify(up)}`);
				const size = await page.locator('.nowview-wheel .notch.picked').evaluate((n) => parseFloat(getComputedStyle(n).fontSize));
				assert.ok(size > 11, `the notches' words are ${size}px`);
				// Pressed with them open, the drag only turned them: its lift, held
				// still first so nothing coasts, takes nothing, and a click on the
				// pick takes it (da-k7ddx) and closes them (da-ux1h8).
				await page.waitForTimeout(150);
				await page.mouse.up();
				await page.locator('.nowview-wheel:not([data-turning]) .notch.picked[data-k="4"]').waitFor();
				assert.equal(await page.locator('.nowview-wheel .notch.held').getAttribute('data-at'), await handleWords(page), 'the lift took a number');
				const held = await handleWords(page);
				await app.spyOnRunner();
				await page.locator('.nowview-wheel .notch.picked').click();
				await page.locator('.nowview-wheel').waitFor({ state: 'detached' });
				await asked(page, steppedFrom(30, held, 4).window);
				assert.deepEqual(app.errors, []);
			},
			{ ...DESKTOP, prepare: (context) => context.addInitScript(draft, soloNowview({ history: '30m' })) }
		);
	});

	test('the numbers stand off to the handle’s left, big: a tap opens them, a swipe on them only browses, a tap on one takes it and closes them, and a tap on the handle puts them away', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				await beside(page, PANE);
				await app.spyOnRunner();
				const words = await handleWords(page);
				await handle(page, '-30m').tap();
				await page.locator(`.nowview-wheel .notch.held[data-at="${words}"]`).waitFor();
				const seen = await page.locator(PANE).evaluate((p) => {
					const h = p.querySelector('.nowview-handles .handle').getBoundingClientRect();
					const all = [...document.querySelectorAll('.nowview-wheel .notch')];
					return { off: all.map((n) => h.left - n.getBoundingClientRect().right), size: parseFloat(getComputedStyle(all[0]).fontSize), n: all.length };
				});
				assert.equal(seen.n, 9);
				// Left of it, every one (da-ux1h8, vividn: «Open menu on left side of diamond»).
				assert.ok(seen.off.every((o) => o >= 0), `a number is not left of the handle: ${seen.off}`);
				assert.ok(seen.size >= 20, `the numbers' words are ${seen.size}px`);
				// Four either side of the pick, fading slowly outward and none gone
				// (da-n22c5, vividn: «decrease the rate at which it becomes
				// transparent so that one more level in each direction can be seen»).
				for (const side of Object.values(await wheelOf(page)).slice(1)) {
					const clear = side.map(([, o]) => o);
					assert.equal(clear.length, 4, `not four a side: ${JSON.stringify(side)}`);
					assert.ok(clear.every((o, i) => o > 0 && (i === 0 || o < clear[i - 1])), `not fading outward: ${JSON.stringify(side)}`);
					assert.ok(clear[3] >= 0.25 && clear[2] > 0.45, `faded too fast: ${JSON.stringify(side)}`);
				}

				await handle(page, '-30m').tap();
				await page.locator('.nowview-wheel').waitFor({ state: 'detached' });
				await handle(page, '-30m').tap();
				// Down two of them, from the one it stands on, held still before the
				// lift so nothing coasts: the lift chooses nothing and leaves them
				// open on the pick (da-k7ddx, vividn: «scroll through it with a
				// swipe (without selecting anything)»).
				const on = await page.locator('.nowview-wheel .notch.held').boundingBox();
				await swipe(page, on.x + on.width / 2, on.y + on.height / 2, 0, 68, 6, 16, 192);
				await page.locator('.nowview-wheel:not([data-turning]) .notch.picked[data-k="2"]').waitFor();
				await page.waitForTimeout(300);
				const windows = await page.evaluate(() => window.__datumSeen.filter((a) => a[0] === 'nowview' && a.includes('--history')).map((a) => a[a.indexOf('--history') + 1]));
				assert.deepEqual(windows.filter((w) => w !== '30m'), [], 'the swipe changed the window');
				assert.equal(await page.locator('.nowview-wheel .notch.held').getAttribute('data-at'), words, 'the swipe took a number');
				assert.equal(await page.locator('.nowview-wheel .notch.picked').getAttribute('data-k'), '2', 'the numbers moved on after the lift');
				// A tap on the picked number takes it, and closes them.
				await page.locator('.nowview-wheel .notch.picked').tap();
				await asked(page, steppedFrom(30, words, 2).window);
				await page.locator('.nowview-wheel').waitFor({ state: 'detached' });
				assert.deepEqual(app.errors, []);
			},
			{ ...TOUCH, prepare: (context) => context.addInitScript(draft, soloNowview({ history: '30m' })) }
		);
	});

	// da-ux1h8, vividn: «Make the scrolling smooth rather than notched. Flip
	// direction so that scrolling matches thumb direction, should be able to
	// do momentum scrolling.»
	test('a finger on the open numbers moves them with it, part way between steps, and the lift settles them on a step', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				await beside(page, PANE);
				await handle(page, '-30m').tap();
				const held = page.locator('.nowview-wheel .notch.held');
				const y = async () => {
					const b = await held.boundingBox();
					return b.y + b.height / 2;
				};
				const from = await y();
				const notchPx = await page.locator('.nowview-wheel').evaluate((w) => parseFloat(w.style.getPropertyValue('--notch')));
				const cdp = await page.context().newCDPSession(page);
				const x = (await held.boundingBox()).x + 20;
				const t0 = Date.now() / 1000;
				const touch = (type, dy, ms) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: type === 'touchEnd' ? [] : [{ x, y: from + dy }], timestamp: t0 + ms / 1000 });
				// Up 1.4 notches: the numbers go up as far, not a whole step.
				await touch('touchStart', 0, 0);
				for (let i = 1; i <= 7; i++) await touch('touchMove', (-1.4 * notchPx * i) / 7, i * 16);
				// The last move drawn: a pointer's moves land a frame at a time.
				const moved = (await until(y, (at) => Math.abs(at - from + 1.4 * notchPx) <= 1, 2000).catch(y)) - from;
				assert.ok(Math.abs(moved + 1.4 * notchPx) <= 1, `under the finger the numbers moved ${moved}px, the finger ${-1.4 * notchPx}px`);
				// Held still, then let go: they settle on the nearest step, the shorter one under the handle.
				await touch('touchEnd', 0, 7 * 16 + 300);
				await cdp.detach();
				await page.locator('.nowview-wheel:not([data-turning]) .notch.picked[data-k="-1"]').waitFor();
				const rest = (await y()) - from;
				assert.ok(Math.abs(rest + notchPx) <= 0.5, `settled ${rest}px from where it opened, a step is ${-notchPx}px`);
				assert.deepEqual(app.errors, []);
			},
			{ ...TOUCH, prepare: (context) => context.addInitScript(draft, soloNowview({ history: '30m' })) }
		);
	});

	for (const reducedMotion of ['no-preference', 'reduce'])
		test(`a flick on the open numbers ${reducedMotion === 'reduce' ? 'stops at its lift under reduced motion' : 'coasts on past more than a step, and settles on one'}`, async () => {
			await withApp(
				async (app) => {
					const { page } = app;
					await beside(page, PANE);
					await handle(page, '-30m').tap();
					const on = await page.locator('.nowview-wheel .notch.held').boundingBox();
					// Down two notches in 32ms: the longer side, which has the room.
					await swipe(page, on.x + on.width / 2, on.y + on.height / 2, 0, 68, 4, 8);
					await page.locator('.nowview-wheel:not([data-turning])').waitFor({ state: 'attached' });
					await page.waitForTimeout(100);
					const k = Number(await page.locator('.nowview-wheel .notch.picked').getAttribute('data-k'));
					if (reducedMotion === 'reduce') assert.equal(k, 2, 'the numbers coasted');
					else assert.ok(k > 3, `the flick stopped on ${k}, two from its lift`);
					const turn = await page.locator('.nowview-wheel').evaluate((w) => parseFloat(w.style.getPropertyValue('--turn')) / parseFloat(w.style.getPropertyValue('--notch')));
					assert.equal(turn, k, 'they came to rest between steps');
					assert.deepEqual(app.errors, []);
				},
				{ ...TOUCH, reducedMotion, prepare: (context) => context.addInitScript(draft, soloNowview({ history: '30m' })) }
			);
		});

	// da-ihn00, vividn, 2026-12-01: «the time select menu on the white diamond
	// menu often takes 2-3 clicks to actually select a time. It should be
	// one». A coast's tail moves the numbers under a pixel a frame for a second
	// and more: still, to a person, and a press there takes the number it is on.
	for (const [arm, opts] of [
		['a mouse', { viewport: { width: 1000, height: 800 } }],
		['a finger', { ...TOUCH, viewport: { width: 390, height: 844 } }]
	])
		test(`with ${arm}, one press on a number takes it once a flick's coast looks still, its glide not yet ended`, async () => {
			await withApp(
				async (app) => {
					const { page } = app;
					const touch = !!opts.device;
					await beside(page, PANE);
					const words = await handleWords(page);
					await (touch ? handle(page, '-30m').tap() : handle(page, '-30m').click());
					const on = await page.locator('.nowview-wheel .notch.held').boundingBox();
					const notchPx = await page.locator('.nowview-wheel').evaluate((w) => parseFloat(w.style.getPropertyValue('--notch')));
					const [x, y] = [on.x + on.width / 2, on.y + on.height / 2];
					// A flick down two steps, which coasts on past its lift. The mouse's
					// events carry their own clock, 8 ms apart, as `swipe`'s do: stamped
					// as they arrived, the lift's speed was the runner's, and on a loaded
					// one it read none and nothing coasted (da-u6vuf, as da-couf7).
					const flick = async () => {
						if (touch) return swipe(page, x, y, 0, 2 * notchPx, 4, 8);
						const cdp = await page.context().newCDPSession(page);
						const t0 = Date.now() / 1000;
						const mouse = (type, i) =>
							cdp.send('Input.dispatchMouseEvent', { type, x, y: y + (2 * notchPx * Math.min(i, 4)) / 4, button: 'left', buttons: type === 'mouseReleased' ? 0 : 1, clickCount: type === 'mouseMoved' ? 0 : 1, timestamp: t0 + (i * 8) / 1000 });
						await mouse('mouseMoved', -1);
						await mouse('mousePressed', 0);
						for (let i = 1; i <= 4; i++) await mouse('mouseMoved', i);
						await mouse('mouseReleased', 5);
						await cdp.detach();
					};
					const press = (at) => (touch ? page.touchscreen.tap(at.x, at.y) : page.mouse.click(at.x, at.y));
					// A press while they visibly coast only stops them (da-k7ddx): open, nothing taken.
					await app.spyOnRunner();
					await flick();
					// Seen moving within a few frames, not one: a glide's first frame
					// can move nothing, its timestamp from before the lift (da-wndyi).
					// A glide that has ended, or never began, is told apart from one
					// that moves slowly (da-u6vuf).
					const fast = await page.locator('.nowview-wheel').evaluate(
						(w) =>
							new Promise((resolve) => {
								const turn = () => parseFloat(w.style.getPropertyValue('--turn'));
								let [last, frames] = [turn(), 0];
								const frame = () => {
									const [step, gliding] = [Math.abs(turn() - last), w.hasAttribute('data-turning')];
									last = turn();
									if (step < 2 && gliding && ++frames < 8) return void requestAnimationFrame(frame);
									const n = w.querySelector('.notch.picked');
									const r = n.getBoundingClientRect();
									resolve({ step, gliding, frames, k: n.dataset.k, x: r.x + r.width / 2, y: r.y + r.height / 2 });
								};
								requestAnimationFrame(frame);
							})
					);
					assert.ok(fast.step >= 2 || fast.gliding, `the flick started no glide, or it ended unseen: the numbers stand on ${fast.k}, where the flick's own two steps left them`);
					assert.ok(fast.step >= 2, `the glide moved ${fast.step}px a frame for ${fast.frames} frames: not visibly moving`);
					await press(fast);
					// Settled, or closed by a take.
					await page.waitForFunction(() => !document.querySelector('.nowview-wheel[data-turning]'));
					assert.equal(await page.locator('.nowview-wheel').count(), 1, 'a press on moving numbers closed them');
					await rested(page, page.locator('.nowview-wheel'), { app });
					const windows = await page.evaluate(() => window.__datumSeen.filter((a) => a[0] === 'nowview' && a.includes('--history')).map((a) => a[a.indexOf('--history') + 1]));
					assert.deepEqual(windows.filter((w) => w !== '30m'), [], 'a press on moving numbers took one');
					// Closed and open again, on the handle's own time.
					await (touch ? handle(page, '-30m').tap() : handle(page, '-30m').click());
					await page.locator('.nowview-wheel').waitFor({ state: 'detached' });
					await (touch ? handle(page, '-30m').tap() : handle(page, '-30m').click());
					await page.locator('.nowview-wheel:not([data-turning]) .notch.picked.held').waitFor();
					await flick();
					// Seen moving, then a frame in which the numbers moved under a device pixel.
					const still = await page.evaluate(
						() =>
							new Promise((resolve) => {
								const turn = () => parseFloat(document.querySelector('.nowview-wheel')?.style.getPropertyValue('--turn'));
								let [last, moved] = [turn(), false];
								setTimeout(() => resolve(null), 4000);
								const frame = () => {
									const w = document.querySelector('.nowview-wheel');
									if (!w) return resolve(null);
									const step = Math.abs(turn() - last) * devicePixelRatio;
									last = turn();
									if (step >= 1) moved = true;
									else if (moved) {
										const n = w.querySelector('.notch.picked');
										const r = n.getBoundingClientRect();
										return resolve({ gliding: w.hasAttribute('data-turning'), k: Number(n.dataset.k ?? 0), x: r.x + r.width / 2, y: r.y + r.height / 2 });
									}
									requestAnimationFrame(frame);
								};
								requestAnimationFrame(frame);
							})
					);
					assert.ok(still, 'the flick never coasted, or never came to look still');
					assert.ok(still.gliding, 'the glide had ended as the numbers came to look still: nothing here tests its tail');
					assert.ok(still.k > 2, `the flick coasted to ${still.k}`);
					await app.spyOnRunner();
					await press(still);
					await page.locator('.nowview-wheel').waitFor({ state: 'detached' });
					await asked(page, steppedFrom(30, words, still.k).window);
					assert.deepEqual(app.errors, []);
				},
				{ ...opts, prepare: (context) => context.addInitScript(draft, soloNowview({ history: '30m' })) }
			);
		});

	test('held without moving, the numbers open before the lift', async () => {
		await withApp(
			async ({ page }) => {
				await beside(page, PANE);
				const box = await handle(page, '-30m').boundingBox();
				const cdp = await page.context().newCDPSession(page);
				const at = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
				await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [at] });
				assert.equal(await page.locator('.nowview-wheel').count(), 0, 'open as the finger landed');
				await page.locator(`.nowview-wheel .notch.held[data-at="${await handleWords(page)}"]`).waitFor();
				await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
				await page.locator('.nowview-wheel .notch.held').waitFor();
			},
			{ ...TOUCH, prepare: (context) => context.addInitScript(draft, soloNowview({ history: '30m' })) }
		);
	});

	test('a drag of the far handle along the axis to halfway to now doubles the window, and the ticks follow', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				await beside(page, PANE);
				await app.spyOnRunner();
				const box = await handle(page, '-30m').boundingBox();
				const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
				const now = await anchorX(page);
				await page.mouse.move(x, y);
				await page.mouse.down();
				await page.mouse.move((x + now) / 2, y, { steps: 6 });
				// Under the finger, with no words, and the picture scaled.
				assert.equal(await page.locator('.handle.dragged').textContent(), '');
				await page.mouse.up();
				await askedAbout(page, 60);
				await farIs(page, '-60m');

				// And to anywhere: three quarters of the way back is about 80m, off
				// the ladder, which datum is asked for as it is. About: on its tick
				// near now (da-273ug), a pixel is a percent of the diamond's reach.
				const again = await handle(page, '-60m').boundingBox();
				const [x2, y2] = [again.x + again.width / 2, again.y + again.height / 2];
				const now2 = await anchorX(page);
				await page.mouse.move(x2, y2);
				await page.mouse.down();
				await page.mouse.move(now2 - (now2 - x2) * 0.75, y2, { steps: 6 });
				await page.mouse.up();
				const last = () => page.evaluate(() => window.__datumSeen.filter((a) => a[0] === 'nowview').at(-1));
				const argv = await until(last, (a) => a && a[a.indexOf('--history') + 1] !== '60m');
				const history = argv[argv.indexOf('--history') + 1];
				const got = history.endsWith('s') ? parseFloat(history) / 60 : stepMinutes(history);
				assert.ok(Math.abs(got - 80) / 80 < 0.03 && !ladderAround(0).up.includes(history), `asked for ${history}`);
				await app.idle();
				assert.deepEqual(app.errors, []);
			},
			{ ...DESKTOP, prepare: (context) => context.addInitScript(draft, soloNowview({ history: '30m' })) }
		);
	});

	// da-2x9eq, vividn: «Let's always keep them where they are when the
	// nowsection is visible. Let's have them scale from the right edge too, so
	// that when you are panned far in the past they still have a nice zoooming
	// effect».
	// The diamond stands on its rightmost tick (da-273ug), which a pan moves
	// along the window: on another tick panned back than on now.
	test('panned an hour back, the diamonds stand on their ticks, and a drag scales about the right edge', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				const rel = page.locator(`${PANE} .nowview-handles .handle[data-axis="rel"]`);
				await rel.waitFor();
				const xOf = async () => {
					const b = await rel.boundingBox();
					return b.x + b.width / 2;
				};
				/** The instant at the picture's right edge, by its own axis, and that edge on screen. */
				const rightEdge = () =>
					page.locator(PANE).evaluate((p) => {
						const right = p.querySelector('svg.svg').closest('.picture').getBoundingClientRect().right;
						const g = p.querySelector('svg.svg [data-lo]');
						const [lo, hi] = ['lo', 'hi'].map((k) => new DOMPoint(Number(g.dataset[k]), 0).matrixTransform(g.getScreenCTM()).x);
						const [from, to] = ['from', 'to'].map((k) => Date.parse(g.dataset[k]));
						return { right, at: from + ((right - lo) / (hi - lo)) * (to - from) };
					});
				await onTicks(page);
				const panned = await xOf();
				const edge = await rightEdge();
				await app.spyOnRunner();

				// Halfway from the diamond to the right edge halves its distance: twice the window, the edge's instant kept.
				const y = await rel.boundingBox().then((b) => b.y + b.height / 2);
				await page.mouse.move(panned, y);
				await page.mouse.down();
				await page.mouse.move((panned + edge.right) / 2, y, { steps: 6 });
				await page.mouse.up();
				await asked(page, '60m');
				const argv = (await page.evaluate(() => window.__datumSeen)).filter((a) => a[0] === 'nowview').at(-1);
				assert.ok(argv.includes('--center'), `a drag panned back went home: ${argv.join(' ')}`);
				const kept = await until(rightEdge, (e) => Math.abs(e.at - edge.at) <= 15_000);
				assert.ok(Math.abs(kept.at - edge.at) <= 15_000, `the right edge moved ${(kept.at - edge.at) / 1000}s`);
				await onTicks(page);

				// On now, on their ticks again.
				await page.locator(`${PANE} .nowview-now`).click();
				await until(
					() => page.locator(`${PANE} .nowview-now`).count(),
					(n) => n === 0
				);
				await app.idle();
				await onTicks(page);
				assert.deepEqual(app.errors, []);
			},
			{
				...DESKTOP,
				clock: todayAt(12, 0),
				prepare: (context) => context.addInitScript(draft, soloNowview({ history: '30m', at: '11:00' }))
			}
		);
	});

	// da-5whsm, vividn, 2026-11-09: «the white diamonds in the nowview still
	// shift places if you select a time. They should stay in the same place».
	// As it was found on datum.day: the collect tab, a tap on the axis 160px
	// left of them. On the wall clock: held, the page's now is the picture's,
	// and the pill's anchor, now, never passed the axis it was drawn on.
	test('on now, a tap on the axis 160px left of the diamonds leaves them where they stood', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				const places = () =>
					page.locator(`${PANE} .nowview-handles .handle`).evaluateAll((hs) =>
						hs.map((h) => {
							const r = h.getBoundingClientRect();
							return [h.dataset.axis, Math.round(r.x + r.width / 2), Math.round(r.y + r.height / 2)];
						})
					);
				await page.locator(`${PANE} .nowview-handles .handle[data-axis="rel"]`).waitFor();
				await app.idle();
				const was = await places();
				const [, x, y] = was.find(([axis]) => axis === 'rel');
				await page.mouse.click(x - 160, y);
				await until(
					() => page.evaluate(() => window.datum.bar.pills().map((p) => p.kind)),
					(k) => k.includes('time')
				);
				await page.locator(`${PANE} svg.svg .instant-line`).first().waitFor({ state: 'attached' });
				await app.idle();
				assert.deepEqual(await places(), was);
				// And a tick of the page's clock on: `now` in #lib/clock.ts, once a
				// second, which rewrites the picture's `.now-clock`. It is all that
				// moves here, as a pill's picture is drawn at its instant with no
				// `.flow` to slide. Read at rest once it has (da-xpdyi).
				const clock = () => page.locator(`${PANE} .now-clock`).first().textContent();
				const ticked = await clock();
				await until(clock, (t) => t !== ticked);
				await rested(page, page.locator(`${PANE} .nowview-handles .handle[data-axis="rel"]`));
				assert.deepEqual(await places(), was);
				// And a resize: as far along the window as with no pill. Read at
				// rest: the widget places its handles in a ResizeObserver, which a
				// frame delivers after the layout a read forces, so a read first
				// finds them where they stood in pixels (da-cot7q, 0.468 for 0.398).
				const share = async () => {
					await rested(page, page.locator(`${PANE} .nowview-handles .handle[data-axis="rel"]`));
					return page.locator(PANE).evaluate((p) => {
						const f = p.querySelector('svg.svg').closest('.picture').getBoundingClientRect();
						const h = p.querySelector('.nowview-handles .handle[data-axis="rel"]').getBoundingClientRect();
						return (h.x + h.width / 2 - f.left) / f.width;
					});
				};
				const width = () => page.locator(PANE).evaluate((p) => p.querySelector('svg.svg').closest('.picture').getBoundingClientRect().width);
				const [before, wide] = [await share(), await width()];
				await page.setViewportSize({ width: 1100, height: 900 });
				await until(width, (w) => w > 0 && Math.abs(w - wide) > 20);
				await app.idle();
				const after = await until(share, (s) => Number.isFinite(s));
				assert.ok(Math.abs(after - before) < 0.005, `${before} along before the resize, ${after} after`);
			},
			{ ...DESKTOP, clock: null, home: ON_COLLECT }
		);
	});

	// da-byzc0, vividn: «the handles on the nowview should have their text
	// set to non selectable, right now when trying to drag it often just
	// selects the text which is annoying».
	for (const finger of [false, true])
		test(`a drag of a handle by ${finger ? 'a finger' : 'the mouse'} selects no text, and moves the window`, async () => {
			await withApp(
				async (app) => {
					const { page } = app;
					await beside(page, PANE);
					await app.spyOnRunner();
					const box = await handle(page, '-30m').boundingBox();
					const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
					const now = await anchorX(page);
					if (finger) await swipe(page, x, y, (now - x) / 2, 0);
					else {
						await page.mouse.move(x, y);
						await page.mouse.down();
						await page.mouse.move((x + now) / 2, y, { steps: 6 });
						await page.mouse.up();
					}
					await askedAbout(page, 60);
					await farIs(page, '-60m');
					assert.equal(await page.evaluate(() => window.getSelection().toString()), '');
					// And none of a handle's words can be taken, whatever the drag.
					// Read in one pass in the page, so no redraw lands between the
					// query and the look.
					const selectable = await page.evaluate(() =>
						[...document.querySelectorAll('.handle')]
							.filter((h) => getComputedStyle(h).userSelect !== 'none')
							.map((h) => h.dataset.at)
					);
					assert.deepEqual(selectable, []);
					assert.deepEqual(app.errors, []);
				},
				{ ...(finger ? TOUCH : DESKTOP), prepare: (context) => context.addInitScript(draft, soloNowview({ history: '30m' })) }
			);
		});

	test('a focused handle steps with up and down', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				await beside(page, PANE);
				await app.spyOnRunner();
				const one = steppedFrom(30, await handleWords(page), 1);
				await handle(page, '-30m').focus();
				await page.keyboard.press('ArrowUp');
				await asked(page, one.window);
				await page.keyboard.press('ArrowUp');
				await asked(page, steppedFrom(stepMinutes(one.window), `-${one.rung}`, 1).window);
				await page.keyboard.press('ArrowDown');
				await asked(page, one.window);
				assert.deepEqual(app.errors, []);
			},
			{ ...DESKTOP, prepare: (context) => context.addInitScript(draft, soloNowview({ history: '30m' })) }
		);
	});

	// da-vhwq: the window is a setting the widget moves ITSELF, so it is THIS
	// SESSION'S — it changes what this tab shows, the layout is not dirtied,
	// and a reload keeps it on this device (da-ray91). «Save options with
	// layout» is what hands it over; only then is it a draft edit, and only
	// then does `Save layout` write it down.
	test('the window is this session’s, and the draft and a save take it only when asked', async () => {
		await withApp(async (app) => { // reloads, and saves `main`
			const { page } = app;
			await app.spyOnRunner();
			await beside(page, PANE);
			const one = steppedFrom(30, await handleWords(page), 1);
			await hover(page, '-30m');
			await notch(page, one.rung).click();
			await asked(page, one.window);
			assert.equal(
				await page.locator('.root-bar [role="tab"].modified').count(),
				0,
				'the widget’s own step dirtied the layout'
			);

			await app.reload();
			await farIs(page, `-${one.window}`);
			assert.equal(
				await page.locator('.root-bar [role="tab"].modified').count(),
				0,
				'a kept session setting dirtied the layout'
			);

			await choose(page, 'nowview', 'Save options with layout');
			await page.waitForFunction(() => document.querySelector('.root-bar [role="tab"].modified'));

			// Now it is the draft's, and survives a reload on its own.
			await app.reload();
			await farIs(page, `-${one.window}`); // the draft kept the handed-over window

			// The root bar's save icon, on the `main` tab (da-0a5o).
			await chooseRoot(page, 'Save');
			await page.waitForFunction(() => !document.querySelector('.root-bar.modified'));
			const other = await app.newTab();
			const saved = await other.page.evaluate(() => window.datum.layouts.loadLayout('main'));
			assert.deepEqual(
				nowviewSettings(saved.root).map((s) => s.history),
				[one.window]
			);
		});
	});

	test('at 360px the handles do not widen the pane', async () => {
		await withApp(
			async ({ page }) => {
				const tab = page.locator('[role="tab"]', { hasText: 'nowview' });
				if (await tab.count()) await tab.click();
				await page.locator(`${PANE} svg.svg`).waitFor();
				const box = await page.locator(`${PANE} .body:not(.behind .body)`).evaluate((b) => ({
					scroll: b.scrollWidth,
					client: b.clientWidth
				}));
				assert.ok(box.scroll <= box.client, `nowview scrolls sideways: ${JSON.stringify(box)}`);
				assert.ok(await handle(page, '-30m').isVisible());
			},
			{ viewport: { width: 360, height: 640 } }
		);
	});
});

/**
 * The x of the picture's now — the anchor a handle scales about: the
 * instant its now-line stands for (`data-now`, in the picture's own units),
 * which datum draws a gap past it (da-ygpto).
 */
const anchorX = (page) =>
	page.locator(`${PANE} svg.svg .current-time-line`).evaluate((line) => {
		const at = new DOMPoint(Number(line.getAttribute('data-now')), 0).matrixTransform(line.ownerSVGElement.getScreenCTM());
		return at.x;
	});

/**
 * Wait for a window of about `m` minutes, to a percent: a drag lands where the
 * mouse let go, which can be a fraction of a pixel off a whole minute (3599s for
 * 60m, with the destination rail left of the pane on a desktop, da_ny50xf4t).
 */
const askedAbout = (page, m) =>
	page.waitForFunction((m) => {
		const argv = window.__datumSeen.filter((a) => a[0] === 'nowview').at(-1);
		const h = argv?.[argv.indexOf('--history') + 1] ?? '';
		const parts = [...h.matchAll(/(\d+(?:\.\d+)?)([hms])/g)];
		return parts.length > 0 && Math.abs(parts.reduce((t, [, n, u]) => t + Number(n) * { h: 60, m: 1, s: 1 / 60 }[u], 0) - m) < m / 100;
	}, m);

// ── off the picture (da-ndzl) ────────────────────────────────────────
//
// vividn, 2026-09-17: the corner + / − lay over the tiny snapshot's first
// chip — «music: true» read «sic: true». The steps now sit beside the far
// axis label, and the snapshot, having no axis, has none. The handles that
// replaced them (da-57vj4) are the labels themselves.
//
// da-7q8r retired the chips from the webview altogether — they are the
// CLI's `--labels`, which nothing here passes — so the snapshot is its
// bands and nothing else, and there is nothing left for a handle to cover.

describe('the nowview handles stay off the picture', () => {
	// `mobile`'s snapshot pane went in da-2hd21; the full window is what is left.
	test('390×664 in `mobile`: the full window has its handles over its labels', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				// A minute back: the clock is held, and a switch made AT now
				// is a band of no width yet.
				await app.runLine('switch music true -t -1');
				await app.runLine('switch mood happy -t -1');
				await page.evaluate(() => window.datum.run(['occur', 'coffee']));

				// The full window stands BESIDE the collect widget now rather
				// than behind a tab of it (da-hkjp), so there is nothing to
				// tap: it is already drawn.
				const where = await beside(page, `section[data-pane="nowview"]`);
				assert.equal(where.far, '-10m');
				assert.deepEqual(where.wrong, []);
				assert.deepEqual(app.errors, []);
			},
			{ viewport: { width: 390, height: 664 }, device: { isMobile: true, hasTouch: true }, home: ON_COLLECT }
		);
	});

	// The tab stack is the phone's `main` tree (`[tail, nowview, custom]`)
	// rather than `mobile`, whose row 3 stopped being tabs (da-hkjp). What
	// is under test is a drag that begins on a handle inside a STACK, so any
	// shipped stack holding a nowview answers it.
	test('a tap on a handle opens its wheel and a tap on a notch steps it and closes it; a sideways drag on one scales, and never moves the tab', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				const fields = pane(page, 'side');
				await fields.locator('[role="tab"]', { hasText: 'nowview' }).click();
				await beside(page, 'section[data-pane="side"]');
				await app.spyOnRunner();
				/** Every `--history` a nowview was asked for; the snapshot beside it asks too. */
				const histories = () =>
					page.evaluate(() =>
						window.__datumSeen.filter((a) => a[0] === 'nowview').map((a) => a[a.indexOf('--history') + 1])
					);
				const one = steppedFrom(30, await handleWords(page, '-', 'section[data-pane="side"]'), 1);
				await handle(page, '-30m', 'section[data-pane="side"]').tap();
				await notch(page, one.rung).tap();
				await page.waitForFunction((w) => window.__datumSeen.some((a) => a[0] === 'nowview' && a.includes(w)), one.window);
				// A number taken closes them (da-ux1h8).
				await page.locator('.nowview-wheel').waitFor({ state: 'detached' });

				// A sideways drag on the far handle, either way, is the
				// handle's: the window scales, and the pane keeps its tab.
				await beside(page, 'section[data-pane="side"]');
				await pastTheWindow(page);
				const was = (await histories()).length;
				const box = await handle(page, '-60m', 'section[data-pane="side"]').boundingBox();
				// Away from now: on its tick near now, the diamond has the room that way (da-273ug).
				await swipe(page, box.x + box.width / 2, box.y + box.height / 2, -40, 0);
				await page.waitForFunction((n) => window.__datumSeen.filter((a) => a[0] === 'nowview').length > n, was);
				await settled(page);
				await app.idle();
				assert.equal(await activeTab(page, 'side'), 'nowview', 'a drag on a handle moved the tab');
				const scaled = (await histories()).at(-1);
				assert.notEqual(scaled, one.window, 'a drag of the handle did not rescale the window');
				assert.deepEqual(app.errors, []);
			},
			{ ...TOUCH, viewport: { width: 390, height: 664 } }
		);
	});

	test('a redraw mid-press does not lose the press', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				await beside(page, PANE);
				await app.spyOnRunner();
				const one = steppedFrom(30, await handleWords(page), 1);
				await hover(page, '-30m');
				const box = await notch(page, one.rung).boundingBox();
				await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
				await page.mouse.down();
				await page.locator(`${PANE} svg.svg`).evaluate((svg) => (svg.dataset.old = '1'));
				await page.evaluate(() => window.datum.run(['occur', 'coffee']));
				await page.waitForFunction((p) => {
					const svg = document.querySelector(`${p} svg.svg`);
					return svg && !svg.dataset.old;
				}, PANE);
				await page.mouse.up();
				await asked(page, one.window);
				assert.deepEqual(app.errors, []);
			},
			{ ...DESKTOP, clock: todayAt(12, 0) }
		);
	});
});
