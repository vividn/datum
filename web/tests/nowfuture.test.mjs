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
const MINUTE = 60_000;
const WHEN = 'section.pane[data-title="collect"] [data-when]';
const CLOCK = `${WHEN} [data-when-clock]`;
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

const PART = `${WHEN} [data-part="time"]`;

/**
 * The time part's box once it has stopped moving (the section glides open),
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
		const how = `${part.disabled ? 'disabled, ' : ''}aria-expanded ${part.getAttribute('aria-expanded')}`;
		return { x: x + w / 2, y: y + h / 2, met: `${say(met)} ${part.contains(met) ? 'in' : 'outside'} the part, at ${was.join(',')} (${how})` };
	}, PART);

/**
 * Press collect's `time` and drag it right until the cursor reaches `want`,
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
	assert.fail(`collect's time never reached ${new Date(want).toISOString()}: ${told.join('; ')}`);
}

/** From a press at `p`, drag left until the cursor is at `want` or before it, still pressed. */
async function jogBack(page, p, want) {
	for (let d = 4; d < 1000; d += 4) {
		await page.mouse.move(p.x - d, p.y);
		const at = await cursorAt(page);
		if (at !== null && at <= want) return at;
	}
	assert.fail(`collect's time never came back to ${new Date(want).toISOString()}`);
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
	const at = (fn) =>
		withApp(
			async (app) => {
				for (const line of SEED) assert.equal((await app.run(line.split(' '))).code, 0, line);
				await app.redraw();
				await app.page.locator(CLOCK).waitFor();
				await app.page.locator(`${NOWVIEW} svg.svg .gridline`).first().waitFor({ state: 'attached' });
				await app.idle();
				await fn(app);
			},
			{ ...options, clock: NOW }
		);

	describe(`the now view's future, ${screen}`, () => {
		test('it follows collect’s time past now before the lift, and is on now again once the time comes back or is cleared', async () => {
			await at(async ({ page }) => {
				const was = await shown(page);
				assert.ok(Math.abs(was.to - NOW) < MINUTE, `the window was not on now: it ends at ${new Date(was.to).toISOString()}`);
				if ((await page.locator(`${CLOCK}[aria-expanded="false"]`).count()) > 0) await page.locator(CLOCK).click();

				const p = await jogTo(page, NOW + 120 * MINUTE);
				await holding(page, await cursorAt(page));
				await jogBack(page, p, NOW - 10 * MINUTE);
				await home(page, was);
				await page.mouse.up();
				await home(page, was);

				await jogTo(page, NOW + 120 * MINUTE);
				await page.mouse.up();
				await holding(page, await cursorAt(page));
				await page.locator(`${WHEN} [data-when-clear]`).click();
				assert.equal(await cursorAt(page), null, 'the × left a time');
				await home(page, was);
			});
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
