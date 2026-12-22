// The FIELD PILL (da-8810n): the gesture that mints it, the colour it is
// painted, the argv it lands in, and the widgets that narrow to it.
//
// vividn, 2026-09-21: «Create a field pill for this field and let's filter
// widgets accordingly. So stats widget would filter to this field. tail
// widget too. command widget would filter to commands that take fields.»
//
// The grammar's own rules — which commands survive a field pill, and where
// its word goes in an argv — are `selection-pure.test.mjs`, in node. This
// file is what a reader does and sees, so the page is written down before
// the app loads: the collect widget to hold from, the commands widget to be
// narrowed, a stats widget, a tail pane, a day strip, and a CLI widget for the
// echoes.
//
// Budget (da-lt0k, da-buqa): on node 22 a FILE was the test `run()` timed
// (da-l5k9e: CI now runs node 24), so the runner's 300 s was this file's whole budget —
// `before(startApp)`, the Chromium it launches, and every test in it.
// Measured alone on the 24-core build box (da-h1pi9, loaded, median of 3
// interleaved): 68.5 s for the 24 before `seeded` and the one reloading
// app, 34.5 s after.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { changeCounter, seedLines, sharedApp, startApp, stopApp, withApp as withAnyApp } from './support/app.mjs';
import { DESKTOP, along, draft, pane, widgetPane } from './support/layout.mjs';
import { listed } from './support/rows.mjs';
import { reach } from './support/commands.mjs';
import { COMMANDS } from '../src/lib/commands.ts';
import { FIELD_FORM, fieldNamed, setupCommand, setupCommands } from './support/field.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

/**
 * Every surface the pill touches, on one page.
 *
 * `command` and `widgetbar` because the pill is minted in one and filters
 * the other; `stats` and `tail` because those are the two widgets vividn
 * named; `daystrip` because a picture cannot filter and outlines instead;
 * `repl` because a press leaves its echo there.
 */
const PAGE = JSON.stringify(
	along(
		'column',
		along('row', widgetPane('strip', 'daystrip'), widgetPane('stats', 'stats')).root,
		along('row', widgetPane('tail', 'tail'), widgetPane('repl', 'cli')).root,
		widgetPane('cmd', 'command'),
		widgetPane('bar', 'widgetbar')
	)
);

const withApp = (fn, options = {}) =>
	withAnyApp(fn, {
		...DESKTOP,
		...options,
		prepare: async (context) => {
			await context.addInitScript(draft, PAGE);
		}
	});

// ONE APP for the tests that stay on this page at 1280x900 (da-6b3dj,
// sharedApp in support/app.mjs): `solo` empties the database and the pills,
// and opens `main` from PAGE as a draft, as `prepare` does at boot. What
// reloads, counts a load's writes, or is the finger's screen keeps its own.
const shared = sharedApp(DESKTOP);
const onPage = (fn) => {
	seed = null;
	return shared.solo(fn, PAGE);
};

// THE SEEDED PAGE (da-h1pi9). `onPage` and `ready` are 2.5 s of a 3.5 s
// test — the page drawn from its draft, then the seed — and most tests here
// write nothing: they mint a pill, read what narrowed, and take it away. So
// they share one: drawn and seeded once, and between two of them only what
// a test that writes nothing can leave is put back — `home` (the line, a
// modal, a menu, the pointer, the errors), the pills and the time cursor.
// It is kept only while the DATABASE is the seed's (SQLite's change
// counter, which a database write moves and nothing else does) and no
// `onPage` has drawn over it since; otherwise it is drawn and seeded again.
// So a test that writes to the database may use it too, and spends it; and
// a test that throws spends it, since what it left is unknown. The rest of
// the page is the reset's: what it puts back is what `solo` puts back
// (support/app.mjs) apart from the layouts, which no test here touches —
// and like `solo` it leaves `localStorage` outside them alone, the pills'
// key being the one these tests write. A test that leaves a widget
// somewhere the reset does not reach — the commands widget in `setup`'s
// subcommands — stays on `onPage`.
let seed = null;
async function seeded(fn) {
	const app = await shared();
	const kept = seed !== null && (await changeCounter(app.page)) === seed;
	seed = null;
	if (kept) {
		await app.home();
		await app.page.evaluate(() => {
			window.datum.bar.setPills([]);
			window.datum.cursor.set(null);
		});
		await frames(app.page);
		await app.idle();
	} else {
		await app.solo(PAGE);
		await ready(app);
	}
	const at = await changeCounter(app.page);
	await fn(app);
	seed = at;
}

/**
 * A second gesture's beat: the pill gone — the gesture's own effect, capped so
 * a pill that stays is the test's assertion to report — and two frames after.
 */
const settle = async (page) => {
	await fieldPill(page).waitFor({ state: 'detached', timeout: 3000 }).catch(() => {});
	await frames(page);
};

/** Two animation frames: what a store change sets off has started by then. */
const frames = (page) =>
	page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));

/**
 * Two fields with entries of their own, and colours the CLI resolves
 * rather than hashes — so «painted in the field's colour» is a claim about
 * a value this file wrote, not about md5.
 */
const SEED = [
	'setup coffee --verb moment --color #ffa500',
	'setup mood --verb switch --states happy --color #0000ff',
	'moment coffee',
	'switch mood happy'
];

const ORANGE = 'rgb(255, 165, 0)';
const BLUE = 'rgb(0, 0, 255)';

/**
 * Seed, and wait until the collect widget has drawn both buttons AND every
 * refresh the seed set off has landed (da-ij6iy). A late one reorders the
 * bar — `mood` goes ahead of `coffee` — so a gesture aimed at a button that
 * merely EXISTS can land on its neighbour, or on a node already replaced.
 */
async function ready(app) {
	await seedLines(app, SEED);
	await fieldsBar(app.page).locator('[data-field="coffee"]').waitFor();
	await fieldsBar(app.page).locator('[data-field="mood"]').waitFor();
	return app;
}

const fieldsBar = (page) => pane(page, 'bar').locator('.bar');
const chip = (page, field) => fieldsBar(page).locator(`[data-field="${field}"]`);
const fieldPill = (page) => page.locator('.prompt-bar .pill.field');
/** Collect's view open on `field`: a hold opens it (da-z45a6), its pill on the bar. */
const opened = (page, field) => pane(page, 'bar').locator(`[data-open-field="${field}"]`);

/**
 * The same page, with every write to the pills key counted (da-1py00), as
 * ONE app for the four tests that reload (da-h1pi9): a reload keeps the
 * database and the clock, so it is seeded once, and each test starts by
 * taking away the pill the one before it left.
 *
 * `Storage.prototype` is patched in an init script, so the count is re-made
 * on each load and holds only what that load did — which is the whole
 * point: the claim is about what a LOAD costs.
 */
const reloading = sharedApp({
	...DESKTOP,
	prepare: async (context) => {
		await context.addInitScript(draft, PAGE);
		await context.addInitScript(() => {
			window.__pillWrites = [];
			const proto = Storage.prototype;
			const { setItem, removeItem } = proto;
			proto.setItem = function (key, value) {
				if (key === 'datum.bar.pills.v1') window.__pillWrites.push(['set', value]);
				return setItem.call(this, key, value);
			};
			proto.removeItem = function (key) {
				if (key === 'datum.bar.pills.v1') window.__pillWrites.push(['remove']);
				return removeItem.call(this, key);
			};
		});
	}
});

// Seeded once for the file, as the app lives once for it (`sharedApp`
// closes it in its `after`). The pills taken away between tests are the
// STORED ones too — checked, since a pill still kept would come back on
// the next test's reload. `__pillWrites` is per LOAD, so a test that counts
// writes starts from one: the first test here, on the app's first load.
let reloadSeeded = false;
async function onReloading(fn) {
	const app = await reloading();
	if (!reloadSeeded) {
		await ready(app);
		reloadSeeded = true;
	} else {
		await app.page.evaluate(() => window.datum.bar.setPills([]));
		await fieldPill(app.page).waitFor({ state: 'detached' });
		await frames(app.page);
		await app.idle();
		const kept = await app.page.evaluate(() => JSON.parse(localStorage.getItem('datum.bar.pills.v1') ?? '[]'));
		assert.deepEqual(kept, [], 'a pill the test before kept is still stored');
	}
	await fn(app);
}

/** What this load has written to the pills key, in order. */
const writes = (page) => page.evaluate(() => window.__pillWrites);

/** Hold a field: the gesture that mints the pill and opens the field in collect (right click is one of four). */
async function hold(page, field) {
	await chip(page, field).click({ button: 'right' });
}

/**
 * Hold a field down for `HOLD_MS` and let go — the long press itself, over
 * real milliseconds, because the widget's hold is a TIMER and a synthesised
 * event pair would be a test of the test.
 *
 * `finger` goes through CDP's `Input.dispatchTouchEvent`: Playwright's
 * touchscreen only TAPS, and `page.mouse` on a touch-capable context is
 * still a mouse — so a coarse arm driven by the mouse would be the fine arm
 * again under another name, and would prove nothing about a finger.
 *
 * Let go once the gesture has LANDED — the field pill minted, replaced by
 * another field's, or taken away: each changes its label, no pill reading
 * as `null` — rather than after a fixed 700 ms (da-h1pi9): the timer fires
 * while the press is still down, so that is the timer and nothing after
 * it. Capped, so a press that never lands is let go all the same and the
 * test's own assertion says what went wrong.
 */
async function longPress(page, field, { finger = false } = {}) {
	const at = chip(page, field);
	await at.scrollIntoViewIfNeeded();
	const box = await at.boundingBox();
	const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
	const label = '.prompt-bar .pill.field .label';
	const was = await page.evaluate((label) => document.querySelector(label)?.textContent ?? null, label);
	const landed = () =>
		page
			.waitForFunction(([label, was]) => (document.querySelector(label)?.textContent ?? null) !== was, [label, was], {
				timeout: 3000
			})
			.catch(() => {});
	if (!finger) {
		await page.mouse.move(x, y);
		await page.mouse.down();
		await landed();
		await page.mouse.up();
		return;
	}
	const cdp = await page.context().newCDPSession(page);
	try {
		await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
		await landed();
		await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
	} finally {
		await cdp.detach();
	}
}

/** The commands the commands widget is drawing, in its order. */
const commands = async (page) => (await listed(pane(page, 'cmd').locator('.bar'), 'button[data-command]')).map((b) => b.command);

describe('the gesture, and the pill it mints', () => {
	test('a hold mints the field pill, in the field’s own colour', async () => {
		await seeded(async (app) => {
			const { page } = app;
			assert.equal(await fieldPill(page).count(), 0, 'a pill before the gesture');

			await hold(page, 'coffee');
			await fieldPill(page).waitFor();
			// The pill's text IS the argv (da-ui4i): the bare field name, and
			// the × is the mark beside it rather than part of what is sent.
			assert.equal(await fieldPill(page).locator('.label').innerText(), 'coffee');
			// vividn: "let's color them with the field color". The colour is
			// `fields --json`'s resolved one, which the seed above SET, so a
			// pill drawn in the accent instead says so here.
			assert.equal(
				await fieldPill(page).evaluate((el) => getComputedStyle(el).backgroundColor),
				ORANGE
			);
			// And collect is open on it (da-z45a6).
			await opened(page, 'coffee').waitFor();

			// ONE field at a time, as the time cursor holds one instant: Back
			// takes coffee's, and the fields are there to hold again.
			await page.keyboard.press('Escape');
			await fieldPill(page).waitFor({ state: 'detached' });
			await hold(page, 'mood');
			await page.waitForFunction(
				() => document.querySelector('.prompt-bar .pill.field')?.textContent.includes('mood')
			);
			assert.equal(await fieldPill(page).count(), 1, 'two field pills at once');
			assert.equal(
				await fieldPill(page).evaluate((el) => getComputedStyle(el).backgroundColor),
				BLUE
			);
			await opened(page, 'mood').waitFor();
			assert.deepEqual(app.errors, []);
		});
	});

	// vividn named four gestures and the `-t` / `dur` / `note` panel had every
	// one of them, so da-8810n made the panel a step BEHIND the pill; vividn
	// then removed it (da-e78x6), made the gesture a TOGGLE (da-05oit), and
	// then the other mode's tap (da-z45a6): in 1-click, the default, the
	// field's pill and its view in collect, where Escape is Back.
	test('shift+click mints it too and opens the field, logging nothing, and Escape takes it away', async () => {
		await seeded(async (app) => {
			const { page } = app;
			// The CLI widget as the seed left it: a hold logs nothing, so it stays so.
			const logged = await app.echoes();
			assert.equal(logged.at(-1), 'switch mood happy');

			await chip(page, 'coffee').click({ modifiers: ['Shift'] });
			await fieldPill(page).waitFor();
			await opened(page, 'coffee').waitFor();
			// And nothing was logged: shift+click is the hold, not a press.
			assert.deepEqual(await app.echoes(), logged);

			await page.keyboard.press('Escape');
			await settle(page);
			assert.equal(await fieldPill(page).count(), 0, 'the pill survived Escape');
			await chip(page, 'coffee').waitFor();
			assert.equal(await chip(page, 'coffee').getAttribute('data-pilled'), null);
			assert.deepEqual(await app.echoes(), logged, 'Escape ran a command');
			assert.deepEqual(app.errors, []);
		});
	});

	// The bead: «a field pill must be mintable and removable without a
	// pointer». The menu key raises `contextmenu`, which is the same door
	// the right click comes through, and the pill's × is a button in the
	// tab order.
	test('the keyboard mints it and the keyboard takes it away', async () => {
		await seeded(async (app) => {
			const { page } = app;

			await chip(page, 'coffee').focus();
			await page.keyboard.press('ContextMenu');
			await fieldPill(page).waitFor();

			const remove = fieldPill(page).locator('button.remove');
			await remove.focus();
			await page.keyboard.press('Enter');
			await fieldPill(page).waitFor({ state: 'detached' });
			assert.deepEqual(app.errors, []);
		});
	});

	// The long press is the other half of the same gesture, and the bead
	// names both pointers: «minting a pill by hold, on a coarse pointer and
	// a fine one». One body, run on each. 450 ms is `HOLD_MS`, and the press
	// is held until it has landed.
	for (const [pointer, options] of [
		['a fine pointer', {}],
		['a finger', { device: { isMobile: true, hasTouch: true }, viewport: { width: 390, height: 844 } }]
	]) {
		const finger = pointer === 'a finger';
		test(`a long press with ${pointer} mints and opens the field, and Back takes it away`, async () => {
			// The finger is the one test on its screen: an app of its own.
			const open = finger ? (fn) => withApp(async (app) => fn(await ready(app)), options) : seeded;
			await open(async (app) => {
				const { page } = app;
				const logged = await app.echoes();
				assert.equal(logged.at(-1), 'switch mood happy');

				await longPress(page, 'coffee', { finger });
				// The mint itself, which is the positive arm: without it the
				// «nothing opened» below would be true of a gesture that never
				// landed on the chip at all.
				await fieldPill(page).waitFor();
				assert.equal(await fieldPill(page).locator('.label').innerText(), 'coffee', 'the press landed on another field');
				await opened(page, 'coffee').waitFor();

				const back = pane(page, 'bar').locator('[data-back]');
				await (finger ? back.tap() : back.click());
				await settle(page);
				assert.equal(await fieldPill(page).count(), 0, 'Back kept the pill');
				await chip(page, 'coffee').waitFor();
				assert.deepEqual(await app.echoes(), logged, 'a long press logged');
				assert.deepEqual(app.errors, []);
			});
		});
	}

	// A mouse's long press leaves no `contextmenu` behind, so the hold's
	// «this press already fired» must not outlive it into the menu key
	// (da-zdv2u): it did, until the next pointerdown, and every menu-key
	// press in between was taken for the browser catching up.
	test('the menu key still holds after a long press with the mouse', async () => {
		await seeded(async (app) => {
			const { page } = app;

			await longPress(page, 'coffee');
			await fieldPill(page).waitFor();
			await page.keyboard.press('Escape');
			await fieldPill(page).waitFor({ state: 'detached' });

			await chip(page, 'coffee').focus();
			await page.keyboard.press('ContextMenu');
			await opened(page, 'coffee').waitFor();
			assert.deepEqual(app.errors, []);
		});
	});

	// «it behaves like every other pill»: unlocked, so a successful press
	// spends it and the filter is gone. Named here so it can be corrected
	// in a word if it turns out to be annoying in use.
	test('it is unlocked, so a successful command clears it', async () => {
		await seeded(async (app) => {
			const { page } = app;
			await hold(page, 'coffee');
			await fieldPill(page).waitFor();

			await app.submit('tail');
			await fieldPill(page).waitFor({ state: 'detached' });
			assert.equal((await app.echoes()).at(-1), 'tail coffee');
			assert.deepEqual(app.errors, []);
		});
	});

	// THE SILENT ONE, at the seam rather than in the pure test: the field is
	// a line's first positional, so `moment coffee` under a `mood` pill would log mood as
	// coffee's STATE. The pill is refused and stays loaded.
	test('a press that already names a field does not get the pill appended', async () => {
		await seeded(async (app) => {
			const { page } = app;
			await hold(page, 'mood');
			await fieldPill(page).waitFor();

			const seen = await app.spyOnRunner();
			// Typed: mood's view is open (da-z45a6), so coffee's button is not there to press.
			await page.locator('.prompt-bar input').fill('moment coffee');
			await page.locator('.prompt-bar input').press('Enter');
			await page.waitForFunction(() => window.__datumSeen.some((a) => a[0] === 'moment'));
			assert.deepEqual((await seen()).find((a) => a[0] === 'moment'), [
				'moment',
				'coffee'
			]);
			await app.idle();
			const logged = (await app.entries()).at(0);
			assert.deepEqual([logged.field, logged.state], ['coffee', null]);
			assert.equal(await fieldPill(page).count(), 1, 'a refused pill did not stay loaded');
			assert.deepEqual(app.errors, []);
		});
	});
});

describe('what narrows to it', () => {
	// The bead's trap: `fits` FAILS OPEN, so a `field` kind it had not been
	// taught would leave every command visible and the filter would do
	// nothing at all while looking as though it worked. The claim is the
	// HIDING, and that `setup` — the way to the spec editor — survives.
	test('the commands widget keeps the commands that name a field, and hides the rest', async () => {
		await seeded(async (app) => {
			const { page } = app;
			await hold(page, 'coffee');
			// Under a pill the commands are flat, every one that takes it (da-fg4w4).
			await pane(page, 'cmd').locator('[data-command="moment"]').waitFor();
			const under = await commands(page);
			// `now` takes a field since da-oqpsp, read off its usage lines.
			for (const name of ['moment', 'tail', 'stats', 'count', 'setup', 'now'])
				assert.ok(under.includes(name), `${name} names a field and was hidden`);
			for (const name of ['get', 'delete', 'update', 'grep'])
				assert.ok(!under.includes(name), `${name} names no field and was not hidden`);
			// coffee is an OCCUR field (da-57j14): the other verbs are hidden.
			for (const name of ['on', 'off', 'change', 'record'])
				assert.ok(!under.includes(name), `${name} does not fit a moment field and was not hidden`);
			// The order is the widget's flat one; the filter only removes.
			assert.deepEqual(under, COMMANDS.map((c) => c.name).filter((name) => under.includes(name)));
			assert.deepEqual(app.errors, []);
		});
	});

	// Why `now` stays under a pill (da-ik7fc): the pill lands in its field slot and narrows its answer.
	test('now under a field pill answers for that field alone', async () => {
		await seeded(async (app) => {
			const { page } = app;
			await hold(page, 'coffee');
			await fieldPill(page).waitFor();
			await pane(page, 'cmd').locator('[data-command="now"]').click();
			const box = page.locator('.prompt-bar input').first();
			assert.equal((await box.inputValue()).trim(), 'now coffee');
			await box.press('Enter');
			await until(async () => (await app.echoes()).at(-1), (e) => e === 'now coffee');
			assert.match((await app.run(['now'])).stdout, /mood/, 'the whole list has what the pill leaves out');
			const { stdout } = await app.run(['now', 'coffee']);
			assert.match(stdout, /coffee/);
			assert.doesNotMatch(stdout, /mood/);
			assert.deepEqual(app.errors, []);
		});
	});

	// da-57j14: the verbs are narrowed by what the FIELD takes — the same
	// rule the collect widget narrows by under a pending verb. mood is a
	// switch in a state, so it can be switched or ended, not occurred,
	// started or added; and taking the pill away brings the six back.
	test('a change field leaves change and off of the log commands, and every one comes back without it', async () => {
		await seeded(async (app) => {
			const { page } = app;
			const verbs = async () =>
				(await commands(page)).filter((name) => ['moment', 'on', 'off', 'change', 'record', 'allday'].includes(name));

			await hold(page, 'mood');
			await pane(page, 'cmd').locator('[data-command="change"]').waitFor();
			assert.deepEqual(await verbs(), ['off', 'change']);

			await fieldPill(page).locator('button.remove').click();
			await reach(pane(page, 'cmd').locator('.bar'), 'moment');
			assert.deepEqual(await verbs(), ['moment', 'on', 'off', 'change', 'record', 'allday']);
			assert.deepEqual(app.errors, []);
		});
	});

	test('the stats widget narrows to that field, and widens back when the pill clears', async () => {
		await seeded(async (app) => {
			const { page } = app;
			const stats = pane(page, 'stats');
			// Every field until something narrows it (da-ptuwr): `stats --month` (da-80do8).
			await stats.locator('code.argv').waitFor();
			await page.waitForFunction(() => document.querySelector('.stats code.argv')?.textContent === 'stats --month');

			await hold(page, 'coffee');
			await page.waitForFunction(
				() => document.querySelector('.stats code.argv')?.textContent === 'stats coffee --month'
			);
			// And the body is that field's own, not the table of all of them.
			await page.waitForFunction(
				() => document.querySelector('.stats .body')?.textContent?.startsWith('coffee')
			);

			// A filter, not a write: it widens back to every field.
			await fieldPill(page).locator('button.remove').click();
			await page.waitForFunction(() => document.querySelector('.stats code.argv')?.textContent === 'stats --month');
			await page.waitForFunction(
				() => document.querySelector('.stats .body')?.textContent?.includes('all fields')
			);
			assert.deepEqual(app.errors, []);
		});
	});

	// da-05oit: the filter's off switch takes a LOCKED pill too — the reader
	// asked for it by name. With the field open in collect (da-z45a6) the
	// switch is Escape, which is Back. «Whole again» is read
	// off the widgets, not the pill: stats is `stats --month` and the tail
	// lists mood again.
	test('Escape takes a locked pill away, and stats and the tail are whole again', async () => {
		await seeded(async (app) => {
			const { page } = app;
			await hold(page, 'coffee');
			await page.waitForFunction(() => document.querySelector('.stats code.argv')?.textContent === 'stats coffee --month');
			await page.waitForFunction(() =>
				[...document.querySelectorAll('section[data-pane="tail"] tbody td.field')].every((td) => td.textContent.trim() === 'coffee')
			);
			await fieldPill(page).locator('button.remove').click({ button: 'right' });
			await page.waitForFunction(() => document.querySelector('.prompt-bar .pill.field .remove')?.ariaPressed === 'true');

			await page.keyboard.press('Escape');
			await fieldPill(page).waitFor({ state: 'detached' });
			assert.equal(await chip(page, 'coffee').getAttribute('data-pilled'), null);
			await page.waitForFunction(() => document.querySelector('.stats code.argv')?.textContent === 'stats --month');
			await page.waitForFunction(() =>
				[...document.querySelectorAll('section[data-pane="tail"] tbody td.field')].some((td) => td.textContent.trim() === 'mood')
			);
			assert.deepEqual(app.errors, []);
		});
	});

	test('the tail pane lists that field alone', async () => {
		await seeded(async (app) => {
			const { page } = app;
			const rows = () =>
				pane(page, 'tail').evaluate((el) =>
					[...el.querySelectorAll('tbody tr')].map((tr) => tr.querySelector('td.field')?.textContent.trim())
				);
			await page.waitForFunction(() => document.querySelectorAll('section[data-pane="tail"] tbody tr').length > 1);
			assert.ok((await rows()).includes('mood'), 'the whole listing does not hold mood');

			await hold(page, 'coffee');
			await page.waitForFunction(
				() =>
					[...document.querySelectorAll('section[data-pane="tail"] tbody tr')].length > 0 &&
					[...document.querySelectorAll('section[data-pane="tail"] tbody td.field')].every(
						(td) => td.textContent.trim() === 'coffee'
					)
			);
			assert.deepEqual(app.errors, []);
		});
	});

	// A picture cannot filter, so it BRINGS OUT instead (vividn: "nothing too
	// intense, it must still be possible to see all the other data well").
	// The claim is both halves: the pilled field's marks carry the halo, and
	// nothing at all is done to the others.
	test('a picture outlines that field’s own marks and leaves every other field alone', async () => {
		await seeded(async (app) => {
			const { page } = app;
			const groups = () =>
				pane(page, 'strip').evaluate((el) =>
					[...el.querySelectorAll('svg.svg .field[data-field]')].map((g) => ({
						field: g.dataset.field,
						pilled: g.hasAttribute('data-pilled'),
						filter: getComputedStyle(g).filter
					}))
				);
			await page.waitForFunction(
				() => document.querySelectorAll('section[data-pane="strip"] svg.svg .field[data-field]').length > 1
			);
			assert.deepEqual(
				[...new Set((await groups()).map((g) => g.filter))],
				['none'],
				'a group was already filtered before any pill'
			);

			await hold(page, 'coffee');
			await page.waitForFunction(
				() => document.querySelector('section[data-pane="strip"] .field[data-pilled]')
			);
			const marked = await groups();
			assert.ok(marked.length > 1, 'only one field is drawn — there is nothing to compare');
			for (const g of marked) {
				assert.equal(g.pilled, g.field === 'coffee', g.field);
				// The class is only wiring; the CLAIM is that the browser
				// really paints one differently and the rest not at all.
				assert.equal(g.filter === 'none', g.field !== 'coffee', `${g.field}: ${g.filter}`);
			}

			await fieldPill(page).locator('button.remove').click();
			await page.waitForFunction(
				() => !document.querySelector('section[data-pane="strip"] .field[data-pilled]')
			);
			assert.deepEqual(
				[...new Set((await groups()).map((g) => g.filter))],
				['none'],
				'the halo outlived the pill'
			);
			assert.deepEqual(app.errors, []);
		});
	});
});

// ---- A LOCKED PILL SURVIVES A RELOAD (da-1py00) -------------------------
//
// vividn, 2026-09-22, on whether a stats selection should outlive a reload:
// «Maybe if they are locked? Yeah, let's try that.» The two are one thing —
// the stats widget's selection IS the field pill (da-ptuwr removed its own
// selector) — so this is where the question is answered.
//
// ⚑ The claim is the FILTER and not the pill. A restoration that produced a
// pill which reads `coffee`, wears the field's colour and narrows nothing
// would pass every assertion about the pill itself, so each test here reads
// the stats widget's argv AND its body back.
describe('what survives a reload', () => {
	// The comment on `written` in bar.ts CLAIMS that an ordinary load — one
	// where storage already holds what this same code wrote — costs no
	// storage write at all, the subscriber's first call included (canary
	// minimax-m3-preview on PR #86). A claim in a comment that nothing
	// checks is a claim that rots, so this counts the writes. FIRST of the
	// four, because the count runs from a load: this is the app's first, as
	// an app of its own gave it (da-h1pi9).
	test('an ordinary load does not write to storage, and still restores the pill', async () => {
		await onReloading(async (app) => {
			const { page } = app;
			await hold(page, 'coffee');
			await fieldPill(page).waitFor();
			await fieldPill(page).locator('button.remove').click({ button: 'right' });
			await page.waitForFunction(
				() => document.querySelector('.prompt-bar .pill.field .remove')?.ariaPressed === 'true'
			);
			// The lock itself IS a change, so it writes: the counter works,
			// and what it wrote is the pill. Read back PARSED rather than as
			// the exact string (canary minimax-m3-preview on PR #86): a
			// refactor that reorders the `KeptPill` map in both places keeps
			// the behaviour and would fail a string compare. Nothing is lost
			// by it — what pins the round-trip is the count after the reload
			// below, which can only be zero if the string re-derived at load
			// is byte-identical to the one written here, in whatever order.
			const written = await writes(page);
			assert.equal(written.length, 1, 'the lock did not write exactly once');
			assert.equal(written[0][0], 'set');
			assert.deepEqual(JSON.parse(written[0][1]), [
				{ id: 'field', kind: 'field', text: 'coffee', color: '#ffa500' }
			]);

			await app.reload();

			// The pill came back and narrows, exactly as the next test says.
			await fieldPill(page).waitFor();
			await page.waitForFunction(
				() => document.querySelector('.stats code.argv')?.textContent === 'stats coffee --month'
			);
			// And this load wrote nothing: the counter is re-made by the init
			// script on every load, so it holds only what THIS load did.
			assert.deepEqual(await writes(page), [], 'the load rewrote what it had just read');
			// A pill the load brings back is not one ADDED, so the commands
			// stay shut (da-lnirx; canary qwen-3-8-2-4t on PR #1283).
			await frames(page);
			assert.equal(await page.locator('#bar-commands').count(), 0, 'a restored pill opened the commands');
			assert.equal(await page.evaluate(() => window.datum.bar.commands()), false);
			assert.deepEqual(app.errors, []);
		});
	});

	test('a LOCKED field pill comes back, and narrows stats exactly as a fresh one does', async () => {
		await onReloading(async (app) => {
			const { page } = app;
			await hold(page, 'coffee');
			await fieldPill(page).waitFor();
			await page.waitForFunction(
				() => document.querySelector('.stats code.argv')?.textContent === 'stats coffee --month'
			);

			await fieldPill(page).locator('button.remove').click({ button: 'right' });
			await page.waitForFunction(
				() => document.querySelector('.prompt-bar .pill.field .remove')?.ariaPressed === 'true'
			);

			await app.reload();

			await fieldPill(page).waitFor();
			assert.equal(await fieldPill(page).locator('.label').innerText(), 'coffee');
			// Still locked, so the next press does not spend it either.
			assert.equal(await fieldPill(page).locator('button.remove').getAttribute('aria-pressed'), 'true');
			// The field's own colour came back with it, not the kind's accent.
			assert.equal(
				await fieldPill(page).evaluate((el) => getComputedStyle(el).backgroundColor),
				ORANGE
			);
			// THE POINT: it filters. The argv the widget runs, and the body
			// that came back from it.
			await page.waitForFunction(
				() => document.querySelector('.stats code.argv')?.textContent === 'stats coffee --month'
			);
			await page.waitForFunction(
				() => document.querySelector('.stats .body')?.textContent?.startsWith('coffee')
			);
			// And collect opens the field it names, as any field pill does (da-z45a6).
			await opened(page, 'coffee').waitFor();
			assert.deepEqual(app.errors, []);
		});
	});

	test('an unlocked one does not, and stats is every field again', async () => {
		await onReloading(async (app) => {
			const { page } = app;
			await hold(page, 'coffee');
			await fieldPill(page).waitFor();
			await page.waitForFunction(
				() => document.querySelector('.stats code.argv')?.textContent === 'stats coffee --month'
			);

			await app.reload();

			await page.waitForFunction(
				() => document.querySelector('.stats code.argv')?.textContent === 'stats --month'
			);
			assert.equal(await fieldPill(page).count(), 0, 'an unlocked pill came back');
			await page.waitForFunction(
				() => document.querySelector('.stats .body')?.textContent?.includes('all fields')
			);
			assert.equal(await chip(page, 'coffee').getAttribute('data-pilled'), null);
			assert.deepEqual(app.errors, []);
		});
	});

	// Locking is not the only way out: a locked pill taken away stays away,
	// which is the half a store that only ever WROTE would get wrong.
	test('a locked pill removed before the reload does not come back', async () => {
		await onReloading(async (app) => {
			const { page } = app;
			await hold(page, 'coffee');
			await fieldPill(page).waitFor();
			await fieldPill(page).locator('button.remove').click({ button: 'right' });
			await page.waitForFunction(
				() => document.querySelector('.prompt-bar .pill.field .remove')?.ariaPressed === 'true'
			);
			// The first tap unlocks, the second dismisses.
			await fieldPill(page).locator('button.remove').click();
			await page.locator('.prompt-bar .pill.field:not(.locked)').waitFor();
			await fieldPill(page).locator('button.remove').click();
			await fieldPill(page).waitFor({ state: 'detached' });

			await app.reload();

			await page.waitForFunction(
				() => document.querySelector('.stats code.argv')?.textContent === 'stats --month'
			);
			assert.equal(await fieldPill(page).count(), 0, 'a removed pill came back');
			assert.deepEqual(app.errors, []);
		});
	});
});

// da-ybai9. vividn, 2026-09-23: «long pressing a field adds a pill, yes, and
// then tapping the spec command should open up the spec modal immediately,
// no need for sub commands or pressing enter. It should just work.» Two
// gestures with a settle between them: the long press MOUNTS the pill, and
// the tap is only driven once the pill is drawn.
describe('`setup` under the pill', () => {
	const MODAL = FIELD_FORM;
	const specButton = (page) => pane(page, 'cmd').locator('[data-command="setup"]');
	const line = (page) => page.locator('.prompt-bar input').first();

	// da-upig4, vividn, 2026-11-11: «when you have a field pill selected and go to setup, and the field pill is active (which it should remain)».
	test('long press, tap `setup`: the modal is open on that field, and the pill stays', async () => {
		await seeded(async (app) => {
			const { page } = app;
			await longPress(page, 'mood');
			await fieldPill(page).waitFor();

			// It opens a place (da-hbrfg), so it wears the `›`.
			assert.equal(await specButton(page).getAttribute('data-act'), 'open');
			await specButton(page).click();
			await page.locator(`${MODAL}[aria-label="the spec of mood"]`).waitFor();
			assert.equal(await page.locator(`${MODAL} h2`).innerText(), 'mood');
			assert.equal(await page.locator(`${MODAL} [data-verb="switch"]`).getAttribute('aria-checked'), 'true');
			assert.equal(await fieldPill(page).count(), 1, 'the tap spent the pill');
			assert.equal(await line(page).inputValue(), '', 'the tap wrote a line as well');

			// And what it saves is the one `setup F`, with no pill after it.
			await page.locator(`${MODAL} input.description`).fill('how it feels');
			await setupCommand(page);
			await until(async () => (await app.echoes()).at(-1), (e) => /^setup mood --from-json /.test(e));
			await page.evaluate(() => window.datum.shell.leavePlace());
			await page.locator(MODAL).waitFor({ state: 'detached' });
			await app.idle();
			assert.match((await app.echoes()).at(-1), /^setup mood --from-json /);
			assert.deepEqual(app.errors, []);
		});
	});

	// Brought from another pane (da-wz84y): cancel and save go back; revert stays. Commands, not buttons (da-r674m).
	test('long press, tap `setup`: it has cancel as well as save, revert and redo, and cancel and save go back to the page', async () => {
		await seeded(async (app) => {
			const { page } = app;
			const dialog = page.locator('dialog.sheet[data-place="fieldlist"]');
			const button = (name) => setupCommand(page, name === 'commit' ? undefined : name);
			const description = page.locator(`${MODAL} input.description`);
			// The pill stays through the tap and the leaving (da-upig4), so one hold serves both.
			await longPress(page, 'mood');
			for (const leave of ['cancel', 'commit']) {
				await fieldPill(page).waitFor();
				await specButton(page).click();
				await page.locator(`${MODAL}[aria-label="the spec of mood"]`).waitFor();
				assert.deepEqual(await setupCommands(page), [['save', false], ['revert', false], ['redo', false], ['cancel', true]]);
				await description.fill(`by ${leave}`);
				await button('revert');
				await until(() => description.inputValue(), (v) => v === '');
				assert.equal(await dialog.isVisible(), true, 'Revert left');
				await description.fill(`by ${leave}`);
				await button(leave);
				await dialog.waitFor({ state: 'detached' });
				await app.idle();
			}
			assert.equal(JSON.parse((await app.run(['setup', 'mood', '--json'])).stdout).description, 'by commit', 'Cancel saved, or Save did not');
			assert.deepEqual(app.errors, []);
		});
	});

	test('a field with no spec opens on the verb question, its name already in', async () => {
		await seeded(async (app) => {
			const { page } = app;
			// Logging declares a field, so its spec is taken away after.
			await app.submit('moment tea');
			await app.run(['setup', 'tea', '--delete']);
			assert.match((await app.run(['setup', 'tea', '--json'])).stdout, /No spec defined/, 'tea has a spec to edit');
			await chip(page, 'tea').waitFor();
			await longPress(page, 'tea');
			await fieldPill(page).waitFor();

			await specButton(page).click();
			await page.locator(`${MODAL}[aria-label="track a field"]`).waitFor();
			assert.equal(await fieldNamed(page), 'tea');
			assert.deepEqual(await page.locator(`${MODAL} [data-verb][aria-checked="true"]`).evaluateAll((all) => all.map((b) => b.dataset.verb)), ['occur']);
			assert.equal(await fieldPill(page).count(), 1, 'the tap spent the pill');

			// Dismissed, it runs nothing, and the pill stays: the tap kept it (da-upig4).
			await setupCommand(page, 'cancel');
			await page.locator(MODAL).waitFor({ state: 'detached' });
			await app.idle();
			assert.equal(await fieldPill(page).count(), 1, 'a dismiss took the pill');
			assert.match((await app.run(['setup', 'tea', '--json'])).stdout, /No spec defined/, 'a dismiss declared tea');
			assert.deepEqual(app.errors, []);
		});
	});

	// With no pill there is no subject, and `setup` has no subcommands to
	// open (da-ez40f): it opens the widget on a new field, as `track` does.
	// da-ez40f: typed, `setup` and `setup F` run and open the widget, on F.
	test('typed, `setup` opens the widget on a new field', async () => {
		await seeded(async (app) => {
			const { page } = app;
			await app.submit('setup');
			await page.locator(`${MODAL}[aria-label="track a field"]`).waitFor();
			assert.equal(await fieldNamed(page), '');
			assert.deepEqual(app.errors, []);
		});
	});

	test('typed, `setup mood` opens the widget on mood', async () => {
		await seeded(async (app) => {
			const { page } = app;
			await app.submit('setup mood');
			await page.locator(`${MODAL}[aria-label="the spec of mood"]`).waitFor();
			assert.equal(await page.locator(`${MODAL} h2`).innerText(), 'mood');
			assert.deepEqual(app.errors, []);
		});
	});

	test('with no pill, `setup` opens the field widget on a new field', async () => {
		await seeded(async (app) => {
			const { page } = app;
			await (await reach(pane(page, 'cmd').locator('.bar'), 'setup')).click();
			await page.locator(`${MODAL}[aria-label="track a field"]`).waitFor();
			assert.equal(await fieldNamed(page), '');
			assert.deepEqual(app.errors, []);
		});
	});
});

// da-tu30m. vividn: «They pill a field, which then gives them a scrollable
// tail of that field, then they might tap a particular row in the tail to
// select that hid … So we need to somehow maintain the field filter, but
// have active in the input bar only the hid». The field is CONTEXT then:
// it narrows the panes and is in no command. The rules are
// `selection-pure.test.mjs`; this is the reader's flow through them.
describe('a field pill under a selected hid is context', () => {
	const PROMPT = '.prompt-bar form.line > .prompt';
	const BOX = '.prompt-bar input';
	const hidPill = (page) => page.locator('.prompt-bar .pill.hid');
	/** The tail lists coffee and nothing else. */
	const onlyCoffee = () => {
		const cells = [...document.querySelectorAll('section[data-pane="tail"] tbody td.field')];
		return cells.length > 0 && cells.every((td) => td.textContent.trim() === 'coffee');
	};

	/** Pill coffee, and select a row of the tail it narrowed: the row's hid. */
	async function pillThenSelect(app) {
		const { page } = app;
		await hold(page, 'coffee');
		await page.waitForFunction(onlyCoffee);
		const row = pane(page, 'tail').locator('tbody tr[data-hid]').first();
		const hid = await row.getAttribute('data-hid');
		await row.click();
		await hidPill(page).waitFor();
		return hid;
	}

	test('a locked field keeps showing its lock while it is context', async () => {
		await seeded(async (app) => {
			const { page } = app;
			const ring = () => fieldPill(page).evaluate((el) => getComputedStyle(el).boxShadow);
			await pillThenSelect(app);
			await fieldPill(page).and(page.locator('.context')).waitFor();
			assert.match(await ring(), / 0px 0px 0px 1px inset$/, 'unlocked context');

			await page.evaluate(() =>
				window.datum.bar.setPills(window.datum.bar.pills().map((p) => (p.kind === 'field' ? { ...p, locked: true } : p)))
			);
			await fieldPill(page).and(page.locator('.context.locked')).waitFor();
			assert.match(await ring(), / 0px 0px 0px 2px inset$/, 'a locked context pill looks unlocked');
			assert.deepEqual(app.errors, []);
		});
	});

	// da-05oit: «Only that field's pill goes. Other pills, and the typed
	// line, stay.» The entry tapped after the field shows its cards
	// (da_3rz5cjnp), whose Back takes the hid and opens the field again
	// (da-z45a6); the field's Back then takes its pill.
	test('Back takes the hid, then the field pill alone: the typed line stays', async () => {
		await seeded(async (app) => {
			const { page } = app;
			await pillThenSelect(app);
			await page.locator(BOX).fill('hello');

			await pane(page, 'bar').locator('[data-entry] [data-back]').click();
			await hidPill(page).waitFor({ state: 'detached' });
			assert.equal(await fieldPill(page).count(), 1, 'the field pill went with the hid');
			await pane(page, 'bar').locator('[data-open-field="coffee"]').waitFor();
			await pane(page, 'bar').locator('[data-back]').click();
			await fieldPill(page).waitFor({ state: 'detached' });
			assert.equal(await page.locator(BOX).inputValue(), 'hello', 'the typed line went with the field');
			assert.deepEqual(app.errors, []);
		});
	});

	// The field open in collect (da-z45a6), the first Escape is collect's Back, as
	// for a field tapped open (da-al892): the field goes, and the hid stays; then
	// the hid. The pills opened no commands over the output: this page shows a
	// command pane of its own (da_0flbontc).
	test('Escape is Back first: the field goes and the hid stays; then the hid', async () => {
		await seeded(async (app) => {
			const { page } = app;
			await pillThenSelect(app);
			await page.locator(BOX).focus();
			assert.equal(await page.evaluate(() => window.datum.bar.commands()), false, 'a pill opened the commands beside the pane');

			await page.keyboard.press('Escape');
			await fieldPill(page).waitFor({ state: 'detached' });
			assert.equal(await hidPill(page).count(), 1, 'the first Escape took the hid too');
			// The refs landing between the key and its peel relabel the hid pill,
			// a new object saying the same line: the key still peels (da_zttv8pu7).
			await page.evaluate((box) => {
				document.querySelector(box).dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
				const { bar } = window.datum;
				bar.setPills(bar.pills().map((p) => ({ ...p, sections: p.sections?.map((s) => ({ ...s, text: '_1' })) })));
			}, BOX);
			await hidPill(page).waitFor({ state: 'detached' });
			assert.deepEqual(app.errors, []);
		});
	});

	// LAST of the four: its `get` writes (the first `get` of an entry moves
	// the database's change counter), which spends the seeded page (da-h1pi9).
	test('the tail stays narrowed, the field stands between the ❯ and the box, and the hid’s commands come back', async () => {
		await seeded(async (app) => {
			const { page } = app;
			const hid = await pillThenSelect(app);

			await fieldPill(page).and(page.locator('.context')).waitFor();
			const [field, prompt, box] = await Promise.all(
				[fieldPill(page), page.locator(PROMPT), page.locator(BOX)].map((l) => l.boundingBox())
			);
			assert.ok(field.x >= prompt.x + prompt.width, 'the context is not right of the ❯');
			assert.ok(field.x + field.width <= box.x, 'the context is not left of the box');
			assert.ok((await hidPill(page).boundingBox()).x >= box.x, 'the hid is not in the line');
			assert.ok(await page.evaluate(onlyCoffee), 'the tail widened');
			// Outlined, not filled: the reader tells the two roles apart.
			assert.equal(await fieldPill(page).evaluate((el) => getComputedStyle(el).backgroundColor), 'rgba(0, 0, 0, 0)');

			await page.waitForFunction(() => document.querySelector('[data-command="get"]'));
			const under = await commands(page);
			for (const name of ['get', 'delete', 'retime', 'history'])
				assert.ok(under.includes(name), `${name} is hidden under a field and an hid`);

			// A press carries no field: the echo is the hid's command alone.
			const echoes = await page.evaluate(() => document.querySelectorAll('.cli .echo').length);
			await pane(page, 'cmd').locator('button[data-command="get"]').click();
			await page.waitForFunction((n) => document.querySelectorAll('.cli .echo').length > n, echoes);
			await app.idle();
			assert.equal((await app.echoes()).at(-1), `get ${hid}`);
			// The hid was spent; the field was not, and is an argument again.
			await hidPill(page).waitFor({ state: 'detached' });
			assert.equal(await fieldPill(page).count(), 1, 'the press spent the context');
			assert.equal(await fieldPill(page).and(page.locator('.context')).count(), 0);
			assert.deepEqual(app.errors, []);
		});
	});
});
