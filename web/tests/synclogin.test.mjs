// `datum sync login` (da-mzqs4): the native CLI prints a datum.day link and
// waits on its device key; the page, signed in to the account, seals the
// account to that key with the link's nonce and sends it over the relay. The
// CLI keeps it, reads the account record and joins the account's chain.
//
// The page signs in with the known PRF output, as syncaccount.test's relay
// tests do: a page served as https://datum.day, a passkey's relying party,
// reaches the loopback relay only with Local Network Access granted, which the
// one test with a passkey does. So no passkey is asked elsewhere: what the page
// does once it has asked one, it is handed (da-k04lr), the chain made and
// the CLI sealed to with the PRF output in hand. Every copy here is real,
// the relay iroh's.

import test, { after, before, describe } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync } from 'node:fs';
import { join } from 'node:path';
import { startApp, stopApp } from './support/app.mjs';
import { countOf, nativeCopy, relayed, startRelay, verifyOf, withWallClock } from './support/sync.mjs';
import { AT_DATUM_DAY, WIDGET, authenticator } from './support/syncactions.mjs';
import { pkarrRelay } from './support/pkarr.mjs';
import { until } from './support/until.mjs';

/** The PRF output whose account key `chain.rs`'s derivation test names. */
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

const signIn = (app) => app.page.evaluate((s) => window.datum.sync.signIn(undefined, s), PRF);
/** What sending `link`'s login says, the passkey's PRF output in hand: `sent`, or the refusal. */
const send = (app, link) => app.page.evaluate(([l, p]) => window.datum.sync.login(l, p).then(() => 'sent', (e) => e.message), [link, PRF]);

/** `code`, a login link's fragment, with another nonce. */
function renonced(code) {
	const alphabet = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';
	let bits = '';
	for (const c of code.toUpperCase()) bits += alphabet.indexOf(c).toString(2).padStart(5, '0');
	const login = JSON.parse(Buffer.from(bits.match(/.{8}/g).map((b) => parseInt(b, 2))).toString());
	login.nonce = 'not-this-login';
	bits = [...Buffer.from(JSON.stringify(login))].map((b) => b.toString(2).padStart(8, '0')).join('');
	return (bits.match(/.{1,5}/g) ?? []).map((b) => alphabet[parseInt(b.padEnd(5, '0'), 2)]).join('');
}

describe('datum sync login', () => {
	test('a page signed in sends the account to the waiting CLI, which keeps it, joins the account’s chain as its --label (da-ec397) and syncs; another nonce is refused; logout forgets it', async () => {
		const pkarr = pkarrRelay();
		const door = await pkarr.serve();
		const native = await nativeCopy(relay);
		const opts = {
			prepare: async (context) => {
				await relayed(relay)(context);
				await pkarr.prepare(context);
			}
		};
		try {
			await withWallClock(async (app) => {
				const { page } = app;
				// The account's chain, made on the page and published in its record.
				assert.equal(await signIn(app), KEY);
				assert.equal((await app.run(['occur', 'tea'])).code, 0);
				const made = await page.evaluate((p) => window.datum.runQuiet(['sync', 'new-invite'], undefined, undefined, undefined, undefined, [`DATUM_ACCOUNT=${p}`]), PRF);
				assert.equal(made.code, 0, made.stderr);
				await until(() => page.evaluate(() => window.datum.sync.states().datum?.endpoint), Boolean);
				await page.evaluate((p) => window.datum.sync.accountRecord(p), PRF);
				assert.equal(pkarr.held.size, 1);

				const login = native.spawn(['sync', 'login', '--label', 'desk'], { DATUM_SYNC_PKARR: door });
				const [, code] = await until(() => /https:\/\/datum\.day\/sync\/login#([A-Za-z2-7]+)/.exec(login.stdout), Boolean, 30000);

				// A link with another nonce reaches the CLI and is refused, and the CLI waits on.
				assert.match(await send(app, `https://datum.day/sync/login#${renonced(code)}`), /refused the sign-in: for another login/);
				assert.equal(login.child.exitCode, null);
				assert.equal(existsSync(join(native.home, 'account')), false);

				// The link opened: the Sync widget asks, and once asked, signs the CLI in.
				await app.goto(`/sync/login#${code}`);
				assert.equal(await signIn(app), KEY);
				const card = page.locator(`${WIDGET} .card.login`);
				// It says when to go on, and when not: the link is the account to whoever made it.
				const words = await card.locator('.only').innerText();
				assert.match(words, /Only if you ran datum sync login yourself, just now/);
				assert.match(words, /If someone sent you this link, close it\./);
				// The code it shows is the one the CLI printed.
				// Both sides say 64 bits of it, grouped (da-ntp5c): a side gone back to fewer fails.
				const grouped = /^[0-9a-f]{4}( [0-9a-f]{4}){3}$/;
				const [, shown] = /The page shows the code ([0-9a-f ]+):/.exec(login.stdout);
				assert.match(shown, grouped);
				assert.match(await card.locator('.code').innerText(), grouped);
				assert.equal(await card.locator('.code').innerText(), shown);
				// Its button asks the passkey, which this page has none of: sent as it sends once asked.
				await card.getByRole('button', { name: 'Sign in the CLI' }).waitFor();
				assert.equal(await send(app, `https://datum.day/sync/login#${code}`), 'sent');
				const exit = await new Promise((resolve) => (login.child.exitCode === null ? login.child.on('exit', resolve) : resolve(login.child.exitCode)));
				assert.equal(exit, 0, login.stderr);
				assert.match(login.stdout, new RegExp(`signed in to account ${KEY}`));
				assert.match(login.stdout, /joined «datum»/);

				// Signed in, the CLI holds the chain's entry and agrees with the page.
				assert.equal(await native.count('tea'), 1);
				await until(async () => (await native.verify()) === (await verifyOf(app)), Boolean, 30000);
				const status = JSON.parse((await native.run(['sync', 'status', '--json'])).stdout);
				assert.equal(status.this.account, KEY);
				assert.equal(status.this.label, 'desk');
				assert.equal(existsSync(join(native.home, 'account')), true);
				assert.equal(status.chain, JSON.parse((await app.run(['sync', 'chain', 'list', '--json'])).stdout).chain);

				// Logged out, it is signed in to nothing.
				assert.match((await native.run(['sync', 'logout'])).stdout, /signed out/);
				assert.equal(JSON.parse((await native.run(['sync', 'status', '--json'])).stdout).this.account, null);
				assert.notEqual((await native.run(['sync', 'account'])).code, 0);
				assert.equal(await countOf(app, 'tea'), 1);
			}, opts);
		} finally {
			await native.close();
			await pkarr.stop();
		}
	});

	/**
	 * The account's chain made on a native copy that then goes offline, its record and pages put on the pkarr
	 * relay `door` as datum.day publishes them: its chain id.
	 */
	async function offlineChain(door, prf) {
		const owner = await nativeCopy(relay);
		try {
			const signed = { DATUM_ACCOUNT: prf };
			assert.equal((await owner.run(['sync', 'new-invite'], '', signed)).code, 0);
			const made = JSON.parse((await owner.run(['sync', 'account', '--record'], '', signed)).stdout);
			for (const { name, body } of [made, ...made.pages]) {
				const put = await fetch(`${door}/${name}`, { method: 'PUT', body: Buffer.from(body, 'hex') });
				assert.equal(put.status, 200);
			}
			return JSON.parse((await owner.run(['sync', 'chain', 'list', '--json'])).stdout).chain;
		} finally {
			await owner.close();
		}
	}

	test('with no device of the account online, the CLI keeps the join and the account’s list of devices, and says what it waits for (da_xn25dqg6)', async () => {
		const pkarr = pkarrRelay();
		const door = await pkarr.serve();
		const native = await nativeCopy(relay);
		try {
			const chain = await offlineChain(door, PRF);
			await withWallClock(async (app) => {
				assert.equal(await signIn(app, PRF), KEY);
				const login = native.spawn(['sync', 'login', '--label', 'desk'], { DATUM_SYNC_PKARR: door });
				const [, code] = await until(() => /https:\/\/datum\.day\/sync\/login#([A-Za-z2-7]+)/.exec(login.stdout), Boolean, 30000);
				assert.equal(await send(app, `https://datum.day/sync/login#${code}`), 'sent');
				const exit = await new Promise((resolve) => (login.child.exitCode === null ? login.child.on('exit', resolve) : resolve(login.child.exitCode)));
				assert.equal(exit, 0, login.stderr);
				assert.match(login.stderr, /joins once a device of your account comes online/);
				assert.doesNotMatch(login.stderr, /`datum sync login` again/);
				const join = JSON.parse((await native.run(['sync', 'status', '--json'])).stdout).pending_join;
				assert.equal(join?.chain, chain, JSON.stringify(join));
				assert.equal(join.devices?.length, 1, JSON.stringify(join));
			}, { prepare: relayed(relay) });
		} finally {
			await native.close();
			await pkarr.stop();
		}
	});

	test('the login page on a tab not signed in signs it in with a passkey and joins the account’s chains, as a sign-in does (da_xn25dqg6)', async () => {
		const pkarr = pkarrRelay();
		const door = await pkarr.serve();
		const native = await nativeCopy(relay);
		const opts = {
			...AT_DATUM_DAY,
			prepare: async (context) => {
				// datum.day is a public origin: Chromium's Local Network Access asks before it reaches the loopback relay.
				await context.grantPermissions(['local-network-access'], { origin: AT_DATUM_DAY.origin });
				await relayed(relay)(context);
				await pkarr.prepare(context);
			}
		};
		try {
			await withWallClock(async (app) => {
				const { page } = app;
				await authenticator(page, { hasPrf: true });
				await app.goto('/sync');
				// The passkey's PRF output, read as the page asks it, then the tab signed out.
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
				const account = page.locator(`${WIDGET} .account`);
				await page.locator(`${WIDGET} section.grid`).waitFor();
				await account.getByRole('button', { name: 'Create an account' }).click();
				await page.locator('dialog.ask input').fill('my phone');
				await page.locator('dialog.ask').getByRole('button', { name: 'make' }).click();
				await page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();
				const prf = await until(() => page.evaluate(() => sessionStorage.getItem('test.prf')), Boolean);
				await page.evaluate(() => {
					localStorage.removeItem('datum.account');
					window.dispatchEvent(new StorageEvent('storage', { key: 'datum.account' }));
				});
				const chain = await offlineChain(door, prf);

				const login = native.spawn(['sync', 'login', '--label', 'desk'], { DATUM_SYNC_PKARR: door });
				const [, code] = await until(() => /https:\/\/datum\.day\/sync\/login#([A-Za-z2-7]+)/.exec(login.stdout), Boolean, 30000);
				await app.goto(`/sync/login#${code}`);
				await page.locator(`${WIDGET} .card.login`).getByRole('button', { name: 'Sign in with a passkey' }).click();
				const join = page.locator('dialog.ask').getByRole('button', { name: 'join' });
				const failure = page.locator(`${WIDGET} .failure`);
				await join.or(failure).first().waitFor({ timeout: 60000 });
				assert.equal(await failure.count(), 0, await failure.first().innerText().catch(() => ''));
				await join.click();
				const said = await page.locator(`${WIDGET} .card.login .done`).innerText({ timeout: 60000 });
				assert.match(said, /joined datum/);
				const status = JSON.parse((await app.run(['sync', 'status', '--json'])).stdout);
				assert.equal(status.chain ?? status.pending_join?.chain, chain, JSON.stringify(status));
				const exit = await new Promise((resolve) => (login.child.exitCode === null ? login.child.on('exit', resolve) : resolve(login.child.exitCode)));
				assert.equal(exit, 0, login.stderr);
			}, opts);
		} finally {
			await native.close();
			await pkarr.stop();
		}
	});
});
