// Signing out, unfolded under the Account & Sync tab's account line (da_2k5n0l1i, da_k4l1qvkr). vividn, 2026-12-07: «if not
// signed in, then it offers to make new account/sign in with passkey; if signed
// in, then it offers to: "sign out, keep data on device" … "sing out, clear
// account's data" if any data on device is not synced into the chain, a warning
// should be here». Signed out syncs nothing: either way leaves the account's
// chains, and only those databases are ever cleared.
//
// The account here is the chain's admin key file's, stored as the page keeps a
// signed-in account: which databases are the account's is read from their
// chains' admins, as a passkey's would be.

import test, { after, before } from 'node:test';
import assert from 'node:assert/strict';
import { ready, startApp, stopApp, withApp } from './support/app.mjs';
import { nativeCopy, pairWith, relayed, startRelay, withWallClock } from './support/sync.mjs';
import { DESKTOP, WIDGET, cli } from './support/syncactions.mjs';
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

const FRESH = { viewport: DESKTOP, home: null };
const ACCOUNT = `${WIDGET} .actions.account`;
const chainOf = async (app, db = 'datum') => JSON.parse(await cli(app, ['--db', db, 'sync', 'chain', 'list', '--json'])).chain;
const files = (page) =>
	page.evaluate(async () => {
		const dir = await (await navigator.storage.getDirectory()).getDirectoryHandle('datum-cli', { create: true });
		const names = [];
		for await (const name of dir.keys()) names.push(name);
		return names;
	});

/** `datum` locked by an admin key, signed in as that key: the account's. */
async function signedInAsAdmin(app) {
	await cli(app, ['sync', 'admin', 'add', '/data/admin.key']);
	const [{ key }] = JSON.parse(await cli(app, ['sync', 'chain', 'list', '--json'])).admins;
	await app.page.evaluate((k) => {
		localStorage.setItem('datum.account', JSON.stringify({ held: '{}', key: k }));
		window.dispatchEvent(new StorageEvent('storage', { key: 'datum.account' }));
	}, key);
}

/** Home's «Account» pressed, which opens Account & Sync, and its «Sign out» there: what unfolds. */
async function openSheet(app) {
	await app.page.evaluate(() => window.datum.shell.open('welcome'));
	await app.page.locator('.host.welcome').getByRole('button', { name: 'Account', exact: true }).click();
	await app.page.locator(ACCOUNT).getByRole('button', { name: 'Sign out', exact: true }).click();
	// In a modal of its own (da_xjct6cm1), no longer unfolded under the account line.
	const sheet = app.page.locator(`${WIDGET} dialog[data-sign-out-sheet][open] [data-sign-out]`);
	await sheet.locator('[data-out="keep"]').waitFor();
	return sheet;
}
/** Signed out: the account line offers the sign-in again. */
const signedOut = (app, timeout) => app.page.locator(ACCOUNT).getByRole('button', { name: 'Create an account' }).waitFor({ timeout });

test('signed out, Home’s Account opens Account & Sync, which offers to create an account and to sign in, and no way out', async () => {
	await withApp(async (app) => {
		await app.page.evaluate(() => window.datum.shell.open('welcome'));
		await app.page.locator('.host.welcome').getByRole('button', { name: 'Account', exact: true }).click();
		const account = app.page.locator(ACCOUNT);
		for (const name of ['Create an account', 'Sign in with a passkey']) await account.getByRole('button', { name, exact: true }).waitFor();
		assert.equal(await app.page.locator(`${WIDGET} [data-out]`).count(), 0);
	}, FRESH);
});

test('with a member holding everything, no warning; keeping the data leaves the chain the member hears of, and keeps every entry', async () => {
	const native = await nativeCopy(relay);
	try {
		await withWallClock(
			async (app) => {
				await cli(app, ['occur', 'coffee']);
				await pairWith(app, native);
				native.spawn(['sync', 'run']);
				await signedInAsAdmin(app);
				await cli(app, ['--db', 'other', 'occur', 'tea']);
				const me = JSON.parse(await cli(app, ['sync', 'status', '--json'])).this.endpoint;
				await app.page.evaluate(() => window.datum.sync.act('datum', ['sync']));
				await until(async () => JSON.parse(await cli(app, ['sync', 'status', '--json'])).unheld, (n) => n === 0);

				const sheet = await openSheet(app);
				assert.match(await sheet.locator('.mine').innerText(), /datum/);
				assert.match(await sheet.locator('.local').innerText(), /other/);
				assert.match(await sheet.locator('.keep-words').innerText(), /leaves the account’s sync chains/);
				assert.equal(await sheet.locator('.warning').count(), 0);
				await sheet.locator('[data-out="keep"]').click();
				await signedOut(app, 60_000);

				assert.equal(await app.page.evaluate(() => localStorage.getItem('datum.account')), null);
				assert.equal(await chainOf(app), null);
				assert.match(await cli(app, ['tail']), /coffee/);
				const { members } = JSON.parse((await native.run(['sync', 'chain', 'list', '--json'])).stdout);
				assert.ok(members.find((m) => m.endpoint === me).left);
			},
			{ prepare: relayed(relay), ...FRESH, syncTimeout: 20 }
		);
	} finally {
		await native.close();
	}
});

test('clearing warns of what no member holds, says a leave that reaches nobody, and signed out anyway deletes the account’s database alone', async () => {
	await withApp(async (app) => {
		const { page } = app;
		await cli(app, ['occur', 'coffee']);
		await cli(app, ['occur', 'tea']);
		await cli(app, ['--db', 'other', 'occur', 'tea']);
		// A member never reached: `openChain`'s, in `datum`.
		const { secret } = JSON.parse(await cli(app, ['sync', 'new-invite', '--expires', '1d']));
		await cli(app, ['sync', 'handshake', 'ab'.repeat(32), '--label', 'phone', '--addr', '{}', '--invite', secret, '--chain', '']);
		await signedInAsAdmin(app);

		const sheet = await openSheet(app);
		assert.match(await sheet.locator('.warning').innerText(), /^WARNING: 2 entries are not synced and will be lost$/);
		await sheet.locator('[data-out="clear"]').click();
		const stuck = sheet.locator('.stuck');
		await stuck.waitFor({ timeout: 60_000 });
		assert.match(await stuck.innerText(), /No device of datum’s sync chain could be reached/);
		assert.match(await stuck.innerText(), /keep listing this one/);
		const loaded = page.waitForEvent('load', { timeout: 60_000 });
		await sheet.getByRole('button', { name: 'Sign out anyway' }).click();
		await loaded;
		await ready(page);

		const left = await files(page);
		assert.ok(left.some((f) => f === 'other.db'), left.join(' '));
		assert.equal(await page.evaluate(() => localStorage.getItem('datum.account')), null);
		assert.doesNotMatch(await cli(app, ['tail']), /coffee/);
	}, FRESH);
});

test('the only device: its own words, and clearing asks a second time before deleting for good', async () => {
	await withApp(async (app) => {
		await cli(app, ['occur', 'coffee']);
		await cli(app, ['sync', 'new-invite', '--expires', '1d']);
		await signedInAsAdmin(app);

		const sheet = await openSheet(app);
		assert.match(await sheet.locator('.keep-words').innerText(), /only device syncing this account: your data stays here/);
		assert.match(await sheet.locator('.clear-words').innerText(), /deletes your data for good \(1 entry\)/);
		assert.equal(await sheet.locator('.warning').count(), 0);
		await sheet.locator('[data-out="clear"]').click();
		const dialog = app.page.locator('dialog.confirm');
		await dialog.getByRole('button', { name: 'cancel' }).click();
		assert.notEqual(await chainOf(app), null, 'nothing done once cancelled');

		await sheet.locator('[data-out="keep"]').click();
		await signedOut(app, 30_000);
		assert.equal(await chainOf(app), null);
		assert.match(await cli(app, ['tail']), /coffee/);
	}, FRESH);
});
