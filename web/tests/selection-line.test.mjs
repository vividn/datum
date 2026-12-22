// The selection is bright WHITE, yellow is NOW's alone, and every pill —
// the time pill too — is filled with the database's accent (da-ex56).
// vividn: "the selection color is too subtle right now, let's have it be
// bright white. The dotted yellow line should be reserved for right now …
// the pills should get the accent color of the current db".

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp, sharedApp } from './support/app.mjs';
import { draft } from './support/layout.mjs';
import { TOUCH, soloNowview } from './support/nowview.mjs';

before(startApp);
after(stopApp);

// 15:00 UTC on 2026-09-10, work since 10:00; the cursor goes to noon.
const NOW = Date.UTC(2026, 8, 10, 15, 0, 0);
const AT = '2026-09-10T12:00:00Z';
const TODAY = '.band[data-days-ago="0"]';
const NOWVIEW = 'section.pane[data-title="nowview"]';
const PILL = '.prompt-bar .pill.time';

// ONE app for the default database's tests (sharedApp in support/app.mjs),
// each in a room of its own; another database is another query, so its
// test opens its own.
const shared = sharedApp({ clock: NOW });

async function withDay(fn, query = '') {
	const body = async (app) => {
		const logged = await app.run(['start', 'work', '-t', '10:00']);
		assert.equal(logged.code, 0, logged.stderr);
		await app.redraw();
		await app.page.locator(`${TODAY} rect[data-field="work"]`).waitFor();
		await app.page.evaluate((iso) => window.datum.cursor.set(new Date(iso)), AT);
		await fn(app);
	};
	if (!query) return shared.fresh(body);
	await withApp(body, { query, clock: NOW });
}

/** The colour the page paints for `--accent`, through an element drawn in it. */
const accentOf = (page) =>
	page.evaluate(() => {
		const probe = document.createElement('span');
		probe.style.color = 'var(--accent)';
		document.body.append(probe);
		const painted = getComputedStyle(probe).color;
		probe.remove();
		return painted;
	});

/**
 * The computed stroke of the cursor line in `scope`, once it is drawn.
 *
 * Found and read in one step: a redraw replaces the line, and a handle
 * found before it reads the detached old one, whose every style is ''
 * (da-wkuj6).
 */
async function strokeIn(page, scope) {
	const stroke = await page.waitForFunction((sel) => {
		const line = document.querySelector(sel);
		return line && getComputedStyle(line).stroke;
	}, `${scope} line.cursor`);
	return stroke.jsonValue();
}

const WHITE = 'rgb(255, 255, 255)';

describe('the selection and the pills', () => {
	for (const query of ['', '?db=finance']) {
		test(`${query || 'the default database'}: the line is white in the dayview and the nowview, the time pill the accent`, async () => {
			await withDay(async ({ page }) => {
				assert.equal(await strokeIn(page, TODAY), WHITE, 'the dayview');
				assert.equal(await strokeIn(page, NOWVIEW), WHITE, 'the nowview');

				const accent = await accentOf(page);
				const fill = () => page.locator(PILL).evaluate((p) => getComputedStyle(p).backgroundColor);
				assert.equal(await fill(), accent, 'the time pill');

				// Locked: the same fill, the ring is the only difference.
				await page.locator(`${PILL} button.remove`).click({ button: 'right' });
				await page.locator(`${PILL}.locked`).waitFor();
				assert.equal(await fill(), accent, 'the locked time pill');
				await page.locator(`${PILL} button.remove`).click({ button: 'right' });
				await page.locator(`${PILL}:not(.locked)`).waitFor();

				// Spent: a line logged with the unlocked pill leaves it fading.
				await page.locator('.prompt-bar input').fill('occur tea');
				await page.locator('.prompt-bar input').press('Enter');
				const spent = await page.waitForFunction(() => {
					const s = document.querySelector('.prompt-bar .spent.time');
					return s && getComputedStyle(s).backgroundColor;
				});
				assert.equal(await spent.jsonValue(), accent, 'the spent time pill');
			}, query);
		});
	}

	test('no mark on any picture is yellow but the now-line', async () => {
		await withDay(async ({ page }) => {
			await page.locator(`${NOWVIEW} line.cursor`).waitFor({ state: 'attached' });
			const yellow = await page.evaluate(() => {
				// Hue 40°–70°, saturated and bright: #ffcc00, #ffd166, #ffff00.
				const isYellow = (paint) => {
					const m = /^rgba?\((\d+), (\d+), (\d+)/.exec(paint);
					if (!m) return false;
					const [r, g, b] = m.slice(1, 4).map((c) => c / 255);
					const hi = Math.max(r, g, b);
					const lo = Math.min(r, g, b);
					if (hi < 0.6 || hi - lo < 0.4 || hi !== r) return false;
					const hue = 60 * ((g - b) / (hi - lo));
					return hue >= 40 && hue <= 70;
				};
				return [...document.querySelectorAll('svg.svg *')]
					// NOW's own marks: the line and its «now» label (da-9g3bf), which
					// a picture centred off now draws too, in its surroundings (da-6fdaf),
					// and under a now strip pinned to the window's edge (da-6csum).
					.filter((el) => !/^(current-time-|now-label)/.test(el.getAttribute('class') ?? ''))
					// A field's own colour is the person's, not the page's.
					.filter((el) => !el.closest('[data-field]'))
					.filter((el) => {
						const style = getComputedStyle(el);
						return isYellow(style.stroke) || isYellow(style.fill);
					})
					.map((el) => el.outerHTML.slice(0, 120));
			});
			assert.deepEqual(yellow, []);
			// And the now-line is there to be the exception.
			assert.ok((await page.locator('svg.svg .current-time-line').count()) > 0);
		});
	});
});

// At 14:51:30 the −10m line stands at 14:41:30, and the CLI, handed the pill
// `-qq` to the minute, drew its own dashed line at 14:41:00 beside the
// page's: 9px apart in a 15-minute window at 390px (da_hf4buxul).
describe('one selection line for a tap beside a relative line', () => {
	for (const touch of [true, false])
		test(touch ? 'a finger' : 'the mouse', async () => {
			await withApp(
				async ({ page }) => {
					await page.locator(`${NOWVIEW} .nowview-handles .handle`).first().waitFor();
					const at = await page.locator(`${NOWVIEW} svg.svg`).evaluate((svg) => {
						const label = [...svg.querySelectorAll('.tick-label')].find((l) => l.textContent === '-10m');
						const line = label.previousElementSibling.getBoundingClientRect();
						const band = svg.closest('.picture').getBoundingClientRect();
						return { x: line.left + line.width / 2, y: band.top + band.height * 0.4 };
					});
					// Between the two: 14:41:15 or so.
					await (touch ? page.touchscreen.tap(at.x - 5, at.y) : page.mouse.click(at.x - 5, at.y));
					assert.equal((await page.locator(PILL).first().innerText()).trim().split(/\s/)[0], '-qq');
					// The CLI's picture for the pill is the one on screen.
					await page.locator(`${NOWVIEW} svg.svg .instant-line`).first().waitFor({ state: 'attached' });
					// Every line drawn as a selection is, whoever drew it.
					const xs = await page.locator(`${NOWVIEW} svg.svg line`).evaluateAll((lines) =>
						lines
							.filter((l) => {
								const s = getComputedStyle(l);
								return s.visibility === 'visible' && s.stroke === 'rgb(255, 255, 255)' && s.strokeDasharray === '3px, 3px';
							})
							.map((l) => ((r) => r.left + r.width / 2)(l.getBoundingClientRect()))
					);
					assert.equal(xs.length, 1, `selection lines at ${xs}, tapped beside ${at.x}`);
					assert.ok(Math.abs(xs[0] - at.x) <= 1, `the line at ${xs[0]}, −10m at ${at.x}`);
				},
				{
					...(touch ? TOUCH : { viewport: TOUCH.viewport }),
					clock: Date.UTC(2026, 8, 10, 14, 51, 30),
					prepare: (context) => context.addInitScript(draft, soloNowview({ history: '15m' }))
				}
			);
		});
});
