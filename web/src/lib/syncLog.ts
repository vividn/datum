// The sync logs' lines, their words and their levels (da_xjct6cm1, da_g51rw4qh).
//
// vividn: «be terse but as informative as possible». A line is parts split by `\n`: what happened first, then its
// reason or its numbers. The pane breaks a line only between parts, where one fits a phone, and Copy joins them with ` · `.

import type { SyncReport } from './syncProtocol.js';

/** Every run and dial; what sync did, round by round; what is off, a relay lost or changes kept back; and what failed. */
export const LEVELS = ['DEBUG', 'INFO', 'WARN', 'ERROR'] as const;
export type SyncLevel = (typeof LEVELS)[number];

/** A line of a database's sync logs: when, in words, its level, and which trouble it is, if an error (`data-sync-trouble`). */
export interface SyncLogLine {
	at: number;
	text: string;
	level: SyncLevel;
	error?: boolean;
	trouble?: 'broken' | 'relay' | 'session';
	/** The dials it is one of: a member's, since its last session (da_l5qo86sb). */
	dials?: string;
}
/** The lines a database's logs keep of each level, for the page's life: no level's push out another's. */
const LOG_LINES = 200;

/**
 * `log` with `line`: its level's last line again only moves its time. A dial's moves its own earlier one, whatever
 * came between, so several members offline at every pull are a line each (da_l5qo86sb).
 */
export function logged(log: SyncLogLine[], line: SyncLogLine): SyncLogLine[] {
	const same = log.filter((l) => l.level === line.level);
	const last = line.dials ? same.find((l) => l.dials === line.dials && l.text === line.text) : same.at(-1);
	const gone = last?.text === line.text ? last : same.length >= LOG_LINES ? same[0] : undefined;
	return [...log.filter((l) => l !== gone), line];
}

/** The lines `level` shows: its own and those past it. */
export const shown = (log: SyncLogLine[], level: SyncLevel): SyncLogLine[] => log.filter((l) => LEVELS.indexOf(l.level) >= LEVELS.indexOf(level));

/** What Copy copies: `head`, then a line each, its time by `clock` and its level. */
export const logText = (head: string, lines: SyncLogLine[], clock: (d: Date) => string): string =>
	[head, ...lines.map((l) => `${clock(new Date(l.at))} ${l.level} ${l.text.replaceAll('\n', ' · ')}`)].join('\n');

export const count = (n: number): string => n.toLocaleString('en-US');

/** What a session or a round moved: `↓1,024 (1.42 MB) ↑3`. */
export function moved(got: number, sent: number, bytes = 0): string {
	const size = bytes < 1e5 ? `${(bytes / 1e3).toFixed(1)} kB` : `${(bytes / 1e6).toFixed(2)} MB`;
	return [got ? `↓${count(got)}${bytes ? ` (${size})` : ''}` : '', sent ? `↑${count(sent)}` : ''].filter(Boolean).join(' ');
}

/** What `sent` is, where any of it is no entry's change, as the wire crate's `of_them` says it: ` (1 entry, 1 spec, 2 chain records)` (da_bde7c0bb). */
export function ofThem(r: SyncReport): string {
	const specs = r.sent_specs ?? 0;
	const records = r.sent_records ?? 0;
	if (specs + records === 0) return '';
	const kinds = [
		[Math.max(0, r.sent - specs - records), 'entry', 'entries'],
		[specs, 'spec', 'specs'],
		[records, 'chain record', 'chain records']
	] as const;
	const said = kinds.filter(([n]) => n > 0).map(([n, one, many]) => `${n} ${n === 1 ? one : many}`);
	return ` (${said.join(', ')})`;
}

/** A session that ended well: `laptop: caught up`, `↓1,024 ↑3`, then what is out of the ordinary, and its round trip. */
export function endedWords(r: SyncReport): string {
	if (r.floor) return r.floor;
	const whole = r.verified && !r.refused_why && !r.held_why;
	return [
		`${r.label}: ${whole ? 'caught up' : 'synced'}`,
		moved(r.got, r.sent),
		ofThem(r).trim(),
		r.conflicts ? `conflicts ${count(r.conflicts)}` : '',
		r.refused_why ? `refused ${count(r.refused ?? 0)}, first: ${r.refused_why}` : '',
		r.held_why ? `waiting ${count(r.held ?? 0)}, first: ${r.held_why}` : '',
		r.verified ? '' : r.verify,
		r.rtt_ms == null ? '' : `round trip ${r.rtt_ms} ms`
	]
		.filter(Boolean)
		.join('\n');
}

/** How a dial given way to a session between the two copies ends: the wire crate's `CARRIED_WHY`. */
export const CARRIED = 'is in a session with this copy already';

/** A session that did not go through, in words, and whether it is a failure: a copy only busy, or offline, is none. */
export interface Ended {
	text: string;
	failure: boolean;
}

/** Whether a dial that ended with `error` failed: a member not reached is offline, as most are most of the time, and one busy syncs again (da-yts41). */
export const fails = (error: string, busy = false): boolean => !busy && !error.startsWith('could not reach ');

/** A dial to `label` that ended with `error`; `again`: when it is dialed next. */
export function dialWords(label: string, error: string, busy: boolean, tried: string, again: string): Ended {
	if (busy) return { text: `${label}: ${error.endsWith(CARRIED) ? 'syncing with this device already' : `busy\nretrying ${again}`}`, failure: false };
	const [, away] = /^could not reach \S+: (.*)$/s.exec(error) ?? [];
	return { text: `${label}: ${away ? 'not reached' : 'sync failed'}\nretrying ${again}\n${away ?? error}\ntried ${tried}`, failure: fails(error) };
}

/** A session `label` dialed, where known, that this copy refused or that failed with `error`. */
export function servedWords(label: string | undefined, error: string, busy: boolean, again: string): Ended {
	const [, refused, why] = /^refused (.+?) \([0-9a-f]+\)(?:: |, )(.*)$/s.exec(error) ?? [];
	const who = refused ?? label ?? 'a device';
	if (busy) return { text: `${who}: ${error.endsWith(CARRIED) ? 'syncing with this device already' : 'busy here\nwill sync after'}`, failure: false };
	if (refused) return { text: `${who}: refused\n${why}`, failure: true };
	return { text: `${who}: sync failed\nretrying ${again}\n${error}`, failure: true };
}
