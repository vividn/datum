// Where a sync session's time goes, for the sync logs (da_1s22oxyu): a line a round, and one for the session,
// each only if it moved ops and took a second, so the syncs of a day's few entries do not push the rest out;
// whom it connected to, once it moves anything; and at DEBUG every run (da_g51rw4qh).
//
// Read off the CLI runs a session asks for (#lib/sync.ts): each round runs `sync pipe ops` once, so one's start ends
// the round before, as `verify` ends the last. What no run of its took is the wait on the peer and the relay.

import type { CliResult } from './dbProtocol.js';
import { count, moved, type SyncLevel } from './syncLog.ts';

/** A run, and the ms it waited and ran in all, as the page saw it. */
export interface Ran {
	argv: string[];
	stdin?: string;
	stdout: string;
	/** Absent from a run that failed before it was one. */
	ms?: CliResult['ms'];
	wall: number;
}

/** What takes less goes unsaid. */
const SAID_MS = 1000;

const secs = (ms: number) => (ms / 1000).toFixed(1);

class Span {
	readonly began: number;
	/** Its peer's name. */
	readonly peer: string;
	got = 0;
	sent = 0;
	bytes = 0;
	runs = 0;
	/** Ms by stage, in the order first spent; `r`, `w` and `sync` are OPFS's. */
	private readonly spent: Record<string, number> = { net: 0, queue: 0, start: 0, files: 0 };
	private readonly opfs = { r: 0, w: 0, sync: 0 };

	constructor(began: number, peer = 'a device') {
		this.began = began;
		this.peer = peer;
	}

	add(step: string, { stdin, stdout, ms, wall }: Ran): void {
		const lines = (s = '') => s.split('\n').filter(Boolean).length;
		if (step === 'apply') {
			this.got += lines(stdin);
			this.bytes += new Blob([stdin ?? '']).size;
		}
		if (step === 'ops') this.sent += lines(stdout);
		this.runs++;
		const { compile = 0, acquire = 0, instantiate = 0, run = 0, flush = 0, io = { read: 0, write: 0, sync: 0 } } = ms ?? {};
		const each = {
			queue: wall - compile - acquire - instantiate - run - flush,
			start: compile + instantiate,
			files: acquire,
			[['apply', 'verify'].includes(step) ? step : 'other']: run - io.read - io.write - io.sync
		};
		for (const [stage, n] of Object.entries(each)) this.spent[stage] = (this.spent[stage] ?? 0) + Math.max(0, n);
		this.opfs.r += io.read;
		this.opfs.w += io.write;
		this.opfs.sync += io.sync + flush;
	}

	/** Its seconds by stage, each kept whole where the line wraps, as two parts: `net 30.7 · queue 4.3 · apply 3.3`, `OPFS r 2.4 w 2.8 sync 0.2`. */
	stages(took: number): string[] {
		const said = (spent: Record<string, number>) => Object.entries(spent).flatMap(([stage, n]) => (n >= 50 ? [`${stage}\u00a0${secs(n)}`] : []));
		const runs = Object.values({ ...this.spent, net: 0, ...this.opfs }).reduce((a, b) => a + b, 0);
		const opfs = said(this.opfs);
		return [said({ ...this.spent, net: Math.max(0, took - runs) }).join(' · '), opfs.length ? `OPFS ${opfs.join(' ')}` : ''].filter(Boolean);
	}

	/** Its line, after `name`, with `left` ops to come; none if it moved nothing or was quick. */
	say(name: string, now: number, left = 0): string | undefined {
		const took = now - this.began;
		if (took < SAID_MS || !(this.got + this.sent)) return undefined;
		const rate = Math.round((this.got + this.sent) / (took / 1000));
		const eta = left && this.got ? `${count(left)} left, ${about((left * took) / this.got)}` : '';
		const runs = `${this.runs} run${this.runs === 1 ? '' : 's'}`;
		return [`${name}${moved(this.got, this.sent, this.bytes)} ${secs(took)} s ${count(rate)}/s`, eta, ...this.stages(took), runs].filter(Boolean).join('\n');
	}
}

/** `~40 s`, `~9 min`, `~2.5 h`. */
function about(ms: number): string {
	if (ms < 90_000) return `~${Math.ceil(ms / 1000)} s`;
	return ms < 90 * 60_000 ? `~${Math.round(ms / 60_000)} min` : `~${(ms / 3_600_000).toFixed(1)} h`;
}

/** One database's sessions, one at a time as a page runs them: `begin` as a run is asked for, `end` as it answers. */
export class SyncTimes {
	/** The ops of the session still to apply, as last heard. */
	left = 0;
	private session?: Span;
	private round?: Span;
	private rounds = 0;
	private readonly note: (text: string, level: SyncLevel) => void;

	constructor(note: (text: string, level: SyncLevel) => void) {
		this.note = note;
	}

	private say(span: Span, name: string, now: number, left?: number): void {
		const line = span.say(name, now, left);
		if (line) this.note(line, 'INFO');
	}

	begin(argv: string[], now: number): void {
		const step = stepOf(argv);
		if (step === 'handshake' || !this.session) {
			const peer = step === 'handshake' ? argv[argv.indexOf('--label') + 1] : undefined;
			[this.session, this.round, this.rounds, this.left] = [new Span(now, peer), undefined, 0, 0];
		}
		if (!['ops', 'verify', 'record-session'].includes(step)) return;
		if (this.round) this.say(this.round, `#${++this.rounds} `, now, this.left);
		this.round = step === 'ops' ? new Span(now) : undefined;
	}

	end(ran: Ran, now: number): void {
		const step = stepOf(ran.argv);
		const run = new Span(now - ran.wall);
		run.add(step, ran);
		this.note([`run ${step} ${moved(run.got, run.sent, run.bytes)}`.trimEnd() + ` ${secs(ran.wall)} s`, ...run.stages(ran.wall)].join('\n'), 'DEBUG');
		this.round?.add(step, ran);
		const s = this.session;
		const still = s && !(s.got + s.sent);
		s?.add(step, ran);
		if (s && still && s.got + s.sent) this.note(`${s.peer}: connected`, 'INFO');
		if (step !== 'record-session') return;
		if (s) this.say(s, `${s.peer}: ${this.rounds} round${this.rounds === 1 ? '' : 's'}\n`, now);
		this.session = undefined;
	}
}

/** `--db <db> sync --as <id> pipe apply`'s `apply`, `… handshake <peer>`'s `handshake`. */
function stepOf(argv: string[]): string {
	// Past `--db <db>`: a database may be named sync.
	const at = argv.indexOf('sync', 2) + 1;
	const words = argv.slice(argv[at] === '--as' ? at + 2 : at);
	return words[0] === 'pipe' ? words[1] : words[0];
}
