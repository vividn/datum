// The sync vault's Dropbox (da-ogywr), connected by the Sync widget's «Add Sync
// Vault» (da_v9x8za8k): the page leaves for Dropbox's Allow screen with a PKCE challenge, comes back to
// /sync/dropbox, exchanges the code by its own fetch and hands the grant to
// the CLI, which keeps it (`sync vault keep`) and never shows its secret; a
// disconnect revokes it at Dropbox and forgets it. Dropbox here is the
// browser context's routes, answering as Dropbox answered the spike.

import test, { after, before, describe } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { createServer } from 'node:http';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { AT_DATUM_DAY, DESKTOP, WIDGET, addAdmin, authenticator, cellAct, cli, dragged, members, openChain, taken } from './support/syncactions.mjs';
import { rested } from './support/layout.mjs';
import { countOf, nativeCopy, withWallClock } from './support/sync.mjs';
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

/**
 * A Dropbox holding files (da_qq995hf3): the token, `list_folder`, `download` and `upload` as Dropbox answers them,
 * on a loopback port for a native copy (`DATUM_DROPBOX_API`, `_CONTENT`) and in a context's routes for the page,
 * both onto `files`. The Allow screen answers as `dropbox()`'s does.
 */
function dropboxFiles() {
	const files = new Map();
	const answer = (path, arg, body) => {
		const missing = (summary) => [409, JSON.stringify({ error_summary: summary })];
		if (path === '/oauth2/token') return [200, JSON.stringify({ access_token: 'a1', refresh_token: 'R', account_id: 'dbid:vault-test', scope: 's' })];
		if (path === '/2/files/list_folder') return [200, JSON.stringify({ entries: [...files.keys()].map((n) => ({ '.tag': 'file', path_display: `/${n}` })), has_more: false })];
		const name = arg?.path?.slice(1);
		if (path === '/2/files/download') return files.has(name) ? [200, files.get(name)] : missing('path/not_found/.');
		if (path === '/2/files/upload') return files.has(name) ? missing('path/conflict/file/.') : (files.set(name, body), [200, '{}']);
		return [404, '{}'];
	};
	const argOf = (h) => (h ? JSON.parse(h) : null);
	let server;
	return {
		files,
		async serve() {
			server = createServer((req, res) => {
				const chunks = [];
				req.on('data', (c) => chunks.push(c));
				req.on('end', () => {
					const body = Buffer.concat(chunks);
					const [status, out] = answer(new URL(req.url, 'http://x').pathname, argOf(req.headers['dropbox-api-arg']), body);
					res.writeHead(status).end(out);
				});
			});
			await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
			const url = `http://127.0.0.1:${server.address().port}`;
			return { DATUM_DROPBOX_API: url, DATUM_DROPBOX_CONTENT: url };
		},
		async prepare(context) {
			await context.route('https://www.dropbox.com/oauth2/authorize?**', (route) => {
				const q = new URL(route.request().url()).searchParams;
				return route.fulfill({ status: 302, headers: { location: `${q.get('redirect_uri')}?code=the-code&state=${q.get('state')}` } });
			});
			await context.route(/^https:\/\/(api|content)\.dropboxapi\.com\//, async (route) => {
				const req = route.request();
				const cors = { ...CORS, 'access-control-allow-headers': 'authorization, dropbox-api-arg, content-type' };
				if (req.method() === 'OPTIONS') return route.fulfill({ status: 204, headers: cors });
				const headers = await req.allHeaders();
				const [status, body] = answer(new URL(req.url()).pathname, argOf(headers['dropbox-api-arg']), req.postDataBuffer() ?? Buffer.alloc(0));
				return route.fulfill({ status, headers: cors, body });
			});
		},
		stop: () => new Promise((resolve) => (server ? server.close(resolve) : resolve()))
	};
}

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
				// The modal offers each store; Dropbox by the app key the suite's build has (vite.config.ts).
				await page.locator(`${WIDGET} [data-add="vault"]`).click();
				const sheet = page.locator('[data-add-vault]');
				await sheet.locator('[data-store="dropbox"]').click();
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
				// No account's door waits on it, so no passkey is asked for (da_qq995hf3).
				assert.equal(await row.locator('.vault-passkey, .read-vault').count(), 0);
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

	test('a chain with a reader asks its read-only Allow once, and an expel offers to disconnect the vault for every device (da_7qwl86wl)', async () => {
		const box = dropbox();
		const ok = async (app, argv, stdin) => {
			const r = await app.run(argv, stdin);
			assert.equal(r.code, 0, r.stderr);
			return r.stdout;
		};
		const grant = JSON.stringify({ store: 'dropbox', client_id: 'k', refresh_token: 'one', account_id: 'dbid:vault-test', scope: 's' });
		const scopes = () => box.seen.authorize.get('scope');
		await withApp(
			async (app) => {
				const { page } = app;
				await app.goto('/sync');
				await page.locator(`${WIDGET} .actions.add`).waitFor();
				await ok(app, ['sync', 'new-invite']);
				await ok(app, ['sync', 'vault', 'keep'], grant);
				await ok(app, ['sync', 'chain', 'agent', '--level', 'full', '--label', 'eye', '--json']);
				await page.reload();
				const row = page.locator(`${WIDGET} .actions.vault`);
				await row.getByRole('button', { name: 'Allow readers' }).click();
				await page.locator(`${WIDGET} .vault-said`, { hasText: 'readers of this chain reach the vault now' }).waitFor();
				assert.doesNotMatch(scopes(), /write/);
				const eye = JSON.parse((await ok(app, ['sync', 'chain', 'agent', '--level', 'full', '--label', 'two', '--json'])).split('\n')[0]);
				assert.equal(eye.vault.refresh_token, 'THE-REFRESH-TOKEN', 'the next reader’s code carries it, with no Allow');
				await row.getByRole('button', { name: 'Allow readers' }).waitFor({ state: 'detached' });
				// The vault is disconnected for every device: both grants end at Dropbox.
				const before = box.seen.revoked;
				await row.getByRole('button', { name: 'Disconnect Dropbox' }).click();
				await page.getByRole('dialog').getByRole('button', { name: 'every device' }).click();
				await page.locator(`${WIDGET} .vault-said`, { hasText: 'disconnected for every device' }).waitFor();
				await row.waitFor({ state: 'detached' });
				assert.equal(box.seen.revoked - before, 2);
			},
			{ origin: 'https://datum.day', viewport: DESKTOP, prepare: box.prepare }
		);
	});

	test('an expel asks whether the vault is disconnected too, for every device; kept, nothing ends at Dropbox (da_7qwl86wl)', async () => {
		const box = dropbox();
		const grant = JSON.stringify({ store: 'dropbox', client_id: 'k', refresh_token: 'one', account_id: 'dbid:vault-test', scope: 's' });
		await withWallClock(
			async (app) => {
				const { page } = app;
				await openChain(app, 'phone');
				await openChain(app, 'tablet');
				await cli(app, ['--db', 'home', 'sync', 'vault', 'keep'], grant);
				await app.goto('/sync?db=home');
				const expels = async (label, answer) => {
					await cellAct(page, label, 'home', 'expel');
					const asked = page.locator('dialog.confirm');
					await asked.getByRole('button', { name: 'expel' }).click();
					await page.getByRole('dialog').getByRole('button', { name: answer }).click();
					await until(
						() => members(app),
						(c) => c.members.find((m) => m.label === label)?.revoked
					);
				};
				await expels('tablet', 'keep it connected');
				assert.equal(box.seen.revoked, 0);
				await page.locator(`${WIDGET} .actions.vault`).waitFor();
				await expels('phone', 'disconnect the vault');
				await page.locator(`${WIDGET} .vault-said`, { hasText: 'disconnected for every device' }).waitFor();
				assert.equal(box.seen.revoked, 1);
				await page.locator(`${WIDGET} .actions.vault`).waitFor({ state: 'detached' });
			},
			{ ...AT_DATUM_DAY, prepare: box.prepare }
		);
	});

	for (const locked of [false, true])
		test(`an expel of another person’s last device says their own grant goes on${locked ? ', approved by a passkey too' : ''} (da_31jt4m03)`, async () => {
			const box = dropbox();
			const grant = { store: 'dropbox', client_id: 'k', refresh_token: 'one', account_id: 'dbid:vault-test', scope: 's' };
			const keep = (app, g) => cli(app, ['--db', 'home', 'sync', 'vault', 'keep'], JSON.stringify(g));
			await withWallClock(
				async (app) => {
					const { page } = app;
					if (locked) await authenticator(page);
					await openChain(app, 'bobs', ['--for', '@bob']);
					await keep(app, grant);
					await keep(app, { ...grant, refresh_token: 'two', access: 'person', person: 'bob' });
					await app.goto('/sync?db=home');
					if (locked) await addAdmin(page);
					await cellAct(page, 'bobs', 'home', 'expel');
					await page.locator('dialog.confirm').getByRole('button', { name: 'expel' }).click();
					await page.getByRole('dialog').getByRole('button', { name: 'keep it connected' }).click();
					await page.locator(`${WIDGET} .vault-said`, { hasText: 'datum sync vault disconnect @bob' }).waitFor();
					assert.equal(box.seen.revoked, 0);
				},
				{ ...AT_DATUM_DAY, prepare: box.prepare }
			);
		});

	test('a browser signed in by passkey, its member offline, reads the vault through the account’s door and admits itself: after OAuth Login one touch, said why (da_qq995hf3, da_yxjrlgek)', async () => {
		// The PRF output whose account key `chain.rs`'s derivation test names; the page's passkey answers it, each ask noted.
		const PRF = '07'.repeat(32);
		const box = dropboxFiles();
		const a = await nativeCopy({ url: 'http://127.0.0.1:9' });
		const prepare = async (context) => {
			await box.prepare(context);
			await context.addInitScript(() => {
				window.__asked = 0;
				const bytes = (n) => new Uint8Array(n).buffer;
				navigator.credentials.get = async () => {
					window.__asked++;
					const first = new Uint8Array(32).fill(7);
					return { rawId: bytes(16), response: { authenticatorData: bytes(37), clientDataJSON: bytes(8), signature: bytes(64) }, getClientExtensionResults: () => ({ prf: { results: { first } } }) };
				};
			});
		};
		// Whether the PRF output is anywhere the origin keeps: localStorage, sessionStorage, IndexedDB.
		const stored = (page) =>
			page.evaluate(async (prf) => {
				const all = [...Object.entries(localStorage), ...Object.entries(sessionStorage)].flat();
				for (const { name } of await indexedDB.databases()) {
					const db = await new Promise((ok, no) => Object.assign(indexedDB.open(name), { onsuccess: (e) => ok(e.target.result), onerror: no }));
					for (const store of db.objectStoreNames) {
						const rows = await new Promise((ok) => (db.transaction(store).objectStore(store).getAll().onsuccess = (e) => ok(e.target.result)));
						all.push(JSON.stringify(rows));
					}
					db.close();
				}
				return all.some((s) => String(s).toLowerCase().includes(prf));
			}, PRF);
		try {
			// Member a: the account's chain, an entry, the vault pinned to this Dropbox, pushed with its doors; then offline.
			const acct = { DATUM_ACCOUNT: PRF, ...(await box.serve()), DATUM_SYNC_DIAL_TIMEOUT_S: '1' };
			for (const [argv, stdin] of [
				[['sync', 'new-invite']],
				[['occur', 'coffee', '-y']],
				[['sync', 'vault', 'keep'], '{"store":"dropbox","client_id":"k","refresh_token":"R","account_id":"dbid:vault-test","scope":"s"}'],
				[['sync', 'vault', 'pin']],
				[['sync']]
			]) {
				const r = await a.run(argv, stdin, acct);
				assert.equal(r.code, 0, `${argv.join(' ')}: ${r.stderr}`);
			}
			assert.ok([...box.files.keys()].some((n) => n.startsWith('doors/')), [...box.files.keys()].join(' '));
			const { chain } = JSON.parse((await a.run(['sync', 'chain', 'list', '--json'])).stdout);
			const pages = JSON.parse((await a.run(['sync', 'account', '--record'], '', acct)).stdout).pages.map((p) => p.body);

			await withWallClock(
				async (app) => {
					const { page } = app;
					// Signed in by passkey: the account record's join held, a member listed, and none online.
					await page.evaluate((s) => window.datum.sync.signIn(undefined, s), PRF);
					// Held in memory alone: never stored, where a reload or another script reads it.
					assert.equal(await stored(page), false);
					const about = JSON.stringify({ chain, from: 'your account' });
					assert.equal((await app.run(['sync', 'pending-join', '--hold', 't', '--about', about])).code, 0);
					const given = JSON.stringify({ chain, vault: 'dropbox', pages });
					const devices = await page.evaluate(([g, p]) => window.datum.runQuiet(['sync', 'account', '--devices', g], undefined, undefined, undefined, undefined, [`DATUM_ACCOUNT=${p}`]), [given, PRF]);
					assert.equal(devices.code, 0, devices.stderr);

					// «OAuth Login»: Dropbox's page is left for and come back from, which clears what the tab held.
					await app.goto('/sync');
					await page.locator(`${WIDGET} [data-add="vault"]`).click();
					const sheet = page.locator('[data-add-vault]');
					await sheet.locator('[data-store="dropbox"]').click();
					await app.returns(/\/sync\/dropbox\?/, () => sheet.getByRole('button', { name: 'Continue to Dropbox' }).click());

					// The door waits on the passkey, and the row says why, asking nothing yet.
					const row = page.locator(`${WIDGET} .actions.vault[data-store="dropbox"]`);
					await row.locator('.vault-passkey').waitFor();
					assert.equal((await row.locator('.vault-passkey').innerText()).trim(), 'Touch your passkey to read the vault: the Dropbox page cleared it.');
					assert.equal(await page.evaluate(() => window.__asked), 0);
					assert.equal(await countOf(app, 'coffee'), 0);

					// One touch: a's entry, read through the door.
					await row.getByRole('button', { name: 'Read with passkey' }).click();
					await until(() => countOf(app, 'coffee'), (n) => n === 1);
					assert.equal(await page.evaluate(() => window.__asked), 1);
					await row.locator('.vault-passkey').waitFor({ state: 'detached' });
					assert.equal(await row.locator('.vault-error').count(), 0);
					assert.equal(await stored(page), false);
					// In the chain with no member online: no wait to be admitted, and what it logs is put in the vault.
					const mine = JSON.parse((await app.run(['sync', 'status', '--json'])).stdout);
					assert.deepEqual([mine.chain, mine.this.role, mine.this.admitting, mine.pending_join], [chain, 'member', false, null]);
					// The page's line goes at its next look at the status, a moment after the CLI's.
					await page.locator(`${WIDGET} [data-pending]`).waitFor({ state: 'detached' });
					assert.equal((await app.run(['occur', 'tea', '-y', '-t', '10:00'])).code, 0);
					// Pushed by an exchange begun since: a file more may be the push before it, and a pull is noted before its push.
					const logged = new Date().toISOString();
					await until(async () => JSON.parse((await app.run(['sync', 'status', '--json'])).stdout).vault, (v) => v.pulled > logged && v.pushed > v.pulled);
					// Reloaded, nothing holds it: the door waits on the passkey again, and the line says the reload cleared it.
					await app.goto('/sync');
					await row.locator('.vault-passkey').waitFor();
					assert.equal((await row.locator('.vault-passkey').innerText()).trim(), 'Touch your passkey to read the vault: reloading the page cleared it.');
					// The member, back, takes the admission and what came with it.
					assert.equal((await a.run(['sync'], '', acct)).code, 0);
					assert.match((await a.run(['tail', 'tea'])).stdout, /tea/);
				},
				{ ...AT_DATUM_DAY, prepare }
			);
		} finally {
			await a.close();
			await box.stop();
		}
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
