// The Sync widget's actions (da-bjxts): turn sync on, add a device, lock a
// chain with a passkey, expel with it, and approve a record from its link.
//
// A passkey is Chrome's virtual authenticator (CDP `WebAuthn`), and the app
// is served at https://datum.day, the one origin the CLI takes an assertion
// from (`chain::verify_assertion`). What a test asserts is what the CLI then
// holds — `sync chain list --json` — as well as what the widget draws.
//
// Budget (da-lt0k): on node 22 a FILE was the test `run()` timed
// (da-l5k9e: CI now runs node 24), so 300 s was this file's whole budget — `before(startApp)`, the
// Chromium it launches, and every test in it. `syncactions`, `-leave` and
// `-purge` were one file, its six leave and purge tests waiting out real
// 20 s budgets and idle timeouts: 189 s alone, 243 s in a whole run, and cut
// at 300 s on CI (da-xwjul), before `withApp` shortened them (da-eqjri). A
// cancelled file hides every other file's failures behind it. A group that
// costs a minute wants a file of its own, not another `describe` in one of
// these. What more than one of them needs is `./support/syncactions.mjs`.

import test, { after, before, describe } from 'node:test';
import assert from 'node:assert/strict';
import { generateKeyPairSync } from 'node:crypto';
import { startApp, stopApp } from './support/app.mjs';
import { nativeCopy, pairWith, relayed, startRelay, withWallClock } from './support/sync.mjs';
import { AT_DATUM_DAY, DESKTOP, WIDGET, addAdmin, authenticator, cli, closeManage, endpointId, cellAct, dbMenu, gridLabels, manage, members, openChain, runIn, share } from './support/syncactions.mjs';
import { until } from './support/until.mjs';

let relay;
before(async () => {
	await startApp();
	relay = await startRelay();
});
after(async () => {
	await relay?.stop();
	await stopApp();
});

const revokedOf = async (app, id) => (await members(app)).members.find((m) => m.endpoint === id).revoked;

/** A passkey's public half as `sync admin add` takes it: a key this browser never made. */
const foreignPasskey = (label) =>
	JSON.stringify({
		alg: -7,
		publicKey: generateKeyPairSync('ec', { namedCurve: 'P-256' }).publicKey.export({ format: 'der', type: 'spki' }).toString('base64url'),
		label
	});

describe('the sync widget’s actions', () => {
	test('name this device and its person in the settings, then add a device: the ticket as a QR and a command, which a native copy redeems', async () => {
		const native = await nativeCopy(relay);
		try {
			await withWallClock(
				async (app) => {
					const { page } = app;
					await app.goto('/sync');
					// No chain yet, and no «Turn on sync»: the name and the username are the settings' (da-5wlnr, da-xza37, da-yts41).
					await page.locator(`${WIDGET} header button.settings`).click();
					const edit = page.locator('dialog[data-sync-settings]');
					// The name its chain will assemble, which the CLI says before there is one (da-l341o).
					assert.equal(await edit.getByLabel('This device’s name').inputValue(), 'datum.day');
					await edit.getByLabel('Your username (optional)').fill('bea');
					await edit.getByRole('button', { name: 'Save' }).click();
					await page.locator(`${WIDGET} header .user`).filter({ hasText: /^@bea$/ }).waitFor();
					const offer = await share(page.locator(WIDGET));
					await offer.locator('.qr svg').waitFor();
					await offer.locator('summary', { hasText: 'join from a terminal' }).click();
					const ticket = /datum sync chain join '([^']+)'/.exec(await offer.locator('.ticket').innerText())[1];
					// This browser is the chain's first member, and the chain is open.
					const chain = JSON.parse(await cli(app, ['sync', 'chain', 'list', '--json']));
					assert.equal(chain.members.length, 1);
					assert.equal(chain.members[0].user, 'bea');
					// The chain it started names it as the widget did before it (da-l341o).
					assert.equal(chain.members[0].label, 'datum.day');
					assert.equal(await page.locator(`${WIDGET} header .device`).innerText(), 'datum.day');
					assert.deepEqual(chain.admins, []);

					const joined = await native.run(['sync', 'chain', 'join', ticket]);
					assert.equal(joined.code, 0, joined.stderr);
					await until(async () => (await page.locator(`${WIDGET} .grid tbody tr`).count()) === 2, Boolean);
					await offer.getByRole('button', { name: 'Done' }).click();
					// Pause and stop syncing are the database's, in the menu its name opens (da-dxng1).
					// «Add Sync Vault» once the page has read that no vault is kept (da_v9x8za8k).
					await page.locator(`${WIDGET} [data-add="vault"]`).waitFor();
					assert.deepEqual(await page.locator(`${WIDGET} .actions.add[data-db="datum"] button`).allInnerTexts(), ['Add device', 'Integrate with AI', 'Add Sync Vault']);
					assert.deepEqual(await (await dbMenu(page, 'datum')).locator('button').allInnerTexts(), ['Pause sync', 'Stop syncing']);
					// Open: no admin to remove, and one to add, under Manage (da_jo4qko08).
					assert.match(await page.locator(`${WIDGET} .protect[data-db="datum"]`).innerText(), /⚠ not protected: any device can add devices/);
					const row = await manage(page, 'datum');
					assert.equal(await row.locator('button.admin').count(), 0);
					assert.equal(await row.getByRole('button', { name: 'Add admin' }).count(), 1);
				},
				{ prepare: relayed(relay), viewport: DESKTOP }
			);
		} finally {
			await native.close();
		}
	});

	test('`sync chain invite` typed in the bar opens the widget with the invite under way, which a native copy redeems; a flagged one runs as typed', async () => {
		const native = await nativeCopy(relay);
		try {
			await withWallClock(
				async (app) => {
					const { page } = app;
					await app.goto('/');
					assert.equal(await page.locator(WIDGET).count(), 0, 'the sync widget is not on the default page');
					// A flag the widget has no word for is the CLI's, which has no network.
					await app.submit('sync chain invite --reader');
					// Refused, naming what the build lacks.
					assert.match((await app.outputs()).at(-1), /\bnetworking\b/);
					assert.equal(await page.locator(WIDGET).count(), 0);

					await app.submit('sync chain invite');
					const offer = page.locator(`${WIDGET} .offer[data-db="datum"]`);
					await offer.locator('.qr svg').waitFor();
					await offer.locator('summary', { hasText: 'join from a terminal' }).click();
					const ticket = /datum sync chain join '([^']+)'/.exec(await offer.locator('.ticket').innerText())[1];
					const joined = await native.run(['sync', 'chain', 'join', ticket]);
					assert.equal(joined.code, 0, joined.stderr);
					await until(async () => (await page.locator(`${WIDGET} .grid tbody tr`).count()) === 2, Boolean);
				},
				{ prepare: relayed(relay), viewport: DESKTOP }
			);
		} finally {
			await native.close();
		}
	});

	test('a passkey locks the chain; an expel is approved with it and the device is drawn no more', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			await authenticator(page);
			const phone = await openChain(app);
			await app.goto('/sync?db=home');
			await addAdmin(page);
			const chain = await members(app);
			assert.equal(chain.admins.length, 1);
			assert.match(chain.admins[0].key, /^(es256|eddsa):/);
			assert.equal(chain.admins[0].label, 'my phone');

			// Locked: the expel stops at an approve link, which the passkey signs.
			await cellAct(page, 'phone', 'home', 'expel');
			const asked = page.locator('dialog.confirm');
			// The device, the database, and the act a lost or stolen device takes instead (da-fstz5).
			for (const fact of ['phone', 'home', 'Unjoin']) assert.ok((await asked.innerText()).includes(fact), fact);
			await asked.getByRole('button', { name: 'expel' }).click();
			await until(() => gridLabels(page), (labels) => labels.length === 1);
			assert.equal((await gridLabels(page)).includes('phone'), false);
			assert.equal(await page.locator(`${WIDGET} .failure`).count(), 0);
			assert.ok(await revokedOf(app, phone));
		}, AT_DATUM_DAY);
	});

	test('a refused action reads the CLI’s reason, without its «Error: » (da-s6o5z)', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			await openChain(app);
			await app.goto('/sync?db=home');
			await page.locator(`${WIDGET} header button.settings`).click();
			const edit = page.locator('dialog[data-sync-settings]');
			await edit.getByLabel('This device’s name').fill('x'.repeat(65));
			await edit.getByRole('button', { name: 'Save' }).click();
			const failure = page.locator(`${WIDGET} .failure`);
			await failure.waitFor();
			// The limit and the length, and no «Error: ».
			const said = await failure.innerText();
			assert.match(said, /\b64\b.*\b65\b/);
			assert.doesNotMatch(said, /^Error/);
		}, { viewport: DESKTOP });
	});

	test('an unjoin previews what goes and takes the device’s name typed, and leaves no unpurge (da-q4rau)', async () => {
		await withWallClock(
			async (app) => {
				const { page } = app;
				const phone = await openChain(app);
				const of = async () => (await members(app)).members.find((m) => m.endpoint === phone);
				await app.goto('/sync?db=home');
				await cellAct(page, 'phone', 'home', 'unjoin');
				const dialog = page.locator('dialog.confirm');
				// It names the device and the database, and counts no entry: it changed none.
				const said = await dialog.innerText();
				for (const fact of ['phone', 'home']) assert.ok(said.includes(fact), fact);
				assert.doesNotMatch(said, /\d+ entr(y|ies)\b/);
				// A wrong name is a no.
				await dialog.locator('input').fill('phon');
				await dialog.getByRole('button', { name: 'unjoin', exact: true }).click();
				assert.equal((await of()).purged, null);

				await cellAct(page, 'phone', 'home', 'unjoin');
				await dialog.locator('input').fill('phone');
				await dialog.getByRole('button', { name: 'unjoin', exact: true }).click();
				// Unjoined, it is drawn nowhere, and nothing says one is hidden (da-5wlnr).
				await until(() => gridLabels(page), (labels) => !labels.includes('phone'));
				assert.equal(await page.locator(`${WIDGET} .revoked`).count(), 0);
				assert.equal(await page.locator(`${WIDGET} .failure`).count(), 0);
				assert.ok((await of()).purged);
			},
			{ viewport: DESKTOP }
		);
	});

	test('removing the last admin asks first, and only a yes unlocks the chain', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			await authenticator(page);
			await openChain(app);
			await app.goto('/sync?db=home');
			await addAdmin(page);
			assert.match(await page.locator(`${WIDGET} .protect[data-db="home"]`).innerText(), /✓ sync chain protected with your passkey/);
			const chain = await manage(page);
			const remove = chain.getByRole('button', { name: 'remove my phone' });

			await remove.click();
			const dialog = page.locator('dialog.confirm');
			assert.equal(await dialog.getByRole('button', { name: 'unlock' }).count(), 1);
			await dialog.getByRole('button', { name: 'cancel' }).click();
			assert.equal((await members(app)).admins.length, 1);

			await remove.click();
			await dialog.getByRole('button', { name: 'unlock' }).click();
			await chain.getByRole('button', { name: 'Add admin' }).waitFor();
			assert.deepEqual((await members(app)).admins, []);
			await closeManage(page);
			assert.match(await page.locator(`${WIDGET} .protect[data-db="home"]`).innerText(), /⚠ not protected/);
			// Every copy keeps the notice until it is acknowledged.
			const notice = page.locator(`${WIDGET} .notice[data-db="home"]`, { hasText: 'unlocked' });
			await notice.waitFor();
			await notice.getByRole('button', { name: 'ok' }).click();
			await until(async () => (await notice.count()) === 0, Boolean);
		}, AT_DATUM_DAY);
	});

	// The root bar's ⚠ (da-8fucg). vividn: «a little warning icon in the upper
	// bar next to the gear … If you click on it it displays a message box
	// saying that another device joined. ok to dismiss. tells user to go to
	// sync to manage». The Sync widget's own line was the only place a notice
	// showed, so this page has none.
	test('an unacknowledged notice is a ⚠ in the root bar with no Sync widget on the page: its dialog names the device and the Sync widget, OK acknowledges it, the next device brings it back, and its revoke revokes it', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			const notices = async () => JSON.parse(await cli(app, ['--db', 'home', 'sync', 'status', '--json'])).notices;
			await openChain(app);
			await app.goto('/repl?db=home');
			assert.equal(await page.locator(WIDGET).count(), 0);
			const warn = page.locator('.root-bar').getByRole('button', { name: 'sync notices' });
			const dialog = page.locator('dialog.confirm');

			await warn.click();
			const said = await dialog.innerText();
			// By label, on this page's clock, with an expel one step away (da-o9xdd).
			assert.match(said, /«home».*\bphone\b.*\b\d\d:\d\d\b/);
			assert.doesNotMatch(said, /via|Z\b|[0-9a-f]{10}/);
			assert.match(said, /Sync widget/);
			assert.equal(await warn.innerText(), '⚠');
			await dialog.getByRole('button', { name: 'expel phone' }).waitFor();
			// Closed without an OK, nothing is acknowledged.
			await dialog.getByRole('button', { name: 'not now' }).click();
			assert.equal((await notices()).length, 1);

			await warn.click();
			await dialog.getByRole('button', { name: 'OK', exact: true }).click();
			await until(() => warn.count(), (n) => n === 0);
			assert.deepEqual(await notices(), []);

			// With the page open: no reload brings the next one.
			await openChain(app, 'tablet');
			await warn.click();
			assert.match(await dialog.innerText(), /\btablet\b.*\b\d\d:\d\d\b/);
			assert.doesNotMatch(await dialog.innerText(), /phone/);
			// Not this reader's: its expel expels it, and acknowledges what was shown.
			await dialog.getByRole('button', { name: 'expel tablet' }).click();
			await until(() => warn.count(), (n) => n === 0);
			assert.deepEqual(await notices(), []);
			const tablet = (await members(app)).members.find((m) => m.label === 'tablet');
			assert.ok(tablet?.revoked, JSON.stringify(tablet));

			// Two devices one label: each button names its own by its id too.
			const pads = [await openChain(app, 'pad'), await openChain(app, 'pad')];
			await until(() => page.evaluate(() => window.datum.sync.states().home?.notices?.length), (n) => n === 2);
			await warn.click();
			for (const pad of pads) await dialog.getByRole('button', { name: `expel pad (${pad.slice(0, 8)})`, exact: true }).waitFor();
			await dialog.getByRole('button', { name: 'not now' }).click();
		}, { viewport: DESKTOP });
	});

	// The joiner's side (da-o9xdd): the members it found in the chain it
	// joined were there before it, so they are no news of a device joining.
	// vremya: «on the joiner, one plain line in place of a ⚠ per member».
	test('a database that joins a chain is told its members once, plainly, under an ⓘ and not a ⚠ per member', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			await openChain(app);
			const { secret } = JSON.parse(await cli(app, ['--db', 'home', 'sync', 'new-invite', '--expires', '1d']));
			const away = (await cli(app, ['--db', 'away', 'sync', 'endpoint-key'])).trim();
			await cli(app, ['--db', 'home', 'sync', 'handshake', away, '--label', 'away', '--addr', '{}', '--invite', secret, '--chain', '']);
			const vector = (await cli(app, ['--db', 'away', 'sync', 'pipe', 'vector'])).trim();
			await cli(app, ['--db', 'away', 'sync', 'pipe', 'apply'], await cli(app, ['--db', 'home', 'sync', 'pipe', 'ops', '--since', vector]));
			const notices = async () => JSON.parse(await cli(app, ['--db', 'away', 'sync', 'status', '--json'])).notices;
			assert.deepEqual((await notices()).map((n) => [n.kind, n.who]), [['member', 'joined']]);

			await app.goto('/repl?db=away');
			const told = page.locator('.root-bar').getByRole('button', { name: 'sync notices' });
			assert.equal(await told.innerText(), 'ⓘ');
			await told.click();
			const dialog = page.locator('dialog.confirm');
			const said = await dialog.innerText();
			assert.match(said, /«away».*\bphone\b.*\b\d\d:\d\d\b/);
			assert.equal(await dialog.getByRole('button', { name: /^expel/ }).count(), 0);
			await dialog.getByRole('button', { name: 'OK' }).click();
			await until(() => told.count(), (n) => n === 0);
			assert.deepEqual(await notices(), []);
		}, { viewport: DESKTOP });
	});

	// A device another member let in reaches this copy as an op, in a session
	// with a peer it already knows: only what came in says the chain changed.
	test('a device another member admitted is a ⚠ here once a sync brings its admit', async () => {
		const native = await nativeCopy(relay);
		try {
			await withWallClock(
				async (app) => {
					const { page } = app;
					await pairWith(app, native);
					const { secret } = JSON.parse((await native.run(['sync', 'new-invite', '--expires', '1d'])).stdout);
					const admit = ['sync', 'handshake', endpointId(), '--label', 'tablet', '--addr', '{}', '--invite', secret, '--chain', ''];
					assert.equal((await native.run(admit)).code, 0);
					native.spawn(['sync', 'run']);
					const said = () => page.evaluate(() => (window.datum.sync.states().datum?.notices ?? []).map((n) => n.label));
					await until(said, (labels) => labels.includes('tablet'));
					await page.locator('.root-bar').getByRole('button', { name: 'sync notices' }).click();
					assert.match(await page.locator('dialog.confirm').innerText(), /«datum».*\btablet\b/);
				},
				{ prepare: relayed(relay), viewport: DESKTOP }
			);
		} finally {
			await native.close();
		}
	});

	test('the approve link writes the record into a copy of its chain, with no code to paste; another chain’s shows the code', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			await authenticator(page);
			const phone = await openChain(app);
			await app.goto('/sync?db=home');
			await addAdmin(page);
			// What a CLI in the chain prints when it wants a passkey.
			const asked = await runIn(app, ['--db', 'home', 'sync', 'chain', 'expel', phone]);
			const link = /https:\/\/datum\.day\/sync\/approve#\S+/.exec(asked.stderr)[0];

			await app.goto(`/sync/approve#${link.split('#')[1]}`);
			const card = page.locator(`${WIDGET} .approve`);
			// The card names what the passkey signs: a link is anyone's to send.
			await card.locator('.what').waitFor();
			const what = await card.locator('.what').innerText();
			assert.match(what, /^Expel\b/);
			for (const fact of ['phone', phone.slice(0, 10), 'home']) assert.ok(what.includes(fact), `${fact}: ${what}`);
			await card.getByRole('button', { name: 'approve with passkey' }).click();
			await page.locator(`${WIDGET} .approve .done, ${WIDGET} .failure`).first().waitFor();
			assert.equal(await page.locator(`${WIDGET} .failure`).count(), 0, await page.locator(`${WIDGET}`).innerText());
			assert.ok((await card.locator('.done').innerText()).includes('home'));
			assert.equal(await card.locator('.code').count(), 0);
			assert.ok(await revokedOf(app, phone));

			// The same act in a chain this browser holds no copy of.
			const record = JSON.parse(Buffer.from(link.split('#')[1], 'base64url').toString());
			record.chain = 'elsewhere';
			await card.getByRole('button', { name: 'dismiss' }).click();
			await app.goto(`/sync/approve#${Buffer.from(JSON.stringify(record)).toString('base64url')}`);
			// The device by its id alone, and no database: this browser holds none of that chain.
			const elsewhere = await card.locator('.what').innerText();
			assert.match(elsewhere, /^Expel\b/);
			assert.ok(elsewhere.includes(phone.slice(0, 10)), elsewhere);
			assert.doesNotMatch(elsewhere, /\b(phone|home)\b/);
			await card.getByRole('button', { name: 'approve with passkey' }).click();
			await card.locator('.code').waitFor();
			assert.match(await card.locator('.code').innerText(), /^[A-Za-z0-9_-]{100,}$/);
		}, AT_DATUM_DAY);
	});

	test('a link adding an admin says whose key it is: its label, its fingerprint, and whether this tab made it, never by a key stored (da-jqs2p)', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			await authenticator(page);
			await openChain(app);
			await app.goto('/sync?db=home');
			await addAdmin(page);
			const mine = (await members(app)).admins[0].key;
			// «Please approve my new phone», carrying the sender's own key.
			const asked = await runIn(app, ['--db', 'home', 'sync', 'admin', 'add', foreignPasskey('my new phone')]);
			const link = /https:\/\/datum\.day\/sync\/approve#\S+/.exec(asked.stderr)[0];
			const record = JSON.parse(Buffer.from(link.split('#')[1], 'base64url').toString());
			// Anything on the origin can write the browser's storage: the key planted there is still not this browser's.
			await page.evaluate((key) => localStorage.setItem('datum.syncPasskeys', JSON.stringify([key])), record.key);

			// Each link followed in this document, which holds the passkey «Add admin» made, as a link in the page is.
			const card = page.locator(`${WIDGET} .approve`);
			const words = async (r) => {
				const href = `/sync/approve#${Buffer.from(JSON.stringify(r)).toString('base64url')}`;
				await page.evaluate((href) => {
					const a = Object.assign(document.createElement('a'), { href });
					document.body.append(a);
					a.click();
					a.remove();
				}, href);
				await card.locator('.what').waitFor();
				const said = await card.locator('.what li').allInnerTexts();
				await card.getByRole('button', { name: 'dismiss' }).click();
				await card.waitFor({ state: 'detached' });
				return said;
			};
			const [adds, whose, ...more] = await words(record);
			for (const fact of ['«my new phone»', record.key.slice(6, 18), 'home']) assert.ok(adds.includes(fact), `${fact}: ${adds}`);
			assert.match(whose, /^Not a passkey made in this browser/, 'a key only stored is not vouched for');
			assert.deepEqual(more, []);
			// The passkey this tab made is.
			const [, ours] = await words({ ...record, key: mine, label: 'my phone' });
			assert.equal(ours, 'A passkey made in this browser.');
		}, AT_DATUM_DAY);
	});
});
