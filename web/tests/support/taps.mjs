// Tap EVERY button (da-y0ocz): the double outline ⇔ the tap wrote or ran
// something. Rule 1 of the design language — DOUBLE acts now; SINGLE arms,
// opens or fills; NONE is display — held not per widget but across the
// whole of a seeded page, the shipped layout at a desktop and a phone
// size. `act-guard.test.mjs` holds the source to one door (`use:act`);
// this holds what that door draws to what a tap then DOES.
//
// A file per page (`act-taps-desktop`, `act-taps-phone`, and
// `act-taps-commands`, a desktop tree with the commands pane the shipped
// ones lost in da-mwp4m): node's budget is per FILE, and the first two
// together took 201 s of its 300 under load.
//
// "Ran" is the bar's receipt (`bar.last()`, a fresh object for every
// command anything runs) moving; "wrote" is the database's change counter
// moving — SQLite's header, read without a CLI process. An
// IGNORED field that acts draws a double DASHED line (da-nmna0) — a dashed
// border with a dashed outline inside it — and counts as double here.
//
// Each tap is taken on the page as it was seeded: `reset` puts the layout,
// the line, the menus and the modals back, and the database's seeded bytes
// only if the tap wrote. Twice over: the page idle,
// and with `occur ` on the line — which is what draws Send, the ×, and
// the fields under a pending verb.
//
// And the one other mark (da-vteda): a trailing chevron `›` ⇔ the tap
// opened a modal — a `<dialog>`, a sheet, a confirm, or the browser's own
// (`prompt`, a file picker). The chevron is `[data-act='open']`'s alone
// (app.css), so a button that wears one says `open`, and one that opens a
// modal without saying so is named here.
// Except a `+` face (da-pmmgm): it says `open` and wears none, the `+`
// saying it already. Read here off the FACE, not off app.css's `.add`, so
// a `+` that lost the class is named as well as a chevron that came back.
// And a tap that takes the person back to another pane wears one too
// (`data-away`, da-wz84y: the setup widget's Cancel and Save when it was
// brought there), whatever its kind, and opens no modal.
//
// The sweeps run on staging and main pushes, NOT on a PR (da-v7y8x, vividn
// 2026-10-19): 151 s over the six act-taps files, and a red on staging is
// caught within the hour and reverted. ci.yml sets `DATUM_TEST_PR=1` on a
// pull_request run, which skips them by name, map selection or not; the
// rest of each file (a reset's restore) runs there too. But a PR whose diff
// adds or takes out a `use:act` line runs them live (da-isvl4, vividn
// 2026-11-03): `testmap.mjs select` picks them and writes SWEEP, and ci.yml
// then sets `DATUM_TEST_SWEEP=1`, which wins over `DATUM_TEST_PR`.

import { before, after, describe, test } from 'node:test';
import assert from 'node:assert/strict';
import { changeCounter, ready, settled, sharedApp, startApp, stopApp } from './app.mjs';
import { until } from './until.mjs';
import { toggleOption } from './layout.mjs';
import { fold } from './bar.mjs';
import { FIXTURE, MOOD } from './fields.mjs';
import { resolveLibAsSource } from './libhook.mjs';

resolveLibAsSource();
const { layersArgv } = await import('../../src/lib/panes.ts');

const sweep = process.env.DATUM_TEST_PR === '1' && process.env.DATUM_TEST_SWEEP !== '1' && 'staging-only: the double-outline sweep runs on staging and main pushes, not on a PR (da-v7y8x)';

/**
 * Every shape of field, one of them ignored (`run`, a point). `stats
 * --last-month` fills the stats cache back past any week this month began in:
 * else, in a month's first days, the stats pane's month reaches back less far
 * than its week, and the tap on «week» writes that derived cache. The day
 * strip's check of the days it holds (`dayview --digests`) keeps each past
 * day's digest, so a tap whose pane checks held days would write that one
 * (da-7z5i9): the month `heldDays` keeps, either way up, kept last, after
 * every write that reaches a day. Built by the page's own `layersArgv`, as
 * the key is every flag it sets, so the two cannot drift: from any 32 dates in
 * a row, whose days back, 0 to 31, count from the run's today once
 * `--end-date` (which keys no day) is dropped. Today's is drawn, not kept.
 */
const kept = (vertical) => {
	const day = (back) => new Date(Date.UTC(2026, 0, 31 - back)).toISOString().slice(0, 10);
	const argv = layersArgv(Array.from({ length: 32 }, (_, back) => day(back)), vertical, true);
	argv.splice(argv.indexOf('--end-date'), 2);
	return argv.join(' ');
};
const SEED = [
	...FIXTURE,
	...MOOD,
	'occur run -t 0800',
	'ignore run',
	'stats --last-month',
	kept(false),
	kept(true)
];

/** Where the database's change counter stands: it moves on every write. */
const writes = (app) => changeCounter(app.page);

/**
 * Every button a reader can tap, keyed by where it is and what it says, and
 * whether it LOOKS as if it acts. `mark` also tags that key's button, so a
 * locator can click it.
 */
const survey = (page, { within, mark, layer } = {}) =>
	page.evaluate(
		({ within, mark, layer }) => {
			document.querySelector('[data-tap]')?.removeAttribute('data-tap');
			const seen = new Map();
			const out = [];
			// A `layer` survey is of the dialog or menu `open` tagged, and of
			// nothing over or under it; a page survey is of no layer at all.
			const root = layer ? document.querySelector('[data-layer]') : null;
			for (const b of (root ?? document).querySelectorAll(within ? `:is(${within}) button` : 'button')) {
				const box = b.getBoundingClientRect();
				const style = getComputedStyle(b);
				if (
					b.disabled ||
					b.tabIndex === -1 ||
					// The output section is the LAST command's result — whichever
					// ran, gone once a reseed runs quietly — so it is not the page.
					b.closest('dialog, [role="dialog"], [role="menu"]') !== root ||
					b.closest('.prompt-bar .section.output') ||
					style.pointerEvents === 'none' ||
					!b.checkVisibility({ visibilityProperty: true }) ||
					box.width === 0 ||
					box.height === 0
				)
					continue;
				const where = b.closest('[data-title]')?.dataset.title ?? (b.closest('.prompt-bar') ? 'bar' : 'page');
				// Keyed by what the button IS, not by a label that tracks its state:
				// an entry's hid toggle names whichever entry ran last, and the
				// output handle says what its tap will do as the bar stands.
				const what = (b.dataset.field ?? b.dataset.command ?? b.getAttribute('aria-label') ?? b.textContent.trim())
					.replace(/^full id .*/, 'full id')
					.replace(/^window handle \d.*/, 'the clock handle')
					.replace(/^(open the output section|open the history full screen|collapse the history to one row)$/, 'the output handle');
				const base = `${where}: ${what}`;
				const n = (seen.get(base) ?? 0) + 1;
				seen.set(base, n);
				const key = n === 1 ? base : `${base} #${n}`;
				const double =
					style.borderTopStyle === 'double' || (style.borderTopStyle === 'dashed' && style.outlineStyle === 'dashed');
				const chevron = getComputedStyle(b, '::after').content.includes('›');
				const plus = b.textContent.trim().endsWith('+');
				if (key === mark) b.dataset.tap = '';
				// Past the edge of collect's room (da-w6437), or under its now strip,
				// which the rows pan beneath (da-1uvtg): clipped, and reached by a
				// drag on the cluster, not by a scroll into view.
				const room = b.closest('.room');
				const [cx, cy] = [box.left + box.width / 2, box.top + box.height / 2];
				const over = (r) => !!r && cx >= r.left && cx <= r.right && cy >= r.top && cy <= r.bottom;
				const clipped =
					!!room && (!over(room.getBoundingClientRect()) || over(room.closest('.bar')?.querySelector(':scope > [data-strip]')?.getBoundingClientRect()));
				out.push({ key, double, chevron, plus, clipped, away: 'away' in b.dataset, kind: b.dataset.act ?? null });
			}
			return out;
		},
		{ within, mark, layer }
	);

/** The layout world as the page shows it: what a tap may have moved. */
const world = (page) =>
	page.evaluate(() => JSON.stringify([window.datum.layout.current(), localStorage.getItem('datum.layout.root.v1')]));

/**
 * The layout world `app.kept` holds — the tree, and this device's layout
 * keys — put back through the store's own setter: whether that is the
 * world `solo` left.
 */
async function putBack(app) {
	await app.page.evaluate(([tree, stored]) => {
		window.datum.layout.apply(() => tree);
		for (const key of Object.keys(localStorage)) if (key.startsWith('datum.layout.')) localStorage.removeItem(key);
		for (const [key, value] of Object.entries(stored)) localStorage.setItem(key, value);
	}, app.kept);
	await ready(app.page);
	await settled(app);
	return (await world(app.page)) === app.world;
}

/**
 * The page as seeded, with `line` typed on it — in layout mode, with
 * `layout` (da-vvcxc). `home` closes what a tap opened; the layout world is
 * put back only when the tap moved it, and the database only when it wrote
 * — and most taps do neither.
 */
async function reset(app, line, layout = false) {
	const { page } = app;
	// A tour a menu's «? help» started (da-7dflk) stands over the page: Escape ends it.
	if ((await page.locator('.tour').count()) > 0) {
		await page.keyboard.press('Escape');
		await page.locator('.tour').waitFor({ state: 'detached' });
	}
	await app.home();
	// Out of layout mode with the page as it was when the mode was entered.
	await page.evaluate(() => window.datum.mode.discard());
	// A maximize is view state no `solo` puts back (maximize.ts).
	// Help armed (`help.ts`) explains the next tap instead of acting it:
	// Escape disarms it. Armed from the commands widget's Help or from the
	// root bar's (?), which is the one a page without the commands pane has
	// (collect, da-mwp4m).
	if ((await page.locator('.command.help.armed, .top-bar .help.armed').count()) > 0) await page.keyboard.press('Escape');
	// The `❯` leaves the commands over the output (da-xw655), the top layer,
	// which Escape takes before the history under it.
	if ((await page.locator('#bar-commands').count()) > 0) {
		await page.keyboard.press('Escape');
		await page.locator('#bar-commands').waitFor({ state: 'detached' });
	}
	// The brand's ▴ leaves the databases in the tabs' places (da_mrpfl0fl): a second press puts the tabs back.
	if ((await page.locator('#db-picker').count()) > 0) {
		await page.locator('button.brand[aria-expanded="true"]').first().click();
		await page.locator('#db-picker').waitFor({ state: 'detached' });
	}
	// The bar's handle, tapped at the row, leaves the history full screen over
	// the page (da-0b2vy): Escape brings it back to the row.
	if ((await page.locator('.log.full').count()) > 0) {
		await page.keyboard.press('Escape');
		await page.locator('.log.full').waitFor({ state: 'detached' });
	}
	// A widget option a tap set holds for the session, which a reset that takes
	// no `solo` keeps: forgotten, and the collect widget's own put back below.
	const session = () => page.evaluate(() => JSON.stringify(window.datum.layout.session()));
	if (app.session !== undefined && (await session()) !== app.session)
		await page.evaluate(() => window.datum.layout.forgetSession());
	const big = page.locator('button.maximize[aria-label^="restore"]');
	if ((await big.count()) > 0) await big.first().click();
	// A bar a tap drilled into — a field's states, a command's subcommands
	// or flags — backed out of, as a reader would.
	for (let back; (back = page.locator('.bar [data-back]')), (await back.count()) > 0; ) await back.first().click();
	// A pill a tap made and wrote nothing with (collect's time section, da-us1n1)
	// taken off, as its × would: a length left on the bar hides the moments.
	await page.evaluate(() => (window.datum.bar.setPills([]), window.datum.cursor.set(null)));
	// Its options a tap left open, closed as Escape closes them.
	if ((await page.locator('[data-when-more]').count()) > 0) {
		await page.keyboard.press('Escape');
		await page.locator('[data-when-more]').waitFor({ state: 'detached' });
	}
	// Once seeded, the layout goes back without the database: whether the
	// tap wrote is the counter's to say, below. The world the first `solo`
	// left is put straight back (da-vop9n), and `solo` taken again only
	// where that does not reproduce it — or after a tap that saved a
	// layout, which `solo`'s wipe deletes and a tree put back would keep.
	if (
		app.seeded === undefined ||
		((await world(page)) !== app.world &&
			((await changeCounter(page, '_internal')) !== app.layouts || !(await putBack(app))))
	) {
		await app.solo(undefined, { keepDb: app.seeded !== undefined });
		app.world = await world(page);
		app.kept = await page.evaluate(() => [
			window.datum.layout.current(),
			Object.fromEntries(Object.entries(localStorage).filter(([key]) => key.startsWith('datum.layout.')))
		]);
	}
	// The seeded file's own bytes back (`restore`), which keep its undo trail
	// — a `db restore -` would not, and `command: undo` would then write
	// nothing. Seeded line by line only where the page has kept no bytes.
	if ((await writes(app)) !== app.seeded && !(await app.restore())) {
		await app.empty();
		// Through the quiet door, and one redraw over all of it.
		for (const line of SEED) assert.equal((await app.runLine(line)).code, 0, line);
		await app.redraw();
		app.seeded = await writes(app);
		await app.keep();
	}
	assert.equal(await writes(app), app.seeded, 'the database is back as seeded');
	// The session's «show ignored fields», which `solo` forgets, as does the
	// tap before that closed or changed the pane it was set on. Read once the
	// bar is drawn, or a bar still mounting reads as the option off.
	await page.locator('.bar [data-field="coffee"]').waitFor();
	if ((await page.locator('.bar [data-field="run"]').count()) === 0) {
		const id = await page.locator('section.pane[data-title="collect"]').first().getAttribute('data-pane');
		await toggleOption(page, id, 'show ignored fields');
		await page.locator('.bar [data-field="run"]').waitFor();
	}
	app.session = await session();
	// What a layer's buttons need in `_internal` (`everyLayer`'s plan), put
	// back whenever something there moved — a layout's save as much as a
	// plan's delete.
	if (app.internal !== undefined && (await changeCounter(page, '_internal')) !== app.internal) {
		for (const argv of INTERNAL) await app.run(argv);
		app.internal = await changeCounter(page, '_internal');
	}
	app.layouts = await changeCounter(page, '_internal');
	// The output as every load leaves it, closed, whatever the presses above did to it (da_u6ng35af).
	await fold(page);
	if (line) {
		await page.locator('.prompt-bar input').fill(line);
		await page.locator('.prompt-bar .send').waitFor();
	}
	if (layout) await page.evaluate(() => window.datum.mode.enter());
	await app.idle();
	// The rows' glide the line set off run out (`.spot.shelf.glide`): a survey
	// reads where a button rests, and the room's pan, which no reset puts
	// back, may rest it under the now strip (da-1uvtg).
	await page.evaluate(async () => {
		await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
		await Promise.all(document.getAnimations().filter((a) => a instanceof CSSTransition).map((a) => a.finished.catch(() => {})));
	});
}

/**
 * Watch for the modal a tap may open — a `<dialog>`, or the browser's own
 * (`prompt`, a file picker), which no survey of the page can see — and
 * return what says, once the tap has settled, whether one opened. The save
 * picker is the one Playwright does not report, so a stand-in takes its
 * place: it says it opened, and is cancelled, as a reader may.
 *
 * Asked with `wait`, it gives a modal that long to turn up — every tap that
 * SAYS it opens is, a `+` face as much as a `›`: Track + opens a place
 * (da-fu29p). `idle()` is no
 * command in flight at one instant, and a place opened as a tab lands at
 * the end of a slide: when commands took hundreds of ms in a test's private
 * profile they covered the slide, and once they did not the slide was read
 * half way (da-o3sns).
 */
async function watchModals(page) {
	const front = () => page.evaluate(() => window.datum.layout.current().root.tabs.at(window.datum.layout.current().root.active)?.id);
	const was = await front();
	await page.evaluate(() => {
		document.querySelectorAll('dialog[open]').forEach((d) => (d.seen = true));
		window.savePicked = false;
		window.showSaveFilePicker = async () => {
			window.savePicked = true;
			throw new DOMException('cancelled', 'AbortError');
		};
	});
	let native = false;
	const dialog = (d) => ((native = true), void d.dismiss());
	const chooser = () => (native = true);
	page.on('dialog', dialog).on('filechooser', chooser);
	const opened = () =>
		page.evaluate((was) => {
			// A PLACE (`openPlace`, da-6du3o) opens as a modal or as a tab in the
			// bar's slot by the screen (da-jozgv, da_i6mpb36b), as does a layout the
			// chooser puts there; either way the tap opened it.
			const { root } = window.datum.layout.current();
			const tab = root.tabs[root.active];
			const place = tab?.id !== was && tab?.layout !== undefined;
			return place || window.savePicked || [...document.querySelectorAll('dialog[open]')].some((d) => !d.seen);
		}, was);
	return async (wait = 0) => {
		for (const end = Date.now() + wait; !native && !(await opened()) && Date.now() < end; )
			await new Promise((r) => setTimeout(r, 50));
		page.off('dialog', dialog).off('filechooser', chooser);
		return native || (await opened());
	};
}

/**
 * Where a tap's chevron disagrees with its kind or with what it opened:
 * `null` where all three agree. The kind on its own too, so a `›` some
 * stray rule drew on a button that opens nothing is named as well.
 */
const chevronWrong = (t) =>
	t.chevron !== ((t.kind === 'open' && !t.plus) || t.away)
		? `${t.chevron ? 'wears a ›' : 'wears no ›'} as ${t.kind ?? 'no kind'}${t.plus ? ' with a + face' : ''}${t.away ? ', going back' : ''}`
		: (t.kind === 'open') === t.modal
			? null
			: t.modal
				? `opened a modal, and wears no › (${t.kind ?? 'no kind'})`
				: `says open${t.plus ? ' (a + face)' : ', wears a ›,'} and opened no modal`;

/** Tap `key` on a freshly reset page and say what the tap did. */
async function tap(app, key, line, within) {
	const { page } = app;
	await reset(app, line);
	// Waited for: a maximized nowview put back says its handle by the picture it had (`-2m`, then `-4m`) until it is
	// drawn at its own size, which may be after the page is idle (da_bcxqqszq).
	const seek = async () => (await survey(page, { within, mark: key })).find((b) => b.key === key);
	const found = await until(seek, Boolean).catch(() => undefined);
	assert.ok(found, `${key}: not on the page after a reset`);
	// A second on, so a tap that logs does not collide with the seed's own `now`.
	await app.clock.forward(1000);
	await page.evaluate(() => (window.__lastRun = window.datum.bar.last()));
	const opened = await watchModals(page);
	// A button the room clips is pressed where it is: what it does is the
	// question here, and reaching it is `fields-center.test.mjs`'s drag.
	if (found.clipped) await page.locator('[data-tap]').dispatchEvent('click');
	else await page.locator('[data-tap]').click();
	// A press dispatches, and the run starts a frame or two behind it.
	await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
	await app.idle();
	const modal = await opened(found.kind === 'open' ? 2000 : 0);
	const ran = await page.evaluate(() => window.datum.bar.last() !== window.__lastRun);
	// `reset` left the counter at `seeded`.
	const wrote = (await writes(app)) !== app.seeded;
	return { ...found, modal, acted: ran || wrote, ran, wrote };
}

/** Every button, tapped; the ones whose look and whose deed disagree, by label. */
async function tapAll(app, line, within) {
	await reset(app, line);
	const keys = (await survey(app.page, { within })).map((b) => b.key);
	const wrong = [];
	const acted = [];
	for (const key of keys) {
		const t = await tap(app, key, line, within);
		if (t.acted) acted.push(key);
		if (t.double !== t.acted)
			wrong.push(`${key} (${t.kind ?? 'no kind'}): ${t.double ? 'double, and did nothing' : `single, and ${t.wrote ? 'wrote' : 'ran'}`}`);
		if (chevronWrong(t)) wrong.push(`${key}: ${chevronWrong(t)}`);
	}
	return { keys, acted, wrong };
}

/**
 * Every button at one screen, tapped: `must` is what its survey has to see,
 * and see act — a survey that found nothing that acts would pass for the
 * wrong reason.
 */
export function everyButton(screen, options, must) {
	before(startApp);
	after(stopApp);
	describe(`every button at the ${screen} size`, () => {
		const shared = sharedApp(options);

		test('idle: a double outline is exactly a tap that wrote or ran, a › one that opened a modal', { skip: sweep }, async () => {
			const { keys, acted, wrong } = await tapAll(await shared());
			console.log(`# ${keys.length} buttons tapped, ${acted.length} acted`);
			assert.deepEqual(wrong, []);
			for (const key of must) {
				assert.ok(keys.includes(key), `${key} not surveyed; saw ${keys.join(', ')}`);
				assert.ok(acted.includes(key), `${key} did nothing; acted: ${acted.join(', ')}`);
			}
		});

		test('with `occur ` on the line: the bar and the widgets it changes', { skip: sweep }, async () => {
			const within = '.prompt-bar, section.pane[data-title="collect"], section.pane[data-title="command"]';
			const { keys, acted, wrong } = await tapAll(await shared(), 'occur ', within);
			console.log(`# ${keys.length} buttons tapped, ${acted.length} acted`);
			assert.deepEqual(wrong, []);
			for (const key of ['bar: run the line', 'collect: coffee']) {
				assert.ok(keys.includes(key), `${key} not surveyed; saw ${keys.join(', ')}`);
				assert.ok(acted.includes(key), `${key} did nothing; acted: ${acted.join(', ')}`);
			}
		});

		// The control on `reset`'s restore (da-vop9n): the seed's own rows come
		// back, hids and all — a seed run again mints new ones — and the undo
		// trail with them, so `undo` undoes the seed exactly as it first did.
		test('a reset after a write puts the seeded file back, undo trail and all', async () => {
			const app = await shared();
			await reset(app);
			const seeded = await app.tailRows();
			// What it said and wrote, not how long it took.
			const undone = async () => {
				const { code, stdout, stderr, changed } = await app.run(['undo']);
				return { code, stdout, stderr, changed };
			};
			const undo = await undone();
			assert.equal(undo.code, 0, undo.stderr);
			assert.notEqual(await writes(app), app.seeded, 'the undo wrote');
			await reset(app);
			assert.deepEqual(await app.tailRows(), seeded);
			assert.ok((await tap(app, 'collect: coffee', 'occur ')).wrote, 'the tap wrote');
			await reset(app);
			assert.deepEqual(await app.tailRows(), seeded);
			assert.deepEqual(await undone(), undo);
			await reset(app);
		});
	});
}

// ---- the layers: sheets, dialogs and menus (da-juku7) ----------------------
//
// The page survey skips every button inside a dialog or a menu, which is how
// «Delete plan» deleted at once from a button drawn as display (#241). So
// `everyLayer` taps every button on the page that is not drawn as acting,
// and follows each one that OPENS a layer — a `<dialog>`, a `role=dialog`
// card, a `role=menu` — surveying the buttons within it under the page's
// rule, and deeper where a button there opens another: three layers at
// most: settings' Backups sheet and the confirm behind «Delete plan» are
// two (the gear's menu was the third until da_ny50xf4t). "Wrote" counts `_internal` too, where plans and saved
// layouts live.
//
// A layer is surveyed once per kind: two openers whose layers hold the same
// buttons (every pane's layout-mode menu, say) are one survey, named for
// the first.

/** A layer: a modal, a card that says it is a dialog, or a menu. */
const LAYERS = 'dialog[open], [role="dialog"], [role="menu"]';

/**
 * A backup plan, so the Backups sheet has one to delete — on `memory`, the
 * tab's own bucket, which needs no network (`backups.ts`). Put back by
 * `reset` whenever `_internal` moves. It backs up no database: one that it
 * did would be overdue, and the page's minute check (`backups.ts`) backed
 * it up whenever a walk ran past a minute — a `Restore` button, and its
 * confirm, turning up in the sheet halfway through.
 */
const PLAN = { name: 'taps', kind: 'memory', config: { bucket: 'taps' }, dbs: [], every: 3600, slots: null };
const INTERNAL = [
	['--db', '_internal', 'delete', 'backup_plan:taps'],
	['--db', '_internal', 'occur', 'backup_plan', '--id', '%name', '-k', 'name="taps"', '-k', `plan=${JSON.stringify(PLAN)}`]
];

/**
 * The buttons in a layer this walk does not tap, by path, each with why:
 * a deed neither counter can see, or one that needs what a walk has not got.
 * Each must be met, so the list cannot outlive its buttons.
 */
const SKIP = {
	'settings: Backups › backups: Back up now': "writes the plan's destination, the tab's memory bucket, which no counter reads",
	'settings: Backups › backups: Test connection': "needs the network, an S3 endpoint (s3.test.mjs stubs it)",
	'settings: Backups › backups: Add plan': 'acts on a filled form only, which backups.test.mjs fills',
	'settings: Sync › sync: Sign in with a passkey':
		"opens the browser's passkey sheet, no modal of the page's, and needs an authenticator (syncaccount.test.mjs adds one)",
	'settings: Sign in with a passkey':
		"settings' door to the same sign-in: the browser's passkey sheet, no modal of the page's (syncaccount.test.mjs signs in by it)",
	'settings: Reset default layouts › page: reset':
		'writes over a saved layout of a name datum ships, and the seeded page has saved none',
	'settings: Factory reset… › page: Reset everything':
		'acts only with `reset` typed, and then deletes every database the walk runs on (factoryreset.test.mjs types it)'
};

/**
 * The layers a walk opens but does not follow, by path, each with why: the
 * same buttons as a layer another share walks, which a single walk would
 * have surveyed once. Each must be met, as `SKIP`'s.
 */
const ELSEWHERE = {
	'page: main › page: Change Widget':
		"the widget chooser, whose buttons a pane's «add a tab» holds too (act-taps-dialogs-pane); on the root it changes a widget `solo` does not put back"
};

/**
 * The layers every button of which opens, by path, each with why. A row's tab
 * can land after `press` looked, so a row that lost its kind could pass as
 * opening nothing (da_ae921ppb): its kind is held here, its deed by the walk.
 */
const OPENERS = {
	// The chooser of an empty place on the bar (da_i6mpb36b), More's menu before it; the middle's «⋯» is the same rows.
	'page: choose a layout for this tab': 'each row opens a layout, as a tab'
};

/** The paths above that only layout mode opens (da-vvcxc): a normal-mode share never meets them. */
const IN_LAYOUT_MODE = new Set(['page: main › page: Change Widget']);

/**
 * Tap `key` — on the page, or in the layer tagged `data-layer` — and tag
 * the layer that tap opened, if it opened one: its buttons' keys, or null.
 */
async function press(app, key, inLayer) {
	const { page } = app;
	await page.evaluate((sel) => document.querySelectorAll(sel).forEach((l) => (l.dataset.under = '')), LAYERS);
	// A layer can fill in after an await `idle()` cannot see — the Backups
	// sheet walks OPFS for its databases before it asks for the plans that
	// draw «Delete plan» — so the button is looked for until it turns up or
	// five seconds have passed.
	let found;
	for (const end = Date.now() + 5000; ; await new Promise((r) => setTimeout(r, 100))) {
		found = (await survey(page, { mark: key, layer: inLayer })).find((b) => b.key === key);
		if (found || Date.now() > end) break;
	}
	assert.ok(found, `${key}: not there after a reset`);
	const modal = await watchModals(page);
	// A button the room clips is pressed where it is: what it does is the
	// question here, and reaching it is `fields-center.test.mjs`'s drag.
	if (found.clipped) await page.locator('[data-tap]').dispatchEvent('click');
	else await page.locator('[data-tap]').click();
	await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
	await app.idle();
	found.modal = await modal(found.kind === 'open' ? 2000 : 0);
	const opened = await page.evaluate((sel) => {
		const fresh = [...document.querySelectorAll(sel)].filter((l) => !('under' in l.dataset));
		if (fresh.length === 0) return false;
		document.querySelector('[data-layer]')?.removeAttribute('data-layer');
		fresh.at(-1).dataset.layer = '';
		return true;
	}, LAYERS);
	return { ...found, opened: opened ? (await survey(page, { layer: true })).map((b) => b.key) : null };
}

/** The seeded page, with the layers `path`'s taps open, open — in layout mode, with `layout`. */
async function openPath(app, path, layout) {
	await reset(app, undefined, layout);
	for (const [i, key] of path.entries())
		assert.ok((await press(app, key, i > 0)).opened, `${path.slice(0, i + 1).join(' › ')}: opened nothing`);
}

/** Tap `key` in the layer `path` opens, and say what the tap did. */
async function tapIn(app, path, key, layout) {
	const { page } = app;
	await openPath(app, path, layout);
	await app.clock.forward(1000);
	await page.evaluate(() => (window.__lastRun = window.datum.bar.last()));
	const before = [await writes(app), await changeCounter(page, '_internal')];
	const t = await press(app, key, path.length > 0);
	const ran = await page.evaluate(() => window.datum.bar.last() !== window.__lastRun);
	const wrote = (await writes(app)) !== before[0] || (await changeCounter(page, '_internal')) !== before[1];
	return { ...t, acted: ran || wrote, ran, wrote };
}

/**
 * The page's openers, in four shares that together are all of them, one
 * file each: node's budget is per FILE, and the whole walk took 147 s on an
 * idle box — more than 300 on CI's lane. What costs is the menus that
 * reshape the layout, since every split, tab or layout they make is a `solo`
 * to put back: the root bar's (`layout`) and a pane's (`pane`) are a share
 * each, walked IN MODIFY MODE (da-vvcxc), where those menus are — the open
 * root tab's name is the root's, a pane's edit buttons the pane's. The
 * root's More is still in normal mode alone (da_ny50xf4t), so its chooser is
 * `rest`'s. A pane's `⋯` (`menu`), which holds its widget's options, is a share too, walked in
 * modify mode since a pane has no menu outside it (da_vmp1152r), since the
 * rest alone reached the cap on a loaded lane (da-4j2hw); every other layer
 * is `rest`, walked in normal mode.
 */
const ROOT_LAYOUT = /^page: main$/;
// A pane's edit-mode buttons (da_vmp1152r) but its `⋯`: the `+`, and the
// Split and Break out rows. Change Widget opens the `+`'s chooser, walked there.
const PANE_LAYOUT = /: (add a tab to the .* pane|Split|Break out)$/;
// A pane's `⋯`, which holds its widget's options one step in.
const PANE_MENU = /: menu of the .* (pane|tab)$/;
export const SHARES = {
	layout: { layout: true, test: (key) => ROOT_LAYOUT.test(key) },
	pane: { layout: true, test: (key) => PANE_LAYOUT.test(key) },
	// Every pane's `⋯` lists the same acts; what differs is its widget's options, one step in: each is walked.
	menu: { layout: true, each: true, test: (key) => PANE_MENU.test(key) },
	rest: { layout: false, test: (key) => !PANE_MENU.test(key) }
};

/**
 * Every layer a tap on an opener in `share` opens from the page, and each
 * layer that opens from those: `{ layers: [{ path, keys }], wrong, skipped }`,
 * `wrong` naming each button in a layer whose outline and deed disagree.
 */
async function walk(app, share, depth = 3) {
	const layers = [];
	const wrong = [];
	const skipped = [];
	const seen = new Set();
	const visit = async (path) => {
		await openPath(app, path, share.layout);
		const buttons = await survey(app.page, { layer: path.length > 0 });
		if (path.length > 0) layers.push({ path, keys: buttons.map((b) => b.key) });
		if (OPENERS[path.join(' › ')])
			for (const b of buttons.filter((b) => b.kind !== 'open')) wrong.push(`${[...path, b.key].join(' › ')}: says ${b.kind ?? 'no kind'}, in a layer of openers`);
		const next = [];
		for (const b of buttons) {
			// A double on the page acts, which the page's own survey holds.
			if (path.length === 0 && (b.double || !share.test(b.key))) continue;
			const named = [...path, b.key].join(' › ');
			if (SKIP[named]) {
				skipped.push(named);
				continue;
			}
			const t = await tapIn(app, path, b.key, share.layout);
			if (path.length > 0 && t.double !== t.acted)
				wrong.push(
					`${named} (${t.kind ?? 'no kind'}): ${t.double ? 'double, and did nothing' : `single, and ${t.wrote ? 'wrote' : 'ran'}`}`
				);
			if (chevronWrong(t)) wrong.push(`${named}: ${chevronWrong(t)}`);
			const kind = t.opened?.join('\n') && [...(share.each && path.length === 0 ? [b.key] : []), ...t.opened].join('\n');
			if (kind !== undefined && ELSEWHERE[named]) skipped.push(named);
			else if (kind !== undefined && !t.acted && path.length < depth && !seen.has(kind)) {
				seen.add(kind);
				next.push(b.key);
			}
		}
		for (const key of next) await visit([...path, key]);
	};
	await visit([]);
	return { layers, wrong, skipped };
}

/**
 * Every layer at one screen that the openers in `share` (`SHARES`) open,
 * and every button in it, tapped: `must` is the layer paths (joined by
 * ` › `) its walk has to reach — a walk that opened nothing would pass for
 * the wrong reason.
 */
export function everyLayer(screen, options, share, must) {
	// The hooks inside: a skipped walk launches no browser.
	describe(`every button in a layer at the ${screen} size, ${share} openers`, { skip: sweep }, () => {
		before(startApp);
		const shared = sharedApp(options);
		after(stopApp);

		test('a double outline is exactly a tap that wrote or ran, a › one that opened a modal, in every sheet, dialog and menu', async () => {
			const app = await shared();
			app.internal = -1;
			const { layers, wrong, skipped } = await walk(app, SHARES[share]);
			for (const { path, keys } of layers) console.log(`# ${path.join(' › ')}: ${keys.length} buttons`);
			for (const path of skipped) console.log(`# skipped ${path}: ${SKIP[path] ?? ELSEWHERE[path]}`);
			assert.deepEqual(wrong, []);
			const mine = [...Object.keys(SKIP), ...Object.keys(ELSEWHERE)].filter(
				(path) => SHARES[share].test(path.split(' › ')[0]) && IN_LAYOUT_MODE.has(path) === SHARES[share].layout
			);
			assert.deepEqual(mine.filter((path) => !skipped.includes(path)), [], 'skipped, and never met');
			const reached = layers.map((l) => l.path.join(' › '));
			for (const path of must) assert.ok(reached.includes(path), `${path} not reached; reached ${reached.join(' | ')}`);
		});
	});
}
