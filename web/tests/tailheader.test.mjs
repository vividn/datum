// The tail's header row is never under the maximize badge, at rest and
// scrolled: «ref time» was cut in half under it (da-ly53l). It is the body's
// top line, the badge over the column of buttons beside it (da_1xef1n3k).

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
			right: body.querySelector('thead th:last-child').getBoundingClientRect().right,
			badge: pane.querySelector(':scope > button.maximize').getBoundingClientRect().left,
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
	assert.ok(r.right <= r.badge + 0.5, `the header runs under the maximize badge: ${JSON.stringify(r)}`);
};

test('390x844: the tail header stands clear of the maximize badge, at rest and scrolled', async () => {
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

test('360x640: rows that fit stand whole under the tail header, and the body does not scroll', async () => {
	await withApp(
		async (app) => {
			await log(app, 'moment f0,f1,f2 -y -t 11:00');
			const rest = await until(
				() =>
					app.page.evaluate(() => {
						const body = document.querySelector('section.pane[data-title="tail"] .body:not(.behind .body)');
						const rows = [...(body?.querySelectorAll('tbody:not([aria-busy="true"]) tr') ?? [])].map((tr) => tr.getBoundingClientRect().top);
						const tools = body?.querySelector('.column')?.getBoundingClientRect().bottom;
						return rows.length && { rows, tools, end: body.getBoundingClientRect().bottom, head: body.querySelector('thead').getBoundingClientRect().bottom, over: body.scrollHeight - body.clientHeight };
					}),
				// The buttons fill the body: its height has reached them.
				(r) => r && r.rows.length === 3 && Math.abs(r.end - r.tools) < 2,
				30000
			);
			assert.equal(rest.over, 0, `the body scrolls: ${JSON.stringify(rest)}`);
			assert.ok(rest.rows.every((top) => top >= rest.head - 0.5), `a row is under the header: ${JSON.stringify(rest)}`);
		},
		{ viewport: { width: 360, height: 640 }, home: ON_COLLECT }
	);
});
