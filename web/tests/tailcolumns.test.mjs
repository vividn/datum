// The tail pane's columns in a narrow pane (da-kk0d).
//
// vividn, 2026-09-17: «Sacrifice the _n and hid columns in the tail view at
// smaller widths». On a phone the two took two of five columns and broke
// `field` and `state` mid-word. They are one column now, `ref` (da-kjikt):
// a row's `_n` where it has one, else its hid.
//
// Too narrow is measured: the pane's hidden width probe (TailTable.svelte)
// draws every column at its narrowest with words whole, and the widths a
// test sizes the pane by are read off it, never written down. A broken word
// is a row taller than the one-line probe's row.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { HELD_AT, ON_COLLECT, startApp, stopApp, withApp, sharedApp } from './support/app.mjs';
import { draft, widgetPane } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const SEED = ['switch activity working', 'start music', 'occur coffee'];

/** The `main` tab as one tail pane, so the pane's width is the viewport's less its frame. */
const ONLY_TAIL = JSON.stringify({ version: 1, name: 'main', root: widgetPane('only', 'tail') });

/** Store `lines` through the seam's quiet door, then redraw: these layouts have no CLI widget to type into. */
async function seedLines(app, lines) {
	for (const line of lines) await app.runLine(line);
	await app.redraw();
}

const TAIL = 'section.pane[data-title="tail"]';

/** The tail as drawn: its box, header keys, rows, whether any row is taller than a line, and the probe's widths. */
const table = (page) =>
	page.evaluate((sel) => {
		const pane = document.querySelector(sel);
		const body = pane.querySelector('.body');
		const style = getComputedStyle(body);
		const line = pane.querySelector('table.probe:not(.wide) tfoot:last-child tr').getBoundingClientRect().height;
		const trs = [...pane.querySelectorAll('tbody tr')];
		// What each set of columns needs, as the component reckons it: the
		// cells' widths, less the right padding the last one drawn drops.
		const cells = [...pane.querySelectorAll('div.probe.wide > .tr:first-child > .cell')];
		const needs = (drop) => {
			const set = cells.filter((c) => !drop.includes(c.dataset.key));
			const sum = set.reduce((s, c) => s + c.getBoundingClientRect().width, 0);
			return sum - parseFloat(getComputedStyle(set.at(-1)).paddingRight);
		};
		return {
			width: body.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight),
			keys: [...pane.querySelectorAll('thead th')].map((th) => th.dataset.key),
			hids: trs.map((tr) => tr.dataset.hid),
			tall: trs.filter((tr) => tr.getBoundingClientRect().height > line + 0.5).map((tr) => tr.textContent),
			sideways: body.scrollWidth > body.clientWidth + 1,
			needs: { all: needs([]), noRef: needs(['ref']) }
		};
	}, TAIL);

/** The tail as drawn, once its width probe has measured every column. */
async function measured(page) {
	await page.waitForFunction(
		(sel) =>
			window.__datumInflight === 0 &&
			[...document.querySelectorAll(`${sel} div.probe.wide > .tr:first-child > .cell`)].every(
				(cell, _, all) => all.length > 0 && cell.getBoundingClientRect().width > 0
			),
		TAIL
	);
	return table(page);
}

/** Wait until the tail, at rest, draws the columns `keys`; say what it drew if it does not. */
const drawsKeys = (page, keys) =>
	page
		.waitForFunction(
			([sel, keys]) =>
				window.__datumInflight === 0 &&
				JSON.stringify([...document.querySelectorAll(`${sel} thead th`)].map((th) => th.dataset.key)) === JSON.stringify(keys),
			[TAIL, keys]
		)
		.catch(async (e) => {
			throw new Error(`not ${keys}: ${JSON.stringify(await table(page))}`, { cause: e });
		});

/**
 * Resize the viewport so the tail's content box is `width` wide, and wait
 * until the table is laid out across it: the pane hears its box a settle
 * after the resize (`settle`, 150 ms and more under load), and until then
 * the table keeps the width it had.
 */
async function paneWidth(page, width) {
	const { width: now } = await table(page);
	const viewport = page.viewportSize();
	await page.setViewportSize({ width: viewport.width + Math.round(width - now), height: viewport.height });
	await page.waitForFunction(
		([sel, width]) => {
			const body = document.querySelector(`${sel} .body`);
			const style = getComputedStyle(body);
			const table = body.querySelector('table:not(.probe)');
			return (
				Math.abs(body.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight) - width) < 1 &&
				(!table || Math.abs(table.getBoundingClientRect().width - width) < 1)
			);
		},
		[TAIL, width]
	);
}

const ALL = ['ref', 'time', 'field', 'state'];
const THREE = ['time', 'field', 'state'];

/** The columns a box `width` wide draws, by the probe's `needs`: the widest set that fits. */
const drops = (needs, width) => (needs.all <= width ? ALL : THREE);

// ONE app for the tests on the tail alone (sharedApp in support/app.mjs),
// `main` opened as a draft of that one pane: each seeds and then REDRAWS
// through the change channel (da-s4i98), so a test is a redraw and not a
// boot. A test that wants another screen resizes to it; `home` puts it back.
// The phones open apps of their own, FRESH: a touch device is the context's.
const shared = sharedApp({ viewport: { width: 400, height: 700 } });
const onTail = (fn) => shared.solo(fn, ONLY_TAIL);
describe('a narrow tail gives up ref', () => {
	test('at 250px: ref goes, no word broken, every row keeps its hid', async () => {
		await onTail(async (app) => {
			const { page } = app;
			await seedLines(app, SEED);
			await paneWidth(page, 250);
			const { needs } = await measured(page);
			assert.ok(needs.all > 250, `all four fit 250px (${needs.all}px), which tests nothing`);
			await drawsKeys(page, drops(needs, 250));
			const t = await table(page);
			assert.ok(!t.keys.includes('ref'), `ref is drawn: ${t.keys}`);
			assert.ok(t.hids.length >= SEED.length, `rows: ${t.hids}`);
			assert.ok(t.hids.every((hid) => hid), 'a row without its data-hid');
			assert.deepEqual(t.tall, [], 'a row taller than one line');
			assert.ok(!t.sideways, 'the pane scrolls sideways');
			assert.deepEqual(app.errors, []);
		});
	});

	test('narrower than ref needs: time, field, state', async () => {
		await onTail(async (app) => {
			const { page } = app;
			await seedLines(app, SEED);
			const { needs } = await measured(page);
			await paneWidth(page, Math.ceil(needs.noRef) + 1);
			await drawsKeys(page, THREE);
			const t = await table(page);
			assert.ok(t.hids.every((hid) => hid), 'a row without its data-hid');
			assert.deepEqual(t.tall, [], 'a row taller than one line');
			assert.ok(!t.sideways, 'the pane scrolls sideways');
		});
	});

	test('at 420px: all four columns', async () => {
		await onTail(async (app) => {
			const { page } = app;
			await seedLines(app, SEED);
			await paneWidth(page, 420);
			await drawsKeys(page, ALL);
			const t = await table(page);
			assert.deepEqual(t.tall, [], 'a row taller than one line');
		});
	});

	test('across the boundary both ways: the columns go and come back, the reader keeps their place', async () => {
		await onTail(async (app) => {
			const { page } = app;
			await page.setViewportSize({ width: 600, height: 400 });
			await seedLines(app, Array.from({ length: 60 }, (_, i) => `occur coffee -t 05${String(i).padStart(2, '0')}`));
			const { needs } = await measured(page);
			const wide = Math.ceil(needs.all) + 20;
			const narrow = Math.ceil(needs.noRef) + 2;
			await paneWidth(page, wide);
			await drawsKeys(page, ALL);

			// The whole log is held from the first listing, the page above
			// the screen with it (da-gtk48), and is three screens and more:
			// scroll to the middle, scrolled up, so a resize keeps the
			// place, not the live end.
			const held = await until(
				() =>
					page.evaluate((sel) => {
						const body = document.querySelector(`${sel} .body`);
						return { rows: body.querySelectorAll('tbody tr').length, scrollHeight: body.scrollHeight, clientHeight: body.clientHeight };
					}, TAIL),
				(seen) => seen.rows === 60
			);
			assert.ok(held.scrollHeight >= 3 * held.clientHeight, `the log is not three screens: ${JSON.stringify(held)}`);
			// The scroll event lands on a frame: let it, before the resize.
			await page.evaluate(async (sel) => {
				document.querySelector(`${sel} .body`).scrollTop = 200;
				for (let i = 0; i < 2; i++) await new Promise((resolve) => requestAnimationFrame(resolve));
			}, TAIL);
			/** The reader's row: the first whole one under the header, and where it is. */
			const at = await page.evaluate((sel) => {
				const body = document.querySelector(`${sel} .body`);
				const top = body.getBoundingClientRect().top;
				const tr = [...body.querySelectorAll('tbody tr')].find((tr) => tr.getBoundingClientRect().top > top + 40);
				return { hid: tr.dataset.hid, y: tr.getBoundingClientRect().top - top };
			}, TAIL);
			const y = () =>
				page.evaluate(
					([sel, hid]) => {
						const body = document.querySelector(`${sel} .body`);
						const tr = body.querySelector(`tbody tr[data-hid="${hid}"]`);
						return tr ? tr.getBoundingClientRect().top - body.getBoundingClientRect().top : null;
					},
					[TAIL, at.hid]
				);
			// Put back once the box lands and the columns change: polled.
			const kept = (seen) => seen !== null && Math.abs(seen - at.y) < 2;

			await paneWidth(page, narrow);
			await drawsKeys(page, THREE);
			await until(y, kept);

			await paneWidth(page, wide);
			await drawsKeys(page, ALL);
			await until(y, kept);
		});
	});

	for (const [width, height] of [
		[390, 664],
		[360, 640]
	]) {
		// What the rule is, at a phone's width: the widest set of columns
		// whose widths the box holds. Which set that IS depends on the box
		// AND on the type, and da-hkjp made `mobile`'s tail type smaller.
		// Both sizes are the same rule, so the test asserts the
		// rule and lets the MEASUREMENT say which side of it this size is on
		// rather than writing the answer down per size.
		test(`the mobile layout at ${width}x${height}: no word broken`, async () => {
			await withApp(
				async (app) => {
					const { page } = app;
					await seedLines(app, SEED);
					const { needs, width: box } = await measured(page);
					await drawsKeys(page, drops(needs, box));
					const t = await table(page);
					assert.ok(t.hids.length > 0, 'no rows');
					assert.deepEqual(t.tall, [], 'a row taller than one line');
					assert.ok(!t.sideways, 'the pane scrolls sideways');
				},
				{ viewport: { width, height }, device: { isMobile: true, hasTouch: true }, home: ON_COLLECT }
			);
		});
	}
});

// The offsets have a column of their own, so the clocks line up (da_hkoe2fc2).
describe('a row in another zone puts its offset in a tz column', () => {
	/** The header's words by column, and each row's tz cell, time cell, and where its clock starts. */
	const zones = (page) =>
		page.evaluate((sel) => {
			const pane = document.querySelector(sel);
			const cell = (tr, key) => tr.querySelector(`td[data-key="${key}"]`);
			return {
				headers: Object.fromEntries([...pane.querySelectorAll('thead th')].map((th) => [th.dataset.key, th.textContent.trim()])),
				rows: [...pane.querySelectorAll('tbody tr')].map((tr) => {
					const time = cell(tr, 'time');
					const range = document.createRange();
					const walker = document.createTreeWalker(time, NodeFilter.SHOW_TEXT);
					for (let node; (node = walker.nextNode()); ) {
						const i = node.data.search(/\d\d:\d\d:\d\d/);
						if (i >= 0) (range.setStart(node, i), range.setEnd(node, i + 8));
					}
					return { tz: cell(tr, 'tz')?.textContent, time: time.textContent, x: range.getBoundingClientRect().left };
				})
			};
		}, TAIL);

	for (const [width, options] of [
		[375, { viewport: { width: 375, height: 667 }, device: { isMobile: true, hasTouch: true }, home: ON_COLLECT }],
		[1280, { viewport: { width: 1280, height: 720 }, prepare: (context) => context.addInitScript(draft, ONLY_TAIL) }]
	]) {
		test(`at ${width}px: the tz column comes with the row, and every clock starts at one place`, async () => {
			await withApp(async (app) => {
				const { page } = app;
				await seedLines(app, ['occur tea -yy -t 09:00', 'occur tea -y -t 09:00', 'occur tea -t -5']);
				await measured(page);
				const one = await until(() => zones(page), (z) => z.rows.length === 3);
				assert.equal(one.headers.time, '(+0) time');
				assert.ok(!('tz' in one.headers), JSON.stringify(one));

				await seedLines(app, ['occur coffee -y -t 08:00 -z Etc/GMT+5']);
				await measured(page);
				const mixed = await until(() => zones(page), (z) => z.rows.length === 4);
				assert.equal(mixed.headers.time, '(+0) time');
				assert.equal(mixed.headers.tz, 'tz');
				assert.deepEqual(mixed.rows.map((r) => r.tz), ['', '', '(-5)', '']);
				assert.equal(mixed.rows[2].time, '-1d 08:00:00');
				for (const r of mixed.rows) assert.ok(r.x > 0 && Math.abs(r.x - mixed.rows[0].x) < 0.5, JSON.stringify(mixed.rows));
				assert.ok(!(await table(page)).sideways, 'the pane scrolls sideways');
				assert.deepEqual(app.errors, []);
			}, options);
		});
	}
});

// The header keeps its height (da-1o33i). vividn, 2026-10-06: «The header row
// changes its height quite a bit as you are scrolling when it should remain
// fixed (I notice "field" sometimes wraps to "fiel\nd")». One row with a long
// state let the table squeeze `field` to a character a line, and the header
// with it, so the header grew and shrank as such rows paged in and out.
describe('the tail header keeps its height', () => {
	/** The header's height, how many lines each `th` draws, and whether the pane scrolls sideways. */
	const header = (page) =>
		page.evaluate((sel) => {
			const pane = document.querySelector(sel);
			const body = pane.querySelector('.body');
			const lines = (th) => {
				const range = document.createRange();
				range.selectNodeContents(th);
				return new Set([...range.getClientRects()].map((r) => Math.round(r.top))).size;
			};
			return {
				height: pane.querySelector('thead').getBoundingClientRect().height,
				lines: Object.fromEntries([...pane.querySelectorAll('thead th')].map((th) => [th.dataset.key, lines(th)])),
				sideways: body.scrollWidth > body.clientWidth + 1
			};
		}, TAIL);

	// Each a minute of its own: the app's clock is held, and a second
	// `switch work` at the same minute is refused.
	const LONG = [
		'switch work "deep in the long refactoring of the parser input module, then reviewing the rest" -t -3',
		'occur medication_evening_dose -t -2',
		`switch work ${'x'.repeat(90)} -t -1`
	];

	/** Store `lines`, each refused loudly, then redraw. */
	async function store(app, lines) {
		for (const line of lines) assert.equal((await app.runLine(line)).code, 0, `\`${line}\` refused`);
		await app.redraw();
	}

	for (const [name, options] of [
		['desktop 1280', { viewport: { width: 1280, height: 720 } }],
		['phone 390', { viewport: { width: 390, height: 664 }, device: { isMobile: true, hasTouch: true } }]
	]) {
		test(`${name}: a long state, a long field name, an unbroken state`, async () => {
			await withApp(
				async (app) => {
					const { page } = app;
					await store(app, ['switch work focus -t -5', 'occur coffee -t -4']);
					await measured(page);
					const short = await header(page);
					for (const line of LONG) {
						await store(app, [line]);
						await measured(page);
						const h = await header(page);
						assert.ok(Object.values(h.lines).every((n) => n === 1), `after ${line}: a header wraps: ${JSON.stringify(h.lines)}`);
						assert.ok(Math.abs(h.height - short.height) < 0.5, `after ${line}: header ${h.height}px, ${short.height}px with short rows`);
						assert.ok(!h.sideways, `after ${line}: the pane scrolls sideways`);
					}
					assert.deepEqual(app.errors, []);
				},
				{ ...options, home: ON_COLLECT, desk: null }
			);
		});
	}
});

// Sized by the screen, and no word broken (da-kg026). vividn, 2026-12-01:
// «the tail widget should resize it's columns a bit more aggresively
// depending on what's visible not what is loaded. right now there is a large
// wasted space on the tail almost always visible because entries 100 lines up
// start having hid and day markers. furthermore, my "environment" field is
// almost always with an awkward line break in it: "environmen / t" that looks
// bad. prefer truncation if there is not enough space on one line».
describe('the tail sizes its columns by the rows on screen, and breaks no word', () => {
	/** Store `rows`, `{ field, at, state? }`, as entries through a restore, then redraw; hids from `kg<first>` on. */
	async function restore(app, rows, first = 0) {
		const backup = await app.run(['db', 'backup', '-']);
		assert.equal(backup.code, 0, backup.stderr);
		const header = JSON.parse(backup.stdout.split('\n')[0]);
		const iso = (ms) => new Date(ms).toISOString();
		const lines = [JSON.stringify({ ...header, backup_time: iso(HELD_AT), source_db: 'seed', entry_count: rows.length })];
		rows.forEach(({ field, at, state = null }, i) =>
			lines.push(
				JSON.stringify({
					hid: 'kg' + (i + first).toString().padStart(10, '0'),
					slug: `${field}:${iso(at)}`,
					content_hash: (i + first).toString(16).padStart(64, '0'),
					field,
					verb: 'point',
					state,
					dur: 'MOMENT',
					following_state: null,
					data: null,
					at: { utc: iso(at), offset_minutes: 0, timezone: 'UTC' },
					create_time: iso(at),
					modify_time: iso(at),
					client_id: '01M281T64122KN04Z1VN626W9J',
					id_structure: '%at%',
					raw_input: `occur ${field}`,
					parser_version: 2
				})
			)
		);
		const result = await app.run(['db', 'restore', '-', '--merge'], lines.join('\n') + '\n');
		assert.equal(result.code, 0, result.stderr);
		await app.redraw();
	}

	/**
	 * The tail's columns as drawn, beside what the rows on screen need of
	 * each: a cell's whole text, laid out (a cut one too), and its padding.
	 * And every cell whose text breaks inside a word — a word whose pieces
	 * stand on more than one line — and every field cell on more than one.
	 */
	const sized = (page) =>
		page.evaluate((sel) => {
			const pane = document.querySelector(sel);
			const body = pane.querySelector('.body');
			const view = body.getBoundingClientRect();
			const top = pane.querySelector('thead').getBoundingClientRect().bottom;
			const text = (el) => {
				const range = document.createRange();
				range.selectNodeContents(el);
				const style = getComputedStyle(el);
				return range.getBoundingClientRect().width + parseFloat(style.paddingLeft) + parseFloat(style.paddingRight);
			};
			const lines = (range) => new Set([...range.getClientRects()].filter((r) => r.width > 0).map((r) => Math.round(r.top))).size;
			const width = {}, need = {}, held = {};
			for (const th of pane.querySelectorAll('thead th')) {
				width[th.dataset.key] = th.getBoundingClientRect().width;
				need[th.dataset.key] = held[th.dataset.key] = text(th);
			}
			const broken = [], tall = [];
			for (const tr of pane.querySelectorAll('tbody tr')) {
				const r = tr.getBoundingClientRect();
				const seen = r.bottom > top + 0.5 && r.top < view.bottom - 0.5;
				for (const td of tr.cells) {
					const key = td.dataset.key;
					held[key] = Math.max(held[key], text(td));
					if (!seen) continue;
					need[key] = Math.max(need[key], text(td));
					const walker = document.createTreeWalker(td, NodeFilter.SHOW_TEXT);
					for (let node; (node = walker.nextNode()); )
						for (const m of node.data.matchAll(/\S+/g)) {
							const range = document.createRange();
							range.setStart(node, m.index);
							range.setEnd(node, m.index + m[0].length);
							if (lines(range) > 1) broken.push(`${key}: ${m[0]}`);
						}
					const whole = document.createRange();
					whole.selectNodeContents(td);
					if (key === 'field' && lines(whole) > 1) tall.push(td.textContent);
				}
			}
			return { width, need, held, broken, tall, sideways: body.scrollWidth > body.clientWidth + 1 };
		}, TAIL);

	/** Each column but the state is as wide as the screen needs, and no wider. */
	const fitsScreen = (s) =>
		Object.keys(s.width)
			.filter((key) => key !== 'state')
			.every((key) => Math.abs(s.width[key] - s.need[key]) <= 1.5);

	const MINUTE = 60_000;
	/** A hundred rows forty days back, whose time cells carry their day, and forty today, which do not. */
	const LOG = [
		...Array.from({ length: 100 }, (_, i) => ({ field: 'seed', at: HELD_AT - 40 * 86_400_000 + i * MINUTE })),
		...Array.from({ length: 40 }, (_, i) => ({ field: 'tea', at: HELD_AT - (40 - i) * MINUTE }))
	];

	/** The rows with a day marker held above the screen; at rest, the columns are the screen's; scrolled to them and settled, they widen. */
	async function byTheScreen(app) {
		const { page } = app;
		await restore(app, LOG);
		await measured(page);
		const rest = await until(() => sized(page), fitsScreen).catch(async (e) => {
			throw new Error(`at rest, not the screen's widths: ${JSON.stringify(await sized(page))}`, { cause: e });
		});
		assert.ok(rest.held.time > rest.need.time + 10, `no row held above the screen needs a wider time: ${JSON.stringify(rest)}`);
		assert.deepEqual(rest.broken, [], 'a word broken across lines');
		assert.ok(!rest.sideways, 'the pane scrolls sideways');

		// Up to the rows forty days back, the reader's own scroll.
		await page.evaluate((sel) => {
			const body = document.querySelector(`${sel} .body`);
			const old = [...body.querySelectorAll('tbody tr')].find((tr) => tr.dataset.hid === 'kg0000000090');
			body.scrollTop += old.getBoundingClientRect().top - body.getBoundingClientRect().top - body.clientHeight / 2;
		}, TAIL);
		const up = await until(
			() => sized(page),
			(s) => s.width.time > rest.width.time + 10 && fitsScreen(s)
		).catch(async (e) => {
			throw new Error(`scrolled to the dated rows, the columns did not follow: ${JSON.stringify(await sized(page))}`, { cause: e });
		});
		assert.deepEqual(up.broken, [], 'a word broken across lines');
		assert.deepEqual(Object.keys(up.width), Object.keys(rest.width), 'a column went or came as the scroll settled');
	}

	test('desktop 1000x800: the columns are the screen\'s, and follow it once a scroll settles', async () => {
		await withApp(byTheScreen, { viewport: { width: 1000, height: 800 }, prepare: (context) => context.addInitScript(draft, ONLY_TAIL) });
	});

	test('phone 390x844: the columns are the screen\'s, and follow it once a scroll settles', async () => {
		await withApp(byTheScreen, {
			viewport: { width: 390, height: 844 },
			device: { isMobile: true, hasTouch: true },
			home: ON_COLLECT
		});
	});

	/**
	 * `main` as the tail beside the welcome text, the tail's share `ratio` of
	 * the width: a pane narrower than the screen, at the screen's own size.
	 */
	const narrowTail = (ratio) =>
		JSON.stringify({
			version: 1,
			name: 'main',
			root: {
				id: 'root',
				tabs: [
					{
						id: 'root-tab',
						content: { id: 'split', direction: 'row', ratios: [ratio, 1 - ratio], children: [widgetPane('only', 'tail'), widgetPane('note', 'welcome')] }
					}
				],
				active: 0,
				bar: { edge: 'top', align: 'start' }
			}
		});

	/**
	 * `environment` where the box cannot hold it beside a state owed a third
	 * of it (its 60-letter word): one line, cut with an ellipsis, its name on
	 * hover; the word cut too, and none broken.
	 */
	async function cut(app) {
		const { page } = app;
		await seedLines(app, ['switch environment outside -t -3', `switch work "focus ${'x'.repeat(60)}" -t -2`]);
		const s = await until(
			() => sized(page),
			(s) => s.width.field !== undefined && s.width.field < s.need.field - 5
		).catch(async (e) => {
			throw new Error(`environment is not cut: ${JSON.stringify(await sized(page))}`, { cause: e });
		});
		assert.deepEqual(s.broken, [], 'a word broken across lines');
		assert.deepEqual(s.tall, [], 'a field on more than one line');
		assert.ok(!s.sideways, 'the pane scrolls sideways');
		const field = page.locator(`${TAIL} tbody td.field`, { hasText: 'environment' });
		const drawn = await field.evaluate((td) => ({
			overflow: getComputedStyle(td).textOverflow,
			cut: td.scrollWidth > td.clientWidth
		}));
		assert.deepEqual(drawn, { overflow: 'ellipsis', cut: true });
		await field.hover();
		assert.equal(await field.getAttribute('title'), 'environment');
		const state = page.locator(`${TAIL} tbody td.state`, { hasText: 'focus' });
		assert.ok(await state.evaluate((td) => td.scrollWidth > td.clientWidth), 'the long word is not cut');
	}

	for (const [name, options, ratio] of [
		// About 180 px of the page beside the destination rail (da_ny50xf4t).
		['desktop 1000x800', { viewport: { width: 1000, height: 800 } }, 0.2],
		['phone 390x844', { viewport: { width: 390, height: 844 }, device: { isMobile: true, hasTouch: true } }, 0.5]
	])
		test(`${name}: a field too long for a narrow pane is one line, cut with an ellipsis`, async () => {
			await withApp(cut, { ...options, prepare: (context) => context.addInitScript(draft, narrowTail(ratio)) });
		});

	/**
	 * Pinned at the bottom, the row partly in view at the top is wider than
	 * the screen's, and one state fits a line beside the narrow column and
	 * wraps beside the wide one. Sized by a screen with that row, the state
	 * wraps and pushes it out; sized by one without it, nothing wraps and it
	 * comes back (da-9v4kx, vividn's phone, 12-02: «rapidly alternating
	 * between these two states»). At rest, nothing the reader did, the
	 * columns hold still: wide, from the settle that took that row in.
	 */
	async function still(app) {
		const { page } = app;
		const MINUTE = 60_000;
		await restore(app, Array.from({ length: 40 }, (_, i) => ({ field: 'tea', at: HELD_AT - (41 - i) * MINUTE })));
		await measured(page);
		/** The screen as drawn: the rows whole under the header, a row's height, the room over them, and the state column's text width. */
		const screen = () =>
			page.evaluate((sel) => {
				const body = document.querySelector(`${sel} .body`);
				const top = body.querySelector('thead').getBoundingClientRect().bottom;
				const trs = [...body.querySelectorAll('tbody tr')];
				const whole = trs.filter((tr) => tr.getBoundingClientRect().top >= top - 0.5);
				const td = whole.at(-1).querySelector('td.state');
				const style = getComputedStyle(td);
				return {
					whole: whole.length,
					row: whole[0].getBoundingClientRect().height,
					room: whole[0].getBoundingClientRect().top - top,
					text: td.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight)
				};
			}, TAIL);
		// A row half in view over the screen, the one that swings: the pane
		// is a share of the page's height, so that share is measured first,
		// each reading only once two in a row agree (a loaded runner read one
		// mid-reflow, da-r9w06), and the step taken again until it lands.
		const under = (s) => s.room + s.whole * s.row;
		const settled = (ok = () => true) => {
			let last;
			return until(screen, (s) => {
				const same = JSON.stringify(s) === last;
				last = JSON.stringify(s);
				return same && ok(s);
			});
		};
		const tall = async (by, ok) => {
			const viewport = page.viewportSize();
			await page.setViewportSize({ ...viewport, height: viewport.height + by });
			return settled(ok);
		};
		const first = await settled((s) => s.whole > 3);
		let before = await tall(40, (s) => Math.abs(under(s) - under(first)) > 5);
		let share = (under(before) - under(first)) / 40;
		const half = (s) => Math.abs(s.room - s.row / 2) < 3;
		for (let tries = 0; !half(before); tries++) {
			if (tries === 5) throw new Error(`could not put a row half in view: room ${before.room}, row ${before.row}, share ${share}`);
			const by = Math.round((before.row / 2 - before.room) / share) || Math.sign(before.row / 2 - before.room);
			const after = await tall(by);
			if (Math.abs(under(after) - under(before)) > 1) share = (under(after) - under(before)) / by;
			before = after;
		}

		// The state: short words up to just under the column, in its own font.
		const words = await page.evaluate(
			([sel, text]) => {
				const td = document.querySelector(`${sel} tbody tr:last-child td.state`);
				const span = td.appendChild(document.createElement('span'));
				span.style.whiteSpace = 'nowrap';
				// From the cell's content edge: the lead (the state before, ` ●`) is on the line too.
				const left = td.getBoundingClientRect().left + td.clientLeft + parseFloat(getComputedStyle(td).paddingLeft);
				let words = 'order';
				for (let i = 0; ; i++) {
					span.textContent = `${words} w${i}`;
					if (span.getBoundingClientRect().right - left > text - 4) break;
					words = span.textContent;
				}
				span.remove();
				return words;
			},
			[TAIL, before.text]
		);
		const narrow = await page.evaluate((sel) => document.querySelector(`${sel} thead th[data-key="time"]`).getBoundingClientRect().width, TAIL);
		// The screen's rows are today's alone, that state the newest, and the row over them forty days back.
		for (let i = 0; i < 41 - before.whole; i++) assert.equal((await app.run(['delete', 'kg' + i.toString().padStart(10, '0')])).code, 0);
		await restore(app, [{ field: 'tea', at: HELD_AT - MINUTE, state: words }], 50);
		await restore(
			app,
			Array.from({ length: 30 }, (_, i) => ({ field: 'seed', at: HELD_AT - 40 * 86_400_000 + i * MINUTE })),
			100
		);
		await measured(page);

		/** The time column's width and the rows' count in view, each frame for `ms`. */
		const sample = (ms) =>
			page.evaluate(
				async ([sel, ms]) => {
					const body = document.querySelector(`${sel} .body`);
					const seen = new Set();
					for (const end = performance.now() + ms; performance.now() < end; ) {
						await new Promise((resolve) => requestAnimationFrame(resolve));
						const top = body.querySelector('thead').getBoundingClientRect().bottom;
						const bottom = body.getBoundingClientRect().bottom;
						const rows = [...body.querySelectorAll('tbody tr')].filter((tr) => {
							const r = tr.getBoundingClientRect();
							return r.bottom > top + 0.5 && r.top < bottom - 0.5;
						});
						const time = body.querySelector('thead th[data-key="time"]').getBoundingClientRect().width;
						seen.add(`${time.toFixed(1)}px ${rows.length} rows, top ${rows[0]?.dataset.hid}`);
					}
					return [...seen];
				},
				[TAIL, ms]
			);
		// Let the first screen's own settle go by, then watch it at rest.
		await sample(500);
		const rest = await sample(2000);
		assert.equal(rest.length, 1, `the columns swing at rest: ${rest.join(' | ')}`);
		// It widened for the row forty days back once, as a settle does.
		assert.ok(parseFloat(rest[0]) > narrow + 10, `the time column never took in the row forty days back (${narrow}px): ${rest[0]}`);
		assert.deepEqual(app.errors, []);
	}

	for (const [name, options] of [
		['desktop 1000x800', { viewport: { width: 1000, height: 800 }, prepare: (context) => context.addInitScript(draft, ONLY_TAIL) }],
		['phone 390x844', { viewport: { width: 390, height: 844 }, device: { isMobile: true, hasTouch: true }, home: ON_COLLECT }]
	])
		test(`${name}: pinned at the bottom, a row moving in and out of view does not swing the columns`, async () => {
			await withApp(still, options);
		});
});
