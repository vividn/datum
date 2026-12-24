// A full disk, in node, with the real CLI (da-qlu7).
//
// OPFS `write` throws `QuotaExceededError` when the origin's storage is
// full, and the shim let that unwind through the wasm import: the process
// trapped mid-write and SQLite never heard. `opfsDirectory` (#lib/wasiFs.ts)
// now hands SQLite a short write instead, which it reads as SQLITE_FULL.
// These hold that to what matters: the command fails cleanly, and the
// database the next command opens is the one from before.

import test, { describe } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { File as MemFile, OpenFile, WASI } from '../src/lib/vendor/browser_wasi_shim/index.js';
import { buffered, DB_FILES, MemoryHandle, opfsDirectory, Sink } from '../src/lib/wasiFs.ts';
import { exec } from './support/process.mjs';

const module = await WebAssembly.compile(await readFile(new URL('../src/lib/wasm/datum-cli.wasm', import.meta.url)));

/** Handles sharing one quota, as an origin's files do; `limit` is in bytes. */
function disk(fail = () => new DOMException('storage is full', 'QuotaExceededError'), firefox = false) {
	const quota = { limit: Infinity };
	const files = new Map(DB_FILES.map((name) => [name, null]));
	const used = () => [...files.values()].reduce((n, file) => n + file.getSize(), 0);
	class Quota extends MemoryHandle {
		write(buffer, { at = 0 } = {}) {
			if (used() + Math.max(0, at + buffer.byteLength - this.getSize()) > quota.limit) {
				if (firefox) return 0;
				throw fail();
			}
			return super.write(buffer, { at });
		}
		truncate(to) {
			if (used() + to - this.getSize() > quota.limit) throw firefox ? new DOMException('no space', 'NS_ERROR_FILE_NO_DEVICE_SPACE') : fail();
			super.truncate(to);
		}
	}
	for (const name of files.keys()) files.set(name, new Quota());
	// Written as the worker writes, held until a sync (da_1s22oxyu); `used` counts what the disk holds.
	return { handles: new Map([...files].map(([name, file]) => [name, buffered(file)])), quota, used };
}

/** `datum <argv>` against `handles`, as #lib/cli.ts runs it. */
function run(handles, argv, stdin = '') {
	const stdout = new Sink();
	const stderr = new Sink();
	const fds = [new OpenFile(new MemFile(new TextEncoder().encode(stdin))), stdout, stderr, opfsDirectory('/data', handles)];
	const vars = ['HOME=/data', 'DATUM_HOME=/data', 'DATUM_DB=/data/datum.db', 'TZ=UTC'];
	const wasi = new WASI(['datum', ...argv], vars, fds, { debug: false });
	const code = exec(module, wasi);
	return { code, stdout: stdout.text(), stderr: stderr.text() };
}

const ok = (result) => (assert.equal(result.code, 0, result.stderr), result);

describe('a full disk', () => {
	// Firefox 162 past its quota: a write writes 0 bytes, a truncate throws no QuotaExceededError (da_1s22oxyu).
	for (const firefox of [false, true]) test(`fails the write cleanly${firefox ? ', as Firefox says it' : ''}, and the next command finds the database from before`, () => {
		const { handles, quota, used } = disk(undefined, firefox);
		for (const time of ['0700', '0800', '0900']) ok(run(handles, ['occur', 'coffee', '-t', time]));
		const before = ok(run(handles, ['db', 'backup', '-'])).stdout.split('\n').slice(1).join('\n');
		const big = ['occur', 'note', `text=${'x'.repeat(200_000)}`, '-t', '1000'];

		// From no room at all up to room for it: that crosses the journal's
		// growth, and then the database's, whose rollback rewrites pages the
		// file already has.
		let failed = 0;
		for (let room = 0; ; room += 4096) {
			quota.limit = used() + room;
			const full = run(handles, big);
			if (full.code === 0) break;
			failed++;
			assert.equal(full.code, 1, `room ${room}: ${full.stderr}`);
			assert.match(full.stderr, /database or disk is full/, `room ${room}`);

			quota.limit = Infinity;
			ok(run(handles, ['check']));
			const after = ok(run(handles, ['db', 'backup', '-'])).stdout.split('\n').slice(1).join('\n');
			assert.equal(after, before, `room ${room}`);
		}
		assert.ok(failed > 1, `only ${failed} limits failed`);
	});

	// The quota has room, so a file grows, and the disk has none: only the sync meets it (da_1s22oxyu).
	test('met at a sync, whichever write it stops, fails cleanly, and a worker gone there leaves the database whole', () => {
		let left = Infinity;
		class Full extends MemoryHandle {
			write(buffer, options) {
				return left-- > 0 ? super.write(buffer, options) : 0;
			}
		}
		const raw = new Map(DB_FILES.map((name) => [name, new Full()]));
		const held = () => new Map([...raw].map(([name, file]) => [name, buffered(file)]));
		const rows = () => ok(run(held(), ['db', 'backup', '-'])).stdout.split('\n').slice(1).join('\n');
		const settle = (handles) => [...handles.values()].forEach((handle) => handle.flush());
		const seeded = held();
		for (const time of ['0700', '0800']) ok(run(seeded, ['occur', 'coffee', '-t', time]));
		settle(seeded);
		const before = rows();
		let failed = 0;
		const kept = [];
		for (let writes = 0; ; writes++) {
			const handles = held();
			left = writes;
			const full = run(handles, ['occur', 'note', `text=${'x'.repeat(50_000)}`, '-t', '1000']);
			let synced = true;
			try {
				settle(handles);
			} catch {
				synced = false;
			}
			left = Infinity;
			if (full.code === 0 && synced) break;
			failed++;
			if (full.code) assert.match(full.stderr, /disk/, `after ${writes} writes`);
			// `handles` is let go unwritten, as a worker that died leaves it.
			// Nothing of it, or, once the command has committed and a write after that is stopped, all of it.
			const now = rows();
			if (full.code) assert.equal(now, before, `after ${writes} writes`);
			else if (now !== before) kept.push(now.split('\n').length);
			ok(run(held(), ['check']));
		}
		assert.ok(failed > 3, `only ${failed} writes stopped`);
		const whole = rows().split('\n').length;
		assert.deepEqual(kept, kept.map(() => whole));
	});

	test('is the only thing taken for one: any other error still traps', () => {
		const { handles, quota, used } = disk(() => new TypeError('not a full disk'));
		ok(run(handles, ['occur', 'coffee', '-t', '0700']));
		quota.limit = used();
		assert.throws(() => run(handles, ['occur', 'note', `text=${'x'.repeat(10_000)}`]));
	});
});
