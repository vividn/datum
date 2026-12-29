// datum.day syncs (da-6kpj5): the page's half of Easy Sync.
//
// ONE ENDPOINT PER DATABASE, WHATEVER THE TABS. Two tabs running one key
// would fight at the relay — the «same endpoint key» two copies are refused
// for (#321) — so a Web Lock per database (`datum-sync:<db>`) elects the tab
// that runs it. The browser releases the lock when that tab closes, and the
// next tab in the lock's queue takes over by itself.
//
// The elected tab — the LEADER — starts #lib/sync.worker.ts, and binds an
// endpoint there if the database syncs: it is in a sync chain. Its store is
// the CLI: the worker asks for `datum sync …` commands
// and they run here, in the database worker, like every other command.
//
// - PUSH on every write to the database, this tab's or any other's
//   (`onAnyChange`): a member whose vector is behind ours is dialed, one
//   session per member at a time, dialed or served, a write during a session
//   making one more.
//   What a session writes itself — the handshake, the ops it applies, how it
//   ended (`record-session`) — is not a write to push on: that dialed again
//   a peer whose dial was still open (da-df6cb). Ops that arrived are pushed
//   on by the session that got them, for the members it did not reach.
// - PULL from every member every `PULL_MS`, which is also what keeps
//   reachability fresh.
// - Ops that ARRIVE are announced to this tab (`announceHere`); the other
//   tabs heard already, from the process that applied them.
// - REACHABILITY is held in memory, never stored: `online` while a session
//   with the peer is open, served or dialed past its handshake: a dial still
//   waiting for an answer is `trying`, its reach as before (da-6boja).
//   `reachable` if it answered within `REACHABLE_MS`, else `offline` with
//   when it was last seen, here or by the record's last sync with it.
//   The leader posts it, with the
//   endpoint's id, on the `datum-sync` channel, so every tab shows the same.
// - PAUSED (`datum sync pause`, da-wlbyx), it pushes nothing, and a session
//   that reaches it is refused at the handshake. The state carries when, and
//   the root bar says so in every tab.
// - NOTICES (da-8fucg) — a new device, a new admin, an unlock, until each is
//   acknowledged — ride the state too, read with the setup: at load, after a
//   session that admitted a peer or received ops, and after any `sync`
//   command that wrote (`syncTouched`), an ack among them.
// - A tab that is not the leader forwards `offer` and `connect` to it.
//   Pairing is the chain's (da-6177s): `offer` writes a chain invite —
//   starting an open chain when there is none — and `connect` redeems one.
// - A ticket travels as a JOIN LINK (da-l9kdr), `/sync/join#<ticket>`, which
//   the CLI's `join` takes too, and `sync chain join` typed on the page
//   comes here (`syncCommand`) rather than to the CLI, which has no network.
//
// A relay other than n0's is named in `localStorage` (`datum.syncRelay`),
// as `DATUM_SYNC_RELAY` names one for the CLI: the tests' local relay. So
// are the tests' short timeouts (`datum.syncTimeoutS`, `shortTimeout`), the
// pkarr relay and every lever below. Only a build made for tests reads them
// (`DATUM_TEST_LEVERS=1` at build time, `__DATUM_TEST_LEVERS__`, da-ha2pe):
// production reads none, so nothing planted on the origin moves its sync.

import { get, writable, type Readable } from 'svelte/store';
import { accountArgv, accountDevicesArgv, accountReadArgv, accountRecordArgv, accountSealArgv, chainListArgv, endpointKeyArgv, labelCheckArgv, newInviteArgv, renameArgv, syncStatusArgv, unsetRenameArgv, vaultFailedArgv, vectorArgv, type VaultApplied } from './calls.js';
import { announceHere, onAnyChange } from './changes.js';
import type { SyncEvent, SyncReport, SyncRequest, TicketAbout } from './syncProtocol.js';
import { cliError, dbOf, run, type RunResult } from './run.js';
import { CARRIED, dialWords, endedWords, fails, logged, ofThem, servedWords, type Ended, type SyncLevel, type SyncLogLine } from './syncLog.js';
import { SyncTimes, type Ran } from './syncTimes.js';
import type { ChainList, Member, Notice, PendingJoin, SyncStatus } from './syncView.js';
import { shellSplit } from './shellSplit.js';
import { account, accountEnv, accountPasskey, heldPrf, holdPrf, keepPasskey, keepPasskeyId, prove, provenPasskey, setAccount } from './account.js';
import { adminKeyOf, adminPasskey, NO_PRF, prfOffered, signedBy, signIn, type Proof, type Tap } from './passkey.js';
import { listDatabases } from './databases.js';
import { offeredDeviceName, setDeviceName } from './clientId.js';
import { exchangeVault } from './vaultSync.js';

const PULL_MS = 30_000;
/** When a member whose session did not go through is dialed next, in the logs' words. */
const AGAIN = `within ${PULL_MS / 1000} s`;
/** How soon a leader that could not read its setup first reads it again,
 * doubling each time up to `PULL_MS` (da-olsuv). */
const RETRY_MS = 2_000;
/** How many of a leader's next reads of its setup fail: a test's lever. */
const FAIL_KEY = 'datum.syncFailRefresh';
/** While set, the worker's `sync pipe apply` is never answered: a test's
 * lever for a join cut short before any op applies (da-38eye). */
const HOLD_KEY = 'datum.syncHoldApply';
/** How many `sync pipe apply` runs go through before the rest are held as
 * `HOLD_KEY` holds them: a join cut short once its count shows (da-dwm2y). */
const HOLD_AFTER_KEY = 'datum.syncHoldApplyAfter';
/** While set to N, this page's `sync pipe apply` runs after its first N
 * since it loaded wait until it is removed, then go on: a test's lever for
 * a sync held under way however fast the runner is (da-rn8fs). */
const GATE_KEY = 'datum.syncGateApplyAfter';
/** Milliseconds each op of a `sync pipe apply` waits before the run, which
 * commits at its end: a test's lever for a slow phone's apply (da-vvwzl). */
const SLOW_KEY = 'datum.syncApplyMsPerOp';
/** Milliseconds every `sync pipe apply` waits before the run, whatever it brings: a test's lever for a phone whose
 * every run costs seconds (da_1s22oxyu). */
const SLOW_RUN_KEY = 'datum.syncRunMs';
/** While set, the worker's `sync pipe verify` is never answered: a test's
 * lever for a session that has applied and not ended (da-ajk4z). */
const HOLD_VERIFY_KEY = 'datum.syncHoldVerify';
/** While set, the worker's `sync pipe verify` rejects, as a run the database
 * worker failed does: a test's lever for a session that must fail (da-16qzm). */
const FAIL_VERIFY_KEY = 'datum.syncFailVerify';
/** While set, the worker's `sync pipe apply` rejects: a test's lever for an
 * apply that fails, and what the Sync pane says of it (da_r50fo0he). */
const FAIL_APPLY_KEY = 'datum.syncFailApply';
const REACHABLE_MS = 60_000;
/** How long the vault waits on a redeem under way: a live member answers within the wire's `ASKED`, 5 s, and an offline one holds its dial 60. */
const REDEEM_FIRST_MS = 5_000;
/** A shorter `REACHABLE_MS`, in ms: a test's lever for a peer gone offline in seconds (da-aw109). */
const REACHABLE_KEY = 'datum.syncReachableMs';
const CHANNEL = 'datum-sync';

export type Reach = 'online' | 'reachable' | 'offline';

export interface PeerState {
	label: string;
	reach: Reach;
	/** When it last answered, ms since the epoch: this page's sessions, or the record's last sync (da-6boja). */
	lastSeen?: number;
	/** A dial to it waits for an answer. */
	trying?: boolean;
	/** How the last session with it failed, if it did. */
	error?: string;
	/** What a `sync` asked for waits on with it, in words, while it waits (da_n1n0lfj4). */
	waiting?: string;
}

/** One database's sync, as its leader sees it. */
export interface SyncState {
	db: string;
	/** This copy's endpoint id, while an endpoint runs. */
	endpoint?: string;
	/** When its sync was paused, while it is. */
	paused?: string;
	/** How many vault exchanges its leader has done: each may change what `sync vault --json` says (da_qq995hf3). */
	vaulted?: number;
	/** How far a session's apply is, while one runs (da-89ujs): `done` of `of` ops. */
	applying?: { done: number; of: number };
	/** Its notices not yet acknowledged (da-8fucg). */
	notices?: Notice[];
	/** Its endpoint holds its relay connection (da-aw109). */
	relayed?: boolean;
	/** Why it holds none, in words, while it does not (da_r50fo0he). */
	unrelayed?: string;
	/** When it was last asked, ms since the epoch. */
	relayAt?: number;
	/** Why its setup or endpoint could not start, while it cannot (da_r50fo0he). */
	broken?: string;
	/** How its last session failed, or what it refused or left waiting, in a sentence, until one ends well (da_r50fo0he). */
	failed?: string;
	/** What its sync said, oldest first, for the Sync widget's logs (da_xjct6cm1). */
	log?: SyncLogLine[];
	peers: Record<string, PeerState>;
}

/** A member that can be dialled: seen somewhere. */
type Peer = Member & { addr: string };

/** An invite as `sync new-invite` prints it. */
export interface Invite {
	secret: string;
	/** RFC 3339. */
	expires: string;
	/** Its id, which its redeemer is admitted `via` (da-2bvxq). */
	id: string;
	/** Whom it admits (da-wm9wb): the page makes no filtered reader's invite. */
	role?: 'member' | 'reader' | 'writer';
	/** An agent's code (da-bdyor): the label its copies join as; its secret is the device's. */
	agent?: string;
	/** An agent's fields and what its copy reads, said in its code (da_jevdt48z). */
	fields?: string[];
	reads?: Record<string, unknown>;
	/** The person's grant to the vault, which its code carries (da_7qwl86wl). */
	vault?: Record<string, unknown> | null;
}

/** An offer of `chain`, the account's, through `also`: a ticket this copy redeems itself (da-nf1p4). */
type Call = { op: 'offer'; invite?: Invite; chain?: string; also?: string } | { op: 'connect'; ticket: string; label?: string } | { op: 'sync' } | { op: 'said' };

/** What a bare `sync` on the page says (da-5lpeg): one line a member, and whether it did its job. */
interface Said {
	lines: string[];
	/** A member synced, or there is none to sync with; false fails as `datum sync` does (da-9d6uy). */
	ok: boolean;
}

/** A session's report in `datum sync`'s words: across a sync floor, the floor's (da-52vdj). */
function reportLine(r: SyncReport): string {
	if (r.floor) return r.floor;
	const refused = r.refused_why ? `refused ${r.refused} (first: ${r.refused_why}), ` : '';
	const held = r.held_why ? `${r.held} waiting (first: ${r.held_why}), ` : '';
	return `${r.label}: sent ${r.sent}${ofThem(r)}, got ${r.got}, conflicts ${r.conflicts}, ${refused}${held}${r.verify}`;
}

const states = writable<Record<string, SyncState>>({});
/** Every database's sync state this tab has heard, from its leader. */
export const syncStates: Readable<Record<string, SyncState>> = states;

let channel: BroadcastChannel | null = null;
/** The databases this tab leads, and what leading one holds. */
const led = new Map<string, Leader>();
const started = new Set<string>();
let worker: Worker | null = null;
let nextId = 0;
const pending = new Map<number, (e: SyncEvent) => void>();

/** Settled but while the page's upgrade holds this tab's sync (`cutSync`). */
let going: Promise<void> = Promise.resolve();

/** Start no more of this tab's sync processes until the returned function is called: a session is cut between two of them. */
export function cutSync(): () => void {
	let go = () => {};
	going = new Promise((resolve) => (go = resolve));
	return go;
}

/** This tab's sync processes under way. */
let under = 0;
/** Whether a sync process of this tab's is unanswered. */
export const syncing = (): boolean => under > 0;

/** `datum <argv>` (with `--db` in it) in the database worker, bypassing the seam's spies;
 * `session`: a run the sync worker's session asked for. */
async function cli(argv: string[], stdin?: string, session?: boolean, env: string[] = []): Promise<RunResult> {
	const { wasiRun } = await import('./runners/wasi.js');
	await going;
	under++;
	try {
		return await wasiRun(argv, stdin, undefined, undefined, undefined, env, undefined, session);
	} finally {
		under--;
	}
}

/** A vault exchange's command (da_qq995hf3): with the PRF output this tab holds, the account's door opens. */
const vaultCli = (argv: string[], stdin?: string): Promise<RunResult> => {
	const prf = heldPrf();
	return cli(argv, stdin, true, prf ? [`DATUM_ACCOUNT=${prf}`] : []);
};

/**
 * Whether a `sync chain list --json` answer is a copy's that syncs: in a
 * chain, joining one, or passing on the purge that dissolved one. One in
 * none answers `chain: null` and nothing more (da-y6oh6); an empty
 * `joining`, were the CLI to print one, is no join under way.
 */
export function syncs(r: RunResult): boolean {
	if (r.code !== 0) return false;
	const l = JSON.parse(r.stdout) as ChainList;
	return Boolean(l.chain || l.joining?.length || l.dissolved || (l.pending_join && !l.pending_join.refused));
}

/** What a pending join says, in words: waiting for its first sync, or why it was refused and what to do. */
export function pendingWords(p: PendingJoin, lastTry?: string): string {
	const from = p.from ?? 'the inviting device';
	if (p.refused) return `Could not join ${from}’s sync chain: ${p.refused}. Ask ${from} for a new link.`;
	return `This device is waiting for its first sync: it starts when ${from} or another device in the chain is online.${lastTry ? ` Last try: ${lastTry}` : ''}`;
}

async function must(argv: string[], stdin?: string): Promise<string> {
	const r = await cli(argv, stdin);
	if (r.code !== 0) throw cliError(r.stderr);
	return r.stdout;
}

function syncWorker(): Worker {
	if (worker) return worker;
	worker = new Worker(new URL('./sync.worker.ts', import.meta.url), { type: 'module' });
	worker.onmessage = ({ data }: MessageEvent<SyncEvent>) => {
		if ('run' in data) {
			if (data.argv.includes('apply') && held()) return;
			if (__DATUM_TEST_LEVERS__ && data.argv.includes('verify') && lever(HOLD_VERIFY_KEY)) return;
			const gate = data.argv.includes('apply') ? gated().then(() => slowed(data.stdin)) : Promise.resolve();
			const fails = data.argv.includes('verify') ? FAIL_VERIFY_KEY : data.argv.includes('apply') ? FAIL_APPLY_KEY : '';
			const failed = __DATUM_TEST_LEVERS__ && fails && lever(fails);
			const post = (result: { code: number; stdout: string; stderr: string }) => worker?.postMessage({ ran: data.run, result });
			const times = led.get(dbOf(data.argv))?.timesOf(data.peer);
			const asked = performance.now();
			times?.begin(data.argv, asked);
			// Its timings ride on the result (`CliResult`), unread by the rest of the page.
			const timed = (r: Partial<Ran>) => times?.end({ argv: data.argv, stdin: data.stdin, stdout: r.stdout ?? '', ms: r.ms, wall: performance.now() - asked }, performance.now());
			void gate.then(() => (failed ? Promise.reject(new Error(`failed by ${fails}`)) : cli(data.argv, data.stdin, true))).then(
				(r) => {
					// Answered first, so a listener that throws leaves no session waiting.
					post({ code: r.code, stdout: r.stdout, stderr: r.stderr });
					timed(r);
					// What a peer sent is this tab's to show once it applies, not
					// once the session's verify, a hash of every row on both
					// sides, is over too: seconds on a big history (da-ajk4z).
					// The other tabs heard it from the process already.
					// So are the chain's records a join holds before any of them (da_baqj2fba): the device list.
					if (r.changed?.length && (data.argv.includes('apply') || data.argv.includes('hold'))) announceHere([dbOf(data.argv)]);
				},
				// A run the database worker failed (a trap, its death) fails the
				// session with its error, which would otherwise wait for good (da-16qzm).
				(e) => (post({ code: 1, stdout: '', stderr: String(e) }), timed({}))
			);
		} else if ('served' in data) {
			led.get(data.served)?.served(data);
		} else if ('serving' in data) {
			const leader = led.get(data.serving);
			if (data.dialed) leader?.carrying(data.peer, data.on);
			else leader?.serving(data.peer, data.on);
		} else if ('tried' in data) {
			led.get(data.tried)?.tries.push(data);
		} else if ('progress' in data) {
			led.get(data.progress)?.progress(data.done < data.of ? data : undefined);
		} else {
			pending.get(data.id)?.(data);
			pending.delete(data.id);
		}
	};
	return worker;
}

/** A request to the worker, before it is addressed. */
type Op = SyncRequest extends infer R ? (R extends { op: string } ? Omit<R, 'id' | 'db'> : never) : never;

function ask<T>(db: string, op: Op): Promise<T> {
	const id = ++nextId;
	return new Promise((resolve, reject) => {
		pending.set(id, (e) => ('ok' in e && e.ok ? resolve(e.value as T) : reject(Object.assign(new Error((e as { error: string }).error), { busy: (e as { busy?: boolean }).busy }))));
		syncWorker().postMessage({ ...op, id, db });
	});
}

function lever(key: string): boolean {
	if (!__DATUM_TEST_LEVERS__) return false;
	try {
		return localStorage.getItem(key) !== null;
	} catch {
		return false;
	}
}

function held(): boolean {
	if (!__DATUM_TEST_LEVERS__) return false;
	try {
		if (localStorage.getItem(HOLD_KEY) !== null) return true;
		const after = localStorage.getItem(HOLD_AFTER_KEY);
		// No lever: nothing held. A lever spent to 0: everything from here.
		if (after === null) return false;
		const n = Number(after);
		if (n <= 0) return true;
		localStorage.setItem(HOLD_AFTER_KEY, String(n - 1));
		return false;
	} catch {
		return false;
	}
}

let applies = 0;
async function gated(): Promise<void> {
	if (!__DATUM_TEST_LEVERS__) return;
	let n: number;
	try {
		n = Number(localStorage.getItem(GATE_KEY) ?? Infinity);
	} catch {
		return;
	}
	if (applies++ < n) return;
	while (lever(GATE_KEY)) await new Promise((r) => setTimeout(r, 100));
}

/** `SLOW_KEY`'s and `SLOW_RUN_KEY`'s wait for an apply of `stdin`'s lines. */
function slowed(stdin?: string): Promise<void> {
	if (!__DATUM_TEST_LEVERS__ || !stdin) return Promise.resolve();
	let ms = 0;
	try {
		ms = (Number(localStorage.getItem(SLOW_KEY)) || 0) * stdin.split('\n').length + (Number(localStorage.getItem(SLOW_RUN_KEY)) || 0);
	} catch {
		return Promise.resolve();
	}
	return new Promise((r) => setTimeout(r, ms));
}

/** Throws while `FAIL_KEY` counts down (da-zyox0's injection, da-olsuv). */
function failInjected(): void {
	if (!__DATUM_TEST_LEVERS__) return;
	let n = 0;
	try {
		n = Number(localStorage.getItem(FAIL_KEY));
		if (n > 0) localStorage.setItem(FAIL_KEY, String(n - 1));
	} catch {
		return;
	}
	if (n > 0) throw new Error(`${FAIL_KEY}: failed on purpose`);
}

/**
 * Whole seconds for the wire's idle timeout (60 s) and `deliverMs` (20 s)
 * alike, as `DATUM_SYNC_TIMEOUT_S` shortens the CLI's: a test's lever
 * (da-eqjri). Whole, as the wire counts them.
 */
/**
 * The members, the likeliest to answer first (da-612uv): the one seen or synced
 * most recently, and one whose last try never reached it last. A page dials all
 * at once; whoever redeems an invite tries its addresses in this order.
 */
/** Where an address (iroh's `EndpointAddr` as JSON) points: its relays and direct addresses. */
export function tried(addr: string): string {
	try {
		const at = (JSON.parse(addr).addrs as Record<string, string>[]).map((a) => Object.values(a)[0]);
		return at.join(', ') || 'no address';
	} catch {
		return addr;
	}
}

export function likeliest<M extends Member>(members: M[]): M[] {
	const at = (m: Member) => Math.max(Date.parse(m.last_synced ?? '') || 0, Date.parse(m.last_seen ?? '') || 0);
	return [...members].sort((a, b) => Number(a.state === 'offline') - Number(b.state === 'offline') || at(b) - at(a));
}

function reachableMs(): number {
	if (!__DATUM_TEST_LEVERS__) return REACHABLE_MS;
	try {
		return Number(localStorage.getItem(REACHABLE_KEY)) || REACHABLE_MS;
	} catch {
		return REACHABLE_MS;
	}
}

function shortTimeout(): number | undefined {
	if (!__DATUM_TEST_LEVERS__) return undefined;
	try {
		const s = Number(localStorage.getItem('datum.syncTimeoutS'));
		return Number.isInteger(s) && s > 0 ? s : undefined;
	} catch {
		return undefined;
	}
}

function relay(): string | undefined {
	if (!__DATUM_TEST_LEVERS__) return undefined;
	try {
		return localStorage.getItem('datum.syncRelay') ?? undefined;
	} catch {
		return undefined;
	}
}

/** What the leading tab of one database does. Exported for `said-pure.test.mjs`. */
export class Leader {
	endpoint?: string;
	/** The key `endpoint` is bound with: a leave takes a new one (da-j8c4l). */
	key?: string;
	peers: Peer[] = [];
	chain = false;
	/** The chain's id, while there is one. */
	chainId?: string;
	/** In no chain yet, joining one through `peers`: a join cut short (da-idw54), or one kept until a member answers (da-4qpwf). */
	joining = false;
	/** Its admission is held, dated ahead of this clock (da_yxjrlgek), as the last refresh read. */
	admitting = false;
	/** A join kept until a member admits it, which `redeem` tries (da-4qpwf). */
	pendingJoin?: PendingJoin;
	/** The dials of the join under way that failed, and the last one's words. */
	tries: Extract<SyncEvent, { tried: string }>[] = [];
	lastTry?: string;
	/** A redeem under way, and what it answers: a session's report once a member admitted this copy. */
	redeeming?: Promise<SyncReport | null>;
	/** A person's join under way, which a background redeem leaves alone. */
	connecting = false;
	paused?: string;
	notices: Notice[] = [];
	label = 'datum.day';
	/** What the CLI runs (`sync status --json`'s `this`), said to every peer (da-3zqyv). */
	version?: { datum: string; schema: number; floor: number };
	/** Per peer: its vector when last in step, a session in flight (settled when it ends), one more asked for. */
	inStep = new Map<string, string>();
	busy = new Map<string, Promise<void>>();
	/** Per peer: the sessions it dialed that this endpoint is serving now (da-eglw0). */
	serves = new Map<string, number>();
	/** Per peer: the sessions this endpoint dialed that are past their handshake (da-6boja). */
	carried = new Map<string, number>();
	/** Per peer: who waits for this endpoint to stop serving it. */
	unserved = new Map<string, (() => void)[]>();
	/** What `syncNow` waits on with each peer, in words, while it waits (da_n1n0lfj4). */
	waits = new Map<string, string>();
	again = new Set<string>();
	/** The post due as the first reachable peer's window lapses (da-cn3qz). */
	lapse?: ReturnType<typeof setTimeout>;
	/** A push that found the peer's own session served here: it goes again once that session ends (da-398aw). */
	held = new Set<string>();
	seen = new Map<string, number>();
	/** Its endpoint held its relay connection when last asked (da-aw109), and why not when it did not (da_r50fo0he). */
	relayed = false;
	unrelayed?: string;
	/** The URL of the relay it holds. */
	holds?: string;
	relayAt?: number;
	/** Why the last read of its setup, or its endpoint's bind, failed. */
	broken?: string;
	/** How the last session failed, with whom. */
	failed?: string;
	log: SyncLogLine[] = [];
	/** Per peer: where its sessions' time goes, noted a round at a time (da_1s22oxyu). */
	private readonly times = new Map<string, SyncTimes>();
	/** The peers whose last session failed: their next is logged, quiet or not. */
	failedLast = new Set<string>();
	/** The peers said not reached since their last session: their retries say it at DEBUG alone (da_l5qo86sb). */
	away = new Set<string>();
	/** The relay `sync relay` set for this copy, as last read (da-yts41); and the one its endpoint is bound through. */
	relayUrl?: string;
	through?: string;
	errors = new Map<string, string>();
	/** When each peer's error was recorded: `said` names only this round's (da-i97ef). */
	erred = new Map<string, number>();
	/** Per peer: the report of the last session with it that ended well. */
	reports = new Map<string, SyncReport>();
	applying?: { done: number; of: number };
	/** A push reading the vector, and a write since it began. */
	pushing = false;
	pushAgain = false;

	// Not a parameter property: node's type stripping, which the pure tests
	// import this through (engine.ts → `syncCommand`), refuses one.
	readonly db: string;
	/** Whether the setup was read once: whether the database syncs is known. */
	read = false;
	/** `lead`'s latest read of it, under way or failed. */
	reading: Promise<void> = Promise.resolve();
	/** Its vault exchanges done, posted. */
	vaulted = 0;
	/** One vault exchange after any under way, done (`vaultNow`). */
	vaultNow?: () => Promise<void>;
	constructor(db: string) {
		this.db = db;
	}

	/**
	 * Read whether the database syncs, and start an endpoint if it does.
	 * `sync chain list` writes nothing; `sync status` would mint an endpoint
	 * key in a database in no chain, on every fresh device's first boot, so
	 * only a copy that `syncs` is asked it — a member, or a copy joining a
	 * chain, which it names and which has its key (da-idw54). A join
	 * cut short, by a reload say, resumes there: the endpoint starts and
	 * dials the copies it was joining through, and once in the chain the
	 * copy says what it is, as `join` does.
	 *
	 * A read that fails changes nothing (da-zyox0): emptying the peers
	 * first left a failed one pushing to nobody until the next refresh.
	 */
	async refresh(): Promise<void> {
		failInjected();
		const list = await cli(['--db', this.db, ...chainListArgv()]);
		const listed = syncs(list);
		const held = list.code === 0 ? (JSON.parse(list.stdout) as ChainList) : undefined;
		this.pendingJoin = held?.pending_join ?? undefined;
		const status = listed ? (JSON.parse(await must(['--db', this.db, ...syncStatusArgv()])) as SyncStatus) : undefined;
		const chain = Boolean(status?.chain);
		// Joined, or its admission first seen held for this clock (da_yxjrlgek): the chain shows at once, and
		// the name is kept and written as the admission applies. A connect names it itself.
		const admitting = Boolean(status?.this.admitting);
		// A member that has not said what it is: a join a reload cut short after its admission (da_yxjrlgek).
		const unsaid = held?.members?.some((m) => m.this && !m.kind && !m.revoked) && !admitting && !this.connecting;
		const joined = (this.joining && chain) || (admitting && !this.admitting && !this.connecting) || unsaid;
		this.admitting = admitting;
		this.joining = listed && !chain;
		this.chain = chain;
		this.chainId = status?.chain ?? undefined;
		this.label = status?.this.label ?? this.label;
		this.version = status?.this ?? this.version;
		this.paused = status?.paused ?? undefined;
		this.relayUrl = status?.relay ?? undefined;
		this.notices = status?.notices ?? [];
		this.peers = likeliest((status?.members ?? []).filter((p): p is Peer => !p.revoked && !!p.addr));
		if (listed) await this.start();
		// Left its chain: the endpoint it was bound with is no longer its own, nor is that one's relay.
		else (this.endpoint = this.unrelayed = this.holds = this.relayAt = undefined), (this.relayed = false);
		// It joined as the name its admit records: one it was told stays, the
		// suggestion goes for the assembled label, as after a join not cut short.
		const named = this.label === suggestedLabel(this.db) ? unsetRenameArgv() : renameArgv(this.label);
		if (joined) await cli(['--db', this.db, ...named]);
		this.post();
	}

	async start(): Promise<void> {
		const key = (await must(['--db', this.db, ...endpointKeyArgv()])).trim();
		// A test's relay wins over the one set for this copy, as `DATUM_SYNC_RELAY` does natively; a change binds afresh.
		const through = relay() ?? this.relayUrl;
		if (this.endpoint && key === this.key && through === this.through) return;
		// Held only once bound: a failed bind is tried again on the next start.
		const { datum, schema, floor } =
			this.version ?? (this.version = (JSON.parse(await must(['--db', this.db, ...syncStatusArgv()])) as SyncStatus).this);
		this.endpoint = await ask<string>(this.db, { op: 'start', key, relay: through, idle: shortTimeout(), label: this.label, datum, schema, floor });
		this.key = key;
		this.through = through;
		this.post();
		void this.checkRelay();
	}

	/** Ask whether its endpoint holds its relay connection, and post what it says. */
	async checkRelay(): Promise<void> {
		const { why, url } = await ask<{ why: string | null; url?: string }>(this.db, { op: 'relayed' }).catch((e: Error) => ({
			why: `its endpoint did not answer: ${e.message}`,
			url: undefined
		}));
		// A browser makes no direct connection: the line says so where a slow sync is read.
		if (why === null && !this.relayed) this.note(`relay connected\n${url}\nrelay only, none direct`, 'INFO');
		else if (why === null && url !== this.holds) this.note(`relay changed\n${url}`, 'INFO');
		else if (why !== null && why !== this.unrelayed) this.note(`relay not connected\nstill trying\n${why}`, 'WARN', 'relay');
		this.holds = url;
		this.relayed = why === null;
		this.unrelayed = why ?? undefined;
		this.relayAt = Date.now();
		this.post();
	}

	/**
	 * Dial every peer whose vector is not ours (`all`: every peer). A burst
	 * of writes reads the vector once more after the one it interrupted,
	 * not once per write.
	 */
	async push(all = false): Promise<void> {
		if (!this.endpoint || !this.peers.length || this.paused) return;
		if (this.pushing) return void (this.pushAgain = true);
		this.pushing = true;
		try {
			do {
				this.pushAgain = false;
				const vector = all ? '' : (await must(['--db', this.db, ...vectorArgv()])).trim();
				for (const p of this.peers) {
					if (!all && this.inStep.get(p.endpoint) === vector) continue;
					// Its vector is known again only as the session ends: a read
					// that writes a cache (`dayview --digests`) dialed it (da-398aw).
					if (this.serves.has(p.endpoint)) this.held.add(p.endpoint);
					else void this.dial(p);
				}
				all = false;
			} while (this.pushAgain);
		} finally {
			this.pushing = false;
		}
	}

	/** `asked`: a person waits on it, and the member is reached in 5 s, not the idle minute (da-612uv). */
	async dial(p: Peer, asked = false): Promise<void> {
		if (this.busy.has(p.endpoint)) return void this.again.add(p.endpoint);
		let ended = () => {};
		this.busy.set(p.endpoint, new Promise((r) => (ended = r)));
		const dials = `${p.endpoint} ${this.seen.get(p.endpoint) ?? ''}`;
		this.note(`dialing ${p.label}\n${tried(p.addr)}`, 'DEBUG', undefined, dials);
		try {
			this.done(p.endpoint, await ask<SyncReport>(this.db, { op: 'dial', addr: p.addr, asked }));
		} catch (e) {
			this.errors.set(p.endpoint, (e as Error).message);
			this.erred.set(p.endpoint, Date.now());
			// A member not reached is offline, as most are most of the time, and one busy or in a
			// session with this copy already syncs it there: no alarm (da-yts41).
			// The address tried, so a member never reached says where it was looked for (da_0qytjlc9).
			const { message, busy } = e as Error & { busy?: boolean };
			const away = !busy && !fails(message);
			this.noteEnd(dialWords(p.label, message, !!busy, tried(p.addr), AGAIN), message, dials, away && this.away.has(p.endpoint));
			if (away) this.away.add(p.endpoint);
			this.failedLast.add(p.endpoint);
		} finally {
			this.busy.delete(p.endpoint);
			this.settled();
			this.post();
			if (this.again.delete(p.endpoint)) void this.push();
			ended();
		}
	}

	/**
	 * Dial every peer once more and wait for it (da-48g3o): after a dial
	 * under way, which may have begun before the peer came up. A dial begun
	 * since that one ended counts as this one: a poll for a free peer lost
	 * the race to the leader's own re-dials for as long as the peer was down.
	 */
	async syncNow(): Promise<void> {
		if (!this.endpoint || this.paused) return;
		await Promise.all(
			this.peers.map(async (p) => {
				// A dial given way to a session between the two copies waits that
				// session out and dials again, as `datum sync` does (da-221fe), so
				// the day view's dim lasts until the sync lands (da-vjhju): the
				// peer's session may be served here, or one it still holds with
				// this copy before a reload, until that connection times out.
				// The wait is bounded, and the next dial is what says the session
				// is over: an end never heard (a dead worker, a rekey) is found
				// out by a dial that no longer gives way.
				// Each wait is said as it begins (`waits`), for a bare `sync` to show (da_n1n0lfj4).
				const endpoint = this.endpoint;
				const wait = (words?: string) => (words ? (this.waits.set(p.endpoint, words), this.note(words, 'DEBUG')) : (this.waits.delete(p.endpoint), this.post()));
				try {
					for (;;) {
						if (this.busy.has(p.endpoint)) wait(`waiting for the sync with ${p.label} under way to end`);
						await this.busy.get(p.endpoint);
						wait(this.busy.has(p.endpoint) ? undefined : `dialing ${p.label}`);
						await (this.busy.get(p.endpoint) ?? this.dial(p, true));
						if (this.paused || this.endpoint !== endpoint || !this.errors.get(p.endpoint)?.endsWith(CARRIED)) return;
						const served = this.serves.has(p.endpoint);
						wait(served ? `waiting for ${p.label}'s session with this copy to end` : `${p.label} ${CARRIED}: dialing again in ${RETRY_MS / 1000} s`);
						await new Promise<void>((r) => {
							setTimeout(r, served ? PULL_MS : RETRY_MS);
							if (served) this.unserved.set(p.endpoint, [...(this.unserved.get(p.endpoint) ?? []), r]);
						});
					}
				} finally {
					wait();
				}
			})
		);
	}

	/**
	 * A bare `sync` typed on the page (da-5lpeg): every member now, then how
	 * each went, as `datum sync` says it. Null where this copy dials nothing
	 * — in no chain, or paused — which the CLI says in its own words.
	 * Before the setup is read it waits for the read under way, and one
	 * that failed is its answer: `lead` backs off up to a pull (da-i97ef).
	 * A member says only what this round did: one it did not dial (paused,
	 * or the endpoint changed meanwhile) is not synced, not its last session.
	 */
	async said(): Promise<Said | null> {
		if (!this.read) await this.reading;
		if (!this.endpoint || this.paused) return null;
		// A join kept: tried now, and said as it stands (da-4qpwf).
		if (this.pendingJoin) {
			await this.redeem();
			if (this.pendingJoin) return { lines: [pendingWords(this.pendingJoin, this.lastTry)], ok: !this.pendingJoin.refused };
		}
		if (!this.peers.length) return { lines: ['no sync peers: `sync chain invite` makes an invite'], ok: true };
		const since = Date.now();
		await this.syncNow();
		const each = this.peers.map((p) => {
			const error = (this.erred.get(p.endpoint) ?? -1) >= since ? this.errors.get(p.endpoint) : undefined;
			const report = (this.seen.get(p.endpoint) ?? -1) >= since ? this.reports.get(p.endpoint) : undefined;
			// Across a sync floor no entry synced: as natively, no member synced (da-52vdj).
			return error || !report ? { line: `${p.label}: ${error ?? 'not synced'}`, ok: false } : { line: reportLine(report), ok: !report.floor };
		});
		return {
			lines: [`syncing with ${this.peers.map((p) => p.label).join(', ')}`, ...each.map((e) => e.line)],
			ok: each.some((e) => e.ok)
		};
	}

	/**
	 * Redeem the pending join, if a member answers (da-4qpwf): the leader's
	 * as it starts and at every pull, until a member admits this copy, or
	 * refuses it for good, which the CLI keeps on the join and says.
	 */
	redeem(): Promise<SyncReport | null> {
		if (!this.endpoint || !this.pendingJoin || this.pendingJoin.refused || this.paused || this.redeeming || this.connecting) return Promise.resolve(null);
		return (this.redeeming = (async () => {
			try {
				const report = await ask<SyncReport | null>(this.db, { op: 'redeem' }).catch((e: Error) => (this.joinFailed(e.message), null));
				this.joinFailed();
				if (report) this.done(report.id, report);
				else await this.refresh();
				return report;
			} finally {
				this.redeeming = undefined;
				this.progress();
			}
		})());
	}

	/** Log the dials of a join that failed, one line a round, or `why` where it dialed no one (da_darmwrph). */
	joinFailed(why?: string): void {
		const words = this.tries.splice(0).map(({ addr, label, error, busy }) => {
			const id = (JSON.parse(addr) as { id: string }).id;
			const name = this.pendingJoin?.devices?.find((d) => d.id === id)?.label ?? label;
			const at = addr.includes('"Relay"') ? tried(addr) : `${tried(addr)}, no relay`;
			return { text: `${name ? `${name} ` : ''}${id.slice(0, 10)}: ${error}\ntried ${at}`, failure: fails(error, busy) };
		});
		if (!words.length && why) words.push({ text: why, failure: fails(why) });
		if (!words.length) return;
		this.lastTry = words.at(-1)!.text.replaceAll('\n', ', ');
		const failure = words.some((w) => w.failure);
		// A join refused as busy tries again and again: each answer once.
		this.note(['could not join', ...new Set(words.map((w) => w.text))].join('\n'), failure ? 'ERROR' : 'INFO', failure ? 'session' : undefined);
	}

	/** A line for the logs, an error where it is a `trouble`. */
	note(text: string, level: SyncLevel, trouble?: SyncLogLine['trouble'], dials?: string): void {
		this.log = logged(this.log, { at: Date.now(), text, level, error: trouble && true, trouble, dials });
		this.post();
	}

	/** A session that did not go through: a failure, or a copy busy or offline, whose own `error` is for a debugger; `said`: all there is to say again. */
	noteEnd({ text, failure }: Ended, error: string, dials?: string, said = false): void {
		if (failure) this.failed = text;
		else this.note(error, 'DEBUG', undefined, dials);
		if (!said) this.note(text, failure ? 'ERROR' : 'INFO', failure ? 'session' : undefined, failure ? undefined : dials);
	}

	/** An apply moved on, `done` over every session open; undefined once it is over. */
	progress(applying?: { done: number; of: number }): void {
		this.applying = applying && { done: applying.done, of: applying.of };
		for (const t of this.times.values()) t.left = applying ? applying.of - applying.done : 0;
		this.post();
	}

	/** The times of the session with `peer`; one not yet known shares ''. */
	timesOf(peer = ''): SyncTimes {
		let times = this.times.get(peer);
		if (!times) this.times.set(peer, (times = new SyncTimes((text, level) => this.note(document.hidden ? `${text}\npage hidden` : text, level))));
		return times;
	}

	/** A session ended: the count of an apply goes with the last one open. */
	settled(): void {
		if (!this.carried.size && !this.serves.size) this.applying = undefined;
	}

	/** A session that ended well, dialed or served. */
	done(id: string, report: SyncReport): void {
		this.seen.set(id, Date.now());
		this.errors.delete(id);
		this.away.delete(id);
		// One that refused ops or left some waiting kept them back, which the pane says (da_immyclv1).
		const kept = !!(report.refused_why || report.held_why);
		this.failed = kept ? endedWords(report) : undefined;
		// A session that moved nothing after one that moved nothing is no news: the dials every pull would fill the log.
		const quiet = (r?: SyncReport) => !!r && !r.sent && !r.got && !r.conflicts && !r.refused_why && !r.held_why && !r.floor;
		// The session after a failure is logged, quiet or not: the log ends on the recovery.
		const recovered = this.failedLast.delete(id);
		if (recovered || !(quiet(report) && quiet(this.reports.get(id)))) this.note(endedWords(report), kept ? 'WARN' : 'INFO', kept ? 'session' : undefined);
		this.reports.set(id, report);
		this.inStep.set(id, JSON.stringify(report.vector));
		if (report.got) void this.push().catch(() => {});
		// A peer this leader does not list yet: admitted in a session that was
		// cut short (da-idw54), which the leader hears of only once that dead
		// connection times out, ~35 s on.
		const unknown = !this.peers.some((p) => p.endpoint === id);
		// What came in may be a chain record, and with it a notice (da-8fucg).
		if (report.got || report.added || this.joining || unknown) void this.refresh();
	}

	serving(peer: string, on: boolean): void {
		const n = (this.serves.get(peer) ?? 0) + (on ? 1 : -1);
		if (n > 0) this.serves.set(peer, n);
		else {
			this.serves.delete(peer);
			this.unserved.get(peer)?.forEach((r) => r());
			this.unserved.delete(peer);
		}
		this.post();
	}

	/** A session this endpoint dialed to `peer` passed its handshake (`on`), or ended. */
	carrying(peer: string, on: boolean): void {
		const n = (this.carried.get(peer) ?? 0) + (on ? 1 : -1);
		if (n > 0) this.carried.set(peer, n);
		else this.carried.delete(peer);
		if (on) this.note(`${this.named(peer) ?? 'a device'} answered`, 'DEBUG');
		this.post();
	}

	named(id?: string): string | undefined {
		return this.peers.find((p) => p.endpoint === id)?.label;
	}

	served(e: Extract<SyncEvent, { served: string }>): void {
		// `serving` said it ended, a `sync diff` too; the push reads the
		// vector before it compares, after `done` below has kept this one's.
		if (this.held.size) {
			this.held.clear();
			void this.push().catch(() => {});
		}
		// A `sync diff` this copy answered moved nothing, and is no session (da-n0ruf).
		if ('report' in e && e.report.diffed) return;
		if ('report' in e) {
			this.done(e.report.id, e.report);
			this.settled();
		}
		// One that failed may have admitted its peer all the same: a join
		// whose first sync was cut short (da-idw54). It leaves another
		// session's apply shown: a member refused as busy, mid-join, blanked
		// the join's count until its next chunk (da-dwm2y). One refused as busy
		// is no failure: `failed` keeps what stopped the session it waits on (da_immyclv1).
		else {
			this.noteEnd(servedWords(this.named(e.peer), e.error, !!e.busy, AGAIN), e.error);
			// One that failed before its handshake names no peer: every peer's next is logged.
			for (const p of this.peers) this.failedLast.add(p.endpoint);
			void this.refresh().catch(() => {});
		}
		this.post();
	}

	async call(c: Call): Promise<unknown> {
		if (c.op === 'sync') return this.syncNow();
		if (c.op === 'said') return this.said();
		if (c.op === 'connect') {
			await this.start();
			// A background redeem already dialing is waited out, not raced: both would send
			// the one invite, and the second read «invite already used» (da-smeca).
			const kept = this.pendingJoin?.chain;
			let redeemed: SyncReport | null = null;
			// One that failed admitted nothing, and the join dials.
			while (this.redeeming) redeemed = await this.redeeming.catch(() => null);
			// The join is kept before it dials: no background redeem of it meanwhile, which
			// would take the invite from under the person's own (da-4qpwf).
			this.connecting = true;
			try {
				// That redeem admitted this copy to the chain this link joins: the join is done.
				const about = redeemed && kept ? await ticketAbout(c.ticket).catch(() => undefined) : undefined;
				// The admit records the name it joins as, so the inviter holds it at once.
				const label = c.label ?? suggestedLabel(this.db);
				const joined = about?.chain && about.chain === kept ? redeemed : null;
				const report = joined ?? (await ask<SyncReport>(this.db, { op: 'connect', ticket: c.ticket, label }).finally(() => (this.joinFailed(), this.progress())));
				// No member answered: the join is kept, and redeemed once one does (da-4qpwf).
				if (report.pending) {
					await this.refresh();
					return report;
				}
				this.done(report.id, report);
				// Admitted to a chain, it says what it is (`datum sync chain join`):
				// a name it was told as told, else none: the chain assembles one (da-xijlw).
				// Its peers hear on the next sync, as natively: pushed on, it dialed
				// the inviter, whose invite has ended, and held the page's one
				// session until the dial timed out (da-qlffb).
				await this.refresh();
				const named = c.label ? renameArgv(c.label) : unsetRenameArgv();
				// A name given while its admission waited (da_baqj2fba) stands: the CLI kept
				// it and wrote it as the admission applied, so the refresh above read it.
				if (this.chain && this.label === label) await cli(['--db', this.db, ...named], undefined, true);
				return report;
			} finally {
				this.connecting = false;
			}
		}
		// An invite the page wrote already (the Sync widget, approved with a
		// passkey in the tab tapped — da-bjxts), or a new one.
		const invite: Invite = c.invite ?? JSON.parse(await must(['--db', this.db, ...newInviteArgv()]));
		// The first invite starts the chain, and with it the endpoint; an
		// account's own, of a chain this copy is not in yet, needs the endpoint.
		await (c.chain ? this.start() : this.refresh());
		// Any member can admit the redeemer.
		const also = c.also ?? JSON.stringify(this.peers.map((p) => JSON.parse(p.addr)));
		// What the redeemer is asked before it joins (da-l9kdr).
		// An agent's code may never expire (da-bdyor): its `expires` is empty, and the ticket says none.
		const expires = invite.expires ? Math.floor(Date.parse(invite.expires) / 1000) : undefined;
		const from = c.chain ? 'a device of your account' : this.label;
		const about = JSON.stringify({ from, chain: c.chain ?? this.chainId, expires, db: this.db, role: invite.role, agent: invite.agent, fields: invite.fields, reads: invite.reads, vault: invite.vault ?? undefined } satisfies TicketAbout);
		return ask<string>(this.db, { op: 'ticket', secret: invite.secret, also, about });
	}

	state(): SyncState {
		const now = Date.now();
		const peers: Record<string, PeerState> = {};
		for (const p of this.peers) {
			const at = [this.seen.get(p.endpoint), Date.parse(p.last_synced ?? '')].filter((t): t is number => Number.isFinite(t));
			const lastSeen = at.length ? Math.max(...at) : undefined;
			// A dial is online only once its peer answers its handshake (da-6boja).
			const open = this.carried.has(p.endpoint) || this.serves.has(p.endpoint);
			const reach: Reach = open
				? 'online'
				: lastSeen !== undefined && now - lastSeen < reachableMs()
					? 'reachable'
					: 'offline';
			// Busy and not open: a dial in flight that its peer has not answered yet.
			const trying = !open && this.busy.has(p.endpoint) ? true : undefined;
			peers[p.endpoint] = { label: p.label, reach, lastSeen, trying, error: this.errors.get(p.endpoint), waiting: this.waits.get(p.endpoint) };
		}
		const { db, endpoint, paused, vaulted, applying, notices, relayed, unrelayed, relayAt, broken, failed, log } = this;
		return { db, endpoint, paused, vaulted, applying, notices, relayed, unrelayed, relayAt, broken, failed, log, peers };
	}

	post(): void {
		const state = this.state();
		states.update((all) => ({ ...all, [this.db]: state }));
		channel?.postMessage({ state });
		// A reach ages without anything else posting (a dial waiting, say): post again as the first one lapses (da-cn3qz).
		clearTimeout(this.lapse);
		const lapses = Object.values(state.peers).flatMap((p) => (p.reach === 'reachable' ? [p.lastSeen! + reachableMs() - Date.now()] : []));
		if (lapses.length) this.lapse = setTimeout(() => this.post(), Math.max(0, Math.min(...lapses)) + 1);
	}
}

/** A vault exchange that failed on the page's side (a grant Dropbox ended): noted, so `sync vault --json` says it. */
function vaultFailed(db: string, e: unknown): void {
	console.warn(`sync vault ${db}:`, e);
	void cli(['--db', db, ...vaultFailedArgv()], (e as Error)?.message ?? String(e), true).catch(() => {});
}

/** One vault exchange of `db` now, done: its leader's, where this tab leads it (da_qq995hf3). */
export async function vaultNow(db: string): Promise<void> {
	const leader = led.get(db);
	if (leader?.vaultNow) return leader.vaultNow();
	await exchangeVault(db, { run: (argv, stdin) => vaultCli(argv, stdin), fetch: (...a) => fetch(...a) }).catch((e) => vaultFailed(db, e));
}

/**
 * Read `db`'s vault through the account's door (docs/sync-vault.md §1.8, da_qq995hf3): the passkey asked once,
 * where this tab holds no PRF output, held for its sign-in, then an exchange. Another account's passkey is refused.
 */
export async function vaultByPasskey(db: string): Promise<void> {
	const prf = heldPrf() ?? (await signIn()).prf;
	const { key } = JSON.parse(await ran(accountArgv(), [`DATUM_ACCOUNT=${prf}`])) as { key: string };
	if (key !== get(account)?.key) throw new Error(NOT_THE_PASSKEY);
	holdPrf(prf);
	await vaultNow(db);
}

/** Lead `db`'s sync for as long as this tab lives. */
async function lead(db: string): Promise<void> {
	const leader = new Leader(db);
	led.set(db, leader);
	// Until the first read of its setup succeeds, a leader has no endpoint and
	// pushes nothing, so one that failed once — taking over from a closed tab,
	// say — never synced again, every tab's writes with it (da-zyox0). It backs
	// off, so one that never succeeds costs a process per pull, not per 2 s.
	for (let wait = RETRY_MS; ; wait = Math.min(wait * 2, PULL_MS)) {
		try {
			await (leader.reading = leader.refresh());
			leader.read = true;
			leader.broken = undefined;
			break;
		} catch (e) {
			console.warn(`sync ${db}:`, e);
			leader.broken = (e as Error).message ?? String(e);
			leader.note(`sync could not start\nretrying in ${wait / 1000} s\n${leader.broken}`, 'ERROR', 'broken');
			await new Promise((r) => setTimeout(r, wait));
		}
	}
	// The sync vault (da-zi3ix): pulled and pushed at each pull, and after a
	// write, one exchange at a time, a call meanwhile making one more after it.
	// Its own writes are a session's, so none asks for another exchange; what
	// its apply wrote is this tab's to show, as a session's is (da_0ln86829).
	let vaulting: Promise<void> | null = null;
	let again = false;
	// Whether the exchange reached a store or failed: only then has the vault's row anything new to read.
	let reached = false;
	const run = async (argv: string[], stdin?: string) => {
		if (argv.includes('apply')) reached = true;
		const r = await vaultCli(argv, stdin);
		if (r.changed?.length && argv.includes('apply')) announceHere([db]);
		if (r.code === 0 && argv.includes('apply') && (JSON.parse(r.stdout) as VaultApplied).admitted) admitted();
		return r;
	};
	// Admitted by its passkey through the vault (da_yxjrlgek): it syncs from here on, and the account's pages list it
	// for the next device that signs in, joining nothing more here.
	const admitted = () => {
		void leader.refresh().catch(() => {});
		const prf = heldPrf();
		if (prf) void syncAccountRecord(prf, async () => null).catch((e) => console.warn(`sync ${db}: the account's list of devices was not signed again:`, e));
	};
	const vault = (): void => {
		if (vaulting) return void (again = true);
		// A redeem under way first, for a while: a member online admits this copy by an invite, which outlasts its passkey's replacement.
		vaulting = Promise.resolve(leader.redeeming && Promise.race([leader.redeeming, new Promise((r) => setTimeout(r, REDEEM_FIRST_MS))]))
			.catch(() => {})
			.then(() => exchangeVault(db, { run, fetch: (...a) => fetch(...a) }))
			.then(
				() => {},
				(e) => ((reached = true), vaultFailed(db, e))
			)
			.finally(() => {
				vaulting = null;
				if (reached) (reached = false), leader.vaulted++, leader.post();
				if (again) (again = false), vault();
			});
	};
	leader.vaultNow = async () => {
		while (vaulting) await vaulting;
		vault();
		await vaulting;
	};
	onAnyChange((session) => {
		if (session) return;
		void leader.push().catch(() => {});
		vault();
	}, db);
	// A database that does not sync has nothing to pull, nor any reach to age.
	void leader.redeem();
	setInterval(() => {
		if (leader.endpoint) void leader.push(true).catch(() => {});
		void leader.redeem();
		vault();
	}, PULL_MS);
	vault();
	// A phone's tab is frozen while its screen is off: woken, or back on a network, it dials every member at once
	// rather than at its next pull, so two browsers awake together meet (da_0qytjlc9).
	// `lead` runs once a database for the page's life, so these are never removed.
	const wake = (e: Event) => {
		if ((e.type === 'visibilitychange' && document.visibilityState !== 'visible') || !leader.endpoint) return;
		void leader.checkRelay();
		void leader.push(true).catch(() => {});
	};
	document.addEventListener('visibilitychange', wake);
	addEventListener('online', wake);
	// Reach ages, and the relay comes and goes: both posted as they change, within a quarter of the minute.
	setInterval(() => leader.endpoint && void leader.checkRelay(), reachableMs() / 4);
	void leader.syncNow().catch(() => {});
	await new Promise(() => {});
}

function listen(): BroadcastChannel {
	if (channel) return channel;
	channel = new BroadcastChannel(CHANNEL);
	channel.onmessage = ({ data }) => {
		if (data.state) states.update((all) => ({ ...all, [data.state.db]: data.state }));
		const leader = led.get(data.db);
		if (!leader) return;
		if (data.ask) leader.post();
		if (data.touched) void leader.refresh().catch(() => {});
		if (data.call)
			leader.call(data.call).then(
				(value) => channel?.postMessage({ reply: data.id, ok: true, value }),
				(e) => channel?.postMessage({ reply: data.id, ok: false, error: (e as Error).message })
			);
	};
	return channel;
}

/** Take part in `db`'s sync: lead it when this tab's turn comes. */
export function startSync(db: string): void {
	if (started.has(db) || typeof navigator === 'undefined' || !navigator.locks) return;
	started.add(db);
	listen().postMessage({ db, ask: true });
	void navigator.locks.request(`datum-sync:${db}`, () => lead(db));
}

/** Run `c` on `db`'s leader, this tab or another — once there is one. */
async function call<T>(db: string, c: Call): Promise<T> {
	startSync(db);
	// The channel never delivers to its sender, so a request is posted only
	// once another tab is seen to lead; `lead` records this one first thing.
	for (;;) {
		const leader = led.get(db);
		if (leader) return leader.call(c) as Promise<T>;
		const { held = [] } = await navigator.locks.query();
		if (held.some((l) => l.name === `datum-sync:${db}`) && !led.has(db)) break;
		await new Promise((r) => setTimeout(r, 50));
	}
	const id = crypto.randomUUID();
	const ch = listen();
	return new Promise((resolve, reject) => {
		const hear = ({ data }: MessageEvent) => {
			if (data.reply !== id) return;
			ch.removeEventListener('message', hear);
			if (data.ok) resolve(data.value);
			else reject(new Error(data.error));
		};
		ch.addEventListener('message', hear);
		ch.postMessage({ db, id, call: c });
	});
}

/**
 * A ticket for another copy to redeem (`datum sync chain invite`): for the
 * invite whose `secret` is given, or a new one, starting an open chain when
 * the database is in none.
 */
export async function syncOffer(db: string, invite?: Invite): Promise<string> {
	// Signed in, this tab writes it, as the account (da-nf1p4): the leader may
	// be another tab's. The account an admin, the passkey approves it (da-k04lr).
	if (!invite && accountEnv().length) invite = await (await import('./syncView.js')).newInvite(db);
	return call<string>(db, { op: 'offer', invite });
}

/** `argv` through the seam, with this tab's account; its stdout, or its failure thrown. */
async function ran(argv: string[], env?: string[]): Promise<string> {
	const r = await run(argv, undefined, undefined, undefined, undefined, env);
	if (r.code !== 0) throw cliError(r.stderr);
	return r.stdout;
}

/**
 * Sign this tab in to sync with a passkey's PRF output (da-nf1p4): the
 * passkey's (`signIn`, `make` naming a new one), or `secret` when given (a
 * test's). The account key, as the CLI derives it, comes back.
 */
export async function syncSignIn(make?: string, secret?: string): Promise<string> {
	return (await signedIn(make, secret)).key;
}

/**
 * [`syncSignIn`], and the PRF output it signed in with, for the acts done as it signs in (da-k04lr). A new
 * passkey's public key is kept as the account's, its chains' admin passkey (da-wsx4k), proven by its create;
 * the assertion proves a stored one, and recognises a passkey made elsewhere among the chains' admins. `tap`
 * offers the sign-in a tap of its own where the browser refuses it after the create (da-9xx29).
 */
export async function signedIn(make?: string, secret?: string, tap?: Tap): Promise<{ key: string; prf: string }> {
	const asked = secret ? null : await signIn(make, tap);
	const prf = secret ?? asked!.prf;
	const { key, kept } = JSON.parse(await ran(accountArgv(), [`DATUM_ACCOUNT=${prf}`])) as { key: string; kept: string };
	if (asked?.passkey) keepPasskey(key, asked.passkey);
	signedInBy = asked && { ...asked.proof, key };
	setAccount(kept, key);
	holdPrf(prf);
	if (asked) await heard(asked.proof);
	return { key, prf };
}

/**
 * This tab's sign-in assertion and its account, in memory alone: the account's own passkey, since its PRF
 * output is the account, where an approval may be any admin's. Stored, anything on the origin could forge one.
 */
let signedInBy: (Proof & { key: string }) | null = null;
const ours = () => (signedInBy && signedInBy.key === get(account)?.key ? signedInBy : null);

/** The credential id of the passkey this tab signed in with, if it did since it loaded. */
export const signedInWith = (): ArrayBuffer | undefined => ours()?.id;

/**
 * An assertion made in this tab, a sign-in's or an approval's: the stored passkey of the account proven, if it
 * made it, and its admin key returned. A proof verifies once, so a caller asks this, not `signedBy` again.
 */
export async function heard(p: Proof): Promise<string | null> {
	const hint = accountPasskey();
	const admin = hint && adminKeyOf(hint);
	if (!hint || !admin || !(await signedBy(admin, p))) return null;
	prove(hint);
	keepPasskeyId(p.id);
	return admin;
}

/** Said where the passkey that approved is not the one kept for the account. */
export const NOT_THE_PASSKEY = 'That passkey is not the one kept for your account here: approve with the passkey you sign in with.';

/**
 * Whether this tab has the account's passkey proven (`provenPasskey`), finding it among `admins`, the chains'
 * here, by the sign-in's assertion where it must (da-wsx4k): a passkey synced from the device that made it,
 * whose public key only the create said.
 */
export async function recognise(admins: { key: string; label: string }[]): Promise<boolean> {
	const key = get(account)?.key;
	if (!key) return false;
	if (provenPasskey()) return true;
	const p = ours();
	for (const a of p ? admins : []) {
		const passkey = adminPasskey(a.key, a.label);
		if (passkey && p && (await signedBy(a.key, p))) {
			keepPasskey(key, passkey);
			return true;
		}
	}
	// The proof verifies once: another call may have had it meanwhile (`heard`, or this for fewer admins).
	return !!provenPasskey();
}

/**
 * Ask the passkey once and prove by its assertion the account's sign-in passkey, the one kept here or one of
 * `admins` (da-eyxgc): a chain's admins, or those it removed, where an unlocked chain names none. Another
 * account's passkey is refused, its PRF output being that account. Whether it is proven, and the PRF output,
 * which signs the account record while it is in hand (da-wfa65).
 */
export async function proveSignIn(admins: { key: string; label: string }[]): Promise<{ proven: boolean; prf: string }> {
	const asked = await signIn();
	const { key } = JSON.parse(await ran(accountArgv(), [`DATUM_ACCOUNT=${asked.prf}`])) as { key: string };
	if (key !== get(account)?.key) throw new Error(NOT_THE_PASSKEY);
	signedInBy = { ...asked.proof, key };
	await heard(asked.proof);
	return { proven: await recognise(admins), prf: asked.prf };
}

/**
 * Sign this tab in with a passkey (da-nf1p4), a new one when `name` gives its
 * label (none given, nothing is done), and join the account's chains this
 * device is not in yet (da-rnxp4) while the passkey's answer is in hand:
 * nothing keeps it after (da-k04lr). The Sync widget's, the welcome's and
 * the gear's, so they say the same (da-zkmjo): what the account record
 * listed and what became of each chain, in one line (da-0u543), and `ok`
 * where each is here or on its way. `tap` as `signedIn` takes it, and
 * `device` as `syncAccountRecord` does: asked this device's name before a
 * chain is joined (da-ec397).
 */
export async function passkeySignIn(
	name?: () => Promise<string | null | undefined>,
	tap?: Tap,
	device?: DeviceNamer
): Promise<{ said: string; ok: boolean } | null> {
	if (!(await prfOffered())) throw new Error(NO_PRF);
	const label = name && (await name());
	if (name && !label) return null;
	const { prf } = await signedIn(label || undefined, undefined, tap);
	return signInWords(await syncAccountRecord(prf, device));
}

/**
 * What asks this device's name, offering one, and why the last was `refused`: the name typed, empty for none, or
 * null to join nothing now.
 */
export type DeviceNamer = (offered: string, refused?: string) => Promise<string | null>;

/** What a sign-in says of the account record it read (da-0u543). */
export function signInWords(r: AccountRead): { said: string; ok: boolean } {
	if (!r.held) return { said: NO_CHAIN_LIST, ok: false };
	if (!r.listed.length) return { said: NO_CHAINS_LISTED, ok: false };
	const said = r.listed.map((l) => {
		if (l.here) return `${l.here} is already here`;
		const j = r.joined.find((j) => j.chain === l.chain);
		if (!j) return `${l.db} was not joined`;
		if (j.refused) return `${j.db} was not joined: ${j.refused}`;
		if (j.report?.pending) return `joined ${j.db} (it syncs once another device in it is online${j.report.said ? `: ${j.report.said}` : ''})`;
		return `joined ${j.db}`;
	});
	const n = r.listed.length;
	const ok = r.listed.every((l) => l.here || r.joined.some((j) => j.chain === l.chain && !j.refused));
	return { said: `Your account lists ${n} ${n === 1 ? 'chain' : 'chains'}: ${said.join('; ')}.`, ok };
}

/** Said where the account record lists no chain at all (da-0u543). */
export const NO_CHAINS_LISTED =
	'Your account lists no chains: on a device that has your data, make its chain your account’s («Use login key as admin» in Sync), then sign in here again.';

/**
 * A sign-in that found no chain list on the relay (da-hapmy), its two causes: a chain is listed only once the
 * account is its admin, and the list lapses after its signing: a year on datum's relay, 7 days on n0's (vividn's was the first, 2026-12-02; da-7rvvleun).
 */
export const NO_CHAIN_LIST =
	'Signed in, but the relay listed no chains of this account, so none from another device was joined. A chain is listed once this account is its admin («Use login key as admin» in Sync on a device that has it), and the list lapses a year after it was last renewed («Renew with passkey» there). Then sign in here again.';

/**
 * Join `chain`, the signed-in account's, into `db` with no other device's
 * invite (da-nf1p4): an invite the account key signs, redeemed through
 * `members` (each an address as JSON), which write it as an admin's and
 * admit this copy. No member online, the join is kept and redeemed once one
 * is (da-4qpwf).
 */
export async function accountJoin(db: string, chain: string, members: string[], prf: string, label?: string): Promise<SyncReport> {
	const invite = JSON.parse(await ran(['--db', db, ...accountArgv(chain)], [`DATUM_ACCOUNT=${prf}`])) as Invite;
	const ticket = await call<string>(db, { op: 'offer', invite, chain, also: `[${members.join(',')}]` });
	return syncConnect(db, ticket, label);
}

/**
 * Sign in the `datum sync login` that `link` names (da-mzqs4) to this tab's
 * account: the CLI here seals the PRF output to the device key the link
 * names, with its nonce, and the sync worker sends it over the relay from an
 * endpoint of the moment. The CLI's refusal is thrown.
 */
export async function syncLogin(link: string, prf?: string): Promise<void> {
	if (!accountEnv().length) throw new Error('not signed in');
	// The account goes to the CLI: the passkey is asked for it, unless it just was (da-k04lr).
	prf ??= (await signIn()).prf;
	const { message } = JSON.parse(await ran(accountSealArgv(link), [`DATUM_ACCOUNT=${prf}`])) as { message: string };
	const key = hexOf(crypto.getRandomValues(new Uint8Array(32)).buffer);
	await ask('', { op: 'login', link, key, relay: relay(), message });
}

/**
 * What reading the account record found (da-0u543): whether the relay held one; each chain it lists, with
 * `here` the database already holding or joining it; and each joined, its report or why it was refused.
 */
export interface AccountRead {
	held: boolean;
	listed: { chain: string; db: string; here: string | null }[];
	joined: { chain: string; db: string; report?: SyncReport; refused?: string }[];
}

/**
 * The pkarr relays, read in this order (da-7rvvleun): datum's own, which keeps a record a year past its
 * signing, then n0's (iroh's `N0_DNS_PKARR_RELAY_PROD`), which keeps it 7 days (iroh-dns-server's
 * `eviction`). Spelled as `DATUM_SYNC_PKARR` is, `URL[#days],…`, 7 days where unsaid; a test names its own
 * as `datum.pkarrRelay`.
 */
const PKARR = 'https://pkarr.datum.day/pkarr#365,https://dns.iroh.link/pkarr';
let recording: Promise<unknown> = Promise.resolve();
const lapsesAt = writable<number | null | undefined>(undefined);
/** When the account record the relays hold lapses on the last of them (ms); null where none holds one, undefined until read. */
export const recordLapses: Readable<number | null | undefined> = lapsesAt;
/** A relay body's signed time, ms: `sig ‖ time ‖ packet`, the time 8 bytes of µs. */
const signedOf = (hex: string): number => Number(BigInt(`0x${hex.slice(128, 144)}`) / 1000n);

function pkarrs(): { url: string; keptMs: number }[] {
	let list = PKARR;
	try {
		if (__DATUM_TEST_LEVERS__) list = localStorage.getItem('datum.pkarrRelay') ?? PKARR;
	} catch {
		/* the default */
	}
	return list
		.split(',')
		.map((r) => r.trim().split('#'))
		.filter(([url]) => url)
		.map(([url, days]) => ({ url, keptMs: (days && /^\d+$/.test(days) ? Number(days) : 7) * 86_400_000 }));
}

/**
 * When a relay body was signed (ms), where the key `name` (z-base-32) signed it as BEP44 has it (`sig ‖ seq ‖
 * packet`, the signature over `3:seqi<seq>e1:v<n>:<packet>`); else -1, ranking it below any that verifies.
 */
async function pkarrSigned(name: string, bytes: ArrayBuffer): Promise<number> {
	const body = new Uint8Array(bytes);
	const bits = [...name].map((c) => 'ybndrfg8ejkmcpqxot1uwisza345h769'.indexOf(c).toString(2).padStart(5, '0')).join('');
	if (body.length < 72 || bits.length < 256 || bits.includes('-')) return -1;
	const key = Uint8Array.from(bits.slice(0, 256).match(/.{8}/g) ?? [], (b) => parseInt(b, 2));
	const seq = new DataView(body.buffer, body.byteOffset).getBigUint64(64);
	const packet = body.subarray(72);
	const signed = new Uint8Array([...new TextEncoder().encode(`3:seqi${seq}e1:v${packet.length}:`), ...packet]);
	try {
		const k = await crypto.subtle.importKey('raw', key, { name: 'Ed25519' }, false, ['verify']);
		return (await crypto.subtle.verify('Ed25519', k, body.subarray(0, 64), signed)) ? Number(seq / 1000n) : -1;
	} catch {
		return -1;
	}
}

/**
 * The account record (`name`) the relays hold, all asked at once: the newest the account signed (one that does not
 * verify ranks last), hex, and the longest a relay holding it keeps it; null where none holds one. Throws only
 * where none answered.
 */
export async function relayRecord(name: string): Promise<{ held: string; keptMs: number } | null> {
	const relays = pkarrs();
	const got = await Promise.allSettled(relays.map((r) => fetch(`${r.url}/${name}`)));
	let [best, answered, failed] = [null as { held: string; keptMs: number; at: number } | null, false, undefined as unknown];
	for (const [i, g] of got.entries()) {
		if (g.status === 'rejected' || (!g.value.ok && g.value.status !== 404)) {
			failed ??= g.status === 'rejected' ? g.reason : new Error(`the account record could not be read (${g.value.status})`);
			continue;
		}
		answered = true;
		if (!g.value.ok) continue;
		const bytes = await g.value.arrayBuffer();
		const [held, at, keptMs] = [hexOf(bytes), await pkarrSigned(name, bytes), relays[i].keptMs];
		if (best?.held === held) best.keptMs = Math.max(best.keptMs, keptMs);
		else if (!best || at > best.at) best = { held, keptMs, at };
	}
	if (!answered) throw failed;
	return best && { held: best.held, keptMs: best.keptMs };
}

/**
 * The account record (da-rnxp4): read from the pkarr relay, each chain it
 * lists that this install holds no copy of joined as `accountJoin` does,
 * and published again with every chain of the account's on this device
 * (the CLI seals and signs it with the account's keys), so a device newly
 * signed in finds them. A device with none of its own publishes nothing,
 * so a new one never empties the record. It takes `prf`, the passkey's PRF
 * output, which signs it: so it is done as a passkey is asked, at a sign-in
 * and an approval, and not on a timer (da-k04lr); one at a time.
 *
 * It goes to every relay, best effort (da-7rvvleun): datum's own drops a
 * packet a year after the time it was signed at, n0's 7 days, and a PUT of
 * the same bytes keeps that time (iroh-dns-server's eviction, da-6vmak):
 * only signing again keeps the record. `recordLapses` is when the record
 * held lapses, which the Sync widget offers to renew. What it found
 * (`AccountRead`), read before this device published its own (da-hapmy):
 * a join refused is said there, and the rest go on. Where it joins any,
 * `device` asks this device's name first, offering the one kept or the
 * browser's, and the name it gives is kept and joined as (da-ec397); with
 * none, the chain assembles one, and cancelled, none is joined.
 */
export function syncAccountRecord(prf: string, device?: DeviceNamer): Promise<AccountRead> {
	const next = recording.then(() => accountRecord(prf, device));
	recording = next.catch(() => {});
	return next;
}

async function accountRecord(prf: string, device?: DeviceNamer): Promise<AccountRead> {
	const env = [`DATUM_ACCOUNT=${prf}`];
	const { name } = JSON.parse(await ran(accountArgv(), env)) as { name: string };
	const read = await relayRecord(name);
	const held = read?.held;
	lapsesAt.set(read ? signedOf(read.held) + read.keptMs : null);
	// The CLI lists every database it can see, and a database is seen once a
	// command names it: so each is named once, and the last run (and `--read`)
	// holds them all. Each run's record is the next one's `--with`.
	const dbs = (await listDatabases()).filter((d) => d !== '_internal');
	let body = held;
	let refused: unknown;
	// Each chain's pages of devices (da_buol0ko5), by name: a later run's wins.
	const pages = new Map<string, string>();
	for (const db of dbs.length ? dbs.map((d) => ['--db', d]) : [[]]) {
		const made = await ran([...db, ...accountRecordArgv(relay(), body)], env).catch((e) => void (refused = e));
		const out = made ? (JSON.parse(made) as { body: string | null; pages?: { name: string; body: string }[] }) : null;
		body = out?.body ?? body;
		for (const p of out?.pages ?? []) pages.set(p.name, p.body);
	}
	const found: AccountRead = { held: !!held, listed: [], joined: [] };
	if (held) {
		const read = JSON.parse(await ran(accountReadArgv(held), env)) as {
			listed: (AccountRead['listed'][number] & { vault?: string | null; pages?: string[] })[];
			joins: { chain: string; db: string; members: string[] }[];
		};
		found.listed = read.listed;
		const label = device && read.joins.length ? await named(read.joins[0].db, device) : undefined;
		// Cancelled: none is joined now, and the sign-in says so of each.
		for (const { chain, db, members } of label === null ? [] : read.joins) {
			const joined = await accountJoin(db, chain, members, prf, label ?? undefined).then(
				(report) => ({ report }),
				(e) => ({ refused: (e as Error).message })
			);
			found.joined.push({ chain, db, ...joined });
			const l = read.listed.find((l) => l.chain === chain);
			if ('report' in joined) await joinedDevices(db, chain, l?.vault ?? null, l?.pages ?? [], env).catch(() => {});
		}
	}
	// Past what one packet holds, the joins still happen; the record stays as it was.
	if (refused) throw refused;
	if (!body || body === held) return found;
	// The pages before the record that names them, best effort: a page no relay took lists no devices.
	await Promise.all([...pages].map(([n, b]) => putRecord(n, b).catch(() => {})));
	lapsesAt.set(await putRecord(name, body));
	return found;
}

/**
 * The devices the account's pages list for `chain` (da_buol0ko5), read from the relays at once and kept on `db`'s
 * pending join by the CLI, which opens them with the PRF output in `env`: so the Sync widget lists the chain's
 * devices, and its vault, before any of them is online. A page no relay holds ends the list there.
 */
async function joinedDevices(db: string, chain: string, vault: string | null, names: string[], env: string[]): Promise<void> {
	const pages = await Promise.all(names.map((n) => relayRecord(n).then((r) => r?.held ?? null, () => null)));
	await ran(['--db', db, ...accountDevicesArgv({ chain, vault, pages })], env);
}

/**
 * Put the account record `body` (hex) under `name` on every relay at once, best effort: when it lapses on the
 * last that took it. Throws only where none did.
 */
export async function putRecord(name: string, body: string): Promise<number> {
	const bytes = Uint8Array.from(body.match(/../g) ?? [], (h) => parseInt(h, 16));
	const put = await Promise.all(
		pkarrs().map((r) =>
			fetch(`${r.url}/${name}`, { method: 'PUT', body: bytes }).then(
				(p) => ({ keptMs: r.keptMs, ok: p.ok, status: p.status }),
				() => ({ keptMs: r.keptMs, ok: false, status: 0 })
			)
		)
	);
	const took = put.filter((p) => p.ok);
	if (!took.length) throw new Error(`the account record could not be published (${put.find((p) => p.status)?.status ?? 'no relay answered'})`);
	return signedOf(body) + Math.max(...took.map((p) => p.keptMs));
}

/**
 * The name `device` gives: checked as `--label` is, which reads no chain, so once for every join, and kept as
 * this device's. One the check refuses is asked again with the refusal's words, the passkey's answer still in
 * hand. Empty is none, the chain assembling one, and keeps the name kept; null is cancelled.
 */
async function named(db: string, device: DeviceNamer): Promise<string | undefined | null> {
	let [offered, refused] = [offeredDeviceName(), undefined as string | undefined];
	for (;;) {
		const label = (await device(offered, refused))?.trim();
		if (label === undefined) return null;
		if (!label) return undefined;
		const checked = await run(['--db', db, ...labelCheckArgv(label)]);
		if (checked.code === 0) {
			setDeviceName(label);
			return label;
		}
		[offered, refused] = [label, cliError(checked.stderr).message];
	}
}

/**
 * Read when the relays' account record lapses, into `recordLapses`: the
 * kept form names it, no passkey asked. After any publish under way, so it
 * never sets an older time over a newer.
 */
export function readRecordSigned(): Promise<void> {
	const next = recording.then(async () => {
		const { name } = JSON.parse(await ran(accountArgv())) as { name: string };
		const read = await relayRecord(name);
		lapsesAt.set(read ? signedOf(read.held) + read.keptMs : null);
	});
	recording = next.catch(() => {});
	return next;
}

const hexOf = (b: ArrayBuffer): string => [...new Uint8Array(b)].map((x) => x.toString(16).padStart(2, '0')).join('');

/** The link a browser opens to redeem `ticket` (da-l9kdr): the ticket in the fragment, which no server sees. */
export function joinLink(ticket: string): string {
	return new URL(`/sync/join#${ticket}`, location.origin).href;
}

/** What a ticket or join link says of itself — who made it, its chain, when it expires; never its secret. */
export function ticketAbout(ticket: string): Promise<TicketAbout> {
	return ask('', { op: 'about', ticket });
}

/** The database a bare `sync chain invite` typed on the page asked an invite of (da-5g0nk), until the Sync widget starts it. */
export const inviting = writable<string | null>(null);

/**
 * `sync chain join <TICKET|LINK>` typed on the page (da-l9kdr): the page's
 * CLI has no network, so the ticket goes to the sync worker (`syncConnect`),
 * and the result says what native `join` says. The argv it echoes holds
 * no ticket. A bare `sync chain invite` (da-5g0nk) waits for a redeemer, which
 * no prompt line can show, so it opens the Sync widget with the invite under
 * way there (da-s9r58). A bare `sync` syncs now (`syncHere`). Null for
 * anything else — `--help` and an invite's flags too — which runs as typed.
 */
export function syncCommand(argv: string[]): Promise<RunResult> | null {
	const said = words(argv);
	// `-v` too (da_n1n0lfj4): the page's CLI has no network, so it would refuse it.
	if (said[0] === 'sync' && said.slice(1).every((w) => w === '-v' || w === '--verbose')) return syncHere(argv, said.length > 1);
	if (chainArgs(argv, 'invite')?.length === 0) return inviteHere(argv);
	const [ticket, ...rest] = chainArgs(argv, 'join') ?? [];
	if (!ticket || ticket.startsWith('-') || rest.length) return null;
	const shown = argv.map((w) => (w === ticket ? '<ticket>' : w));
	return syncConnect(dbOf(argv), ticket).then(
		(r) => ({
			argv: shown,
			code: 0,
			// No member answered: the join is kept, and redeemed once one does (da-4qpwf).
			stdout: r.pending
				? [r.said, `Joined: syncing starts when ${r.label ?? 'the inviting device'} or another device in the chain is online`].filter(Boolean).join('\n')
				: [
						r.left ? `this copy's own sync chain ${r.left[0]} (just itself) is replaced by sync chain ${r.left[1]}` : '',
						r.added ? `added sync peer ${r.label} (${r.id.slice(0, 10)})` : '',
						// Across a sync floor its words name the other copy (da-52vdj).
						reportLine(r)
					]
						.filter(Boolean)
						.join('\n'),
			stderr: ''
		}),
		(e) => ({ argv: shown, code: 1, stdout: '', stderr: `error: ${(e as Error).message}` })
	);
}

/**
 * A bare `sync` (da-5lpeg; vividn: «It should instead do `sync run`»)
 * syncs with every member now on the leader and says how each went, as
 * `datum sync` does, failing where none synced (da-9d6uy). In no chain, or
 * paused, the CLI answers as typed: it says so, and how to start one.
 * While it runs, the progress line says what it waits for, as the leader
 * posts it (da_n1n0lfj4); `verbose`, the answer keeps each of those lines.
 */
async function syncHere(argv: string[], verbose = false): Promise<RunResult> {
	const db = dbOf(argv);
	const { progress } = await import('./dbio.js');
	const steps: string[] = [];
	const off = states.subscribe((all) => {
		const s = all[db];
		const peers = Object.values(s?.peers ?? {});
		const step = [...peers.flatMap((p) => p.waiting ?? []), ...(s?.applying ? [`applying ${s.applying.done} of ${s.applying.of} ops`] : [])].join('; ');
		if (step && steps.at(-1) !== step) steps.push(step);
		progress.set(step || `syncing${peers.length ? ` with ${peers.map((p) => p.label).join(', ')}` : ''}…`);
	});
	let said: Said | null;
	try {
		said = await call<Said | null>(db, { op: 'said' });
	} catch (e) {
		return { argv, code: 1, stdout: '', stderr: `error: ${(e as Error).message}` };
	} finally {
		off();
		progress.set('');
	}
	if (!said) return run(argv);
	const stderr = said.ok ? '' : `error: none of ${said.lines.length - 1} peer(s) synced`;
	const [head, ...each] = said.lines;
	return { argv, code: said.ok ? 0 : 1, stdout: [head, ...(verbose ? steps : []), ...each].join('\n'), stderr };
}

async function inviteHere(argv: string[]): Promise<RunResult> {
	inviting.set(dbOf(argv));
	// Here and not at the top: the pure tests import this file, and the layout is the page's.
	await (await import('./layout/shell.js')).openPlace('sync');
	return { argv, code: 0, stdout: 'the invite is in the sync widget: scan its QR with the other device, or open its link there', stderr: '' };
}

/**
 * What a browser joining a chain is called unless told, until it describes
 * itself (da-uyyyg): it has no user or host, so its database's name. Then
 * its label is assembled as every member's is (da-xijlw).
 */
export function suggestedLabel(db: string): string {
	return `datum.day (${db})`;
}

/** Redeem `ticket` and sync (`datum sync chain join [--label]`): as `label`, or with none as the name the chain assembles (da-xijlw). */
export function syncConnect(db: string, ticket: string, label?: string): Promise<SyncReport> {
	return call(db, { op: 'connect', ticket, label });
}

/** Sync `db` with every member now, on its leader, and wait for it. */
export function syncNow(db: string): Promise<void> {
	return call(db, { op: 'sync' });
}

/** The databases this tab leads — whose endpoint, if any, is here. */
export function syncLeads(): string[] {
	return [...led.keys()];
}

/** How long a leave or a purge's departure waits for a sync to deliver it (da-2o19r). */
export function deliverMs(): number {
	return (shortTimeout() ?? 20) * 1000;
}

/** A leave or a purge the CLI refused because no member holds its departure yet (da-dsob1). */
export const unheld = (r: RunResult): boolean => r.code !== 0 && r.stderr.includes('no member holds');

/**
 * True once `db`'s leader, this tab or another, ends a session well after
 * `since` (ms since the epoch); false after `ms` with none, or at once when
 * it has no member to dial.
 */
export function syncedSince(db: string, since: number, ms: number): Promise<boolean> {
	return new Promise((resolve) => {
		// Spent: a session seen meanwhile would answer at once, and a caller's deadline never pass.
		if (ms <= 0) return resolve(false);
		let over = false;
		const end = (synced: boolean) => {
			if (over) return;
			over = true;
			clearTimeout(timer);
			// `subscribe` answers at once, before `stop` is set.
			queueMicrotask(() => stop());
			resolve(synced);
		};
		const timer = setTimeout(() => end(false), ms);
		const stop = states.subscribe((all) => {
			const peers = all[db] && Object.values(all[db].peers);
			if (peers?.some((p) => (p.lastSeen ?? 0) > since)) end(true);
			else if (peers?.length === 0) end(false);
		});
	});
}

/** Say that `db`'s sync setup changed (its chain): its leader reads it again. */
export function syncTouched(db: string): void {
	const leader = led.get(db);
	if (leader) void leader.refresh().catch(() => {});
	else listen().postMessage({ db, touched: true });
}

/** `argv`'s words, `--db` and its name left out wherever they stand. */
function words(argv: string[]): string[] {
	const words: string[] = [];
	for (let i = 0; i < argv.length; i++) {
		if (argv[i] === '--db') i++;
		else if (!argv[i].startsWith('--db=')) words.push(argv[i]);
	}
	return words;
}

/** The words after `sync chain <sub>` in `argv`; null for any other command. */
function chainArgs(argv: string[], sub: string): string[] | null {
	const [sync, chain, verb, ...rest] = words(argv);
	return sync === 'sync' && chain === 'chain' && verb === sub ? rest : null;
}

/**
 * `line` with every word a `sync chain join` could take as its ticket
 * written `<ticket>` — split as `syncCommand` reads it, so a `--db` anywhere
 * hides none — for the scrollback and the recall history, which keep no
 * secret.
 */
export function maskTicket(line: string): string {
	for (const word of chainArgs(shellSplit(line), 'join') ?? []) {
		if (word.startsWith('-')) continue;
		const esc = word.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
		line = line.replace(new RegExp(`(^|[\\s'"])${esc}(?=$|[\\s'"])`, 'g'), '$1<ticket>');
	}
	return line;
}

/**
 * The sync commands whose answer holds a secret (da-odkpz): `chain agent
 * --json` the agent's device key, `new-invite` an invite's, `account` the
 * account's kept key, `pending-join` the ticket it keeps, `vault grant` and
 * `vault forget` the vault's kept grant, `endpoint-key` the iroh secret key
 * (da_3vsg17qw).
 */
const SECRET_ANSWERS = [
	['chain', 'agent'],
	['new-invite'],
	['account'],
	['pending-join'],
	['vault', 'grant'],
	['vault', 'forget'],
	['endpoint-key']
];

/**
 * Whether `line` is one of them, its flags and their values anywhere: the
 * scrollback stores no secret on disk, so it keeps such a line's command and
 * not what it printed. A command not one of them read as one costs only its
 * stored output.
 */
export function answersSecret(line: string): boolean {
	const [sync, ...rest] = words(shellSplit(line));
	return sync === 'sync' && SECRET_ANSWERS.some((c) => rest.some((_, i) => c.every((w, j) => rest[i + j] === w)));
}

/** What the scrollback keeps in place of such an answer. */
export const SECRET_KEPT = 'output not kept: it held a secret';
