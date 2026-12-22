// A field pill's hint at now stands in the now section (da-gifvw). vividn, 2026-12-01: «when no time is selected
// (so "now"), right now the hint is drawn at the boundry between the now section and the history. Instead it should
// be drawn at the center of the now section (for occur dots), and across the right half of the now section for
// change/on/off starting now. if it is a change/on/off that has a duration (so ending now), then show it through the
// history all the way to the center of the now section», «show the same hint inside of the now section on the collect
// widget», «actually fill in the hint with the color of the state/field … maybe 70% transparent and still have the
// dotted line», of a field with no setup doc «fix this to where they actually appear (so based on the hash)», and «if
// you have a hint visible in the now section when you actually log some data, change the sweep so that the data
// appears exactly where the hint was before sweeping to the left».

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { ON_COLLECT, startApp, stopApp, todayAt, withApp } from './support/app.mjs';
import { pickOption } from './support/layout.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const NOWVIEW = 'section.pane[data-title="nowview"]';
const COLLECT = 'section.pane[data-title="collect"]';
/** Each picture's hint and the now section it stands in: the nowview's slot, and collect's strip. */
const PLACES = {
	nowview: { hint: `${NOWVIEW} svg.svg .preview`, section: `${NOWVIEW} .at-now rect.now-strip`, pending: `${NOWVIEW} .now-live svg.now-strip .pending` },
	collect: { hint: `${COLLECT} svg.now-strip .preview`, section: `${COLLECT} svg.now-strip`, pending: `${COLLECT} svg.now-strip .pending` }
};

const at = (field, verb, y, more = {}) => `setup ${field} --from-json '${JSON.stringify({ field, verb, y, height: 0.1, ...more })}'`;
const SEED = [
	at('coffee', 'occur', 0.2, { color: '#ff0000' }),
	'setup mood --verb switch --states good,bad,meh',
	'setup run --verb start --assign dur=20m',
	'switch mood bad -t 14:00',
	'start run -t 14:10',
	'stop run -t 14:20',
	'occur coffee -t 14:30',
	// tea has no position of its own: the CLI places it by its name's hash, and none of it is in the nowview's window.
	'occur tea -yy -t 10:00'
];

const SCREENS = {
	desktop: { viewport: { width: 1000, height: 800 }, home: ON_COLLECT },
	phone: { viewport: { width: 390, height: 844 }, device: { isMobile: true, hasTouch: true }, home: ON_COLLECT }
};

/**
 * `place`'s hint and now section on screen, along time (`a0`, `a1`) and across (`b0`, `b1`), in one read: the first
 * of each drawn, the nowview keeping a picture on now hidden. A vertical nowview's time runs down.
 */
const read = (page, place) =>
	page.evaluate(({ hint, section }) => {
		const shown = (s) => [...document.querySelectorAll(s)].find((e) => e.getBoundingClientRect().width);
		const [h, s] = [shown(hint), shown(section)];
		if (!h || !s) return null;
		const down = h.closest('.nowview')?.classList.contains('vertical') ?? false;
		const edges = (r) => (down ? { a0: r.top, a1: r.bottom, b0: r.left, b1: r.right } : { a0: r.left, a1: r.right, b0: r.top, b1: r.bottom });
		return {
			tag: h.localName,
			fill: h.getAttribute('fill'),
			opacity: h.getAttribute('fill-opacity'),
			dash: h.getAttribute('stroke-dasharray'),
			hint: edges(h.getBoundingClientRect()),
			section: edges(s.getBoundingClientRect())
		};
	}, PLACES[place]);

const near = (a, b, slop, what) => assert.ok(Math.abs(a - b) <= slop, `${what}: ${a} against ${b}`);
const middle = (r) => (r.a0 + r.a1) / 2;

/** `field` opened in collect, and its hint read on both pictures once drawn. */
async function opened(page, field) {
	await page.locator(`${COLLECT} [data-field="${field}"]`).first().click();
	await page.locator(`${COLLECT} [data-open-field="${field}"]`).waitFor();
	return Object.fromEntries(await Promise.all(Object.keys(PLACES).map(async (place) => [place, await until(() => read(page, place), Boolean)])));
}

/** `fn` given `field`'s hints, and the field closed again after, whatever it found. */
async function hinting(page, field, fn) {
	try {
		await fn(await opened(page, field));
	} finally {
		await page.locator(`${COLLECT} [data-back]`).click();
		await page.waitForFunction((s) => !document.querySelector(s), Object.values(PLACES).map((p) => p.hint).join(', '));
	}
}

describe('a field pill’s hint at now stands in the now section', () => {
	for (const [screen, options] of Object.entries(SCREENS))
		test(screen, async (t) => {
			await withApp(
				async (app) => {
					const { page } = app;
					for (const line of SEED) assert.equal((await app.runLine(line)).code, 0, line);
					await app.reload();
					await page.locator(`${COLLECT} [data-field="mood"]`).first().waitFor();
					await app.idle();

					await t.test('logged with the hint showing, the mark first stands at now, the hint’s middle', async () => {
						const hint = await opened(page, 'mood');
						// The first frame of each strip's tap mark, its box and the click's age either side of the handlers.
						await page.evaluate((places) => {
							window.firsts = {};
							for (const [name, { pending }] of Object.entries(places)) {
								const seen = new MutationObserver(() => {
									const el = document.querySelector(pending);
									if (!el || window.firsts[name]) return;
									const r = el.getBoundingClientRect();
									window.firsts[name] = { left: r.left, right: r.right, top: r.top, bottom: r.bottom };
									seen.disconnect();
								});
								seen.observe(document.body, { subtree: true, childList: true });
							}
							const age = (e) => performance.now() - e.timeStamp;
							addEventListener('click', (e) => (window.ageBefore = age(e)), { capture: true, once: true });
							addEventListener('click', (e) => (window.ageAfter = age(e)), { once: true });
						}, PLACES);
						await page.locator(`${COLLECT} [data-state="good"]`).click();
						const firsts = await until(
							() => page.evaluate(() => window.firsts),
							(f) => f.nowview && f.collect
						);
						const [before, after] = await page.evaluate(() => [window.ageBefore, window.ageAfter]);
						for (const [name, { hint: h, section: s }] of Object.entries(hint)) {
							const r = firsts[name];
							const vertical = name === 'nowview' && (await page.locator(`${NOWVIEW} .nowview.vertical`).count()) > 0;
							const [a0, a1] = vertical ? [r.top, r.bottom] : [r.left, r.right];
							// Cut to the section: a running state is drawn on past it.
							const [m0, m1] = [Math.max(a0, s.a0), Math.min(a1, s.a1)];
							// The tap's instant is the click's age short of now, half a second a section; collect's may be mirrored.
							const per = (s.a1 - s.a0) / 500;
							const at = middle(s);
							const edge = [m0, m1].sort((x, y) => Math.abs(x - at) - Math.abs(y - at))[0];
							const off = Math.abs(edge - at);
							const [young, old] = [Math.min(before, after), Math.max(before, after)];
							assert.ok(off >= young * per - 2 && off <= old * per + 2, `${name}: the tap's mark begins at ${edge}, now at ${at} (clicked ${young.toFixed(1)}–${old.toFixed(1)} ms before, ${per.toFixed(3)} px a ms)`);
							assert.ok(m1 - m0 >= (h.a1 - h.a0) / 2 - 3 - off, `${name}: the mark covers the hint's half past now: ${m1 - m0} of ${h.a1 - h.a0}`);
						}
						await page.waitForFunction((s) => !document.querySelector(s), Object.values(PLACES).map((p) => p.hint).join(', '));
					});

					// The rest open a field without logging it: a tap opens, a second chooses.
					await pickOption(page, await page.locator(COLLECT).getAttribute('data-pane'), 'a tap', 'opens and chooses, 2-click');

					await t.test('a moment: a dot at the now section’s middle, in its colour at 0.3, dotted', async () => {
						await hinting(page, 'coffee', async (seen) => {
							for (const [name, { tag, fill, opacity, dash, hint, section }] of Object.entries(seen)) {
								assert.deepEqual({ tag, fill, opacity, dash }, { tag: 'circle', fill: '#ff0000', opacity: '0.3', dash: '3 3' }, name);
								near(middle(hint), middle(section), 1.5, `${name}: the dot at the section's middle`);
								// Its lane: coffee's band at 0.2, 0.1 tall, the dot on its middle.
								near((hint.b0 + hint.b1) / 2, section.b0 + 0.25 * (section.b1 - section.b0), 1.5, `${name}: on coffee's lane`);
							}
						});
					});

					// vividn, 2026-12-22 (da_fnkm11vl): «the hint for a state change happening right now should cover the entire width instead of only the right half».
					await t.test('a switch at now: across the whole now section', async () => {
						await hinting(page, 'mood', async (seen) => {
							for (const [name, { tag, hint, section }] of Object.entries(seen)) {
								assert.equal(tag, 'rect', name);
								near(hint.a0, section.a0, 1, `${name}: from the near edge`);
								near(hint.a1, section.a1, 1, `${name}: to the far edge`);
							}
						});
					});

					await t.test('a length ending now: through the history to the now section’s middle', async () => {
						await hinting(page, 'run', async (seen) => {
							const { hint, section } = seen.nowview;
							near(hint.a1, middle(section), 1.5, 'nowview: ends at the middle');
							assert.ok(hint.a0 < section.a0 - 20, `nowview: begins in the history: ${hint.a0} before ${section.a0}`);
							near(seen.collect.hint.a1 - seen.collect.hint.a0, (seen.collect.section.a1 - seen.collect.section.a0) / 2, 2, 'collect: the half before the middle');
						});
					});

					await t.test('a field with no position of its own: a dot on its lane, as the CLI places it, not the band', async () => {
						const fields = JSON.parse((await app.run(['fields', '--json'])).stdout);
						const tea = fields.find((f) => f.field === 'tea');
						await hinting(page, 'tea', async (seen) => {
							for (const [name, { hint, section }] of Object.entries(seen)) {
								const across = section.b1 - section.b0;
								near((hint.b0 + hint.b1) / 2, section.b0 + (tea.y + tea.height / 2) * across, 1.5, `${name}: on the lane's middle`);
								// The standard dot, as datum sizes a moment's (`STANDARD_DOT`, a share of the band).
								near(hint.b1 - hint.b0, 0.08 * across, 1.5, `${name}: the standard dot`);
							}
						});
					});

					// Last, as its time stays on the bar. «if you have a time in the past selected, then the now section of collect shows the exact moment of something happening, in which case it would only be the right half».
					await t.test('a switch at a selected past time: across the right half of collect’s strip, from its middle', async () => {
						await hinting(page, 'mood', async () => {
							const clock = page.locator(`${COLLECT} [data-when-clock][aria-expanded="false"]`);
							if (await clock.count()) await clock.click();
							await page.locator(`${COLLECT} [data-earlier="5"]`).click();
							const { tag, hint, section } = await until(() => read(page, 'collect'), (r) => r && r.hint.a0 > r.section.a0 + 2);
							assert.equal(tag, 'rect');
							near(hint.a0, middle(section), 1, 'from the middle');
							near(hint.a1, section.a1, 1, 'to the right edge');
						});
					});
					assert.deepEqual(app.errors, []);
				},
				{ clock: todayAt(15), ...options }
			);
		});
});
