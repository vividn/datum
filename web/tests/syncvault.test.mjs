// The sync vault's Dropbox (da-ogywr), connected by the Sync widget's «Add Sync
// Vault» (da_v9x8za8k): the page leaves for Dropbox's Allow screen with a PKCE challenge, comes back to
// /sync/dropbox, exchanges the code by its own fetch and hands the grant to
// the CLI, which keeps it (`sync vault keep`) and never shows its secret; a
// disconnect revokes it at Dropbox and forgets it. Dropbox here is the
// browser context's routes, answering as Dropbox answered the spike.

import test, { after, before, describe } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { AT_DATUM_DAY, DESKTOP, WIDGET, addAdmin, authenticator, cli, dragged, members, openChain, taken } from './support/syncactions.mjs';
import { rested } from './support/layout.mjs';
import { withWallClock } from './support/sync.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const CORS = { 'access-control-allow-origin': '*', 'content-type': 'application/json' };

/** A Dropbox in the context's routes: the Allow screen, the token endpoint and revoke, each call noted. */
function dropbox() {
	const seen = { authorize: null, tokens: [], revoked: 0 };
	const prepare = async (context) => {
		await context.route('https://www.dropbox.com/oauth2/authorize?**', (route) => {
			const q = new URL(route.request().url()).searchParams;
			seen.authorize = q;
			// The person clicks Allow: back to the registered address, with the state sent.
			const back = `${q.get('redirect_uri')}?code=the-code&state=${q.get('state')}`;
			return route.fulfill({ status: 302, headers: { location: back } });
		});
		await context.route('https://api.dropboxapi.com/**', async (route) => {
			const req = route.request();
			if (req.method() === 'OPTIONS') return route.fulfill({ status: 204, headers: { ...CORS, 'access-control-allow-headers': 'authorization' } });
			const url = new URL(req.url());
			if (url.pathname === '/oauth2/token') {
				const q = new URLSearchParams(req.postData() ?? '');
				seen.tokens.push(q);
				const body =
					q.get('grant_type') === 'authorization_code'
						? { access_token: 'a1', refresh_token: 'THE-REFRESH-TOKEN', account_id: 'dbid:vault-test', scope: q.get('scope') ?? 'files.metadata.read files.content.read files.content.write' }
						: { access_token: 'a2' };
				return route.fulfill({ status: 200, headers: CORS, body: JSON.stringify(body) });
			}
			if (url.pathname === '/2/auth/token/revoke') {
				seen.revokedWith = (await req.allHeaders()).authorization;
				seen.revoked++;
				return route.fulfill({ status: 200, headers: CORS, body: 'null' });
			}
			return route.fulfill({ status: 404, headers: CORS, body: '{}' });
		});
	};
	return { seen, prepare };
}

/** An empty S3 bucket in the context's routes, each request's path noted in `listed`. */
const bucket = (context, listed = []) =>
	context.route('https://s3.example.test/**', (route) => {
		const req = route.request();
		const cors = { 'access-control-allow-origin': '*', 'access-control-allow-headers': '*', 'access-control-allow-methods': 'GET, PUT, HEAD, DELETE' };
		if (req.method() === 'OPTIONS') return route.fulfill({ status: 204, headers: cors });
		const u = new URL(req.url());
		listed.push(u.pathname + u.search);
		if (u.searchParams.get('list-type') !== '2') return route.fulfill({ status: 404, headers: cors, body: '<Error><Code>NoSuchKey</Code></Error>' });
		return route.fulfill({ status: 200, headers: cors, body: '<ListBucketResult><IsTruncated>false</IsTruncated></ListBucketResult>' });
	});

const vault = async (app) => JSON.parse((await app.run(['sync', 'vault', '--json'])).stdout);

describe('the sync vault on datum.day', () => {
	test('«Add Sync Vault» runs the Allow screen by PKCE and keeps the grant in the CLI, and the widget’s Disconnect revokes it', async () => {
		const box = dropbox();
		await withApp(
			async (app) => {
				const { page } = app;
				await app.goto('/sync');
				await page.locator(`${WIDGET} .actions.add`).waitFor();
				// No vault kept, so no row.
				assert.equal(await page.locator(`${WIDGET} .actions.vault`).count(), 0);
				// The sync relays' line under the name is there only while a vault is (da-yts41).
				const relays = page.locator(`${WIDGET} .links li.relays`);
				await page.locator(`${WIDGET} .links li.direct`).waitFor();
				assert.equal(await relays.count(), 0);
				// The modal offers each store; Dropbox, with no app key built in, asks for one.
				await page.locator(`${WIDGET} [data-add="vault"]`).click();
				const sheet = page.locator('[data-add-vault]');
				await sheet.locator('[data-store="dropbox"]').click();
				await sheet.getByLabel('Dropbox app key').fill('the-app-key');
				await app.returns(/\/sync\/dropbox\?/, () => sheet.getByRole('button', { name: 'Continue to Dropbox' }).click());

				// Back on the page, the widget has exchanged the code and the CLI keeps the grant.
				await until(() => vault(app), (v) => v.store === 'dropbox');
				const v = await vault(app);
				assert.equal(v.account_id, 'dbid:vault-test');
				assert.ok(!JSON.stringify(v).includes('THE-REFRESH-TOKEN'), 'status shows no secret');
				const row = page.locator(`${WIDGET} .actions.vault[data-store="dropbox"]`);
				await row.waitFor();
				// A vault kept, «Add Sync Vault» goes: Disconnect is the way to another.
				assert.equal(await page.locator(`${WIDGET} [data-add="vault"]`).count(), 0);
				// Connected, one line: the store, and no account id (da_dd64pysd).
				assert.equal((await row.locator('.vault-is').innerText()).trim(), 'Vault connected: Dropbox, waits for a sync chain');
				assert.equal(await page.locator(`${WIDGET} .vault-said`).count(), 0);
				assert.ok(!(await page.locator(WIDGET).innerText()).includes('dbid:'), 'the widget shows no account id');
				assert.equal((await relays.innerText()).trim(), '⤷ 1 sync relay');
				assert.equal(await relays.locator('.dot').getAttribute('data-on'), 'true');

				// The Allow screen was asked for an offline grant of the three scopes, back to /sync/dropbox.
				const q = box.seen.authorize;
				assert.equal(q.get('client_id'), 'the-app-key');
				assert.equal(q.get('token_access_type'), 'offline');
				assert.equal(q.get('scope'), 'files.metadata.read files.content.read files.content.write');
				assert.equal(q.get('redirect_uri'), 'https://datum.day/sync/dropbox');
				// The code was exchanged by the verifier whose challenge the Allow screen was sent.
				const exchange = box.seen.tokens[0];
				assert.equal(exchange.get('code'), 'the-code');
				assert.equal(exchange.get('client_id'), 'the-app-key');
				const challenge = createHash('sha256').update(exchange.get('code_verifier')).digest('base64url');
				assert.equal(challenge, q.get('code_challenge'));

				// Disconnect: revoked at Dropbox with a fresh access token, and forgotten.
				await row.locator('button.disconnect-vault').click();
				await page.locator('dialog.confirm').getByRole('button', { name: 'disconnect' }).click();
				await until(() => box.seen.revoked, (n) => n === 1);
				await row.waitFor({ state: 'detached' });
				assert.equal((await vault(app)).store, null);
				await relays.waitFor({ state: 'detached' });
				assert.equal(box.seen.revokedWith, 'Bearer a2');
				assert.equal(await page.locator(`${WIDGET} .failure`).count(), 0);
				assert.equal(box.seen.tokens.at(-1).get('refresh_token'), 'THE-REFRESH-TOKEN');
			},
			{ origin: 'https://datum.day', viewport: DESKTOP, prepare: box.prepare }
		);
	});

	test('an S3 vault is named as its bucket, and Disconnect forgets its key and tells no Dropbox (da_71y0a87k)', async () => {
		const box = dropbox();
		await withApp(
			async (app) => {
				const { page } = app;
				const grant = { store: 's3', endpoint: 'https://s3.example.test', region: 'us-east-1', bucket: 'the-bucket', prefix: 'datum/', access_key_id: 'AKID', secret_access_key: 'THE-SECRET' };
				assert.equal((await app.run(['sync', 'vault', 'keep'], JSON.stringify(grant))).code, 0);
				await app.goto('/sync');
				const row = page.locator(`${WIDGET} .actions.vault[data-store="s3"]`);
				await row.waitFor();
				assert.equal((await row.locator('.vault-is').innerText()).trim(), 'Vault connected: S3 bucket the-bucket, waits for a sync chain');
				// The vault's status selects; its Disconnect does not (da_m8g7devf). Measured once the widget stands still and
				// the CLI is idle: a line drawn above it after the measure moved the row, and the press landed on the line over it,
				// which selects nothing (da_x74guktg).
				const is = row.locator('.vault-is');
				await rested(page, row, { app });
				assert.match(await dragged(page, is, is), /Vault connected: S3 bucket the-bucket/);
				const off = row.locator('button.disconnect-vault');
				assert.equal(await taken(off), '');
				await row.locator('button.disconnect-vault').click();
				const dialog = page.locator('dialog.confirm');
				assert.match(await dialog.innerText(), /forgotten in this browser, not ended: delete it at the provider/);
				await dialog.getByRole('button', { name: 'disconnect' }).click();
				await row.waitFor({ state: 'detached' });
				assert.equal((await vault(app)).store, null);
				assert.equal(box.seen.tokens.length + box.seen.revoked, 0);
			},
			{ origin: 'https://datum.day', viewport: DESKTOP, prepare: box.prepare }
		);
	});

	test('«Add Sync Vault» connects a bucket once its key lists it, kept in the form `connect s3` keeps (da_v9x8za8k)', async () => {
		const listed = [];
		const prepare = (context) => bucket(context, listed);
		await withApp(
			async (app) => {
				const { page } = app;
				await app.goto('/sync');
				await page.locator(`${WIDGET} [data-add="vault"]`).click();
				const sheet = page.locator('[data-add-vault]');
				await sheet.locator('[data-store="s3"]').click();
				await sheet.getByLabel('Endpoint').fill('https://s3.example.test/');
				await sheet.getByLabel('Bucket', { exact: true }).fill('the-bucket');
				await sheet.getByLabel('Folder in the bucket').fill('/datum/');
				await sheet.getByLabel('Access key id').fill('AKID');
				await sheet.getByLabel('Secret access key').fill('THE-SECRET');
				await sheet.getByRole('button', { name: 'Connect' }).click();
				const row = page.locator(`${WIDGET} .actions.vault[data-store="s3"]`);
				await row.waitFor();
				assert.ok(listed.some((l) => l.startsWith('/the-bucket?') && l.includes('prefix=datum%2F')), listed.join('\n'));
				const v = await vault(app);
				assert.deepEqual([v.endpoint, v.region, v.bucket, v.prefix], ['https://s3.example.test', 'auto', 'the-bucket', 'datum/']);
				assert.ok(!JSON.stringify(v).includes('THE-SECRET'), 'status shows no secret');
				// One line: connected, and that the vault waits for a chain to serve.
				assert.equal((await row.locator('.vault-is').innerText()).trim(), 'Vault connected: S3 bucket the-bucket, waits for a sync chain');
				assert.equal(await page.locator(`${WIDGET} .vault-said`).count(), 0);
			},
			{ origin: 'https://datum.day', viewport: DESKTOP, prepare }
		);
	});

	test('a locked chain’s vault with no pin says it waits, and its passkey approves the pin (da_0p5824qz)', async () => {
		await withWallClock(async (app) => {
			const { page } = app;
			await authenticator(page);
			await openChain(app);
			await app.goto('/sync?db=home');
			await addAdmin(page);
			// Kept as a vault connected before the page signed its pin was: the chain locked, no pin written.
			const grant = { store: 's3', endpoint: 'https://s3.example.test', region: 'auto', bucket: 'the-bucket', prefix: '', access_key_id: 'AKID', secret_access_key: 'S' };
			await cli(app, ['--db', 'home', 'sync', 'vault', 'keep'], JSON.stringify(grant));
			await app.goto('/sync?db=home');
			const row = page.locator(`${WIDGET} .actions.vault`);
			await row.locator('.vault-waits').waitFor();
			assert.match(await row.locator('.vault-is').innerText(), /, waits for an admin to approve the vault's pin/);
			await row.getByRole('button', { name: 'Approve with passkey' }).click();
			// Pinned: the chain carries the names key, and the line reads as a working vault.
			await row.locator('.approve-pin').waitFor({ state: 'detached' });
			assert.equal(await row.locator('.vault-waits').count(), 0);
			assert.equal((await row.locator('.vault-is').innerText()).trim(), 'Vault connected: S3 bucket the-bucket');
			assert.equal(await page.locator(`${WIDGET} .vault-said`).count(), 0);
			const v = JSON.parse(await cli(app, ['--db', 'home', 'sync', 'vault', '--json']));
			assert.deepEqual([v.approve, v.waits], [false, []]);
		}, AT_DATUM_DAY);
	});

	test('connecting a vault in a locked chain says why before the passkey is asked, and a cancel says it stays on this device (da_dd64pysd)', async () => {
		// Each passkey request notes what the page said as it began, and refuses while `__cancel` is set, as a person's Cancel does.
		const prepare = async (context) => {
			await bucket(context);
			await context.addInitScript(() => {
				const get = navigator.credentials.get.bind(navigator.credentials);
				window.__asked = [];
				navigator.credentials.get = (o) => {
					window.__asked.push(document.querySelector('[data-add-vault] .signing')?.textContent ?? '');
					return window.__cancel ? Promise.reject(new DOMException('cancelled', 'NotAllowedError')) : get(o);
				};
			});
		};
		await withWallClock(
			async (app) => {
				const { page } = app;
				await authenticator(page);
				await openChain(app);
				await app.goto('/sync?db=home');
				await addAdmin(page);
				await page.evaluate(() => ((window.__asked = []), (window.__cancel = true)));
				await page.locator(`${WIDGET} [data-add="vault"]`).click();
				const sheet = page.locator('[data-add-vault]');
				await sheet.locator('[data-store="s3"]').click();
				await sheet.getByLabel('Endpoint').fill('https://s3.example.test');
				await sheet.getByLabel('Bucket', { exact: true }).fill('the-bucket');
				await sheet.getByLabel('Access key id').fill('AKID');
				await sheet.getByLabel('Secret access key').fill('S');
				await sheet.getByRole('button', { name: 'Connect' }).click();
				const said = page.locator(`${WIDGET} .vault-said`);
				await said.waitFor();
				assert.deepEqual(await page.evaluate(() => window.__asked), ['Sign with your passkey to add this vault to your chain, so your other devices find it.']);
				assert.equal((await said.innerText()).trim(), 'Vault connected on this device only. Sign later to share it with your devices.');
				await page.locator(`${WIDGET} .actions.vault .approve-pin`).waitFor();
			},
			{ ...AT_DATUM_DAY, prepare }
		);
	});

	test('a Dropbox grant the CLI refuses to keep is ended at Dropbox, never left alive (da_g6w2otr6)', async () => {
		const box = dropbox();
		await withApp(
			async (app) => {
				const { page } = app;
				// The chain's vault is pinned to a bucket, no grant kept here, and this copy a writer since: a Dropbox one is
				// another store, which only a full member adds as a vault (da_o0iyrnwl), refused.
				await openChain(app);
				const grant = { store: 's3', endpoint: 'https://s3.example.test', region: 'auto', bucket: 'the-bucket', prefix: '', access_key_id: 'AKID', secret_access_key: 'S' };
				await cli(app, ['--db', 'home', 'sync', 'vault', 'keep'], JSON.stringify(grant));
				await cli(app, ['--db', 'home', 'sync', 'vault', 'pin']);
				const me = (await members(app)).members.find((m) => m.this);
				await cli(app, ['--db', 'home', 'sync', 'chain', 'role', me.label, 'writer']);
				await cli(app, ['--db', 'home', 'sync', 'vault', 'forget']);
				await app.goto('/sync?db=home');
				await page.locator(`${WIDGET} [data-add="vault"]`).click();
				const sheet = page.locator('[data-add-vault]');
				await sheet.locator('[data-store="dropbox"]').click();
				await sheet.getByLabel('Dropbox app key').fill('the-app-key');
				await app.returns(/\/sync\/dropbox\?/, () => sheet.getByRole('button', { name: 'Continue to Dropbox' }).click());
				await until(() => box.seen.revoked, (n) => n === 1);
				assert.equal(box.seen.tokens.at(-1).get('refresh_token'), 'THE-REFRESH-TOKEN');
				assert.equal(JSON.parse(await cli(app, ['--db', 'home', 'sync', 'vault', '--json'])).store, null);
			},
			{ origin: 'https://datum.day', viewport: DESKTOP, prepare: box.prepare }
		);
	});

	test('an answer this tab did not ask for connects nothing', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				await app.goto('/sync/dropbox?code=stolen&state=not-mine');
				// Refused where it shows: no exchange is tried, and nothing is kept.
				await page.locator(`${WIDGET} .failure`).waitFor();
				assert.equal((await vault(app)).store, null);
			},
			{ origin: 'https://datum.day', viewport: DESKTOP }
		);
	});
});
