// The sync leader's vault exchange (da-zi3ix): `exchangeVault` does the
// HTTP to a Dropbox kept here in memory, and the real wasm CLI — run as
// `runners/wasi.ts` runs it — says which names it wants, opens and applies
// them, and makes the bundles to put. So what the page sends is held to the
// CLI's own answers, and the format never leaves Rust.

import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { File as MemFile, OpenFile, WASI } from '../src/lib/vendor/browser_wasi_shim/index.js';
import { resolveLibAsSource } from './support/libhook.mjs';
import { exec } from './support/process.mjs';

resolveLibAsSource();
const calls = await import('../src/lib/calls.ts');
const { endDropbox, ENDED, exchangeVault, DROPBOX_API, DROPBOX_CONTENT } = await import('../src/lib/vaultSync.ts');
const { DB_FILES, MemoryHandle, opfsDirectory, Sink } = await import('../src/lib/wasiFs.ts');

const web = fileURLToPath(new URL('..', import.meta.url));
const module = await WebAssembly.compile(readFileSync(join(web, 'src/lib/wasm/datum-cli.wasm')));

/** `datum <argv>` on `handles`, one command on an instance of its own. */
function datum(handles, argv, stdin = '') {
	const stdout = new Sink();
	const stderr = new Sink();
	const fds = [new OpenFile(new MemFile(new TextEncoder().encode(stdin))), stdout, stderr, opfsDirectory('/data', handles)];
	const vars = ['HOME=/data', 'DATUM_HOME=/data', 'DATUM_DB=/data/datum.db', 'TZ=UTC', 'DATUM_CLIENT_ID=vault', 'FORCE_COLOR=1'];
	const code = exec(module, new WASI(['datum', ...argv], vars, fds, { debug: false }));
	return { code, stdout: stdout.text(), stderr: stderr.text() };
}

const bytes = (handle) => {
	const buffer = new Uint8Array(handle.getSize());
	handle.read(buffer, { at: 0 });
	return buffer;
};
const copy = (handles) =>
	new Map(
		[...handles].map(([file, handle]) => {
			const fresh = new MemoryHandle();
			fresh.write(bytes(handle), { at: 0 });
			return [file, fresh];
		})
	);

/** A Dropbox app folder in a Map, answering what `vaultSync.ts` asks, each call noted. */
function dropbox() {
	const files = new Map();
	const calls = [];
	/** A path's next answer, set by a test: Dropbox refusing it. */
	const refuse = new Map();
	/** The refresh tokens ended here. */
	const ended = new Set();
	/** The names deleted, as `include_deleted` lists them. */
	const deleted = new Set();
	let last;
	const json = (body, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } });
	const fetch = async (url, init) => {
		const path = url.replace(DROPBOX_API, '').replace(DROPBOX_CONTENT, '');
		calls.push(path);
		if (path === '/oauth2/token') {
			const token = init.body.get('refresh_token');
			if (ended.has(token)) return json({ error: 'invalid_grant' }, 400);
			last = token;
			return json({ access_token: 'a1' });
		}
		assert.equal(init.headers.Authorization, 'Bearer a1', path);
		if (refuse.has(path)) return json({ error_summary: refuse.get(path) }, 409);
		if (path === '/2/auth/token/revoke') return ended.add(last), json(null);
		if (path === '/2/files/list_folder') {
			const entries = [...files.keys()].map((name) => ({ '.tag': 'file', path_display: `/${name}` }));
			if (JSON.parse(init.body).include_deleted) for (const name of deleted) if (!files.has(name)) entries.push({ '.tag': 'deleted', path_display: `/${name}` });
			return json({ entries: [...entries, { '.tag': 'folder', path_display: '/x' }], cursor: 'c', has_more: false });
		}
		const arg = JSON.parse(init.headers['Dropbox-API-Arg']);
		const name = arg.path.slice(1);
		if (path === '/2/files/download') return files.has(name) ? new Response(files.get(name)) : json({ error_summary: 'path/not_found/..' }, 409);
		if (path === '/2/files/upload') {
			assert.equal(arg.mode, 'add');
			if (files.has(name)) return json({ error_summary: 'path/conflict/' }, 409);
			files.set(name, new Uint8Array(init.body));
			return json({ name });
		}
		throw new Error(`no such call: ${path}`);
	};
	return { files, calls, refuse, ended, deleted, fetch };
}

const io = (handles, box) => ({ run: async (argv, stdin) => datum(handles, argv, stdin), fetch: box.fetch });

test('the leader puts the bundles the CLI makes, and gets and applies what it wants', async () => {
	const a = new Map(DB_FILES.map((file) => [file, new MemoryHandle()]));
	assert.equal(datum(a, calls.newInviteArgv()).code, 0, 'a chain of its own');
	assert.equal(datum(a, ['occur', 'coffee', '-y']).code, 0);
	const grant = '{"store":"dropbox","client_id":"k","refresh_token":"r","account_id":"dbid:a","scope":"s"}';
	assert.equal(datum(a, calls.vaultKeepArgv(), grant).code, 0);
	// Its names key, made as the grant is first read, is the folder's.
	assert.match(JSON.parse(datum(a, calls.vaultGrantArgv()).stdout).names_key, /^[0-9a-f]{64}$/);
	const before = copy(a);
	const box = dropbox();

	const put = await exchangeVault('datum', io(a, box));
	assert.ok(put.some((n) => n.endsWith('.dmb')) && put.some((n) => n.includes('/keys/')), put.join('\n'));
	assert.deepEqual([...box.files.keys()].sort(), [...put].sort());
	// The CLI kept what it put: a second exchange gets nothing and puts nothing.
	box.calls.length = 0;
	assert.deepEqual(await exchangeVault('datum', io(a, box)), []);
	assert.ok(!box.calls.includes('/2/files/download'), box.calls.join(' '));

	// The same copy, from before it pushed: it wants every bundle, the page
	// gets each, and the CLI opens them and holds them as put.
	box.calls.length = 0;
	assert.deepEqual(await exchangeVault('datum', io(before, box)), []);
	assert.ok(box.calls.includes('/2/files/download'), box.calls.join(' '));
	const status = JSON.parse(datum(before, calls.syncStatusArgv()).stdout);
	assert.ok(status.vault.pulled && status.vault.pushed, JSON.stringify(status.vault));
});

test('a database with no Dropbox grant reaches nothing', async () => {
	const a = new Map(DB_FILES.map((file) => [file, new MemoryHandle()]));
	assert.equal(datum(a, calls.newInviteArgv()).code, 0);
	const box = dropbox();
	assert.deepEqual(await exchangeVault('datum', io(a, box)), []);
	assert.deepEqual(box.calls, []);
});

test('a wanted name Dropbox no longer holds takes no other name out of the listing', async () => {
	const box = dropbox();
	box.files.set('kept.dmb', new Uint8Array([1]));
	const sent = [];
	const run = async (argv, stdin) => {
		const act = argv.slice(2).join(' ');
		if (act === calls.vaultGrantArgv().join(' ')) return { code: 0, stdout: '{"store":"dropbox","client_id":"k","refresh_token":"r","names_key":"00"}', stderr: '' };
		sent.push(JSON.parse(stdin).listing);
		// The CLI wants a name the listing never held, once.
		if (act === calls.vaultApplyArgv().join(' ')) return { code: 0, stdout: JSON.stringify({ want: sent.length === 1 ? ['gone.dmb'] : [] }), stderr: '' };
		return { code: 0, stdout: '{"put":[],"said":[]}', stderr: '' };
	};
	assert.deepEqual(await exchangeVault('datum', { run, fetch: box.fetch }), []);
	assert.deepEqual(sent.at(-1), ['kept.dmb']);
});

test('a Dropbox 409 other than a name held fails the exchange: a full Dropbox, a listing refused', async () => {
	const grant = '{"store":"dropbox","client_id":"k","refresh_token":"r","names_key":"00"}';
	const put = [];
	const run = async (argv, stdin) => {
		const act = argv.slice(2).join(' ');
		if (act === calls.vaultGrantArgv().join(' ')) return { code: 0, stdout: grant, stderr: '' };
		if (act === calls.vaultApplyArgv().join(' ')) return { code: 0, stdout: '{"want":[]}', stderr: '' };
		return { code: 0, stdout: JSON.stringify({ put: put.map((name) => ({ name, bytes: 'Ag==' })), said: [] }), stderr: '' };
	};
	const box = dropbox();
	box.files.set('held.dmb', new Uint8Array([1]));
	put.push('held.dmb');
	assert.deepEqual(await exchangeVault('datum', { run, fetch: box.fetch }), ['held.dmb'], 'a name held is no failure');
	assert.deepEqual([...box.files.get('held.dmb')], [1]);
	put.push('new.dmb');
	box.refuse.set('/2/files/upload', 'path/insufficient_space/..');
	await assert.rejects(exchangeVault('datum', { run, fetch: box.fetch }), /Dropbox is full/);
	box.refuse.set('/2/files/list_folder', 'path/not_found/..');
	await assert.rejects(exchangeVault('datum', { run, fetch: box.fetch }), /list_folder: 409 path\/not_found/);
});

/** An S3 bucket in a Map, answering what `vaultSync.ts` asks: ListObjectsV2 two keys a page, GET, and a PUT `If-None-Match: *` refuses over a key held (da_v9x8za8k). */
function bucket(endpoint) {
	const objects = new Map();
	const calls = [];
	const fetch = async (url, init) => {
		const u = new URL(url);
		const headers = new Headers(init.headers);
		assert.match(headers.get('authorization') ?? '', /^AWS4-HMAC-SHA256 Credential=AKID\//, 'signed with the key');
		calls.push(`${init.method} ${u.pathname}${u.search}`);
		assert.equal(u.origin, endpoint);
		assert.match(u.pathname, /^\/b(\/|$)/, 'the bucket by path');
		const key = decodeURIComponent(u.pathname.slice('/b/'.length));
		if (init.method === 'GET' && u.searchParams.get('list-type') === '2') {
			const keys = [...objects.keys()].filter((k) => k.startsWith(u.searchParams.get('prefix'))).sort();
			const from = Number(u.searchParams.get('continuation-token') || 0);
			const page = keys.slice(from, from + 2);
			const more = from + 2 < keys.length;
			const xml = `<ListBucketResult>${page.map((k) => `<Contents><Key>${k.replace(/&/g, '&amp;')}</Key></Contents>`).join('')}<IsTruncated>${more}</IsTruncated>${more ? `<NextContinuationToken>${from + 2}</NextContinuationToken>` : ''}</ListBucketResult>`;
			return new Response(xml);
		}
		if (init.method === 'GET') return objects.has(key) ? new Response(objects.get(key)) : new Response('<Error><Code>NoSuchKey</Code></Error>', { status: 404 });
		if (init.method === 'PUT') {
			assert.equal(headers.get('if-none-match'), '*');
			if (objects.has(key)) return new Response('<Error><Code>PreconditionFailed</Code></Error>', { status: 412 });
			objects.set(key, new Uint8Array(init.body));
			return new Response('');
		}
		throw new Error(`no such call: ${init.method} ${url}`);
	};
	return { objects, calls, fetch };
}

test('an S3 vault: listed page by page under its prefix, wanted names got, bundles put never over one held', async () => {
	const endpoint = 'https://s3.example.test';
	const box = bucket(endpoint);
	for (const k of ['v/a&b.dmb', 'v/c.dmb', 'v/d.dmb', 'other/x.dmb']) box.objects.set(k, new Uint8Array([1]));
	const grant = { store: 's3', endpoint, region: 'auto', bucket: 'b', prefix: 'v/', access_key_id: 'AKID', secret_access_key: 'S', names_key: '00' };
	const sent = [];
	const run = async (argv, stdin) => {
		const act = argv.slice(2).join(' ');
		if (act === calls.vaultGrantArgv().join(' ')) return { code: 0, stdout: JSON.stringify(grant), stderr: '' };
		sent.push(JSON.parse(stdin));
		if (act === calls.vaultApplyArgv().join(' ')) return { code: 0, stdout: JSON.stringify({ want: sent.length === 1 ? ['c.dmb', 'gone.dmb'] : [] }), stderr: '' };
		const bytes = Buffer.from([2]).toString('base64');
		return { code: 0, stdout: JSON.stringify({ put: [{ name: 'e/new.dmb', bytes }, { name: 'd.dmb', bytes }], said: [] }), stderr: '' };
	};
	const put = await exchangeVault('datum', { run, fetch: box.fetch });
	// The listing is the prefix's alone, every page, names relative to it.
	assert.deepEqual(sent[0].listing, ['a&b.dmb', 'c.dmb', 'd.dmb']);
	assert.deepEqual(Object.keys(sent.at(-1).got), ['c.dmb']);
	assert.deepEqual(put, ['e/new.dmb', 'd.dmb']);
	assert.deepEqual([...box.objects.get('v/e/new.dmb')], [2]);
	// A name held stays as it was: the put's 412 is no failure.
	assert.deepEqual([...box.objects.get('v/d.dmb')], [1]);
});

test('an S3 listing that is no ListBucketResult fails the exchange, never reads as an empty vault', async () => {
	const grant = { store: 's3', endpoint: 'https://s3.example.test', region: 'auto', bucket: 'b', prefix: '', access_key_id: 'AKID', secret_access_key: 'S' };
	const run = async () => ({ code: 0, stdout: JSON.stringify(grant), stderr: '' });
	const fetch = async () => new Response('<html>a proxy</html>');
	await assert.rejects(exchangeVault('datum', { run, fetch }), /no ListBucketResult/);
});

/** A copy in a chain of its own that keeps a Dropbox grant and has pushed: `said` runs a command on it. */
async function connected(box) {
	const a = new Map(DB_FILES.map((file) => [file, new MemoryHandle()]));
	const said = (argv, stdin) => {
		const r = datum(a, argv, stdin);
		assert.equal(r.code, 0, r.stderr);
		return r.stdout;
	};
	said(calls.newInviteArgv());
	said(['occur', 'coffee', '-y']);
	said(calls.vaultKeepArgv(), grant('one'));
	await exchangeVault('datum', io(a, box));
	return { a, said };
}
const grant = (token, more) => JSON.stringify({ store: 'dropbox', client_id: 'k', refresh_token: token, account_id: 'dbid:a', scope: 's', ...more });

test('an expel ends no grant; one ended for every device is said, and a connect told it is dead shares a new one (da_7qwl86wl)', async () => {
	const box = dropbox();
	const { a, said } = await connected(box);
	const code = JSON.parse(said(calls.agentArgv({ level: 'full', write: true, label: 'bot' })).split('\n')[0]);
	assert.equal(code.vault.refresh_token, 'one', "the agent's code carries the person's grant");
	said(['sync', 'chain', 'expel', 'bot', '--yes']);
	said(['occur', 'tea', '-y']);
	assert.notEqual((await exchangeVault('datum', io(a, box))).length, 0);
	const forgot = JSON.parse(said(calls.vaultForgetArgv(true)));
	assert.deepEqual(forgot.end.map((g) => g.refresh_token), ['one']);
	for (const g of forgot.end) await endDropbox(g, box.fetch);
	assert.deepEqual([...box.ended], ['one']);
	assert.equal(JSON.parse(said(calls.vaultKeepArgv(), grant('two'))).unused, true, 'the chain still shares the dead one');
	const why = await exchangeVault('datum', io(a, box)).catch((e) => e.message);
	assert.equal(why, ENDED);
	assert.equal(JSON.parse(said(calls.vaultKeepArgv(), grant('two', { dead: true }))).unused, undefined);
	said(['occur', 'walk', '-y']);
	assert.notEqual((await exchangeVault('datum', io(a, box))).length, 0);
});

test('the page, which asks about the vault itself, is not told by an expel that it stays connected (da_7qwl86wl)', async () => {
	const { said } = await connected(dropbox());
	const bot = (label) => said(calls.agentArgv({ level: 'full', write: true, label }));
	bot('one');
	assert.match(said(['sync', 'chain', 'expel', 'one', '--yes']), /stays connected/);
	bot('two');
	assert.doesNotMatch(said(calls.expelArgv('two')), /vault/);
});

test('a key record deleted from Dropbox that this copy never had stops its push (da_7qwl86wl)', async () => {
	const box = dropbox();
	const { a, said } = await connected(box);
	const key = [...box.files.keys()].find((n) => n.includes('/keys/'));
	box.deleted.add(key);
	said(['occur', 'tea', '-y']);
	assert.notEqual((await exchangeVault('datum', io(a, box))).length, 0, 'one it holds hides nothing');
	box.deleted.add(key.replace(/[^/]*$/, `${'f'.repeat(64)}.json`));
	said(['occur', 'walk', '-y']);
	assert.deepEqual(await exchangeVault('datum', io(a, box)), []);
	assert.match(JSON.parse(said(calls.vaultArgv())).waits.join(), /a key record its folder names/);
});
