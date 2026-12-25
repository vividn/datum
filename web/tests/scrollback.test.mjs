// TWO ENTRIES SIDE BY SIDE ON A PHONE, AND THE MEASUREMENTS THAT SAY SO
// (da-5iyo).
//
// vividn, 2026-09-21, reviewing PR 46: «ideally, but this can be another PR,
// the output of a single entry should be narrow enough to comfortably fit
// 2 on mobile side by side.»
//
// `#lib/scrollback.ts` answers that with two numbers, and a number in a
// file is only as good as the measurement behind it — a breakpoint chosen
// by eye reads exactly the same. So this file TAKES BOTH MEASUREMENTS
// AGAIN, against the built app, and holds the constants to what it finds:
//
// 1. `MIN` is above the width an entry's output starts being CUT at. The
//    column is narrowed a step at a time until something inside an entry
//    overflows its box, and the width that first does has to be under
//    `MIN` — with room to spare, so that a rewording of what datum echoes
//    cannot land on the number itself.
// 2. `WANT` is at or above the width an entry's lines ASK for. Measured
//    with one column in a wide box, where nothing wraps and a document's
//    lines are exactly as wide as they want to be.
//
// And then the claim itself: at the two real phone sizes the bead names —
// the root's declared minimum of 412×563 and the 390×844 the phone drives
// run at — the CLI widget draws TWO columns and cuts nothing; at a box too
// narrow for two it draws ONE and cuts nothing there either, which is the
// reading this started from, unchanged.
//
// `query: 'cli'` throughout: the one-pane layout is the CLI at the width
// of the screen, which is what makes a viewport a column count.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import { startApp, stopApp, withApp, todayAt } from './support/app.mjs';

registerHooks({
	resolve(specifier, context, next) {
		if (/^\.\/.*\.js$/.test(specifier) && context.parentURL?.includes('/src/lib/'))
			return next(specifier.replace(/\.js$/, '.ts'), context);
		return next(specifier, context);
	}
});

const { GAP, MIN, WANT } = await import('../src/lib/scrollback.ts');

before(startApp);
after(stopApp);

/**
 * The ordinary shapes an entry comes in: a switch with a trailing edge, a
 * bare occur, a block, an occur carrying data for the brace.
 *
 * These are what `WANT` is measured over. A field or a state long enough
 * can make an info line as wide as you like, and a column sized for the
 * longest name anyone might type would be a column nobody has room for —
 * so a long one WRAPS, which in the CLI widget costs nothing (Doc.svelte).
 */
const ORDINARY = [
	'switch mood happy',
	'occur coffee',
	'start work',
	'occur brew bean=ethiopian grind=fine water=94C'
];

/**
 * The scrollback the layout is read off: the ordinary shapes, a switch
 * whose state is far longer than any column, and a `tail`, whose answer is
 * a table the CLI laid out itself and not an action echo.
 */
const LINES = [...ORDINARY, 'switch project datum-web-columns', 'tail -n 3'];

const PHONES = [
	{ width: 390, height: 844 },
	{ width: 412, height: 563 }
];

/** Everything inside an entry that a narrow column could cut. */
const PIECES = '.receipt, .what, .when, .row, .echo, .doc, .docs';

async function seed(app, lines = LINES) {
	for (const line of lines) await app.submit(line);
	await app.idle();
}

async function sized(page, viewport) {
	await page.setViewportSize(viewport);
	// Two frames: the CLI widget's own ResizeObserver fires on the frame after
	// the layout it observed, and the column count is what it carries.
	await page.evaluate(
		() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))
	);
}

/** The columns, the room they have, and anything cut inside one of them. */
const state = (page) =>
	page.evaluate((pieces) => {
		const grid = document.querySelector('.entries');
		const cells = [...document.querySelectorAll('.entry:not(.whole)')];
		const cut = [];
		for (const cell of cells)
			for (const el of cell.querySelectorAll(pieces))
				if (el.scrollWidth > el.clientWidth + 1)
					cut.push(`${el.className.split(' ')[0]} wants ${el.scrollWidth} in ${el.clientWidth}: ${el.textContent.trim().slice(0, 40)}`);
		return {
			columns: Number(grid?.dataset.columns),
			width: grid ? Math.round(grid.getBoundingClientRect().width) : 0,
			cell: cells.length ? Math.round(cells[0].getBoundingClientRect().width) : 0,
			cut
		};
	}, PIECES);

describe('the measurements the column width rests on', () => {
	test('an entry is cut well below the narrowest column it is ever given', async () => {
		await withApp(
			async (app) => {
				await seed(app);
				// A wide box, so that forcing the column down to a given
				// width is the only thing narrowing an entry.
				await sized(app.page, { width: 1600, height: 900 });

				// The narrowest column that still cuts nothing, and the
				// widest that cuts something: narrow it 5px at a time until
				// the entries start losing text. A step of a column at this
				// box's width is 16px, wider than the room being measured.
				let whole = null;
				let cutAt = null;
				for (let width = 200; width >= 60 && cutAt === null; width -= 5) {
					await app.page.evaluate(
						(w) => (document.querySelector('.entries').style.gridTemplateColumns = `repeat(auto-fill, ${w}px)`),
						width
					);
					const { cell, cut } = await state(app.page);
					if (cut.length) cutAt = cell;
					else whole = cell;
				}
				await app.page.evaluate(() =>
					document.querySelector('.entries').style.removeProperty('grid-template-columns')
				);

				assert.ok(cutAt !== null, `nothing was cut down to ${whole}px, so nothing was measured`);
				assert.ok(
					cutAt < MIN,
					`an entry is cut at ${cutAt}px, which MIN (${MIN}) does not clear`
				);
				// Not merely clear of it: a narrower column than `MIN` is
				// never drawn, so what this buys is the room for datum to
				// reword an echo without the floor moving under it.
				assert.ok(
					whole <= MIN,
					`the measurement never reached MIN (${MIN}): the narrowest column tried was ${whole}px`
				);
			},
			{ viewport: PHONES[0], query: 'cli', clock: todayAt(15) }
		);
	});

	test('an ordinary entry’s lines ask for WANT and not much less', async () => {
		await withApp(
			async (app) => {
				await seed(app, ORDINARY);
				await sized(app.page, { width: 1600, height: 900 });
				// One column in a box wider than any of these lines, so none
				// wraps: each line's own text, and the frames and padding
				// either side of it to the column's edges (da-hxjrk).
				const wants = await app.page.evaluate(() => {
					const grid = document.querySelector('.entries');
					grid.style.setProperty('--columns', '1');
					const widths = [...document.querySelectorAll('.entry:not(.whole) .doc')].map((doc) => {
						const cell = doc.closest('.entry').getBoundingClientRect();
						const asks = [...doc.querySelectorAll('.what, .when, .row')].map((line) => {
							const range = document.createRange();
							range.selectNodeContents(line);
							const box = line.getBoundingClientRect();
							return range.getBoundingClientRect().width + (box.left - cell.left) + (cell.right - box.right);
						});
						return Math.ceil(Math.max(...asks));
					});
					grid.style.removeProperty('--columns');
					return widths;
				});

				assert.ok(wants.length >= 4, `only ${wants.length} documents were measured`);
				const widest = Math.max(...wants);
				assert.ok(widest <= WANT, `an ordinary entry's lines want ${widest}px, more than WANT (${WANT})`);
				// And WANT is not merely generous enough: a constant far
				// past what anything asks for is a number nobody measured.
				// 32px is three characters of the monospace these lines are
				// set in, which is as close as a round number gets.
				assert.ok(
					WANT - widest < 32,
					`WANT is ${WANT} and the widest line asks for ${widest}: the number has come loose from the measurement`
				);
			},
			{ viewport: PHONES[0], query: 'cli', clock: todayAt(15) }
		);
	});
});

describe('two entries side by side on a phone', () => {
	for (const viewport of PHONES) {
		test(`${viewport.width}×${viewport.height} draws two columns and cuts nothing`, async () => {
			await withApp(
				async (app) => {
					await seed(app);
					await sized(app.page, viewport);
					const { columns, width, cell, cut } = await state(app.page);

					assert.equal(columns, 2, `a ${viewport.width}px phone drew ${columns} column(s)`);
					// The claim under the claim: the room really is there
					// for two columns of `MIN`, scrollbar and all.
					assert.ok(
						width >= 2 * MIN + GAP,
						`the pane has ${width}px, which is under two columns of ${MIN} and a ${GAP}px gap`
					);
					assert.ok(cell >= MIN, `a column came out ${cell}px, under MIN (${MIN})`);
					assert.deepEqual(cut, [], 'a phone column cut an entry');
					assert.deepEqual(app.errors, []);
				},
				{ viewport, query: 'cli', clock: todayAt(15) }
			);
		});
	}

	test('and really are two abreast: the second entry stands beside the first', async () => {
		await withApp(
			async (app) => {
				await seed(app);
				await sized(app.page, PHONES[0]);
				const [first, second] = await app.page.evaluate(() =>
					[...document.querySelectorAll('.entry:not(.whole)')].slice(0, 2).map((el) => {
						const { top, left } = el.getBoundingClientRect();
						return { top: Math.round(top), left: Math.round(left) };
					})
				);

				assert.equal(second.top, first.top, 'the second entry was drawn under the first');
				assert.ok(second.left > first.left, 'the second entry was not to the right of the first');
			},
			{ viewport: PHONES[0], query: 'cli', clock: todayAt(15) }
		);
	});
});

describe('the single column a narrower box keeps', () => {
	test('is one column, and cuts nothing either', async () => {
		await withApp(
			async (app) => {
				await seed(app);
				await sized(app.page, { width: 320, height: 700 });
				const { columns, width, cut } = await state(app.page);

				assert.ok(
					width < 2 * MIN + GAP,
					`320px gave the pane ${width}px, which is room for two after all`
				);
				assert.equal(columns, 1, `a 320px phone drew ${columns} columns`);
				assert.deepEqual(cut, [], 'the single column cut an entry');
				assert.deepEqual(app.errors, []);
			},
			{ viewport: { width: 320, height: 700 }, query: 'cli', clock: todayAt(15) }
		);
	});
});

describe('what the columns cannot carry', () => {
	test('at 375px a long answer or error wraps, and a table keeps its columns (da_lldual1t)', async () => {
		await withApp(
			async (app) => {
				await app.run(['switch', 'project', 'a-state-far-too-long-for-the-width-of-a-phone', '-y', '-t', '10:00']);
				const held = await app.run(['sync', 'pending-join', '--hold', 't', '--about', JSON.stringify({ chain: 'c0ffee', from: 'your account' })]);
				assert.equal(held.code, 0, held.stderr);
				// The sync leader reads the join as it starts.
				await app.reload();
				/** The last block, against the pane's body, which is what scrolls. */
				const last = async (line) => {
					await app.submit(line);
					await app.idle();
					return app.page.evaluate(() => {
						const pre = [...document.querySelectorAll('.cli pre')].at(-1);
						const body = pre.closest('.body');
						return {
							text: pre.textContent.trim(),
							lines: Math.round(pre.getBoundingClientRect().height / parseFloat(getComputedStyle(pre).lineHeight)),
							over: body.scrollWidth - body.clientWidth
						};
					});
				};
				for (const [line, says] of [['sync', /waiting for its first sync/], [`get ${'nothing-'.repeat(12)}`, /nothing-nothing/]]) {
					const { text, lines, over } = await last(line);
					assert.match(text, says);
					assert.ok(lines > text.split('\n').length, `${line} did not wrap: ${text}`);
					assert.equal(over, 0, `${line} scrolls sideways`);
				}
				const { text, lines, over } = await last('tail -n 5');
				assert.equal(lines, text.split('\n').length, 'a row of the table wrapped');
				assert.ok(over > 0, 'the table does not scroll');
				assert.deepEqual(app.errors, []);
			},
			{ viewport: { width: 375, height: 667 }, query: 'cli', clock: todayAt(15) }
		);
	});

	test('a table takes the whole row, at the width the CLI printed it for', async () => {
		await withApp(
			async (app) => {
				await seed(app);
				await sized(app.page, PHONES[0]);
				const table = await app.page.evaluate(() => {
					const cells = [...document.querySelectorAll('.entry')];
					const whole = cells.filter((el) => el.classList.contains('whole'));
					const grid = document.querySelector('.entries');
					return {
						wholes: whole.length,
						echoes: whole.map((el) => el.querySelector('.echo')?.textContent.trim()),
						width: whole.length ? Math.round(whole[0].getBoundingClientRect().width) : 0,
						grid: Math.round(grid.getBoundingClientRect().width)
					};
				});

				// `tail -n 3` alone: every other line here answers with an
				// action echo, which is what a column carries.
				assert.equal(table.wholes, 1, `${table.wholes} entries took a whole row`);
				assert.equal(table.echoes[0], '❯ tail -n 3');
				assert.equal(table.width, table.grid, 'the table did not get the whole row');
			},
			{ viewport: PHONES[0], query: 'cli', clock: todayAt(15) }
		);
	});
});

// da-amc4h: vividn, 2026-11-04: «on web it currently takes up the full width
// rather than being a stanard command entry frame holder like the CREATE ones
// make». A retime answers with its echo, so it stands in a column.
describe('a retime is a column, as a create is', () => {
	test('its frame measures as the create’s and not the whole row', async () => {
		await withApp(
			async (app) => {
				await seed(app, ['occur coffee', 'retime coffee -t +5']);
				const frames = await app.page.evaluate(() =>
					[...document.querySelectorAll('.entry')].map((el) => ({
						echo: el.querySelector('.echo')?.textContent.trim(),
						whole: el.classList.contains('whole'),
						width: Math.round(el.getBoundingClientRect().width)
					}))
				);
				const [create, retime] = ['❯ occur coffee', '❯ retime coffee -t +5'].map((echo) =>
					frames.find((f) => f.echo === echo)
				);
				assert.ok(create && retime, JSON.stringify(frames));
				assert.equal(retime.whole, false, `the retime took the whole row: ${JSON.stringify(frames)}`);
				assert.equal(retime.width, create.width, JSON.stringify(frames));
				assert.deepEqual(app.errors, []);
			},
			{ viewport: PHONES[0], query: 'cli', clock: todayAt(15) }
		);
	});
});

describe('the frames, once there are columns', () => {
	// EACH COMMAND IS A FRAME (da-hxjrk): the seam between two is their
	// frames' edges with air between them, beside each other or one over the
	// other, and nothing is ruled besides.
	test('every command is its own frame, and no two frames touch', async () => {
		await withApp(
			async (app) => {
				await seed(app);
				await sized(app.page, PHONES[0]);
				const cells = await app.page.evaluate(() =>
					[...document.querySelectorAll('.entry')].map((el) => {
						const frame = el.querySelector('.frame');
						const { top, bottom, left, right } = frame.getBoundingClientRect();
						return {
							top,
							bottom,
							left,
							right,
							framed: parseFloat(getComputedStyle(frame, '::before').borderLeftWidth) >= 1,
							ruled: getComputedStyle(el).borderTopWidth !== '0px'
						};
					})
				);

				assert.ok(cells.length >= 4, `only ${cells.length} entries were drawn`);
				for (const cell of cells) {
					assert.ok(cell.framed, `an entry at y=${cell.top} is not framed`);
					assert.ok(!cell.ruled, `an entry at y=${cell.top} is ruled as well`);
				}
				for (const [i, a] of cells.entries())
					for (const b of cells.slice(i + 1))
						assert.ok(
							a.right < b.left || b.right < a.left || a.bottom < b.top || b.bottom < a.top,
							`two frames touch: ${JSON.stringify([a, b])}`
						);
				// Two entries side by side, which is what the columns are for.
				const rows = new Map();
				for (const cell of cells) rows.set(Math.round(cell.top), (rows.get(Math.round(cell.top)) ?? 0) + 1);
				assert.ok([...rows.values()].some((n) => n > 1), 'no two entries shared a row');
			},
			{ viewport: PHONES[0], query: 'cli', clock: todayAt(15) }
		);
	});
});

// THE HISTORY'S FRAME IS ITS LEFT EDGE (da_g8rznrjy). vividn, 2026-12-21:
// «just have the left edge and the left curves leading from the command to
// the time. Right now for commands that have long width they break out of
// their boxes». So an answer wider than the pane has no right edge to cross.
test('a command wider than the pane has a left edge and no right one', async () => {
	await withApp(
		async (app) => {
			await seed(app, [`switch mood ${'w'.repeat(90)}`, 'tail mood']);
			await sized(app.page, PHONES[0]);
			const frames = await app.page.evaluate(() =>
				[...document.querySelectorAll('.entry .frame')].map((frame) => {
					const own = getComputedStyle(frame);
					const edge = getComputedStyle(frame, '::before');
					const box = frame.getBoundingClientRect();
					return {
						wide: frame.scrollWidth > frame.closest('.entries').clientWidth,
						right: [own.borderRightWidth, own.borderTopWidth, own.borderBottomWidth, edge.borderRightWidth],
						left: parseFloat(edge.borderLeftWidth),
						reach: parseFloat(edge.width) / box.width
					};
				})
			);
			assert.ok(frames.some((f) => f.wide), `no answer was wider than the pane: ${JSON.stringify(frames)}`);
			for (const f of frames) {
				assert.deepEqual(f.right, ['0px', '0px', '0px', '0px'], JSON.stringify(f));
				assert.ok(f.left >= 1, `no left edge: ${JSON.stringify(f)}`);
				assert.ok(f.reach < 0.25, `the edge reaches across the frame: ${JSON.stringify(f)}`);
			}
		},
		{ viewport: PHONES[0], query: 'cli', clock: todayAt(15) }
	);
});
