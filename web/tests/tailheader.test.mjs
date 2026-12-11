// The tail's header row stands wholly under the strip the pane's title lies
// over, at rest and scrolled, as the other panes' content does: «ref time»
// was cut in half under the label and the maximize badge (da-ly53l).

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { ON_COLLECT, startApp, stopApp, withApp } from './support/app.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

/** The header's top, the maximize badge's bottom, and what is on top just inside the header's top-left. */
const read = (page) =>
	page.evaluate(() => {
		const pane = document.querySelector('section.pane[data-title="tail"]');
		const body = pane?.querySelector('.body:not(.behind .body)');
		const th = body?.querySelector('thead th');
		if (!th) return null;
		const h = th.getBoundingClientRect();
		const top = document.elementFromPoint(h.left + 6, h.top + 2);
		return {
			rows: body.querySelectorAll('tbody tr').length,
			scrollTop: body.scrollTop,
			head: h.top,
			badge: pane.querySelector(':scope > button.maximize').getBoundingClientRect().bottom,
			onTop: th.contains(top) ? 'th' : top?.className
		};
	});

/** Log `line` and draw the page afresh over it. */
const log = async (app, line) => {
	assert.equal((await app.runLine(line)).code, 0, line);
	await app.reload();
};

const below = (r) => {
	assert.equal(r.onTop, 'th', `the header's top-left is covered: ${JSON.stringify(r)}`);
	assert.ok(r.head >= r.badge - 0.5, `the header starts under the maximize badge: ${JSON.stringify(r)}`);
};

test('390x844: the tail header stands under the pane title strip, at rest and scrolled', async () => {
	await withApp(
		async (app) => {
			const { page } = app;
			await log(app, 'moment coffee -y -t 10:00');
			below(await until(() => read(page), (r) => r?.rows === 1, 30000));

			const fields = Array.from({ length: 40 }, (_, i) => `f${i}`).join(',');
			await log(app, `moment ${fields} -y -t 11:00`);
			// The listing rests at its newest, scrolled down: the header is stuck.
			const stuck = await until(() => read(page), (r) => r?.rows > 20 && r.scrollTop > 0, 30000);
			below(stuck);
		},
		{ viewport: { width: 390, height: 844 }, home: ON_COLLECT }
	);
});
