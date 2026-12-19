// Whether a pane fits what it is showing, or grows a scrollbar over it.
//
// A pane scrolls when its content is bigger than its box, and that is
// right when the content is a day's worth of lines and wrong when the
// content is one picture. Two things in the app were the second kind
// (da-45wt):
//
//   nowview authored a 520x276 canvas. `max-width: 100%` fitted the WIDTH
//   to the pane and `height: auto` then put the height wherever the
//   aspect ratio put it — 209px into a 273px box at 1280, which is why it
//   "always read correctly", and 183px into a 94px box on a phone, which
//   is a vertical scrollbar over a picture that could simply have been
//   drawn shorter.
//
//   Every CLI text block carried `min-width: 80ch` = 674px, so the tail
//   pane and the CLI widget scrolled SIDEWAYS at every viewport — 1280 included
//   — past blank space, because their lines are nothing like 80 columns
//   long.
//
// So the assertions split by what the content IS, not by which pane holds
// it. A drawn view is a picture and may be drawn at any size: it must fit
// both ways, always. A text block is as tall as its line count and as
// wide as its longest line, so its height is content — scrollback grows
// downward, that is what scrollback is — but its WIDTH must not exceed
// the pane over text that isn't there.
//
// The drawings are inline `<svg class="svg">` (da-s5da); their markup is
// read off the element, their authored width off its `width` attribute.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { devices } from 'playwright';
import { sharedApp, startApp, stopApp, todayAt, seedLines } from './support/app.mjs';

before(startApp);
after(stopApp);

/**
 * The three screens. 1280x900 is the control — it is the size the app was
 * built on, so anything failing there was failing in front of everyone.
 * 900x600 is a narrowed desktop, still above the 720px phone breakpoint.
 * The phone is Playwright's own iPhone 14 profile, taken whole.
 */
const SCREENS = [
	{ name: '1280x900', viewport: { width: 1280, height: 900 } },
	{ name: '900x600', viewport: { width: 900, height: 600 } },
	{ name: 'an iPhone 14', device: devices['iPhone 14'] }
];

/** The two panes whose content is a drawing datum can author at any size. */
const DRAWN = ['dayview', 'nowview'];

/**
 * Mid-afternoon, so the day below is behind the app's clock at any hour
 * the suite is run: an unpinned app before 10:00 reads `-t 0930` as this
 * evening and nowview draws no current state at all (da-ldct).
 */
const AFTERNOON = todayAt(15);

// ONE APP per screen of SCREENS (da-6b3dj, sharedApp in support/app.mjs):
// the database is emptied and `main` put back between tests, so each logs
// its day onto a fresh one.
const shared = Object.fromEntries(
	SCREENS.map(({ name, viewport, device }) => [name, sharedApp({ viewport, device, clock: AFTERNOON })])
);

/**
 * And ONE APP per width the tail and the shell are held to (da-3b8vn),
 * 1280's being the first screen's. Per WIDTH, not one app resized to each:
 * `main` is the phone tree or the desktop tree by the width it FIRST LOADED
 * at (#lib/layout/defaults.ts), so a desktop narrowed to 360px is a desktop
 * tree at 360px — not what a phone opens. The tail's taller screen is the
 * same width, and so the same tree, resized in height alone.
 */
const WIDE = Object.fromEntries(
	[360, 390, 768].map((width) => [width, sharedApp({ viewport: { width, height: 900 }, clock: AFTERNOON })])
);
WIDE[1280] = shared['1280x900'];

/** Two animation frames, then no command in flight: a pane's box after a resize is a frame late (`atEachScreen`). */
async function resize(app, viewport) {
	await app.page.setViewportSize(viewport);
	await app.page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
	await app.idle();
}

/** Enough of a day that every pane has something in it. */
const A_DAY = [
	'occur coffee -t 0700',
	'start work -t 0800',
	'switch mood good -t 0930',
	'switch posture standing -t 1100',
	'stop work -t 1200'
];

/**
 * Log the day and wait for the panes to catch up: the harness's `seed`.
 *
 * The LAST line goes through the CLI widget, not through `run`: the panes
 * re-run their command on the frame's epoch, and the harness's `run` is
 * the quiet door (da-6918) — it stores the row and the panes never hear
 * about it. A test on the seam alone would measure four panes still
 * showing the empty day they mounted with, which is the one arrangement
 * where nothing overflows. One bump is enough for all five, though, and
 * that is what `seedLines` is (da-x6ea).
 *
 * And then the wait, because `submit` returns on the CLI widget's own echo: the
 * pane commands it set off are still in flight, so a measurement taken
 * straight after it can be of the pane as it was an entry ago. That is
 * not hypothetical — it read a `work: true` on a `work` this day had
 * already stopped. Settled used to mean two identical reads 200ms apart,
 * which held while the frame ran three commands per entry and stopped
 * holding once the day strip drew a band per day its box holds
 * (da-zb0d): the runs queue behind one database lock, and a pane can sit
 * unchanged for longer than that while its turn comes. `idle` counts the
 * runs themselves.
 */
const logADay = (app) => seedLines(app, A_DAY);

/**
 * Bring a pane to the front, where it is a tab.
 *
 * The phone's default layout (#lib/layout/defaults.ts) puts nowview
 * behind tail as two tabs of one pane, so a phone measures nowview by
 * showing it first. On a desktop there is no such tab and this is a
 * no-op. A pane's title is its `data-title` (the h2 with one tab, the
 * active tab's label with more) — which is what the readers below use.
 */
async function show(app, title) {
	const tab = app.page.locator('[role="tab"]', { hasText: title });
	if ((await tab.count()) === 0) return;
	// A tap on the open tab renames it (da_vmp1152r).
	if ((await tab.getAttribute('aria-selected')) !== 'true') await tab.click();
	await app.page.locator(`section.pane[data-title="${title}"] svg.svg`).waitFor();
}

/** Every pane's box against what is inside it, by title. */
function boxes({ page }) {
	return page.evaluate(() =>
		Object.fromEntries(
			[...document.querySelectorAll('section.pane')].map((pane) => {
				const body = pane.querySelector('.body:not(.behind .body)');
				return [
					pane.dataset.title,
					{
						scrollWidth: body.scrollWidth,
						clientWidth: body.clientWidth,
						scrollHeight: body.scrollHeight,
						clientHeight: body.clientHeight,
						// How far the CLI text the pane holds reaches into the scroll
						// box: each `pre` is as wide as its longest line and no wider
						// (CliOutput.svelte), measured from the box's scroll origin, plus
						// the box's own end padding, which the scrollable overflow
						// includes. This is how far the pane may legitimately scroll.
						textExtent: (() => {
							const origin = body.getBoundingClientRect().left - body.scrollLeft;
							const pad = parseFloat(getComputedStyle(body).paddingRight) || 0;
							const reach = [...body.querySelectorAll('pre')].map(
								(pre) => pre.getBoundingClientRect().left - origin + pre.scrollWidth
							);
							return Math.max(0, ...reach) + pad;
						})()
					}
				];
			})
		)
	);
}

/** What a pane's drawing says, off the `src`, by SVG class. */
async function drawn(app, title) {
	const svg = await app.paneSvg(title);
	const texts = (cls) =>
		[...svg.matchAll(new RegExp(`<text class="${cls}"[^>]*>([^<]*)<`, 'g'))].map((m) => m[1]);
	return {
		// Which field is in which state now, since da-nk84: not a labelled
		// panel row but the chunk each lane carries past the now-line, read
		// as `field → fill`.
		// To the next lane: a picture drawn ahead nests the lane's marks a
		// group deeper, with the chunk after them (da-hklaz).
		states: [...svg.matchAll(/<g class="field" data-field="([^"]*)">((?:(?!<g class="field").)*)/g)]
			.map(([, field, group]) => [
				field,
				/<rect class="now-chunk[^"]*"[^>]*fill="([^"]*)"/.exec(group)?.[1]
			])
			.filter(([, fill]) => fill !== undefined)
			.map(([field, fill]) => `${field}=${fill}`),
		ticks: texts('tick-label'),
		now: texts('now-label'),
		fonts: [...svg.matchAll(/font-size="([\d.]+)"/g)].map((m) => Number(m[1]))
	};
}

describe('a pane', () => {
	/** What nowview drew on each screen, recorded by that screen's test for `says the same thing`. */
	const drew = {};

	// ONE day logged per screen and every claim about it asked of that day,
	// a subtest each (da-3b8vn): the three used to log the same day three
	// times over, and a day is a whole frame redrawn. `never scrolls
	// sideways` goes first, because it measures the CLI widget too and wants a
	// scrollback of this day's commands alone — and this is the first test
	// on its screen's app.
	for (const { name } of SCREENS) {
		test(`with a day logged on ${name}`, async (t) => {
			await shared[name].solo(async (app) => {
				await logADay(app);

				await t.test(`never scrolls sideways over text it hasn't got on ${name}`, async () => {
					for (const [title, box] of Object.entries(await boxes(app))) {
						// Text the pane HAS may run wider than a phone — the CLI's
						// `CREATE <hid> <slug>` line does — and then the pane scrolls
						// to it, by design (CliOutput.svelte: no reflow). What it must
						// never do is scroll over blank space past its longest line.
						assert.ok(
							box.scrollWidth <= Math.max(box.clientWidth, box.textExtent),
							`${title} on ${name} scrolls sideways over text it hasn't got: ${box.scrollWidth} of content in ${box.clientWidth}, text reaches ${box.textExtent}`
						);
					}
				});

				await t.test(`shows its drawn views whole on ${name}`, async () => {
					for (const title of DRAWN) {
						await show(app, title);
						const seen = await boxes(app);
						const box = seen[title];
						const said = `${title} on ${name}: ${box.scrollWidth}x${box.scrollHeight} of content in ${box.clientWidth}x${box.clientHeight}`;
						assert.ok(box.scrollHeight <= box.clientHeight, `scrolls down — ${said}`);
						assert.ok(box.scrollWidth <= box.clientWidth, `scrolls sideways — ${said}`);
					}
				});

				// Fitting a picture to a pane by SCALING it is the other way to
				// stop the scrollbar, and it is the one da-m0cj already rejected:
				// the drawing shrinks and every glyph in it shrinks too. So the
				// canvas the command authored has to be the canvas on screen, to
				// the pixel, at every width — which is only true if the pane
				// ASKED for that size rather than squeezing what came back.
				await t.test(`draws its views at 1:1, never scaled, on ${name}`, async () => {
					await show(app, 'nowview');
					const sizes = await app.page.evaluate(() =>
						Object.fromEntries(
							[...document.querySelectorAll('section.pane')]
								.filter((p) => p.querySelector('svg.svg'))
								.map((p) => {
									const img = p.querySelector('svg.svg');
									return [
										p.dataset.title,
										{ natural: img.width.baseVal.value, shown: img.getBoundingClientRect().width }
									];
								})
						)
					);
					for (const title of DRAWN) {
						const { natural, shown } = sizes[title];
						assert.ok(
							Math.abs(shown - natural) <= 1,
							`${title} on ${name} authored ${natural}px and is shown at ${shown.toFixed(1)}px — ×${(shown / natural).toFixed(3)}`
						);
					}
				});

				await show(app, 'nowview');
				drew[name] = await drawn(app, 'nowview');
			});
		});
	}

	// Fitting the picture to the pane by blanking it would satisfy every
	// assertion above. The current state is what nowview is FOR — which
	// field is in which state right now — so it has to carry the same
	// chunks past the now-line on a phone that it carries on a desktop,
	// plus its clock and an axis to read the bands against.
	//
	// The axis is counted, not compared: how many ticks fit is a function
	// of the plot's width, and `nowview_axis_ticks` gets to answer that
	// for the width it was actually given. Asking for the same tick count
	// at 266px as at 393px would be asking for the picture NOT to have
	// been drawn at the size it is shown at, which is the fix.
	test('says the same thing however narrow it gets', async () => {
		let wide;
		for (const { name } of SCREENS) {
			// What the screen's own test above recorded — or, where a name
			// pattern ran this test without it, a day logged here for it.
			const shown =
				drew[name] ??
				(await shared[name].solo(async (app) => {
					await logADay(app);
					await show(app, 'nowview');
					return drawn(app, 'nowview');
				}));
			assert.ok(shown.ticks.length >= 1, `nowview on ${name} drew no axis`);
			// The web asks for the small «now» in place of the clock
			// (da-9g3bf): one on every screen, however narrow.
			assert.equal(shown.now.length, 1, `nowview on ${name} drew no «now»`);
			if (wide === undefined) {
				wide = shown;
				assert.ok(wide.states.length > 0, 'nowview drew no current state even at 1280');
			} else {
				assert.deepEqual(
					shown.states,
					wide.states,
					`nowview on ${name} lost a current state: ${JSON.stringify(shown.states)}`
				);
			}
			// What is left to read once the panel is gone is the
			// axis and the «now», and both have to stay legible in a
			// cramped band: a pane 78px tall gets the picture drawn
			// small rather than half of it drawn big behind a
			// scrollbar. Asserted so a change that draws text
			// smaller than datum ever does has to say so out loud.
			assert.ok(
				Math.min(...shown.fonts) >= 6,
				`nowview on ${name} drew ${Math.min(...shown.fonts)}px text`
			);
		}
	});

	// The CLI widget's prompt line grew two things at once (da-9ozz): a live
	// clock to the left of the caret, and a scrollback that survives a
	// reload. Either could take the input's width on a phone — the clock
	// by sitting beside it, the scrollback by being wide enough to widen
	// the page under it. A command line you cannot see what you typed in
	// is not a command line, so the clock drops its seconds down here and
	// the input keeps the room. That prompt is the bottom bar's now
	// (da-rfs9), sharing its row with the brand and the receipt — and the
	// input WIDGET (da-3zon) draws the very same line in a pane, so it is
	// held to the same width wherever a reader parks it.
	//
	// The clock is ON that line again: da-xfa4 moved it under the logo, and
	// da-ckw3 put the four things of the input on ONE row — and gave the
	// clock its seconds back at every width (vividn: "On mobile too please
	// show seconds on the clock"). So the claim that was "it drops its
	// seconds at 360px" is now "it keeps them, and the box still has room
	// to type in", which is the width assertion below and the reason it is
	// the one that matters.
	const PROMPTS = [
		{
			what: "the bottom bar's input",
			layout: null,
			line: '.prompt-bar .line',
			clock: '.prompt-bar .section.input .stamp',
			frame: '.prompt-bar'
		},
		{
			what: "the input widget's input",
			layout: 'input',
			line: '.input-widget .line',
			clock: null,
			frame: '.input-widget'
		}
	];

	// ONE app for both, on the stored scrollback (da-3b8vn): neither runs a
	// command, so the second meets the ten the first did.
	const phone360 = sharedApp({
		viewport: { width: 360, height: 640 },
		clock: AFTERNOON,
		prepare: (context) =>
			context.addInitScript((key) => {
				const ranAt = Date.now();
				localStorage.setItem(
					key,
					JSON.stringify({
						scrollback: Array.from({ length: 10 }, (_, i) => ({
							line: `occur coffee cups=${i}`,
							ranAt: ranAt - (10 - i) * 60_000,
							result: {
								argv: ['occur', 'coffee', `cups=${i}`],
								code: 0,
								stdout: `CREATE 0192f3c4d5e6 coffee:2026-09-09T0${i}:00:00Z`,
								stderr: ''
							}
						})),
						history: ['occur coffee cups=9']
					})
				);
			}, 'datum.repl.v1')
	});

	for (const { what, layout, line: lineSelector, clock: clockSelector, frame } of PROMPTS) {
		test(`keeps ${what} wide on a 360px phone, ten commands of scrollback and all`, async () => {
			await phone360.solo(
				async (app) => {
					const { page } = app;
					// The layout `/input` opens, opened where that route opens it
					// (`routes/[name]/+page.svelte`) rather than by navigating to it,
					// which is a whole boot again; that the URL reaches it is
					// `preview.test.mjs`'s to say.
					if (layout) {
						assert.ok(await page.evaluate((n) => window.datum.shell.open(n), layout), `${layout} did not open`);
						await page.locator(frame).waitFor();
					}
					if (clockSelector) {
						const clock = await page.locator(clockSelector).innerText();
						assert.match(clock, /^\d{2}:\d{2}:\d{2}$/, `the prompt clock dropped its seconds at 360px: ${clock}`);
					}

					const { input, line, pane } = await page.evaluate(
						([lineSelector, frame]) => {
							const form = document.querySelector(lineSelector);
							return {
								input: form.querySelector('input').getBoundingClientRect().width,
								line: form.getBoundingClientRect().width,
								pane: document.querySelector(frame).getBoundingClientRect().width
							};
						},
						[lineSelector, frame]
					);
					assert.ok(
						input >= line * 0.6,
						`the prompt gave the input ${input.toFixed(0)}px of a ${line.toFixed(0)}px line`
					);
					assert.ok(line <= pane + 1, `the prompt line runs past its pane: ${line} in ${pane}`);
				}
			);
		});
	}

	// The drawn views are re-REQUESTED at the pane's size rather than
	// scaled into it, so the size has to be re-asked on every resize and
	// not only on mount — otherwise a window drag leaves the old canvas
	// stretched, which is half of "sometimes" in the report. The canvas
	// the browser holds is the command's own answer, so this reads the
	// `width` it declares: a stretched picture keeps its declared size and
	// only a re-run changes it.
	test('redraws both views when the window changes, with no reload', async () => {
		await shared['1280x900'].solo(
			async (app) => {
				await logADay(app);
				const canvases = () =>
					app.page.evaluate(() =>
						Object.fromEntries(
							[...document.querySelectorAll('section.pane')]
								.filter((p) => p.querySelector('svg.svg'))
								.map((p) => [
									p.dataset.title,
									// The strip's today: a day off screen keeps its old
									// picture until it is scrolled to (da-8khuw).
									(p.querySelector('.band[data-days-ago="0"] svg.svg') ?? p.querySelector('svg.svg')).width.baseVal.value
								])
						)
					);
				const before = await canvases();
				await app.page.setViewportSize({ width: 800, height: 600 });
				await app.page.waitForFunction(
					(was) =>
						[...document.querySelectorAll('section.pane')]
							.filter((p) => p.querySelector('svg.svg'))
							.every(
								(p) =>
									(p.querySelector('.band[data-days-ago="0"] svg.svg') ?? p.querySelector('svg.svg')).width.baseVal
										.value !== was[p.dataset.title]
							),
					before
				);
				const after = await canvases();
				for (const title of DRAWN) {
					assert.ok(after[title] < before[title], `${title} kept its ${before[title]}px canvas`);
				}
			}
		);
	});
});

// The tail pane is the one pane whose content is a grid, and a grid is
// the thing a terminal fits by PADDING: `datum tail` aligns its columns
// to a column count, and the browser showing that padded text scrolled
// sideways over the spaces (da-6ec2). The pane lays the CLI's own cells
// out in a real `<table>` instead, so the claim to check is the strict
// one — it fits, at every width, with a full listing in it.
describe('the tail pane', () => {
	/** The four widths the report named, narrowest first. */
	const WIDTHS = [360, 390, 768, 1280];

	/**
	 * Ten rows — `datum tail`'s own default count — including a state
	 * long enough that nothing but wrapping can fit it. Ten is what makes
	 * this a test of a full pane rather than of an empty one. The pane
	 * shows the rows its height holds, wrapped lines counted (da-qrc6) —
	 * at 768px, where the tail is a narrow column, that is two or three —
	 * so the rest are paged in from above, as a reader scrolling up does.
	 */
	const TEN_ROWS = [
		'occur coffee -t 0700',
		'start work -t 0800',
		'switch mood happy -t 0900',
		'switch posture standing -t 0930',
		'occur nap dur=30m -t 1000',
		'switch mood contemplative-about-the-weather -t 1030',
		'switch project datum-day-tail-table -t 1100',
		'occur water -t 1130',
		'switch posture sitting -t 1200',
		'stop work -t 1230'
	];

	for (const width of WIDTHS) {
		test(`fits ten rows at ${width}px`, async () => {
			// A room, so the tail mounts anew with no rows paged in by the
			// test before (`fresh`); the screen 1600px tall, back after it.
			await WIDE[width].fresh(
				async (app) => {
					await resize(app, { width, height: 1600 });
					await seedLines(app, TEN_ROWS);
					// Up to the top and the wheel turned, until all ten are in
					// the table: each pull asks for the page above.
					const tail = app.page.locator('section.pane[data-title="tail"] .body:not(.behind .body)');
					const count = () => app.page.locator('section.pane[data-title="tail"] tbody tr').count();
					// Ten entries and ten rows: da-gvcen makes a first log
					// declare its own field in its own `following_state`, so
					// no TRACK document rides beside any of them.
					const ALL_ROWS = TEN_ROWS.length;
					for (let pulls = 0; pulls < 10 && (await count()) < ALL_ROWS; pulls++) {
						const before = await count();
						await tail.evaluate((body) => (body.scrollTop = 0));
						const b = await tail.boundingBox();
						await app.page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
						await app.page.mouse.wheel(0, -120);
						await app.page.waitForFunction(
							(n) => document.querySelectorAll('section.pane[data-title="tail"] tbody tr').length > n,
							before
						);
					}
					const table = await app.paneTable('tail');
					assert.equal(table.rows.length, ALL_ROWS, 'the pane is not showing the full listing');

					const box = await app.page.evaluate(() => {
						const body = [...document.querySelectorAll('section.pane')]
							.find((p) => p.dataset.title === 'tail')
							.querySelector('.body:not(.behind .body)');
						return { scrollWidth: body.scrollWidth, clientWidth: body.clientWidth };
					});
					assert.ok(
						box.scrollWidth <= box.clientWidth,
						`the tail pane scrolls sideways at ${width}px: ${box.scrollWidth} of table in ${box.clientWidth}`
					);

					// Fitting by dropping the columns would satisfy that. The
					// time column is the one that may never wrap or go — a
					// clock split across two lines is unreadable, and a row
					// without one says nothing about when.
					assert.ok(table.keys.includes('time'), `no time column at ${width}px`);
					const heights = await app.page.evaluate(() =>
						[...document.querySelectorAll('section.pane td.time')].map(
							(td) => td.getClientRects().length
						)
					);
					assert.deepEqual(
						[...new Set(heights)],
						[1],
						`a time cell wrapped at ${width}px: ${JSON.stringify(heights)}`
					);
				}
			);
		});
	}
});

// The shell (da-0a5o): the root bar above and the bottom bar below are on
// screen at every width, the prompt keeps most of its bar, and nothing —
// bar, page or body — scrolls sideways. The four widths the tail pane is
// held to, so the bars are measured where the panes are.
describe('the shell', () => {
	for (const width of [360, 390, 768, 1280]) {
		test(`the root bar and the bottom bar fit at ${width}px`, async () => {
			await WIDE[width].solo(
				async (app) => {
					await logADay(app);
					const seen = await app.page.evaluate(() => {
						const box = (s) => document.querySelector(s).getBoundingClientRect();
						const root = box('.root-bar');
						const bar = box('.prompt-bar');
						const input = box('.prompt-bar input');
						return {
							screen: { w: document.documentElement.clientWidth, h: document.documentElement.clientHeight },
							root: { top: root.top, bottom: root.bottom, right: root.right },
							bar: { top: bar.top, bottom: bar.bottom, right: bar.right, width: bar.width },
							input: input.width,
							sideways: document.documentElement.scrollWidth - document.documentElement.clientWidth,
							mainSideways: document.querySelector('main').scrollWidth - document.querySelector('main').clientWidth
						};
					});
					assert.ok(seen.root.top >= 0 && seen.root.bottom <= seen.screen.h, `the root bar is off-screen: ${JSON.stringify(seen.root)}`);
					assert.ok(seen.bar.top >= 0 && seen.bar.bottom <= seen.screen.h + 1, `the bottom bar is off-screen: ${JSON.stringify(seen.bar)}`);
					assert.ok(seen.root.right <= seen.screen.w + 1 && seen.bar.right <= seen.screen.w + 1, 'a bar runs past the screen');
					assert.equal(seen.sideways, 0, `the page scrolls sideways by ${seen.sideways}px`);
					assert.equal(seen.mainSideways, 0, `main scrolls sideways by ${seen.mainSideways}px`);
					assert.ok(seen.input >= seen.bar.width * 0.35, `the prompt has ${seen.input.toFixed(0)}px of a ${seen.bar.width.toFixed(0)}px bar`);
				}
			);
		});
	}
});
