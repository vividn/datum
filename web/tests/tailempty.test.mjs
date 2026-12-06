// An empty tail widget says what it is for, in the middle of the widget both
// ways and larger, whole on a phone; and no page suggests `change mood happy`
// (vividn, 2026-12-06, da-k6kz5: «let's remove this message everywhere …
// instead in the centered middle of the tail widget, with bigger text. write:
// "tail widget: recent data appears here"»).

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { ON_COLLECT, startApp, stopApp, withApp } from './support/app.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const PHONE = { viewport: { width: 390, height: 844 }, device: { isMobile: true, hasTouch: true } };
const SENTENCE = 'tail widget: recent data appears here';

describe('an empty tail widget', () => {
	test('390x844: the sentence, centred both ways, larger, not clipped', async () => {
		await withApp(
			async ({ page }) => {
				const read = () =>
					page.evaluate(() => {
						const body = document.querySelector('section.pane[data-title="tail"] .body:not(.behind .body)');
						const p = body?.querySelector('p.empty');
						if (!p) return null;
						const b = body.getBoundingClientRect();
						const s = getComputedStyle(body);
						// The content box, inside the body's padding.
						const box = {
							left: b.left + parseFloat(s.paddingLeft),
							right: b.right - parseFloat(s.paddingRight),
							top: b.top + parseFloat(s.paddingTop),
							bottom: b.bottom - parseFloat(s.paddingBottom)
						};
						// The text's own ink, not the paragraph's box.
						const range = document.createRange();
						range.selectNodeContents(p);
						const t = range.getBoundingClientRect();
						return {
							text: p.textContent.trim(),
							box,
							ink: { left: t.left, right: t.right, top: t.top, bottom: t.bottom },
							size: parseFloat(getComputedStyle(p).fontSize),
							bodySize: parseFloat(s.fontSize),
							overflows: p.scrollWidth > p.clientWidth || body.scrollWidth > body.clientWidth
						};
					});
				const seen = await until(read, (r) => r !== null && r.box.bottom > r.box.top, 30000);
				assert.equal(seen.text, SENTENCE);
				assert.ok(seen.size > seen.bodySize, `larger than the widget's text: ${seen.size} vs ${seen.bodySize}`);
				const { box, ink } = seen;
				// Whole: inside the content box, nothing wider than it.
				assert.ok(!seen.overflows, 'the sentence overflows the widget');
				assert.ok(ink.left >= box.left - 1 && ink.right <= box.right + 1, `cut sideways: ${JSON.stringify(seen)}`);
				assert.ok(ink.top >= box.top - 1 && ink.bottom <= box.bottom + 1, `cut vertically: ${JSON.stringify(seen)}`);
				// Centred: the margins either side agree, both ways.
				assert.ok(Math.abs(ink.left - box.left - (box.right - ink.right)) <= 2, `not centred across: ${JSON.stringify(seen)}`);
				assert.ok(Math.abs(ink.top - box.top - (box.bottom - ink.bottom)) <= 2, `not centred down: ${JSON.stringify(seen)}`);
				assert.ok(box.bottom - ink.bottom > 10, `the box is taller than the line, or centring proves nothing: ${JSON.stringify(seen)}`);
			},
			{ ...PHONE, home: ON_COLLECT }
		);
	});
});

describe('`change mood happy` is suggested nowhere', () => {
	// Each waits for its widget's own empty line first, so the page has drawn
	// what it says when empty and the absence is not read off a blank page.
	for (const [home, drawn] of [
		[ON_COLLECT, SENTENCE],
		['cli', 'cli: commands and their output appear here']
	])
		test(`on ${JSON.stringify(home)}, empty`, async () => {
			await withApp(
				async ({ page }) => {
					const text = await until(
						() => page.evaluate(() => document.body.innerText),
						(t) => t.includes(drawn),
						30000
					);
					assert.ok(!text.includes('change mood happy'), 'the page suggests `change mood happy`');
				},
				{ ...PHONE, home }
			);
		});
});
