// The nowview's diamond dragged, read under the finger (da_4qoeqwys). vividn, 2026-12-22, on his iPhone: «The axis
// labels start flying around all over the place. and the svg doesn't scale appropriately, waiting until you let go to
// redraw». WebKit takes a text's `fill-box` to start at 0,0, so its labels need the iPhone's leg to go red; and each
// step's rule had the widget lay the whole picture out again, which chromium's leg counts.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { SHAPES } from './support/iphone.mjs';
import { draft } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const BAND = 'section.pane[data-title="nowview"] .nowview-band';
const HANDLE = '.nowview-handles .handle';
const solo = JSON.stringify({
	version: 1,
	name: 'main',
	root: {
		id: 'only',
		tabs: [{ id: 'only-tab', content: { id: 'only-widget', kind: 'nowview', settings: { history: '30m' } } }],
		active: 0,
		bar: { edge: 'top', align: 'start' }
	}
});

/** The picture on screen: its marks' places, and how far each label on show stands from its own tick. */
const read = (page) =>
	page.evaluate((band) => {
		const svg = document.querySelector(`${band} svg.svg`);
		const mid = (el) => {
			const r = el.getBoundingClientRect();
			return r.left + r.width / 2;
		};
		// Of the ticks in the band: datum holds the first label of all, far left of it, off its tick and inside the drawing.
		const b = document.querySelector(band).getBoundingClientRect();
		const labels = [...svg.querySelectorAll('.tick-label, .clock-label')].filter((l) => {
			const at = mid(l.previousElementSibling);
			return getComputedStyle(l).visibility !== 'hidden' && at > b.left && at < b.right;
		});
		return {
			live: svg.classList.contains('axis-live'),
			dots: [...svg.querySelectorAll('.point-bg')].map(mid),
			edges: [...svg.querySelectorAll('.crop rect.block')].map((b) => b.getBoundingClientRect().left),
			labels: labels.length,
			off: labels.map((l) => [l.textContent, mid(l) - mid(l.previousElementSibling)]).filter(([, by]) => Math.abs(by) > 1)
		};
	}, BAND);

for (const { name, options, skip } of SHAPES)
	test(`${name}: each move of the diamond scales the picture and keeps every label on its tick`, { skip }, async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				for (const line of ['switch mood calm -t -22', 'switch mood busy -t -12', 'occur coffee -t -18', 'occur coffee -t -8']) await app.runLine(line);
				await app.redraw();
				await page.locator(`${BAND} svg.svg .crop rect.block`).first().waitFor({ state: 'attached' });
				await app.idle();
				const h = await page.locator(HANDLE).boundingBox();
				const [x, y] = [h.x + h.width / 2, h.y + h.height / 2];
				const rest = await read(page);
				assert.deepEqual(rest.off, []);
				assert.equal(rest.dots.length, 2);
				await page.mouse.move(x, y);
				await page.mouse.down();
				// `place` takes the picture's transform off to read its axis, and puts it back: two reads, four writes of its style.
				await page.evaluate((band) => {
					window.__written = 0;
					new MutationObserver((seen) => (window.__written += seen.length)).observe(document.querySelector(`${band} svg.svg`), { attributeFilter: ['style'] });
				}, BAND);
				for (const dx of [-12, -30, -50, -20, 15]) {
					await page.mouse.move(x + dx, y);
					const scale = () => page.locator(BAND).evaluate((b) => Number(b.style.getPropertyValue('--zoom')));
					const by = await until(scale, (z) => (dx < 0 ? z !== 1 : z < 1));
					// By the finger: the same scale between any two marks of known places.
					const now = await read(page);
					assert.ok(Math.abs((now.dots[1] - now.dots[0]) / (rest.dots[1] - rest.dots[0]) - by) < 0.02, `${dx}: the dots are not ${by} apart`);
					assert.ok(Math.abs((now.edges[1] - now.edges[0]) / (rest.edges[1] - rest.edges[0]) - by) < 0.02, `${dx}: the blocks are not ${by} wide`);
					assert.deepEqual(now.off, [], `${dx}: labels off their ticks`);
					// And with the rule of the window the finger is at.
					await app.idle();
					const ruled = await read(page);
					assert.ok(ruled.live && ruled.labels > 2, `${dx}: no rule was laid`);
					assert.deepEqual(ruled.off, [], `${dx}: the rule's labels off their ticks`);
				}
				// Once as the drag begins and the diamond's button goes, and for none of the five rules.
				const placed = (await page.evaluate(() => window.__written)) / 4;
				assert.ok(placed <= 2, `the picture was laid out anew ${placed} times in five moves`);
				await page.mouse.up();
				assert.deepEqual(app.errors, []);
			},
			{ viewport: { width: 390, height: 640 }, ...options, ...(options.device && { viewport: undefined }), prepare: (context) => context.addInitScript(draft, solo) }
		);
	});
