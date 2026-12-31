// Easy Sync's harness (da-6kpj5): a local iroh relay, and native CLI copies
// that sync through it. Hermetic — nothing reaches n0.
//
// The relay is iroh's own `iroh-relay` 1.3.0, the release n0 builds, pinned
// and sha256-checked into target/toolchains/ the way build-cli-wasm.mjs
// fetches its tools, and run in `--dev` mode (plain HTTP) on a port of its
// own per file, since files run side by side. A browser endpoint reaches it
// over a WebSocket; a native one is pointed at it by `DATUM_SYNC_RELAY`, and
// datum.day by `localStorage['datum.syncRelay']` (`relayed`).

import { execFile, execFileSync, spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import assert from 'node:assert/strict';
import { mkdtemp, rm } from 'node:fs/promises';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { verified } from '../../scripts/toolchain.mjs';
import { withApp } from './app.mjs';
import { until } from './until.mjs';

const repo = fileURLToPath(new URL('../../..', import.meta.url));

const RELAY = {
	url: 'https://github.com/n0-computer/iroh/releases/download/v1.3.0/iroh-relay-v1.3.0-x86_64-unknown-linux-musl.tar.gz',
	sha256: '677f4c62342a6ba8044459b5fd4302f2b1dcb8402542072e3a4ade5039bc0b9e',
	dir: 'iroh-relay-v1.3.0'
};

// The tarball comes through toolchain.mjs's `verified()` (da-or6gu), so a
// DATUM_TOOLCHAIN_CACHE holding it is read and nothing is fetched. A miss is
// tried five times, 10 s more apart each (100 s of waits), not `download()`'s
// eight (280 s): it runs in a `before()`, cut at test.mjs's 300 s, and on
// 2026-11-09 GitHub's release CDN answered 504 on and off from 05:15 UTC to past
// 07:45, so run 11181's eighth try never came and the hook failed as a timeout
// rather than naming the URL. `spec`, `toolchains`, `get` and `wait` are a
// test's to replace.
const RELAY_TRIES = 5;
export async function relayBinary({ spec = RELAY, toolchains = join(repo, 'target', 'toolchains'), get, wait } = {}) {
	const home = join(toolchains, spec.dir);
	const bin = join(home, 'iroh-relay');
	if (existsSync(bin)) return bin;
	mkdirSync(home, { recursive: true });
	const tarball = await verified(spec, { get, wait, tries: RELAY_TRIES });
	// Unpacked into a directory of this process's own and renamed into place:
	// files run side by side, and one spawning `bin` while another was still
	// writing it failed ETXTBSY (da-7yx6c). A rename is atomic, so `bin`
	// exists only once whole.
	const tmp = mkdtempSync(join(home, '.extract-'));
	try {
		execFileSync('tar', ['-xzf', '-', '-C', tmp], { input: tarball });
		renameSync(join(tmp, 'iroh-relay'), bin);
	} finally {
		rmSync(tmp, { recursive: true, force: true });
	}
	return bin;
}

// A child started here dies with this process (da-sfe2t). The relay and a
// long-running `datum` are stopped by an `after()`, and a run killed before it
// — a timeout, a cancelled job, a retired can — left them running under PID 1.
// Linux's parent-death signal does it, set by util-linux's `setpriv`, which
// then execs the command, so the pid is still the command's own. Where there
// is no `setpriv` there is no such signal, and `tied` is false.
export const tied = (() => {
	try {
		execFileSync('setpriv', ['--pdeathsig', 'KILL', '--', 'true'], { stdio: 'ignore' });
		return true;
	} catch {
		return false;
	}
})();
const tie = (bin, argv) => (tied ? ['setpriv', ['--pdeathsig', 'KILL', '--', bin, ...argv]] : [bin, argv]);

export function freePort() {
	return new Promise((resolve, reject) => {
		const s = createServer().listen(0, '127.0.0.1', () => {
			const { port } = s.address();
			s.close(() => resolve(port));
		});
		s.on('error', reject);
	});
}

/**
 * A relay of this file's own: `{ url, pid, stop }`, at `port` when given (a test bringing it up late), taking only
 * those who bring `token` when given, which its `url` then carries.
 */
export async function startRelay(port, token) {
	const bin = await relayBinary();
	const dir = await mkdtemp(join(tmpdir(), 'datum-relay-'));
	port ??= await freePort();
	const config = join(dir, 'relay.toml');
	writeFileSync(config, `http_bind_addr = "127.0.0.1:${port}"\nenable_metrics = false\n${token ? `access.shared_token = ["${token}"]\n` : ''}`);
	const proc = spawn(...tie(bin, ['--dev', '--config-path', config]), { stdio: 'ignore' });
	const url = `http://127.0.0.1:${port}${token ? `/?token=${token}` : ''}`;
	await until(() => fetch(url).then(() => true, () => false), Boolean);
	return {
		url,
		pid: proc.pid,
		async stop() {
			proc.kill();
			await rm(dir, { recursive: true, force: true });
		}
	};
}

/** `withApp`'s `prepare` for an app that syncs through `relay`. */
export const relayed = (relay) => (context) =>
	context.addInitScript((url) => localStorage.setItem('datum.syncRelay', url), relay.url);

/**
 * The native `datum` a sync test pairs with: this tree's debug build first,
 * which CI's cargo step has just made — a release build left from another
 * day would test another day's CLI.
 */
function datumBinary() {
	if (process.env.DATUM_BIN) return process.env.DATUM_BIN;
	// Where `cargo build` put it: CARGO_TARGET_DIR, relative to the repo root
	// when relative, as mq-check runs cargo there (da-0cdib).
	const target = resolve(repo, process.env.CARGO_TARGET_DIR || 'target');
	for (const profile of ['debug', 'release']) {
		const candidate = join(target, profile, 'datum');
		if (existsSync(candidate)) return candidate;
	}
	throw new Error('no `datum` binary found — run `cargo build -p datum-cli` or set DATUM_BIN');
}

/**
 * A native copy of a database, on `relay`. `run(argv, stdin, env)` resolves
 * to its `{ code, stdout, stderr }`; `spawn(argv, env)` starts a long-running one
 * (`sync run`, `sync chain invite`) and collects what it prints; `count(field)`
 * is how many entries of `field` it holds; `close` stops every process and
 * removes the copy.
 */
/**
 * `withApp` on the wall clock, for a test that syncs with a native copy
 * (da-ns8dq). A native copy runs on the real clock, and a copy holds an op
 * more than five minutes ahead of its own until its clock catches up: an
 * app held at `HELD_AT` would hold every op a native copy sent it, or the
 * copy every op the app sent, but in the minutes around 15:00.
 */
export const withWallClock = (body, opts = {}) => withApp(body, { clock: null, ...opts });

export async function nativeCopy(relay) {
	const bin = datumBinary();
	const home = await mkdtemp(join(tmpdir(), 'datum-native-'));
	const env = {
		...process.env,
		HOME: home,
		DATUM_HOME: home,
		DATUM_DB: join(home, 'datum.db'),
		DATUM_SYNC_RELAY: relay.url,
		// Loopback alone, not every address (da_i4fug3am); with no relay, unset: a bind alone reaches none.
		DATUM_SYNC_BIND: relay.url && '127.0.0.1:0',
		DATUM_SYNC_NO_DAEMON: '1',
		DATUM_SYNC_TIMEOUT_S: '20',
		TZ: 'UTC',
		NO_COLOR: '1'
	};
	const running = new Set();
	const self = {
		/** Its data directory, `DATUM_HOME`. */
		home,
		run: (argv, stdin, more = {}) =>
			new Promise((resolve) => {
				// `maxBuffer`: execFile's 1 MiB cut a `tail --json` of thousands of rows short.
				const child = execFile(...tie(bin, argv), { env: { ...env, ...more }, encoding: 'utf8', maxBuffer: 1 << 28 }, (e, stdout, stderr) =>
					resolve({ code: e ? (e.code ?? 1) : 0, stdout: stdout.trim(), stderr: stderr.trim() })
				);
				// A command that exits before reading its stdin (most do: `count`,
				// `status`) closes the pipe under this write. Its exit code is the
				// answer, so the EPIPE is not an error, and unheard it would throw.
				child.stdin.on('error', () => {});
				child.stdin.end(stdin ?? '');
			}),
		spawn(argv, more = {}) {
			const child = spawn(...tie(bin, argv), { env: { ...env, ...more }, stdio: ['ignore', 'pipe', 'pipe'] });
			const out = { stdout: '', stderr: '', child };
			child.stdout.on('data', (d) => (out.stdout += d));
			child.stderr.on('data', (d) => (out.stderr += d));
			running.add(child);
			child.on('exit', () => running.delete(child));
			return out;
		},
		count: async (field) => Number((await self.run(['count', field])).stdout),
		verify: async () => (await self.run(['sync', 'pipe', 'verify'])).stdout,
		async close() {
			for (const child of running) child.kill();
			await rm(home, { recursive: true, force: true });
		}
	};
	return self;
}

/**
 * Pair the browser tab `app` with `native` through a sync chain, as `datum
 * sync chain invite` and `join` do — the native copy inviting, which starts an
 * open chain, the page redeeming — and return the page's report of that
 * first sync.
 */
export async function pairWith(app, native) {
	const serving = native.spawn(['sync', 'chain', 'invite']);
	const said = await until(() => /datum sync chain join '([^']+)'/.exec(serving.stdout), Boolean);
	return app.page.evaluate((t) => window.datum.sync.connect('datum', t), said[1]);
}

/** A tab's `sync pipe verify`. */
export const verifyOf = async (app) => (await app.run(['sync', 'pipe', 'verify'])).stdout;

/** How many entries of `field` a tab's database holds. */
export const countOf = async (app, field) => Number((await app.run(['count', field])).stdout);

/** The databases whose sync `app`'s tab leads. */
export const leadsOf = (app) => app.page.evaluate(() => window.datum.sync.leads());

/**
 * A tab and one more on its database, paired with a running native copy (or
 * none), for the several-tabs files (`sync-tabs*.test.mjs`).
 */
export async function withTabs(relay, fn, { peer = true } = {}) {
	const native = peer ? await nativeCopy(relay) : null;
	try {
		await withWallClock(
			async (first) => {
				await first.declare('burst');
				if (native) {
					assert.equal((await pairWith(first, native)).verified, true);
					native.spawn(['sync', 'run']);
				}
				const second = await first.newTab();
				await fn(first, second, native);
			},
			{ prepare: relayed(relay) }
		);
	} finally {
		await native?.close();
	}
}

/** A backup of `n` entries over five years: a dot, a state, a block's ends, some with data. */
export function backup(n) {
	const at = (ms) => new Date(ms).toISOString().replace(/\.\d+Z$/, 'Z');
	const hash = (s) => createHash('sha256').update(s).digest('hex');
	const start = Date.UTC(2021, 9, 1);
	const step = Math.floor((5 * 365 * 864e5) / n);
	const header = { type: 'daydumb_backup', schema_version: 53, backup_time: at(start), source_db: 'generated', entry_count: n };
	const lines = [JSON.stringify(header)];
	for (let i = 0; i < n; i++) {
		const t = at(start + i * step);
		const kind = i % 3;
		const field = ['tea', 'mood', 'work'][kind];
		lines.push(
			JSON.stringify({
				hid: hash(`hid${i}`).slice(0, 12),
				slug: `${field}:${t.replace('Z', '.000Z')}`,
				content_hash: hash(`c${i}`),
				field,
				verb: kind === 0 ? 'point-switch' : 'switch',
				state: kind === 0 ? null : kind === 1 ? ['happy', 'calm', 'tired'][i % 3] : i % 2 === 0,
				dur: kind === 0 ? 'MOMENT' : null,
				following_state: kind === 0 ? 'TRACKED' : null,
				data: i % 7 === 0 ? { note: `entry ${i}`, cups: i % 4 } : null,
				at: { utc: t, offset_minutes: 0, timezone: 'UTC' },
				create_time: t,
				modify_time: t,
				client_id: '01M4BPEA25C60PADHYSC9J53NP',
				id_structure: '%at%',
				raw_input: `generated ${i}`,
				parser_version: 2
			})
		);
	}
	return lines.join('\n') + '\n';
}

/** `db`'s `sync status` made unreadable on `page`, as a runner answering with an error, until `window.__unread` is false (da_a4w01ldx). */
export const statusUnread = (page, db) =>
	page.evaluate((db) => {
		window.__unread = true;
		const previous = window.datum.setRunner(async (argv, ...rest) =>
			window.__unread && argv.includes(db) && argv.join(' ').includes('sync status') ? { argv, code: 1, stdout: '', stderr: 'error: no such luck' } : previous(argv, ...rest)
		);
	}, db);
