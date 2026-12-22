// The time cursor (da-wnt2): a click on the dayview points the page at the
// time under it — a dotted white line there, ONE `-t` pill in the bar, and
// the nowview centred on it with a dotted line of its own. A line typed
// with the pill is logged at it; a press on the pill takes all of it away.
//
// Delta-blind on purpose: every time is held to what the picture's own
// geometry puts under the click, every argv to what the seam was handed,
// and every stored row to what the CLI wrote — never to "a pill appeared".

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { devices } from 'playwright';
import { startApp, stopApp, withApp, sharedApp } from './support/app.mjs';
import { until } from './support/until.mjs';
import { unfold } from './support/bar.mjs';
import { following, settledAt } from './support/daystrip.mjs';

before(startApp);
after(stopApp);

// 15:00 UTC on 2026-09-10: a coffee at 09:00 and work since 10:00 are
// that morning, in today's band of the day strip.
const NOW = Date.UTC(2026, 8, 10, 15, 0, 0);
const TODAY = '.band[data-days-ago="0"]';
const PAST = '.band[data-days-ago="1"]';
const NOWVIEW = 'section.pane[data-title="nowview"]';
const PILL = '.prompt-bar .pill';

// ONE app for the tests on the default screen (sharedApp in support/app.mjs),
// each in a room of its own so no test meets the widgets the last one moved.
// A test that says how its app is to be opened opens its own.
const shared = sharedApp({ clock: NOW });

async function withDay(fn, options) {
	const body = async (app) => {
		for (const argv of [
			['occur', 'coffee', '-t', '09:00'],
			['start', 'work', '-t', '10:00']
		]) {
			const logged = await app.run(argv);
			assert.equal(logged.code, 0, logged.stderr);
		}
		await app.redraw();
		await app.page.locator(`${TODAY} rect[data-field="work"]`).waitFor();
		await fn(app);
	};
	if (!options) return shared.fresh(body);
	await withApp(body, { ...options, clock: NOW });
}

/**
 * Where on screen the instant `f` of the way through a picture's day is
 * drawn, and the instant — read off the picture's own `data-` geometry,
 * independently of the app's mapping. The day is the one starting `from`,
 * or the picture's first.
 */
const spot = (page, picture, f, from) =>
	page.locator(`${picture} svg.svg`).evaluate(
		(svg, [f, from]) => {
			const day = from ? svg.querySelector(`[data-lo][data-from="${from}"]`) : svg.querySelector('[data-lo]');
			const num = (n) => Number(day.getAttribute(n));
			const box = svg.getBoundingClientRect();
			const view = svg.viewBox.baseVal;
			const user = num('data-lo') + f * (num('data-hi') - num('data-lo'));
			const t0 = Date.parse(day.getAttribute('data-from'));
			const t1 = Date.parse(day.getAttribute('data-to'));
			const x = box.left + ((user - view.x) * box.width) / view.width;
			// The day's GROUND at that x: a click on a mark is its entry since
			// da-xg1vi, and this file is about the time. From 0.6 of the way
			// down (below the title over the band's top, da-13bc) outward,
			// the first pixel no mark covers.
			const ground = (y) => document.elementFromPoint(x, y)?.closest('svg.svg') === svg && !document.elementFromPoint(x, y).closest('[data-id]');
			const ys = Array.from({ length: Math.ceil(box.height) }, (_, i) => box.top + box.height * 0.6 + (i % 2 ? 1 : -1) * Math.ceil(i / 2));
			const y = ys.find((y) => y > box.top && y < box.bottom && ground(y));
			if (y === undefined) throw new Error('no ground on the day at that time');
			return { x, y, at: t0 + f * (t1 - t0) };
		},
		[f, from]
	);

/**
 * The time pill's ARGV — the words it puts on the command line, which is
 * what the pill MEANS; `null` when there is none.
 *
 * Read off the bar's own store rather than the pill's face, because since
 * da-ui4i the two are not the same string: the pill is drawn in short
 * sections (`-y`, `09:00`) and still sends the `-t` the CLI reads.
 */
const pillText = (page) =>
	page.evaluate(() => window.datum.bar.pills().find((p) => p.kind === 'time')?.text ?? null);

/** What the time pill SAYS, one string per section, in the order drawn. */
const pillFace = (page) =>
	page.locator(`${PILL}.time .label`).evaluateAll((ls) => ls.map((l) => l.textContent));

/** Wait for the pill to say `want`, and report what it said if it never does. */
const saysPill = (page, want) =>
	until(
		() => pillFace(page),
		(seen) => seen.join('|') === want.join('|')
	);

/** Point the page at an instant no click can reach — another year's. */
const pointAt = (page, iso) =>
	page.evaluate((iso) => window.datum.cursor.set(new Date(iso)), iso);

/** `-t HH:MM` / `-t YYYY-MM-DDTHH:MM` on 2026-09-10 (UTC) as an instant. */
const pillInstant = (text) => {
	const [, day, hm] = /^-t (?:(\d{4}-\d\d-\d\d)T)?(\d\d:\d\d)$/.exec(text);
	return Date.parse(`${day ?? '2026-09-10'}T${hm}:00Z`);
};

/** The screen x of each cursor line inside `scope`. */
const lineXs = (page, scope) =>
	page.locator(`${scope} line.cursor`).evaluateAll((ls) =>
		ls.map((l) => {
			const r = l.getBoundingClientRect();
			return { x: r.left + r.width / 2, stroke: l.getAttribute('stroke'), dash: l.getAttribute('stroke-dasharray') };
		})
	);

/**
 * Give the strip a 400px box and wait until yesterday is drawn at the day
 * it derives. Heard, not just laid out: the stack is there at any box
 * (da-2hd21), so yesterday's band drawn is no sign the strip has taken its
 * new box — its day following it is. And yesterday drawn AT that day: the
 * new height re-draws and moves every band, so a spot read before it is
 * clicked where the band no longer is (da-2n99b).
 */
async function tallStrip(page) {
	await page.evaluate(() => (document.querySelector('.cell.dayview').style.flex = '0 0 400px'));
	const day = await following({ page });
	await settledAt({ page }, day);
	await page.locator(`${PAST} svg.svg[height="${day}"]`).waitFor();
}

/**
 * Type a line into the bottom bar and wait for its receipt.
 *
 * The receipt is the first line of a document section in the result area
 * since da-xfa4, so there is none at all before the first command — where
 * the old bar kept an empty span.
 */
const receiptNow = () => document.querySelector('.prompt-bar .group:first-child .doc .receipt')?.textContent ?? '';

async function barRun(page, line) {
	// The receipt is the output's, which every load starts closed and a press on the strip closes (da_u6ng35af).
	await unfold(page);
	const before = await page.evaluate(receiptNow);
	await page.locator('.prompt-bar input').fill(line);
	await page.locator('.prompt-bar input').press('Enter');
	await until(() => page.evaluate(receiptNow), (now) => now !== before && now !== '');
	// The LAST receipt: a field's first log draws the TRACK document that
	// declares it as a section of its own (da-c8mh).
	// What the command did: a new entry's shape, or EXISTS (da-p01v9).
	return page.locator('.prompt-bar .group:first-child .doc .action').last().getAttribute('title');
}

describe('the time cursor', () => {
	test('a click on today: a pill, a line, the nowview centred on it; a line logs at it and clears it; × clears it too', async () => {
		await withDay(async (app) => {
			const { page } = app;
			await app.spyOnRunner();
			const at = await spot(page, TODAY, 0.5);
			await page.mouse.click(at.x, at.y);

			const text = await pillText(page);
			assert.match(text ?? '', /^-t \d\d:\d\d$/, `the pill: ${text}`);
			const cursor = pillInstant(text);
			assert.ok(Math.abs(cursor - at.at) <= 60_000, `${text} for ${new Date(at.at).toISOString()}`);

			const [line] = await lineXs(page, TODAY);
			assert.ok(line && Math.abs(line.x - at.x) <= 1, `the line at ${line?.x}, the click at ${at.x}`);
			assert.deepEqual([line.stroke, line.dash], ['#ffffff', '3 3']);

			const iso = new Date(cursor).toISOString();
			await page.waitForFunction(
				(iso) => {
					const argv = window.__datumSeen.filter((a) => a[0] === 'nowview').at(-1);
					return argv?.[argv.indexOf('-t') + 1] === iso;
				},
				iso
			);
			// The nowview's own line is its centre, on its own axis: where its
			// stretch holding that instant draws it — the window's now strip
			// cuts the picture in two (da-6csum), so not the first stretch's middle.
			await page.locator(`${NOWVIEW} line.cursor`).waitFor({ state: 'attached' });
			const centre = await page
				.locator(`${NOWVIEW} svg.svg`)
				.evaluate((svg, iso) => {
					const t = Date.parse(iso);
					const day = [...svg.querySelectorAll('[data-lo]')].find(
						(d) => Date.parse(d.getAttribute('data-from')) <= t && t <= Date.parse(d.getAttribute('data-to'))
					);
					const [from, to] = ['data-from', 'data-to'].map((n) => Date.parse(day.getAttribute(n)));
					const [lo, hi] = ['data-lo', 'data-hi'].map((n) => Number(day.getAttribute(n)));
					return [lo + ((t - from) / (to - from)) * (hi - lo), Number(svg.querySelector('line.cursor').getAttribute('x1'))];
				}, iso);
			assert.ok(Math.abs(centre[0] - centre[1]) < 0.5, `nowview's line at ${centre[1]}, its centre ${centre[0]}`);

			// A line from the bar is logged at the cursor, then the (unlocked)
			// pill clears on success — and the cursor everywhere with it.
			assert.match(await barRun(page, 'occur tea'), /^MOMENT$/);
			const [tea] = (await app.entries()).filter((e) => e.field === 'tea');
			assert.equal(Date.parse(tea.at.utc), cursor, JSON.stringify(tea.at));
			// Waited for: the pane's refresh runs behind every other command
			// (da-icmo1), the read above included.
			const tail = await until(() => app.paneTable('tail'), (t) => t.rows.some((r) => r.includes('tea')));
			// The LAST tea row: the TRACK document that declared the field
			// (da-c8mh) is the row above it.
			const row = tail.rows.filter((r) => r.includes('tea')).at(-1);
			assert.ok(row?.[tail.keys.indexOf('time')].startsWith(text.slice(3)), JSON.stringify(row));
			assert.equal(await pillText(page), null);
			// The nowview back on now: no line at an instant (da-zccjs). From the
			// picture on now kept drawn, so not by a nowview asked (da-y6jzs).
			await page.locator('line.cursor').first().waitFor({ state: 'detached' });

			// Click again: a press on a fresh pill also clears the cursor everywhere.
			// Once the band has drawn the tea (da-cv8p6): its refresh runs
			// behind every other command as the tail's does, and a picture
			// redrawn between a press and its lift was sent no click at all
			// until the picture held that redraw to the lift (da-hn2w6).
			await page.locator(`${TODAY} [data-state][data-field="tea"]`).waitFor({ state: 'attached' });
			const at2 = await spot(page, TODAY, 0.5);
			await page.mouse.click(at2.x, at2.y);
			assert.match((await pillText(page)) ?? '', /^-t \d\d:\d\d$/, 'the second click set no pill');
			await page.locator(`${PILL} button.remove`).click();
			assert.equal(await page.locator(PILL).count(), 0);
			// The nowview back on now: no line at an instant (da-zccjs). From the
			// picture on now kept drawn, so not by a nowview asked (da-y6jzs).
			await page.locator('line.cursor').first().waitFor({ state: 'detached' });
		});
	});

	// Off UTC, the nowview's line for the pill is still the pill's instant:
	// under WASI `chrono::Local` is UTC, and a 12:26 cursor was labeled 10:26
	// (da-y6qj). The CLI draws it as a dashed line at the instant (da-dv45l),
	// where the page draws the selection's.
	test("Europe/Berlin: the nowview's line for the pill is at the pill's time", async () => {
		await withDay(
			async ({ page }) => {
				const at = await spot(page, TODAY, 0.52);
				await page.mouse.click(at.x, at.y);
				const text = await pillText(page);
				assert.match(text ?? '', /^-t \d\d:\d\d$/, `the pill: ${text}`);
				const xs = await page.waitForFunction((scope) => {
					const mid = (el) => el && ((r) => r.left + r.width / 2)(el.getBoundingClientRect());
					const svg = document.querySelector(`${scope} svg.svg`);
					const [line, cursor] = [svg?.querySelector('line.instant-line'), svg?.querySelector('line.cursor')];
					return line && cursor && [mid(line), mid(cursor), line.getAttribute('data-at')];
				}, NOWVIEW);
				const [line, cursor, iso] = await xs.jsonValue();
				assert.ok(Math.abs(line - cursor) <= 1, `the CLI's line at ${line}, the selection's at ${cursor}`);
				const berlin = new Intl.DateTimeFormat('en-GB', { timeZone: 'Europe/Berlin', hour: '2-digit', minute: '2-digit' });
				assert.equal(berlin.format(Date.parse(iso)), text.slice(3));
			},
			{ timezone: 'Europe/Berlin' }
		);
	});

	test("a click on yesterday's band: the dated pill, and a line logged with it lands on yesterday", async () => {
		await withDay(async (app) => {
			const { page } = app;
			await tallStrip(page);
			const at = await spot(page, PAST, 0.25, '2026-09-09T00:00:00.000Z');
			await page.mouse.click(at.x, at.y);

			const text = await pillText(page);
			assert.match(text ?? '', /^-t 2026-09-09T\d\d:\d\d$/, `the pill: ${text}`);
			assert.ok(Math.abs(pillInstant(text) - at.at) <= 60_000, `${text} for ${new Date(at.at).toISOString()}`);
			assert.equal((await lineXs(page, PAST)).length, 1);
			assert.equal((await lineXs(page, TODAY)).length, 0, 'a line on a band whose day is not the cursor’s');

			assert.match(await barRun(page, 'occur x'), /^MOMENT$/);
			const [x] = (await app.entries()).filter((e) => e.field === 'x');
			assert.equal(Date.parse(x.at.utc), pillInstant(text));
		});
	});

	test("Enter on a focused mark: the cursor is the mark's own time", async () => {
		await withDay(async ({ page }) => {
			const marks = page.locator(`${TODAY} [data-state]`);
			await marks.first().focus();
			await page.keyboard.press('Enter');
			assert.equal(await pillText(page), '-t 09:00');
			await page.keyboard.press('Tab');
			await page.keyboard.press('Enter');
			assert.equal(await pillText(page), '-t 10:00');
			assert.equal(await page.locator(`${PILL}.time`).count(), 1, 'one time pill, not two');
		});
	});

	// A drag ACROSS a band used to belong here too — it set no cursor,
	// because nothing on the strip took a drag. Since da-ku7y it is a
	// RANGE (`tests/daypoint.test.mjs`), so what this test still holds is
	// the two gestures that are somebody else's: a day line's own drag,
	// and the stack scrolling back through the days.
	test('a drag on the notch and a scroll of the stack set no cursor', async () => {
		await withDay(async ({ page }) => {
			await tallStrip(page);

			const past = await page.locator(`${PAST} svg.svg`).boundingBox();
			await page.mouse.move(past.x + past.width / 2, past.y + past.height - 10);
			await page.mouse.wheel(0, -200);

			// Last: a taller day is less past.
			const grip = await page.locator('.today-line').boundingBox();
			await page.mouse.move(grip.x + grip.width / 2, grip.y + grip.height / 2);
			await page.mouse.down();
			await page.mouse.move(grip.x + grip.width / 2, grip.y - 20, { steps: 4 });
			await page.mouse.up();
			assert.equal(await pillText(page), null);

			// The same band, clicked: the harness would have seen one.
			const again = await spot(page, TODAY, 0.5);
			await page.mouse.click(again.x, again.y);
			assert.match((await pillText(page)) ?? '', /^-t \d\d:\d\d$/);
		});
	});

	// da-hn2w6: a redraw replaces the element the press went down on, and
	// the browser then has nothing to dispatch the click at.
	test('a write that redraws the day between the press and the lift: the click still sets the cursor, and the day is drawn on the lift', async () => {
		await withDay(async (app) => {
			const { page } = app;
			const tea = page.locator(`${TODAY} .field[data-field="tea"]`);
			const at = await spot(page, TODAY, 0.5);
			// The held redraw waits seconds past the lift, not a task (da-49ssb).
			await page.evaluate(() => localStorage.setItem('datum.liftHoldMs', '3000'));
			await page.mouse.move(at.x, at.y);
			await page.mouse.down();
			const logged = await app.run(['occur', 'tea', '-t', '11:00']);
			assert.equal(logged.code, 0, logged.stderr);
			await app.redraw();
			assert.equal(await tea.count(), 0, 'the day was redrawn under the press');
			await page.mouse.up();
			// A press that did not travel waits for its click: not drawn at the lift.
			assert.equal(await tea.count(), 0, 'the day was redrawn at the lift');
			await page.evaluate(() => localStorage.removeItem('datum.liftHoldMs'));

			const text = await pillText(page);
			assert.match(text ?? '', /^-t \d\d:\d\d$/, `the pill: ${text}`);
			assert.ok(Math.abs(pillInstant(text) - at.at) <= 60_000, `${text} for ${new Date(at.at).toISOString()}`);
			await tea.first().waitFor();
		});
	});

	test('a right press holds no redraw: its lift may go to the menu and never arrive', async () => {
		await withDay(async (app) => {
			const { page } = app;
			const at = await spot(page, TODAY, 0.5);
			await page.mouse.move(at.x, at.y);
			await page.mouse.down({ button: 'right' });
			const logged = await app.run(['occur', 'tea', '-t', '11:00']);
			assert.equal(logged.code, 0, logged.stderr);
			await app.redraw();
			await page.locator(`${TODAY} .field[data-field="tea"]`).first().waitFor();
			await page.mouse.up({ button: 'right' });
		});
	});

	test('a press the window loses focus under holds no redraw: the button let go over another app never lifts here', async () => {
		await withDay(async (app) => {
			const { page } = app;
			const at = await spot(page, TODAY, 0.5);
			await page.mouse.move(at.x, at.y);
			await page.mouse.down();
			await page.evaluate(() => window.dispatchEvent(new Event('blur')));
			const logged = await app.run(['occur', 'tea', '-t', '11:00']);
			assert.equal(logged.code, 0, logged.stderr);
			await app.redraw();
			await page.locator(`${TODAY} .field[data-field="tea"]`).first().waitFor();
			await page.mouse.up();
		});
	});

	test('390×844: a scroll over the band sets no cursor, a tap does', async () => {
		await withDay(
			async ({ page }) => {
				const at = await spot(page, TODAY, 0.5);
				const cdp = await page.context().newCDPSession(page);
				await cdp.send('Input.synthesizeScrollGesture', {
					x: Math.round(at.x),
					y: Math.round(at.y),
					yDistance: -120,
					gestureSourceType: 'touch'
				});
				assert.equal(await pillText(page), null);

				await page.touchscreen.tap(at.x, at.y);
				const text = await pillText(page);
				assert.match(text ?? '', /^-t \d\d:\d\d$/, `the pill: ${text}`);
				assert.ok(Math.abs(pillInstant(text) - at.at) <= 60_000, `${text} for ${new Date(at.at).toISOString()}`);
			},
			{ device: devices['iPhone 13'], viewport: { width: 390, height: 844 }, resize: true }
		);
	});
});

// da-ui4i. vividn, 2026-09-16: "break the time pill into a -d and -t
// section (it can be the same pill), for yesterday and the day before use
// -y and -yy, for other dates, use a short from like sep14 to keep it
// small unless it is sufficiently far back in time."
//
// Both halves are checked separately because they are not the same string
// any more: what the pill SAYS is short, and what it SENDS is the `-t` the
// CLI has always been handed — byte for byte what it was before this bead.
describe('the time pill says a date and a time', () => {
	// The clock is fixed at 2026-09-10; the cursor is put straight on each
	// instant, since a click can only reach the days the strip draws and
	// last year is not one of them.
	const days = [
		['2026-09-10T14:05:00Z', ['14:05'], '-t 14:05'],
		['2026-09-09T09:00:00Z', ['-y', '09:00'], '-t 2026-09-09T09:00'],
		['2026-09-08T09:00:00Z', ['-yy', '09:00'], '-t 2026-09-08T09:00'],
		['2026-09-14T09:00:00Z', ['sep14', '09:00'], '-t 2026-09-14T09:00'],
		['2025-09-14T09:00:00Z', ['2025-09-14', '09:00'], '-t 2025-09-14T09:00']
	];

	test('today the time alone, then -y, -yy, sep14 and the full date of another year — and the argv unchanged', async () => {
		await withDay(async ({ page }) => {
			for (const [iso, face, argv] of days) {
				await pointAt(page, iso);
				await saysPill(page, face);
				assert.deepEqual(await pillFace(page), face, iso);
				assert.equal(await pillText(page), argv, `the argv at ${iso}`);
				// ONE pill, in the cursor's own class.
				assert.equal(await page.locator(`${PILL}.time`).count(), 1, iso);
				assert.equal(await page.locator(PILL).count(), 1, iso);
			}

			// The two sections are divided, and the division is inside the pill.
			await pointAt(page, days[1][0]);
			await saysPill(page, days[1][1]);
			const seam = await page
				.locator(`${PILL}.time button.remove`)
				.nth(1)
				.evaluate((b) => getComputedStyle(b).borderLeftWidth);
			assert.notEqual(seam, '0px', 'the sections are not divided');
		});
	});

	test('the date section alone leaves the time — today implied — and the time section takes the pill', async () => {
		await withDay(async ({ page }) => {
			await pointAt(page, '2026-09-09T09:00:00Z');
			await saysPill(page, ['-y', '09:00']);

			await page.locator(`${PILL}.time button.remove`).first().click();
			await saysPill(page, ['09:00']);
			assert.equal(await pillText(page), '-t 09:00');
			// And the page is pointed where the pill now says: today at 09:00,
			// with the dotted line on today's band and none on yesterday's.
			assert.equal(
				await page.evaluate(() => window.datum.cursor.at().toISOString()),
				'2026-09-10T09:00:00.000Z'
			);
			await page.locator(`${TODAY} line.cursor`).waitFor({ state: 'attached' });
			assert.equal((await lineXs(page, TODAY)).length, 1);

			await page.locator(`${PILL}.time button.remove`).last().click();
			await until(
				() => page.locator(PILL).count(),
				(n) => n === 0
			);
			assert.equal(await pillText(page), null);
			assert.equal(await page.evaluate(() => window.datum.cursor.at()), null);
			await until(
				() => page.locator('line.cursor').count(),
				(n) => n === 0
			);
		});
	});
});

// da-fir4a. On the day the clocks go back, 02:00 to 03:00 is lived twice,
// and a bare `-t 02:30` is a question to the CLI (da-6i7l1). So each says
// its offset, and the entry lands on the instant the page was pointed at,
// unasked. Held to the row the CLI wrote.
describe('a clock time the day reads twice', () => {
	test('Europe/Berlin, 2026-10-25: each 02:30 is logged at its own instant', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				for (const [field, iso, face, argv] of [
					['first', '2026-10-25T00:30:00.000Z', ['02:30+02:00'], '-t 2026-10-25T02:30+02:00'],
					['second', '2026-10-25T01:30:00.000Z', ['02:30+01:00'], '-t 2026-10-25T02:30+01:00']
				]) {
					await pointAt(page, iso);
					await saysPill(page, face);
					assert.equal(await pillText(page), argv);
					assert.match(await barRun(page, `occur ${field}`), /^MOMENT$/);
					const [entry] = (await app.entries()).filter((e) => e.field === field);
					assert.equal(new Date(entry.at.utc).toISOString(), iso, JSON.stringify(entry.at));
				}
			},
			{ clock: Date.UTC(2026, 9, 25, 11, 0, 0), timezone: 'Europe/Berlin' }
		);
	});
});

// da-2s8kq. A time picked before midnight and sent after it is the time
// picked: the pill was spelled once, a bare `-t 23:50` for today, and after
// midnight the CLI read that as the new day's 23:50. The day turning spells
// an absolute selection again, its face gaining the `-y` its argv now says;
// a relative one says nothing of the day and is left as it was.
describe('a time picked before midnight and sent after it', () => {
	const PICKED = '2026-11-07T22:50:00.000Z'; // 23:50 in Berlin
	const AFTER = Date.UTC(2026, 10, 7, 23, 7, 0); // 00:07 on 11-08

	test('the pill gains its date and the entry is logged on the day picked; a range dates both edges; a relative pill is unchanged', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				await pointAt(page, PICKED);
				await saysPill(page, ['23:50']);
				assert.equal(await pillText(page), '-t 23:50');

				await app.clock.set(AFTER);
				await saysPill(page, ['-y', '23:50']);
				assert.equal(await pillText(page), '-t 2026-11-07T23:50');
				assert.equal(await page.evaluate(() => window.datum.cursor.at().toISOString()), PICKED, 'the cursor did not move');
				assert.match(await barRun(page, 'occur coffee'), /^MOMENT$/);
				const [coffee] = (await app.entries()).filter((e) => e.field === 'coffee');
				assert.equal(new Date(coffee.at.utc).toISOString(), PICKED, JSON.stringify(coffee.at));

				// The day strip's range, spelled by its two edges.
				await app.clock.set(AFTER - 12 * 60_000);
				const edges = () =>
					page.evaluate(() =>
						window.datum.bar
							.pills()
							.filter((p) => p.kind === 'time' || p.id === 'cursor-span')
							.map((p) => p.text)
					);
				await page.evaluate((iso) => window.datum.cursor.point({ at: new Date(iso), span: 30, from: 'daystrip' }), PICKED);
				await until(edges, (e) => e.join(' ') === 'start_time=23:20 end_time=23:50');
				await app.clock.set(AFTER);
				await until(edges, (e) => e.join(' ') === 'start_time=2026-11-07T23:20 end_time=2026-11-07T23:50');

				// Relative: five minutes back from whenever it is sent, on any day.
				await app.clock.set(AFTER - 12 * 60_000);
				await page.evaluate(() => window.datum.cursor.point({ rel: 5, from: 'nowview' }));
				await until(() => pillText(page), (t) => t === '-q');
				await app.clock.set(AFTER);
				// The bar's clock reads the same tick the cursor's day is checked on.
				await until(() => page.locator('.stamp .clock').first().textContent(), (t) => t === '00:07:00');
				assert.equal(await pillText(page), '-q');
			},
			{ clock: AFTER - 12 * 60_000, timezone: 'Europe/Berlin' }
		);
	});
});
