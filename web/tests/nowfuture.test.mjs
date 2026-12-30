// The now view's future (da-nv4g5). vividn, 2026-12-01: «when you use the time
// slider in the time section of the collect widget and slide over into the
// future, the nowview should update appropriately to show the future … It
// should slide over into the future as you're sliding the time adjuster (and
// then slide back if you cancel or move the selected time over. When the
// nowview is in future mode, it also doesn't seem to allow you to select
// timepills by tapping on either axis. That only seems to work in the past»
//
// What is asserted is the window the picture on screen draws, read off its own
// attributes, and the pills on the bar.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { ON_COLLECT, startApp, stopApp, todayAt, withApp } from './support/app.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const NOW = todayAt(15);
/** Ten minutes short of midnight. */
const LATE = todayAt(23, 50);
const MINUTE = 60_000;
/** The clock's digits: a drag from their middle, the minutes, goes by one. */
const CLOCK = '[data-time-bubble] .clock';
const NOWVIEW = 'section.pane[data-title="nowview"]';
const SEED = ['setup mood --verb switch --states good,bad,meh', 'switch mood bad -t 13:00'];

const SCREENS = {
	desktop: { viewport: { width: 1000, height: 800 }, home: ON_COLLECT },
	phone: { viewport: { width: 390, height: 844 }, device: { isMobile: true, hasTouch: true }, home: ON_COLLECT }
};

/**
 * The instants the window shows, its frame's left edge to its now-line or
 * right edge; each stretch of the picture's axis, a now strip in it cutting it
 * in two; and where across the screen each axis runs.
 */
const shown = (page) =>
	page.evaluate((sel) => {
		const svg = document.querySelector(`${sel} svg.svg:not(.behind svg)`);
		const box = svg.getBoundingClientRect();
		const view = svg.viewBox.baseVal;
		const px = (u) => box.left + ((u - view.x) * box.width) / view.width;
		const stretches = [...svg.querySelectorAll('[data-lo]')].map((s) => ({
			lo: px(Number(s.getAttribute('data-lo'))),
			hi: px(Number(s.getAttribute('data-hi'))),
			from: Date.parse(s.getAttribute('data-from')),
			to: Date.parse(s.getAttribute('data-to'))
		}));
		const at = (x) => {
			const s = stretches.find((s) => x >= s.lo && x <= s.hi) ?? stretches[0];
			return s.from + ((x - s.lo) / (s.hi - s.lo)) * (s.to - s.from);
		};
		const frame = svg.closest('.picture').getBoundingClientRect();
		const ahead = svg.querySelector('.flow') && svg.querySelector('.current-time-line')?.getAttribute('data-now');
		const end = Math.min(frame.right, ahead ? px(Number(ahead)) : Infinity);
		const [rel, abs] = [svg.querySelector('path.axis'), svg.querySelector('path.clock-axis')].map((e) => e.getBoundingClientRect());
		const s = stretches[0];
		return { from: at(frame.left), to: at(end), stretches, pxPerMs: (s.hi - s.lo) / (s.to - s.from), absRow: (box.top + abs.bottom) / 2, relRow: (rel.top + box.bottom) / 2 };
	}, NOWVIEW);

/** Where along the screen the window `w` draws instant `t`. */
const xOf = (w, t) => {
	const s = w.stretches.find((s) => t >= s.from && t <= s.to);
	return s.lo + ((t - s.from) / (s.to - s.from)) * (s.hi - s.lo);
};

/** The cursor's instant, or none. */
const cursorAt = async (page) => {
	const c = await page.evaluate(() => window.datum.cursor.of());
	return c ? Date.parse(c.at) : null;
};

/**
 * The clock's box once it has stopped moving,
 * and what a press at its middle meets: the element there and the pointer
 * events the window has heard since, said when the time never comes (da-w4rrn:
 * only CI's load has failed it, every press reading no time).
 */
const aimed = (page) =>
	page.evaluate(async (sel) => {
		const box = () => {
			const r = document.querySelector(sel)?.getBoundingClientRect();
			return r && [r.x, r.y, r.width, r.height].map(Math.round);
		};
		let was = box();
		for (let frames = 0; frames < 60; frames++) {
			await new Promise(requestAnimationFrame);
			const now = box();
			if (String(now) === String(was)) break;
			was = now;
		}
		const say = (e) => (!e ? 'nothing' : `${e.localName}${(e.getAttribute('class') ?? '').split(/\s+/).filter((c) => c && !c.startsWith('svelte-')).map((c) => `.${c}`).join('')}`);
		// Each event once, its target's but a move's, and a run of one kind a count.
		const heard = (window.__jogHeard = []);
		if (!window.__jogEars) {
			window.__jogEars = true;
			for (const type of ['pointerdown', 'pointermove', 'pointerup', 'pointercancel', 'lostpointercapture', 'dragstart', 'click'])
				addEventListener(type, (e) => window.__jogHeard.push(`${e.type}#${e.pointerId ?? ''}${e.pointerType ? ` ${e.pointerType}` : ''}${e.type === 'pointermove' ? '' : ` on ${say(e.target)}`}`), { capture: true });
		}
		window.__jogSaid = () => heard.reduce((runs, h) => (runs.at(-1)?.[0] === h ? runs.at(-1)[1]++ : runs.push([h, 1]), runs), []).map(([h, n]) => (n > 1 ? `${h} ×${n}` : h)).join(', ') || 'no pointer event';
		const [x, y, w, h] = was;
		const met = document.elementFromPoint(x + w / 2, y + h / 2);
		const part = document.querySelector(sel);
		return { x: x + w / 2, y: y + h / 2, met: `${say(met)} ${part.contains(met) ? 'in' : 'outside'} the clock, at ${was.join(',')}` };
	}, CLOCK);

/**
 * Press the clock and drag it right until the cursor reaches `want`,
 * lifting and pressing again where the screen's edge stops the finger: the
 * last press is still down when it returns, with the point it is at.
 */
async function jogTo(page, want) {
	const width = page.viewportSize().width;
	const told = [];
	for (let tries = 0; tries < 8; tries++) {
		const { x, y, met } = await aimed(page);
		await page.mouse.move(x, y);
		await page.mouse.down();
		let at = null;
		for (let d = 4; x + d < width - 2; d += 4) {
			await page.mouse.move(x + d, y);
			if ((at = await cursorAt(page)) >= want) return { x: x + d, y };
		}
		await page.mouse.up();
		const heard = await page.evaluate(() => window.__jogSaid());
		told.push(`pressed at ${Math.round(x)},${Math.round(y)} of ${width}px on ${met}, read ${at === null ? 'no time' : new Date(at).toISOString()}; heard ${heard}`);
	}
	assert.fail(`the clock's time never reached ${new Date(want).toISOString()}: ${told.join('; ')}`);
}

/** From a press at `p`, drag left until the cursor is at `want` or before it, still pressed. */
async function jogBack(page, p, want) {
	for (let d = 4; d < 1000; d += 4) {
		await page.mouse.move(p.x - d, p.y);
		const at = await cursorAt(page);
		if (at !== null && at <= want) return at;
	}
	assert.fail(`the clock's time never came back to ${new Date(want).toISOString()}`);
}

/** Wait for the window to show `at`. */
const holding = (page, at) =>
	until(
		() => shown(page),
		(w) => w.from <= at && w.to >= at
	);

/** The window once it shows `at` and the picture of it has landed, to press on. */
async function settled(app, at) {
	await holding(app.page, at);
	await app.idle();
	return holding(app.page, at);
}

/** Wait for the window to be on now again: the same left edge at the same scale as `was`, on now. */
const home = (page, was) =>
	until(
		() => shown(page),
		(w) => Math.abs(w.from - was.from) < MINUTE && Math.abs(w.pxPerMs / was.pxPerMs - 1) < 0.01
	);

for (const [screen, options] of Object.entries(SCREENS)) {
	const at = (fn, clock = NOW) =>
		withApp(
			async (app) => {
				for (const line of SEED) assert.equal((await app.run(line.split(' '))).code, 0, line);
				await app.redraw();
				await app.page.locator(CLOCK).waitFor();
				await app.page.locator(`${NOWVIEW} svg.svg .gridline`).first().waitFor({ state: 'attached' });
				await app.idle();
				await fn(app);
			},
			{ ...options, clock }
		);

	describe(`the now view's future, ${screen}`, () => {
		test('it follows the clock’s time past now before the lift, and is on now again once the time comes back or is cleared', async () => {
			await at(async ({ page }) => {
				const was = await shown(page);
				assert.ok(Math.abs(was.to - NOW) < MINUTE, `the window was not on now: it ends at ${new Date(was.to).toISOString()}`);

				// Within the one press's 30 notches of now, so it goes back past now too.
				const p = await jogTo(page, NOW + 20 * MINUTE);
				await holding(page, await cursorAt(page));
				await jogBack(page, p, NOW - 10 * MINUTE);
				await home(page, was);
				await page.mouse.up();
				await home(page, was);

				await jogTo(page, NOW + 120 * MINUTE);
				await page.mouse.up();
				await holding(page, await cursorAt(page));
				await page.locator('[data-now-button]').click();
				assert.equal(await cursorAt(page), null, 'now left a time');
				await home(page, was);
			});
		});

		test('a length running past now takes the window ahead to show all of it, a long one lengthening it, and shortened or cleared it is on now again', async () => {
			// da_rl9derdn, vividn, 2026-12-28: «IF you put a +dur from now, the nowview should go into the future to
			// show the positive duration».
			await at(async (app) => {
				const { page } = app;
				const was = await shown(page);
				const length = async (span, ahead = true) => {
					await page.evaluate((sel) => window.datum.cursor.point(sel), span && { rel: 0, span, ahead });
					await app.idle();
				};
				const whole = (span) =>
					until(
						() => shown(page),
						(w) => w.from <= NOW && w.to > NOW + span * MINUTE
					);
				const minutes = (was.to - was.from) / MINUTE;

				await length(20);
				await whole(20);
				// The length's band runs from now to its far end, over the now strip that cuts the axis there.
				await until(
					async () => {
						const w = await shown(page);
						const band = await page.locator(`${NOWVIEW} svg.svg:not(.behind svg) .cursor-span`).first().boundingBox();
						return { off: band.x + band.width - xOf(w, NOW + 20 * MINUTE), width: band.width, least: 20 * MINUTE * w.pxPerMs };
					},
					(b) => Math.abs(b.off) <= 2 && b.width >= b.least - 2
				);
				await length(null);
				await home(page, was);

				// Too long for the window: a longer one, which the shorter length keeps and the pills' going gives back.
				await length(minutes * 1.5);
				const long = await whole(minutes * 1.5);
				assert.ok(long.pxPerMs < was.pxPerMs * 0.9, 'the window is no longer than it was');
				await length(20, false);
				await until(
					() => shown(page),
					(w) => Math.abs(w.to - NOW) < MINUTE
				);
				await length(null);
				await home(page, was);

				await length(minutes * 1.5);
				await whole(minutes * 1.5);
				await length(20);
				await whole(20);
				await length(null);
				await home(page, was);
			});
		});

		test('the dur bubble dragged right from no time: the window ends on the whole length, still at each notch of a short one, and zooms out once for a long one', async () => {
			// da_rl9derdn: each notch is a new cursor (da_1j47wl8w).
			await at(async (app) => {
				const { page } = app;
				const span = () => page.evaluate(() => window.datum.cursor.of()?.span ?? 0);
				const frame = () => page.evaluate(() => new Promise((r) => requestAnimationFrame(() => r())));
				/** Press the bubble and drag it right a frame at a time until `done`, reading the window at each; still pressed. */
				const drag = async (done) => {
					const r = await page.locator('[data-dur-bubble]:visible').first().boundingBox();
					const [x, y] = [r.x + r.width / 2, r.y + r.height / 2];
					await page.mouse.move(x, y);
					await page.mouse.down();
					const seen = [];
					const room = page.viewportSize().width - 1 - x;
					for (let i = 1, steps = Math.min(room, 60); i < steps; i++) {
						const to = x + (i * room) / steps;
						await page.mouse.move(to, y);
						await frame();
						const w = await shown(page);
						seen.push({ span: await span(), now: xOf(w, NOW) });
						if (done(seen.at(-1).span)) break;
					}
					return seen;
				};
				const whole = async () => {
					const n = await span();
					return until(() => shown(page), (w) => w.from <= NOW && w.to >= NOW + n * MINUTE);
				};

				// The first notch takes the window ahead; the ones after it, all in view, leave it there.
				await drag((n) => n >= 2);
				await whole();
				await app.idle();
				// Once the glide there has come to rest: now stands on one pixel ten frames on.
				const { w: first } = await until(
					async () => {
						const a = await shown(page);
						for (let i = 0; i < 10; i++) await frame();
						const w = await shown(page);
						return { w, by: xOf(w, NOW) - xOf(a, NOW) };
					},
					(r) => Math.abs(r.by) < 0.1
				);
				await page.mouse.up();
				const near = await drag((n) => n >= 7);
				await page.mouse.up();
				assert.ok((await span()) >= 7, `the drag reached +${await span()}m`);
				const off = near.filter((f) => Math.abs(f.now - xOf(first, NOW)) > 2);
				assert.deepEqual(off, [], `a short length's notches moved now from ${Math.round(xOf(first, NOW))}px`);

				for (let swipes = 0; (await span()) < 40 && swipes < 6; swipes++) {
					await drag((n) => n >= 40);
					await page.mouse.up();
				}
				assert.ok((await span()) >= 40, `the drag reached +${await span()}m`);
				const far = await whole();
				assert.ok(far.pxPerMs < first.pxPerMs * 0.9, 'the window never zoomed out');

				// A notch a frame, faster than the zoom: it goes on out, never back to where it began.
				await page.evaluate(() => window.datum.cursor.point(null));
				await until(() => shown(page), (w) => Math.abs(w.pxPerMs / first.pxPerMs - 1) < 0.01);
				await app.idle();
				const scales = await page.evaluate(async (sel) => {
					const read = () => {
						const s = document.querySelector(`${sel} svg.svg:not(.behind svg) [data-lo]`);
						const svg = s.closest('svg.svg');
						const k = svg.getBoundingClientRect().width / svg.viewBox.baseVal.width;
						return ((s.dataset.hi - s.dataset.lo) * k * 60_000) / (Date.parse(s.dataset.to) - Date.parse(s.dataset.from));
					};
					// Before the first notch: on a slow box the zoom may be over by the first frame. At rest: the wait above ends within 1% of it.
					const all = [read()];
					for (let was; was !== all[0]; ) {
						was = all[0];
						await new Promise(requestAnimationFrame);
						all[0] = read();
					}
					// The first notch's frame began before it, as one on a busy page may (da_jovfgid4).
					const raf = window.requestAnimationFrame;
					const early = performance.now() - 10;
					window.requestAnimationFrame = (fn) => raf((t) => ((window.requestAnimationFrame = raf), fn(Math.min(t, early))));
					for (let i = 0; i < 40; i++) {
						if (i < 14) window.datum.cursor.point({ rel: 0, span: 27 + i, ahead: true });
						await new Promise(requestAnimationFrame);
						all.push(read());
					}
					return all;
				}, NOWVIEW);
				assert.ok(scales.at(-1) < scales[0] * 0.9, 'the notches never zoomed the window out');
				assert.ok(scales.slice(1).every((v, i) => v <= scales[i] * 1.01), `the zoom came back: ${scales.map((v) => v.toFixed(1)).join(' ')}`);
				// The zoom is under way while the notches still come, not begun again at each.
				assert.ok(scales[13] < scales[0] * 0.8, `the zoom waited for the notches to end: ${scales.map((v) => v.toFixed(1)).join(' ')}`);
				await whole();
			});
		});

		test('dragged past now, the window glides after the clock’s time, each step over several frames, and comes to rest on it', async () => {
			// da-8d5rq, vividn, 2026-12-03: «can we make the animation smoother in the nowview, when you pan into a
			// future time (by dragging right on the time adjuster in the collect widget). Right now it's quite jumpy».
			await at(async (app) => {
				const { page } = app;
				// Each frame, where the band draws ten minutes before now: one instant, whichever picture is on screen.
				await page.evaluate(
					([sel, t]) => {
						const xs = (window.__bandAt = []);
						const read = () => {
							const svg = document.querySelector(`${sel} svg.svg:not(.behind svg)`);
							const box = svg?.getBoundingClientRect();
							const view = svg?.viewBox.baseVal;
							const s = [...(svg?.querySelectorAll('[data-lo]') ?? [])].find((s) => t >= Date.parse(s.dataset.from) && t <= Date.parse(s.dataset.to));
							const u = s && Number(s.dataset.lo) + ((t - Date.parse(s.dataset.from)) / (Date.parse(s.dataset.to) - Date.parse(s.dataset.from))) * (Number(s.dataset.hi) - Number(s.dataset.lo));
							xs.push(s ? box.left + ((u - view.x) * box.width) / view.width : NaN);
							requestAnimationFrame(read);
						};
						requestAnimationFrame(read);
					},
					[NOWVIEW, NOW - 10 * MINUTE]
				);
				/** The frames read once the band has stood still six of them, or three seconds have gone. */
				const still = () =>
					page.evaluate(
						() =>
							new Promise((resolve) => {
								const from = performance.now();
								const look = () => {
									const xs = window.__bandAt.slice(-6);
									if ((xs.length === 6 && Math.max(...xs) - Math.min(...xs) < 0.5) || performance.now() - from > 3000) return resolve(window.__bandAt.length);
									requestAnimationFrame(look);
								};
								requestAnimationFrame(look);
							})
					);

				const slice = (a, b) => page.evaluate(([a, b]) => window.__bandAt.slice(a - 1, b), [a, b]);
				// Pressed again where the first move read no time, as jogTo does: under CI's load a press can miss it (da-w4rrn).
				const moves = [];
				let x, y, mark;
				for (let tries = 1; ; tries++) {
					({ x, y } = await aimed(page));
					await page.mouse.move(x, y);
					await page.mouse.down();
					mark = await still();
					await page.mouse.move(x + 16, y);
					const end = await still();
					if ((await cursorAt(page)) !== null) {
						moves.push({ d: 16, xs: await slice(mark, end) });
						mark = end;
						break;
					}
					await page.mouse.up();
					assert.ok(tries < 8, `no press on the clock's time took: heard ${await page.evaluate(() => window.__jogSaid())}`);
				}
				for (let d = 24; d <= 80; d += 8) {
					await page.mouse.move(x + d, y);
					const end = await still();
					moves.push({ d, xs: await slice(mark, end) });
					mark = end;
				}
				// Then faster than a glide ends: each move a frame or two after the last, and the band only ever goes on.
				const frames = () => page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))));
				for (let d = 88; d <= 160; d += 8) {
					await page.mouse.move(x + d, y);
					await frames();
				}
				const end = await still();
				const fast = { d: 160, xs: await slice(mark, end) };
				const back = Math.max(0, ...fast.xs.slice(1).map((v, i) => v - fast.xs[i]));
				assert.ok(fast.xs.at(-1) < fast.xs[0] - 40, `the fast moves took the window nowhere, the clock's time at ${new Date(await cursorAt(page)).toISOString()}: ${fast.xs.map(Math.round).join(' ')}`);
				// A lag counted twice came back 7-12 px, a frame dated before the step 0.6-5 px.
				assert.ok(back <= 0.5, `dragged on, the band came back ${back.toFixed(2)}px in one frame: ${fast.xs.map((v) => v.toFixed(1)).join(' ')}`);
				assert.ok((await cursorAt(page)) > NOW + 20 * MINUTE, 'the drag never took the clock’s time past now');
				const said = (m) => `at +${m.d}px: ${m.xs.map(Math.round).join(' ')}`;
				for (const m of moves) assert.ok(m.xs.every(Number.isFinite), `ten minutes before now left the picture, ${said(m)}`);
				const steps = moves.map((m) => ({ ...m, by: Math.abs(m.xs.at(-1) - m.xs[0]), most: Math.max(0, ...m.xs.slice(1).map((v, i) => Math.abs(v - m.xs[i]))) }));
				// The first step past now moves the window half of it: the jump the glide is for.
				assert.ok(steps.some((s) => s.by > 40), `no move took the window far: ${steps.map(said).join('; ')}`);
				for (const s of steps.filter((s) => s.by >= 8)) assert.ok(s.most <= s.by / 2, `a move's ${Math.round(s.by)}px came ${Math.round(s.most)}px in one frame, ${said(s)}`);

				// At rest where the window goes with no glide: under reduced motion, the clock's time pointed away and back.
				await page.mouse.up();
				await still();
				const t = await cursorAt(page);
				const xAt = async (at) => xOf(await shown(page), at);
				const glided = await xAt(t);
				await page.emulateMedia({ reducedMotion: 'reduce' });
				const point = async (at) => {
					await page.evaluate((at) => window.datum.cursor.point({ at: new Date(at) }), at);
					await app.idle();
					await still();
				};
				await point(t + 30 * MINUTE);
				const away = await xAt(t);
				await point(t);
				const direct = await xAt(t);
				assert.ok(Math.abs(away - direct) > 40, `pointed 30 minutes on, the window did not move: ${Math.round(away)}px, then ${Math.round(direct)}px`);
				assert.ok(Math.abs(glided - direct) <= 1, `the glide came to rest at ${Math.round(glided)}px, the window with none at ${Math.round(direct)}px`);
			});
		});

		for (const [how, moves, by] of [['a move', 1, 130], ['a fling', 6, 25]])
			test(`${how} of the clock’s time past now draws the axes there from its first frame, and they stay as datum’s picture lands`, async () => {
				// da_1ut3ql37, vividn, 2026-12-24: «prerender the axes and future so that there isn't a time where just
				// nothing appears before filling in when you scroll into the future».
				await at(async (app) => {
					const { page } = app;
					// datum's answers to the pane held back, so what the frames before one draw is what was drawn ahead.
					await page.evaluate(() => {
						window.__answered = 0;
						const previous = window.datum.setRunner(async (argv, ...rest) => {
							const result = await previous(argv, ...rest);
							if (argv[0] !== 'nowview' || String(rest[2]).endsWith(':standby')) return result;
							await new Promise((r) => setTimeout(r, 400));
							window.__answered++;
							return result;
						});
					});
					const { x, y } = await aimed(page);
					await page.mouse.move(x, y);
					await page.mouse.down();
					await page.evaluate(
						([sel, now]) => {
							const seen = (window.__future = []);
							const read = () => {
								requestAnimationFrame(read);
								const c = window.datum.cursor.of();
								if (!c || Date.parse(c.at) <= now) return;
								const svg = document.querySelector(`${sel} svg.svg:not(.behind svg)`);
								const [box, view, frame] = [svg.getBoundingClientRect(), svg.viewBox.baseVal, svg.closest('.picture').getBoundingClientRect()];
								const px = (u) => box.left + ((u - view.x) * box.width) / view.width;
								const [past, ahead] = [...svg.querySelectorAll('[data-lo]')].map((s) => s.dataset);
								const middle = (e) => e.getBoundingClientRect().left + e.getBoundingClientRect().width / 2;
								const ticks = [...svg.querySelectorAll('.plot > .tick')].map(middle);
								// Where the time past now starts and the time pointed at stands: neither in a picture that stops at now.
								const from = ahead ? px(Number(ahead.lo)) : px(Number(past.hi));
								const k = ahead && (Number(ahead.hi) - Number(ahead.lo)) / (Date.parse(ahead.to) - Date.parse(ahead.from));
								const at = ahead ? px(Number(ahead.lo) + (Date.parse(c.at) - Date.parse(ahead.from)) * k) : NaN;
								seen.push({
									at,
									room: frame.right - from,
									clocks: [...svg.querySelectorAll('.clock-label')].map(middle).filter((t) => t > from).length,
									next: Math.min(...ticks.filter((t) => t > at + 1)) - at,
									answered: window.__answered
								});
							};
							requestAnimationFrame(read);
						},
						[NOWVIEW, NOW]
					);
					for (let i = 1; i <= moves; i++) await page.mouse.move(x + i * by, y);
					const frames = await until(
						() => page.evaluate(() => window.__future),
						(f) => f.length > 20 && f.at(-1).answered > 0 && f.slice(-6).every((g) => Math.abs(g.at - f.at(-1).at) < 0.5)
					);
					await page.mouse.up();
					assert.deepEqual(app.errors, []);
					assert.ok(frames.filter((f) => !f.answered).length > 5, 'datum answered before the frames were read');
					assert.ok(frames.at(-1).room > 60, `the window never showed the future: ${frames.at(-1).room}px of it`);
					const said = (f) => JSON.stringify(f);
					for (const [i, f] of frames.entries()) {
						assert.ok(Number.isFinite(f.at) && f.clocks > 0, `frame ${i} stops at now: ${said(f)}`);
						// The relative axis counts from the time pointed at: its first tick after it stands as far on, whichever picture is on screen,
						// and Infinity with none drawn there. It may stand past the frame's edge: a gap of two ticks' spacing lies around the time.
						assert.ok(Math.abs(f.next - frames.at(-1).next) <= 1.5, `frame ${i}'s next tick stands ${f.next}px after the time, datum's ${frames.at(-1).next}px`);
						// And the band only ever goes on after it.
						if (moves === 1 && i) assert.ok(f.at <= frames[i - 1].at + 0.5, `frame ${i} came back ${f.at - frames[i - 1].at}px`);
					}
				});
			});

		test('a change logged ten minutes ahead is a box at its time with an arrow on, nothing of the state before it past now, and collect’s hint of one the same', async () => {
			// da-z8c3c, vividn, 2026-12-03: «it should show a small block at the given time with an arrow extending out
			// of it in the state color. Like the hint», and the time between now and it is empty.
			await at(async (app) => {
				const { page } = app;
				assert.equal((await app.run(['change', 'mood', 'good', '-t', '+10'])).code, 0);
				await app.redraw();
				await page.evaluate((t) => window.datum.cursor.point({ at: new Date(t) }), NOW + 12 * MINUTE);
				await settled(app, NOW + 12 * MINUTE);
				/** The marks `selector` finds on the picture on screen, along the screen. */
				const marks = (selector) =>
					page.evaluate(
						([sel, selector]) =>
							[...document.querySelectorAll(`${sel} svg.svg:not(.behind svg) ${selector}`)].map((el) => {
								const r = el.getBoundingClientRect();
								return { tag: el.localName, from: Date.parse(el.dataset.from ?? ''), fill: el.getAttribute('fill'), left: r.left, right: r.right };
							}),
						[NOWVIEW, selector]
					);
				/** The window and the marks of `selector` on it, read between two reads of the window that agree: it glides. */
				const look = (selector, ok = () => true) =>
					until(
						async () => {
							const [a, m, w] = [await shown(page), await marks(selector), await shown(page)];
							return { w, m, still: Math.abs(a.stretches[0].lo - w.stretches[0].lo) < 0.25 };
						},
						(r) => r.still && ok(r.m)
					);
				const { w, m } = await look('rect.block[data-field="mood"], path.ahead');
				const blocks = m.filter((b) => b.tag === 'rect');
				const nowX = xOf(w, NOW);
				const before = blocks.filter((b) => b.from < NOW);
				assert.ok(before.length, 'mood’s state before now is not drawn');
				for (const b of before) assert.ok(b.right <= nowX + 1, `the state before the change runs on past now, to ${Math.round(b.right - nowX)}px past it`);

				const at10 = xOf(w, NOW + 10 * MINUTE);
				const box = blocks.find((b) => b.from === NOW + 10 * MINUTE && Math.abs(b.left - at10) <= 1.5);
				assert.ok(box, `no box at the change's time, ${Math.round(at10)}px: ${JSON.stringify(blocks)}`);
				assert.ok(box.right - box.left <= 10, `the change is drawn on ${Math.round(box.right - box.left)}px, not as a box`);
				const arrow = m.find((a) => a.tag === 'path' && Math.abs(a.left - box.right) <= 1);
				assert.ok(arrow, `no arrow out of the box at ${Math.round(box.right)}px: ${JSON.stringify(m)}`);
				assert.equal(arrow.fill, box.fill, 'the arrow is not in the state’s color');
				assert.ok(arrow.right - arrow.left > 4, 'the arrow has no length');

				await page.locator(`section.pane[data-title="collect"] [data-field="mood"]`).first().click();
				const hinted = await look('.preview', (all) => all.length === 2);
				const [hbox, harrow] = ['rect', 'path'].map((tag) => hinted.m.find((h) => h.tag === tag));
				const at12 = xOf(hinted.w, NOW + 12 * MINUTE);
				assert.ok(Math.abs(hbox.left - at12) <= 2, `the hint does not start at the clock's time: ${Math.round(hbox.left)}px against ${Math.round(at12)}px`);
				assert.ok(hbox.right - hbox.left <= 10, `the hint runs ${Math.round(hbox.right - hbox.left)}px, not a box`);
				assert.ok(Math.abs(harrow.left - hbox.right) <= 2 && harrow.right - harrow.left > 4, `no arrow out of the hint: ${JSON.stringify(hinted.m)}`);
			});
		});

		test('entries planned for tomorrow are drawn from today, each once, and a state running into tomorrow is not', async () => {
			// da_3kjjz39t: no day ahead of today was asked for, so its lanes stayed empty.
			await at(async (app) => {
				const { page } = app;
				const lines = ['on focus -t 13:00', 'occur coffee -t +40', 'change mood good -t +5', 'change mood meh -t +45'];
				for (const line of lines) assert.equal((await app.runLine(line)).code, 0, line);
				await app.redraw();
				await page.evaluate((t) => window.datum.cursor.point({ at: new Date(t) }), LATE + 40 * MINUTE);
				await settled(app, LATE + 40 * MINUTE);
				const { w, marks } = await until(
					async () => {
						const read = () =>
							page.evaluate(
								// The stretch past now alone: the one before it holds copies its clip hides.
								([sel, now]) =>
									[...document.querySelectorAll(`${sel} svg.svg:not(.behind svg) :is(rect.block, path.ahead, .point-bg)`)]
										.filter((el) => Date.parse(el.closest('[data-lo]').dataset.from) >= now)
										.map((el) => {
											const r = el.getBoundingClientRect();
											return { kind: el.matches('.point-bg') ? 'dot' : el.localName, left: r.left, right: r.right };
										}),
								[NOWVIEW, LATE]
							);
						const [a, marks, w] = [await shown(page), await read(), await shown(page)];
						return { w, marks, still: Math.abs(a.stretches[0].lo - w.stretches[0].lo) < 0.25 };
					},
					(r) => r.still && r.marks.some((m) => m.kind === 'dot')
				);
				const minutesOn = (x) => {
					const s = w.stretches.find((s) => x >= s.lo - 1 && x <= s.hi + 1);
					return Math.round((s.from + ((x - s.lo) / (s.hi - s.lo)) * (s.to - s.from) - LATE) / MINUTE);
				};
				const of = (kind) => marks.filter((m) => m.kind === kind);
				assert.deepEqual(of('dot').map((m) => minutesOn((m.left + m.right) / 2)), [40], JSON.stringify(marks));
				assert.deepEqual(of('rect').map((m) => minutesOn(m.left)), [5, 45], JSON.stringify(marks));
				assert.equal(of('path').length, 2, JSON.stringify(marks));
			}, LATE);
		});

		test('on a window showing the future, a tap on the clock’s axis makes an absolute pill there, and on the relative axis a relative one', async () => {
			await at(async (app) => {
				const { page } = app;
				// Pointed as a tap here would, which the window does not follow, and taken there by «sel →», as before da-nv4g5 too.
				const point = () => page.evaluate((t) => window.datum.cursor.point({ at: new Date(t), from: 'nowview' }), NOW + 120 * MINUTE);
				await point();
				await page.locator(`${NOWVIEW} .nowview-jump.selection`).click();
				const w = await settled(app, NOW + 120 * MINUTE);
				// Off the window's middle, where the selection's own line and pill stand.
				const target = NOW + 112 * MINUTE;
				const x = xOf(w, target);
				const timePill = () =>
					until(
						() => page.evaluate(() => window.datum.bar.pills().find((p) => p.kind === 'time')?.text),
						(t) => !!t && t !== '-t 17:00'
					);

				await page.mouse.click(x, w.absRow);
				const abs = await timePill();
				const c = await page.evaluate(() => window.datum.cursor.of());
				assert.ok(c.rel === undefined, `the clock's axis made a relative time: ${abs}`);
				assert.ok(Math.abs(Date.parse(c.at) - target) <= 2 * MINUTE, `the pill is not at +1h52m: ${abs}`);

				// Later than the absolute pill, which a press on the other axis before it would make a length back to.
				await point();
				const v = await settled(app, NOW + 120 * MINUTE);
				const later = NOW + 128 * MINUTE;
				await page.mouse.click(xOf(v, later), v.relRow);
				const rel = await timePill();
				const ahead = /^-t \+(\d+)$/.exec(rel);
				assert.ok(ahead && Math.abs(Number(ahead[1]) - 128) <= 2, `the relative axis did not make a relative time at +2h08m: ${rel}`);
				assert.ok((await page.evaluate(() => window.datum.cursor.of())).rel < 0, 'not relative');
			});
		});
	});
}
