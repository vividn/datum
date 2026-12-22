// One `<AnsiText>` for every span on screen (da-mv90).
//
// `#lib/ansi.ts` turns the CLI's escapes into spans, and the markup that
// PAINTS them used to be written out three times — `CliOutput` once,
// `TailTable` twice. The copies had already drifted: the tail's header cell
// set neither underline nor italic, its body cell no italic, so the same
// escape said different things in the CLI widget and in the table. One component
// now holds the union.
//
// What is asserted is what a reader would see, on both surfaces at once:
// the text a cell carries is the CLI's own cell with nothing added — no
// space between the spans, none before or after them, which is the way a
// shared component goes wrong — and the colour and weight a run is painted
// is the same number in the CLI widget's block as in the tail's table. The
// cross-surface comparison is the point: a component that lost an attribute
// would lose it in one place and the two would stop agreeing.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { seedLines, sharedApp, startApp, stopApp, todayAt } from './support/app.mjs';
import { stripAnsi } from './support/tail.mjs';
import { unfold } from './support/bar.mjs';

before(startApp);
after(stopApp);

const OK = 0;

/** Every painted run in the tail pane's table, by column, with its cell. */
const tailSpans = (page) =>
	page.evaluate(() => {
		const read = (el) => ({
			text: el.textContent,
			// LEAF spans only. The state cell's two edges are `.edge`
			// wrappers around AnsiText spans (da-fknn8), so a plain
			// descendant walk would read their text twice — once for the
			// wrapper, once for the run inside it.
			spans: [...el.querySelectorAll('span')].filter((s) => !s.querySelector('span')).map((s) => {
				const style = getComputedStyle(s);
				return {
					text: s.textContent,
					color: style.color,
					background: style.backgroundColor,
					weight: style.fontWeight,
					decoration: style.textDecorationLine
				};
			})
		});
		const pane = document.querySelector('section.pane[data-title="tail"]');
		return {
			headers: [...pane.querySelectorAll('thead th')].map((th) => ({ key: th.dataset.key, ...read(th) })),
			rows: [...pane.querySelectorAll('tbody tr')].map((tr) =>
				[...tr.querySelectorAll('td')].map((td) => ({ key: td.dataset.key, ...read(td) }))
			)
		};
	});

/** The CLI widget's newest output block: its text, and every run in it. */
const replSpans = (page) =>
	page.evaluate(() => {
		const pre = [...document.querySelectorAll('.cli pre')].at(-1);
		return {
			text: pre.textContent,
			spans: [...pre.querySelectorAll('span')].map((s) => {
				const style = getComputedStyle(s);
				return {
					text: s.textContent,
					color: style.color,
					background: style.backgroundColor,
					weight: style.fontWeight,
					decoration: style.textDecorationLine
				};
			})
		};
	});

/** The backgrounds a set of runs paints, in order, transparent dropped. */
const painted = (spans) => spans.map((s) => s.background).filter((c) => c !== 'rgba(0, 0, 0, 0)');

/**
 * Three entries and a `tail` typed at the prompt, with the pane showing the
 * same rows: one row set, two surfaces, both on screen at once.
 *
 * Chosen so the listing carries every attribute datum actually writes.
 * The last entry is half an hour ahead, and a stamp in the future is the
 * one thing datum underlines (`render/action.rs`) — the attribute the
 * tail's header copy of the loop had already lost. It is also `mood happy`
 * a second time, a state repeat, whose lead slot is the bold `!` marker
 * (da-qfv0) — the only bold the CLI writes. Nothing datum prints is italic
 * or SGR-dim, so those two live in the component unexercised. (The tail
 * PANE draws that lead slot from the CLI's own painted bytes — da-fknn8 —
 * so the bold escape is exercised on both surfaces exactly as before.)
 */
/**
 * Mid-afternoon: 07:00 and 08:00 are behind the app's clock and only the
 * `+30` below is ahead of it. Unpinned, before 08:00 local all three
 * stamps are in the future and all three are underlined — the surfaces
 * agree with each other and the test still passes, having quietly stopped
 * being about the one underline it names (da-ldct).
 */
const AFTERNOON = todayAt(15);

// ONE APP for the file (da-6b3dj, sharedApp in support/app.mjs): `solo`
// empties the database, so each test seeds its three entries afresh, and
// the CLI widget is read from its newest block.
const shared = sharedApp({ clock: AFTERNOON });

async function twoSurfaces(app) {
	// The last write typed: a write refreshes the tail pane, a read does not (da-fprk0).
	await seedLines(app, ['occur coffee -t 0700', 'switch mood happy -t 0800', 'switch mood happy -t +30']);
	const listed = await app.run(['tail']);
	assert.equal(listed.code, OK, listed.stderr);
	await app.submit('tail');
	await app.idle();
	return {
		listed,
		tail: await tailSpans(app.page),
		repl: await replSpans(app.page),
		cli: await app.tailRows()
	};
}

describe('the spans one component paints', () => {
	test("carry the CLI's own cell text, and not one space more", async () => {
		await shared.solo(async (app) => {
			const { tail, cli } = await twoSurfaces(app);
			const column = (key) => cli.columns.find((c) => c.key === key);

			assert.ok(tail.rows.length > 0, 'the tail pane is showing no rows');
			for (const cell of [...tail.headers, ...tail.rows.flat()]) {
				// The spans and nothing else: a newline left between them in
				// the markup would arrive as a space in the DOM, and the
				// tail's columns and the CLI widget's output are monospace.
				assert.equal(
					cell.text,
					cell.spans.map((s) => s.text).join(''),
					`the ${cell.key} cell carries text outside its spans: ${JSON.stringify(cell.text)}`
				);
			}

			// And the text itself is the CLI's, stripped of its escapes. A
			// bare `trim()` would be the wrong test: the state chip's cell
			// really is ` happy ` — the LEAD and TRAIL slots are painted
			// spaces, the chip's own padding. So the claim is exactly
			// "the cell's whitespace is datum's whitespace", measured
			// against what datum said and not against a rule written here.
			assert.deepEqual(
				tail.headers.map((th) => th.text),
				tail.headers.map((th) => stripAnsi(column(th.key).header))
			);
			// The pane shows the rows its box holds — the newest page of the
			// listing — so the cells it is held to are the listing's last N.
			//
			// EVERY column, `state` included. da-fknn8 splits the state
			// cell into the CLI's own three painted parts —
			// `previous_state_cell`, `state_body`, `following_state_cell` —
			// so the page can hang a hover on the edges and let them be
			// selected. Those parts CONCATENATE to the cell the CLI printed
			// (asserted in `render::tail_rows::tests`), so the claim here is
			// unchanged and unweakened: the text a cell carries is datum's
			// own, whitespace and all. vividn: "really mirror the CLI here".
			const offset = cli.rows.length - tail.rows.length;
			for (const [i, row] of tail.rows.entries()) {
				assert.deepEqual(
					row.map((td) => td.text),
					row.map((td) => stripAnsi(column(td.key).cells[offset + i]))
				);
			}
		});
	});

	test("are the CLI widget's block, character for character", async () => {
		await shared.solo(async (app) => {
			const { repl, listed } = await twoSurfaces(app);
			assert.equal(repl.text, repl.spans.map((s) => s.text).join(''));
			assert.equal(repl.text, stripAnsi(listed.stdout));
		});
	});

	test('paint one escape the same colour on both surfaces', async () => {
		await shared.solo(async (app) => {
			const { tail, repl } = await twoSurfaces(app);
			const badges = painted(repl.spans);
			assert.ok(badges.length > 0, 'the CLI widget painted no background at all');

			// Every background the tail pane paints is one the CLI widget painted
			// for the same listing: the field badge, the state chip's three
			// slots. Not "some colour" — the set, so a component that
			// dropped `style:background` on one surface fails here.
			const cells = [...tail.headers, ...tail.rows.flat()];
			const shown = new Set(cells.flatMap((cell) => painted(cell.spans)));
			assert.ok(shown.size > 0, 'the tail pane painted no background at all');
			for (const colour of shown) {
				assert.ok(badges.includes(colour), `the tail pane paints ${colour}, the CLI widget does not`);
			}
		});
	});

	test('paint bold and underline, on both surfaces, for the escapes datum writes', async () => {
		await shared.solo(async (app) => {
			const { tail, repl } = await twoSurfaces(app);
			const bold = (spans) => spans.filter((s) => Number(s.weight) >= 700 && s.text.trim());
			const under = (spans) => spans.filter((s) => s.decoration.includes('underline') && s.text.trim());

			// `\x1b[1m` — the `!` a repeated state is marked with.
			const cells = tail.rows.flat();
			assert.deepEqual(
				bold(repl.spans).map((s) => s.text.trim()),
				['!'],
				'the CLI widget did not paint the repeat marker bold'
			);
			assert.deepEqual(
				bold(cells.flatMap((c) => c.spans)).map((s) => s.text.trim()),
				['!'],
				'the tail pane did not paint the repeat marker bold'
			);

			// `\x1b[4m` — a stamp in the future, which the second entry is.
			// The tail's header copy of this loop never set it; the shared
			// component does, so the surfaces agree.
			const ahead = under(repl.spans).map((s) => s.text.trim());
			assert.ok(ahead.length > 0, 'the CLI widget did not underline the stamp in the future');
			assert.deepEqual(
				under(cells.flatMap((c) => c.spans)).map((s) => s.text.trim()),
				ahead,
				'the tail pane underlines a different set of stamps than the CLI widget'
			);
		});
	});

	// da-2rgwy, vividn: «for particularly dark moment fields or anything else
	// that is rendered as fg colored text on no background, let's bump up the
	// brightness so that it is still readable. The moment dot itself can still
	// be rendered in the field's actual color». A moment's state is its dot and
	// then its name, both in the state's colour and on no ground of their own.
	test("lift a dark colour's text until it reads on the ground, and leave its dot and a colour that reads", async () => {
		await shared.solo(async (app) => {
			await seedLines(app, [
				'setup ink --kind moment --states lo --state-color lo=#202020 --color #202020',
				'setup tea --kind moment --states hot --state-color hot=#f08c00 --color #f08c00',
				'switch ink lo --moment -t 0700',
				'switch tea hot --moment -t 0800'
			]);
			await app.submit('tail');
			await app.idle();
			const ground = await app.page.evaluate(() => {
				const probe = document.body.appendChild(document.createElement('i'));
				probe.style.background = 'var(--ground)';
				const color = getComputedStyle(probe).backgroundColor;
				probe.remove();
				return color;
			});
			const tail = (await tailSpans(app.page)).rows.flat().flatMap((cell) => cell.spans);
			const repl = (await replSpans(app.page)).spans;
			for (const [surface, spans] of [['tail pane', tail], ['CLI widget', repl]]) {
				const at = (text) => {
					const i = spans.findIndex((s) => s.text === text);
					assert.ok(i > 0, `the ${surface} drew no ${text}`);
					return [spans[i - 1], spans[i]];
				};
				const [inkDot, lo] = at('lo');
				assert.equal(inkDot.text, '●');
				assert.equal(inkDot.color, 'rgb(32, 32, 32)', `the ${surface} lifted the dot, not only the text`);
				assert.ok(
					contrast(lo.color, ground) >= 4.5,
					`the ${surface} paints lo ${lo.color} on ${ground}, ${contrast(lo.color, ground).toFixed(2)}:1`
				);
				const [teaDot, hot] = at('hot');
				assert.deepEqual([teaDot.color, hot.color], ['rgb(240, 140, 0)', 'rgb(240, 140, 0)'], `the ${surface} moved a colour that reads`);
			}
		});
	});

	// da-1a50i: the echo's frame (Doc.svelte's info line) paints through the
	// same `textColor`, so it lifts as the tail does, and the two cannot part.
	test("lift a dark colour's text in the echo's frame, the bar's and the CLI widget's, and leave its dot", async () => {
		await shared.solo(async (app) => {
			await seedLines(app, ['setup ink --kind moment --states lo --state-color lo=#202020 --color #202020']);
			// `●-5` too: the state's own `-` is its text, not the dot's, and lifts with it.
			for (const state of ['lo', '-5']) {
				await seedLines(app, [`setup ink --state-color=${state}=#202020`, `switch ink ${state} --moment -t 0700`]);
				await echoLifts(app, state);
			}
		});
	});
});

/**
 * The echo of `switch ink <state>` in the bar and the CLI widget: its dot the field's colour, its state lifted
 * to read on the ground under its own frame, which in the bar's output strip is lighter than a pane's (da-3m19p).
 */
async function echoLifts(app, state) {
	// The bar's frame is in its output, which every load starts closed (da_u6ng35af).
	await unfold(app.page);
	const frames = await app.page.evaluate(() => {
		const read = (doc) => {
			const probe = doc?.appendChild(document.createElement('i'));
			if (probe) probe.style.background = 'var(--ground)';
			const ground = probe && getComputedStyle(probe).backgroundColor;
			probe?.remove();
			const spans = [...(doc?.querySelectorAll('.info span') ?? [])]
				.filter((s) => !s.querySelector('span'))
				.map((s) => ({ text: s.textContent, color: getComputedStyle(s).color }));
			return { ground, spans };
		};
		return {
			bar: read(document.querySelector('.prompt-bar .group:first-child .doc')),
			'CLI widget': read([...document.querySelectorAll('.cli .doc')].at(-1))
		};
	});
	for (const [surface, { ground, spans }] of Object.entries(frames)) {
		const at = spans.findIndex((s) => s.text === '●');
		assert.ok(at >= 0, `the ${surface}'s frame paints no dot of its own: ${JSON.stringify(spans)}`);
		const [dot, name] = spans.slice(at, at + 2);
		assert.equal(name?.text, state, `the ${surface}'s frame splits ${state} from its dot wrongly: ${JSON.stringify(spans)}`);
		assert.equal(dot.color, 'rgb(32, 32, 32)', `the ${surface}'s frame lifted the dot, not only the text`);
		assert.ok(
			contrast(name.color, ground) >= 4.5,
			`the ${surface}'s frame paints ${state} ${name.color} on ${ground}, ${contrast(name.color, ground).toFixed(2)}:1`
		);
	}
}

/** WCAG's contrast ratio of two computed colours, `rgb(r, g, b)` or a `color-mix`'s `color(srgb r g b)`. */
function contrast(a, b) {
	const luminance = (color) => {
		const scale = color.startsWith('color(') ? 1 : 255;
		const [r, g, b] = color.match(/[\d.]+/g).slice(0, 3).map((v) => ((v /= scale) <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
		return 0.2126 * r + 0.7152 * g + 0.0722 * b;
	};
	const [x, y] = [luminance(a), luminance(b)].sort((m, n) => n - m);
	return (x + 0.05) / (y + 0.05);
}
