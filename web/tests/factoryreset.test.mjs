// Settings' «Factory reset…» (da_ojmb8d8s): one dialog naming each database,
// its entries and its chain, and the sign-out; then each chain left, told
// cleanly or forced, and everything datum.day keeps here gone, the page a
// first visit again.

import test, { after, before } from 'node:test';
import assert from 'node:assert/strict';
import { ready, startApp, stopApp } from './support/app.mjs';
import { nativeCopy, pairWith, relayed, startRelay, statusUnread, withWallClock } from './support/sync.mjs';
import { DESKTOP, cli } from './support/syncactions.mjs';
import { until } from './support/until.mjs';
import { settingsDoor } from './support/layout.mjs';

let relay;
before(async () => {
	await startApp();
	relay = await startRelay();
});
after(async () => {
	await relay?.stop();
	await stopApp();
});

const DIALOG = 'dialog.confirm';
const rootNames = (page) => page.evaluate(() => window.datum.shell.rootTabs(window.datum.layout.current()).map((t) => t.layout));
const files = (page) =>
	page.evaluate(async () => {
		const dir = await (await navigator.storage.getDirectory()).getDirectoryHandle('datum-cli', { create: true });
		const names = [];
		for await (const name of dir.keys()) names.push(name);
		return names;
	});

/** Press «Factory reset…», answer the first dialog, and return both dialogs' words; the page is a fresh boot after. */
async function reset(page) {
	await settingsDoor(page);
	await page.locator('button[data-setting="reset"]').click();
	const dialog = page.locator(DIALOG);
	const asked = await dialog.innerText();
	await dialog.locator('input').fill('reset');
	await dialog.getByRole('button', { name: 'Reset everything' }).click();
	const done = dialog.getByRole('button', { name: 'delete everything' });
	await done.waitFor({ timeout: 60_000 });
	const said = await dialog.innerText();
	const loaded = page.waitForEvent('load', { timeout: 60_000 });
	await done.click();
	await loaded;
	await ready(page);
	return { asked, said };
}

test('a reset leaves the chain the peer hears of, signs out, deletes both databases, and opens on the welcome', async () => {
	const native = await nativeCopy(relay);
	try {
		await withWallClock(
			async (app) => {
				const { page } = app;
				await pairWith(app, native);
				native.spawn(['sync', 'run']);
				const me = JSON.parse(await cli(app, ['sync', 'status', '--json'])).this.endpoint;
				await cli(app, ['occur', 'coffee']);
				await cli(app, ['--db', 'other', 'occur', 'tea']);
				await page.evaluate(() => localStorage.setItem('datum.account', JSON.stringify({ held: '{}', key: 'ed25519:00' })));
				await page.evaluate(() => window.datum.shell.open('main'));
				await app.goto('/');

				const { asked, said } = await reset(page);
				for (const fact of [/^Reset datum\.day in this browser/, /datum: \d+ entr.*leaves sync chain/, /other: 1 entry, deleted\n/, /your account: signed out/, /WARNING: 1 entry is not synced and will be lost/])
					assert.match(asked, fact);
				assert.match(said, /datum: left its chain cleanly/);

				assert.ok(!(await files(page)).some((f) => f.startsWith('other.db')));
				assert.doesNotMatch(await cli(app, ['tail']), /coffee/);
				assert.equal(await page.evaluate(() => localStorage.getItem('datum.account')), null);
				assert.deepEqual(await rootNames(page), ['welcome', 'fieldlist', 'collect', 'analyze', 'sync']);
				const { members } = JSON.parse((await native.run(['sync', 'chain', 'list', '--json'])).stdout);
				assert.ok(members.find((m) => m.endpoint === me).left);
			},
			{ prepare: relayed(relay), viewport: DESKTOP, home: null, syncTimeout: 20 }
		);
	} finally {
		await native.close();
	}
});

test('a reset whose only peer is offline leaves its chain forced, and does not wait on it', async () => {
	const native = await nativeCopy(relay);
	try {
		await withWallClock(
			async (app) => {
				const { page } = app;
				const serving = native.spawn(['sync', 'chain', 'invite']);
				const ticket = (await until(() => /datum sync chain join '([^']+)'/.exec(serving.stdout), Boolean))[1];
				await page.evaluate((t) => window.datum.sync.connect('datum', t), ticket);
				serving.child.kill();
				await until(() => serving.child.exitCode !== null || serving.child.signalCode !== null, Boolean);
				await cli(app, ['occur', 'coffee']);

				const { said } = await reset(page);
				assert.match(said, /datum: left its chain, forced: no device of it was reached/);
				assert.doesNotMatch(await cli(app, ['tail']), /coffee/);
			},
			{ prepare: relayed(relay), viewport: DESKTOP, home: null }
		);
	} finally {
		await native.close();
	}
});

/** Open Settings and answer the first dialog; the reset then goes on by itself. */
async function begin(page, before = async () => {}) {
	await settingsDoor(page);
	await page.locator('button[data-setting="reset"]').click();
	const dialog = page.locator(DIALOG);
	await dialog.locator('input').fill('reset');
	await before();
	await dialog.getByRole('button', { name: 'Reset everything' }).click();
}

test('a reset whose CLI never answers says what it is doing, and ends in an error naming what was not deleted (da_fxx3ky6v)', async () => {
	const native = await nativeCopy(relay);
	try {
		await withWallClock(
			async (app) => {
				const { page } = app;
				const serving = native.spawn(['sync', 'chain', 'invite']);
				const ticket = (await until(() => /datum sync chain join '([^']+)'/.exec(serving.stdout), Boolean))[1];
				await page.evaluate((t) => window.datum.sync.connect('datum', t), ticket);
				serving.child.kill();
				await cli(app, ['occur', 'coffee']);

				// The files held for good, as a worker that never lets go: every command waits.
				await begin(page, () => page.evaluate(() => void navigator.locks.request('datum-cli-files', () => new Promise(() => {}))));
				await until(() => page.locator('.reset [role="status"]').innerText(), (s) => /Leaving datum's sync chain/.test(s));
				const dialog = page.locator(DIALOG);
				const anyway = dialog.getByRole('button', { name: 'delete anyway' });
				await anyway.waitFor({ timeout: 30_000 });
				assert.match(await dialog.innerText(), /datum: could not leave its chain: no answer in \d+ s/);
				await anyway.click();
				const failed = page.locator('.reset .failure');
				await failed.waitFor({ timeout: 30_000 });
				assert.match(await failed.innerText(), /The reset stopped, nothing deleted/);
				assert.ok((await files(page)).includes('datum.db'));
			},
			{ prepare: relayed(relay), viewport: DESKTOP, home: null }
		);
	} finally {
		await native.close();
	}
});

test('a reset with no chain asks once, deletes everything and opens on the welcome (da_fxx3ky6v)', async () => {
	await withWallClock(
		async (app) => {
			const { page } = app;
			await cli(app, ['occur', 'coffee']);
			await cli(app, ['--db', 'other', 'occur', 'tea']);
			const loaded = page.waitForEvent('load', { timeout: 60_000 });
			await begin(page);
			await loaded;
			await ready(page);
			assert.ok(!(await files(page)).some((f) => f.startsWith('other.db')));
			assert.doesNotMatch(await cli(app, ['tail']), /coffee/);
			assert.deepEqual(await rootNames(page), ['welcome', 'fieldlist', 'collect', 'analyze', 'sync']);
		},
		{ viewport: DESKTOP, home: null }
	);
});

test('a reset says of a database whose sync status cannot be read just that, never that it is not synced, and leaves its chain once it can be (da_a4w01ldx)', async () => {
	await withWallClock(
		async (app) => {
			const { page } = app;
			await cli(app, ['--db', 'work', 'occur', 'coffee']);
			await cli(app, ['--db', 'work', 'sync', 'new-invite', '--expires', '1d']);
			await cli(app, ['--db', 'other', 'occur', 'tea']);
			await statusUnread(page, 'work');
			let asked;
			const dialog = page.locator(DIALOG);
			await begin(page, async () => (asked = await dialog.innerText()));
			assert.match(asked, /work: \d+ entr\w+, deleted; couldn’t read its sync state: .*no such luck/);
			assert.match(asked, /WARNING: work may not be synced/);
			// `other`'s alone.
			assert.match(asked, /WARNING: 1 entry is not synced/);
			await dialog.getByRole('button', { name: 'delete anyway' }).waitFor({ timeout: 60_000 });
			assert.match(await dialog.innerText(), /work: could not leave any sync chain it is in, its sync state unread: .*no such luck/);
			await dialog.getByRole('button', { name: 'keep the data' }).click();
			await dialog.waitFor({ state: 'detached' });

			// Unread as it is asked, and readable once it leaves.
			await begin(page, () => page.evaluate(() => (window.__unread = false)));
			await dialog.getByRole('button', { name: 'delete everything' }).waitFor({ timeout: 60_000 });
			assert.match(await dialog.innerText(), /work: left its chain/);
			await dialog.getByRole('button', { name: 'keep the data' }).click();
		},
		{ viewport: DESKTOP, home: null }
	);
});

/** What this browser keeps by key, and the CLI's scrollback and history as the store has them. */
const kept = (page) =>
	page.evaluate(() => ({
		keys: Object.keys(localStorage).sort(),
		cli: Object.keys(localStorage)
			.filter((k) => k.startsWith('datum.repl.v1'))
			.flatMap((k) => Object.values(JSON.parse(localStorage.getItem(k))).flat())
	}));

/** `kept` once the boot has written its last key, which it does after the page is ready. */
const booted = (page) => until(() => kept(page), ({ keys }) => keys.includes('datum.layout.saves.v1.datum'));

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
	await until(() => kept(page), ({ cli }) => cli.includes(line));
}

for (const tabs of [1, 2])
	test(`a reset with ${tabs === 1 ? 'one tab' : 'two tabs'} open leaves no scrollback, no history and only a first visit's keys in every tab (da_pbub977r)`, async () => {
		await withWallClock(
			async (app) => {
				const { page } = app;
				const first = (await booted(page)).keys;
				const clientId = await page.evaluate(() => localStorage.getItem('datum-client-id'));
				await typed(page, 'occur coffee');
				await typed(page, 'occur tea');
				const pages = [page];
				if (tabs === 2) {
					const other = await page.context().newPage();
					await other.goto(new URL('/?db=other', page.url()).href);
					await ready(other);
					await typed(other, 'occur water');
					await other.evaluate(() => sessionStorage.setItem('mark', 'old'));
					pages.push(other);
				}
				await page.bringToFront();
				const loaded = Promise.all(pages.map((p) => p.waitForEvent('load', { timeout: 60_000 })));
				await begin(page);
				await loaded;
				for (const p of pages) {
					await p.bringToFront();
					await ready(p);
					assert.equal(new URL(p.url()).search, '');
					assert.equal(await p.evaluate(() => sessionStorage.getItem('mark')), null);
				}
				const now = await booted(page);
				assert.deepEqual(now.cli, []);
				assert.deepEqual(now.keys, first);
				assert.notEqual(await page.evaluate(() => localStorage.getItem('datum-client-id')), clientId);
				assert.ok(!(await files(page)).some((f) => f.startsWith('other.db')));
				for (const p of pages) {
					await p.bringToFront();
					const input = await box(p);
					await input.press('ArrowUp');
					assert.equal(await input.inputValue(), '');
				}
			},
			{ viewport: DESKTOP, home: null }
		);
	});
