// A database whose sync state can't be read is never taken for one in no chain (da_z1eh3lgn): a typed invite and a share
// name no new chain, a join offers a new database, and an approval card says which database it could not read.

import test, { after, before } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp } from './support/app.mjs';
import { nativeCopy, pairWith, relayed, startRelay, statusUnread, withWallClock } from './support/sync.mjs';
import { AT_DATUM_DAY, DESKTOP, WIDGET, addAdmin, authenticator, cli, deviceMenu, members, openChain, runIn, share } from './support/syncactions.mjs';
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

const UNREAD = (db) => new RegExp(`Couldn’t read ${db}’s sync state: .*no such luck`);
/** `datum` in a chain of this browser's alone; the chain. */
const ownChain = async (app) => {
	await cli(app, ['sync', 'new-invite', '--expires', '1d']);
	return chainOf(app);
};
const chainOf = async (app, db = 'datum') => JSON.parse(await cli(app, ['--db', db, 'sync', 'chain', 'list', '--json']));

test('a typed invite, and a share, on an unread database say so, and rename and invite nothing', async () => {
	await withWallClock(
		async (app) => {
			const { page } = app;
			// The chain first, so its name for this device is not the one kept here.
			const before = await ownChain(app);
			await page.evaluate(() => localStorage.setItem('datum-device-name', 'desk'));
			await app.goto('/');
			assert.notEqual(before.members[0].label, 'desk');
			await statusUnread(page, 'datum');

			await app.submit('sync chain invite');
			const sheet = page.locator(`${WIDGET} dialog[data-add-device]`);
			const failure = sheet.locator('.failure');
			await failure.waitFor();
			assert.match(await failure.innerText(), UNREAD('datum'));
			assert.equal(await sheet.locator('.offer').count(), 0);

			await sheet.locator('button.close').click();
			await sheet.waitFor({ state: 'detached' });
			await share(page.locator(WIDGET));
			await failure.filter({ hasText: UNREAD('datum') }).waitFor();
			assert.equal(await sheet.locator('.offer').count(), 0);
			assert.deepEqual(await chainOf(app), before);

			// Read again, it is shared, its chain's name for this device kept.
			await page.evaluate(() => (window.__unread = false));
			await (await share(page.locator(WIDGET))).locator('.qr svg').waitFor();
			assert.equal((await chainOf(app)).members[0].label, before.members[0].label);
		},
		{ prepare: relayed(relay), viewport: DESKTOP }
	);
});

test('Sync all with an unread database among them says so, and grants none of the others first', async () => {
	const native = await nativeCopy(relay);
	try {
		await withWallClock(
			async (app) => {
				const { page } = app;
				assert.equal((await pairWith(app, native)).verified, true);
				const { device } = JSON.parse((await native.run(['sync', 'status', '--json'])).stdout).this;
				// `notes`, in no chain, comes before `work`, the unread one.
				await cli(app, ['--db', 'notes', 'occur', 'tea']);
				await cli(app, ['--db', 'work', 'sync', 'new-invite']);
				await app.goto('/sync');
				await page.locator(`${WIDGET} .grid button.fold`).click();
				const row = page.locator(`${WIDGET} .grid tr[data-device="${device}"]`);
				await row.locator('td[data-db="work"]').waitFor();
				const menu = await deviceMenu(page, await row.locator('th').innerText());
				await statusUnread(page, 'work');

				await menu.locator('[data-do="all"]').click();
				await page.locator(`${WIDGET} .failure`).filter({ hasText: UNREAD('work') }).waitFor();
				assert.equal((await chainOf(app, 'notes')).chain, null);

				// Read again, both are granted, and both said.
				await page.evaluate(() => (window.__unread = false));
				await menu.locator('[data-do="all"]').click();
				const said = page.locator(`${WIDGET} .grid .said`);
				await said.waitFor();
				assert.equal((await said.innerText()).split('\n').length, 2);
			},
			{ prepare: relayed(relay), viewport: DESKTOP }
		);
	} finally {
		await native.close();
	}
});

test('a join on an unread database says so and offers a new database, never that one', async () => {
	const native = await nativeCopy(relay);
	try {
		await withWallClock(
			async (app) => {
				const { page } = app;
				const { chain } = await ownChain(app);
				await app.goto('/sync');
				const serving = native.spawn(['sync', 'chain', 'invite']);
				const [, link] = await until(() => /datum sync chain join '([^']+)'/.exec(serving.stdout), Boolean);
				await statusUnread(page, 'datum');

				// The code given here, not the link opened: a load would drop the unreadable runner.
				await page.locator(`${WIDGET} .actions.add button[data-add="device"]`).click();
				const sheet = page.locator(`${WIDGET} dialog[data-add-device]`);
				await sheet.locator('.enter input').fill(link);
				await sheet.locator('[data-share="enter"]').click();

				const card = page.locator(`${WIDGET} .card.join`);
				const asNew = card.getByRole('button', { name: 'Join as a new database' });
				await asNew.waitFor();
				assert.equal(await card.getByLabel('Join with').inputValue(), 'datum');
				assert.match(await card.locator('.what').innerText(), UNREAD('datum'));
				assert.equal(await card.getByRole('button', { name: 'Join', exact: true }).count(), 0);
				await asNew.click();
				await card.getByLabel('New database’s name').waitFor();
				await card.getByRole('button', { name: 'Join', exact: true }).waitFor();
				assert.doesNotMatch(await card.locator('.what').innerText(), UNREAD('datum'));
				assert.equal((await chainOf(app)).chain, chain);
			},
			{ prepare: relayed(relay), viewport: DESKTOP }
		);
	} finally {
		await native.close();
	}
});

test('an approval whose chain may be an unread database’s says so, never that none is held', async () => {
	await withWallClock(async (app) => {
		const { page } = app;
		await authenticator(page);
		const phone = await openChain(app);
		await app.goto('/sync?db=home');
		await addAdmin(page);
		const asked = await runIn(app, ['--db', 'home', 'sync', 'chain', 'expel', phone]);
		const [, record] = /https:\/\/datum\.day(\/sync\/approve#\S+)/.exec(asked.stderr);
		await statusUnread(page, 'home');

		// Followed in this document, as a link in the page is: a load would drop the unreadable runner.
		await page.evaluate((href) => {
			const a = Object.assign(document.createElement('a'), { href });
			document.body.append(a);
			a.click();
			a.remove();
		}, record);
		const card = page.locator(`${WIDGET} .approve`);
		await card.locator('.what').waitFor();
		const what = await card.locator('.what').innerText();
		assert.match(what, UNREAD('home'));
		assert.doesNotMatch(what, /holds no copy/);
		await card.getByRole('button', { name: 'approve with passkey' }).click();
		await card.locator('.code').waitFor();
		assert.doesNotMatch(await card.innerText(), /holds no copy/);
		// The code is to paste: nothing is written here.
		assert.ok(!(await members(app)).members.find((m) => m.endpoint === phone).revoked);
	}, AT_DATUM_DAY);
});
