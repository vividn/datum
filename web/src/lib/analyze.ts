// The analyze widget's logic (da_xz5pu22k), kept pure and away from the
// markup: how often a field happens and how long it lasts, a bin at a time.
//
// vividn, 2026-12-15: «I'd love to be able to see a graph of frequency and
// duration with configurable time bin averages or whatever».
//
// Nothing here counts or measures: each bin is one `datum stats F --since
// D --until D' --json`, the CLI's count and the CLI's seconds in each
// state, which its per-day cache answers for whole days. This only lays the
// bins out and averages what came back.

import { bucketOf, type Bucket } from './chart.js';
import type { FieldStats } from './stats.js';

export type Bin = Bucket;

export interface AnalyzeSettings {
	bin: Bin;
	/** How many bins back, the current one last. */
	bins: number;
	/** The trailing mean's width in bins; 0 draws none. */
	average: number;
}

export const BINS: Bin[] = ['day', 'week', 'month'];
export const COUNTS = [7, 14, 30, 60];
export const AVERAGES = [0, 3, 7, 14];

export const DEFAULT_ANALYZE: AnalyzeSettings = { bin: 'day', bins: 30, average: 7 };

/** The settings as a layout holds them, each one checked. */
export function analyzeSettings(s: Record<string, unknown>): AnalyzeSettings {
	const pick = <T>(v: unknown, of: readonly T[], d: T): T => (of.includes(v as T) ? (v as T) : d);
	return {
		bin: pick(s.bin, BINS, DEFAULT_ANALYZE.bin),
		bins: pick(Number(s.bins), COUNTS, DEFAULT_ANALYZE.bins),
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

/** A bin by what it covers: its day, its week's first day, its month. */
export const binLabel = (x: number, bin: Bin): string =>
	new Date(x * 86_400_000).toLocaleDateString(undefined, {
		timeZone: 'UTC',
		...(bin === 'month' ? { month: 'short', year: 'numeric' } : { day: 'numeric', month: 'short' })
	});

export const spanArgv = (field: string, s: Span): string[] => ['stats', field, '--since', s.since, '--until', s.until, '--json'];

/** What a bin's `stats` came to: its entries, and its seconds in each state. */
export interface Tally {
	x: number;
	count: number;
	seconds: Record<string, number>;
}

/** The states that took time: the stopped and untracked ones, and the statuses, are the gaps between, not time spent. */
const SPENT = (state: string) => !['false', 'null', 'IGNORED', 'TRACKED'].includes(state);

export const tallyOf = (x: number, s: FieldStats | null): Tally => ({
	x,
	count: s?.total_count ?? 0,
	seconds: Object.fromEntries((s?.states ?? []).filter((t) => SPENT(t.state) && t.duration_seconds > 0).map((t) => [t.state, t.duration_seconds]))
});

/** Each value's mean with the `width − 1` before it; null until there are that many. */
export const trailingMean = (ys: number[], width: number): (number | null)[] =>
	ys.map((_, i) => (width < 1 || i + 1 < width ? null : ys.slice(i + 1 - width, i + 1).reduce((a, b) => a + b, 0) / width));
