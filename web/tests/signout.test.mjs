// Signing out, unfolded under the Sync tab's account line (da_2k5n0l1i, da_k4l1qvkr). vividn, 2026-12-07: «if not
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
import { nativeCopy, pairWith, relayed, startRelay, statusUnread, withWallClock } from './support/sync.mjs';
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

/** Home's «Account & Sync» pressed, which opens Sync, and its «Sign out» there: what unfolds. */
async function openSheet(app) {
	await app.page.evaluate(() => window.datum.shell.open('welcome'));
	await app.page.locator('.host.welcome').getByRole('button', { name: 'Account & Sync', exact: true }).click();
	await app.page.locator(ACCOUNT).getByRole('button', { name: 'Sign out', exact: true }).click();
	// In a modal of its own (da_xjct6cm1), no longer unfolded under the account line.
	const sheet = app.page.locator(`${WIDGET} dialog[data-sign-out-sheet][open] [data-sign-out]`);
	await sheet.locator('[data-out="keep"]').waitFor();
	return sheet;
}
/** Signed out: the account line offers the sign-in again. */
const signedOut = (app, timeout) => app.page.locator(ACCOUNT).getByRole('button', { name: 'Create an account' }).waitFor({ timeout });

test('signed out, Home’s Account & Sync opens Sync, which offers to create an account and to sign in, and no way out', async () => {
	await withApp(async (app) => {
		await app.page.evaluate(() => window.datum.shell.open('welcome'));
		await app.page.locator('.host.welcome').getByRole('button', { name: 'Account & Sync', exact: true }).click();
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

test('a database whose sync status cannot be read is named as that, never as local, and signing out leaves it as it is (da_a4w01ldx)', async () => {
	await withApp(async (app) => {
		await cli(app, ['occur', 'coffee']);
		for (const db of ['datum', 'work']) await cli(app, ['--db', db, 'sync', 'new-invite', '--expires', '1d']);
		await cli(app, ['--db', 'other', 'occur', 'tea']);
		await signedInAsAdmin(app);
		const chain = await chainOf(app, 'work');
		await statusUnread(app.page, 'work');

		const sheet = await openSheet(app);
		assert.match(await sheet.locator('.unread').innerText(), /^Couldn’t read work’s sync state: .*no such luck/);
		assert.match(await sheet.locator('.local').innerText(), /other/);
		assert.doesNotMatch(await sheet.locator('.local').innerText(), /work/);
		// Whether another device syncs the account is not known.
		assert.doesNotMatch(await sheet.innerText(), /only device/);
		await sheet.locator('[data-out="keep"]').click();
		await signedOut(app, 30_000);
		assert.equal(await chainOf(app), null);
		assert.equal(await chainOf(app, 'work'), chain);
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

/** The databases with a day's picture kept (#lib/heldDays.ts), after `put`'s rows, one for each it names, are kept too. */
const heldDbs = (page, put = []) =>
	page.evaluate(
		(put) =>
			new Promise((resolve, reject) => {
				const request = indexedDB.open('datum-held-days', 1);
				request.onupgradeneeded = () => request.result.createObjectStore('days', { keyPath: ['db', 'size', 'date'] });
				request.onerror = () => reject(request.error);
				request.onsuccess = () => {
					const tx = request.result.transaction('days', 'readwrite');
					const store = tx.objectStore('days');
					for (const db of put) store.put({ db, size: 'layer', date: '2026-01-01', svg: '<svg/>', at: 1 });
					const all = store.getAll();
					tx.oncomplete = () => (request.result.close(), resolve([...new Set(all.result.map((row) => row.db))].sort()));
				};
			}),
		put
	);

/** The bar's box, on Collect: Home hides it (da_3lfcvrct). */
async function box(page) {
	await page.evaluate(() => window.datum.shell.open('collect'));
	const input = page.locator('.prompt-bar input');
	await input.waitFor();
	return input;
}

/** Type `line` at the bar and wait until the store holds it. */
async function typed(page, line) {
	const input = await box(page);
	await input.fill(line);
	await input.press('Enter');
	await until(
		() => page.evaluate((line) => Object.entries(localStorage).some(([k, v]) => k.startsWith('datum.repl.v1') && v.includes(line)), line),
		Boolean
	);
}

/** What a sign-out keeps, being the device's and no database's: its layouts and tabs, its settings, and what it was told once. */
const KEPT = /^datum(\.layout\.|\.bar\.|\.command-pane\.|\.tour|-client-id$|-device-|-username$|-help-open$|\.accountPasskey|\.onePasskeyNotNow$|\.sync|\.pkarrRelay$|\.liftHoldMs$)/;

for (const tabs of [1, 2])
	test(`clearing with ${tabs === 1 ? 'one tab' : 'two tabs'} open leaves nothing kept of the account’s database, in any tab, and all of another’s (da_g9ye1pyb)`, async () => {
		await withApp(async (app) => {
			const { page } = app;
			await cli(app, ['sync', 'new-invite', '--expires', '1d']);
			const local = await app.newTab('?db=other');
			await typed(local.page, 'occur water');
			await local.page.evaluate(() => (window.mark = 'here'));
			await page.bringToFront();
			await typed(page, 'occur coffee');
			await typed(page, 'occur tea');
			const pages = [page];
			if (tabs === 2) {
				const second = await app.newTab('');
				await typed(second.page, 'occur milk');
				pages.push(second.page);
				await page.bringToFront();
			}
			await signedInAsAdmin(app);
			assert.deepEqual(await heldDbs(page, ['datum', 'other']), ['datum', 'other']);
			// As a visit leaves them: an icon each, a rename, an edit each not yet written and a purge's mark.
			await page.evaluate(() => {
				localStorage.setItem('datum-db-icons', JSON.stringify({ datum: 'sun', other: 'moon' }));
				localStorage.setItem('datum.db.moved', JSON.stringify([{ from: 'old', to: 'datum', at: 1 }, { from: 'was', to: 'other', at: 1 }]));
				localStorage.setItem('datum-field-basics', JSON.stringify(['datum', 'other'].map((db) => ({ db, argv: ['setup', db === 'datum' ? 'secret' : 'water'] }))));
				localStorage.setItem('datum.repl.v1.purged', '["purge:x"]');
				localStorage.setItem('datum.stale.v1', JSON.stringify({ db: 'datum', copies: { x: 'coffee' } }));
			});

			const sheet = await openSheet(app);
			await sheet.locator('[data-out="clear"]').click();
			const dialog = page.locator('dialog.confirm');
			await dialog.locator('input').fill('delete');
			const loaded = Promise.all(pages.map((p) => p.waitForEvent('load', { timeout: 60_000 })));
			await dialog.getByRole('button', { name: 'delete for good' }).click();
			await loaded;

			for (const p of pages) {
				await p.bringToFront();
				await ready(p);
			}
			assert.equal(await local.page.evaluate(() => window.mark), 'here', 'a tab on another database is not loaded again');
			const kept = await page.evaluate(() => ({ ...localStorage }));
			assert.doesNotMatch(JSON.stringify(kept), /coffee|milk|secret/);
			// What the fresh `datum` writes for itself at a load, and `other`'s own.
			const ofOther = ['datum.repl.v1:other', 'datum-db-icons', 'datum.db.moved', 'datum-field-basics'];
			const anew = ['datum.fields.v1', 'datum.stale.v1'];
			assert.deepEqual(Object.keys(kept).filter((k) => !KEPT.test(k) && !anew.includes(k)).sort(), ofOther.sort());
			assert.match(kept['datum.repl.v1:other'], /occur water/);
			assert.deepEqual(JSON.parse(kept['datum-db-icons']), { other: 'moon' });
			assert.deepEqual(JSON.parse(kept['datum.db.moved']).map((m) => m.to), ['other']);
			assert.ok((await heldDbs(page)).includes('other'));
			assert.equal(
				await page.evaluate(
					() =>
						new Promise((resolve) => {
							const request = indexedDB.open('datum-held-days', 1);
							request.onsuccess = () => {
								const row = request.result.transaction('days').objectStore('days').get(['datum', 'layer', '2026-01-01']);
								row.onsuccess = () => (request.result.close(), resolve(row.result ?? null));
							};
						})
				),
				null
			);
			for (const p of pages) {
				await p.bringToFront();
				const input = await box(p);
				await input.press('ArrowUp');
				assert.equal(await input.inputValue(), '');
			}
		}, FRESH);
	});
