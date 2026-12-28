// EACH COMMAND IS A ROW, AND ITS OWN ENTRIES STAND SIDE BY SIDE IN IT
// (da-5iyo, da_oiyj7dr9).
//
// vividn, 2026-12-28: «if a command generates multiple entires, then those
// entries can be side by side. Individual commands should always be on a new
// line though».
//
// How many abreast rests on two measured numbers (`#lib/scrollback.ts`), and
// this file TAKES BOTH AGAIN against the built app: `MIN` is above the width
// an entry starts being cut at, and `WANT` at or above what its lines ask for.
//
// `query: 'cli'` throughout: the one-pane layout is the CLI at the width
// of the screen.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { MIN, WANT } from '../src/lib/scrollback.ts';
import { startApp, stopApp, withApp, todayAt } from './support/app.mjs';

before(startApp);
after(stopApp);

/** The ordinary shapes an entry comes in, which `WANT` is measured over: a longer field or state wraps. */
const ORDINARY = [
	'switch mood happy',
	'occur coffee',
	'start work , occur tea',
	'occur brew bean=ethiopian grind=fine water=94C'
];

/** And a retime (da-amc4h), a state longer than any column, and a `tail`, whose answer is a table. */
const LINES = [...ORDINARY, 'retime coffee -t +5', 'switch project datum-web-columns , occur water', 'tail -n 3'];

const PHONES = [
	{ width: 390, height: 844 },
	{ width: 412, height: 563 }
];

/** Everything inside an entry that a narrow box could cut. */
const PIECES = '.receipt, .what, .when, .row, .echo, .doc, .docs';

async function seed(app, lines = LINES) {
	for (const line of lines) await app.submit(line);
	await app.idle();
}

async function sized(page, viewport) {
	await page.setViewportSize(viewport);
	// Two frames: the CLI widget's own ResizeObserver fires on the frame after
	// the layout it observed.
	await page.evaluate(
		() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))
	);
}

/** What is cut inside the entries. */
const cutIn = (page) =>
	page.evaluate(
		(pieces) =>
			[...document.querySelectorAll('.cli .entry')]
				// Not a table's: it keeps its columns and scrolls (below).
				.filter((el) => !el.querySelector('pre'))
				.flatMap((el) => [...el.querySelectorAll(pieces)])
				.filter((el) => el.scrollWidth > el.clientWidth + 1)
				.map((el) => `${el.className} wants ${el.scrollWidth} in ${el.clientWidth}: ${el.textContent.trim()}`),
		PIECES
	);

describe('the measurements the column width rests on', () => {
	test('an entry is cut below the narrowest column it is ever given', async () => {
		await withApp(
			async (app) => {
				await seed(app);
				await sized(app.page, { width: 1600, height: 900 });
				let cutAt = null;
				for (let width = 200; width >= 60 && cutAt === null; width -= 5) {
					await app.page.evaluate((w) => {
						for (const docs of document.querySelectorAll('.cli .docs')) docs.style.gridTemplateColumns = `repeat(auto-fill, ${w}px)`;
					}, width);
					if ((await cutIn(app.page)).length) cutAt = width;
				}
				assert.ok(cutAt !== null, 'nothing was cut, so nothing was measured');
				assert.ok(cutAt < MIN, `an entry is cut at ${cutAt}px, which MIN (${MIN}) does not clear`);
			},
			{ viewport: PHONES[0], query: 'cli', clock: todayAt(15) }
		);
	});

	test('an ordinary entry’s lines ask for WANT and not much less', async () => {
		await withApp(
			async (app) => {
				await seed(app, ORDINARY);
				await sized(app.page, { width: 1600, height: 900 });
				// Wide enough that none wraps: each line's own text, and the
				// frame and padding either side of it.
				const wants = await app.page.evaluate(() =>
					[...document.querySelectorAll('.cli .doc')].map((doc) => {
						const frame = doc.getBoundingClientRect();
						const asks = [...doc.querySelectorAll('.what, .when, .row')].map((line) => {
							const range = document.createRange();
							range.selectNodeContents(line);
							const box = line.getBoundingClientRect();
							return range.getBoundingClientRect().width + (box.left - frame.left) + (frame.right - box.right);
						});
						return Math.ceil(Math.max(...asks));
					})
				);
				assert.equal(wants.length, 5);
				const widest = Math.max(...wants);
				assert.ok(widest <= WANT, `an ordinary entry's lines want ${widest}px, more than WANT (${WANT})`);
				// 32px is three characters of the monospace these lines are set in.
				assert.ok(WANT - widest < 32, `WANT is ${WANT} and the widest line asks for ${widest}: the number has come loose from the measurement`);
			},
			{ viewport: PHONES[0], query: 'cli', clock: todayAt(15) }
		);
	});
});

for (const [viewport, abreast] of [[{ width: 320, height: 700 }, false], ...PHONES.map((p) => [p, true]), [{ width: 1280, height: 800 }, true]]) {
	test(`${viewport.width}×${viewport.height}: every command a full row, its two entries ${abreast ? 'side by side' : 'one under the other'}, nothing cut`, async () => {
		await withApp(
			async (app) => {
				await seed(app);
				await sized(app.page, viewport);
				const { row, cells } = await app.page.evaluate(() => {
					const box = (el) => {
						const { top, bottom, left, right } = el.getBoundingClientRect();
						return { top, bottom, left, right };
					};
					return {
						row: box(document.querySelector('.cli .entries')),
						cells: [...document.querySelectorAll('.cli .entry')].map((el) => ({
							...box(el),
							echo: el.querySelector('.echo').textContent.trim(),
							docs: [...el.querySelectorAll('.doc')].map(box)
						}))
					};
				});

				assert.deepEqual(cells.map((c) => c.echo), LINES.map((line) => `❯ ${line}`));
				for (const [i, cell] of cells.entries()) {
					assert.deepEqual([cell.left, cell.right], [row.left, row.right], `${cell.echo} is not the full width`);
					if (i) assert.ok(cell.top >= cells[i - 1].bottom, `${cell.echo} is not below the one before`);
					for (const doc of cell.docs) assert.ok(doc.right <= cell.right + 0.5, `${cell.echo}: an entry runs past the row, ${JSON.stringify(doc)}`);
				}
				const pairs = cells.filter((c) => c.docs.length === 2);
				assert.equal(pairs.length, 2);
				for (const { echo, docs: [a, b] } of pairs)
					if (abreast) assert.ok(a.top === b.top && b.left > a.right, `${echo}: not side by side, ${JSON.stringify([a, b])}`);
					else assert.ok(a.left === b.left && b.top > a.bottom, `${echo}: not one under the other, ${JSON.stringify([a, b])}`);
				assert.deepEqual(await cutIn(app.page), [], 'an entry was cut');
				assert.deepEqual(app.errors, []);
			},
			{ viewport, query: 'cli', clock: todayAt(15) }
		);
	});
}

describe('an answer wider than the pane', () => {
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
});

describe('the frames', () => {
	// EACH COMMAND IS A FRAME (da-hxjrk): the seam between two is their
	// frames' edges with air between them, and nothing is ruled besides.
	test('every command is its own frame, and no two frames touch', async () => {
		await withApp(
			async (app) => {
				await seed(app);
				await sized(app.page, PHONES[0]);
				const cells = await app.page.evaluate(() =>
					[...document.querySelectorAll('.entry')].map((el) => {
						const frame = el.querySelector('.frame');
						const { top, bottom } = frame.getBoundingClientRect();
						return {
							top,
							bottom,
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
				for (const [i, cell] of cells.slice(1).entries())
					assert.ok(cells[i].bottom < cell.top, `two frames touch: ${JSON.stringify([cells[i], cell])}`);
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
