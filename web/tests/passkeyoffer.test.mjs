// The Sync widget's offer of «one passkey for signing in and admin» (da_26qpglq0): never drawn, not for a frame,
// for a sign-in passkey that is an admin of a chain here, whatever order the chain's admins and the sign-in come in;
// drawn for one that is not. What the widget reads of the chain is held back in the page (`arrive`), so each order is the test's.

import test, { after, before, describe } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { AT_DATUM_DAY, WIDGET, authenticator } from './support/syncactions.mjs';
import { pkarrRelay } from './support/pkarr.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const PASSKEYS = 'datum.accountPasskeys';
/** An admin passkey of someone else's: P-256's base point, a key that verifies nothing here. */
const OTHER = {
	key: `es256:${Buffer.from('046b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c2964fe342e2fe1a7f9b8ee7eb4a7c0f9e162bce33576b315ececbb6406837bf51f5', 'hex').toString('base64url')}`,
	label: 'other'
};
const account = (page) => page.locator(`${WIDGET} .account`);
const offer = (page) => account(page).locator('.make-one');
const signedIn = (page) => page.locator(`${WIDGET} .account[data-signed="in"]`).waitFor();

/**
 * A tab with a chain whose admins are the account and its passkey, signed out and loaded again, the passkey's public
 * key kept here (`hint`) or not, as on a device the passkey is synced to. From here on the page notes whether the
 * offer was ever drawn (`offered`), and reads the chain's admins as `arrive` last said.
 */
async function signedOut(app, { hint = false } = {}) {
	const { page } = app;
	await authenticator(page, { hasPrf: true });
	await app.goto('/sync');
	await page.locator(`${WIDGET} section.grid`).waitFor();
	await account(page).getByRole('button', { name: 'Create an account' }).click();
	await page.locator('dialog.ask input').fill('my phone');
	await page.locator('dialog.ask').getByRole('button', { name: 'make' }).click();
	await signedIn(page);
	const made = await page.evaluate(() => window.datum.sync.act('datum', ['sync', 'new-invite']));
	assert.equal(made.code, 0, made.stderr);
	const { admins } = JSON.parse((await app.run(['sync', 'chain', 'list', '--json'])).stdout);
	const passkey = admins.find((a) => /^(es256|eddsa):/.test(a.key));
	assert.ok(passkey, JSON.stringify(admins));
	await page.evaluate(([k, hint]) => {
		localStorage.removeItem('datum.account');
		if (!hint) localStorage.removeItem(k);
	}, [PASSKEYS, hint]);
	await app.reload();
	await page.locator(`${WIDGET} .protect[data-db="datum"][data-protected="yes"]`).waitFor();
	await page.evaluate(() => {
		window.__offered = false;
		new MutationObserver(() => (window.__offered ||= !!document.querySelector('.make-one'))).observe(document.body, { subtree: true, childList: true });
		const previous = window.datum.setRunner(async (argv, ...rest) => {
			// The widget draws the admins once a `sync status` begun after it read them has answered too.
			const listed = argv.includes('status') ? window.__listed : null;
			const r = await previous(argv, ...rest);
			window.__read = listed ?? window.__read;
			if (!window.__admins || !argv.includes('chain') || !argv.includes('list') || !argv.includes('--json')) return r;
			window.__listed = window.__admins.length;
			return { ...r, stdout: JSON.stringify({ ...JSON.parse(r.stdout), admins: window.__admins }) };
		});
	});
	return { account: admins.find((a) => a !== passkey), passkey };
}

let wrote = 0;
/** The chain's admins as the widget reads them from here on, read again behind a write as a sync's are, and drawn. */
async function arrive(app, admins) {
	await app.page.evaluate((a) => ((window.__admins = a), (window.__read = window.__listed = null)), admins);
	assert.equal((await app.run(['occur', 'tea', '-y', '-t', `10:0${wrote++ % 10}`])).code, 0);
	await until(() => app.page.evaluate(() => window.__read), (n) => n === admins.length);
	await app.page.locator(`${WIDGET} .protect[data-db="datum"][data-protected="${admins.length ? 'yes' : 'no'}"]`).waitFor();
}
async function signIn(page) {
	await account(page).getByRole('button', { name: 'Sign in with a passkey' }).click();
	await signedIn(page);
}
/** The public key's proof, kept: this tab knows the passkey as the admin it is. */
const recognised = (page) => until(() => page.evaluate((k) => localStorage.getItem(k), PASSKEYS), Boolean);
/** Every check of a signature waits, from here on, for what this returns. */
async function holdChecks(page) {
	await page.evaluate(() => {
		const { subtle } = crypto;
		const verify = subtle.verify.bind(subtle);
		const go = new Promise((r) => (window.__go = r));
		window.__checks = 0;
		subtle.verify = async (...a) => (window.__checks++, await go, verify(...a));
	});
	return () => page.evaluate(() => window.__go());
}
const checks = (page, n) => until(() => page.evaluate(() => window.__checks), (c) => c >= n);
/** Never drawn since `signedOut`, nor now, a second after the last thing asked for was done. */
async function neverOffered(app) {
	await app.idle();
	await app.page.waitForTimeout(1000);
	const now = await offer(app.page).count();
	assert.deepEqual({ now, ever: await app.page.evaluate(() => window.__offered) }, { now: 0, ever: false });
}

const opts = () => ({ ...AT_DATUM_DAY, prepare: pkarrRelay().prepare });

describe('the offer of one passkey for signing in and admin', { concurrency: 3 }, () => {
	test('is never drawn for an admin passkey whose chain is here before the sign-in', () =>
		withApp(async (app) => {
			await signedOut(app);
			await signIn(app.page);
			await recognised(app.page);
			await neverOffered(app);
		}, opts()));

	test('is never drawn for an admin passkey whose chain comes after the sign-in', () =>
		withApp(async (app) => {
			const { account, passkey } = await signedOut(app);
			await arrive(app, []);
			await signIn(app.page);
			await arrive(app, [account, passkey]);
			await recognised(app.page);
			await neverOffered(app);
		}, opts()));

	test('is never drawn where the passkey’s own record comes while the admins before it are still checked', () =>
		withApp(async (app) => {
			const { account, passkey } = await signedOut(app);
			await arrive(app, []);
			await signIn(app.page);
			const go = await holdChecks(app.page);
			await arrive(app, [account, OTHER]);
			await checks(app.page, 1);
			await arrive(app, [account, OTHER, passkey]);
			await go();
			await recognised(app.page);
			await neverOffered(app);
		}, opts()));

	test('is never drawn where the passkey kept here is still being proven as the chain is read', () =>
		withApp(async (app) => {
			await signedOut(app, { hint: true });
			const go = await holdChecks(app.page);
			await signIn(app.page);
			await checks(app.page, 1);
			await go();
			await neverOffered(app);
		}, opts()));

	test('is drawn for a passkey that is no admin, whether its chain comes before the sign-in or after', () =>
		withApp(async (app) => {
			const { account } = await signedOut(app);
			await arrive(app, [account, OTHER]);
			await signIn(app.page);
			await offer(app.page).waitFor();
			await arrive(app, []);
			await offer(app.page).waitFor({ state: 'detached' });
			await arrive(app, [account]);
			await offer(app.page).waitFor();
		}, opts()));
});
