// The collect widget (da-w6437): the fields widget retitled and built for
// logging. vividn, 2026-11-03: «the primary interaction widget on the
// collect pane … this widget really adapts to whatever you're doing».
//
// At rest its fields stand in rows by height, those on in a section of their
// own (collect-rest.test.mjs), the kind buttons beside them
// (collect-kinds.test.mjs). A tap opens a field in collect's rows: its pill (back, da-dswuc), its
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
/** A segment sliding out is inert, and no pill any more (Segments.svelte). */
const BAR_PILLS = '.prompt-bar .pill:not([inert] *)';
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

/** The time chosen `by` minutes earlier, summing, as the clock's drag does it. */
const earlier = (page, by) => page.evaluate((by) => window.datum.cursor.point({ rel: (window.datum.cursor.of()?.rel ?? 0) + by }), by);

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
			await earlier(page, 5);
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

	test('a moment tapped with the time pill logs six minutes back', async () => {
		await collect(async (app) => {
			const { page } = app;
			await earlier(page, 6);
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
			await earlier(page, 5);
			await page.locator(`${BAR_PILLS}.field button.remove`).click();
			await page.locator(`${VIEW} [data-field="mood"]`).waitFor();
			assert.deepEqual(await barPills(page), ['time:-q']);

			await page.locator(`${VIEW} [data-field="mood"]`).click();
			await earlier(page, 5);
			await page.locator('[data-dur-bubble]').click();
			assert.deepEqual((await barPills(page)).sort(), ['field:mood', 'moment:-m', 'time:-qq']);

			await page.locator(`${VIEW} [data-back]`).click();
			await page.locator(`${VIEW} [data-field="coffee"]`).waitFor();
			assert.deepEqual(await barPills(page), ['time:-q']);
		}, { twoClicks: true });
	});

	test("a moment field's view is its pill alone, beside the strip", async () => {
		await collect(async ({ page }) => {
			await page.locator(`${VIEW} [data-field="coffee"]`).click();
			await page.locator(`${VIEW} [data-open-field="coffee"]`).waitFor();
			assert.equal(await page.locator(`${VIEW} [data-state]`).count(), 0);
			// A moment has no off: its pill, which is back (da-dswuc), alone on the first row.
			assert.deepEqual(await page.locator(`${VIEW} .spot.open[data-role="head"] button`).allInnerTexts(), ['coffee\n×']);
			assert.equal(await page.locator(`${VIEW} .spot.open[data-role="head"] .pill.field button`).count(), 1);
			assert.deepEqual(await page.locator(`${DRAWER} .panel button`).allInnerTexts(), ['+ data']);
			const [strip, view] = await Promise.all([`${WIDGET} [data-strip]`, VIEW].map((s) => page.locator(s).first().boundingBox()));
			assert.ok(strip.x + strip.width <= view.x + 1, JSON.stringify({ strip, view }));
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
		test('a −5m on the bar beside the hid leaves the cards, and retimes the entry 5 minutes earlier', async () => {
			await selected(async (app, hid) => {
				const { page } = app;
				await earlier(page, 5);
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
				const from = await center(page, '[data-time-bubble] .clock');
				await drag(page, from, { x: from.x - 40, y: from.y });
				const by = await until(() => page.evaluate(() => window.datum.cursor.of()?.rel), (rel) => rel !== undefined);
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
					await earlier(page, 5);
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
					await earlier(page, 5);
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
