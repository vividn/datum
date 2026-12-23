// The collect widget (da-w6437): the fields widget retitled and built for
// logging. vividn, 2026-11-03: «the primary interaction widget on the
// collect pane … this widget really adapts to whatever you're doing».
//
// At rest its fields stand in rows by height, those on in a section of their
// own (collect-rest.test.mjs). Between the now strip and the rows, at rest
// and beside a field's view, the time and duration section (da-us1n1):
// `time −1m −5m · dur 1m 5m`, summing into pills, `time` or `dur` opening its
// options. A tap opens a field in collect's rows: its pill (back, da-dswuc), its
// state and off on the first row; a switch field's states down the rows under it
// (collect-open.test.mjs); its keys
// and `+ data` in a drawer on the far edge (da-igqs2), closed unless a key is
// required or it is dragged open. Every pill it makes is on the input bar too.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { sharedApp, startApp, stopApp, todayAt } from './support/app.mjs';
import { choiceLines, pickOption, rested } from './support/layout.mjs';
import { drag } from './support/press.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const WIDGET = 'section.pane[data-title="collect"]';
const VIEW = `${WIDGET} .bar .collect`;
const BAR_PILLS = '.prompt-bar .pill';
const DRAWER = `${WIDGET} [data-drawer]`;

const SEED = [
	'setup mood --verb switch --states good,bad,meh -k why= -k with=',
	'setup coffee --verb occur',
	'setup work --verb start',
	'occur coffee -t 09:00',
	'occur coffee -t 10:00',
	'occur coffee -t 11:00',
	'occur tea -t 12:00',
	'switch mood bad -t 13:00'
];

const shared = sharedApp({ clock: todayAt(15) });

/**
 * The app seeded, its fields sorted again as on a load, coffee drawn. One
 * click logs a moment or block on its tap (da-gra0z), so a test of the view
 * such a field opens to taps it in 2-click mode (`twoClicks`).
 */
const collect = (fn, { twoClicks = false } = {}) =>
	shared.solo(async (app) => {
		if (twoClicks) await pickOption(app.page, 'bar', 'a tap', 'opens and chooses, 2-click');
		for (const line of SEED) {
			const logged = await app.run(line.split(' '));
			assert.equal(logged.code, 0, `${line}: ${logged.stderr}`);
		}
		await app.redraw();
		// What a load does, and a return to the foreground: `resort`.
		await app.page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')));
		await app.page.locator(`${VIEW} [data-field="coffee"]`).waitFor();
		await fn(app);
	});

/** The center of what `selector` names, on screen. */
const center = (page, selector) =>
	page.locator(selector).first().evaluate((el) => {
		const r = el.getBoundingClientRect();
		return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
	});

/** The pills on the input bar, by kind and what each says, and those the bubbles are (da_utq2we9i, da_soo21fn6). */
const barPills = async (page) => [
	...(await page.locator(BAR_PILLS).evaluateAll((ps) => ps.map((p) => `${[...p.classList].find((c) => c !== 'pill')}:${p.innerText.replace(/[×\s]+$/, '').trim()}`))),
	...(await page.locator(':is([data-time-bubble], [data-dur-bubble]).set').evaluateAll((bs) =>
		bs.flatMap((b) => window.datum.bar.pills().filter((p) => (b.matches('[data-time-bubble]') ? ['time', 'allday'] : ['dur', 'moment']).includes(p.kind)).map((p) => `${p.kind}:${p.sections?.map((s) => s.text).join(' ') ?? p.text}`))
	))
];

/** The time and duration section (da-us1n1), its buttons, and its pill of `kind` (`time`, `dur`). */
const WHEN = `${WIDGET} [data-when]`;
/** The time section opened by its clock, where it is closed, as a reader would (da-iunoo), and done opening (da-qjq60). */
const openWhen = async (page, when = WHEN) => {
	const clock = page.locator(`${when} [data-when-clock][aria-expanded="false"]`);
	if ((await clock.count()) > 0) await clock.click();
	await page.locator(when).evaluate(async (w) => {
		for (let a; (a = w.getAnimations({ subtree: true })).length; ) await Promise.allSettled(a.map((x) => x.finished));
	});
};
/** A part of the section tapped, the section opened by its clock first. */
const tap = async (page, what) => (await openWhen(page), page.locator(`${WHEN} ${what}`).click());
const whenPill = (page, kind) => page.locator(`${WHEN} .pill[data-pill="${kind}"] .said`);
const saysPill = (page, kind, text) =>
	page.waitForFunction(([w, k, t]) => document.querySelector(`${w} .pill[data-pill="${k}"] .said`)?.innerText === t, [WHEN, kind, text]);

describe('collect', () => {
	test('at rest the widget is titled collect, and the field that is on stands in the active section, its state on the strip', async () => {
		await collect(async ({ page }) => {
			// mood was switched to bad: it is on, the others are not (da-lw7ue).
			await page.locator(`${VIEW} .spot.shelf[data-section="active"] [data-field="mood"]`).waitFor();
			await page.locator(`${WIDGET} [data-now-field="mood"]`).waitFor();
			const sections = await page.$$eval(`${VIEW} .spot.shelf`, (spots) => spots.map((s) => s.dataset.section));
			assert.equal(sections.filter((s) => s === 'active').length, 1, JSON.stringify(sections));
		});
	});

	// vividn, 2026-11-05: «Let's not show the timezone field in the collect
	// widget, it is kind of a special field and wouldn't be manually changed»
	// (da-cyq92). `fields --json` says it is datum's own; the other widgets draw it.
	test('the timezone field gets no button and is no choice of the fields menu, and the pictures still draw its band', async () => {
		await collect(async (app) => {
			const { page } = app;
			assert.equal((await app.run(['timezone', 'UTC', '-t', '08:00'])).code, 0);
			await app.redraw();
			await page.locator('section.pane:not([data-title="collect"]) svg [data-field="timezone"]').first().waitFor({ state: 'attached' });
			await page.locator(`${VIEW} [data-field="mood"]`).waitFor();
			assert.equal(await page.locator(`${VIEW} [data-field="timezone"], ${WIDGET} [data-now-field="timezone"]`).count(), 0);
			const choices = await choiceLines(page, 'bar', 'fields');
			assert.ok(choices.some((c) => c.endsWith('coffee')), JSON.stringify(choices));
			assert.ok(!choices.some((c) => c.endsWith('timezone')), JSON.stringify(choices));
		});
	});

	test('a switch field tapped: back on the first row over its states, its keys and + data in a closed drawer on the right a drag opens', async () => {
		await collect(async (app) => {
			const { page } = app;
			await page.locator(`${VIEW} [data-field="mood"]`).click();
			await page.locator(`${VIEW} [data-state="good"]`).waitFor();
			assert.equal(await page.locator(`${VIEW} [data-field]`).count(), 0, 'the fields are still drawn under the view');
			assert.deepEqual(await page.locator(`${VIEW} [data-state]`).evaluateAll((bs) => bs.map((b) => b.dataset.state)), ['good', 'bad', 'meh']);
			const [back, good] = await Promise.all([center(page, `${VIEW} [data-back]`), center(page, `${VIEW} [data-state="good"]`)]);
			// Back before the states, on the first row, and no keys of the view's own.
			assert.ok(back.y < good.y || back.x < good.x, JSON.stringify({ back, good }));
			assert.equal(await page.locator(`${VIEW} [data-key]`).count(), 0);

			// mood's keys are optional: the drawer is closed, its handle on the right edge, its keys out of view.
			assert.equal(await page.locator(DRAWER).getAttribute('data-drawer'), 'closed');
			const [box, handle] = await Promise.all([page.locator(VIEW).boundingBox(), page.locator(`${DRAWER} [data-drawer-handle]`).boundingBox()]);
			assert.ok(Math.abs(handle.x + handle.width - (box.x + box.width)) <= 2, JSON.stringify({ box, handle }));
			assert.ok((await page.locator(`${DRAWER} [data-key="why"]`).boundingBox()).x >= box.x + box.width - 1, 'a closed drawer\'s keys are past the edge');
			// A drag out of the edge opens it.
			const from = { x: handle.x + handle.width / 2, y: handle.y + handle.height / 2 };
			await drag(page, from, { x: from.x - 200, y: from.y });
			await page.locator(`${DRAWER}[data-drawer="open"]`).waitFor();
			// Its swing done: the drawer no longer moved off the edge.
			await page.waitForFunction((s) => new DOMMatrix(getComputedStyle(document.querySelector(s)).transform).m41 === 0, DRAWER);
			assert.deepEqual(await page.locator(`${DRAWER} .panel button`).allInnerTexts(), ['why=', 'with=', '+ data']);
			const why = await page.locator(`${DRAWER} [data-key="why"]`).boundingBox();
			assert.ok(why.x >= box.x && why.x + why.width <= box.x + box.width + 1, JSON.stringify({ box, why }));
			assert.deepEqual(await barPills(page), ['field:mood'], 'the field is a pill on the bar');

			// mood is in `bad`: its chip says so with the CLI's red `!`.
			assert.deepEqual(await page.locator(`${VIEW} [data-state]:has([data-repeat])`).evaluateAll((bs) => bs.map((b) => b.dataset.state)), ['bad']);
			// Red, the pictures' integrity red: yellow is «now»'s (da_28zov822).
			assert.equal(await page.locator(`${VIEW} [data-repeat]`).evaluate((m) => getComputedStyle(m).color), 'rgb(255, 0, 0)');
			// On a red chip, red would vanish: black or white instead.
			assert.equal((await app.run(['setup', 'mood', '--state-color', 'bad=#ff0000'])).code, 0);
			await app.redraw();
			await until(
				() => page.locator(`${VIEW} [data-repeat]`).evaluate((m) => getComputedStyle(m).color),
				(c) => c === 'rgb(255, 255, 255)'
			);

			// A key's chip writes `key=` on the line.
			await page.locator(`${DRAWER} [data-key="why"]`).click();
			await page.waitForFunction(() => document.querySelector('.prompt-bar input')?.value === 'why=');
		});
	});

	test('a field with a required key opens with its drawer open, and a drag back closes it', async () => {
		await collect(async (app) => {
			const { page } = app;
			assert.equal((await app.run(['setup', 'body', '--verb', 'switch', '--states', 'sit,stand', '-k', 'how', '-k', 'note='])).code, 0);
			await app.redraw();
			await page.locator(`${VIEW} [data-field="body"]`).click();
			await page.locator(`${DRAWER}[data-drawer="open"]`).waitFor();
			assert.deepEqual(await page.locator(`${DRAWER} .panel button`).allInnerTexts(), ['how=', 'note=', '+ data']);
			assert.deepEqual(await page.locator(`${DRAWER} .key.required`).allInnerTexts(), ['how=']);
			const handle = await page.locator(`${DRAWER} [data-drawer-handle]`).boundingBox();
			const from = { x: handle.x + handle.width / 2, y: handle.y + handle.height / 2 };
			await drag(page, from, { x: from.x + 200, y: from.y });
			await page.locator(`${DRAWER}[data-drawer="closed"]`).waitFor();
			// Back, and mood, whose keys are optional, opens with it closed.
			await page.locator(`${VIEW} [data-back]`).click();
			await page.locator(`${VIEW} [data-field="mood"]`).click();
			await page.locator(`${VIEW} [data-open-field="mood"]`).waitFor();
			// The drawer settles its side a frame after it mounts (CollectDrawer's
			// requestAnimationFrame), then swings: rested once it has, wherever it went.
			await rested(page, page.locator(DRAWER), { app });
			assert.equal(await page.locator(DRAWER).getAttribute('data-drawer'), 'closed');
		});
	});

	// vividn, 16:07: «1-click»: a state logs at once with the time pills set,
	// and collect is back at rest, the pills spent.
	test('a state tapped logs at once with the time set, and collect is back at rest with no pills', async () => {
		await collect(async (app) => {
			const { page } = app;
			await page.locator(`${VIEW} [data-field="mood"]`).click();
			await tap(page, '[data-earlier="5"]');
			await whenPill(page, 'time').waitFor();
			const seen = await app.spyOnRunner();
			await page.locator(`${VIEW} [data-state="meh"]`).click();
			// The state's own word, which runs `change mood meh` (da-9frv2).
			await page.waitForFunction(() => window.__datumSeen.some((a) => a[0] === 'meh'));
			assert.deepEqual((await seen()).find((a) => a[0] === 'meh'), ['meh', '-q']);
			await page.locator(`${VIEW} [data-field="coffee"]`).waitFor();
			await page.waitForFunction(() => document.querySelectorAll('.prompt-bar .pill').length === 0);
			await app.idle();
			const [row] = JSON.parse((await app.run(['tail', 'mood', '-n', '1', '--json'])).stdout).rows;
			assert.equal(row.state, 'meh');
		});
	});

	// vividn, 2026-11-06 (da-iunoo): «Let's actually hide it by default. But a
	// little clock button in the middle between the fields section and the now
	// secttion, clicking it toggles whether this time panel is open.» And
	// (da-s2hht): «instead, put it right on the boundary line between the now
	// section and the fields section.»
	test('at rest the section is a clock alone on the boundary between the strip and the rows; a tap opens it, kept for the session, and a second closes it', async () => {
		await collect(async ({ page }) => {
			const clock = page.locator(`${WHEN} [data-when-clock]`);
			const parts = page.locator(`${WHEN} [data-part], ${WHEN} button.step`);
			assert.equal(await clock.getAttribute('aria-expanded'), 'false');
			assert.equal(await parts.count(), 0, 'the section is out at rest');
			const [strip, when] = await Promise.all([`${WIDGET} [data-strip]`, WHEN].map((s) => page.locator(s).first().boundingBox()));
			// The field nearest the strip.
			const rows = { x: Math.min(...(await page.locator(`${VIEW} [data-field]`).evaluateAll((bs) => bs.map((b) => b.getBoundingClientRect().x)))) };
			const boundary = strip.x + strip.width;
			const box = await clock.boundingBox();
			const geometry = JSON.stringify({ strip, when, rows, box });
			// On the boundary, half over the strip, at a finger's size, in the middle of the height.
			assert.ok(Math.abs(box.x + box.width / 2 - boundary) <= 2, `the clock is not on the boundary: ${geometry}`);
			assert.ok(box.width >= 24 && box.height >= 24, `the clock is under a finger's 24px: ${geometry}`);
			assert.ok(Math.abs(box.y + box.height / 2 - (when.y + when.height / 2)) <= 2, `the clock is not in the middle: ${geometry}`);
			// No column of its own: the rows start right past the line, by the picture's margin from it (da-tpcw9), the active
			// section's fields a gap further; the clock lies over the strip's picture and the rows' margin alike.
			assert.ok(rows.x > boundary + 1 && rows.x - boundary <= 10 + 6 + 1, `the rows do not start at the strip: ${geometry}`);
			const hit = await clock.evaluate((b) => {
				const r = b.getBoundingClientRect();
				return b.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2));
			});
			assert.ok(hit, 'a press at the clock lands on something else');
			const held = () => page.evaluate(() => Object.values(window.datum.layout.session()).map((s) => s.timeOpen).filter((o) => o !== undefined));

			await clock.click();
			assert.equal(await clock.getAttribute('aria-expanded'), 'true');
			assert.deepEqual(await parts.evaluateAll((bs) => bs.map((b) => b.dataset.part ?? b.innerText)), ['−5m', '−1m', 'time', 'dur', '1m', '5m']);
			assert.deepEqual(await held(), [true]);

			await clock.click();
			await page.locator(`${WHEN} [data-part]`).first().waitFor({ state: 'detached' });
			assert.equal(await parts.count(), 0);
			assert.deepEqual(await held(), [false]);
		});
	});

	// «when you click on time or dur the styling on the panel that opens looks really jarringly off, lots of white».
	test("time's and dur's options are in the page's colors: no input or button there has a light ground", async () => {
		await collect(async ({ page }) => {
			for (const kind of ['time', 'dur']) {
				await tap(page, `[data-part="${kind}"]`);
				const more = page.locator(`${WHEN} [data-when-more~="${kind}"]`);
				await more.waitFor();
				const grounds = await more.locator('input, button').evaluateAll((els) =>
					els.map((el) => {
						const [r, g, b, a = 1] = getComputedStyle(el).backgroundColor.match(/[\d.]+/g).map(Number);
						return { what: el.dataset ? Object.keys(el.dataset).join() : el.tagName, light: (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255, a };
					})
				);
				assert.ok(grounds.length >= (kind === 'time' ? 4 : 2), JSON.stringify(grounds));
				for (const g of grounds) assert.ok(g.a === 0 || g.light < 0.3, `${kind}: ${g.what} has a light ground: ${JSON.stringify(g)}`);
				await tap(page, `[data-part="${kind}"]`);
				await more.waitFor({ state: 'detached' });
			}
		});
	});

	/**
	 * Each triangle of the button `part` names, inside it at its own end (da-t5n4h, over da-c93wz's outside), as
	 * [left, right] gaps in px from its border box's edge.
	 */
	const inside = (page, part) =>
		page.locator(`${WHEN} ${part}`).evaluate((b) => {
			const box = (b.closest('.pill') ?? b).getBoundingClientRect();
			const [l, r] = ['left', 'right'].map((at) => b.querySelector(`[data-drags="${at}"]`)?.getBoundingClientRect());
			return [l ? l.left - box.left : null, r ? box.right - r.right : null];
		});
	const isInside = (gaps, what) => assert.ok(gaps.every((g) => g !== null && g >= 0 && g < 8), `${what}: a triangle is not just inside its end: ${JSON.stringify(gaps)}`);

	// «add a little triangle arrow to the time and dur buttons so that you know you
	// can drag them. Allow dragging them left and right, even when there is nothing yet selected»,
	// and (da-t5n4h, vividn, 2026-12-04) «on the time and dur handles, move the arrows inside the button so that the button is self contained».
	test('time and dur wear a triangle inside each end, and a drag on either with no pill makes one: a time from now, a length', async () => {
		await collect(async ({ page }) => {
			await openWhen(page);
			for (const kind of ['time', 'dur']) isInside(await inside(page, `[data-part="${kind}"]`), kind);
			assert.deepEqual(await barPills(page), []);

			const from = await center(page, `${WHEN} [data-part="time"]`);
			await drag(page, from, { x: from.x - 40, y: from.y });
			await whenPill(page, 'time').waitFor();
			const at = await page.evaluate(() => +window.datum.cursor.at());
			assert.ok(at < todayAt(15), `the drag left chose ${new Date(at).toISOString()}, not a time before now`);
			assert.equal(await page.locator(`${WHEN} [data-when-more]`).count(), 0, 'the drag opened the options');
			isInside(await inside(page, '.pill[data-pill="time"] .said'), 'the time pill');
			// The word the drag began on is gone under it, the pill in its place (canary on #1792): the drag
			// ended at its lift, so the mouse passing over the pill after, no button down, moves nothing.
			const pill = await whenPill(page, 'time').boundingBox();
			for (let x = pill.x - 30; x <= pill.x + pill.width + 30; x += 6) await page.mouse.move(x, pill.y + pill.height / 2);
			assert.equal(await page.evaluate(() => +window.datum.cursor.at()), at, 'a move with no button down dragged the pill');

			const dur = await center(page, `${WHEN} [data-part="dur"]`);
			await drag(page, dur, { x: dur.x - 40, y: dur.y });
			await whenPill(page, 'dur').waitFor();
			assert.match(await whenPill(page, 'dur').innerText(), /^\d+m$/);
			assert.ok((await barPills(page)).some((p) => p.startsWith('dur:')), JSON.stringify(await barPills(page)));
			assert.equal(await page.locator(`${WHEN} [data-when-more]`).count(), 0, 'the drag opened the options');
		});
	});

	// da-w4rrn: a drag over the section from a press its buttons missed leaves a selection running past it,
	// and the browser took the next press on time as a drag of that selection, cancelling the jog.
	test('a selection running over the section takes no drag of its own: time dragged still makes a time', async () => {
		await collect(async ({ page }) => {
			await openWhen(page);
			const from = await center(page, `${WHEN} [data-part="time"]`);
			// What CI's drag left: from collect's strip to the input bar, the section between them.
			const selected = await page.evaluate((strip) => {
				const [a, b] = [document.querySelector(strip), document.querySelector('.prompt-bar')];
				getSelection().setBaseAndExtent(a, 0, b, b.childNodes.length);
				return getSelection().type;
			}, `${WIDGET} [data-strip]`);
			assert.equal(selected, 'Range');
			try {
				// A mouse's steps, under the slop at first: the browser's drag of the selection begins before the jog does.
				await page.mouse.move(from.x, from.y);
				await page.mouse.down();
				await page.mouse.move(from.x - 40, from.y, { steps: 20 });
				await page.mouse.up();
				await whenPill(page, 'time').waitFor();
				assert.ok((await page.evaluate(() => +window.datum.cursor.at())) < todayAt(15), 'the drag left chose no time before now');
			} finally {
				await page.evaluate(() => getSelection().removeAllRanges());
			}
		});
	});

	// da-vvo03, vividn, 2026-11-09: once `dur=+5` is accepted, «then we can start allowing dragging dur to the right nicely».
	test('dur dragged right is a length forward from the time, +Nm and dur=+N, stored so; back left through none it ends there again', async () => {
		await collect(async (app) => {
			const { page } = app;
			await tap(page, '[data-earlier="5"]');
			await saysPill(page, 'time', '−5m');
			const minutes = async () => Number((await whenPill(page, 'dur').innerText()).match(/^\+?(\d+)m$/)?.[1]);

			const dur = await center(page, `${WHEN} [data-part="dur"]`);
			await drag(page, dur, { x: dur.x + 40, y: dur.y });
			await page.waitForFunction((w) => /^\+\d+m$/.test(document.querySelector(`${w} .pill[data-pill="dur"] .said`)?.innerText ?? ''), WHEN);
			const ahead = await minutes();
			assert.ok(ahead > 1, `a 40px drag right: ${ahead}`);
			assert.equal(await page.evaluate(() => window.datum.cursor.of()?.ahead), true);
			assert.equal(await whenPill(page, 'dur').locator('svg.length-arrow.ahead').count(), 1, 'the arrow points forward');
			assert.ok((await barPills(page)).includes(`dur:+${ahead}m`), JSON.stringify(await barPills(page)));

			// Back left from the pill, past none: a length ending at the time, as before.
			const pill = await center(page, `${WHEN} .pill[data-pill="dur"] .said`);
			await drag(page, pill, { x: pill.x - 80, y: pill.y });
			await page.waitForFunction((w) => /^\d+m$/.test(document.querySelector(`${w} .pill[data-pill="dur"] .said`)?.innerText ?? ''), WHEN);
			assert.ok(!(await page.evaluate(() => window.datum.cursor.of()?.ahead)), 'still ahead after crossing none');
			assert.equal(await whenPill(page, 'dur').locator('svg.length-arrow:not(.ahead)').count(), 1);

			// Right again, and logged: the block runs from 14:55 forward.
			const back = await center(page, `${WHEN} .pill[data-pill="dur"] .said`);
			await drag(page, back, { x: back.x + 120, y: back.y });
			await page.waitForFunction((w) => /^\+\d+m$/.test(document.querySelector(`${w} .pill[data-pill="dur"] .said`)?.innerText ?? ''), WHEN);
			const n = await minutes();
			const seen = await app.spyOnRunner();
			await page.locator(`${VIEW} [data-field="work"]`).click();
			await page.waitForFunction(() => window.__datumSeen.some((a) => a.includes('work')));
			const line = (await seen()).find((a) => a.includes('work') && !a.includes('--dry-run'));
			assert.ok(line.includes(`dur=+${n}m`), JSON.stringify(line));
			await app.idle();
			const work = (await app.entries()).filter((e) => e.field === 'work').at(-1);
			assert.equal(work?.dur, `PT${n}M`, JSON.stringify(work));
			assert.equal(Date.parse(work.at.utc), todayAt(14, 55 + n), JSON.stringify(work.at));
		});
	});

	// «space out the buttons a little more in this time section. right now they overlap some».
	test('no two of the section\'s buttons meet, at any height: a column and a row', async () => {
		await collect(async ({ page }) => {
			await tap(page, '[data-earlier="5"]');
			await tap(page, '[data-longer="5"]');
			await whenPill(page, 'dur').waitFor();
			const seen = new Set();
			for (const h of [36, 47, 48, 64, 80, 100, 111, 112, 120, 150, 163, 180, 220, 255, 271, 272, 320, 420]) {
				const m = await page.locator(WHEN).evaluate(async (when, h) => {
					when.style.bottom = 'auto';
					when.style.height = `${h}px`;
					await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(done, 80))));
					for (let a; (a = when.getAnimations({ subtree: true })).length; ) await Promise.allSettled(a.map((x) => x.finished));
					const column = when.querySelector('.column');
					// The clock stands over the column's gap, outside it (da-qjq60), its words by it (da-34v9m); with a time chosen it is the × (da-t5n4h).
					const by = [...when.querySelectorAll('[data-when-clock], [data-when-label]')];
					// A button's triangles are inside it (da-t5n4h): its own box holds them.
					const boxes = [...column.querySelectorAll('button'), ...by].flatMap((b) => {
						const r = b.getBoundingClientRect();
						const pill = b.closest('.pill')?.dataset.pill;
						return r.width ? [{ b: b.dataset.part ?? b.dataset.whenLabel ?? b.getAttribute('aria-label') ?? b.innerText, pill, l: r.left, r: r.right, t: r.top, d: r.bottom }] : [];
					});
					const c = column.getBoundingClientRect();
					const past = [...column.querySelectorAll('*')].filter((e) => { const r = e.getBoundingClientRect(); return r.right > c.right - 2.4 + 0.5 || r.left < c.left + 2.4 - 0.5; }).map((e) => `${e.tagName}.${e.className.baseVal ?? e.className}:${Math.round(e.getBoundingClientRect().left - c.left)}-${Math.round(e.getBoundingClientRect().right - c.left)}`);
					return { need: `${column.scrollWidth}×${column.scrollHeight} in ${column.clientWidth}×${column.clientHeight} ${past.join(' ')}`, mode: when.classList.contains('row') ? 'row' : 'column', boxes, scrolls: column.scrollHeight > column.clientHeight + 1 || column.scrollWidth > column.clientWidth + 1, column: { l: c.left, r: c.right, t: c.top, d: c.bottom } };
				}, h);
				seen.add(m.mode);
				const say = `${h}px, ${m.mode}: ${JSON.stringify(m.boxes)}`;
				// Six buttons, the clock, and its two words where the height has room for them.
				assert.equal(m.boxes.length, h < 48 ? 7 : 9, say);
				for (const [i, a] of m.boxes.entries())
					for (const b of m.boxes.slice(i + 1).filter((b) => !a.pill || b.pill !== a.pill)) assert.ok(a.r <= b.l || b.r <= a.l || a.d <= b.t || b.d <= a.t, `${a.b} meets ${b.b} at ${say}`);
				assert.ok(!m.scrolls, `${h}px, ${m.mode}: the section scrolls, ${m.need}`);
			}
			// No halves side by side: a column down to the row's height, scrolling under its clock where it is the taller (da-z8dmg).
			assert.deepEqual([...seen].sort(), ['column', 'row']);
		});
	});

	// vividn, 2026-11-05: «clicking -1m, -5m, 1m or 5m doesn't expand the
	// section either, it changes the dur or time button to be the time or dur
	// pill, and keeps summing up. Also updates the nowview with the proper selection».
	test('−1m then −5m is a −6m time pill, the selection six minutes back, and the section stays closed', async () => {
		await collect(async ({ page }) => {
			await openWhen(page);
			assert.equal(await page.locator(`${WHEN} [data-part="time"]`).getAttribute('aria-label'), 'time');
			await tap(page, '[data-earlier="1"]');
			await saysPill(page, 'time', '−1m');
			await tap(page, '[data-earlier="5"]');
			await saysPill(page, 'time', '−6m');
			assert.deepEqual(await barPills(page), ['time:-t -6']);
			assert.equal(await page.evaluate(() => window.datum.cursor.at()?.toISOString()), new Date(todayAt(14, 54)).toISOString());
			await page.locator('section.pane[data-title="nowview"] line.cursor').waitFor({ state: 'attached' });
			assert.equal(await page.locator(`${WHEN} [data-when-more]`).count(), 0, 'the section opened');
		});
	});

	test('1m then 5m is a 6m dur pill, and −m in its options replaces it', async () => {
		await collect(async ({ page }) => {
			await tap(page, '[data-longer="1"]');
			await tap(page, '[data-longer="5"]');
			await saysPill(page, 'dur', '6m');
			assert.equal(await whenPill(page, 'dur').locator('svg.length-arrow').count(), 1, 'the length wears no arrow');
			assert.deepEqual(await barPills(page), ['dur:6m']);
			assert.equal(await page.locator(`${WHEN} [data-when-more]`).count(), 0, 'the section opened');

			await whenPill(page, 'dur').click();
			await tap(page, '[data-more="dur"] [data-moment]');
			await saysPill(page, 'dur', '−m');
			assert.deepEqual(await barPills(page), ['moment:-m']);
			await tap(page, '[data-longer="5"]');
			await saysPill(page, 'dur', '5m');
			assert.deepEqual(await barPills(page), ['dur:5m']);
		});
	});

	// da-c93wz: «remove the (x) button on the time and dur buttons, it is a bit ugly».
	test('a pill is one button: no × on it, its label whole', async () => {
		await collect(async ({ page }) => {
			await tap(page, '[data-earlier="1"]');
			await tap(page, '[data-earlier="5"]');
			await saysPill(page, 'time', '−6m');
			await tap(page, '[data-longer="1"]');
			await tap(page, '[data-longer="5"]');
			await saysPill(page, 'dur', '6m');
			for (const kind of ['time', 'dur']) {
				const pill = page.locator(`${WHEN} .pill[data-pill="${kind}"]`);
				assert.equal(await pill.locator('button').count(), 1, `${kind}: a second button on the pill`);
				assert.ok(!(await pill.innerText()).includes('×'), `${kind}: the pill says ×`);
			}
		});
	});

	test('a tap on time opens its options, a time typed in its picker and all day among them, and a drag closes it', async () => {
		await collect(async ({ page }) => {
			await tap(page, '[data-part="time"]');
			const more = page.locator(`${WHEN} [data-when-more~="time"]`);
			await more.waitFor();
			await more.locator('[data-pick-time]').click();
			await page.locator('dialog[data-time-picker] [data-picker-typed]').fill('9:15am');
			await page.locator('dialog[data-time-picker] [data-picker-typed]').press('Enter');
			await page.locator('dialog[data-time-picker]').waitFor({ state: 'detached' });
			await saysPill(page, 'time', '09:15');
			assert.equal(await page.evaluate(() => window.datum.cursor.at()?.toISOString()), new Date(todayAt(9, 15)).toISOString());
			await more.locator('[data-allday]').click();
			await saysPill(page, 'time', '09:15 -D');
			assert.deepEqual((await barPills(page)).sort(), ['allday:-D', 'time:09:15']);

			// A drag toward the strip closes it, the pills kept.
			const box = await more.boundingBox();
			const [x, y] = [box.x + box.width / 2, box.y + box.height - 8];
			await page.mouse.move(x, y);
			await page.mouse.down();
			for (let dx = 10; dx <= 60; dx += 10) await page.mouse.move(x - dx, y);
			await page.mouse.up();
			await more.waitFor({ state: 'detached' });
			assert.deepEqual((await barPills(page)).sort(), ['allday:-D', 'time:09:15']);
		});
	});

	// vremya on #1769: Escape takes the options in before the field's view under them.
	test('with a field open and the time options out, Escape closes the options, and a second the view', async () => {
		await collect(async ({ page }) => {
			// Opened by a hold, which a right click is: in 1-click mode a tap would log it.
			await page.locator(`${VIEW} [data-field="coffee"]`).click({ button: 'right' });
			await page.locator(`${VIEW} [data-open-field="coffee"]`).waitFor();
			await tap(page, '[data-part="time"]');
			const more = page.locator(`${WHEN} [data-when-more~="time"]`);
			await more.waitFor();
			await page.keyboard.press('Escape');
			await more.waitFor({ state: 'detached' });
			assert.equal(await page.locator(`${VIEW} [data-open-field="coffee"]`).count(), 1, 'Escape closed the view under the options');
			await page.keyboard.press('Escape');
			await page.locator(`${VIEW} [data-open-field]`).waitFor({ state: 'detached' });
			await page.locator(`${VIEW} [data-field="coffee"]`).waitFor();
		});
	});

	// vremya on #1769: a press dragged out of the options and lifted outside
	// them is over; the mouse passing across them after, no button down, is no drag.
	test('a press dragged out of the options and lifted outside them leaves no drag behind', async () => {
		await collect(async ({ page }) => {
			await tap(page, '[data-part="time"]');
			const more = page.locator(`${WHEN} [data-when-more~="time"]`);
			await more.waitFor();
			const box = await more.boundingBox();
			const y = box.y + box.height - 8;
			await page.mouse.move(box.x + box.width / 2, y);
			await page.mouse.down();
			for (let x = box.x + box.width / 2; x <= box.x + box.width + 60; x += 10) await page.mouse.move(x, y);
			await page.mouse.up();
			for (let x = box.x + box.width - 4; x >= box.x + 4; x -= 10) await page.mouse.move(x, y);
			// A close would be the moves' flush: rested on the section, which outlives the options.
			await rested(page, page.locator(WHEN));
			assert.equal(await more.count(), 1, 'a move with no button down closed the options');
		});
	});

	// vremya on #1769: a typed length is read as the CLI reads `dur=`.
	test("a typed length is the CLI's reading: 1.5h is 1h30m, and 1h30 is refused", async () => {
		await collect(async ({ page }) => {
			await tap(page, '[data-part="dur"]');
			const typed = page.locator(`${WHEN} [data-more="dur"] [data-type-dur]`);
			await typed.fill('1.5h');
			await typed.press('Enter');
			await saysPill(page, 'dur', '1h30m');
			await typed.fill('1h30');
			await typed.press('Enter');
			await page.waitForFunction((s) => document.querySelector(s)?.getAttribute('aria-invalid') === 'true', `${WHEN} [data-type-dur]`);
			assert.equal(await whenPill(page, 'dur').innerText(), '1h30m', 'the refused length changed it');
		});
	});

	// da-klpoj: a typed `+` is the line's `dur=+5m`, a length forward from the time, not dropped.
	test('a length typed +5m runs forward from the time, +5m and dur=+5m; typed 5m ends at it again', async () => {
		await collect(async (app) => {
			const { page } = app;
			await tap(page, '[data-earlier="5"]');
			await saysPill(page, 'time', '−5m');
			await tap(page, '[data-part="dur"]');
			const typed = page.locator(`${WHEN} [data-more="dur"] [data-type-dur]`);
			await typed.fill('5m');
			await typed.press('Enter');
			await saysPill(page, 'dur', '5m');
			assert.ok(!(await page.evaluate(() => window.datum.cursor.of()?.ahead)), 'typed 5m runs forward');
			await typed.fill('+5m');
			await typed.press('Enter');
			await saysPill(page, 'dur', '+5m');
			assert.equal(await page.evaluate(() => window.datum.cursor.of()?.ahead), true);
			assert.equal(await whenPill(page, 'dur').locator('svg.length-arrow.ahead').count(), 1, 'the arrow points forward');
			await tap(page, '[data-part="dur"]');
			await page.locator(`${WHEN} [data-when-more]`).waitFor({ state: 'detached' });
			const seen = await app.spyOnRunner();
			await page.locator(`${VIEW} [data-field="work"]`).click();
			await page.waitForFunction(() => window.__datumSeen.some((a) => a.includes('work')));
			const line = (await seen()).find((a) => a.includes('work') && !a.includes('--dry-run'));
			assert.ok(line.includes('dur=+5m'), JSON.stringify(line));
			await app.idle();
			const work = (await app.entries()).filter((e) => e.field === 'work').at(-1);
			assert.equal(work?.dur, 'PT5M', JSON.stringify(work));
			assert.equal(Date.parse(work.at.utc), todayAt(15, 0), JSON.stringify(work.at));
		});
	});

	test('a moment tapped with the time pill logs six minutes back', async () => {
		await collect(async (app) => {
			const { page } = app;
			await tap(page, '[data-earlier="1"]');
			await tap(page, '[data-earlier="5"]');
			await saysPill(page, 'time', '−6m');
			const seen = await app.spyOnRunner();
			await page.locator(`${VIEW} [data-field="coffee"]`).click();
			// The field's own word, which runs `moment coffee` (da-9frv2).
			await page.waitForFunction(() => window.__datumSeen.some((a) => a[0] === 'coffee'));
			assert.deepEqual((await seen()).find((a) => a[0] === 'coffee'), ['coffee', '-t', '-6']);
			await page.waitForFunction(() => document.querySelectorAll('.prompt-bar .pill').length === 0);
			await app.idle();
			const ats = (await app.entries()).filter((e) => e.field === 'coffee').map((e) => Date.parse(e.at.utc));
			assert.ok(ats.includes(todayAt(14, 54)), JSON.stringify(ats));
		});
	});

	test('back takes the field and the pills made since the tap, and keeps a time pill already there', async () => {
		await collect(async ({ page }) => {
			// A −5m made in one field's view, its field's pill then taken off the
			// bar: the view closes and the −5m stays, made before the next tap.
			await page.locator(`${VIEW} [data-field="coffee"]`).click();
			await tap(page, '[data-earlier="5"]');
			await whenPill(page, 'time').waitFor();
			await page.locator(`${BAR_PILLS}.field button.remove`).click();
			await page.locator(`${VIEW} [data-field="mood"]`).waitFor();
			assert.deepEqual(await barPills(page), ['time:-q']);

			await page.locator(`${VIEW} [data-field="mood"]`).click();
			await tap(page, '[data-earlier="5"]');
			await tap(page, '[data-part="dur"]');
			await tap(page, '[data-more="dur"] [data-moment]');
			await saysPill(page, 'time', '−10m');
			assert.deepEqual((await barPills(page)).sort(), ['field:mood', 'moment:-m', 'time:-qq']);
			// Its options closed again, as a second tap on dur does.
			await tap(page, '.pill[data-pill="dur"] .said');
			await page.locator(`${WHEN} [data-when-more]`).waitFor({ state: 'detached' });

			await page.locator(`${VIEW} [data-back]`).click();
			await page.locator(`${VIEW} [data-field="coffee"]`).waitFor();
			assert.deepEqual(await barPills(page), ['time:-q']);
		}, { twoClicks: true });
	});

	test("a field's view has no time parts at its top, the section standing beside it", async () => {
		await collect(async ({ page }) => {
			await page.locator(`${VIEW} [data-field="coffee"]`).click();
			await page.locator(`${VIEW} [data-open-field="coffee"]`).waitFor();
			assert.equal(await page.locator(`${VIEW} [data-state]`).count(), 0);
			// A moment has no off: its pill, which is back (da-dswuc), alone on the first row.
			assert.deepEqual(await page.locator(`${VIEW} .spot.open[data-role="head"] button`).allInnerTexts(), ['coffee\n×']);
			assert.equal(await page.locator(`${VIEW} .spot.open[data-role="head"] .pill.field button`).count(), 1);
			assert.deepEqual(await page.locator(`${DRAWER} .panel button`).allInnerTexts(), ['+ data']);
			// A moment has no length to give: the dur half is off beside it.
			await openWhen(page);
			for (const at of ['[data-part="dur"]', '[data-longer="1"]', '[data-longer="5"]']) assert.ok(await page.locator(`${WHEN} ${at}`).isDisabled(), at);
			// The section, between the strip and the view.
			// The view stands past the section once its width is measured, a frame after it opens: waited for, not raced.
			const boxes = () => Promise.all([`${WIDGET} [data-strip]`, WHEN, VIEW].map((s) => page.locator(s).first().boundingBox()));
			await until(boxes, ([strip, when, view]) => strip.x + strip.width <= when.x + 1 && when.x + when.width <= view.x + 1);
		}, { twoClicks: true });
	});

	// da-xdz73. vividn, 2026-11-03: «if you select an hid pill, it could show
	// information about this individual datum … no need to show by metadata
	// here, just the data / put a -A button which toggles showing all the data».
	describe('an entry selected', () => {
		const ENTRY = `${VIEW}[data-entry]`;
		/** mood's entry, `why=tired`, selected by a tap on its tail row. */
		const selected = (fn, data = ['why=tired']) =>
			collect(async (app) => {
				const logged = await app.run(['switch', 'mood', 'good', ...data, '-t', '14:00']);
				assert.equal(logged.code, 0, logged.stderr);
				await app.redraw();
				const [{ hid }] = JSON.parse((await app.run(['tail', 'mood', '-n', '1', '--json'])).stdout).rows;
				await app.page.locator(`section[data-title="tail"] tbody tr[data-hid^="${hid.slice(0, 5)}"]`).click();
				await app.page.locator(`${ENTRY} [data-row="why"]`).waitFor();
				await fn(app, hid);
			});
		const rows = (page) => page.locator(`${ENTRY} [data-row]`).evaluateAll((rs) => rs.map((r) => r.dataset.row));

		test('a tail row selected shows its entry: field and time, then its keys and values, and no metadata', async () => {
			await selected(async ({ page }) => {
				assert.match(await page.locator(`${ENTRY} .title`).innerText(), /mood\s*good\s*14:00/);
				assert.equal(await page.locator(`${ENTRY} [data-row="why"]`).innerText(), 'why\ntired');
				assert.deepEqual(await rows(page), ['why']);
			});
		});

		test('−A shows the metadata too, and a second tap hides it', async () => {
			await selected(async ({ page }, hid) => {
				await page.locator(`${ENTRY} [data-all]`).click();
				await page.locator(`${ENTRY} [data-row="hid"]`).waitFor();
				assert.equal(await page.locator(`${ENTRY} [data-row="hid"] dd`).innerText(), hid);
				for (const key of ['why', 'slug', 'create_time', 'raw_input']) assert.ok((await rows(page)).includes(key), key);
				await page.locator(`${ENTRY} [data-all]`).click();
				await page.locator(`${ENTRY} [data-row="hid"]`).waitFor({ state: 'detached' });
				assert.deepEqual(await rows(page), ['why']);
			});
		});

		test('−A shows a data key named as a column beside the column', async () => {
			await selected(
				async (app, hid) => {
					await app.page.locator(`${ENTRY} [data-all]`).click();
					await app.page.locator(`${ENTRY} [data-row="hid"]`).waitFor();
					const slugs = await app.page.locator(`${ENTRY} [data-row="slug"] dd`).allInnerTexts();
					assert.equal(slugs.length, 2, `slugs: ${slugs}`);
					assert.equal(slugs[0], 'mine');
					assert.equal(await app.page.locator(`${ENTRY} [data-row="hid"] dd`).innerText(), hid);
					assert.deepEqual(app.errors, []);
				},
				['why=tired', 'slug=mine']
			);
		});

		test('back clears the entry pill and returns to the fields', async () => {
			await selected(async ({ page }) => {
				assert.equal(await page.locator(`${BAR_PILLS}.hid`).count(), 1);
				await page.locator(`${ENTRY} [data-back]`).click();
				await page.locator(`${VIEW} [data-field="coffee"]`).waitFor();
				assert.equal(await page.locator(ENTRY).count(), 0);
				assert.equal(await page.locator(`${BAR_PILLS}.hid`).count(), 0);
			});
		});

		// da_3rz5cjnp. vividn, 2026-12-10: «if you have a field selected and then you tap an entry in the tail,
		// the collect widget should change to show the entry view, right now it stays on the field view».
		test('with a field open, a tail row tapped shows its entry, and back from it the field again', async () => {
			await collect(async (app) => {
				const { page } = app;
				assert.equal((await app.run(['switch', 'mood', 'good', 'why=tired', '-t', '14:00'])).code, 0);
				await app.redraw();
				const [{ hid }] = JSON.parse((await app.run(['tail', 'mood', '-n', '1', '--json'])).stdout).rows;
				await page.locator(`${VIEW} [data-field="mood"]`).click();
				await page.locator(`${VIEW} [data-open-field="mood"]`).waitFor();
				await page.locator(`section[data-title="tail"] tbody tr[data-hid^="${hid.slice(0, 5)}"]`).click();
				await page.locator(`${ENTRY} [data-card="${hid}"]`).waitFor();
				assert.equal(await page.locator(`${VIEW} [data-open-field]`).count(), 0, 'the field view gave way');
				assert.deepEqual((await barPills(page)).map((p) => p.split(':')[0]).sort(), ['field', 'hid']);
				await page.locator(`${ENTRY} [data-back]`).click();
				await page.locator(`${VIEW} [data-open-field="mood"]`).waitFor();
			});
		});

		// da-ffwmw. vividn, 2026-11-07: «the occur time in the entry view of the
		// collect widget should also be a link which adds that as a time pill. the
		// field should also be a link which changes to the field pill».
		test('its field is a link: the entry pill becomes the field pill, and collect opens the field', async () => {
			await selected(async ({ page }) => {
				await page.locator(`${ENTRY} [data-entry-field]`).click();
				await page.locator(`${VIEW} [data-open-field="mood"]`).waitFor();
				assert.equal(await page.locator(ENTRY).count(), 0);
				assert.deepEqual(await barPills(page), ['field:mood']);
			});
		});

		test('its time is a link: a period\'s time pill is its end, to the second, and the next entry is logged at it', async () => {
			await selected(async (app) => {
				const { page } = app;
				// A period ending at 14:20:30, selected in mood's place.
				assert.equal((await app.run(['start', 'work', '20m', '-t', '14:20:30'])).code, 0);
				await app.redraw();
				const [work] = JSON.parse((await app.run(['tail', 'work', '-n', '1', '--json'])).stdout).rows;
				await page.locator(`section[data-title="tail"] tbody tr[data-hid^="${work.hid.slice(0, 5)}"]`).click();
				// Its own card: the box takes the new hid at once, and draws mood's card until work's is read (da-uznbv).
				await page.locator(`${ENTRY} [data-card="${work.hid}"] [data-entry-time]`).click();
				await page.waitForFunction(() => document.querySelector('[data-time-bubble].set')?.innerText.includes('14:20:30'));
				// da_bmvqth5y: the entry is let go, the time alone kept; a coffee tap logs at once with it.
				await page.locator(ENTRY).waitFor({ state: 'detached' });
				assert.deepEqual((await barPills(page)).map((p) => p.split(':')[0]), ['time']);
				await page.locator(`${VIEW} [data-field="coffee"]`).click();
				await page.waitForFunction(() => document.querySelectorAll('.prompt-bar .pill').length === 0);
				await app.idle();
				const [coffee] = JSON.parse((await app.run(['tail', 'coffee', '-n', '1', '--json'])).stdout).rows;
				assert.equal(typeof work.time, 'string', 'a tail row carries its instant as time');
				assert.equal(coffee.time, work.time);
			});
		});

		// da_bmvqth5y. vividn, 2026-12-10: «deselect the entry and switch to just having the time (unless the entry pill is locked)».
		test('its time tapped with the entry pill locked keeps the entry selected beside the time', async () => {
			await selected(async ({ page }, hid) => {
				await page.locator('.prompt-bar .pill.hid button.remove').first().click({ button: 'right' });
				await page.waitForFunction(() => window.datum.bar.pills().find((p) => p.kind === 'hid')?.locked);
				await page.locator(`${ENTRY} [data-entry-time]`).click();
				await page.locator('[data-time-bubble].set').waitFor();
				assert.deepEqual((await barPills(page)).map((p) => p.split(':')[0]).sort(), ['hid', 'time']);
				assert.equal(await page.locator(`${ENTRY} [data-card="${hid}"]`).count(), 1, 'the card still shows');
			});
		});

		// da-awikb. vividn, 2026-11-15: «keep the clock button and openable time
		// section when you have data entry selected so that you can do relative
		// retime operations easily».
		test('the time section stays beside the cards, and −5m on the bar beside the hid retimes the entry 5 minutes earlier', async () => {
			await selected(async (app, hid) => {
				const { page } = app;
				await page.locator(`${WHEN} [data-when-clock]`).waitFor();
				await tap(page, '[data-earlier="5"]');
				await saysPill(page, 'time', '−5m');
				assert.equal(await page.locator(`${ENTRY} [data-card="${hid}"]`).count(), 1, 'the cards still show');
				assert.deepEqual((await barPills(page)).map((p) => p.split(':')[0]).sort(), ['hid', 'time']);
				const seen = await app.spyOnRunner();
				const input = page.locator('.prompt-bar input');
				await input.fill('retime');
				await input.press('Enter');
				await page.waitForFunction(() => window.__datumSeen.some((a) => a[0] === 'retime'));
				const ran = (await seen()).find((a) => a[0] === 'retime' && !a.includes('--dry-run'));
				// −5m is the CLI's `-q`, which `retime -r` reads from the entry's own time (da-1f9d5).
				assert.deepEqual(ran, ['retime', hid, '-r', '-q']);
				await app.idle();
				const [entry] = JSON.parse((await app.run(['tail', 'mood', '-n', '1', '--json'])).stdout).rows;
				assert.equal(entry.hid, hid);
				assert.equal(Date.parse(entry.time), todayAt(13, 55));
			});
		});

		// da_gtrprfpc. vividn, 2026-12-10: «if you have an entry selected, and then use the time nudger, it
		// should then use a -rt pill so that the entry is adjusted according to its current placement».
		test('time dragged beside the hid is a shift, and retime moves the entry by it from its own time', async () => {
			await selected(async (app, hid) => {
				const { page } = app;
				const [was] = JSON.parse((await app.run(['tail', 'mood', '-n', '1', '--json'])).stdout).rows;
				await openWhen(page);
				const from = await center(page, `${WHEN} [data-part="time"]`);
				await drag(page, from, { x: from.x - 40, y: from.y });
				await whenPill(page, 'time').waitFor();
				const by = await page.evaluate(() => window.datum.cursor.of().rel);
				assert.ok(by > 0, `the drag left made no shift back: ${by}`);
				const seen = await app.spyOnRunner();
				const input = page.locator('.prompt-bar input');
				await input.fill('retime');
				await input.press('Enter');
				await page.waitForFunction(() => window.__datumSeen.some((a) => a[0] === 'retime'));
				const ran = (await seen()).find((a) => a[0] === 'retime' && !a.includes('--dry-run'));
				assert.deepEqual(ran.slice(0, 3), ['retime', hid, '-r']);
				await app.idle();
				const [entry] = JSON.parse((await app.run(['tail', 'mood', '-n', '1', '--json'])).stdout).rows;
				assert.equal(entry.hid, hid);
				assert.equal(Date.parse(entry.time), Date.parse(was.time) - by * 60_000);
			});
		});

		test('a field with no button of its own, as timezone, is named as text and no link', async () => {
			await selected(async (app) => {
				assert.equal((await app.run(['switch', 'timezone', 'Etc/UTC', '-t', '14:30'])).code, 0);
				await app.redraw();
				const [tz] = JSON.parse((await app.run(['tail', 'timezone', '-n', '1', '--json'])).stdout).rows;
				await app.page.locator(`section[data-title="tail"] tbody tr[data-hid^="${tz.hid.slice(0, 5)}"]`).click();
				// The hid is on the card at once, its entry read after it.
				await app.page.locator(`${ENTRY} .title .name`, { hasText: 'timezone' }).waitFor();
				assert.equal(await app.page.locator(`${ENTRY} [data-entry-field]`).count(), 0);
			});
		});

		// da-ug56t. vividn, 2026-11-07: «if there are multiple entries selected
		// show all of them (in chronological order). still show the now section
		// even when the entry view is open».
		test('several selected, each has its card, oldest first whatever the order they were picked in', async () => {
			await selected(async (app, mood) => {
				const { page } = app;
				// tail's rows oldest first: coffee's 09:00, 10:00, 11:00.
				const coffee = JSON.parse((await app.run(['tail', 'coffee', '-n', '3', '--json'])).stdout).rows;
				// mood's at 14:00 first, then coffee's 11:00, then its 09:00.
				for (const { hid } of [coffee[2], coffee[0]]) {
					await page.locator(`section[data-title="tail"] tbody tr[data-hid^="${hid.slice(0, 5)}"]`).click({ modifiers: ['Control'] });
				}
				await until(
					() => page.locator(`${ENTRY} [data-card]`).count(),
					(n) => n === 3
				);
				assert.deepEqual(await page.locator(`${ENTRY} [data-entry-time]`).allInnerTexts(), ['09:00', '11:00', '14:00']);
				assert.equal(await page.locator(`${ENTRY} [data-card]`).last().getAttribute('data-card'), mood);
				// Each card's −A is its own.
				await page.locator(`${ENTRY} [data-card="${mood}"] [data-all]`).click();
				await page.locator(`${ENTRY} [data-card="${mood}"] [data-row="hid"]`).waitFor();
				assert.equal(await page.locator(`${ENTRY} [data-row="hid"]`).count(), 1);
				// And the cards' reads come to rest: a read of each entry alone moved `_LAST`, a write, which read them again, forever.
				await app.idle();
			});
		});

		test('one or several selected, the now strip stands beside the cards', async () => {
			await selected(async (app) => {
				const { page } = app;
				const beside = async () => {
					const [strip, view] = await Promise.all([`${WIDGET} [data-strip]`, ENTRY].map((s) => page.locator(s).first().boundingBox()));
					assert.ok(strip && strip.width > 0 && strip.height > 0, `strip: ${JSON.stringify(strip)}`);
					assert.ok(strip.x + strip.width <= view.x + 1, `strip ${JSON.stringify(strip)} beside the cards ${JSON.stringify(view)}`);
					assert.ok(await page.locator(`${WIDGET} [data-strip] svg.now-strip`).isVisible());
				};
				await beside();
				const [coffee] = JSON.parse((await app.run(['tail', 'coffee', '-n', '1', '--json'])).stdout).rows;
				await page.locator(`section[data-title="tail"] tbody tr[data-hid^="${coffee.hid.slice(0, 5)}"]`).click({ modifiers: ['Control'] });
				await until(
					() => page.locator(`${ENTRY} [data-card]`).count(),
					(n) => n === 2
				);
				await beside();
			});
		});

		// vividn, 2026-12-23: «let's show some available commands in the entry view on the collect widget»,
		// «show all six, we will revise once they are there» (da_l7mntrg4).
		describe('its commands', () => {
			const DOES = `${ENTRY} [data-entry-commands]`;
			const does = (page, name) => page.locator(`${DOES} [data-command="${name}"]`);
			const good = async (app) => JSON.parse((await app.run(['tail', 'mood', '--json'])).stdout || '{"rows":[]}').rows.filter((r) => r.state === 'good').length;

			test('six stand in a row at the bottom, named; the ones the entry completes run, and a time makes retime one', async () => {
				await selected(async (app) => {
					const { page } = app;
					await does(page, 'update').waitFor();
					const row = await page.locator(`${DOES} button`).evaluateAll((bs) => bs.map((b) => [b.dataset.command, b.innerText.trim(), b.dataset.act]));
					assert.deepEqual(row, [
						['update', 'update', 'fill'],
						['retime', 'retime', 'fill'],
						['delete', 'delete', 'run'],
						['get', 'get', 'run'],
						['history', 'history', 'run'],
						['revert', 'revert', 'run']
					]);
					const [view, last, names] = await Promise.all([
						page.locator(ENTRY).boundingBox(),
						page.locator(`${ENTRY} [data-card]`).last().boundingBox(),
						page.locator(`${DOES} button`).evaluateAll((bs) => bs.map((b) => [b.getBoundingClientRect().top, b.querySelector('.name').getBoundingClientRect().bottom]))
					]);
					for (const [top, bottom] of names) {
						assert.equal(top, names[0][0], 'one row');
						assert.ok(bottom <= view.y + view.height + 0.5, `a name ends at ${bottom}, the view at ${view.y + view.height}`);
					}
					// Under the cards, or in a short wide pane beside them: over none either way.
					const row0 = await page.locator(DOES).boundingBox();
					assert.ok(last.y + last.height <= row0.y || last.x + last.width <= row0.x, `the card ${JSON.stringify(last)} is under the row ${JSON.stringify(row0)}`);
					await tap(page, '[data-earlier="5"]');
					await page.waitForFunction((sel) => document.querySelector(sel).dataset.act === 'run', `${DOES} [data-command="retime"]`);
					// A time loaded for retime takes nothing from the others.
					assert.equal(await does(page, 'delete').getAttribute('data-act'), 'run');
				});
			});

			test('delete deletes it at once, and its undo brings it back', async () => {
				await selected(async (app) => {
					const { page } = app;
					await does(page, 'delete').click();
					await page.locator(ENTRY).waitFor({ state: 'detached' });
					await until(() => good(app), (n) => n === 0);
					const input = page.locator('.prompt-bar input');
					await input.fill('undo');
					await input.press('Enter');
					await until(() => good(app), (n) => n === 1);
					assert.deepEqual(app.errors, []);
				});
			});

			test('retime waits for a time on the line, and tapped again with one it runs and takes its word back', async () => {
				await selected(async (app, hid) => {
					const { page } = app;
					const line = () => page.locator('.prompt-bar input').inputValue();
					await does(page, 'retime').click();
					await until(line, (l) => l === 'retime ');
					await tap(page, '[data-earlier="5"]');
					await page.waitForFunction((sel) => document.querySelector(sel).dataset.act === 'run', `${DOES} [data-command="retime"]`);
					const seen = await app.spyOnRunner();
					await does(page, 'retime').click();
					await page.waitForFunction(() => window.__datumSeen.some((a) => a[0] === 'retime' && !a.includes('--dry-run')));
					assert.deepEqual((await seen()).find((a) => a[0] === 'retime' && !a.includes('--dry-run')), ['retime', hid, '-r', '-q']);
					assert.equal(await line(), '');
				});
			});

			test('update writes the entry into the line and runs nothing', async () => {
				await selected(async (app, hid) => {
					const { page } = app;
					const seen = await app.spyOnRunner();
					await does(page, 'update').click();
					await page.waitForFunction((want) => document.querySelector('.prompt-bar input').value === want, `update ${hid} `);
					await app.idle();
					assert.equal((await seen()).filter((a) => a[0] === 'update' && !a.includes('--dry-run')).length, 0);
				});
			});
		});

		test('its field and time take the keyboard, with a visible ring', async () => {
			await selected(async ({ page }) => {
				await page.locator(`${ENTRY} [data-back] button`).focus();
				for (const link of ['data-entry-field', 'data-entry-time']) {
					await page.keyboard.press('Tab');
					const ring = await page.locator(`${ENTRY} [${link}]`).evaluate((el) => el === document.activeElement && el.matches(':focus-visible') && getComputedStyle(el).outlineStyle);
					assert.equal(ring, 'solid', link);
				}
			});
		});

		// da-g5y5o: a mark tapped on a picture selects its entry as a tail row
		// does, and collect shows its card the same way (vividn, 2026-11-11).
		describe('tapped on a picture', () => {
			const PICTURES = { nowview: 'section.pane[data-title="nowview"] svg.svg', dayview: '.band[data-days-ago="0"] svg.svg' };
			/** mood's entry, `why=tired`, logged where the nowview's half hour draws it. */
			const logged = async (app) => {
				const done = await app.run(['switch', 'mood', 'good', 'why=tired', '-t', '14:35']);
				assert.equal(done.code, 0, done.stderr);
				await app.redraw();
				return JSON.parse((await app.run(['tail', 'mood', '-n', '1', '--json'])).stdout).rows[0].hid;
			};
			/** The middle of the widest mark `picture` draws for `hid`, checked to be on it. */
			const markOf = (page, picture, hid) =>
				until(
					() =>
						page.locator(picture).first().evaluate((svg, hid) => {
							const marks = [...svg.querySelectorAll(`[data-id="${hid}"]`)].map((m) => m.getBoundingClientRect()).filter((r) => r.width > 0);
							const r = marks.sort((a, b) => b.width - a.width)[0];
							if (!r) return null;
							const [x, y] = [r.left + r.width / 2, r.top + r.height / 2];
							return document.elementFromPoint(x, y)?.closest('[data-id]')?.getAttribute('data-id') === hid ? { x, y } : null;
						}, hid),
					(at) => at !== null
				);

			for (const [name, picture] of Object.entries(PICTURES))
				test(`a mark tapped in the ${name} shows its entry: field and time, then its data`, async () => {
					await collect(async (app) => {
						const { page } = app;
						const hid = await logged(app);
						const { x, y } = await markOf(page, picture, hid);
						await page.mouse.click(x, y);
						await page.locator(`${ENTRY} [data-card="${hid}"] [data-row="why"]`).waitFor();
						assert.match(await page.locator(`${ENTRY} .title`).innerText(), /mood\s*good\s*14:35/);
						assert.equal(await page.locator(`${ENTRY} [data-row="why"]`).innerText(), 'why\ntired');
						assert.equal(await page.locator(`${BAR_PILLS}.hid`).count(), 1);
					});
				});

			test('a tap on the dayview’s ground selects a time and no entry, and collect stays on its rows', async () => {
				await collect(async (app) => {
					const { page } = app;
					await logged(app);
					const ground = await page.locator(PICTURES.dayview).first().evaluate((svg) => {
						const r = svg.getBoundingClientRect();
						for (let f = 0.02; f < 0.3; f += 0.01) {
							const [x, y] = [r.left + f * r.width, r.top + r.height / 2];
							const at = document.elementFromPoint(x, y);
							if (at && svg.contains(at) && !at.closest('[data-id]')) return { x, y };
						}
						return null;
					});
					assert.ok(ground, 'no bare ground in the first hours of the day');
					await page.mouse.click(ground.x, ground.y);
					const pills = await until(
						() => barPills(page),
						(p) => p.length > 0
					);
					assert.ok(pills.every((p) => !p.startsWith('hid:')), `the ground selected an entry: ${pills}`);
					assert.equal(await page.locator(ENTRY).count(), 0);
					await page.locator(`${VIEW} [data-field="coffee"]`).waitFor();
				});
			});
		});
	});
});
