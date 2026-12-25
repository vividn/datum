// Moving the bottom bar the way a reader does (da-ckw3).
//
// There is no `^` button any more. vividn, 2026-09-18: "The ^ button obscures
// the text. Let's just get rid of this button and instead just put a little
// carrat above the input bar to suggest that it can be pulled up." So the
// chevron on the bar's top rule is a HINT — `pointer-events: none`, out of
// the Tab order — and the GESTURE is the whole of how the bar moves.
//
// Which means a test that wants the output open has to open it the way a
// finger does, and this is that gesture. It dispatches synthetic
// `PointerEvent`s, which carry no time between them, so `settle` reads no
// velocity and applies its let-go rules — which is what these callers want:
// a drag a little way up opens to the notch, a drag a little way down shuts.
// A test about the FLING needs a real touch instead (`swipe` in ./layout.mjs
// goes through CDP, which does take real time).
//
// ONE STAMP FOR THE WHOLE GESTURE (da-31464). An event is stamped when it
// is constructed, so "no time between them" held only while the loop ran
// inside `MIN_MS` (#lib/grip.ts, 8ms). On a starved thread the dozen
// dispatches — each a `moveTo` and a store write — took longer than that,
// the release read 40px over ~10ms as a 4 px/ms throw, and a drag meant to
// open the output flung the bar to the ceiling: every pane cut (da-1x6ro),
// a fold 40px down that left it open (da-jegw1), a log left at 120px
// (da-7nkdb). So every event carries its pointerdown's stamp, and the
// speed is zero by construction rather than by the box being quick.

import assert from 'node:assert/strict';
import { withBar } from './layout.mjs';

export const BAR = '.prompt-bar';

/** Drag `selector` by `dy` px (negative opens), as a finger without a flick. */
export function dragOn(page, selector, dy, steps = 10) {
	return page.evaluate(
		([selector, dy, steps]) => {
			const el = document.querySelector(selector);
			const r = el.getBoundingClientRect();
			const x = r.left + r.width / 2;
			const y = r.top + r.height / 2;
			const stamp = performance.now();
			const send = (type, at) => {
				const event = new PointerEvent(type, {
					pointerId: 3,
					pointerType: 'touch',
					isPrimary: true,
					clientX: x,
					clientY: at,
					bubbles: true,
					cancelable: true
				});
				Object.defineProperty(event, 'timeStamp', { value: stamp });
				el.dispatchEvent(event);
			};
			send('pointerdown', y);
			for (let i = 1; i <= steps; i += 1) send('pointermove', y + (dy * i) / steps);
			send('pointerup', y + dy);
		},
		[selector, dy, steps]
	);
}

/** The bar itself, dragged so. */
export const dragBar = (page, dy, steps) => dragOn(page, BAR, dy, steps);

/**
 * A bare point of the input row, on none of its controls: where the clock stood until the brand and the clock
 * went to the root bar (da_i6mpb36b), a drag there being the bar's.
 */
export const bareInput = (page) =>
	page.locator(`${BAR} .section.input`).evaluate((s) => {
		const r = s.getBoundingClientRect();
		const y = r.top + r.height / 2;
		for (let x = r.left + 2; x < r.right; x += 4) {
			const e = document.elementFromPoint(x, y);
			if (e && s.contains(e) && !e.closest('button, input, .field, [role="button"]')) return { x, y };
		}
		throw new Error('no bare point on the input row');
	});

/**
 * Wait until the bar RESTS where a drag with no speed in it puts it: at the
 * notch — the output whole and no log — or shut.
 *
 * A place and not a pause (da-31464). This used to wait for five frames of
 * the bar's own height holding still, which a bar gliding up into the LOG
 * also does — the log grows under the bar, not in it — so a fling passed
 * the wait, and the panes a test measured next were cut or not by how fast
 * its own round trips were (da-1x6ro). A bar that went anywhere else now
 * times out here, at the drag that sent it.
 */
const rests = async (page, open) => {
	await page.waitForFunction(
		(open) => {
			const style = getComputedStyle(document.querySelector('.shell'));
			const px = (name) => parseFloat(style.getPropertyValue(name)) || 0;
			const out = document.querySelector('.prompt-bar .section.output');
			const want = open ? out?.getBoundingClientRect().height : 0;
			const there = want !== undefined && px('--log-height') < 0.5 && Math.abs(px('--shown') - want) < 1;
			// For five frames running: a glide on its way up into the log
			// passes the notch for a frame, and one read would call it there.
			window.__rests = there ? (window.__rests ?? 0) + 1 : 0;
			return window.__rests > 4;
		},
		open,
		{ polling: 'raf' }
	);
	await page.evaluate(() => delete window.__rests);
};

/** Until a glide in flight has arrived: a press outside closes the output on one (da_u6ng35af). */
const glided = (page) =>
	page.waitForFunction(() => performance.now() > Number(document.querySelector('.shell')?.dataset.glideEnds ?? 0) + 50);

/** The output section showing, whatever this screen's default is. */
export async function unfold(page) {
	await glided(page);
	// Open CLI's column, not the section, which stays drawn through a glide closing it.
	if (await page.locator(`${BAR} .ends`).count()) return;
	// By the output's own height, so the release lands where it rests and no glide is left for a
	// held clock to stall (`glide` in log.ts): open as the page counts it at the lift.
	const by = await page.locator(BAR).evaluate((bar) => {
		const probe = bar.appendChild(document.createElement('div'));
		probe.style.cssText = 'position:absolute;visibility:hidden;height:var(--output-height)';
		const height = probe.getBoundingClientRect().height;
		probe.remove();
		return height;
	});
	await dragBar(page, -by);
	// The drag swallows the one click it ends in (grip.ts): spent here, not on the test's next.
	await page.locator(BAR).dispatchEvent('click');
	await rests(page, true);
	await page.locator(`${BAR} .ends`).waitFor();
}

/** And away again. */
export async function fold(page) {
	await glided(page);
	if (!(await page.locator(`${BAR} .section.output`).count())) return;
	// By as far as it is open, so the release lands shut with no glide for a held clock to stall.
	const by = await page.evaluate(() => {
		const style = getComputedStyle(document.querySelector('.shell'));
		return parseFloat(style.getPropertyValue('--shown')) + parseFloat(style.getPropertyValue('--log-height'));
	});
	await dragBar(page, by);
	await page.locator(BAR).dispatchEvent('click');
	await page.locator(`${BAR} .section.output`).waitFor({ state: 'detached' });
	await rests(page, false);
}

/**
 * Drag the bar by `dy` px WITH TIME IN IT, so the release carries speed.
 *
 * `dragBar` above dispatches its whole run of moves synchronously, so
 * every one carries the same stamp and `settle` reads no velocity — which
 * is exactly what its callers want. A test about MOMENTUM needs the
 * opposite, and `swipe` (./layout.mjs, through CDP) is the other way to
 * get it. This is the cheap one: the moves are a frame apart, so the
 * gesture measures about `dy / (steps * gap)` px/ms and the bar glides on
 * after the finger.
 *
 * Where it comes to rest follows `now + speed * TAU` (#lib/detent.ts);
 * how long the glide takes does not: it is held to 140–200ms
 * (`GLIDE_MIN_MS` / `GLIDE_MAX_MS` in #lib/log.ts, da-6lqa6), so a test
 * can ask about `TAU` by the place, never by the duration.
 */
export function timedDrag(page, dy, steps = 6, gap = 16) {
	return page.evaluate(
		([dy, steps, gap]) =>
			new Promise((done) => {
				const el = document.querySelector('.prompt-bar');
				const r = el.getBoundingClientRect();
				const x = r.left + r.width / 2;
				const y = r.top + r.height / 2;
				const send = (type, at) =>
					el.dispatchEvent(
						new PointerEvent(type, {
							pointerId: 7,
							pointerType: 'touch',
							isPrimary: true,
							clientX: x,
							clientY: at,
							bubbles: true,
							cancelable: true
						})
					);
				send('pointerdown', y);
				let i = 0;
				const step = () => {
					i += 1;
					send('pointermove', y + (dy * i) / steps);
					if (i < steps) return void setTimeout(step, gap);
					setTimeout(() => {
						send('pointerup', y + dy);
						done();
					}, gap);
				};
				setTimeout(step, gap);
			}),
		[dy, steps, gap]
	);
}

// The bar*.test.mjs files' screens and readers of the output (da-5rpcr).

/**
 * Both screens open `CLI_BESIDE`, the CLI widget over a note, rather than the day page.
 *
 * The bar is drawn by the app's own layout, above whatever tree is in
 * front (`+layout.svelte`), so it is the same bar on every page — and
 * every one of these reads it alone. Opening the day frame for them draws
 * a fortnight of `dayview` bands first, better than a second a test and
 * twenty-odd tests over (da-x6ea).
 *
 * `DAY` is for the one claim that is ABOUT the page behind the bar: that
 * a taller receipt does not reflow the dashboard. That one wants a
 * dashboard.
 */
export const DESKTOP = { viewport: { width: 1280, height: 800 }, prepare: withBar };

/** A phone, which is where this is judged (da-ckw3). */
export const PHONE = { viewport: { width: 390, height: 844 }, device: { isMobile: true, hasTouch: true }, prepare: withBar };

export const DAY = { viewport: DESKTOP.viewport };


/** The newest command's group in the output strip (da-qua5g): what a command just answered. */
export const OUT = `${BAR} .group:first-child`;

export const DOC = `${OUT} .doc`;

// ONE APP per screen for most of this file (da-6b3dj, sharedApp in
// support/app.mjs): the database is emptied between tests and every claim
// reads the bar's own last answer. The repl-page apps are tidied by hand
// rather than by `solo`, which would close the repl tab and draw `main`
// behind the bar: a sheet left open, a half-typed line, the page and the
// pills. What still opens an app of its own is a fresh device (`home:
// null`), a held clock, a runner a test installs, a fold (which the device
// remembers), and a screen only one test asks for.
export const repl = (shared) => async (fn) => {
	const app = await shared();
	await app.page.evaluate(() => document.querySelectorAll('dialog[open]').forEach((d) => d.close()));
	await app.page.locator(`${BAR} input`).fill('');
	await app.home();
	await app.empty();
	return fn(app);
};

/** The bar's height on screen, to the pixel it is drawn at. */
export const barHeight = (page) =>
	page.locator(BAR).evaluate((el) => el.getBoundingClientRect().height);

/** One document section's lines, as the reader sees them. */
export const section = (page, i = 0) =>
	page
		.locator(DOC)
		.nth(i)
		.evaluate((el) => ({
			receipt: el.querySelector('.receipt')?.textContent.trim(),
			// What the command did to the entry, whatever its label says (da-hxjrk).
			did: el.querySelector('.action')?.title,
			// The line the CLI printed, in the lines the frame cuts it into
			// (da-7xp82): the time, then the field and state.
			info: el.querySelector('.info')?.textContent,
			what: el.querySelector('.what')?.textContent,
			when: el.querySelector('.when')?.textContent,
			rows: [...el.querySelectorAll('.rows .row')].map((r) => r.innerText),
			hid: el.querySelector('.hid')?.textContent,
			id: el.querySelector('.hid')?.getAttribute('title'),
			size: parseFloat(getComputedStyle(el).fontSize),
			lines: [...el.querySelector('.info').children].length
		}));

/** The CLI's own documents for `argv`, straight off the seam. */
export const cliDocs = async (app, argv) => {
	const result = await app.run([...argv, '--show', 'json']);
	assert.equal(result.code, 0, result.stderr);
	return JSON.parse(result.stdout.trim().split('\n').at(-1)).docs;
};

/** The ENTRY's document: a field's declaration (da-c8mh) reads first. */
export const cliDoc = async (app, argv) => (await cliDocs(app, argv)).at(-1);
/**
 * The command line as `frame` draws it (da-0eqgg): its text segments and its
 * pills in the order they stand, a pill as `[its label]` and an empty
 * segment left out. The box is the segment the caret is in, put in its place
 * by its flex `order`, so the order read is the drawn one, not the markup's.
 */
export const drawnLine = (page, frame = BAR) =>
	page.locator(`${frame} .run`).evaluate((run) =>
		// The field and state that head the line, before it (Segments.svelte).
		[...(run.closest('.section.input') ?? run.closest('.line')).querySelectorAll('.segments .link:not([inert]) .label')].map((l) => `[${l.textContent}]`).concat([...run.children]
			.map((el, i) => ({ el, i, order: Number(getComputedStyle(el).order) }))
			.sort((a, b) => a.order - b.order || a.i - b.i)
			.map(({ el }) =>
				el.tagName === 'INPUT'
					? // Less the zero-width stand-ins for the pills beside it (da-tv0ba), which are not drawn.
						el.value.replaceAll('\u200b', '')
					: el.classList.contains('segment')
						? el.firstElementChild.textContent
						: el.querySelector('.pill')
							? `[${el.querySelector('.pill .label').textContent}]`
							: ''
			))
			.filter(Boolean)
	);

/** The caret put before a chosen field, where a command is typed: what is typed otherwise is the field's (da_ljl0j4av). */
export async function beforeField(page) {
	if (!(await page.locator(`${BAR} .segments .link:not([inert])`).count())) return;
	const input = page.locator(`${BAR} input`);
	await input.focus();
	await input.press('ArrowLeft');
	await page.locator(`${BAR} .run .pill.field`).waitFor();
}
