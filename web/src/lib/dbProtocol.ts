// The message protocol between db.ts (main thread) and db.worker.ts.
//
// One command goes out — argv, env, and stdin if it reads any — and one
// process's outcome comes back. Nothing else crosses: the worker runs the
// real `datum` CLI and holds no opinion about what a command means.

/**
 * Where the database lives.
 *
 * `opfs` is the file in the origin's private file system, which survives a
 * reload. `memory` is this browser refusing the worker a sync access handle:
 * the tab keeps a database of its own in memory until it can have the file,
 * and says so (see #lib/BetaBanner.svelte).
 */
export type StorageKind = 'opfs' | 'memory';

/**
 * Files by name in `/data/stage`, the process's scratch directory (da-9ow8m):
 * what a shell's working directory would be to `db backup --to` and `db
 * restore FILE`. It lives for the one process — the files go in before it
 * starts and come back out after it exits — and nothing in it persists.
 */
export type Stage = Record<string, Uint8Array>;

/**
 * The env word that freezes a process's wall clock (da-szzgy): `FROZEN_AT`
 * and an epoch ms, the instant the person tapped or pressed Enter. The worker
 * takes it out of the env, so the CLI never sees it, and answers REALTIME with
 * it for that one process (#lib/cli.ts); every other clock stays the shim's.
 */
export const FROZEN_AT = 'DATUM_WEB_FROZEN_AT=';

/** One CLI process's outcome, and where its time went. */
export interface CliResult {
	argv: string[];
	code: number;
	stdout: string;
	stderr: string;
	/**
	 * The databases the process committed a write to, by name (`datum`,
	 * `_internal`) — other tabs refresh what reads that one.
	 */
	changed: string[];
	/** The databases the process renamed, old name and new (`db rename`, da-rktt6). */
	moved?: [string, string][];
	/** The stage's files once the process has exited, when it was given one. */
	stage?: Stage;
	storage: StorageKind;
	/** Where the time went, in ms; `tries` is how many opens the handles took. */
	ms: {
		compile: number;
		acquire: number;
		instantiate: number;
		run: number;
		flush: number;
		tries: number;
	};
}

export type DbCommand =
	/**
	 * Find out where the database lives, and say. `memory`: in memory, for
	 * the worker's life, never the files: a widget's demo (#lib/demo.ts).
	 */
	| { op: 'open'; memory?: boolean }
	/**
	 * Run `datum <argv>` under WASI, with `stdin` on its standard input.
	 * A `key` lets a newer command with the same key drop this one while it
	 * is still queued (da-eoq3). `pane`: a pane's refresh, which waits behind
	 * every other command (da-icmo1). `session`: a sync session's run, which
	 * waits behind the panes too (da-xzty6).
	 */
	| { op: 'cli'; argv: string[]; env: string[]; stdin?: string; key?: string; stage?: Stage; pane?: boolean; session?: boolean }
	/** The page was hidden or shown: hidden, the panes wait and a session's runs go ahead of them (da-tavhb). */
	| { op: 'hidden'; hidden: boolean };

/** A command with the tag that pairs its response to it. */
export type DbRequest = DbCommand & { id: number };

/**
 * An unsolicited word from the worker: a tab that fell to memory got the
 * file after all and moved its entries across — or request `id`'s process
 * wrote `text` to stderr while it is still running (da-h9vj) — or the
 * running process began upgrading a database's schema (da-bhudz), or
 * refolding its rows, `refold` (da-qlgwc) — or
 * another tab has held the files past a second, `waited` ms so far, and
 * then let go, `null` (da-89kom).
 */
/**
 * The note the CLI prints as an open begins refolding its rows under a new
 * fold rule, minutes on a phone with a big history (da-qlgwc): the worker
 * hears it as an upgrade, `refold`.
 */
export const REFOLDING = /^note: refolding /m;

export type DbNotice =
	| { notice: 'upgrading'; refold?: true }
	| { notice: 'blocked'; waited: number | null }
	/** `said`, after a try from memory got the files: `moved`, or why the move did not complete (da-lwz1m). */
	| { notice: 'storage'; storage: StorageKind; said?: string }
	| { notice: 'stderr'; id: number; text: string };

export type DbResponse =
	/** `cli` absent on a cli request: superseded, nothing ran. */
	| { id: number; ok: true; storage: StorageKind; cli?: CliResult }
	| { id: number; ok: false; error: string };

/** Anything the worker may post: an answer, or news nobody asked for. */
export type DbMessage = DbResponse | DbNotice;
