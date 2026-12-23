// A field's page saves when it is left, as one `setup F` with a flag per change (da_xf1obsvv). vividn, 2026-12-22: «I
// think it would be better to wait until leaving the page (either with back or by changing tabs, or closing the app)
// to save», «if visiblity is toggled, make the command just mention visibility», and «toggling it again showed it
// repeatedly as NODIFF».

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { specOf } from './support/field.mjs';
import { PHONE } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const W = '.host[data-widget="fieldlist"]';
const EYE = `${W} [data-section="basics"] button.eye`;

/** tea's page, `act` on it given `open` (a section), `back` (its ‹) and `setups` (every `setup tea …` that ran since). */
const onTea = (act) =>
	withApp(
		async (app) => {
			const { page } = app;
			await app.run(['setup', 'tea', '--kind', 'moment', '--track']);
			await app.redraw();
			await page.locator(`${W} button.row[data-field="tea"]`).click();
			const seen = await app.spyOnRunner();
			await act(app, {
				open: async (tab = 'basics') => {
					await page.locator(`${W} [data-configure="${tab}"]`).click();
					await page.locator(`${W} [data-section="${tab}"] .field-form`).waitFor();
				},
				back: async () => {
					await page.locator(`${W} [data-back-to-page]`).click();
					await page.locator(`${W} [data-section]`).waitFor({ state: 'detached' });
					await app.idle();
				},
				setups: async () => (await seen()).filter((a) => a[0] === 'setup' && a.length > 2 && a[2] !== '--json').map((a) => a.join(' '))
			});
			assert.deepEqual(app.errors, []);
		},
		{ ...PHONE, home: { names: ['main', 'fieldlist'], active: 1 } }
	);

/** Press the eye, and wait for it to say `word`. */
async function eye(page, word) {
	await page.locator(EYE).click();
	await page.locator(EYE, { hasText: word }).waitFor();
}

test('an edit waits on the page past 3 s, and its ‹ writes it', () =>
	onTea(async ({ page }, { open, back, setups }) => {
		await open();
		await eye(page, 'hidden');
		// Real time, as the timer this replaced ran on.
		await page.evaluate(() => new Promise((done) => setTimeout(done, 3500)));
		assert.deepEqual(await setups(), [], 'written while still on the page');
		await back();
		assert.deepEqual(await setups(), ['setup tea --hide']);
	}));

test('another tab in front writes it', () =>
	onTea(async (app, { open, setups }) => {
		await open();
		await eye(app.page, 'hidden');
		await app.page.locator('.root-bar [role="tab"][data-layout="main"]').click();
		await until(setups, (s) => s.length > 0);
		assert.deepEqual(await setups(), ['setup tea --hide']);
	}));

test('the app hidden writes it, and back on the page the next edit is told from what was written', () =>
	onTea(async (app, { open, back, setups }) => {
		const { page } = app;
		await open();
		await eye(page, 'hidden');
		const hide = (hidden) =>
			page.evaluate((h) => {
				Object.defineProperty(document, 'hidden', { configurable: true, get: () => h });
				document.dispatchEvent(new Event('visibilitychange'));
			}, hidden);
		await hide(true);
		await until(setups, (s) => s.length > 0);
		await app.idle();
		await hide(false);
		await eye(page, 'visible');
		await back();
		assert.deepEqual(await setups(), ['setup tea --hide', 'setup tea --draw']);
		assert.equal('render' in (await specOf(app, 'tea')), false);
	}));

test('hide, leave, show, leave writes two; hide then show, and left, writes none', () =>
	onTea(async (app, { open, back, setups }) => {
		for (const word of ['hidden', 'visible']) {
			await open();
			await eye(app.page, word);
			await back();
		}
		assert.deepEqual(await setups(), ['setup tea --hide', 'setup tea --draw']);
		await open();
		await eye(app.page, 'hidden');
		await eye(app.page, 'visible');
		await back();
		assert.equal((await setups()).length, 2, 'a toggle taken back was written');
	}));

test('a color picked names the color alone', () =>
	onTea(async ({ page }, { open, back, setups }) => {
		await open();
		const swatch = page.locator(`${W} [data-section] button[aria-label^="the field's color:"]`);
		await swatch.click();
		const set = page.locator(`dialog.sheet [aria-label="the field's color, choose"]`);
		await set.locator('[role="option"]').nth(2).click();
		await set.waitFor({ state: 'detached' });
		const color = await swatch.getAttribute('data-color');
		await back();
		assert.deepEqual(await setups(), [`setup tea --color ${color}`]);
	}));
