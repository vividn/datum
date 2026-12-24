// Signing in to sync with a passkey (da-nf1p4): its WebAuthn PRF output, from
// which the CLI derives the account key — an admin of every chain made signed
// in, and what signs the invite a device of the account redeems to join one
// with no other device's invite. The tab keeps what reads the account's
// record and nothing that signs: each act the account signs asks the passkey
// again (da-k04lr), and a test not about the prompt hands the run the PRF
// output, as the page does once it has asked (`withPrf`).
//
// A passkey is Chromium's virtual authenticator (CDP `WebAuthn`), with PRF
// (`hasPrf`) or without; the page is served as https://datum.day, the passkey's
// relying party. The two devices are two browser contexts on a local relay.

import test, { after, before, describe } from 'node:test';
import assert from 'node:assert/strict';
import { inWorker, startApp, stopApp, withApp } from './support/app.mjs';
import { backup, countOf, nativeCopy, relayed, startRelay, verifyOf, withWallClock } from './support/sync.mjs';
import { AT_DATUM_DAY, WIDGET, authenticator, manage } from './support/syncactions.mjs';
import { pkarrRelay } from './support/pkarr.mjs';
import { settingsDoor } from './support/layout.mjs';
import { until } from './support/until.mjs';
import { resolveLibAsSource } from './support/libhook.mjs';

resolveLibAsSource();
const { browserDeviceName } = await import('../src/lib/clientId.ts');

/** The PRF output whose account key `chain.rs`'s derivation test names: the web's is the same CLI's. */
const PRF = '07'.repeat(32);
const KEY = 'ed25519:f71518e0672bdcd79e5cb2e5a1143eaaa5699998a08f28b2fa10716998e761ef';

let relay;
before(async () => {
	await startApp();
	relay = await startRelay();
});
after(async () => {
	await relay?.stop();
	await stopApp();
});

const signIn = (app, secret) => app.page.evaluate((s) => window.datum.sync.signIn(undefined, s), secret);
/** `argv` run with the passkey's PRF output in hand, as the page runs what it just asked the passkey for. */
const withPrf = (app, argv, prf = PRF) =>
	app.page.evaluate(([a, p]) => window.datum.runQuiet(a, undefined, undefined, undefined, undefined, [`DATUM_ACCOUNT=${p}`]), [argv, prf]);
/** A `sync` act in `datum` as the Sync widget runs one: a locked chain's approved with the passkey. */
const act = (app, argv) => app.page.evaluate((a) => window.datum.sync.act('datum', a), argv);
/** How many times the passkey has been asked: its signature count. */
const asked = async ({ cdp, authenticatorId }) =>
	(await cdp.send('WebAuthn.getCredentials', { authenticatorId })).credentials.reduce((n, c) => n + c.signCount, 0);
const account = (page) => page.locator(`${WIDGET} .account`);
/** Signed out, keeping the data: the account line's «Sign out» unfolds the ways out (da_2k5n0l1i, da_k4l1qvkr). */
async function signOut(page) {
	await account(page).getByRole('button', { name: 'Sign out', exact: true }).click();
	await page.locator(`${WIDGET} [data-sign-out] [data-out="keep"]`).click();
	await account(page).getByRole('button', { name: 'Create an account' }).waitFor();
}
/** The account forgotten alone, as another tab's sign-out reaches this one, every chain kept: for a test about signing in again. */
const forget = (page) =>
	page.evaluate(() => {
		localStorage.removeItem('datum.account');
		window.dispatchEvent(new StorageEvent('storage', { key: 'datum.account' }));
	});
/**
 * Every account record publish under way done, then the relay's signed time read
 * (`readRecordSigned`, which waits on them). A sign-in and an act each publish,
 * the act's not awaited: one still running when the clock moves signs then.
 */
const settled = (app) => app.page.evaluate(() => window.datum.sync.recordSigned());
const chainOf = async (app) => JSON.parse((await app.run(['sync', 'chain', 'list', '--json'])).stdout);

/** The passkeys the virtual authenticator holds. */
const credentials = async ({ cdp, authenticatorId }) => (await cdp.send('WebAuthn.getCredentials', { authenticatorId })).credentials;
/** Every value the page stores, by name: `localStorage`, `sessionStorage` and every IndexedDB store. */
const stored = (page) =>
	page.evaluate(async () => {
		const out = [...Object.entries(localStorage), ...Object.entries(sessionStorage)];
		const done = (r) => new Promise((ok, no) => ((r.onsuccess = () => ok(r.result)), (r.onerror = () => no(r.error))));
		for (const { name } of await indexedDB.databases()) {
			const db = await done(indexedDB.open(name));
			for (const s of db.objectStoreNames) out.push([`${name}/${s}`, JSON.stringify(await done(db.transaction(s).objectStore(s).getAll()))]);
			db.close();
		}
		return out;
	});
const PASSKEYS = 'datum.accountPasskeys';

/** Count the page's `navigator.credentials.get` and `.create` from here on: what the returned function reads. */
async function countCalls(page) {
	await page.evaluate(() => {
		const c = navigator.credentials;
		const n = (window.__credentialCalls = { get: 0, create: 0 });
		const [get, create] = [c.get.bind(c), c.create.bind(c)];
		c.get = (o) => (n.get++, get(o));
		c.create = (o) => (n.create++, create(o));
	});
	return () => page.evaluate(() => ({ ...window.__credentialCalls }));
}

/**
 * Make a passkey from the widget, which signs the tab in. Once the widget's grid has landed: it once landed above
 * the account row, moving the button 108 px down, and a card still may, and Playwright checks a click's target on the press alone,
 * so a press before it and a release after it click nothing (da-843s9).
 */
async function newPasskey(page) {
	await page.locator(`${WIDGET} section.grid`).waitFor();
	await account(page).getByRole('button', { name: 'Create an account' }).click();
	await page.locator('dialog.ask input').fill('my phone');
	await page.locator('dialog.ask').getByRole('button', { name: 'make' }).click();
}

/** WebKit's text for a WebAuthn call it refuses, as a laptop's Safari showed it raw (da-9xx29). */
const WEBKIT_REFUSAL = 'The request is not allowed by the user agent or the platform in the current context, possibly because the user denied permission.';
/** The page's first `navigator.credentials.get` after each `create` refused as Safari refuses it, the tap spent by the create. */
const refuseGetAfterCreate = (page) =>
	page.evaluate((raw) => {
		const c = navigator.credentials;
		const [get, create] = [c.get.bind(c), c.create.bind(c)];
		let fresh = false;
		c.create = (o) => ((fresh = true), create(o));
		c.get = (o) => (fresh ? ((fresh = false), Promise.reject(new DOMException(raw, 'NotAllowedError'))) : get(o));
	}, WEBKIT_REFUSAL);

const BRAND = '.root-bar .brand';
const DBS = '[role="menu"][aria-label="databases"]';
/** The app up again after a load the page itself began. */
async function upAgain(page) {
	await page.locator('.prompt-bar input:not([data-starting])').waitFor();
	await page.waitForFunction(() => typeof window.datum?.run === 'function');
}
/** The logo's menu opened, once the page is up. */
async function openDbs(page) {
	await upAgain(page);
	if (!(await page.locator(DBS).count())) {
		// By the brand: a picker sliding out (da_2gz885lm) is still drawn, inert.
		if ((await page.locator(BRAND).getAttribute('aria-expanded')) !== 'true') await page.locator(BRAND).click();
		await page.locator('.root-bar .more:not([inert])').click();
	}
	await page.locator(DBS).waitFor();
}
/** Each database the logo's menu lists, and whose it says it is (da-wfa65). */
const kinds = (page) =>
	page.locator(`${DBS} button[role="menuitemradio"]`).evaluateAll((all) =>
		Object.fromEntries(
			all.map((b) => [
				[...b.childNodes].filter((n) => n.nodeType === Node.TEXT_NODE).map((n) => n.textContent).join('').trim(),
				b.querySelector('.aside')?.textContent ?? null
			])
		)
	);
/** Every PRF output the page's passkey gives from here on, the last kept across a load: what the returned function reads. */
async function prfs(page) {
	await page.evaluate(() => {
		const c = navigator.credentials;
		const get = c.get.bind(c);
		c.get = async (o) => {
			const cred = await get(o);
			const first = cred?.getClientExtensionResults().prf?.results?.first;
			if (first) sessionStorage.setItem('test.prf', [...new Uint8Array(first)].map((x) => x.toString(16).padStart(2, '0')).join(''));
			return cred;
		};
	});
	return () => page.evaluate(() => sessionStorage.getItem('test.prf'));
}

describe('signing in to sync with a passkey', () => {
	for (const [width, viewport] of [
		['desktop', AT_DATUM_DAY.viewport],
		['phone', { width: 390, height: 844 }]
	]) {
		test(`a known PRF output signs in to the key the CLI derives for it; signed out, the widget offers the passkey again (${width})`, async () => {
			await withWallClock(async (app) => {
				const { page } = app;
				await app.goto('/sync');
				assert.equal(await signIn(app, PRF), KEY);
				await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
				assert.equal(await page.locator(`${WIDGET} .signed-in`).getAttribute('title'), KEY);
				await signOut(page);
				await account(page).getByRole('button', { name: 'Sign in with a passkey' }).waitFor();
				// Signed out, nothing is signed in for the CLI either.
				assert.notEqual((await app.run(['sync', 'account'])).code, 0);
			}, { ...AT_DATUM_DAY, viewport });
		});
	}

	test('a new passkey with PRF signs in, and a chain made then is the account’s: its key the admin, and the passkey is asked for each invite after (da-k04lr)', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			const passkey = await authenticator(page, { hasPrf: true });
			await app.goto('/sync');
			await newPasskey(page);
			await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
			const key = await page.locator(`${WIDGET} .signed-in`).getAttribute('title');
			assert.match(key, /^ed25519:[0-9a-f]{64}$/);
			// Signed in, the tab holds nothing that signs: the run stops at the passkey.
			const held = await app.run(['sync', 'new-invite']);
			assert.notEqual(held.code, 0);
			assert.match(held.stderr, /https:\/\/datum\.day\/sync\/approve#/);
			assert.equal((await chainOf(app)).chain, null);
			// As the widget runs it, the passkey approves the chain and its first invite at once.
			let before = await asked(passkey);
			const made = await act(app, ['sync', 'new-invite']);
			assert.equal(made.code, 0, made.stderr);
			assert.equal(await asked(passkey), before + 1);
			// Its admins: the account, and the passkey it signed in with (da-wsx4k).
			const chain = await chainOf(app);
			assert.deepEqual(
				chain.admins.map((a) => [a.key.replace(/^(es256|eddsa):.*/, 'passkey'), a.label]),
				[
					[key, 'account'],
					['passkey', 'my phone']
				]
			);
			// Locked by the account, the next invite asks the passkey again.
			before = await asked(passkey);
			const again = await act(app, ['sync', 'new-invite']);
			assert.equal(again.code, 0, again.stderr);
			assert.equal(await asked(passkey), before + 1);
			assert.equal(await page.locator(`${WIDGET} .failure`).count(), 0);
		}, { ...AT_DATUM_DAY, prepare: pkarrRelay().prepare });
	});

	test('the relay drops the account record 7 days after its signing: past 5 the widget says when, and its button re-signs it with one passkey tap, never unasked (da-6vmak)', async () => {
		const pkarr = pkarrRelay();
		const DAY = 86_400_000;
		await withApp(async (app) => {
			const { page } = app;
			const passkey = await authenticator(page, { hasPrf: true });
			await app.goto('/sync');
			await newPasskey(page);
			await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
			// A chain made, the approval publishes the record, signed at the held clock.
			const signed = app.clock.at();
			assert.equal((await act(app, ['sync', 'new-invite'])).code, 0);
			await settled(app);
			assert.equal(pkarr.held.size, 1);
			const [first] = pkarr.held.values();
			assert.equal(Number(first.readBigUInt64BE(64) / 1000n), signed);
			const lapsing = page.locator(`${WIDGET} .account .lapsing`);
			const renew = account(page).getByRole('button', { name: 'Renew with passkey' });
			const before = await asked(passkey);

			// A day on, nothing is said.
			await app.clock.set(signed + DAY);
			await page.waitForTimeout(1500);
			assert.equal(await lapsing.count(), 0);
			// Six days on, the notice, and the passkey still not asked.
			await app.clock.set(signed + 6 * DAY);
			await lapsing.waitFor();
			assert.match(await lapsing.innerText(), /lapses in 1 day\b/);
			assert.equal(await asked(passkey), before);

			// The press asks it once, and the relay holds a record signed now.
			await renew.click();
			await until(() => Number([...pkarr.held.values()][0].readBigUInt64BE(64) / 1000n), (t) => t === signed + 6 * DAY);
			assert.equal(await asked(passkey), before + 1);
			await lapsing.waitFor({ state: 'detached' });
			assert.equal(await page.locator(`${WIDGET} .failure`).count(), 0);
		}, { ...AT_DATUM_DAY, prepare: pkarr.prepare });
	});

	test('with no record on the relay (lapsed), the widget says so where a chain here is the account’s, and its button publishes one the next read finds; an account with no chain is told nothing (da-6vmak)', async () => {
		const pkarr = pkarrRelay();
		await withApp(async (app) => {
			const { page } = app;
			const passkey = await authenticator(page, { hasPrf: true });
			// The Sync widget's half-hourly read, now.
			const read = () => page.evaluate(() => window.datum.sync.recordSigned());
			await app.goto('/sync');
			await newPasskey(page);
			await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
			const lapsing = page.locator(`${WIDGET} .account .lapsing`);
			// No chain of the account's: nothing to publish, and nothing said.
			await read();
			await page.waitForTimeout(1500);
			assert.equal(pkarr.held.size, 0);
			assert.equal(await lapsing.count(), 0);

			// A chain the account is admin of, its record then gone from the relay.
			assert.equal((await act(app, ['sync', 'new-invite'])).code, 0);
			await settled(app);
			assert.equal(pkarr.held.size, 1);
			pkarr.held.clear();
			const before = await asked(passkey);
			await read();
			await lapsing.waitFor();
			assert.match(await lapsing.innerText(), /isn’t on the relay/);
			assert.equal(await asked(passkey), before);

			// The press asks the passkey once and publishes it; the next read finds it.
			await account(page).getByRole('button', { name: 'Renew with passkey' }).click();
			await until(() => pkarr.held.size, (n) => n === 1);
			assert.equal(await asked(passkey), before + 1);
			await read();
			await lapsing.waitFor({ state: 'detached' });
			assert.equal(await page.locator(`${WIDGET} .failure`).count(), 0);
		}, { ...AT_DATUM_DAY, prepare: pkarr.prepare });
	});

	test('signed in, a reload stays signed in and nothing stored signs; «Sign out» outlasts a reload too (da-wsx4k)', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			await app.goto('/sync');
			assert.equal(await signIn(app, PRF), KEY);
			await app.reload();
			await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
			assert.equal(await page.locator(`${WIDGET} .signed-in`).getAttribute('title'), KEY);
			assert.equal(JSON.parse((await app.run(['sync', 'account'])).stdout).key, KEY);
			// Kept, it reads the account and signs nothing: the account's act stops at the passkey.
			const held = await app.run(['sync', 'new-invite']);
			assert.match(held.stderr, /https:\/\/datum\.day\/sync\/approve#/);
			const all = await stored(page);
			assert.ok(all.some(([, v]) => v.includes(KEY)), 'the account is stored nowhere: the search tests nothing');
			assert.deepEqual(
				all.filter(([, v]) => v.includes(PRF)).map(([k]) => k),
				[]
			);
			await signOut(page);
			await app.reload();
			await page.locator(`${WIDGET} .account[data-signed="out"]`).waitFor();
			assert.notEqual((await app.run(['sync', 'account'])).code, 0);
		}, AT_DATUM_DAY);
	});

	test('signed in, «Use login key as admin» makes no passkey: the chain’s admins are the account and the passkey signed in with, its record is published, and it approves the chain’s acts (da-wsx4k, da-3y39q, da-wfa65)', async () => {
		const pkarr = pkarrRelay();
		await withWallClock(async (app) => {
			const { page } = app;
			const passkey = await authenticator(page, { hasPrf: true });
			await app.goto('/sync');
			// An open chain, started signed out.
			assert.equal((await app.run(['sync', 'new-invite'])).code, 0);
			await newPasskey(page);
			await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
			const key = await page.locator(`${WIDGET} .signed-in`).getAttribute('title');
			assert.equal((await credentials(passkey)).length, 1);
			const chain = await manage(page, 'datum');
			await chain.getByRole('button', { name: 'Use login key as admin' }).click();
			await chain.locator('.admin').first().waitFor();
			assert.equal((await credentials(passkey)).length, 1);
			assert.equal(await page.locator('dialog.ask').count(), 0);
			const { admins } = await chainOf(app);
			// The account key, so the account's record lists the chain (da-wfa65), and the passkey signed in with.
			assert.deepEqual(
				admins.map((a) => [a.key.replace(/^(es256|eddsa):.*/, 'passkey'), a.label]),
				[
					[key, 'account'],
					['passkey', 'my phone']
				]
			);
			await settled(app);
			assert.equal(pkarr.held.size, 1);
			// Locked by it, an act asks it once, and is done.
			const before = await asked(passkey);
			const made = await act(app, ['sync', 'new-invite']);
			assert.equal(made.code, 0, made.stderr);
			assert.equal(await asked(passkey), before + 1);
			assert.equal(await page.locator(`${WIDGET} .failure`).count(), 0);
		}, { ...AT_DATUM_DAY, prepare: pkarr.prepare });
	});

	for (const hint of [true, false])
		test(`signed in, a reload later, «Use login key as admin» on a chain unlocked asks the sign-in passkey once and makes it and the account the admins again, ${hint ? 'with' : 'without'} this browser’s hint of it, and makes no passkey (da-eyxgc, da-3y39q)`, async () => {
			await withWallClock(async (app) => {
				const { page } = app;
				const passkey = await authenticator(page, { hasPrf: true });
				await app.goto('/sync');
				assert.equal((await app.run(['sync', 'new-invite'])).code, 0);
				await newPasskey(page);
				await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
				const chain = await manage(page, 'datum');
				await chain.getByRole('button', { name: 'Use login key as admin' }).click();
				await chain.locator('.admin').first().waitFor();
				const admins = (await chainOf(app)).admins.map((a) => a.key);
				assert.equal(admins.length, 2);
				// Unlocked: its two admins removed, the passkey approving.
				for (const [label, last] of [['my phone', false], ['account', true]]) {
					const removed = await act(app, ['sync', 'admin', 'remove', label, ...(last ? ['--allow-unlock'] : [])]);
					assert.equal(removed.code, 0, removed.stderr);
				}
				assert.deepEqual((await chainOf(app)).admins, []);
				// A tab that proved nothing yet, and, without the hint, as a browser the passkey was synced to.
				if (!hint) await page.evaluate((k) => localStorage.removeItem(k), PASSKEYS);
				await app.reload();
				await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
				const calls = await countCalls(page);
				await manage(page, 'datum');
				await chain.getByRole('button', { name: 'Use login key as admin' }).click();
				await chain.locator('.admin').first().waitFor();
				assert.deepEqual(
					(await chainOf(app)).admins.map((a) => a.key),
					admins
				);
				assert.deepEqual(await calls(), { get: 1, create: 0 });
				assert.equal((await credentials(passkey)).length, 1);
				assert.equal(await page.locator(`${WIDGET} .failure`).count(), 0);
			}, { ...AT_DATUM_DAY, prepare: pkarrRelay().prepare });
		});

	test('«Use login key as admin» where no chain here ever named the passkey’s key: one assertion, no passkey made, and the chain is locked by the account that assertion is (da-3y39q)', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			const passkey = await authenticator(page, { hasPrf: true });
			await app.goto('/sync');
			assert.equal((await app.run(['sync', 'new-invite'])).code, 0);
			await newPasskey(page);
			await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
			const key = await page.locator(`${WIDGET} .signed-in`).getAttribute('title');
			// As a passkey made before da-wsx4k, or on a device that never told this one its public key.
			await page.evaluate((k) => localStorage.removeItem(k), PASSKEYS);
			await app.reload();
			const chain = await manage(page, 'datum');
			const use = chain.getByRole('button', { name: 'Use login key as admin' });
			await use.waitFor();
			const calls = await countCalls(page);
			await use.click();
			await chain.locator('.admin').first().waitFor();
			assert.deepEqual(
				(await chainOf(app)).admins.map((a) => [a.key, a.label]),
				[[key, 'account']]
			);
			assert.deepEqual(await calls(), { get: 1, create: 0 });
			assert.equal((await credentials(passkey)).length, 1);
			assert.equal(await page.locator(`${WIDGET} .failure`).count(), 0);
			assert.equal(await use.count(), 0);
			// Locked by it, an act asks the same passkey once.
			const before = await asked(passkey);
			const made = await act(app, ['sync', 'new-invite']);
			assert.equal(made.code, 0, made.stderr);
			assert.equal(await asked(passkey), before + 1);
		}, { ...AT_DATUM_DAY, prepare: pkarrRelay().prepare });
	});

	test('«Use login key as admin» answered by another account’s passkey is refused in one line: no admin added, no passkey made (da-3y39q)', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			const passkey = await authenticator(page, { hasPrf: true });
			await app.goto('/sync');
			assert.equal((await app.run(['sync', 'new-invite'])).code, 0);
			await newPasskey(page);
			await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
			const kept = await page.evaluate(() => localStorage.getItem('datum.account'));
			const [mine] = await credentials(passkey);
			// Another account's passkey, the only one the authenticator offers, and this tab signed in to the first.
			await forget(page);
			await newPasskey(page);
			await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
			await passkey.cdp.send('WebAuthn.removeCredential', { authenticatorId: passkey.authenticatorId, credentialId: mine.credentialId });
			await page.evaluate((v) => localStorage.setItem('datum.account', v), kept);
			await app.reload();
			await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
			assert.equal(await page.locator(`${WIDGET} .signed-in`).getAttribute('title'), JSON.parse(kept).key);
			const chain = await manage(page, 'datum');
			const calls = await countCalls(page);
			await chain.getByRole('button', { name: 'Use login key as admin' }).click();
			const failure = page.locator(`${WIDGET} .failure`);
			await failure.waitFor();
			assert.match(await failure.innerText(), /^That passkey is another account’s: no admin added\.$/);
			assert.deepEqual((await chainOf(app)).admins, []);
			assert.deepEqual(await calls(), { get: 1, create: 0 });
			assert.equal((await credentials(passkey)).length, 1);
		}, { ...AT_DATUM_DAY, prepare: pkarrRelay().prepare });
	});

	test('a browser that did not make the sign-in passkey knows it among the chain’s admins by its sign-in’s signature, and offers no other (da-wsx4k)', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			const passkey = await authenticator(page, { hasPrf: true });
			await app.goto('/sync');
			await newPasskey(page);
			await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
			assert.equal((await act(app, ['sync', 'new-invite'])).code, 0);
			await until(async () => (await chainOf(app)).admins.length, (n) => n === 2);
			await page.locator(`${WIDGET} .protect[data-db="datum"][data-protected="yes"]`).waitFor();
			// As a device it was synced to: the passkey's public key never known here.
			const made = await page.evaluate((k) => localStorage.getItem(k), PASSKEYS);
			await page.evaluate((k) => localStorage.removeItem(k), PASSKEYS);
			await forget(page);
			await account(page).getByRole('button', { name: 'Sign in with a passkey' }).click();
			await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
			assert.equal(await until(() => page.evaluate((k) => localStorage.getItem(k), PASSKEYS), (v) => v !== null), made);
			await until(() => account(page).locator('.make-one').count(), (n) => n === 0);
			assert.equal((await credentials(passkey)).length, 1);
			// After a reload nothing tells a passkey from before from this one: nothing is offered, and the key stays kept.
			await app.reload();
			await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
			assert.equal(await account(page).locator('.make-one').count(), 0);
			assert.equal(await page.evaluate((k) => localStorage.getItem(k), PASSKEYS), made);
		}, { ...AT_DATUM_DAY, prepare: pkarrRelay().prepare });
	});

	test('a sign-in passkey from before is offered once to become one passkey for signing in and admin: the chain takes it and its account, the older one approving; and the new one approves alone (da-wsx4k)', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			const passkey = await authenticator(page, { hasPrf: true });
			await app.goto('/sync');
			await newPasskey(page);
			await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
			const old = await page.locator(`${WIDGET} .signed-in`).getAttribute('title');
			// As before da-wsx4k: no passkey of the account known, and its chain locked by the account alone.
			await page.evaluate((k) => localStorage.removeItem(k), PASSKEYS);
			assert.equal((await act(app, ['sync', 'new-invite'])).code, 0);
			assert.deepEqual(
				(await chainOf(app)).admins.map((a) => a.key),
				[old]
			);
			await page.locator(`${WIDGET} .protect[data-db="datum"][data-protected="yes"]`).waitFor();
			const [{ credentialId: older }] = await credentials(passkey);
			const make = account(page).locator('.make-one');
			await make.click();
			await page.locator('dialog.ask input').fill('one passkey');
			await page.locator('dialog.ask').getByRole('button', { name: 'make' }).click();
			await account(page).locator('.one-said').waitFor();
			assert.equal(await page.locator(`${WIDGET} .failure`).count(), 0);
			assert.equal((await credentials(passkey)).length, 2);
			const key = await page.locator(`${WIDGET} .signed-in`).getAttribute('title');
			assert.notEqual(key, old);
			assert.deepEqual(
				(await chainOf(app)).admins.map((a) => [a.key.replace(/^(es256|eddsa):.*/, 'passkey'), a.label]),
				[
					[old, 'account'],
					[key, 'account'],
					['passkey', 'one passkey']
				]
			);
			assert.equal(await make.count(), 0);
			// The older passkey gone from the password manager, the new one approves alone.
			await passkey.cdp.send('WebAuthn.removeCredential', { authenticatorId: passkey.authenticatorId, credentialId: older });
			const before = await asked(passkey);
			const again = await act(app, ['sync', 'new-invite']);
			assert.equal(again.code, 0, again.stderr);
			assert.equal(await asked(passkey), before + 1);
		}, { ...AT_DATUM_DAY, prepare: pkarrRelay().prepare });
	});

	test('«Not now» ends the offer of one passkey for that account: signing in again does not bring it back (da-wsx4k)', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			await authenticator(page, { hasPrf: true });
			await app.goto('/sync');
			await newPasskey(page);
			await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
			await page.evaluate((k) => localStorage.removeItem(k), PASSKEYS);
			assert.equal((await act(app, ['sync', 'new-invite'])).code, 0);
			const make = account(page).locator('.make-one');
			await make.waitFor();
			await account(page).getByRole('button', { name: 'Not now' }).click();
			await make.waitFor({ state: 'detached' });
			await forget(page);
			await account(page).getByRole('button', { name: 'Sign in with a passkey' }).click();
			await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
			await page.locator(`${WIDGET} .protect[data-db="datum"][data-protected="yes"]`).waitFor();
			assert.equal(await make.count(), 0);
		}, { ...AT_DATUM_DAY, prepare: pkarrRelay().prepare });
	});

	test('a chain the move to one passkey misses is said, with the older passkey kept for it (da-wsx4k)', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			const passkey = await authenticator(page, { hasPrf: true });
			const { cdp, authenticatorId } = passkey;
			await app.goto('/sync');
			await newPasskey(page);
			await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
			const old = await page.locator(`${WIDGET} .signed-in`).getAttribute('title');
			await page.evaluate((k) => localStorage.removeItem(k), PASSKEYS);
			assert.equal((await act(app, ['sync', 'new-invite'])).code, 0);
			await page.locator(`${WIDGET} .protect[data-db="datum"][data-protected="yes"]`).waitFor();
			// The older passkey away as the move asks it: the chain is not moved, and the widget says so.
			const [older] = await credentials(passkey);
			await cdp.send('WebAuthn.removeCredential', { authenticatorId, credentialId: older.credentialId });
			await account(page).locator('.make-one').click();
			await page.locator('dialog.ask input').fill('one passkey');
			await page.locator('dialog.ask').getByRole('button', { name: 'make' }).click();
			const said = account(page).locator('.one-said');
			await said.waitFor();
			assert.match(await said.innerText(), /datum did not take it/);
			assert.match(await said.innerText(), /keep the older passkeys/);
			assert.deepEqual(
				(await chainOf(app)).admins.map((a) => a.key),
				[old]
			);
			assert.notEqual(await page.locator(`${WIDGET} .signed-in`).getAttribute('title'), old);
		}, { ...AT_DATUM_DAY, prepare: pkarrRelay().prepare });
	});

	test('a passkey key stored for the account is no admin until an assertion proves it: another key written there is listed by no chain and refused by «Add passkey», the true one proven by the approval (da-wsx4k)', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			await authenticator(page, { hasPrf: true });
			await app.goto('/sync');
			await newPasskey(page);
			await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
			const key = await page.locator(`${WIDGET} .signed-in`).getAttribute('title');
			const made = JSON.parse(await page.evaluate((k) => localStorage.getItem(k), PASSKEYS))[key];
			// Another public key written for the account, as anything on the origin could.
			const other = await page.evaluate(async () => {
				const pair = await crypto.subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, true, ['sign', 'verify']);
				const spki = new Uint8Array(await crypto.subtle.exportKey('spki', pair.publicKey));
				const publicKey = btoa(String.fromCharCode(...spki)).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
				return JSON.stringify({ alg: -7, publicKey, label: 'not mine' });
			});
			const write = (passkey) => page.evaluate(([k, a, p]) => localStorage.setItem(k, JSON.stringify({ [a]: p })), [PASSKEYS, key, passkey]);
			await write(other);
			const admins = async () => (await chainOf(app)).admins.map((a) => [a.key.replace(/^(es256|eddsa):.*/, 'passkey'), a.label]);
			// A chain started signed in lists the account alone.
			assert.equal((await act(app, ['sync', 'new-invite'])).code, 0);
			assert.deepEqual(await admins(), [[key, 'account']]);
			// «Add passkey» is approved by the true passkey, which is not the key stored: refused, nothing written.
			await page.locator(`${WIDGET} .protect[data-db="datum"][data-protected="yes"]`).waitFor();
			const chain = await manage(page, 'datum');
			await chain.getByRole('button', { name: 'Add passkey' }).click();
			await page.locator(`${WIDGET} .failure`).waitFor();
			assert.match(await page.locator(`${WIDGET} .failure`).innerText(), /not the one kept for your account/);
			assert.deepEqual(await admins(), [[key, 'account']]);
			// The true key, unproven after a reload, is proven by the approval and added.
			await write(made);
			await app.reload();
			await page.locator(`${WIDGET} .protect[data-db="datum"][data-protected="yes"]`).waitFor();
			await manage(page, 'datum');
			await chain.getByRole('button', { name: 'Add passkey' }).click();
			await until(() => chain.locator('.admin').count(), (n) => n === 2);
			assert.equal(await page.locator(`${WIDGET} .failure`).count(), 0);
			assert.deepEqual(await admins(), [
				[key, 'account'],
				['passkey', 'my phone']
			]);
		}, { ...AT_DATUM_DAY, prepare: pkarrRelay().prepare });
	});

	test('with an older datum.day passkey still in the authenticator, a locked act asks the account’s passkey alone and is approved by it (da_1t9gy9hh)', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			const passkey = await authenticator(page, { hasPrf: true });
			await app.goto('/sync');
			// An earlier account's passkey, left behind as a factory reset or a second account leaves it.
			await newPasskey(page);
			await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
			const [older] = await credentials(passkey);
			// A new device: the account and its passkey forgotten.
			await page.evaluate(() => ['datum.account', 'datum.accountPasskeys', 'datum.accountPasskeyIds'].forEach((k) => localStorage.removeItem(k)));
			await app.reload();
			await newPasskey(page);
			await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
			const ours = (await credentials(passkey)).find((c) => c.credentialId !== older.credentialId);
			await page.evaluate(() => {
				const c = navigator.credentials;
				const get = c.get.bind(c);
				window.__allowed = [];
				c.get = (o) => (window.__allowed.push(o.publicKey.allowCredentials?.map((d) => btoa(String.fromCharCode(...new Uint8Array(d.id))))), get(o));
			});
			// Started signed in, then an act of the chain it locks: each approval asks the account's passkey alone.
			for (const argv of [['sync', 'new-invite'], ['sync', 'new-invite']]) assert.equal((await act(app, argv)).code, 0);
			assert.deepEqual(await page.evaluate(() => window.__allowed), [[ours.credentialId], [ours.credentialId]]);
		}, { ...AT_DATUM_DAY, prepare: pkarrRelay().prepare });
	});

	test('signed in, `new database` offers a switch, on: the database is the account’s as it opens, one passkey tap, its record published, and a second device signed in joins it; the logo’s menu says whose each is (da-wfa65)', async () => {
		const pkarr = pkarrRelay();
		await withWallClock(async (app) => {
			const { page } = app;
			const passkey = await authenticator(page, { hasPrf: true });
			await app.goto('/sync');
			await newPasskey(page);
			await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
			const key = await page.locator(`${WIDGET} .signed-in`).getAttribute('title');
			const prf = await prfs(page);
			await openDbs(page);
			await until(() => kinds(page), (k) => k.datum === 'local');

			// A name already here, the switch left on: it opens as it is, and nothing is asked or taken (vremya on #2322).
			const before = await asked(passkey);
			await page.locator(`${DBS} button`, { hasText: 'new database' }).click();
			const dialog = page.locator('dialog.ask');
			assert.equal(await dialog.getByRole('switch').isChecked(), true);
			await dialog.locator('input:not([role="switch"])').fill('datum');
			await dialog.getByRole('button', { name: 'open it' }).click();
			await dialog.waitFor({ state: 'detached' });
			assert.equal((await chainOf(app)).chain, null);
			assert.equal(pkarr.held.size, 0);
			assert.equal(await asked(passkey), before);
			await openDbs(page);
			await until(() => kinds(page), (k) => k.datum === 'local');

			await page.locator(`${DBS} button`, { hasText: 'new database' }).click();
			const toggle = dialog.getByRole('switch');
			assert.equal(await toggle.isChecked(), true, 'signed in, a new database is the account’s by default');
			assert.match(await dialog.locator('label.switch').innerText(), /your account’s/);
			await dialog.locator('input:not([role="switch"])').fill('ours');
			await dialog.getByRole('button', { name: 'open it' }).click();
			await page.waitForURL(/[?&]db=ours\b/);
			await upAgain(page);
			assert.equal(await asked(passkey), before + 1);
			// The account's chain, listed in the record the relay holds before the page moved.
			const ours = JSON.parse((await app.run(['--db', 'ours', 'sync', 'chain', 'list', '--json'])).stdout);
			assert.ok(ours.chain);
			assert.equal(ours.admins[0].key, key);
			assert.equal(pkarr.held.size, 1);
			await openDbs(page);
			await until(() => kinds(page), (k) => k.ours === 'your account’s' && k.datum === 'local');

			// Another device of the account finds it in the record and joins it, no invite from anyone.
			await withWallClock(async (b) => {
				assert.equal(await signIn(b, await prf()), key);
				const found = await b.page.evaluate((p) => window.datum.sync.accountRecord(p), await prf());
				assert.equal(found.held, true);
				assert.deepEqual(found.joined.map((j) => j.db), ['ours'], JSON.stringify(found));
				const joined = JSON.parse((await b.run(['--db', 'ours', 'sync', 'chain', 'list', '--json'])).stdout);
				assert.equal(joined.chain ?? joined.pending_join?.chain, ours.chain, JSON.stringify(joined));
			}, {
				prepare: async (context) => {
					await relayed(relay)(context);
					await pkarr.prepare(context);
				}
			});
		}, { ...AT_DATUM_DAY, prepare: pkarr.prepare });
	});

	test('signing in asks this device’s name before it joins the account’s chains, offering its browser and platform, asks again in its words where the check refuses one, and joins as the name given (da-ec397)', async () => {
		const pkarr = pkarrRelay();
		const opts = {
			prepare: async (context) => {
				await relayed(relay)(context);
				await pkarr.prepare(context);
			}
		};
		await withWallClock(async (b) => {
			const { page } = b;
			// This device's passkey, made and signed out of: the account another device's chain is then made in.
			await authenticator(page, { hasPrf: true });
			await b.goto('/sync');
			const prf = await prfs(page);
			await newPasskey(page);
			await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
			await forget(page);
			await withWallClock(async (a) => {
				await signIn(a, await prf());
				assert.equal((await withPrf(a, ['sync', 'new-invite'], await prf())).code, 0);
				await until(() => a.page.evaluate(() => window.datum.sync.states().datum?.endpoint), Boolean);
				await a.page.evaluate((p) => window.datum.sync.accountRecord(p), await prf());
				assert.equal(pkarr.held.size, 1);
				const { chain } = await chainOf(a);

				const dialog = page.locator('dialog.ask');
				const name = dialog.locator('input');
				const said = () => until(() => page.locator(`${WIDGET} .sign-said, ${WIDGET} .failure`).first().innerText().catch(() => ''), Boolean, 90000);
				// Cancelled, signed in all the same, and nothing joined: a sign-in again asks again.
				await account(page).getByRole('button', { name: 'Sign in with a passkey' }).click();
				await name.waitFor();
				await dialog.getByRole('button', { name: 'cancel' }).click();
				assert.match(await said(), /datum was not joined/);
				assert.equal((await chainOf(b)).pending_join ?? null, null);
				await forget(page);

				await account(page).getByRole('button', { name: 'Sign in with a passkey' }).click();
				await name.waitFor();
				assert.equal(await name.inputValue(), browserDeviceName(await page.evaluate(() => navigator.userAgent)));
				// A name the check refuses is asked again in the refusal's words, the tap not spent, and nothing joined.
				const long = 'x'.repeat(65);
				await name.fill(long);
				await dialog.getByRole('button', { name: 'join' }).click();
				await until(() => dialog.innerText().catch(() => ''), (t) => /at most 64 characters/.test(t));
				assert.equal(await name.inputValue(), long);
				assert.equal((await chainOf(b)).pending_join ?? null, null);
				await name.fill('kitchen');
				await dialog.getByRole('button', { name: 'join' }).click();
				// Its join kept where no member answers at once, as a page at https://datum.day reaches no plain-http relay.
				const joined = await until(said, (t) => /: joined /.test(t), 90000);
				const [, into] = /: joined ([^\s.;]+)/.exec(joined);
				const list = JSON.parse((await b.run(['--db', into, 'sync', 'chain', 'list', '--json'])).stdout);
				assert.equal(list.chain ?? list.pending_join?.chain, chain, JSON.stringify(list));
				const label = list.chain
					? JSON.parse((await b.run(['--db', into, 'sync', 'status', '--json'])).stdout).this.label
					: JSON.parse((await b.run(['--db', into, 'sync', 'pending-join'])).stdout).label;
				assert.equal(label, 'kitchen');
				// The widget's own row says it too, waiting or joined, never «datum.day» (da_ctt4sco0).
				await until(() => page.locator(`${WIDGET} tr.here th`).innerText().catch(() => ''), (t) => t.includes('kitchen'));
				assert.equal(await page.evaluate(() => localStorage.getItem('datum-device-name')), 'kitchen');
				// A reload keeps it, and a database in no chain or join is called by it too.
				await b.reload();
				await until(() => page.locator(`${WIDGET} tr.here th`).innerText().catch(() => ''), (t) => t.includes('kitchen'));
				assert.equal((await b.run(['--db', 'spare', 'occur', 'tea'])).code, 0);
				assert.equal(JSON.parse((await b.run(['--db', 'spare', 'sync', 'chain', 'list', '--json'])).stdout).label, 'kitchen');
			}, opts);
		}, { ...AT_DATUM_DAY, ...opts });
	});

	test('a device signed in with nothing else of the account online lists the chain’s devices from the account’s pages and offers its vault’s «OAuth Login», at one passkey tap; a grant kept, the vault is listed in its place (da_buol0ko5)', async () => {
		const pkarr = pkarrRelay();
		const opts = {
			prepare: async (context) => {
				await relayed(relay)(context);
				await pkarr.prepare(context);
			}
		};
		await withWallClock(async (b) => {
			const { page } = b;
			await authenticator(page, { hasPrf: true });
			await b.goto('/sync');
			const prf = await prfs(page);
			await newPasskey(page);
			await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
			await forget(page);
			await withWallClock(async (a) => {
				// a's chain, its name, an agent and a vault in Dropbox, published with its pages of devices.
				await signIn(a, await prf());
				assert.equal((await withPrf(a, ['sync', 'new-invite'], await prf())).code, 0);
				assert.equal((await a.run(['sync', 'chain', 'rename', 'the laptop'])).code, 0);
				assert.equal((await withPrf(a, ['sync', 'chain', 'agent', '--level', 'write', '--label', 'bot'], await prf())).code, 0);
				const grant = { store: 'dropbox', client_id: 'k', refresh_token: 'R', account_id: 'dbid:a', scope: 's' };
				assert.equal((await a.run(['sync', 'vault', 'keep'], JSON.stringify(grant))).code, 0);
				await until(() => a.page.evaluate(() => window.datum.sync.states().datum?.endpoint), Boolean);
				await a.page.evaluate((p) => window.datum.sync.accountRecord(p), await prf());
				assert.equal(pkarr.held.size, 1);
				assert.equal(pkarr.pages.size, 1);

				// b signs in: a page at https://datum.day reaches no plain-http relay, so nothing of the account answers.
				const calls = await countCalls(page);
				await account(page).getByRole('button', { name: 'Sign in with a passkey' }).click();
				await page.locator('dialog.ask input').fill('kitchen');
				await page.locator('dialog.ask').getByRole('button', { name: 'join' }).click();
				const listed = page.locator(`${WIDGET} [data-listed] li`);
				await until(() => listed.allInnerTexts(), (t) => t.join('|') === 'the laptop|bot (agent)', 90000);
				assert.deepEqual(await calls(), { get: 1, create: 0 });
				await page.locator(`${WIDGET} [data-pending="waiting"]`).waitFor();
				const vault = page.locator(`${WIDGET} .listed-vault[data-vault="dropbox"]`);
				await vault.getByRole('button', { name: 'OAuth Login' }).waitFor();

				// Its own grant kept, as Dropbox's Allow returns it: the vault is this device's, and no login is offered.
				assert.equal((await b.run(['sync', 'vault', 'keep'], JSON.stringify({ ...grant, refresh_token: 'B' }))).code, 0);
				await b.goto('/sync');
				await page.locator(`${WIDGET} .actions.vault[data-store="dropbox"]`).waitFor();
				// The list is drawn from `sync status`, read apart from the vault's row: waited for, not counted at once.
				await until(() => listed.allInnerTexts(), (t) => t.join('|') === 'the laptop|bot (agent)');
				assert.equal(await vault.count(), 0);
			}, opts);
		}, { ...AT_DATUM_DAY, ...opts });
	});

	test('signed in, `new database` with its switch off is local and listed nowhere; «make one your account’s» in the logo’s menu takes one in a chain with no admin, as «Use login key as admin» does, and publishes it (da-wfa65)', async () => {
		const pkarr = pkarrRelay();
		await withWallClock(async (app) => {
			const { page } = app;
			const passkey = await authenticator(page, { hasPrf: true });
			await app.goto('/sync');
			// An open chain, started signed out: shared, and no one's.
			assert.equal((await app.run(['sync', 'new-invite'])).code, 0);
			await newPasskey(page);
			await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
			const key = await page.locator(`${WIDGET} .signed-in`).getAttribute('title');
			await openDbs(page);
			await until(() => kinds(page), (k) => k.datum === 'shared');

			await page.locator(`${DBS} button`, { hasText: 'new database' }).click();
			const dialog = page.locator('dialog.ask');
			await dialog.getByRole('switch').click();
			assert.match(await dialog.locator('label.switch').innerText(), /local: only on this device/);
			await dialog.locator('input:not([role="switch"])').fill('mine');
			const before = await asked(passkey);
			await dialog.getByRole('button', { name: 'open it' }).click();
			await page.waitForURL(/[?&]db=mine\b/);
			await upAgain(page);
			assert.equal(await asked(passkey), before, 'a local database asked the passkey');
			assert.equal(JSON.parse((await app.run(['--db', 'mine', 'sync', 'chain', 'list', '--json'])).stdout).chain, null);
			assert.equal(pkarr.held.size, 0);
			await openDbs(page);
			await until(() => kinds(page), (k) => k.mine === 'local' && k.datum === 'shared');

			// The open chain made the account's from the menu, one passkey tap; the relay refusing the first publish,
			// «try again» adds no admin twice and publishes.
			// The record's first PUT, its TXT `_datum`: a page of devices put before it is best effort (da_buol0ko5).
			let refused = 0;
			const isRecord = (r) => r.method() === 'PUT' && r.postDataBuffer()?.subarray(85, 91).toString() === '_datum';
			await page.context().route('https://pkarr.test/pkarr/*', (route) =>
				isRecord(route.request()) && !refused++ ? route.fulfill({ status: 500, headers: { 'access-control-allow-origin': '*' } }) : route.fallback()
			);
			await page.locator(`${DBS} button`, { hasText: 'make one your account’s' }).click();
			const takes = page.locator('[role="menu"][aria-label="make one your account’s"]');
			// Taking a shared one locks it for the devices in it, and the choice says so.
			assert.deepEqual(await takes.locator('button').allInnerTexts(), ['datum (shared: locks it for its members)', 'mine']);
			await takes.locator('button', { hasText: 'datum' }).click();
			const failed = page.locator('dialog.confirm');
			await failed.waitFor();
			assert.match(await failed.innerText(), /datum is not your account’s: the account record could not be published \(500\)/);
			const datum = async () => JSON.parse((await app.run(['--db', 'datum', 'sync', 'chain', 'list', '--json'])).stdout).admins.map((a) => a.key);
			const admins = await datum();
			assert.equal(admins[0], key);
			await failed.getByRole('button', { name: 'try again' }).click();
			await until(() => pkarr.held.size, (n) => n === 1);
			assert.deepEqual(await datum(), admins);
			assert.equal(await asked(passkey), before + 2);
			await openDbs(page);
			await until(() => kinds(page), (k) => k.datum === 'your account’s' && k.mine === 'local');
			assert.equal(await page.locator('dialog.confirm').count(), 0);
		}, { ...AT_DATUM_DAY, prepare: pkarr.prepare });
	});

	test('signed in, a load opens no other database: the logo’s menu reads whose each is as it opens, behind every typed command (da-14x46)', async () => {
		// Each `sync chain list` the worker is sent, heard in the page: what it names and whether it is pane work.
		const READS = `
			const channel = new BroadcastChannel('datum-test-chain-reads');
			self.addEventListener('message', (e) => {
				const argv = e.data?.argv;
				if (e.isTrusted && argv?.includes('chain') && argv.includes('list')) channel.postMessage({ argv, pane: !!e.data.pane });
			});
		`;
		const reads = (page) => page.evaluate(() => window.__chainReads);
		await withWallClock(async (app) => {
			const { page } = app;
			assert.equal((await app.run(['--db', 'other', 'occur', 'tea'])).code, 0);
			assert.equal((await app.run(['--db', 'other', 'sync', 'new-invite'])).code, 0);
			assert.equal(await signIn(app, PRF), KEY);
			await app.reload();
			await app.idle();
			// Read at load, each would open its database first, and one due a refold held the bar for it (da-exk7i). The
			// page's own is its sync leader's to read.
			const named = (r) => r.argv[r.argv.indexOf('--db') + 1];
			const loaded = await reads(page);
			assert.deepEqual(loaded.filter((r) => named(r) === 'other'), []);

			await openDbs(page);
			await until(() => kinds(page), (k) => k.datum === 'local' && k.other === 'shared');
			const asked = (await reads(page)).slice(loaded.length).filter((r) => r.pane);
			assert.deepEqual(asked.map(named).sort(), ['datum', 'other']);
			assert.ok((await reads(page)).filter((r) => named(r) === 'other').every((r) => r.pane));
		}, {
			...AT_DATUM_DAY,
			prepare: async (context) => {
				await inWorker(READS)(context);
				await context.addInitScript(() => {
					window.__chainReads = [];
					window.__chainChannel = new BroadcastChannel('datum-test-chain-reads');
					window.__chainChannel.onmessage = (e) => window.__chainReads.push(e.data);
				});
			}
		});
	});

	test('signed in, a database whose chain list does not answer says «couldn’t read» and what it said, is not offered to make the account’s, and is read again at the next open (da-5k0kz)', async () => {
		/** `<name>.db` in OPFS: random bytes, or gone; under the files' lock, as damaged.test does. */
		const file = (page, name, garble) =>
			page.evaluate(
				([name, garble]) =>
					navigator.locks.request('datum-cli-files', async () => {
						const files = await (await navigator.storage.getDirectory()).getDirectoryHandle('datum-cli');
						if (!garble) return files.removeEntry(`${name}.db`);
						const writable = await (await files.getFileHandle(`${name}.db`, { create: true })).createWritable();
						await writable.write(crypto.getRandomValues(new Uint8Array(4000)));
						await writable.close();
					}),
				[name, garble]
			);
		await withWallClock(async (app) => {
			const { page } = app;
			assert.equal((await app.run(['--db', 'other', 'occur', 'tea'])).code, 0);
			assert.equal(await signIn(app, PRF), KEY);
			await file(page, 'broken', true);

			await openDbs(page);
			// The control: a local database still says so.
			await until(() => kinds(page), (k) => k.broken === 'couldn’t read' && k.other === 'local');
			assert.match(await page.locator(`${DBS} .note`).innerText(), /not a database|malformed/);
			await page.locator(`${DBS} button`, { hasText: 'make one your account’s' }).click();
			const takes = page.locator('[role="menu"][aria-label="make one your account’s"]');
			assert.deepEqual((await takes.locator('button').allInnerTexts()).sort(), ['datum', 'other']);

			// Readable again, the next open reads it again.
			await page.keyboard.press('Escape');
			await page.keyboard.press('Escape');
			await file(page, 'broken', false);
			assert.equal((await app.run(['--db', 'broken', 'occur', 'tea'])).code, 0);
			await openDbs(page);
			await until(() => kinds(page), (k) => k.broken === 'local');
			assert.equal(await page.locator(`${DBS} .note`).count(), 0);
		}, AT_DATUM_DAY);
	});

	test('a passkey that gives no PRF is said plainly, and the tab stays signed out', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			await authenticator(page);
			await app.goto('/sync');
			await newPasskey(page);
			const failure = page.locator(`${WIDGET} .failure`);
			await failure.waitFor();
			assert.match(await failure.innerText(), /PRF/);
			assert.match(await failure.innerText(), /invite/);
			assert.equal(await page.locator(`${WIDGET} .account[data-signed="out"]`).count(), 1);
		}, AT_DATUM_DAY);
	});

	test('a new passkey whose sign-in the browser refuses after its create, as Safari does, offers a tap of its own, which asks the passkey again and signs in; the browser’s text is not shown (da-9xx29)', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			await authenticator(page, { hasPrf: true });
			await app.goto('/sync');
			await refuseGetAfterCreate(page);
			const calls = await countCalls(page);
			await newPasskey(page);
			const again = account(page).getByRole('button', { name: 'Sign in with it' });
			await again.waitFor();
			assert.equal(await account(page).getByRole('status').count(), 1);
			assert.equal(await page.locator(`${WIDGET} .failure`).count(), 0);
			assert.deepEqual(await calls(), { get: 1, create: 1 });
			await again.click();
			await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
			// The create's passkey signs in: no second one made.
			assert.deepEqual(await calls(), { get: 2, create: 1 });
			assert.doesNotMatch(await page.locator(WIDGET).innerText(), /not allowed by the user agent/);
		}, { ...AT_DATUM_DAY, prepare: pkarrRelay().prepare });
	});

	test('a passkey the browser refuses, signing in or making one, is said in words; the browser’s own text goes to the console alone (da-9xx29)', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			await authenticator(page, { hasPrf: true });
			await app.goto('/sync');
			const logged = [];
			page.on('console', (m) => logged.push(m.text()));
			await page.evaluate((raw) => {
				const no = () => Promise.reject(new DOMException(raw, 'NotAllowedError'));
				Object.assign(navigator.credentials, { get: no, create: no });
			}, WEBKIT_REFUSAL);
			const failure = page.locator(`${WIDGET} .failure`);
			await page.locator(`${WIDGET} section.grid`).waitFor();
			await account(page).getByRole('button', { name: 'Sign in with a passkey' }).click();
			await failure.waitFor();
			const signing = await failure.innerText();
			await newPasskey(page);
			await failure.waitFor();
			for (const said of [signing, await failure.innerText()]) {
				assert.ok(said.trim());
				assert.doesNotMatch(said, /not allowed by the user agent/);
			}
			assert.doesNotMatch(await page.locator(WIDGET).innerText(), /not allowed by the user agent/);
			assert.equal(logged.filter((l) => l.includes(WEBKIT_REFUSAL)).length, 2);
			assert.equal(await page.locator(`${WIDGET} .account[data-signed="out"]`).count(), 1);
		}, AT_DATUM_DAY);
	});

	test('Settings signs in with the welcome’s sign-in: «Sign in with a passkey» while signed out, asking the passkey once, then «Signed in», which opens Sync signed in to the same account; the relay listing no chain of it, Settings says so as the welcome does, and listing one held here, Settings and the Sync widget say so (da-bdoxu, da-g98tf, da-0u543)', async () => {
		const pkarr = pkarrRelay();
		await withWallClock(async (app) => {
			const { page } = app;
			// The gear's doors are the settings widget's (da_ny50xf4t).
			const settings = page.locator('section.pane[data-title="settings"]');
			const door = (name) => settings.getByRole('button', { name, exact: true });
			// The account's passkey, made in Sync, then signed out of.
			await authenticator(page, { hasPrf: true });
			await page.evaluate(() => window.datum.shell.openPlace('sync'));
			await newPasskey(page);
			await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
			const key = await page.locator(`${WIDGET} .signed-in`).getAttribute('title');
			await forget(page);
			await page.evaluate(() => window.datum.shell.open('welcome'));
			const calls = await countCalls(page);
			await settingsDoor(page);
			assert.equal(await door('Signed in').count(), 0);
			await door('Sign in with a passkey').click();
			await until(() => page.evaluate(() => localStorage.getItem('datum.account')), Boolean);
			assert.deepEqual(await calls(), { get: 1, create: 0 });
			// The relay listed no chain of the account's: Settings says so, as the welcome does (da-g98tf).
			const said = await settings.locator('.doors .failure').innerText();
			assert.ok(said.includes('Use login key as admin') && said.includes('Renew with passkey'), said);
			// Signed in, the door says so and offers no sign-in.
			await door('Signed in').waitFor();
			assert.equal(await door('Sign in with a passkey').count(), 0);
			await door('Signed in').click();
			await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
			assert.equal(await page.locator(`${WIDGET} .signed-in`).getAttribute('title'), key);

			// A chain of the account's here, listed on the relay: signing in again says what it listed, Settings
			// and the Sync widget alike, and no error (da-0u543).
			assert.equal((await act(app, ['sync', 'new-invite'])).code, 0);
			await settled(app);
			assert.equal(pkarr.held.size, 1);
			const here = 'Your account lists 1 chain: datum is already here.';
			await forget(page);
			await page.evaluate(() => window.datum.shell.open('welcome'));
			await settingsDoor(page, 'Sign in with a passkey');
			await until(() => settings.locator('.doors [role="status"]').innerText().catch(() => ''), (t) => t === here);
			assert.equal(await settings.locator('.doors .failure').count(), 0);
			await page.evaluate(() => window.datum.shell.openPlace('sync'));
			await forget(page);
			await account(page).getByRole('button', { name: 'Sign in with a passkey' }).click();
			await until(() => page.locator(`${WIDGET} .sign-said`).innerText().catch(() => ''), (t) => t === here);
			assert.equal(await page.locator(`${WIDGET} .failure`).count(), 0);
		}, { ...AT_DATUM_DAY, home: null, prepare: pkarr.prepare });
	});

	test('a second device signed in to the same account joins its chain with no invite, and syncs once the first is online', async () => {
		// Served as itself: a page at https://datum.day reaches no plain-http relay.
		const opts = { prepare: relayed(relay) };
		await withWallClock(
			(a) =>
				withWallClock(async (b) => {
					assert.equal(await signIn(a, PRF), KEY);
					assert.equal((await a.run(['occur', 'tea'])).code, 0);
					// The first invite starts the chain; b never sees it.
					assert.equal((await withPrf(a, ['sync', 'new-invite'])).code, 0);
					const { chain } = await chainOf(a);
					const endpoint = await until(() => a.page.evaluate(() => window.datum.sync.states().datum?.endpoint), Boolean);
					// Part 2's account record says where its members are; here, the test does.
					const member = JSON.stringify({ id: endpoint, addrs: [{ Relay: relay.url }] });

					// The first device paused: it is reached and refuses, and the join is kept.
					assert.equal((await a.run(['sync', 'pause'])).code, 0);
					assert.equal(await signIn(b, PRF), KEY);
					const kept = await b.page.evaluate(([c, m, p]) => window.datum.sync.accountJoin('datum', c, [m], p), [chain, member, PRF]);
					assert.equal(kept.pending, true, JSON.stringify(kept));
					assert.match(kept.said ?? '', /paused/, JSON.stringify(kept));
					assert.equal((await chainOf(b)).chain, null);

					// Online again, b's leader redeems it at its next pull: admitted, synced.
					assert.equal((await a.run(['sync', 'resume'])).code, 0);
					await until(() => countOf(b, 'tea'), (n) => n === 1, 75000);
					const joined = await chainOf(b);
					assert.equal(joined.chain, chain);
					assert.ok(!joined.pending_join, JSON.stringify(joined));
					assert.equal((await chainOf(a)).members.length, 2);
					await until(async () => (await verifyOf(a)) === (await verifyOf(b)), Boolean, 30000);
				}, opts),
			opts
		);
	});

	test('a join whose every address names no relay says so in the sync log and in `sync`; one whose first member is offline joins through the next, by the relay (da_darmwrph)', async () => {
		const native = await nativeCopy(relay);
		try {
			assert.equal((await native.run(['occur', 'tea', '-y', '-t', '10:00'])).code, 0);
			const made = await native.run(['sync', 'new-invite'], undefined, { DATUM_ACCOUNT: PRF });
			assert.equal(made.code, 0, made.stderr);
			const { chain } = JSON.parse((await native.run(['sync', 'chain', 'list', '--json'])).stdout);
			const online = JSON.parse((await native.run(['sync', 'status', '--json'])).stdout).this.endpoint;
			// A copy that never runs: a member's id, answered by no one.
			const other = await nativeCopy(relay);
			assert.equal((await other.run(['occur', 'tea', '-y', '-t', '10:00'])).code, 0);
			const offline = await other.run(['sync', 'status', '--json']).then((r) => JSON.parse(r.stdout).this.endpoint);
			await other.close();
			native.spawn(['sync', 'run']);
			await withWallClock(
				async (app) => {
					assert.equal(await signIn(app, PRF), KEY);
					const join = (members) =>
						app.page.evaluate(([c, m, p]) => window.datum.sync.accountJoin('datum', c, m, p), [chain, members.map((m) => JSON.stringify(m)), PRF]);
					const logged = () => app.page.evaluate(() => window.datum.sync.states().datum.log.map((l) => l.text).filter((t) => t.startsWith('could not join')));

					assert.equal((await join([{ id: online, addrs: [] }])).pending, true);
					const [bare] = await until(logged, (l) => l.length);
					assert.ok(bare.includes(online.slice(0, 10)) && bare.includes('no relay'), bare);
					await app.submit('sync');
					assert.match((await app.stdouts()).at(-1), /Last try: .*no relay/s);

					const at = [{ Relay: relay.url }];
					const report = await join([{ id: offline, addrs: at }, { id: online, addrs: at }]);
					assert.ok(!report.pending, JSON.stringify(report));
					assert.equal(await countOf(app, 'tea'), 1);
					const last = (await logged()).at(-1);
					assert.ok(last.includes(offline.slice(0, 10)) && last.includes(relay.url), last);
				},
				{ prepare: relayed(relay) }
			);
		} finally {
			await native.close();
		}
	});

	test('signing in to a chain whose member holds a long history: the members and this copy’s admission are held before any data applies, the widget says it waits to be admitted, and a rename then is its name once admitted (da_baqj2fba)', async () => {
		const N = 900;
		const native = await nativeCopy(relay);
		try {
			const restored = await native.run(['db', 'restore', '-', '--yes'], backup(N));
			assert.equal(restored.code, 0, restored.stderr);
			// The native copy signed in: the chain it starts is the account's, which a sign-in joins.
			const made = await native.run(['sync', 'new-invite'], undefined, { DATUM_ACCOUNT: PRF });
			assert.equal(made.code, 0, made.stderr);
			const { chain } = JSON.parse((await native.run(['sync', 'chain', 'list', '--json'])).stdout);
			const inviter = JSON.parse((await native.run(['sync', 'status', '--json'])).stdout).this.endpoint;
			native.spawn(['sync', 'run']);
			const member = JSON.stringify({ id: inviter, addrs: [{ Relay: relay.url }] });
			await withWallClock(
				async (app) => {
					const { page } = app;
					await app.goto('/sync');
					assert.equal(await signIn(app, PRF), KEY);
					// No data round ends: every apply waits on the lever.
					await page.evaluate(() => localStorage.setItem('datum.syncGateApplyAfter', '0'));
					const joining = page.evaluate(([c, m, p]) => window.datum.sync.accountJoin('datum', c, [m], p), [chain, member, PRF]);
					const status = async () => {
						const r = await app.run(['sync', 'status', '--json']);
						return r.code === 0 ? JSON.parse(r.stdout) : null;
					};
					const held = await until(status, (s) => s?.this?.admitting === true && s.members.some((m) => m.endpoint === inviter), 60_000);
					assert.equal(held.chain, chain);
					assert.equal(await countOf(app, 'tea'), 0, 'an entry applied before the members were held');
					await page.locator(`${WIDGET} [data-pending="admitting"]`).waitFor();
					const renamed = await app.run(['sync', 'chain', 'rename', 'Firefox phone pwa']);
					assert.equal(renamed.code, 0, renamed.stderr);

					await page.evaluate(() => localStorage.removeItem('datum.syncGateApplyAfter'));
					const report = await joining;
					assert.ok(!report.pending, JSON.stringify(report));
					assert.equal(await countOf(app, 'tea'), N / 3);
					const admitted = await until(status, (s) => s?.this?.admitting === false);
					assert.equal(admitted.this.label, 'Firefox phone pwa');
					await page.locator(`${WIDGET} [data-pending="admitting"]`).waitFor({ state: 'detached' });
					// The name reaches the member that admitted it.
					const label = async () => JSON.parse((await native.run(['sync', 'chain', 'list', '--json'])).stdout).members.find((m) => m.endpoint === admitted.this.endpoint)?.label;
					await until(label, (l) => l === 'Firefox phone pwa', 60_000);
				},
				{ prepare: relayed(relay) }
			);
		} finally {
			await native.close();
		}
	});

	test('the account record: a device signed in publishes its chains, a second of the account reads it and joins each with no invite, and another account reads nothing of it', async () => {
		const pkarr = pkarrRelay();
		const opts = {
			prepare: async (context) => {
				await relayed(relay)(context);
				await pkarr.prepare(context);
			}
		};
		const record = (app, prf = PRF) => app.page.evaluate((p) => window.datum.sync.accountRecord(p), prf);
		await withWallClock(
			(a) =>
				withWallClock(async (b) => {
					assert.equal(await signIn(a, PRF), KEY);
					// Signed in with no chain of the account's, a device publishes nothing, and the relay holds none (da-hapmy).
					assert.deepEqual(await record(a), { held: false, listed: [], joined: [] });
					assert.equal(pkarr.held.size, 0);
					assert.equal((await a.run(['occur', 'tea'])).code, 0);
					assert.equal((await withPrf(a, ['sync', 'new-invite'])).code, 0);
					const { chain } = await chainOf(a);
					await until(() => a.page.evaluate(() => window.datum.sync.states().datum?.endpoint), Boolean);
					// What it found, not what it published: the relay held none (da-hapmy).
					assert.equal((await record(a)).held, false);
					assert.equal(pkarr.held.size, 1);
					const [body] = pkarr.held.values();

					// Another account's secret opens nothing of it, and finds no record of its own.
					await signIn(b, '08'.repeat(32));
					const other = await b.run(['sync', 'account', '--read', body.toString('hex')]);
					assert.notEqual(other.code, 0);
					assert.match(other.stderr, /not this account's record/);
					assert.equal((await record(b, '08'.repeat(32))).held, false);
					assert.equal((await chainOf(b)).chain, null);

					// The same account's: it joins a's chain, which never invited it. a paused, the join is kept and
					// said as waiting (da-0u543); a resumed, b's leader redeems it, and it syncs.
					assert.equal(await signIn(b, PRF), KEY);
					assert.equal((await a.run(['sync', 'pause'])).code, 0);
					const found = await record(b);
					assert.deepEqual(found.listed.map(({ chain, db, here }) => ({ chain, db, here })), [{ chain, db: 'datum', here: null }]);
					assert.equal(found.joined[0].report?.pending, true, JSON.stringify(found));
					assert.equal((await a.run(['sync', 'resume'])).code, 0);
					await until(() => countOf(b, 'tea'), (n) => n === 1, 75000);
					assert.equal((await chainOf(b)).chain, chain);
					await until(async () => (await verifyOf(a)) === (await verifyOf(b)), Boolean, 30000);
					// In the chain now, b publishes it too, finding it here, and a reads nothing new to join.
					assert.deepEqual((await record(b)).listed.map(({ chain, db, here }) => ({ chain, db, here })), [{ chain, db: 'datum', here: 'datum' }]);
					const [again] = pkarr.held.values();
					assert.notDeepEqual(again, body);
					const read = JSON.parse((await a.run(['sync', 'account', '--read', again.toString('hex')])).stdout);
					assert.deepEqual(read.joins, []);
				}, opts),
			opts
		);
	});
});
