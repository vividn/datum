// A throw while drawing is the pane's that threw, never the page's (da-pdmc3).
// vividn, 2026-12-02, an iPhone SE: «refreshing toggles between the app and a
// "500 Internal Error" message instead of the pane loading», every other
// refresh. SvelteKit draws its bare error page in a boundary round the whole
// page, so one widget throwing took every pane down. Each widget has a
// boundary of its own now, which names what threw and retries; the last
// visit's copy (Stale.svelte) one that drops it; and what throws outside every
// widget gets the page's error page, naming its cause, with a reload.
//
// What throws is a test's: an init script makes `ResizeObserver#observe` throw
// on an element under the selector `localStorage['test.breaks']` names, and
// `Element#attachShadow` (which lays the copy) where `test.breaksCopy` is set, and
// `matchMedia` of a coarse pointer, which a pane's frame asks as the tree is
// drawn (PaneFrame's `badge`), where `test.breaksFrame` is.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { seedLines, startApp, stopApp, withApp } from './support/app.mjs';

before(startApp);
after(stopApp);

/** Make the named things throw, from the next load on, until cleared. */
function breaking(context) {
	return context.addInitScript(() => {
		const observe = ResizeObserver.prototype.observe;
		ResizeObserver.prototype.observe = function (el, ...rest) {
			const under = localStorage.getItem('test.breaks');
			if (under && el instanceof Element && el.closest(under)) throw new Error(`broken under ${under}`);
			return observe.call(this, el, ...rest);
		};
		const media = window.matchMedia;
		window.matchMedia = function (query) {
			if (localStorage.getItem('test.breaksFrame') && query === '(pointer: coarse)') throw new Error('broken frame');
			return media.call(this, query);
		};
		const attach = Element.prototype.attachShadow;
		Element.prototype.attachShadow = function (init) {
			if (localStorage.getItem('test.breaksCopy')) {
				localStorage.setItem('test.copiesBroken', String(Number(localStorage.getItem('test.copiesBroken')) + 1));
				throw new Error('broken copy');
			}
			return attach.call(this, init);
		};
	});
}

const set = (page, values) =>
	page.evaluate((values) => {
		for (const [k, v] of Object.entries(values)) v === null ? localStorage.removeItem(k) : localStorage.setItem(k, v);
	}, values);

/** Every pane's title on the page, and the alerts each holds. */
const alerts = (page) =>
	page.evaluate(() =>
		[...document.querySelectorAll('[role="alert"]')].map((a) => ({
			pane: a.closest('[data-title]')?.getAttribute('data-title') ?? null,
			text: a.textContent
		}))
	);

test('a widget that throws is its own pane’s failure: the others draw, it names the cause, and Retry draws it', async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			await seedLines(app, ['moment coffee -y -t 10:00']);
			await set(page, { 'test.breaks': '[data-title="tail"]' });
			await page.reload();
			// The other panes drew: the now view's picture and the CLI's line.
			await page.locator('[data-title="nowview"] svg').first().waitFor();
			await page.locator('.prompt-bar input').waitFor();
			const failed = page.locator('[data-title="tail"] [role="alert"]');
			await failed.waitFor();
			const said = await alerts(page);
			assert.deepEqual(
				said.map((a) => a.pane),
				['tail'],
				`only the tail fails: ${JSON.stringify(said)}`
			);
			assert.match(said[0].text, /broken under \[data-title="tail"\]/, 'it names what threw');
			await set(page, { 'test.breaks': null });
			await failed.getByRole('button').click();
			await page.locator('[data-title="tail"] table[data-keeps-place]').waitFor();
			assert.equal(await page.locator('[role="alert"]').count(), 0, 'retried, it draws');
		},
		{ prepare: breaking }
	);
});

test('a last visit’s copy that cannot be laid is dropped, and every pane draws, reload after reload', async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			await seedLines(app, ['moment coffee -y -t 10:00']);
			await set(page, { 'test.breaksCopy': '1' });
			// Each reload keeps the copies as the page goes (`pagehide`), and lays them as it loads.
			for (let i = 0; i < 3; i++) {
				await app.reload();
				await page.locator('[data-title="tail"] table[data-keeps-place]').waitFor();
				assert.deepEqual(await alerts(page), [], `load ${i + 1}: no pane and no page failed`);
			}
			const broken = await page.evaluate(() => Number(localStorage.getItem('test.copiesBroken')));
			assert.ok(broken >= 2, `the copies were laid, and threw, on the loads after the first: ${broken}`);
		},
		{ prepare: breaking }
	);
});

test('a throw outside every widget gets the page’s error page, naming its cause, and Reload draws the page', async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			await seedLines(app, ['moment coffee -y -t 10:00']);
			// A pane's frame, which holds its widget: no widget's boundary is round it.
			await set(page, { 'test.breaksFrame': '1' });
			await page.reload();
			const failed = page.locator('[role="alert"]');
			await failed.waitFor();
			assert.equal(await page.locator('[data-title]').count(), 0, 'no pane is drawn');
			assert.match(await failed.textContent(), /broken frame/, 'it names what threw');
			assert.ok(await page.locator('.prompt-bar input').isVisible(), 'the bottom bar stays');
			await set(page, { 'test.breaksFrame': null });
			await Promise.all([page.waitForEvent('load'), failed.getByRole('button').click()]);
			await page.locator('[data-title="tail"] table[data-keeps-place]').waitFor();
		},
		{ prepare: breaking }
	);
});
