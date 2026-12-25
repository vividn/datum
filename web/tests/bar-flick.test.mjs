// The bar without its `❯` (da_dkv7xpp7). vividn, 2026-12-24: «Let's remove the
// (>) on the input bar. I always really liked it, but I think is its time to
// go. the output section can instead be opened by flicking up on the
// input/output preview bar. Let's have the ouput section cover the same area as
// the time controls/input bar/output preview sections».
//
// The flicks are real touches through CDP, each stamped by the gesture's own
// clock (`swipe`'s `every`), so their speed is the same on any box.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { sharedApp, startApp, stopApp, withApp } from './support/app.mjs';
import { BAR, PHONE, fold, unfold } from './support/bar.mjs';
import { rested, swipe, withBar } from './support/layout.mjs';

before(startApp);
after(stopApp);

const BOX = `${BAR} input`;
const CLEAR = `${BAR} button.clear`;
const STRIP = '.last-strip';
/** What only an open output draws: Open CLI and Clear. */
const OPEN = `${BAR} .ends`;

const middle = async (page, selector) => {
	const r = await page.locator(selector).boundingBox();
	return [r.x + r.width / 2, r.y + r.height / 2];
};
const focused = (page) => page.evaluate(() => document.activeElement === document.querySelector('.prompt-bar input'));

describe('a flick up opens the output, on a phone', () => {
	const phone = sharedApp(PHONE);
	const onPhone = async (fn) => {
		const app = await phone();
		await app.home();
		await fold(app.page);
		await app.page.locator(BOX).blur();
		await fn(app);
		assert.deepEqual(app.errors, []);
	};

	for (const [name, on] of [['input', `${BAR} .field`], ['preview', STRIP]])
		test(`on the ${name}: a short quick one opens it, a slow one as short does not, and a flick down closes it`, async () => {
			await onPhone(async ({ page }) => {
				const at = await middle(page, on);
				// 20px, held still before the lift, so it carries no speed.
				await swipe(page, ...at, 0, -20, 4, 20, 400);
				// It goes back: an output that opened would stay.
				await page.locator(`${BAR} .section.output`).waitFor({ state: 'detached' });

				await swipe(page, ...at, 0, -20, 4, 10);
				await page.locator(OPEN).waitFor();
				await rested(page, page.locator(BAR));
				assert.equal(await focused(page), false, 'the flick counted as a tap on the box');
				assert.equal(await page.locator('.log.reached').count(), 0, 'the flick went past the output');

				await swipe(page, ...(await middle(page, `${BAR} .section.output`)), 0, 40, 4, 10);
				await page.locator(`${BAR} .section.output`).waitFor({ state: 'detached' });
			});
		});

	test('a tap on the input focuses it and opens nothing', async () => {
		await onPhone(async ({ page }) => {
			await page.touchscreen.tap(...(await middle(page, `${BAR} .field`)));
			await page.waitForFunction(() => document.activeElement === document.querySelector('.prompt-bar input'));
			await rested(page, page.locator(BAR));
			assert.equal(await page.locator(OPEN).count(), 0);
		});
	});
});

for (const [name, viewport] of [['a phone', PHONE.viewport], ['a short phone', { width: 412, height: 563 }], ['a narrow phone', { width: 360, height: 640 }]])
	test(`${name}: the open output covers the time controls, the input and the preview exactly, moves none of them, and gives them back`, async () => {
		await withApp(async (app) => {
			const { page, errors } = app;
			await app.submit('occur coffee');
			await fold(page);
			const rows = () =>
				page.evaluate(() => ['.time-row', '.prompt-bar .section.input', '.last-strip', 'main'].map((s) => {
					const { top, bottom, left, right } = document.querySelector(s).getBoundingClientRect();
					return { top, bottom, left, right };
				}));
			const rest = await rows();
			const [time, , strip] = rest;
			await unfold(page);
			await rested(page, page.locator(BAR));
			assert.deepEqual(await rows(), rest, 'the open output moved what it covers');
			const out = await page.locator(`${BAR} .section.output`).evaluate((el) => {
				const { top, bottom, left, right } = el.getBoundingClientRect();
				// On top at every row it covers, the strip's among them.
				const seen = [2, (bottom - top) / 2, bottom - top - 2].map((y) => !!document.elementFromPoint((left + right) / 2, top + y)?.closest('.section.output'));
				return { top, bottom, left, right, seen };
			});
			for (const [edge, want] of [['top', time.top], ['bottom', strip.bottom], ['left', strip.left], ['right', strip.right]])
				assert.ok(Math.abs(out[edge] - want) <= 1, `the output's ${edge} is ${out[edge]}, not ${want}`);
			assert.deepEqual(out.seen, [true, true, true], 'something it covers shows through');

			await fold(page);
			assert.deepEqual(await rows(), rest, 'closing it did not bring the three back');
			assert.equal(await page.locator(BOX).evaluate((el) => {
				const r = el.getBoundingClientRect();
				return document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2) === el;
			}), true, 'the input is still covered');

			// The full screen is what it was: the page's top to the input's.
			await page.locator(BOX).press('PageUp');
			await page.locator(OPEN).waitFor();
			await page.locator(BOX).press('PageUp');
			await page.locator('.log.full').waitFor();
			const log = await page.locator('.log').evaluate((el) => ({ top: el.getBoundingClientRect().top - document.querySelector('.pages').getBoundingClientRect().top, bottom: el.getBoundingClientRect().bottom }));
			// Short of the page's top by the bar's rule, and its rounding.
			assert.ok(Math.abs(log.top) <= 2 && Math.abs(log.bottom - rest[1].top) <= 1, `full, the log is ${JSON.stringify(log)}, the input's top ${rest[1].top}`);
			assert.deepEqual(errors, []);
		}, { ...PHONE, viewport });
	});

describe('the ×', () => {
	const shared = sharedApp({ viewport: { width: 1280, height: 800 }, prepare: withBar });
	const NOTE = { id: 'c', kind: 'note', text: '-c two' };

	test('nothing stands before an empty line; text, a pill or both bring the ×, and a tap clears them, the output and the focus as they were', async () => {
		const { page, home, errors } = await shared();
		await home();
		await fold(page);
		const first = () => page.locator(`${BAR} .line`).evaluate((el) => el.firstElementChild.className.split(' ')[0]);
		assert.equal(await page.locator(CLEAR).count(), 0);
		assert.equal(await first(), 'field', 'something stands before the box at rest');
		for (const [line, pills] of [['occur tea', []], ['', [NOTE]], ['occur tea', [NOTE]]]) {
			await page.locator(BOX).focus();
			await page.evaluate((p) => window.datum.bar.setPills(p), pills);
			await page.locator(BOX).fill(line);
			await page.locator(CLEAR).waitFor();
			assert.equal(await first(), 'clear');
			const box = await page.locator(CLEAR).boundingBox();
			assert.ok(box.width >= 24 && box.height >= 24, `the × is ${box.width}×${box.height}`);
			await page.locator(CLEAR).click();
			await page.locator(CLEAR).waitFor({ state: 'detached' });
			assert.deepEqual([await page.locator(BOX).inputValue(), await page.evaluate(() => window.datum.bar.pills().length)], ['', 0]);
			assert.equal(await focused(page), true, 'the × took the focus from the box');
			assert.equal(await page.locator(OPEN).count(), 0, 'the × opened the output');
		}
		assert.deepEqual(errors, []);
	});
});

// vividn, 2026-12-23: «when you click on an entry in the output section it still
// opens the vestigial command palette. Get rid of this behavior» (da_l7mntrg4).
test('a tap on an entry in the output selects it and opens no palette', async () => {
	await withApp(async (app) => {
		const { page, errors } = app;
		await app.submit('moment coffee');
		await unfold(page);
		await page.locator(`${BAR} .section.output .group:first-child .doc[data-hid]`).first().click({ position: { x: 4, y: 4 } });
		await page.waitForFunction(() => window.datum.bar.pills().some((p) => p.kind === 'hid'));
		// One that opened would do so frames later: wait out whatever moves.
		await rested(page, page.locator(BAR));
		assert.equal(await page.locator(`${BAR} [data-command]`).count(), 0, 'the tap opened commands over the output');
		assert.deepEqual(errors, []);
	}, { viewport: { width: 1280, height: 800 }, prepare: withBar });
});
