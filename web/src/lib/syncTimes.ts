// Where a sync session's time goes, for the sync logs (da_1s22oxyu): a line a round, and one for the session,
// each only if it moved ops and took a second, so the syncs of a day's few entries do not push the rest out.
//
// Read off the CLI runs a session asks for (#lib/sync.ts): each round runs `sync pipe ops` once, so one's start ends
// the round before, as `verify` ends the last. What no run of its took is the wait on the peer and the relay.

import type { CliResult } from './dbProtocol.js';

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

class Span {
	readonly began: number;
	got = 0;
	sent = 0;
	bytes = 0;
	runs = 0;
	/** Ms by stage, in the order first spent. */
	private readonly spent: Record<string, number> = { network: 0, queue: 0, start: 0, files: 0 };

	constructor(began: number) {
		this.began = began;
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
			[['apply', 'verify'].includes(step) ? step : 'other']: run - io.read - io.write - io.sync,
			'OPFS read': io.read,
			'OPFS write': io.write,
			'OPFS sync': io.sync + flush
		};
		for (const [stage, n] of Object.entries(each)) this.spent[stage] = (this.spent[stage] ?? 0) + Math.max(0, n);
	}

	/** Its line, after `name`; none if it moved nothing or was quick. */
	say(name: string, now: number): string | undefined {
		const took = now - this.began;
		if (took < SAID_MS || !(this.got + this.sent)) return undefined;
		const s = (ms: number) => `${(ms / 1000).toFixed(1)} s`;
		this.spent.network = Math.max(0, took - Object.values(this.spent).reduce((a, b) => a + b, 0));
		const stages = Object.entries(this.spent).flatMap(([stage, n]) => (n >= 50 ? [`${stage} ${s(n)}`] : []));
		const rate = Math.round((this.got + this.sent) / (Math.max(1, took) / 1000));
		return `${name}: got ${this.got} (${(this.bytes / 1e6).toFixed(2)} MB), sent ${this.sent} in ${s(took)}, ${rate} ops/s, ${this.runs} runs: ${stages.join(', ')}`;
	}
}

/** One database's sessions, one at a time as a page runs them: `begin` as a run is asked for, `end` as it answers. */
export class SyncTimes {
	private session?: Span;
	private round?: Span;
	private rounds = 0;
	private readonly note: (text: string) => void;

	constructor(note: (text: string) => void) {
		this.note = note;
	}

	private say(span: Span, name: string, now: number): void {
		const line = span.say(name, now);
		if (line) this.note(line);
	}

	begin(argv: string[], now: number): void {
		const step = stepOf(argv);
		if (step === 'handshake' || !this.session) [this.session, this.round, this.rounds] = [new Span(now), undefined, 0];
		if (!['ops', 'verify', 'record-session'].includes(step)) return;
		if (this.round) this.say(this.round, `round ${++this.rounds}`, now);
		this.round = step === 'ops' ? new Span(now) : undefined;
	}

	end(ran: Ran, now: number): void {
		const step = stepOf(ran.argv);
		this.round?.add(step, ran);
		this.session?.add(step, ran);
		if (step !== 'record-session') return;
		if (this.session) this.say(this.session, `session of ${this.rounds} round${this.rounds === 1 ? '' : 's'}`, now);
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
