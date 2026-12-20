// Typing anywhere on desktop goes to the input bar (da_sq96wcz1). vividn, 2026-12-20: «on desktop, if I start
// typing and I'm not in some other text entry field, the text and focus should go to the input bar».

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { sharedApp, startApp, stopApp } from './support/app.mjs';
import { DESKTOP, enterLayoutMode, leaveLayoutMode, rootMenuButton } from './support/layout.mjs';

before(startApp);
after(stopApp);

const shared = sharedApp({ ...DESKTOP });
const BOX = '.prompt-bar input';
const LINE = 'occur coffee';

/** Type the line from wherever the focus is, and read the box and whether it holds the focus. */
async function typed(page) {
	await page.keyboard.type(LINE);
	return page.evaluate((sel) => ({ value: document.querySelector(sel).value, focused: document.activeElement === document.querySelector(sel) }), BOX);
}

/** An element of the test's own on the page, focused: a stand-in for any of its kind. */
const plant = (page, html) =>
	page.evaluate((html) => {
		document.body.insertAdjacentHTML('beforeend', html);
		const el = document.body.lastElementChild;
		(el.querySelector('input, button') ?? el).focus();
		return el.tagName;
	}, html);

const unplant = (page) => page.evaluate(() => document.querySelectorAll('[data-planted]').forEach((el) => el.remove()));

describe('a printable key outside a text entry goes to the bar', () => {
	test('with nothing focused, the line lands whole in the bar, focused', async () => {
		await shared.solo(async ({ page }) => {
			await page.evaluate(() => document.activeElement?.blur());
			assert.deepEqual(await typed(page), { value: LINE, focused: true });
		});
	});

	test('with a root tab focused', async () => {
		await shared.solo(async ({ page }) => {
			await rootMenuButton(page).focus();
			assert.deepEqual(await typed(page), { value: LINE, focused: true });
		});
	});

	test('with a widget focused', async () => {
		await shared.solo(async ({ page }) => {
			await page.locator('main section.pane button:visible').first().focus();
			assert.deepEqual(await typed(page), { value: LINE, focused: true });
		});
	});
});

describe('nothing moves', () => {
	test('in a text field', async () => {
		await shared.solo(async ({ page }) => {
			await plant(page, '<input data-planted>');
			assert.deepEqual(await typed(page), { value: '', focused: false });
			assert.equal(await page.locator('input[data-planted]').inputValue(), LINE);
			await unplant(page);
		});
	});

	test('in modify mode', async () => {
		await shared.solo(async ({ page }) => {
			await enterLayoutMode(page);
			await page.evaluate(() => document.activeElement?.blur());
			assert.deepEqual(await typed(page), { value: '', focused: false });
			await leaveLayoutMode(page, 'reset');
		});
	});

	test('with a dialog open', async () => {
		await shared.solo(async ({ page }) => {
			await page.evaluate(() => {
				document.body.insertAdjacentHTML('beforeend', '<dialog data-planted><button>ok</button></dialog>');
				document.querySelector('dialog[data-planted]').showModal();
			});
			assert.deepEqual(await typed(page), { value: '', focused: false });
			await unplant(page);
		});
	});

	test('Space on a focused button presses it', async () => {
		await shared.solo(async ({ page }) => {
			await plant(page, '<button data-planted>press</button>');
			await page.evaluate(() => document.querySelector('button[data-planted]').addEventListener('click', (e) => (e.currentTarget.dataset.pressed = '1')));
			await page.keyboard.press(' ');
			assert.equal(await page.locator('button[data-planted]').getAttribute('data-pressed'), '1');
			assert.equal(await page.locator(BOX).inputValue(), '');
			await unplant(page);
		});
	});
});
