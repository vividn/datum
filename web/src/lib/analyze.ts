// The analyze widget's logic (da_xz5pu22k), kept pure and away from the
// markup: how often a field happens and how long it lasts, a bin at a time.
//
// vividn, 2026-12-15: «I'd love to be able to see a graph of frequency and
// duration with configurable time bin averages or whatever».
//
// Nothing here counts or measures: the bins are one `datum stats F --bin B
// --since D --json` (da_7bltkksx), the CLI's count and the CLI's seconds in
// each state a bin, from one read of the field. This only lays the window
// out and averages what came back.

import { bucketOf, type Bucket } from './chart.js';

export type Bin = Bucket;

export interface AnalyzeSettings {
	bin: Bin;
	/** How far back, the current bin last: a bin is drawn for each the window touches. */
	range: Range;
	/** The trailing mean's width in bins; 0 draws none. */
	average: number;
}

export const BINS: Bin[] = ['day', 'week', 'month'];
/** The windows, by the days each reaches back. */
export const RANGES = { '1W': 7, '1M': 30, '3M': 91, '6M': 182, '1Y': 365 } as const;
export type Range = keyof typeof RANGES;
export const AVERAGES = [0, 3, 7, 14];

export const DEFAULT_ANALYZE: AnalyzeSettings = { bin: 'day', range: '1M', average: 7 };

/** The settings as a layout holds them, each one checked. */
export function analyzeSettings(s: Record<string, unknown>): AnalyzeSettings {
	const pick = <T>(v: unknown, of: readonly T[], d: T): T => (of.includes(v as T) ? (v as T) : d);
	return {
		bin: pick(s.bin, BINS, DEFAULT_ANALYZE.bin),
		range: pick(s.range, Object.keys(RANGES) as Range[], DEFAULT_ANALYZE.range),
		average: pick(Number(s.average), AVERAGES, DEFAULT_ANALYZE.average)
	};
}

/** A lived day number as the date `stats` reads, `2026-12-15`. */
const date = (day: number): string => new Date(day * 86_400_000).toISOString().slice(0, 10);

/** One bin: its first day (a lived day number) and the dates `stats` bounds it by, both whole days. */
export interface Span {
	x: number;
	since: string;
	until: string;
}

/** The `count` bins of size `bin` ending with the one `today` (a lived day number) is in, oldest first. */
export function spansOf(today: number, bin: Bin, count: number): Span[] {
	const spans: Span[] = [];
	for (let x = bucketOf(today, bin).x; spans.length < count; x = bucketOf(x - 1, bin).x) {
		const { width } = bucketOf(x, bin);
		spans.unshift({ x, since: date(x), until: date(x + width - 1) });
	}
	return spans;
}

/** The bins of size `bin` that the `range` ending `today` touches, oldest first. */
export function spansOver(today: number, bin: Bin, range: Range): Span[] {
	const first = bucketOf(today - RANGES[range] + 1, bin).x;
	let n = 0;
	for (let x = bucketOf(today, bin).x; x >= first; x = bucketOf(x - 1, bin).x) n++;
	return spansOf(today, bin, n);
}

/** A bin by what it covers: its day, its week's first day, its month. */
export const binLabel = (x: number, bin: Bin): string =>
	new Date(x * 86_400_000).toLocaleDateString(undefined, {
		timeZone: 'UTC',
		...(bin === 'month' ? { month: 'short', year: 'numeric' } : { day: 'numeric', month: 'short' })
	});

/** One run for every bin: from the first span's first day to now. */
export const binsArgv = (field: string, bin: Bin, spans: Span[]): string[] => ['stats', field, '--bin', bin, '--since', spans[0].since, '--json'];

/** What a bin came to: its entries, and its seconds in each state. */
export interface Tally {
	x: number;
	count: number;
	seconds: Record<string, number>;
}

/** `stats --bin --json`'s rows. */
export interface StatsBins {
	bins: { since: string; count: number; states: { state: string; count: number; duration_seconds: number }[] }[];
}

/** The states that took time: the stopped and untracked ones, and the statuses, are the gaps between, not time spent. */
const SPENT = (state: string) => !['false', 'null', 'IGNORED', 'TRACKED'].includes(state);

/** Each bin as the chart draws it, its x the lived day number it starts on. */
export const talliesOf = (s: StatsBins): Tally[] =>
	s.bins.map((b) => ({
		x: Date.parse(`${b.since}T00:00Z`) / 86_400_000,
		count: b.count,
		seconds: Object.fromEntries(b.states.filter((t) => SPENT(t.state) && t.duration_seconds > 0).map((t) => [t.state, t.duration_seconds]))
	}));

/** Each value's mean with the `width − 1` before it; null until there are that many. */
export const trailingMean = (ys: number[], width: number): (number | null)[] =>
	ys.map((_, i) => (width < 1 || i + 1 < width ? null : ys.slice(i + 1 - width, i + 1).reduce((a, b) => a + b, 0) / width));
