// The tail pane follows the page's selection (da-lqz3j, vividn: "if you
// have a piece of data selected, the tail should jump to that piece of data
// to show surrounding data, similarly, if you select a time, the tail
// should jump to that time, show a white dotted line where the selected
// time is in the data. if you select a range of times, then only show the
// data that appears within that range in the tail").
//
// The selection is set through the stores the dayview and the nowview
// write — the `hid` pill a tap on a mark makes, and the cursor a press on
// a time makes — and every row is the CLI's, named by hid.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { sharedApp, startApp, stopApp } from './support/app.mjs';
import { until } from './support/until.mjs';
import { widgetPane } from './support/layout.mjs';

before(startApp);
after(stopApp);

const APP = sharedApp({ viewport: { width: 1280, height: 1200 } });

const COUNT = 400;
/** The i-th oldest seed's instant: one a minute, ending 2026-09-10 05:00 UTC. */
const at = (i) => new Date(Date.UTC(2026, 8, 10, 5, 0) - (COUNT - 1 - i) * 60_000);
const seedHid = (i) => 'seed' + i.toString().padStart(8, '0');
const seedIndex = (hid) => Number(hid.slice(4));

/** `COUNT` entries restored in one command, as tailwatch.test.mjs seeds them. */
async function seed(app) {
	const backup = await app.run(['db', 'backup', '-']);
	assert.equal(backup.code, 0, backup.stderr);
	const header = JSON.parse(backup.stdout.split('\n')[0]);
	const lines = [JSON.stringify({ ...header, backup_time: at(COUNT - 1).toISOString(), source_db: 'seed', entry_count: COUNT })];
	for (let i = 0; i < COUNT; i++) {
		const t = at(i).toISOString();
		lines.push(
			JSON.stringify({
				hid: seedHid(i),
				slug: `seed:${t}`,
				content_hash: i.toString(16).padStart(64, '0'),
				field: 'seed',
				verb: 'point',
				state: null,
				dur: 'MOMENT',
				following_state: null,
				data: null,
				at: { utc: t, offset_minutes: 0, timezone: 'UTC' },
				create_time: t,
				modify_time: t,
				client_id: '01M281T64122KN04Z1VN626W9J',
				id_structure: '%at%',
				raw_input: 'occur seed',
				parser_version: 2
			})
		);
	}
	const result = await app.run(['db', 'restore', '-', '--merge'], lines.join('\n') + '\n');
	assert.equal(result.code, 0, result.stderr);
	await app.reload();
}

/** The tail's rows held, the ones on screen, the line's and where the body is. */
const tail = (page) =>
	page.evaluate(() => {
		const pane = document.querySelector('section.pane[data-title="tail"]');
		const body = pane.querySelector('.body:not(.behind .body)');
		const box = body.getBoundingClientRect();
		const head = pane.querySelector('thead')?.getBoundingClientRect().bottom ?? box.top;
		const trs = [...pane.querySelectorAll('tbody tr')];
		const onScreen = (tr) => {
			const r = tr.getBoundingClientRect();
			return r.top >= head - 1 && r.bottom <= box.bottom + 1;
		};
		return {
			inflight: window.__datumInflight,
			busy: !!pane.querySelector('[aria-busy="true"]'),
			hids: trs.map((tr) => tr.dataset.hid),
			shown: trs.filter(onScreen).map((tr) => tr.dataset.hid),
			line: trs.filter((tr) => tr.classList.contains('line')).map((tr) => tr.dataset.hid),
			selected: trs.filter((tr) => tr.classList.contains('selected')).map((tr) => tr.dataset.hid),
			atBottom: body.scrollHeight - body.scrollTop - body.clientHeight <= 2
		};
	});

/** The pane at the live end: the newest row last and on screen, at the bottom. */
const atLiveEnd = (page) =>
	until(
		() => tail(page),
		(t) => t.inflight === 0 && t.hids.at(-1) === seedHid(COUNT - 1) && t.shown.includes(seedHid(COUNT - 1)) && t.atBottom
	);

describe('the tail follows the selection', () => {
	test('an entry selected is listed with the rows around it, and on screen; clearing it gives the live end back', async () => {
		await APP.solo(async (app) => {
			const { page } = app;
			await seed(app);
			const live = await atLiveEnd(page);
			assert.ok(!live.hids.includes(seedHid(50)), 'the entry is held already, which tests nothing');

			await page.evaluate((hid) => window.datum.bar.setPills([{ id: 'hid', kind: 'hid', text: hid }]), seedHid(50));
			const t = await until(
				() => tail(page),
				(t) => t.inflight === 0 && t.shown.includes(seedHid(50))
			);
			assert.deepEqual(t.selected, [seedHid(50)], 'the entry is not marked');
			const i = t.hids.indexOf(seedHid(50));
			assert.ok(i > 0 && i < t.hids.length - 1, `no rows both above and below it: ${t.hids[0]}…${t.hids.at(-1)}`);
			// The CLI's order, contiguous: the rows around it and none skipped.
			assert.deepEqual(
				t.hids.map(seedIndex),
				t.hids.map((_, k) => seedIndex(t.hids[0]) + k),
				'the rows around it are not the listing'
			);
			const shown = t.shown.map(seedIndex);
			assert.ok(shown[0] < 50 && shown.at(-1) > 50, `not in the middle of the pane: ${shown[0]}…${shown.at(-1)}`);

			// Scrolled to the bottom of what is held, the rows under it page in.
			const newest = seedIndex(t.hids.at(-1));
			await page.evaluate(() => {
				const body = document.querySelector('section.pane[data-title="tail"] .body:not(.behind .body)');
				body.scrollTop = body.scrollHeight;
			});
			await until(
				() => tail(page),
				(t) => seedIndex(t.hids.at(-1)) > newest
			);

			await page.evaluate(() => window.datum.bar.setPills([]));
			await atLiveEnd(page);
		});
	});

	test('a time selected is listed around, with the dotted line over the first row after it', async () => {
		await APP.solo(async (app) => {
			const { page } = app;
			await seed(app);
			await atLiveEnd(page);
			// Half a minute past the 100th: the line falls between it and the 101st.
			await page.evaluate((at) => window.datum.cursor.point({ at: new Date(at), step: 1 }), +at(100) + 30_000);
			const t = await until(
				() => tail(page),
				(t) => t.inflight === 0 && t.line.length > 0 && t.shown.includes(seedHid(101))
			);
			assert.deepEqual(t.line, [seedHid(101)], 'the line is not over the first row after the time');
			assert.ok(t.shown.includes(seedHid(100)), 'the row before the time is not on screen');
			const line = await page.evaluate(
				() => getComputedStyle(document.querySelector('section.pane[data-title="tail"] tr.line')).backgroundImage
			);
			assert.match(line, /rgb\(255, 255, 255\)/, `the line is not white: ${line}`);

			await page.evaluate(() => window.datum.cursor.set(null));
			const back = await atLiveEnd(page);
			assert.deepEqual(back.line, [], 'the line outlived the selection');
		});
	});

	test('a range selected shows only the rows inside it, until it is cleared', async () => {
		await APP.solo(async (app) => {
			const { page } = app;
			await seed(app);
			await atLiveEnd(page);
			// Ten minutes ending at the 220th: the 210th to the 220th, both edges in.
			await page.evaluate((at) => window.datum.cursor.point({ at: new Date(at), span: 10 }), +at(220));
			const want = Array.from({ length: 11 }, (_, k) => seedHid(210 + k));
			const t = await until(
				() => tail(page),
				(t) => t.inflight === 0 && t.hids.join() === want.join()
			);
			assert.deepEqual(t.line, [], 'a range draws no line');

			await page.evaluate(() => window.datum.cursor.set(null));
			await atLiveEnd(page);
		});
	});
});

// When the pane changes height — the keyboard opening — the tail keeps what
// the reader was looking at (da-vcdil, vividn: «if it's at "now", it should
// generally keep now visible … if there is a selected time visible … it
// should resize around the selected time»). The browser alone keeps the top.
describe('the tail resized keeps its place', () => {
	/** `main` as one tail pane, whose height is the page's: the stock tail is a strip of fixed height. */
	const ONLY_TAIL = JSON.stringify({ version: 1, name: 'main', root: widgetPane('only', 'tail') });
	/** The body's height, and where in it, as a share of it, the line and each row on screen start. */
	const place = (page) =>
		page.evaluate(() => {
			const body = document.querySelector('section.pane[data-title="tail"] .body:not(.behind .body)');
			const box = body.getBoundingClientRect();
			const share = (y) => (y - box.top) / body.clientHeight;
			const line = body.querySelector('tr.line');
			const mid = [...body.querySelectorAll('tbody tr')].find((tr) => tr.getBoundingClientRect().bottom > box.top + body.clientHeight / 2);
			return {
				inflight: window.__datumInflight,
				height: body.clientHeight,
				line: line ? share(line.getBoundingClientRect().top) : null,
				mid: mid?.dataset.hid ?? null,
				shareOf: Object.fromEntries(
					[...body.querySelectorAll('tbody tr')]
						.map((tr) => [tr.dataset.hid, share(tr.getBoundingClientRect().top)])
						.filter(([, y]) => y >= 0 && y < 1)
				)
			};
		});

	/** Shrink the page by `by` px, and wait for the pane's new box to land and its listing to settle. */
	async function shrink(page, by) {
		const before = (await place(page)).height;
		const { width, height } = page.viewportSize();
		await page.setViewportSize({ width, height: height - by });
		await until(
			() => place(page),
			(p) => p.height < before - by / 4
		);
		// The box lands a settle after the resize (150 ms and more), and asks a new count.
		await new Promise((resolve) => setTimeout(resolve, 600));
		return until(
			() => place(page),
			(p) => p.inflight === 0
		);
	}

	test('at now, the newest row stays at the bottom', async () => {
		await APP.solo(async (app) => {
			const { page } = app;
			await seed(app);
			await atLiveEnd(page);
			await shrink(page, 400);
			const t = await tail(page);
			assert.ok(t.atBottom, 'not at the bottom');
			assert.ok(t.shown.includes(seedHid(COUNT - 1)), `the newest row is off screen: ${t.shown.at(0)}…${t.shown.at(-1)}`);
		}, ONLY_TAIL);
	});

	test('a selected time on screen keeps its share of the height', async () => {
		await APP.solo(async (app) => {
			const { page } = app;
			await seed(app);
			await atLiveEnd(page);
			await page.evaluate((at) => window.datum.cursor.point({ at: new Date(at), step: 1 }), +at(100) + 30_000);
			await until(
				() => tail(page),
				(t) => t.inflight === 0 && t.shown.includes(seedHid(101))
			);
			// A quarter down, not the middle: the middle row is kept anyway.
			const was = await page.evaluate(() => {
				const body = document.querySelector('section.pane[data-title="tail"] .body:not(.behind .body)');
				const line = body.querySelector('tr.line').getBoundingClientRect().top - body.getBoundingClientRect().top;
				body.scrollTop += line - body.clientHeight / 4;
				return new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
			}).then(() => place(page));
			assert.ok(Math.abs(was.line - 0.25) < 0.05, `the line is not a quarter down: ${was.line}`);
			const now = await shrink(page, 400);
			assert.ok(now.line !== null && Math.abs(now.line - was.line) < 0.05, `the line moved from ${was.line} to ${now.line}`);
		}, ONLY_TAIL);
	});

	test('scrolled up with nothing selected, the middle row stays in the middle', async () => {
		await APP.solo(async (app) => {
			const { page } = app;
			await seed(app);
			await atLiveEnd(page);
			await page.evaluate(() => {
				const body = document.querySelector('section.pane[data-title="tail"] .body:not(.behind .body)');
				body.scrollTop = (body.scrollHeight - body.clientHeight) / 2;
				return new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
			});
			const was = await place(page);
			const now = await shrink(page, 400);
			const share = now.shareOf[was.mid];
			assert.ok(share !== undefined && Math.abs(share - 0.5) < 0.1, `the middle row ${was.mid} is at ${share}`);
		}, ONLY_TAIL);
	});

	// Scrolled that far up, the page above is asked for, and lands a chunk a
	// task: a resize between two chunks once had the next put back the place
	// from before the resize, the top row, as on a loaded CI runner; and the
	// scroll itself, landing between two chunks of the rows laid above the
	// first screen, once had the next put the pane back at now (da-8822s).
	test('resized while the page above lands, the middle row stays in the middle', async () => {
		await APP.solo(async (app) => {
			const { page } = app;
			await seed(app);
			const held = (await atLiveEnd(page)).hids.length;
			await page.evaluate(() => {
				const body = document.querySelector('section.pane[data-title="tail"] .body:not(.behind .body)');
				body.scrollTop = (body.scrollHeight - body.clientHeight) / 2;
			});
			await page.waitForFunction(
				(held) => document.querySelectorAll('section.pane[data-title="tail"] tbody tr').length > held,
				held
			);
			const was = await place(page);
			const now = await shrink(page, 400);
			const share = now.shareOf[was.mid];
			assert.ok(share !== undefined && Math.abs(share - 0.5) < 0.1, `the middle row ${was.mid} is at ${share}`);
		}, ONLY_TAIL);
	});
});

// A write to a row on screen shows at once away from the live end too
// (da_sy28q5fz, vividn: «Sometimes it seems the tail widget doesn't update
// when you're scrolled back in time and then delete an entry»): the rows
// held around the screen are read again, not only the newest page.
describe('a write to a past row on screen shows at once', () => {
	/** Each row's top, from the body's, by hid; and each row's text. */
	const rowsOf = (page) =>
		page.evaluate(() => {
			const body = document.querySelector('section.pane[data-title="tail"] .body:not(.behind .body)');
			const top = body.getBoundingClientRect().top;
			const trs = [...body.querySelectorAll('tbody tr')];
			return {
				inflight: window.__datumInflight,
				y: Object.fromEntries(trs.map((tr) => [tr.dataset.hid, tr.getBoundingClientRect().top - top])),
				text: Object.fromEntries(trs.map((tr) => [tr.dataset.hid, tr.textContent]))
			};
		});

	/** Run `argv` and redraw the panes as a write of the page's own does; then the rows once at rest with `ok`. */
	async function write(app, argv, ok) {
		const r = await app.run(argv);
		assert.equal(r.code, 0, r.stderr);
		await app.redraw();
		return until(
			() => rowsOf(app.page),
			(t) => t.inflight === 0 && ok(t)
		);
	}

	/** A delete, an edit and a retime of rows under `top`, the screen's first row, which stays put. */
	async function writes(app) {
		const t0 = await tail(app.page);
		const [top, gone, edited, moved] = t0.shown.map(seedIndex).filter((i, k, all) => k === 0 || i > all[0] + 2).slice(0, 4).map(seedHid);
		assert.ok(moved, `too few rows on screen: ${t0.shown.join()}`);
		const y0 = (await rowsOf(app.page)).y[top];
		// A jump is a row's height or more; a cell wrapping anew may move it a pixel.
		const still = (t, what) => assert.ok(Math.abs(t.y[top] - y0) < 10, `the rows jumped at the ${what}: ${y0} → ${t.y[top]}`);

		let t = await write(app, ['delete', gone], (t) => !(gone in t.y));
		still(t, 'delete');

		t = await write(app, ['update', edited, 'state=hot'], (t) => /hot/.test(t.text[edited] ?? ''));
		still(t, 'edit');

		// Retimed to long before every row held: gone from where it was.
		t = await write(app, ['retime', moved, '2026-01-01T12:00+00:00'], (t) => !(moved in t.y));
		still(t, 'retime');
	}

	test('with a time selected in the past', async () => {
		await APP.solo(async (app) => {
			const { page } = app;
			await seed(app);
			await atLiveEnd(page);
			await page.evaluate((at) => window.datum.cursor.point({ at: new Date(at), step: 1 }), +at(100) + 30_000);
			await until(
				() => tail(page),
				(t) => t.inflight === 0 && t.shown.includes(seedHid(101))
			);
			await writes(app);
		});
	});

	test('scrolled up past the newest page', async () => {
		await APP.solo(async (app) => {
			const { page } = app;
			await seed(app);
			const held = (await atLiveEnd(page)).hids.length;
			// To the top: the page above lands, and the screen is older than the newest page.
			await page.evaluate(() => {
				document.querySelector('section.pane[data-title="tail"] .body:not(.behind .body)').scrollTop = 0;
			});
			await until(
				() => tail(page),
				(t) => t.inflight === 0 && t.hids.length > held
			);
			await page.evaluate(() => {
				document.querySelector('section.pane[data-title="tail"] .body:not(.behind .body)').scrollTop = 40;
				return new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
			});
			const t = await tail(page);
			assert.ok(seedIndex(t.shown.at(-1)) < COUNT - held, `the screen is inside the newest page: ${t.shown.at(-1)}`);
			await writes(app);
		});
	});

	// The scroll's settle puts the place back, 150 ms after it: a reader's
	// scroll to the top just before, its event not out yet, was taken for the
	// widget's own, and no page above was ever asked for (da_xx4g1ifb).
	test('a scroll to the top in the frame a settle lands in asks for the page above', async () => {
		await APP.solo(async (app) => {
			const { page } = app;
			await seed(app);
			const held = (
				await until(
					() => tail(page),
					(t) => t.inflight === 0 && !t.busy && t.atBottom && t.hids.includes(seedHid(COUNT - 1))
				)
			).hids.length;
			await page.evaluate(() => {
				const body = document.querySelector('section.pane[data-title="tail"] .body:not(.behind .body)');
				const real = window.setTimeout;
				window.__met = false;
				// The settle's timer, by its length (`SETTLE_MS`), and only once.
				window.setTimeout = (fn, ms, ...rest) =>
					real(
						ms === 150
							? () => {
									if (!window.__met && body.scrollTop > 0) {
										window.__met = true;
										body.scrollTop = 0;
									}
									fn(...rest);
								}
							: fn,
						ms,
						...(ms === 150 ? [] : rest)
					);
				// A few rows up: other rows on screen for the settle to size by, and no page asked for yet.
				body.scrollTop -= 100;
			});
			await page.waitForFunction(() => window.__met);
			await until(
				() => tail(page),
				(t) => t.inflight === 0 && !t.busy && t.hids.length > held
			);
		});
	});

	// The same, taken by the place the re-read after a write puts back.
	test('a scroll to the top in the frame a re-read lands in asks for the page above', async () => {
		await APP.solo(async (app) => {
			const { page } = app;
			await seed(app);
			await until(
				() => tail(page),
				(t) => t.inflight === 0 && !t.busy && t.atBottom && t.hids.includes(seedHid(COUNT - 1))
			);
			await page.evaluate(() => {
				const body = document.querySelector('section.pane[data-title="tail"] .body:not(.behind .body)');
				body.scrollTop -= 100;
				window.__met = false;
				const previous = window.datum.setRunner(async (argv, ...rest) => {
					const result = await previous(argv, ...rest);
					if (argv[0] === 'head' && argv.includes('--below')) {
						window.__met = true;
						body.scrollTop = 0;
					}
					return result;
				});
				return new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
			});
			const before = (await tail(page)).hids[0];
			await app.redraw();
			await page.waitForFunction(() => window.__met);
			await until(
				() => tail(page),
				(t) => t.inflight === 0 && !t.busy && t.hids[0] < before
			);
		});
	});

	// A page above landing while the re-read is out shifts every index held:
	// the re-read is placed by the row it was asked below, not by where that
	// row was, or the rows just above its window vanish.
	test('a page above landing during the re-read loses no row', async () => {
		await APP.solo(async (app) => {
			const { page } = app;
			await seed(app);
			const held = (await atLiveEnd(page)).hids.length;
			const body = 'section.pane[data-title="tail"] .body:not(.behind .body)';
			await page.evaluate((body) => (document.querySelector(body).scrollTop = 0), body);
			await until(
				() => tail(page),
				(t) => t.inflight === 0 && !t.busy && t.hids.length > held
			);
			await page.evaluate((body) => {
				document.querySelector(body).scrollTop = 40;
				return new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
			}, body);
			// So near the top asks for another page: the rows at rest, or the scene is a landing's.
			const t0 = await until(
				() => tail(page),
				(t) => t.inflight === 0 && !t.busy
			);
			assert.ok(seedIndex(t0.hids[0]) > 0, 'the start of the log is held: no page above to land');
			const gone = t0.shown[3];
			// The re-read held until a page above has landed.
			await page.evaluate(() => {
				let release;
				window.__release = new Promise((r) => (release = r));
				window.__releaseNow = release;
				window.__asked = false;
				const previous = window.datum.setRunner(async (argv, ...rest) => {
					if (argv[0] === 'head' && argv.includes('--below')) {
						window.__asked = true;
						await window.__release;
					}
					return previous(argv, ...rest);
				});
			});
			const r = await app.run(['delete', gone]);
			assert.equal(r.code, 0, r.stderr);
			const redrawn = app.redraw();
			await page.waitForFunction(() => window.__asked);
			const before = (await tail(page)).hids[0];
			await page.evaluate((body) => (document.querySelector(body).scrollTop = 0), body);
			await until(
				() => tail(page),
				(t) => !t.busy && t.hids[0] !== before
			);
			const kept = (await tail(page)).hids.filter((hid) => hid !== gone);
			await page.evaluate(() => window.__releaseNow());
			await redrawn;
			const t = await until(
				() => tail(page),
				(t) => t.inflight === 0 && !t.hids.includes(gone)
			);
			assert.deepEqual(
				kept.filter((hid) => !t.hids.includes(hid)),
				[],
				'rows held before the re-read landed vanished'
			);
		});
	});

	// The oldest row held is the one the re-read is asked below, so nothing
	// read said it was gone: deleted while a page above was out, it stayed.
	test('the oldest row of a short log, deleted while a page above is out, goes', async () => {
		await APP.solo(async (app) => {
			const { page } = app;
			for (const m of [1, 2, 3, 4]) assert.equal((await app.run(['moment', 'a', '-y', '-t', `10:0${m}`])).code, 0);
			await app.redraw();
			const { hids } = await until(
				() => tail(page),
				(t) => t.inflight === 0 && !t.busy && t.hids.length === 4
			);
			await page.evaluate(() => {
				const release = new Promise((r) => (window.__releaseNow = r));
				window.__asked = false;
				const previous = window.datum.setRunner(async (argv, ...rest) => {
					if (argv.includes('--above')) {
						window.__asked = true;
						await release;
					}
					return previous(argv, ...rest);
				});
				document
					.querySelector('section.pane[data-title="tail"] .body:not(.behind .body)')
					.dispatchEvent(new WheelEvent('wheel', { deltaY: -50, bubbles: true }));
			});
			await page.waitForFunction(() => window.__asked);
			const r = await app.run(['delete', `${hids[0]},${hids[2]}`]);
			assert.equal(r.code, 0, r.stderr);
			// `app.redraw()` waits for no command in flight, and the page above is one.
			await page.evaluate(() => {
				const channel = new BroadcastChannel('datum-db-changes');
				channel.postMessage({ from: 'test', dbs: ['datum'] });
				channel.close();
			});
			const t = await until(
				() => tail(page),
				(t) => !t.hids.includes(hids[2])
			);
			assert.deepEqual(t.hids, [hids[1], hids[3]]);
			// And the page above, landing late, brings nothing back.
			await page.evaluate(() => window.__releaseNow());
			const landed = await until(
				() => tail(page),
				(t) => t.inflight === 0 && !t.busy
			);
			assert.deepEqual(landed.hids, t.hids);
		});
	});
});
