// The CLI's filesystem under WASI: one preopened directory whose database
// files are OPFS sync access handles (da-1vat).
//
// The shim ships an OPFS *file* (`SyncOPFSFile`) but no OPFS directory, and
// SQLite needs a directory: in rollback-journal mode — the only mode it has
// on WASI, which compiles WAL out — it creates `datum.db-journal` at the
// start of every write transaction and deletes it at commit. A sync access
// handle can be neither created nor deleted synchronously, and WASI calls
// are synchronous, so the worker opens a handle for every file SQLite will
// touch before the process starts, and this directory maps onto them:
//
//   a zero-length file reads as absent
//   creating it truncates the handle and makes it present
//   deleting it truncates the handle to zero
//
// So a journal left behind by a tab that died mid-write is still there, and
// non-empty, for the next process — which is what lets SQLite roll it back.
// It takes no lock to do it: the CLI opens through SQLite's `unix-none` VFS
// (`Db::choose_vfs`, da-dfmg8), since the handles already keep processes apart.
//
// Every other path lives in memory for the length of one process: anything
// datum writes under HOME — except a backup it leaves beside the database (`KEPT`), which the worker keeps in OPFS once the
// process is over (`unkept`), and whose kept copies are handles here too.
//
// The process's own stdout and stderr are here too (`Sink`), for the same
// reason the directory is: what the shim ships grows by copying itself.

import { Directory, Fd, File, PreopenDirectory, SyncOPFSFile, wasi, type Inode } from './vendor/browser_wasi_shim/index.js';
import type { IoMs, Stage } from './dbProtocol.js';

/**
 * The databases that persist before any command has named another: the
 * user's, and `_internal` — the app's own datum database, which holds the
 * saved layouts (da-wpgy).
 *
 * A page opened on `?db=<name>` (da-vk1x) runs every command with that
 * name's `--db`, and the worker persists whatever a command names: #lib/cli
 * keeps the list this seeds and opens a file for each. A `--db` that is a
 * PATH rather than a name still lives in memory for one process, as every
 * other file here does — there is no filesystem out there for it to be a
 * path into.
 */
export const DATABASES = ['datum', '_internal'];

/** Every file SQLite keeps for `dbs` in rollback-journal mode. */
export const dbFiles = (dbs: readonly string[]): string[] =>
	dbs.flatMap((db) => [`${db}.db`, `${db}.db-journal`]);

/** Those files for the databases that are always open. */
export const DB_FILES = dbFiles(DATABASES);

/**
 * A schema upgrade's first file: `Db::migrate` snapshots the database to
 * `<db>.pre-v<from>-to-v<to>-<stamp>.bak` before it changes anything
 * (`backup_before_migration`), `.bak.partial` until it is whole, so its creation is the upgrade beginning.
 */
export const PRE_MIGRATION = /\.pre-v\d+-to-v\d+-[^/]*\.bak(?:\.partial)?$/;

/**
 * What datum leaves beside a database to be kept: a pre-migration snapshot,
 * what a chain restore's or purge's wipe took from this copy, `<db>.wiped-<stamp>.jsonl`
 * (`keep_what_was_here`, da-uk23v, da-acwey), which `db restore <it> --merge` brings back,
 * and the backup a chain purge's ordering copy writes, `<db>.purge-<stamp>.jsonl.gz`
 * (`wipe_backup`, da-459uh).
 */
export const KEPT = new RegExp(`${PRE_MIGRATION.source}|\\.wiped-[^/]*\\.jsonl$|\\.purge-[^/]*\\.jsonl\\.gz$`);

let upgradeHeard: (() => void) | undefined;

/**
 * Hear every schema upgrade as it begins (da-bhudz): it runs inside
 * whichever command opens the database first after a deploy, and can hold
 * that command for a minute on a big history. The CLI's own «note:
 * database schema migrated» is printed only once it is over.
 */
export const onUpgrade = (heard: () => void) => (upgradeHeard = heard);

/** The part of `FileSystemSyncAccessHandle` the shim uses. */
export type Handle = ConstructorParameters<typeof SyncOPFSFile>[0];

/**
 * `name`, preopened, with `handles` as the files SQLite creates and deletes
 * — and, given a `stage`, its files in a `stage` directory beside them.
 *
 * Each file is the inode `inodes` holds for it, pointed at its handle here:
 * a descriptor an instance kept open from an earlier burst reads and writes
 * this burst's handle (#lib/instance.ts, da-jm4sv).
 */
export function opfsDirectory(
	name: string,
	handles: Map<string, Handle>,
	stage?: Stage,
	inodes = new Map<string, SyncOPFSFile>()
): PreopenDirectory & { moved: [string, string][]; left: Set<Handle> } {
	const inode = (file: string, handle: Handle) => {
		const opfs = inodes.get(file) ?? new SyncedFile(handle);
		opfs.handle = handle;
		inodes.set(file, opfs);
		return opfs;
	};
	const backed = new Map([...handles].map(([file, handle]) => [file, inode(file, quotaAware(handle))]));

	class Contents extends Map<string, Inode> {
		delete(file: string): boolean {
			const opfs = backed.get(file);
			if (opfs && this.get(file) === opfs) opfs.handle.truncate(0);
			return super.delete(file);
		}

		/** `file` out of the directory, its handle as it was. */
		detach(file: string): boolean {
			return super.delete(file);
		}
	}

	class OpfsDirectory extends Directory {
		create_entry_for_path(path: string, isDir: boolean) {
			if (PRE_MIGRATION.test(path)) upgradeHeard?.();
			const opfs = backed.get(path);
			// A backup grows by doubling, not by a copy per page (`File`'s
			// way), and is a handle for `unkept` to hand to OPFS (da-hse93).
			if (!opfs && !isDir && KEPT.test(path) && !path.includes('/')) {
				const backup = new SyncOPFSFile(new MemoryHandle());
				this.contents.set(path, backup);
				return { ret: wasi.ERRNO_SUCCESS, entry: backup as Inode };
			}
			if (!opfs || isDir) return super.create_entry_for_path(path, isDir);
			opfs.handle.truncate(0);
			this.contents.set(path, opfs);
			return { ret: wasi.ERRNO_SUCCESS, entry: opfs as Inode };
		}
	}

	/**
	 * A rename is an unlink and then a link (the shim's `path_rename`), and a
	 * handle cannot change its name. So a file with one leaves the directory
	 * with its handle as it was, `left` until the process is over, and its
	 * bytes are copied into the new name's handle where there is one, and into
	 * memory otherwise, for `keep` to write to OPFS. The worker empties what
	 * was left only once every copy is kept (`exec`), so a rename that could
	 * not be kept loses nothing (da-rktt6). A database moved so is in `moved`,
	 * by name.
	 */
	class OpfsPreopen extends PreopenDirectory {
		moved: [string, string][] = [];
		left = new Set<Handle>();
		private leaving = '';

		path_unlink(path: string) {
			const opfs = backed.get(path);
			if (!opfs || this.dir.contents.get(path) !== opfs) return super.path_unlink(path);
			(this.dir.contents as Contents).detach(path);
			this.left.add(opfs.handle);
			this.leaving = path;
			return { ret: wasi.ERRNO_SUCCESS, inode_obj: opfs as Inode };
		}

		path_link(path: string, inode: Inode, allowDir: boolean) {
			const leaving = this.leaving;
			this.leaving = '';
			const opfs = backed.get(path);
			if (inode === opfs) this.left.delete(opfs.handle);
			else if (inode instanceof SyncOPFSFile && (opfs || this.left.has(inode.handle))) {
				const bytes = new Uint8Array(inode.handle.getSize());
				inode.handle.read(bytes, { at: 0 });
				// Emptied before it is written: a database there was refused
				// unless empty (`refuse_unless_empty`, rename.rs), so a short
				// write loses nothing. Keep it so if the order changes.
				const into = opfs?.handle ?? new MemoryHandle();
				into.truncate(0);
				if (into.write(bytes, { at: 0 }) !== bytes.length) return wasi.ERRNO_NOSPC;
				inode = opfs ?? new SyncOPFSFile(into);
			}
			const ret = super.path_link(path, inode, allowDir);
			const [from, to] = [leaving, path].map((file) => /^[^/]+\.db$/.exec(file) && file.slice(0, -3));
			if (ret === wasi.ERRNO_SUCCESS && from && to && from !== to) this.moved.push([from, to]);
			return ret;
		}
	}

	const preopen = new OpfsPreopen(name, new Map());
	const files: [string, Inode][] = [...backed].filter(([, opfs]) => opfs.handle.getSize() > 0);
	if (stage) files.push(['stage', new Directory(Object.entries(stage).map(([file, bytes]) => [file, new File(bytes)]))]);
	preopen.dir = new OpfsDirectory(new Contents(files));
	return preopen;
}

/** The backups the process left beside the database (`KEPT`) that are still only in memory. */
export function unkept(preopen: PreopenDirectory): [string, Handle][] {
	return [...preopen.dir.contents].flatMap(([file, inode]) =>
		inode instanceof SyncOPFSFile && inode.handle instanceof MemoryHandle ? [[file, inode.handle]] : []
	);
}

/** The stage's files as the process left them: every file directly in it. */
export function staged(preopen: PreopenDirectory): Stage {
	const dir = preopen.dir.contents.get('stage');
	if (!(dir instanceof Directory)) return {};
	return Object.fromEntries([...dir.contents].flatMap(([file, inode]) => (inode instanceof File ? [[file, inode.data]] : [])));
}

/** A file whose sync tells the process of a full disk, met by what `buffered` held: SQLite then rolls back (da_1s22oxyu). */
class SyncedFile extends SyncOPFSFile {
	path_open(...args: Parameters<SyncOPFSFile['path_open']>) {
		const opened = super.path_open(...args);
		if (opened.fd_obj)
			opened.fd_obj.fd_sync = () => {
				try {
					this.handle.flush();
					return wasi.ERRNO_SUCCESS;
				} catch (e) {
					if (isFull(e)) return wasi.ERRNO_NOSPC;
					throw e;
				}
			};
		return opened;
	}
}

const isFull = (e: unknown) => (e as { name?: string } | null)?.name === 'QuotaExceededError';

/**
 * `handle`, with a full disk told to SQLite rather than thrown through it (da-qlu7).
 *
 * The shim calls the handle with no try/catch, so a `QuotaExceededError`
 * unwound through the wasm import and trapped the process mid-write. Now:
 *
 *   write     writes 0 bytes: SQLite's unix VFS reads a short write as
 *             SQLITE_FULL, rolls the transaction back, and the command fails
 *             with "database or disk is full"
 *   truncate  a grow that does not fit leaves the file as it was: SQLite sees
 *             success, and its next write past the old end is the short
 *             write above (it only grows a file by truncate for a size hint)
 *   flush     throws it on, for the sync to answer (`SyncedFile`)
 *
 * Only a full disk: any other exception still traps, as a bug should.
 */
function quotaAware(handle: Handle): Handle {
	// Every call made on `handle` itself: a native handle's methods throw
	// "Illegal invocation" for any other receiver.
	return {
		getSize: () => handle.getSize(),
		read: (buffer, options) => handle.read(buffer, options),
		flush: () => handle.flush(),
		close: () => handle.close(),
		write(buffer, options) {
			try {
				return handle.write(buffer, options);
			} catch (e) {
				if (isFull(e)) return 0;
				throw e;
			}
		},
		truncate(to) {
			try {
				handle.truncate(to);
			} catch (e) {
				if (!isFull(e)) throw e;
			}
		}
	};
}

/** What the files' handles have taken in all, in ms (`timed`). */
export const io: IoMs = { read: 0, write: 0, sync: 0 };

/** `handle`, its time added to `io` (da_1s22oxyu): under `cached`, so a read it answers costs nothing here. */
export function timed(handle: Handle): Handle {
	const time = <T>(kind: keyof IoMs, call: () => T): T => {
		const began = performance.now();
		try {
			return call();
		} finally {
			io[kind] += performance.now() - began;
		}
	};
	return {
		getSize: () => handle.getSize(),
		read: (buffer, options) => time('read', () => handle.read(buffer, options)),
		write: (buffer, options) => time('write', () => handle.write(buffer, options)),
		truncate: (to) => time('write', () => handle.truncate(to)),
		flush: () => time('sync', () => handle.flush()),
		close: () => handle.close()
	};
}

const bytesOf = (b: ArrayBuffer | ArrayBufferView) => (ArrayBuffer.isView(b) ? new Uint8Array(b.buffer, b.byteOffset, b.byteLength) : new Uint8Array(b));

/** The most `buffered` holds before it writes, and how far ahead it grows a file. */
const BUFFER_BYTES = 8 << 20;
const GROW_BYTES = 1 << 20;

/**
 * `handle`, its writes held until SQLite syncs the file, and those that follow on each other then made as one
 * (da_1s22oxyu). Firefox takes ~0.3 ms a call whatever its size, Chromium ~0.01, and SQLite writes a journal in three
 * calls a page: a sync's apply on Firefox spent more time writing than applying. SQLite counts on nothing written
 * before its sync, so a worker that dies loses what a power cut would, and the journal undoes it.
 *
 * A file grows as it is written, ahead of the bytes, so a quota run out still fails the write that meets it (`quotaAware`);
 * each sync cuts it to its size. One cut short before that is a journal not yet valid, or a database whose journal
 * puts its size back. A disk full while the quota is not fails at the sync instead (`SyncedFile`), and what was not
 * written is held still, so no later sync passes without it.
 */
export function buffered(handle: Handle): Handle {
	let runs: { at: number; end: number; parts: Uint8Array[] }[] = [];
	let bytes = 0;
	let size = handle.getSize();
	/** The file's own size, at least `size`. */
	let grown = size;
	const grow = (to: number) => {
		handle.truncate(to);
		grown = to;
	};
	const drain = () => {
		while (runs.length) {
			const { at, end, parts } = runs[0];
			const whole = parts.length === 1 ? parts[0] : new Uint8Array(end - at);
			if (parts.length > 1) parts.reduce((to, part) => (whole.set(part, to), to + part.length), 0);
			if (handle.write(whole, { at }) !== whole.length) throw new DOMException('the disk is full', 'QuotaExceededError');
			runs.shift();
			bytes -= whole.length;
		}
		if (grown !== size) grow(size);
	};
	return {
		getSize: () => size,
		read(buffer, options) {
			const at = options?.at ?? 0;
			const view = bytesOf(buffer).subarray(0, Math.max(0, size - at));
			handle.read(view, { at });
			// What is held, over what the file has: a rollback reads its journal back on a disk with no room to write it.
			for (const run of runs) {
				if (run.at >= at + view.length || run.end <= at) continue;
				let from = run.at - at;
				for (const part of run.parts) {
					if (from < view.length && from + part.length > 0) view.set(part.subarray(Math.max(0, -from), view.length - from), Math.max(0, from));
					from += part.length;
				}
			}
			return view.length;
		},
		write(buffer, options) {
			const at = options?.at ?? 0;
			// A copy: the bytes are the process's memory, which it writes over.
			const part = bytesOf(buffer).slice();
			const end = at + part.length;
			if (end > grown) {
				try {
					grow(Math.max(end, grown + GROW_BYTES));
				} catch {
					// Near a full disk each write is made at once, and what the browser answers it stands: Chromium
					// throws `QuotaExceededError`, Firefox writes 0 bytes, but throws another error for a truncate.
					drain();
					try {
						return handle.write(buffer, options);
					} finally {
						size = grown = handle.getSize();
					}
				}
			}
			const last = runs.at(-1);
			if (last?.end === at) {
				last.parts.push(part);
				last.end = end;
			} else runs.push({ at, end, parts: [part] });
			size = Math.max(size, end);
			if ((bytes += part.length) > BUFFER_BYTES) drain();
			return part.length;
		},
		truncate(to) {
			if (to === 0) [runs, bytes] = [[], 0];
			drain();
			handle.truncate(to);
			size = grown = handle.getSize();
		},
		flush() {
			drain();
			handle.flush();
		},
		close() {
			try {
				drain();
			} catch {
				// SQLite heard at its sync, and the journal undoes it.
			}
			handle.close();
		}
	};
}

/** A database file's size and SQLite change counter (header offset 24), read from the file. */
function stampOf(handle: Handle): string {
	const counter = new Uint8Array(4);
	handle.read(counter, { at: 24 });
	return `${handle.getSize()}:${new DataView(counter.buffer).getUint32(0)}`;
}

/** The most a file's cache keeps before it starts again. */
const CACHE_BYTES = 64 << 20;

/** The cache's unit: SQLite's page, so a page read or written is one chunk. */
const CHUNK = 4096;

/**
 * A database file's cache: its bytes as read, by aligned chunk (shorter at
 * the end of the file), and the file's stamp when last let go.
 */
interface Cache {
	stamp: string;
	chunks: Map<number, Uint8Array>;
	bytes: number;
}

const caches = new Map<string, Cache>();

const empty = (cache: Cache) => {
	cache.chunks.clear();
	cache.bytes = 0;
};

/**
 * `handle`, remembering what has been read from it (da-o3sns).
 *
 * Every process starts with an empty page cache, so every command read its
 * pages again, and a sync access handle call costs ~0.01 ms in a real
 * profile but ~1 ms in a private window, where it is an IPC: there,
 * nowview's ~90 reads were most of its time. Read here, the bytes a burst
 * has read once are a copy away for every command after it.
 *
 * Kept while the worker holds the file, since no one else can write it
 * then and its own writes pass through here: a write drops the chunks it
 * touches — and, growing the file, the old last one, which was short —
 * and a truncate drops everything. Kept across a release too, but used
 * again only if the file's size and change counter are what they were at
 * the release — the check SQLite makes of its own cache, and every commit
 * of another tab's moves the counter.
 */
export function cached(name: string, handle: Handle): Handle {
	const kept = caches.get(name);
	const cache = kept?.stamp === stampOf(handle) ? kept : { stamp: '', chunks: new Map<number, Uint8Array>(), bytes: 0 };
	caches.set(name, cache);
	const { chunks } = cache;
	let size = handle.getSize();
	const put = (i: number, chunk: Uint8Array) => {
		cache.bytes += chunk.length - (chunks.get(i)?.length ?? 0);
		chunks.set(i, chunk);
	};
	const drop = (from: number, to: number) => {
		for (let i = Math.floor(from / CHUNK); i * CHUNK < to; i++) {
			cache.bytes -= chunks.get(i)?.length ?? 0;
			chunks.delete(i);
		}
	};
	return {
		getSize: () => size,
		read(buffer, options) {
			const at = options?.at ?? 0;
			const view = bytesOf(buffer);
			const first = Math.floor(at / CHUNK);
			const last = Math.floor((at + view.length - 1) / CHUNK);
			for (let i = first; i <= last; i++) {
				if (chunks.has(i)) continue;
				// One call for the whole span, as the read asked.
				if (cache.bytes > CACHE_BYTES) empty(cache);
				const span = new Uint8Array((last - first + 1) * CHUNK);
				const n = handle.read(span, { at: first * CHUNK });
				for (let j = first; j <= last; j++) {
					const from = (j - first) * CHUNK;
					put(j, span.slice(from, Math.max(from, Math.min(n, from + CHUNK))));
				}
				break;
			}
			let copied = 0;
			for (let i = first; i <= last; i++) {
				const chunk = chunks.get(i) as Uint8Array;
				const part = chunk.subarray(i === first ? at - first * CHUNK : 0).subarray(0, view.length - copied);
				view.set(part, copied);
				copied += part.length;
			}
			return copied;
		},
		write(buffer, options) {
			const at = options?.at ?? 0;
			drop(Math.min(at, size), at + buffer.byteLength);
			const n = handle.write(buffer, options);
			size = Math.max(size, at + n);
			return n;
		},
		truncate(to) {
			empty(cache);
			handle.truncate(to);
			size = handle.getSize();
		},
		flush: () => handle.flush(),
		close() {
			try {
				cache.stamp = stampOf(handle);
			} catch {
				// A held write the disk has no room for: nothing kept is known to be the file's.
				cache.stamp = '';
			}
			handle.close();
		}
	};
}

/**
 * Forget every cache, held or not: a process trapped mid-write, and a
 * rollback by another tab could put back bytes without moving the stamp.
 */
export function forgetCached(): void {
	for (const cache of caches.values()) empty(cache);
}

/** A sync access handle over memory, for a browser that will not give one. */
export class MemoryHandle implements Handle {
	private data = new Uint8Array(0);
	private length = 0;

	getSize() {
		return this.length;
	}
	read(buffer: ArrayBufferView, { at = 0 } = {}) {
		const view = new Uint8Array(buffer.buffer, buffer.byteOffset, buffer.byteLength);
		const chunk = this.data.subarray(at, Math.min(this.length, at + view.length));
		view.set(chunk);
		return chunk.length;
	}
	write(buffer: ArrayBufferView, { at = 0 } = {}) {
		const bytes = new Uint8Array(buffer.buffer, buffer.byteOffset, buffer.byteLength);
		this.truncate(Math.max(this.length, at + bytes.length));
		this.data.set(bytes, at);
		return bytes.length;
	}
	truncate(to: number) {
		if (to > this.data.length) {
			const grown = new Uint8Array(Math.max(to, this.data.length * 2));
			grown.set(this.data.subarray(0, this.length));
			this.data = grown;
		} else if (to < this.length) {
			this.data.fill(0, to, this.length);
		}
		this.length = to;
	}
	flush() {}
	close() {}
}

/**
 * Somewhere for a process to write, that keeps what it is handed.
 *
 * stdout and stderr were a `File` behind an `OpenFile`, and that grows by
 * allocating an array of exactly the new length and copying the old one
 * into it, on every write that extends it — so N bytes arriving in k
 * writes copy O(N·k). A 13.6 MB `db backup -` (20k entries) took 6.1 s in
 * chromium that way, against 0.43 s for the same command under node:wasi
 * — and 1.3 s now (da-0lxu). The shim has already copied each write out
 * of the wasm memory by the time it gets here, so keeping the pieces
 * costs nothing and `text()` joins them once, in order, at exit.
 *
 * A regular file, as `OpenFile` reported, rather than the character device
 * `ConsoleStdout` reports: rust reads a character device that can neither
 * seek nor tell as a terminal, and what datum prints to a terminal is not
 * what it prints to a pipe.
 */
export class Sink extends Fd {
	private readonly chunks: Uint8Array[] = [];
	private size = 0;

	/**
	 * `said`, if given, hears each write as it happens. The process holds the
	 * worker until it exits, so this is the only way what it prints — an
	 * import's progress (da-h9vj) — reaches the page while it runs.
	 *
	 * Declared as a field and assigned here rather than as a constructor
	 * parameter property: node's strip-only type stripping, which is how the
	 * tests load this file, refuses those (da-c76f).
	 */
	private readonly said?: (text: string) => void;

	constructor(said?: (text: string) => void) {
		super();
		this.said = said;
	}

	fd_fdstat_get() {
		return { ret: wasi.ERRNO_SUCCESS, fdstat: new wasi.Fdstat(wasi.FILETYPE_REGULAR_FILE, 0) };
	}

	fd_write(data: Uint8Array) {
		this.said?.(new TextDecoder().decode(data));
		this.chunks.push(data);
		this.size += data.byteLength;
		return { ret: wasi.ERRNO_SUCCESS, nwritten: data.byteLength };
	}

	/** Every write, in order, and nothing else. */
	text(): string {
		const all = new Uint8Array(this.size);
		let at = 0;
		for (const chunk of this.chunks) {
			all.set(chunk, at);
			at += chunk.byteLength;
		}
		return new TextDecoder().decode(all);
	}
}
