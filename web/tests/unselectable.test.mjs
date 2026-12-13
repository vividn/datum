// Nothing selects but what is read (da_i9dumalo). vividn, 2026-12-06: «long
// pressing on a field for her selected the text in the resulting field pill
// which was weird. Also the time section buttons have selectable text as well
// … the sane default of almost everything should be not to allow selecting
// text. Only text input boxes, or longer text widgets (like welcome screen, or
// text widgets) should have selectable text». So: a long press on a collect
// field and a drag over the time section's buttons select nothing, while the
// welcome's words and an input's text still select, and an input still types
// on the iPhone (iOS Safari has refused typing under an unselectable ancestor).

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { ON_COLLECT, startApp, stopApp, withApp } from './support/app.mjs';
import { BAR } from './support/bar.mjs';
import { IPHONE, noWebkit } from './support/iphone.mjs';
import { rootTab } from './support/layout.mjs';

before(startApp);
after(stopApp);

const PHONE = { viewport: { width: 390, height: 844 }, device: { isMobile: true, hasTouch: true } };
const WIDGET = 'section.pane[data-title="collect"]';
const WHEN = `${WIDGET} [data-when]`;
const INPUT = `${BAR} input`;

const selected = (page) => page.evaluate(() => String(getSelection()));
/** What selecting everything in `el` takes, as Ctrl+A would: no text an unselectable element holds. */
const taken = (el) =>
	el.evaluate((el) => {
		getSelection().selectAllChildren(el);
		const text = getSelection().toString().trim();
		getSelection().removeAllRanges();
		return text;
	});
/** One finger held still on `locator` for a second, through the browser's own touch path. */
async function longPress(page, locator) {
	const r = await locator.boundingBox();
	const cdp = await page.context().newCDPSession(page);
	await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: r.x + r.width / 2, y: r.y + r.height / 2 }] });
	await new Promise((done) => setTimeout(done, 1000));
	await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
	await cdp.detach();
}

describe('what selects', () => {
	test('a collect field and the time section select nothing, a long press on the field included', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				assert.equal((await app.run(['moment', 'coffee', '-y'])).code, 0);
				await app.redraw();
				const field = page.locator(`${WIDGET} [data-field="coffee"]`).first();
				await field.waitFor();
				assert.equal(await taken(field), '', 'the field');
				await longPress(page, field);
				assert.equal(await selected(page), '', 'the long press selected text');

				const clock = page.locator(`${WHEN} [data-when-clock][aria-expanded="false"]`);
				if ((await clock.count()) > 0) await clock.click();
				assert.ok((await page.locator(`${WHEN} button[data-part]`).count()) > 1, 'the time section is open');
				assert.equal(await taken(page.locator(WHEN)), '', 'the time section');
				assert.deepEqual(app.errors, []);
			},
			{ ...PHONE, home: ON_COLLECT }
		);
	});

	test("the welcome's words and an input's text still select", async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				const welcome = page.locator('.host.welcome .home footer');
				await welcome.waitFor();
				assert.notEqual(await taken(welcome), '', 'the welcome');

				// Home draws no input bar (da_ny50xf4t): Collect does.
				await rootTab(page, 'collect').click();
				const input = page.locator(INPUT);
				await input.fill('tail coffee');
				assert.equal(await input.evaluate((i) => getComputedStyle(i).userSelect), 'text');
				const [from, to] = await input.evaluate((i) => (i.select(), [i.selectionStart, i.selectionEnd]));
				assert.equal(to - from, 'tail coffee'.length);
				assert.deepEqual(app.errors, []);
			},
			{ ...PHONE, home: null }
		);
	});

	test('the iPhone types into the input', { skip: noWebkit }, async () => {
		await withApp(async (app) => {
			const input = app.page.locator(INPUT);
			await input.tap();
			await app.page.keyboard.type('tail');
			assert.equal(await input.inputValue(), 'tail');
		}, IPHONE);
	});
});
