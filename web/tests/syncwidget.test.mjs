// The Sync widget (da-x4t0a, da-yoef7, da-5wlnr): this device's name, its
// person's @username and how the page's database stands at the top, then the
// grid, a row per device, each cell its last sync as a mark and its standing.
//
// The fixture is two chained databases beside the default `datum`, which
// is in no chain; the tests open the page on `home`. Their states are set
// without a network: members are admitted as a session would admit them
// (`sync new-invite`, which starts an open chain, then `sync handshake
// --invite`), a native copy's `describe` (its client and kind) comes over
// the pipe transport (`sync pipe ops` | `sync pipe apply`), and `sync
// record-session` says how each member's last session went. No tab leads
// `home` or `work`, so the only reachability is what a test broadcasts on
// the sync worker's own channel.
//
//            home        work
//   this     !           ◔
//   laptop   ✓           ◔      (one client, two native copies)
//   phone    ◔ to send   —
//   tablet   ! refused   —
//   watch    ◔ never     —

import test, { after, before, describe } from 'node:test';
import assert from 'node:assert/strict';
import { generateKeyPairSync } from 'node:crypto';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { nativeCopy, withWallClock } from './support/sync.mjs';
import { OPFS_DIR } from '../src/lib/databases.ts';
import { until } from './support/until.mjs';
import { dragged, taken } from './support/syncactions.mjs';
import { placeRoot } from './support/layout.mjs';

before(startApp);
after(stopApp);

const LAPTOP = 'laptop-01';
const REFUSED = 'connection refused by the relay';
const UNREACHED = 'could not reach kiosk: timed out';
const WIDGET = 'section.pane[data-title="sync"]';
/** Nothing here dials: the copies only pipe ops, so the relay is never asked. */
const NO_RELAY = { url: 'http://127.0.0.1:9' };

const endpointId = () =>
	generateKeyPairSync('ed25519').publicKey.export({ format: 'der', type: 'spki' }).subarray(-32).toString('hex');

/** `datum <argv>` in the page; its stdout. */
async function cli(app, argv, stdin) {
	const r = await app.page.evaluate(([a, s]) => window.datum.runQuiet(a, s), [argv, stdin]);
	assert.equal(r.code, 0, `${argv.join(' ')}: ${r.stderr}`);
	return r.stdout;
}

/** A native copy under the laptop's client: its `run`, which must succeed. */
async function laptop() {
	const copy = await nativeCopy(NO_RELAY);
	const run = async (argv, stdin) => {
		const r = await copy.run(argv, stdin, { DATUM_CLIENT_ID: LAPTOP });
		assert.equal(r.code, 0, `native ${argv.join(' ')}: ${r.stderr}`);
		return r.stdout;
	};
	// A read creates no database (da-ov6x5): `db migrate` makes it.
	await run(['db', 'migrate']);
	return { run, close: copy.close };
}

/**
 * Admit endpoint `id` on the copy `run` runs in, as a session redeeming an
 * invite does. A day to redeem it in.
 */
async function admit(run, id, label) {
	const { secret } = JSON.parse(await run(['sync', 'new-invite', '--expires', '1d']));
	// `--chain ''`: the redeemer is in no chain yet (da-mepav).
	await run(['sync', 'handshake', id, '--label', label, '--addr', '{}', '--invite', secret, '--chain', '']);
}

/** `datum --db <db> <argv>` in the page. */
const inPage = (app, db) => (argv, stdin) => cli(app, ['--db', db, ...argv], stdin);

/** Chain `db` in the page with the laptop in it, described as itself; the laptop's endpoint. */
async function chain(app, db, lap) {
	const id = JSON.parse(await lap.run(['sync', 'status', '--json'])).this.endpoint;
	await admit(inPage(app, db), id, 'laptop');
	await cli(app, ['--db', db, 'occur', 'coffee']);
	await lap.run(['sync', 'pipe', 'apply'], await cli(app, ['--db', db, 'sync', 'pipe', 'ops']));
	await lap.run(['sync', 'chain', 'rename', 'laptop']);
	await cli(app, ['--db', db, 'sync', 'pipe', 'apply'], await lap.run(['sync', 'pipe', 'ops']));
	return id;
}

async function member(app, db, label) {
	const id = endpointId();
	await admit(inPage(app, db), id, label);
	return id;
}

const session = (app, db, id, ...how) => cli(app, ['--db', db, 'sync', 'record-session', id, ...how]);

/** The fixture in the table above; the members' endpoints. */
async function fixture(app) {
	const [a, b] = [await laptop(), await laptop()];
	try {
		const ids = { laptop: await chain(app, 'home', a), workLaptop: await chain(app, 'work', b) };
		ids.phone = await member(app, 'home', 'phone');
		ids.tablet = await member(app, 'home', 'tablet');
		// Admitted by the laptop, so this copy has never met it: `never`.
		ids.watch = endpointId();
		await admit(a.run, ids.watch, 'watch');
		await cli(app, ['--db', 'home', 'sync', 'pipe', 'apply'], await a.run(['sync', 'pipe', 'ops']));
		const vector = (await cli(app, ['--db', 'home', 'sync', 'pipe', 'vector'])).trim();
		await session(app, 'home', ids.laptop, '--vector', vector, '--verify', 'match');
		await session(app, 'home', ids.phone, '--vector', '{}');
		await session(app, 'home', ids.tablet, '--error', REFUSED);
		await session(app, 'work', ids.workLaptop, '--vector', '{}');
		return ids;
	} finally {
		await a.close();
		await b.close();
	}
}

/** What the worker's leader would post for `db`, on its channel. */
const broadcast = (app, db, peers) =>
	app.page.evaluate(([db, peers]) => new BroadcastChannel('datum-sync').postMessage({ state: { db, peers } }), [db, peers]);

const ROWS = `${WIDGET} .grid tbody tr`;

/** The lines under this device's name (da-yts41), each as its text and its last dot's state; the relay's own dot leads its line (da_xjct6cm1). */
const links = (page) =>
	page
		.locator(`${WIDGET} .links li`)
		.evaluateAll((lis) => lis.map((li) => [li.className, li.textContent.replace(/\s+/g, ' ').trim(), [...li.querySelectorAll('.dot')].at(-1)?.dataset.on]));
const relayDot = (page) => page.locator(`${WIDGET} .links li.relay .dot`).first().getAttribute('data-on');

const relayLabel = (page) => page.locator(`${WIDGET} .links li.relay .dot`).first().getAttribute('aria-label');

/** Each device's row in `db`'s column as `[label, mark]`, top to bottom. */
const lines = (page, db = 'home') =>
	page.locator(ROWS).evaluateAll((trs, db) => trs.map((tr) => [tr.querySelector('th').textContent, tr.querySelector(`td[data-db="${db}"]`)?.dataset.mark]), db);

/**
 * `label`'s cell in `db`'s column, of the device by that name that is in `db`: the laptop is two native copies, so
 * two devices, one in each database. This device's is `.here`'s.
 */
const line = (page, label, db = 'home') =>
	label === 'this'
		? page.locator(`${ROWS}.here td[data-db="${db}"]`)
		: page
				.locator(ROWS)
				.filter({ has: page.locator('th', { hasText: new RegExp(`^${label}$`) }) })
				.locator(`td[data-db="${db}"]:not([data-state="none"])`);

/** Wait for `n` device rows, or `n` of them in `db`: those with a mark there, or this device's kind of copy. */
async function rowsDrawn(page, n, db) {
	const sel = db ? `${ROWS} td[data-db="${db}"]:is([data-mark], [data-kind])` : ROWS;
	const h = await page.waitForFunction(([sel, n]) => document.querySelectorAll(sel).length === n, [sel, n]);
	await h.dispose();
}

/** The page on `home`, its five devices drawn. */
async function onHome(app) {
	await app.goto('/sync?db=home');
	await rowsDrawn(app.page, 5, 'home');
}

/** What the widget no longer draws (da-5wlnr): the device list, the other databases, the legend, More, Rename this device, «invite like…». */
async function noneOfTheOld(page) {
	for (const gone of ['.devices', '.others', '.legend', '.key', '.more', '.start', 'p.revoked', '.grid button.like'])
		assert.equal(await page.locator(`${WIDGET} ${gone}`).count(), 0, gone);
	for (const name of ['Turn on sync', 'Rename this device', /^More/]) assert.equal(await page.locator(WIDGET).getByRole('button', { name }).count(), 0, String(name));
}

const DESKTOP = { viewport: { width: 1280, height: 800 } };

describe('the sync widget', () => {
	// vividn, 2026-12-14 (da_xjct6cm1): the device's name on top, the relay and the devices online, the account where
	// «Devices × databases» stood, the grid; the trouble lines moved to «sync logs», whose red «!» says to look.
	test('the order, the account in its place, «sync logs» and its «!» for an error under 15 minutes old, and Back (da_xjct6cm1)', async () => {
		for (const viewport of [{ width: 390, height: 844 }, DESKTOP.viewport])
			await withApp(
				async (app) => {
					const { page } = app;
					await app.goto('/sync');
					await rowsDrawn(page, 1);
					const order = await page
						.locator(WIDGET)
						.evaluate((w) => ['header', '.links', '.account', '.grid', '.actions.add'].map((sel) => w.querySelector(sel)).map((el, i, all) => i === 0 || !!(all[i - 1].compareDocumentPosition(el) & Node.DOCUMENT_POSITION_FOLLOWING)));
					assert.deepEqual(order, [true, true, true, true, true], 'name, connectivity, account, grid, buttons');
					assert.equal(await page.locator(WIDGET).getByText('Devices × databases').count(), 0);
					await page.locator(`${WIDGET} .account svg.head`).waitFor();
					assert.equal(await page.locator(`${WIDGET} header .alarm`).count(), 0);

					// What the leader of `datum` would say: an error an hour old, a session refusing and holding ops a minute ago, one well since.
					const at = app.clock.at();
					const log = [
						{ at: at - 60 * 60_000, text: 'laptop: sync failed\nretrying within 30 s\nan hour ago', level: 'ERROR', error: true, trouble: 'session' },
						{ at: at - 60_000, text: 'laptop: synced\n↓2 ↑1\nrefused 1, first: not a member\nwaiting 1, first: its spec', level: 'WARN', error: true, trouble: 'session' },
						{ at: at - 30_000, text: 'phone: caught up\n↑3', level: 'INFO' },
						{ at: at - 29_000, text: '#4 ↓1,024 (1.42 MB) 49.6 s 21/s\nnet 30.7 · queue 4.3 · apply 3.3\nOPFS r 2.4 w 2.8 sync 0.2', level: 'INFO' },
						{ at: at - 28_000, text: 'run vector 0.1 s', level: 'DEBUG' }
					];
					await until(
						async () => {
							await page.evaluate((state) => new BroadcastChannel('datum-sync').postMessage({ state }), { db: 'datum', log, peers: {} });
							return page.locator(`${WIDGET} header .alarm`).count();
						},
						(n) => n === 1
					);
					await page.locator(WIDGET).getByRole('button', { name: /^sync logs/ }).click();
					const lines = page.locator(`${WIDGET} .logs li`);
					assert.deepEqual(
						await lines.evaluateAll((lis) => lis.map((li) => [li.querySelector('[data-sync-trouble]')?.dataset.syncTrouble ?? null, li.classList.contains('failure-text'), li.querySelector('time') !== null])),
						[
							['session', true, true],
							['session', true, true],
							[null, false, true],
							[null, false, true]
						],
						'INFO, as it opens: no DEBUG'
					);
					// Oldest first, the newest at the bottom (da_bsmmmbz9).
					assert.match(await lines.nth(0).innerText(), /an hour ago/);
					assert.match(await lines.nth(1).innerText(), /refused 1,[\s\S]*waiting 1,/);
					assert.match(await lines.nth(2).innerText(), /phone: caught up\s+↑3/);
					// Two log lines select as one, a drag from the first's time to the second's text, and Back's label not at all (da_m8g7devf).
					const two = await dragged(page, lines.nth(1).locator('time'), lines.nth(2).locator('> span'));
					assert.match(two, /refused 1[\s\S]*phone: caught up/);
					// Copied whole, the build and the browser first (da_1s22oxyu).
					await page.evaluate(() => Object.defineProperty(navigator, 'clipboard', { value: { writeText: async (t) => void (window.copiedText = t) }, configurable: true }));
					await page.locator(`${WIDGET} .logs`).getByRole('button', { name: 'Copy' }).click();
					await page.locator(`${WIDGET} .logs [role="status"]`, { hasText: 'Copied the logs.' }).waitFor();
					assert.match(await page.evaluate(() => window.copiedText), /^sync log, INFO · datum \S+ · \d{4}-\d\d-\d\d \d\d:\d\d:\d\d · .*Mozilla[^\n]*\n[^\n]*an hour ago\n[^\n]*refused 1[^\n]*\n[^\n]*phone: caught up[^\n]*\n[^\n]*#4[^\n]*$/);
					// The level filters, Copy copies what it shows and says which, and the device remembers it (da_g51rw4qh).
					const level = (name) => page.locator(`${WIDGET} .logs`).getByRole('radio', { name });
					await level('DEBUG').click();
					await lines.filter({ hasText: 'run vector' }).waitFor();
					assert.equal(await lines.count(), 5);
					await level('WARN').click();
					await lines.filter({ hasText: '#4' }).waitFor({ state: 'detached' });
					assert.equal(await lines.count(), 2);
					assert.equal(await level('WARN').getAttribute('aria-checked'), 'true');
					await page.locator(`${WIDGET} .logs`).getByRole('button', { name: 'Copy' }).click();
					await page.waitForFunction(() => window.copiedText.startsWith('sync log, WARN · '));
					assert.equal((await page.evaluate(() => window.copiedText)).split('\n').length, 3);
					assert.equal(await page.evaluate(() => localStorage.getItem('datum.syncLogLevel')), 'WARN');
					const backButton = page.locator(`${WIDGET} .logs`).getByRole('button', { name: 'Back' });
					assert.equal(await taken(backButton), '', 'a button selects nothing');
					assert.equal(await page.locator(`${WIDGET} .grid`).count(), 0, 'the logs are the whole widget');
					await page.locator(`${WIDGET} .logs`).getByRole('button', { name: 'Back' }).click();
					await page.locator(`${WIDGET} .grid`).waitFor();
					// The connectivity lines and the device name select too (da_m8g7devf).
					const linked = page.locator(`${WIDGET} .links li`);
					assert.match(await dragged(page, linked.first(), linked.nth(1)), /online devic[\s\S]*direct connection/);
					const name = page.locator(`${WIDGET} header .device`);
					assert.equal((await dragged(page, name, name)).trim(), (await name.innerText()).trim());

					// Fifteen minutes on, the newest error is older: no «!».
					await app.clock.forward(15 * 60_000);
					await until(() => page.locator(`${WIDGET} header .alarm`).count(), (n) => n === 0);
				},
				{ viewport }
			);
	});

	// vividn, 2026-12-17 (da_bsmmmbz9): «chronological order with new entries appearing on the bottom»: the logs open at
	// their newest, a line arriving follows a reader at the bottom, and one scrolled up to read stays where it is.
	test('the sync logs open at the newest, follow a reader at the bottom and leave one scrolled up (da_bsmmmbz9)', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				await app.goto('/sync');
				await rowsDrawn(page, 1);
				const at = app.clock.at();
				// The last line an error a minute old, so its «!» says the widget has them before the logs open.
				const log = Array.from({ length: 80 }, (_, i) => ({ at: at - (80 - i) * 60_000, text: `line ${i}`, level: 'INFO', error: i === 79 }));
				const say = (log) => page.evaluate((state) => new BroadcastChannel('datum-sync').postMessage({ state }), { db: 'datum', log, peers: {} });
				const body = page.locator(`${WIDGET} .body:has(> .sync)`);
				const gap = () => body.evaluate((b) => b.scrollHeight - b.scrollTop - b.clientHeight);
				await until(
					async () => (await say(log), page.locator(`${WIDGET} header .alarm`).count()),
					(n) => n === 1
				);
				await page.locator(WIDGET).getByRole('button', { name: /^sync logs/ }).click();
				const texts = await page.locator(`${WIDGET} .logs li > span`).allInnerTexts();
				assert.deepEqual(texts, log.map((l) => l.text), 'ascending in time');
				assert.ok(await body.evaluate((b) => b.scrollHeight > b.clientHeight), 'the logs overflow the pane');
				await until(gap, (g) => g < 4);

				log.push({ at: at - 1000, text: 'line 80', level: 'INFO' });
				await say(log);
				await page.locator(`${WIDGET} .logs li`, { hasText: 'line 80' }).waitFor();
				await until(gap, (g) => g < 4);

				await body.evaluate((b) => (b.scrollTop = 0));
				log.push({ at: at - 500, text: 'line 81', level: 'INFO' });
				await say(log);
				await page.locator(`${WIDGET} .logs li`, { hasText: 'line 81' }).waitFor();
				assert.equal(await body.evaluate((b) => b.scrollTop), 0, 'a reader scrolled up stays');
			},
			{ viewport: { width: 390, height: 844 } }
		);
	});

	// vividn, 2026-12-29 (da_w9x6brct): «move the buttons in the sync log to the bottom and keep them visible even when scrolling around».
	test('the sync logs’ buttons stay in view under the lines, wherever they are scrolled (da_w9x6brct)', async () => {
		for (const viewport of [{ width: 375, height: 667 }, DESKTOP.viewport])
			await withApp(
				async (app) => {
					const { page } = app;
					await app.goto('/sync');
					await rowsDrawn(page, 1);
					const at = app.clock.at();
					const log = Array.from({ length: 80 }, (_, i) => ({ at: at - (80 - i) * 60_000, text: `line ${i}`, level: 'INFO', error: i === 79 }));
					const say = () => page.evaluate((state) => new BroadcastChannel('datum-sync').postMessage({ state }), { db: 'datum', log, peers: {} });
					await until(
						async () => (await say(), page.locator(`${WIDGET} header .alarm`).count()),
						(n) => n === 1
					);
					await page.locator(WIDGET).getByRole('button', { name: /^sync logs/ }).click();
					const body = page.locator(`${WIDGET} .body:has(> .sync)`);
					/** Scrolled to `part` of the way (or left where it is): the buttons out of view or covered, and how far the newest line is above the row. */
					const seen = (part) =>
						body.evaluate((b, part) => {
							if (part !== null) b.scrollTop = part * (b.scrollHeight - b.clientHeight);
							const box = b.getBoundingClientRect();
							const buttons = [...b.querySelectorAll('.logs .actions button')];
							const lost = buttons.filter((el) => {
								const r = el.getBoundingClientRect();
								const hit = document.elementFromPoint((r.left + r.right) / 2, (r.top + r.bottom) / 2);
								return r.top < box.top || r.bottom > box.bottom || r.left < box.left || r.right > box.right || !el.contains(hit);
							});
							return {
								buttons: buttons.length,
								lost: lost.map((el) => el.textContent),
								clear: b.querySelector('.logs .actions').getBoundingClientRect().top - b.querySelector('.logs li:last-child').getBoundingClientRect().bottom,
								gap: b.scrollHeight - b.scrollTop - b.clientHeight
							};
						}, part);
					const atEnd = async (when) => {
						const s = await until(() => seen(null), (s) => s.gap < 4);
						assert.deepEqual([s.lost, s.clear >= 0], [[], true], `${when}: ${JSON.stringify(s)}`);
					};
					for (const part of [0, 0.5, 1]) {
						const { buttons, lost } = await seen(part);
						assert.deepEqual([buttons, lost], [6, []], `${viewport.width}px, scrolled ${part}`);
					}
					await atEnd('scrolled to the end');

					log.push({ at: at - 1000, text: 'line 80', level: 'INFO' });
					await say();
					await page.locator(`${WIDGET} .logs li`, { hasText: 'line 80' }).waitFor();
					await atEnd('a new line');

					// What Copy says wraps the row taller on a phone: the end stays in view.
					await page.evaluate(() => Object.defineProperty(navigator, 'clipboard', { value: { writeText: async () => {} }, configurable: true }));
					await page.locator(`${WIDGET} .logs`).getByRole('button', { name: 'Copy' }).click();
					await page.locator(`${WIDGET} .logs [role="status"]`, { hasText: 'Copied the logs.' }).waitFor();
					await atEnd('copied');
				},
				{ viewport }
			);
	});

	test('a database in no chain: this device’s row in the grid, its relay off, and no «Turn on sync» (da-5wlnr)', async () => {
		for (const viewport of [{ width: 390, height: 844 }, DESKTOP.viewport])
			await withWallClock(
				async (app) => {
					const { page } = app;
					await app.goto('/sync');
					await rowsDrawn(page, 1);
					// The name its chain will assemble, as the CLI says it in no chain (da-l341o).
					assert.deepEqual(await lines(page, 'datum'), [['datum.day', undefined]]);
					assert.equal(await page.locator(`${WIDGET} header .device`).innerText(), 'datum.day');
					assert.equal(await page.locator(`${ROWS}.here td[data-db="datum"]`).innerText(), 'local only');
					assert.equal(await page.locator(`${WIDGET} .grid thead th.here .name`).innerText(), 'datum');
					// No endpoint, so no relay; nothing online, nothing direct, no sync relay (da-yts41).
					assert.deepEqual(await links(page), [
						['relay', '⤷ relay off → 0 online devices', 'false'],
						['direct', '⤷ 0 devices (direct connection)', 'false']
					]);
					// «Add Sync Vault» once the page has read that no vault is kept (da_v9x8za8k).
					await page.locator(`${WIDGET} [data-add="vault"]`).waitFor();
					assert.deepEqual(await page.locator(`${WIDGET} .actions.add[data-db="datum"] button`).allInnerTexts(), ['Add device', 'Integrate with AI', 'Add Sync Vault']);
					// No chain, so no line saying whether it is protected (da_jo4qko08).
					assert.equal(await page.locator(`${WIDGET} .protect`).count(), 0);
					assert.equal(await relayDot(page), 'idle', 'no chain: a gray dot');
					await noneOfTheOld(page);
				},
				{ viewport }
			);
	});

	test('the settings rename this device and set the username: @username under the name, kept across a reload, and told to every chain (da-5wlnr, da-yts41)', async () => {
		for (const viewport of [{ width: 390, height: 844 }, DESKTOP.viewport])
			await withWallClock(
				async (app) => {
					const { page } = app;
					await member(app, 'home', 'phone');
					const top = page.locator(`${WIDGET} header`);
					const edit = page.locator('dialog[data-sync-settings]');
					const rename = async (name, user) => {
						await top.locator('button.settings').click();
						await edit.getByLabel('This device’s name').fill(name);
						await edit.getByLabel('Your username (optional)').fill(user);
						await edit.getByRole('button', { name: 'Save' }).click();
						await edit.waitFor({ state: 'detached' });
					};

					// In no chain: kept on this device, for the chain its first share starts.
					await app.goto('/sync');
					assert.equal(await top.locator('.user').count(), 0);
					await rename('desk', 'bea');
					assert.equal(await top.locator('.device').innerText(), 'desk');
					assert.equal(await top.locator('.user').innerText(), '@bea');
					await app.reload();
					await until(() => top.locator('.device').innerText(), (t) => t === 'desk');
					assert.equal(await top.locator('.user').innerText(), '@bea');
					// Escape closes the settings unsaved; the name has no ✎ of its own any more.
					assert.equal(await top.locator('button.rename').count(), 0);
					await top.locator('button.settings').click();
					// In no chain there is no endpoint, and so no relay to set yet.
					assert.equal(await edit.getByLabel('iroh relay').count(), 0);
					await edit.getByLabel('This device’s name').fill('nope');
					await edit.getByLabel('This device’s name').press('Escape');
					await edit.waitFor({ state: 'detached' });
					assert.equal(await top.locator('.device').innerText(), 'desk');

					// In a chain: its label there, and the username beside it.
					await app.goto('/sync?db=home');
					await rename('laptop browser', 'bo');
					const me = async () => JSON.parse(await cli(app, ['--db', 'home', 'sync', 'chain', 'list', '--json'])).members.find((m) => m.label === 'laptop browser');
					await until(me, Boolean);
					assert.equal((await me()).user, 'bo');
					await until(() => top.locator('.device').innerText(), (t) => t === 'laptop browser');
					assert.equal(await top.locator('.user').innerText(), '@bo');
					// The grid is read after the chain, so its row follows a beat later.
					await until(() => page.locator(`${ROWS}.here th`).innerText(), (t) => t === 'laptop browser');
				},
				{ viewport }
			);
	});

	test('settings saved before the list of databases has loaded are told to every chain, and leave the relay as it was (da_norae6nv)', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			for (const db of ['home', 'work']) await member(app, db, 'phone');
			await cli(app, ['--db', 'home', 'sync', 'relay', 'https://relay.example/']);
			const status = async (db) => JSON.parse(await cli(app, ['--db', db, 'sync', 'status', '--json']));
			const top = page.locator(`${WIDGET} header`);
			const edit = page.locator('dialog[data-sync-settings]');
			/** `label` filled and saved as `text`, the widget's first read held until Save has had a second to close the sheet. */
			const saveAtOnce = async (label, text) => {
				await app.goto('/?db=home');
				await page.evaluate(() => {
					const held = new Promise((resolve) => (window.__letGo = resolve));
					const previous = window.datum.setRunner(async (argv, ...rest) => {
						if (argv.join(' ').includes('sync chain list')) await held;
						return previous(argv, ...rest);
					});
					// A link of the app's own, so the runner stays.
					const a = Object.assign(document.createElement('a'), { href: '/sync?db=home' });
					document.body.append(a);
					a.click();
					a.remove();
				});
				await top.locator('button.settings').click();
				await edit.getByLabel(label).fill(text);
				await edit.getByRole('button', { name: 'Save' }).click();
				await edit.waitFor({ state: 'detached', timeout: 1_000 }).catch(() => {});
				await page.evaluate(() => window.__letGo());
				await edit.waitFor({ state: 'detached' });
			};
			const mine = async (db) => {
				const { endpoint } = (await status(db)).this;
				const { label, user } = JSON.parse(await cli(app, ['--db', db, 'sync', 'chain', 'list', '--json'])).members.find((m) => m.endpoint === endpoint);
				return [label, user];
			};

			await saveAtOnce('This device’s name', 'laptop browser');
			for (const db of ['home', 'work']) assert.equal((await mine(db))[0], 'laptop browser', db);
			await saveAtOnce('Your username (optional)', 'bo');
			for (const db of ['home', 'work']) assert.deepEqual(await mine(db), ['laptop browser', 'bo'], db);
			assert.equal((await status('home')).relay, 'https://relay.example/');

			await app.reload();
			await until(() => page.locator(`${ROWS}.here th`).first().innerText(), (t) => t === 'laptop browser');
			assert.equal(await top.locator('.device').innerText(), 'laptop browser');
			assert.equal(await top.locator('.user').innerText(), '@bo');
		}, DESKTOP);
	});

	for (const [what, fails, label, text] of [
		['cannot be told', 'sync chain rename --user', 'Your username (optional)', 'bo'],
		['cannot be told a rename', 'sync chain rename -- ', 'This device’s name', 'laptop browser'],
		['cannot be read', 'sync chain list', 'Your username (optional)', 'bo'],
		['has a status that cannot be read', 'sync status', 'Your username (optional)', 'bo']
	])
		test(`a chain that ${what} is named in the settings, which stay open with Save until it is told (da_zl4dhrg5)`, async () => {
			await withWallClock(async (app) => {
				const { page } = app;
				for (const db of ['home', 'work']) await member(app, db, 'phone');
				await app.goto('/sync?db=home');
				const gear = page.locator(`${WIDGET} header button.settings`);
				const edit = page.locator('dialog[data-sync-settings]');
				const save = edit.getByRole('button', { name: 'Save' });
				const said = async (db) => {
					const { endpoint } = JSON.parse(await cli(app, ['--db', db, 'sync', 'status', '--json'])).this;
					const me = JSON.parse(await cli(app, ['--db', db, 'sync', 'chain', 'list', '--json'])).members.find((m) => m.endpoint === endpoint);
					return text === 'bo' ? me.user : me.label;
				};
				await page.evaluate((fails) => {
					window.__fail = true;
					const previous = window.datum.setRunner(async (argv, ...rest) =>
						window.__fail && argv.includes('work') && argv.join(' ').includes(fails) ? { argv, code: 1, stdout: '', stderr: 'error: no such luck' } : previous(argv, ...rest)
					);
				}, fails);
				await gear.click();
				await edit.getByLabel(label).fill(text);
				await save.click();
				assert.match(await edit.getByRole('alert').innerText(), /work \(.*no such luck/);
				assert.ok(await save.isEnabled());
				// Closed and opened again, it is still to be told.
				await edit.getByLabel(label).press('Escape');
				await edit.waitFor({ state: 'detached' });
				await gear.click();
				assert.equal(await edit.getByLabel(label).inputValue(), text);
				assert.ok(await save.isEnabled());
				// So it is after a reload, which also ends the failure (da_egdkmpso).
				await app.reload();
				await gear.click();
				assert.equal(await edit.getByLabel(label).inputValue(), text);
				assert.ok(await save.isEnabled());
				assert.match(await edit.getByRole('alert').innerText(), /Save tries again: work$/);
				assert.equal(await said('home'), text);
				assert.notEqual(await said('work'), text);
				await save.click();
				await edit.waitFor({ state: 'detached' });
				assert.equal(await said('work'), text);
			}, DESKTOP);
		});

	test('settings saved after a rename lands meanwhile keep that rename: only what the edit changed is written', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			await member(app, 'home', 'phone');
			await app.goto('/sync?db=home');
			const top = page.locator(`${WIDGET} header`);
			const edit = page.locator('dialog[data-sync-settings]');
			await top.locator('button.settings').click();
			// Another rename lands while the edit is open, as another device's would: the grid reads it.
			await cli(app, ['--db', 'home', 'sync', 'chain', 'rename', 'elsewhere']);
			await until(() => page.locator(`${ROWS}.here th`).innerText(), (t) => t === 'elsewhere');
			await edit.getByLabel('Your username (optional)').fill('cy');
			await edit.getByRole('button', { name: 'Save' }).click();
			await edit.waitFor({ state: 'detached' });
			const me = async () => JSON.parse(await cli(app, ['--db', 'home', 'sync', 'status', '--json'])).this;
			await until(async () => (await cli(app, ['--db', 'home', 'sync', 'chain', 'list', '--json'])).includes('"user":"cy"'), Boolean);
			assert.equal((await me()).label, 'elsewhere');
		}, DESKTOP);
	});

	test('this device’s own row says what kind of copy it holds, a synced one its state in the word (sync, syncing, synced, sync⚠), never a mark or an age against itself (da_6vk6z7e4)', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			const own = (db) => page.locator(`${ROWS}.here td[data-db="${db}"]`);
			/** Its kind, and none of a sync's marks. */
			const kind = async (db) => {
				const cell = own(db);
				for (const mark of ['.mark', '.ago', '.apart']) assert.equal(await cell.locator(mark).count(), 0, `${db}: ${mark}`);
				assert.equal(await cell.getAttribute('data-mark'), null, db);
				return cell.locator('.copy').innerText();
			};
			// A chain of this copy and a phone that holds all of it: synced, its details saying when.
			const phone = await member(app, 'home', 'phone');
			const vector = (await cli(app, ['--db', 'home', 'sync', 'pipe', 'vector'])).trim();
			await session(app, 'home', phone, '--vector', vector, '--verify', 'match');
			// Paused, so the page's own sync dials no one (the phone's address is none): each state below is the test's.
			await cli(app, ['--db', 'home', 'sync', 'pause']);
			await app.goto('/sync?db=home');
			await until(() => own('home').getAttribute('data-kind'), (k) => k === 'synced');
			assert.equal(await kind('home'), 'synced');
			await own('home').locator('button.cell').click();
			const pair = page.locator(`${WIDGET} .grid .pair[data-device="this"]`);
			assert.equal(await pair.locator('.standing').innerText(), 'synced');
			assert.match(await pair.locator('.last').innerText(), /^last synced .+, just now$/);
			assert.equal(await pair.locator('.failure-text').count(), 0);
			assert.equal(await own('home').locator('button.cell').getAttribute('aria-label'), 'datum.day in home: synced, last synced just now');
			// A session open with the phone and nothing waiting for it moves nothing: still synced.
			const online = () => broadcast(app, 'home', { [phone]: { label: 'phone', reach: 'online' } });
			const phoneCell = page.locator(`${ROWS}:not(.here) td[data-db="home"]`);
			await until(async () => (await online(), phoneCell.getAttribute('data-mark')), (m) => m === 'syncing');
			assert.equal(await kind('home'), 'synced');
			await until(async () => (await broadcast(app, 'home', { [phone]: { label: 'phone', reach: 'offline' } }), phoneCell.getAttribute('data-mark')), (m) => m !== 'syncing');
			// A change waiting to go out to the phone: sync (vividn, 2026-12-17: «sync -> syncing -> synced»).
			await cli(app, ['--db', 'home', 'occur', 'coffee', '-y', '-t', '10:00']);
			await until(() => own('home').getAttribute('data-kind'), (k) => k === 'sync');
			assert.equal(await kind('home'), 'sync');
			// A session open with the phone while that change waits for it: syncing. The page's own leader posts too, so it is said until it reads, and read once: a second read may follow the leader's post.
			await until(async () => (await online(), kind('home')), (k) => k === 'syncing');
			// Its session failed with the change still waiting: sync⚠, the details saying why.
			await session(app, 'home', phone, '--error', REFUSED);
			await until(() => own('home').getAttribute('data-kind'), (k) => k === 'sync⚠');
			assert.equal(await kind('home'), 'sync⚠');
			if (!(await pair.count())) await own('home').locator('button.cell').click();
			assert.equal(await pair.locator('.failure-text').innerText(), `phone: ${REFUSED}`);
			assert.match(await pair.locator('.last').innerText(), /^last synced /);

			// In no chain: local only.
			await app.goto('/sync?db=datum');
			await until(() => own('datum').getAttribute('data-kind'), Boolean);
			assert.equal(await kind('datum'), 'local only');

			// A join waiting on a member to admit it: its chain list says so, as one with its inviter offline does.
			await page.evaluate(() => {
				const previous = window.datum.setRunner(async (argv, ...rest) => {
					const r = await previous(argv, ...rest);
					const listing = argv.join(' ').startsWith('--db datum sync chain list') && r.code === 0;
					return listing ? { ...r, stdout: JSON.stringify({ ...JSON.parse(r.stdout), pending_join: { from: 'laptop', chain: 'c0ffee', since: new Date().toISOString() } }) } : r;
				});
			});
			assert.equal((await page.evaluate(() => window.datum.run(['occur', 'coffee', '-y', '-t', '10:00']))).code, 0);
			await until(() => own('datum').getAttribute('data-kind'), (k) => k === 'waiting to be admitted');
			assert.equal(await kind('datum'), 'waiting to be admitted');
		}, DESKTOP);
	});

	test('a row per device, this one first, each cell its last sync as a mark; the top names this device and how the database stands', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			await fixture(app);
			await onHome(app);

			// This device first, saying what kind of copy it holds and no sync against itself (da_6vk6z7e4).
			const [first, ...others] = await lines(page);
			assert.deepEqual(first, ['datum.day', undefined]);
			const rest = others.filter(([, mark]) => mark);
			assert.deepEqual(rest.sort(([a], [b]) => a.localeCompare(b)), [
				['laptop', 'synced'],
				['phone', 'pending'],
				['tablet', 'error'],
				['watch', 'pending']
			]);
			assert.equal(await line(page, 'laptop').locator('.mark').innerText(), '✓');
			assert.equal(await line(page, 'laptop').getAttribute('data-state'), 'member');
			assert.match(await line(page, 'phone').getAttribute('title'), /\bpending\b.*\b\d+\b/);
			assert.match(await line(page, 'watch').getAttribute('title'), /never synced/);
			// An error's reason, verbatim, a hover away.
			assert.ok((await line(page, 'tablet').getAttribute('title')).includes(REFUSED));
			// The top: this device, and nothing about devices not reached (da-yts41): most are offline most of the time.
			assert.equal(await page.locator(`${WIDGET} header .device`).innerText(), 'datum.day');
			assert.doesNotMatch(await page.locator(WIDGET).innerText(), /not reached/);
			assert.equal(await page.locator(`${WIDGET} header .state`).count(), 0);

			// Nobody leads `home`: every other device is offline, its state
			// last known, grey — never a green ✓.
			const mark = line(page, 'laptop').locator('.mark');
			assert.match(await mark.getAttribute('class'), /\bstale\b/);

			// The other databases are the grid's, folded behind «other dbs ›»; and the old lists are gone.
			assert.equal(await page.locator(`${WIDGET} .grid button.fold`).innerText(), 'other dbs ›');
			await noneOfTheOld(page);
		}, DESKTOP);
	});

	test('a cell is a symbol and the time since that device last synced; tapped, the pair’s details and acts, grayed where a key file locks the chain; a database’s name pauses, resumes, and asks before it stops syncing (da-dxng1)', async () => {
		for (const viewport of [{ width: 390, height: 844 }, DESKTOP.viewport])
			await withWallClock(
				async (app) => {
					const { page } = app;
					const ids = await fixture(app);
					await onHome(app);
					const status = async () => JSON.parse(await cli(app, ['--db', 'home', 'sync', 'status', '--json']));
					// The time is the CLI's last good sync: the laptop's verified a moment ago, the tablet's never.
					const lap = (await status()).members.find((m) => m.endpoint === ids.laptop);
					assert.ok(Date.now() - Date.parse(lap.last_synced) < 60_000, lap.last_synced);
					assert.equal(await line(page, 'laptop').locator('.ago').innerText(), 'now');
					// A screen reader hears what the symbols say: the button's name carries the state and the time.
					assert.match(await line(page, 'laptop').locator('button.cell').getAttribute('aria-label'), /^laptop in home: synced\b.*, last synced just now$/);
					assert.match(await line(page, 'tablet').locator('button.cell').getAttribute('aria-label'), new RegExp(`^tablet in home: error: ${REFUSED}`));
					assert.equal(await line(page, 'tablet').locator('.mark').innerText(), '!');
					assert.equal(await line(page, 'tablet').locator('.ago').count(), 0);
					// Symbols, never words.
					for (const label of ['laptop', 'phone', 'tablet', 'watch'])
						assert.doesNotMatch(await line(page, label).innerText(), /member|reader|synced|pending|error|offline|never/, label);

					const pair = page.locator(`${WIDGET} .grid .pair[data-db="home"]`);
					const acts = pair.locator('button[data-do]');
					await line(page, 'laptop').locator('button.cell').click();
					assert.equal(await pair.locator('.head').innerText(), 'laptop × home');
					assert.match(await pair.locator('.standing').innerText(), /^reads and writes it/);
					assert.match(await pair.locator('.last').innerText(), /^last synced .+, just now$/);
					assert.deepEqual(await acts.allInnerTexts(), ['Make read-only', 'Remove', 'Unjoin', 'Wipe its copy']);
					for (const b of await acts.all()) assert.equal(await b.isDisabled(), false);
					assert.equal(await pair.locator('.why').count(), 0);
					// Another cell takes its place, its error verbatim; tapped again, it closes.
					await line(page, 'tablet').locator('button.cell').click();
					assert.equal(await pair.locator('.failure-text').innerText(), REFUSED);
					await line(page, 'tablet').locator('button.cell').click();
					assert.equal(await pair.count(), 0);

					// A key file locks the chain: nothing here can sign as it, so every act is grayed and says why.
					await cli(app, ['--db', 'home', 'sync', 'admin', 'add', '/data/home-admin.key', '--label', 'laptop key']);
					await onHome(app);
					await line(page, 'laptop').locator('button.cell').click();
					assert.match(await pair.locator('.why').innerText(), /locked: only its admin \(laptop key\)/);
					for (const b of await acts.all()) assert.equal(await b.isDisabled(), true);

					// The database's name opens its menu in the cell's place: pause, resume, stop syncing.
					await page.locator(`${WIDGET} .grid thead th[data-db="home"] button.name`).click();
					assert.equal(await pair.count(), 0);
					const menu = page.locator(`${WIDGET} .grid .dbmenu[data-db="home"]`);
					assert.deepEqual(await menu.locator('button').allInnerTexts(), ['Pause sync', 'Stop syncing']);
					await menu.getByRole('button', { name: 'Pause sync' }).click();
					await menu.getByRole('button', { name: 'Resume sync' }).waitFor();
					assert.ok((await status()).paused);
					assert.equal(await page.locator(`${WIDGET} .links li.relay`).getAttribute('data-relay'), 'paused');
					await menu.getByRole('button', { name: 'Resume sync' }).click();
					await menu.getByRole('button', { name: 'Pause sync' }).waitFor();
					assert.ok(!(await status()).paused);
					await menu.getByRole('button', { name: 'Stop syncing' }).click();
					const dialog = page.locator('dialog.confirm');
					const said = await dialog.innerText();
					for (const fact of ['Stop syncing home on this device?', 'keeps every entry', 'other devices keep their copies', 'nothing is deleted'])
						assert.ok(said.includes(fact), fact);
					await dialog.getByRole('button', { name: 'cancel' }).click();
					await dialog.waitFor({ state: 'detached' });
					assert.ok((await status()).chain, 'still in its chain');
				},
				{ viewport }
			);
	});

	test('a device its last session never reached is offline: its reason a hover away, and not an error', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			await fixture(app);
			const kiosk = await member(app, 'work', 'kiosk');
			await session(app, 'work', kiosk, '--vector', '{}');
			await session(app, 'work', kiosk, '--error', UNREACHED, '--offline');
			await app.goto('/sync?db=work');
			await rowsDrawn(page, 3, 'work');
			const row = line(page, 'kiosk', 'work');
			assert.equal(await row.getAttribute('data-mark'), 'offline');
			assert.equal(await row.locator('.mark').innerText(), '○');
			// Why is a hover away, in the tooltip, verbatim.
			assert.ok((await row.getAttribute('title')).startsWith(`offline: ${UNREACHED}`));
			// Not up is no fault, and nothing at the top says so (da-yts41).
			assert.doesNotMatch(await page.locator(WIDGET).innerText(), /not reached/);
		}, DESKTOP);
	});

	test('the relay’s dot says what the leader found, though the pane’s own read finds no chain (da_ss3f61sh)', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			await app.goto('/sync');
			await rowsDrawn(page, 1);
			// The page's own leader may post too: said again until the dot reads it.
			const said = (state, want) =>
				until(
					async () => {
						await page.evaluate((state) => new BroadcastChannel('datum-sync').postMessage({ state }), { db: 'datum', endpoint: 'here', peers: {}, ...state });
						return relayLabel(page);
					},
					(label) => want.test(label)
				);
			await said({ relayed: true }, /^relay connected/);
			assert.equal(await relayDot(page), 'true');
			await said({ relayed: false, unrelayed: 'refused by the relay' }, /^relay off: refused by the relay/);
			assert.equal(await relayDot(page), 'false');
		}, DESKTOP);
	});

	test('the syncing mark follows the worker’s broadcast, and a device not reachable is grey', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			const ids = await fixture(app);
			await onHome(app);
			const cell = line(page, 'laptop');
			const marked = async (want) => until(() => cell.locator('.mark').getAttribute('class'), (c) => c?.split(' ').includes(want));

			await broadcast(app, 'home', { [ids.laptop]: { label: 'laptop', reach: 'reachable', lastSeen: Date.now() } });
			await marked('synced');
			assert.equal(await cell.getAttribute('data-mark'), 'synced');

			await broadcast(app, 'home', { [ids.laptop]: { label: 'laptop', reach: 'online' } });
			await marked('syncing');
			assert.equal(await cell.getAttribute('data-mark'), 'syncing');
			assert.equal(await cell.locator('.mark').innerText(), '↻');

			await broadcast(app, 'home', { [ids.laptop]: { label: 'laptop', reach: 'offline' } });
			await marked('stale');
		}, DESKTOP);
	});

	test('under the name: the network, the iroh relay and the devices online through it, none direct; the settings set the relay and pause (da-yts41)', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			const [phone, tablet] = [await member(app, 'home', 'phone'), await member(app, 'home', 'tablet')];
			await app.goto('/sync?db=home');
			await rowsDrawn(page, 3, 'home');
			// What a leader says, said again until the line reads `want`: the page's own leader posts too.
			const said = (relayed, reach, want) =>
				until(
					async () => {
						const peers = { [phone]: { label: 'phone', reach: reach[0] }, [tablet]: { label: 'tablet', reach: reach[1] } };
						await page.evaluate((state) => new BroadcastChannel('datum-sync').postMessage({ state }), { db: 'home', endpoint: 'here', relayed, unrelayed: relayed ? undefined : 'refused by the relay', relayAt: new Date(2020, 0, 1, 12, 13, 33).getTime(), peers });
						return (await links(page))[0];
					},
					([, text]) => text === want
				);
			assert.equal((await said(false, ['offline', 'offline'], '⤷ relay off → 0 online devices'))[2], 'false');
			assert.match(await relayLabel(page), /^relay off: refused by the relay \(at \d\d:13:33\)$/);
			assert.equal(await relayDot(page), 'false', 'not connected: a red dot');
			assert.equal((await said(true, ['online', 'reachable'], '⤷ relay → 2 online devices'))[2], 'true');
			assert.equal(await relayDot(page), 'true', 'connected: a green dot');
			assert.match(await relayLabel(page), /^relay connected \(at \d\d:13:33\)$/);
			assert.equal((await said(true, ['online', 'offline'], '⤷ relay → 1 online device'))[2], 'true');
			// A browser's iroh is relay-only: none direct. No vault, so no sync relay line.
			assert.deepEqual((await links(page)).slice(1), [['direct', '⤷ 0 devices (direct connection)', 'false']]);

			// The network: green wifi, red and struck through with none, as the browser says it.
			const net = page.locator(`${WIDGET} header svg.net`);
			assert.equal(await net.getAttribute('data-net'), 'online');
			await page.context().setOffline(true);
			await until(() => net.getAttribute('data-net'), (n) => n === 'offline');
			assert.equal(await net.getAttribute('aria-label'), 'no network');
			await page.context().setOffline(false);
			await until(() => net.getAttribute('data-net'), (n) => n === 'online');

			// The settings: this copy's relay, kept by the CLI for it alone, and pause.
			const status = async () => JSON.parse(await cli(app, ['--db', 'home', 'sync', 'status', '--json']));
			const settings = page.locator('dialog[data-sync-settings]');
			const relay = settings.getByLabel('iroh relay');
			await page.locator(`${WIDGET} header button.settings`).click();
			assert.equal(await relay.inputValue(), '');
			await relay.fill('https://relay.example/');
			await settings.getByRole('button', { name: 'Save' }).click();
			await settings.waitFor({ state: 'detached' });
			assert.equal((await status()).relay, 'https://relay.example/');
			await page.locator(`${WIDGET} header button.settings`).click();
			assert.equal(await relay.inputValue(), 'https://relay.example/');
			await relay.fill('');
			await settings.getByRole('button', { name: 'Save' }).click();
			await settings.waitFor({ state: 'detached' });
			assert.equal((await status()).relay, null);

			await page.locator(`${WIDGET} header button.settings`).click();
			await settings.getByRole('button', { name: 'Pause sync' }).click();
			await settings.getByRole('button', { name: 'Resume sync' }).waitFor();
			assert.ok((await status()).paused);
			await until(() => page.locator(`${WIDGET} .links li.relay`).getAttribute('data-relay'), (r) => r === 'paused');
			await settings.getByRole('button', { name: 'Resume sync' }).click();
			await settings.getByRole('button', { name: 'Pause sync' }).waitFor();
			assert.ok(!(await status()).paused);
		}, DESKTOP);
	});

	test('a reader’s cell says reader, and read-only in its title', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			const run = inPage(app, 'home');
			const id = endpointId();
			const { secret } = JSON.parse(await run(['sync', 'new-invite', '--reader', '--expires', '1d']));
			await run(['sync', 'handshake', id, '--label', 'kindle', '--addr', '{}', '--invite', secret, '--chain', '']);
			await app.goto('/sync?db=home');
			const reader = line(page, 'kindle');
			await reader.waitFor();
			assert.equal(await reader.getAttribute('data-state'), 'reader');
			assert.match(await reader.getAttribute('title'), /, read-only\b/);
			// This copy is a member.
			assert.equal(await line(page, 'this').getAttribute('data-state'), 'member');
		}, DESKTOP);
	});

	test('a filtered reader’s title says how many fields it is sent', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			const run = inPage(app, 'home');
			const id = endpointId();
			await run(['occur', 'tea']);
			const invite = ['sync', 'new-invite', '--fields', 'coffee', '--expires', '1d'];
			const { secret } = JSON.parse(await run(invite));
			await run(['sync', 'handshake', id, '--label', 'kindle', '--addr', '{}', '--invite', secret, '--chain', '']);
			await app.goto('/sync?db=home');
			const reader = line(page, 'kindle');
			await reader.waitFor();
			assert.equal(await reader.getAttribute('data-state'), 'reader');
			// Read-only, and which part it is sent: 1 field of 2.
			const title = await reader.getAttribute('title');
			assert.match(title, /\bread-only\b/);
			assert.match(title, /\b1 of 2\b/);
			assert.doesNotMatch((await line(page, 'this').getAttribute('title')) ?? '', /\bof\b/);
		}, DESKTOP);
	});

	test('an expelled or unjoined device is not drawn at all, and nothing says one is hidden (da-5wlnr)', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			const phone = await member(app, 'home', 'phone');
			const tablet = await member(app, 'home', 'tablet');
			await member(app, 'home', 'watch');
			await cli(app, ['--db', 'home', 'sync', 'chain', 'expel', phone]);
			await cli(app, ['--db', 'home', 'sync', 'chain', 'expel', tablet, '--unjoin', '--yes']);
			await app.goto('/sync?db=home');
			await line(page, 'watch').waitFor();
			assert.deepEqual((await lines(page)).map(([label]) => label), ['datum.day', 'watch']);
			assert.equal(await page.locator(`${WIDGET} .revoked`).count(), 0);
			assert.doesNotMatch(await page.locator(WIDGET).innerText(), /not reached/);
		}, DESKTOP);
	});

	test('two databases in one chain: one column, the page’s', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			const [home, work] = [inPage(app, 'home'), inPage(app, 'work')];
			await work(['occur', 'tea']);
			// `work` joins `home`'s chain as a session would: admitted there, then
			// handed the chain's ops over the pipe.
			const { secret } = JSON.parse(await home(['sync', 'new-invite', '--expires', '1d']));
			const id = (await work(['sync', 'endpoint-key'])).trim().split('\n').at(-1);
			await home(['sync', 'handshake', id, '--label', 'work', '--addr', '{}', '--invite', secret, '--chain', '']);
			await work(['sync', 'pipe', 'apply'], await home(['sync', 'pipe', 'ops']));
			assert.equal(JSON.parse(await work(['sync', 'status', '--json'])).chain, JSON.parse(await home(['sync', 'status', '--json'])).chain);

			await app.goto('/sync?db=home');
			await rowsDrawn(page, 2);
			// `work`'s copy is one of home's devices.
			assert.deepEqual((await lines(page)).map(([label]) => label), ['datum.day', 'work']);
			// One chain, one column in the grid: this db's, whichever of the two the page is on (da-opbpa).
			const head = page.locator(`${WIDGET} .grid thead th.here .name`);
			assert.equal(await head.innerText(), 'home');
			await app.goto('/sync?db=work');
			assert.equal(await head.innerText(), 'work');
		}, DESKTOP);
	});

	test('names a device whose changes wait for this clock to catch up with its own (da-ns8dq)', async () => {
		const lap = await laptop();
		try {
			// This page's clock an hour behind the laptop's: what the laptop
			// signs is an hour ahead of it, and waits.
			await withWallClock(
				async (app) => {
					await chain(app, 'home', lap);
					await app.goto('/sync');
					const notice = app.page.locator(`${WIDGET} .notice.clock[data-db="home"]`);
					await notice.waitFor();
					// The database, the device, and how far ahead its clock is.
					const said = await notice.innerText();
					assert.match(said, /^⚠/);
					for (const fact of ['home', 'laptop', '1 hour']) assert.ok(said.includes(fact), `${fact}: ${said}`);
				},
				{ clock: Date.now() - 3_600_000 }
			);
		} finally {
			await lap.close();
		}
	});

	test('the grid shows this database’s column first, the others folded behind «other dbs ›», which unfolds them (da-opbpa)', async () => {
		for (const viewport of [{ width: 390, height: 844 }, DESKTOP.viewport])
			await withWallClock(
				async (app) => {
					const { page } = app;
					const heads = () => page.locator(`${WIDGET} .grid thead th[data-db]`).evaluateAll((ths) => ths.map((th) => th.dataset.db));
					const here = () => page.locator(`${WIDGET} .grid thead th.here`).evaluateAll((ths) => ths.map((th) => th.dataset.db));
					const fold = page.locator(`${WIDGET} .grid button.fold`);
					const opened = async (db) => {
						await app.goto(`/sync?db=${db}`);
						await page.locator(`${WIDGET} .grid th[data-db="${db}"]`).waitFor();
					};
					// One database, in a chain of its own: its column alone, and nothing to unfold.
					await member(app, 'datum', 'phone');
					await opened('datum');
					assert.deepEqual(await heads(), ['datum']);
					assert.equal(await fold.count(), 0);

					// Two more, one chained: folded, this one's column alone, marked.
					await member(app, 'home', 'tablet');
					await cli(app, ['--db', 'notes', 'occur', 'jot']);
					await opened('home');
					assert.deepEqual(await heads(), ['home']);
					assert.deepEqual(await here(), ['home']);
					assert.equal(await fold.innerText(), 'other dbs ›');
					await fold.click();
					await until(heads, (h) => h.length === 3);
					assert.equal((await heads())[0], 'home');
					assert.deepEqual((await heads()).toSorted(), ['datum', 'home', 'notes']);
					assert.equal(await fold.innerText(), '‹ fewer');
					// Every database's name on one line, the page's marked by a ▾ over it, never «this db» (da_jo4qko08).
					const tops = await page.locator(`${WIDGET} .grid thead th[data-db] button.name`).evaluateAll((bs) => bs.map((b) => Math.round(b.getBoundingClientRect().top)));
					assert.equal(new Set(tops).size, 1, `the names' tops: ${tops}`);
					assert.deepEqual(await page.locator(`${WIDGET} .grid thead .at`).allInnerTexts(), ['▾']);
					assert.equal(await page.locator(`${WIDGET} .grid thead th.here .at`).count(), 1);
					assert.doesNotMatch(await page.locator(`${WIDGET} .grid thead`).innerText(), /this db/);

					// Another database first, chained or not, whichever is open; the fold folds again.
					await opened('notes');
					assert.equal((await heads())[0], 'notes');
					assert.deepEqual(await here(), ['notes']);
					// Unfolded still: the session holds it across databases.
					assert.equal(await fold.getAttribute('aria-expanded'), 'true');
					await fold.click();
					await until(heads, (h) => h.length === 1);
					assert.deepEqual(await heads(), ['notes']);
				},
				{ viewport }
			);
	});
});

// da-77hqt: a write read every database's sync state at once, the page's own
// included, past the second a layout behind waits for: so a tap in collect,
// with the sync tab kept behind it, waited on those reads.
describe('when the sync widget reads again', () => {
	/**
	 * Every `chain list`, `sync status` and `sync grid` from here, by when it
	 * started and what it ran, and when each `occur` began: `[ms, argv]`.
	 */
	const watch = (page) =>
		page.evaluate(() => {
			window.__syncRuns = [];
			const previous = window.datum.setRunner((argv, ...rest) => {
				const i = argv.indexOf('sync');
				const read = i >= 0 && (['status', 'grid'].includes(argv[i + 1]) || (argv[i + 1] === 'chain' && argv[i + 2] === 'list'));
				if (read || argv.includes('occur')) window.__syncRuns.push([performance.now(), argv.join(' ')]);
				return previous(argv, ...rest);
			});
		});
	const runs = (page) => page.evaluate(() => window.__syncRuns);
	/** The rounds of reading `db`'s chain: one per `read()`. */
	const rounds = (seen, db) => seen.filter(([, a]) => a.startsWith(`--db ${db} sync chain list`)).length;

	test('behind collect, a logging write reads no sync state until the page has been quiet a second, then reads once', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			await fixture(app);
			await onHome(app);
			await placeRoot(page);
			await app.toCollect();
			await app.idle();
			await watch(page);
			await app.submit('occur coffee');
			await page.waitForFunction(() => window.__syncRuns.some(([, a]) => a.includes('sync chain list')));
			await app.idle();
			await new Promise((resolve) => setTimeout(resolve, 2_500));
			const seen = await runs(page);
			const [wrote] = seen.find(([, a]) => a.includes('occur coffee'));
			const first = Math.min(...seen.filter(([, a]) => !a.includes('occur')).map(([at]) => at));
			assert.ok(first - wrote >= 1_000, `a sync read began ${Math.round(first - wrote)} ms after the write: ${JSON.stringify(seen)}`);
			assert.equal(rounds(seen, 'home'), 1, JSON.stringify(seen));
		}, DESKTOP);
	});

	test('in front, one write to its database reads once', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			await fixture(app);
			await onHome(app);
			await app.idle();
			await watch(page);
			// As the page runs a command (its tab's `sync` pill would take a typed line).
			assert.equal((await page.evaluate(() => window.datum.run(['occur', 'coffee']))).code, 0);
			await app.idle();
			await new Promise((resolve) => setTimeout(resolve, 2_500));
			const seen = await runs(page);
			assert.equal(rounds(seen, 'home'), 1, JSON.stringify(seen));
		}, DESKTOP);
	});

	test('a write to another database, which moves no epoch here, still redraws its column', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			const ids = await fixture(app);
			await onHome(app);
			await page.locator(`${WIDGET} .grid button.fold`).click();
			const work = line(page, 'laptop', 'work');
			await until(() => work.getAttribute('data-mark'), (m) => m === 'pending');
			await session(app, 'work', ids.workLaptop, '--error', REFUSED);
			await until(() => work.getAttribute('data-mark'), (m) => m === 'error');
		}, DESKTOP);
	});
});

// da-uk23v: a chain restore's wipe reaching the page takes what it held, an
// entry made offline before the restore with it; it must not be lost.
describe('a chain restore reaching datum.day', () => {
	test('keeps what it took in a backup beside the database, in OPFS past a reload, which its notice names and `db restore --merge` brings back', async () => {
		const lap = await laptop();
		try {
			await withWallClock(async (app) => {
				const home = inPage(app, 'home');
				await chain(app, 'home', lap);
				const good = await lap.run(['db', 'backup', '-']);
				await home(['occur', 'before']);
				await lap.run(['db', 'restore', '-', '--hard', '--chain', '--yes'], good);
				await home(['sync', 'pipe', 'apply'], await lap.run(['sync', 'pipe', 'ops']));
				assert.equal((await home(['tail'])).includes('before'), false);

				const notice = JSON.parse(await home(['sync', 'status', '--json'])).notices.find((n) => n.kind === 'wipe');
				const file = notice?.text.match(/`datum db restore (\S+) --merge`/)?.[1];
				assert.ok(file, JSON.stringify(notice));
				await app.reload();
				const names = await app.page.evaluate(async (dir) => {
					const files = await (await navigator.storage.getDirectory()).getDirectoryHandle(dir);
					const names = [];
					for await (const name of files.keys()) names.push(name);
					return names;
				}, OPFS_DIR);
				assert.ok(names.includes(file.split('/').at(-1)), names.join(', '));
				await home(['db', 'restore', file, '--merge']);
				assert.equal((await home(['tail'])).includes('before'), true);
			});
		} finally {
			await lap.close();
		}
	});
});
