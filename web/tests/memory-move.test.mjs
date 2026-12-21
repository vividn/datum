// A tab whose database fell to memory keeps going back for the file, and
// moves what was logged in memory into it once it opens (da-lwz1m).
//
// vividn, 2026-12-02: «keep retrying memory is a dangerous place for data to
// live». A file still held by another handle is waited on for 5 s and then
// given up (da-lkhwp): the tab is in memory, and says so over the bar. From
// there it tries again every few seconds, outside the queue, and when it gets
// the file moves every entry across (`db backup - --current` and `db ops export` out of
// memory, `db restore - --merge` into the file, hids and history kept), says
// so, and is on the file. A move
// that cannot complete leaves memory the database and says why.
//
// The holder is a handle taken outside the lock from another page of the
// origin, as in reload-held.test.mjs. CI launches chromium only; the webkit
// leg runs where webkit is, and is skipped elsewhere with the reason.

import test, { after, before } from 'node:test';
import assert from 'node:assert/strict';
import { chromium, devices, webkit } from 'playwright';
import { inWorker, startApp, stopApp, withApp } from './support/app.mjs';
import { until } from './support/until.mjs';

async function launchable(engine) {
	try {
		const browser = await engine.launch();
		await browser.close();
		return true;
	} catch {
		return false;
	}
}

before(startApp);
after(stopApp);

/** The longest from the file's release to the tab on it: a try every 4 s at most, half a second each. */
const MOVES_WITHIN_MS = 8000;

/** Take a handle on `datum.db` from another page, outside the lock; resolves to what lets it go. */
async function holdFile(app) {
	const holder = await app.page.context().newPage();
	await holder.goto(new URL('/llms.txt', app.page.url()).href);
	const held = await holder.evaluate(async () => {
		const source = `onmessage = async (e) => {
			if (e.data === 'go') { self.handle.close(); return postMessage('gone'); }
			const dir = await (await navigator.storage.getDirectory()).getDirectoryHandle('datum-cli');
			self.handle = await (await dir.getFileHandle('datum.db')).createSyncAccessHandle();
			postMessage('held');
		}`;
		window.holder = new Worker(URL.createObjectURL(new Blob([source], { type: 'text/javascript' })));
		return new Promise((resolve) => {
			window.holder.onmessage = (e) => resolve(e.data);
			window.holder.postMessage('take');
		});
	});
	assert.equal(held, 'held');
	return async () => {
		await holder.evaluate(
			() =>
				new Promise((resolve) => {
					window.holder.onmessage = resolve;
					window.holder.postMessage('go');
				})
		);
		await holder.close();
	};
}

const line = (app, kind) => app.page.locator(`.prompt-bar .${kind}`);

for (const engine of [webkit, chromium]) {
	test(`${engine.name()}: a tab in memory moves what was logged there into the file once it frees, and a reload keeps it`, async (t) => {
		if (!(await launchable(engine))) return t.skip(`${engine.name()} cannot be launched here`);
		await withApp(
			async (app) => {
				// One entry on the file before, which the move must leave.
				assert.equal((await app.run(['occur', 'coffee', '-y', '-t', '0600'])).code, 0);
				const before = (await app.entries()).map((e) => e.hid);

				const free = await holdFile(app);
				// Held past the 5 s a load waits: the tab falls to memory, and says so.
				await app.reload();
				assert.match(await line(app, 'unsaved').innerText(), /\bmemory\b/);
				await app.page.keyboard.press('Escape');
				for (const time of ['0700', '0800']) {
					const typed = await app.run(['occur', 'coffee', '-y', '-t', time]);
					assert.equal(typed.code, 0, typed.stderr);
				}
				const typed = (await app.entries()).map((e) => e.hid);
				assert.equal(typed.length, 2, 'memory holds the two logged there, and not the file');
				// One edited twice there, whose history moves with it (da-fx82w).
				const [edited] = typed;
				for (const n of ['2', '3']) {
					const update = await app.run(['update', edited, `n=${n}`]);
					assert.equal(update.code, 0, update.stderr);
				}

				const freed = Date.now();
				await free();
				await line(app, 'moved').waitFor({ timeout: MOVES_WITHIN_MS });
				t.diagnostic(`on the file ${Date.now() - freed} ms after it freed`);
				assert.equal(await line(app, 'unsaved').count(), 0);
				assert.deepEqual((await app.entries()).map((e) => e.hid).sort(), [...before, ...typed].sort());

				// The read only the file answers.
				await app.reload();
				assert.equal(await line(app, 'unsaved').count(), 0);
				assert.deepEqual((await app.entries()).map((e) => e.hid).sort(), [...before, ...typed].sort());
				const history = await app.run(['history', edited, '--json']);
				assert.equal(JSON.parse(history.stdout).length, 3, history.stdout);
			},
			{ engine, device: devices['iPhone SE'] }
		);
	});
}

/**
 * The file refused until `opens` (epoch ms on the wall clock: the worker's
 * `Date` is held), then opened, its writes failing until `writes`. Absolute,
 * so the reload at the end runs on the real file.
 */
const opensThenFails = (opens, writes) => `
	const now = () => performance.timeOrigin + performance.now();
	const open = FileSystemFileHandle.prototype.createSyncAccessHandle;
	FileSystemFileHandle.prototype.createSyncAccessHandle = function (...args) {
		if (now() < ${opens}) return Promise.reject(new DOMException('not yet', 'SecurityError'));
		return open.apply(this, args);
	};
	const write = FileSystemSyncAccessHandle.prototype.write;
	FileSystemSyncAccessHandle.prototype.write = function (...args) {
		if (now() < ${writes}) throw new DOMException('the disk is full', 'QuotaExceededError');
		return write.apply(this, args);
	};
`;

test('a move that cannot complete keeps every entry in memory, says why, and moves them once it can', async () => {
	const opens = Date.now() + 5000;
	const writes = opens + 6000;
	await withApp(
		async (app) => {
			assert.match(await line(app, 'unsaved').innerText(), /\bmemory\b/);
			for (const time of ['0700', '0800']) {
				const typed = await app.run(['occur', 'coffee', '-y', '-t', time]);
				assert.equal(typed.code, 0, typed.stderr);
			}
			const typed = (await app.entries()).map((e) => e.hid).sort();

			// The file opens and the move fails: memory keeps both, and the line says so.
			await until(
				() => line(app, 'unsaved').innerText(),
				(text) => /\bfailed\b/.test(text),
				writes - Date.now()
			);
			assert.deepEqual((await app.entries()).map((e) => e.hid).sort(), typed);

			// The writes land again: the next try moves them.
			await line(app, 'moved').waitFor({ timeout: writes - Date.now() + MOVES_WITHIN_MS });
			await app.reload();
			assert.equal(await line(app, 'unsaved').count(), 0);
			assert.deepEqual((await app.entries()).map((e) => e.hid).sort(), typed);
		},
		{ prepare: inWorker(opensThenFails(opens, writes)) }
	);
});
