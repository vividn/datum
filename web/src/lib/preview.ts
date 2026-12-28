// What collect would log, before it is (da-axrdv).
//
// vividn, 2026-11-03: «the nowview could show a preview of what would
// actually be logged (somehow with dotted outline or something to show it
// is not yet logged …) Getting this feedback loop tight and fast is
// important.» The entry is the CLI's: the line collect would run, run with
// `--dry-run` under `DATUM_SHOW=json`, whose DRYRUN document says the time
// and length the entry would take — a field whose spec changes the entry
// included. Every picture draws it (`drawPreview` in #lib/hover.ts) in the
// field's own lane, filled in the entry's colour at 30% and outlined white
// and dotted: yellow dotted is now's alone. An entry at now stands in the now
// section, not on its edge (da-gifvw).

import { browser } from '$app/env';
import { get, writable } from 'svelte/store';
import { dryRunArgv } from './calls.js';
import { pointed, reach, wholeDay } from './cursor.js';
import { parseEcho, type EchoDoc } from './echo.js';
import { STANDARD_DOT } from './panes.js';
import { run, runKey } from './run.js';

/** The entry a dry run says a line would write. */
export interface Preview {
	field: string;
	/** Its time, in ms. */
	at: number;
	/** The length that ends at it, in seconds; none for a moment or a switch from `at` on. */
	dur: number | null;
	/** A moment: a point, not a stretch. */
	point: boolean;
	/** Its time is now, as the line said no other (da-gifvw). */
	now: boolean;
	/** The colour it would be drawn in: its state's, or its field's. */
	color: string;
	/** Where it is drawn across, as a share of the pictures: the field's lane, or a moment's dot in it. */
	y: number;
	h: number;
}

/** A field's lane, as `fields --json` places it: the CLI's, a field with no spec's by its name's hash too. */
export interface Lane {
	y: number;
	height: number;
	dotScale?: number;
}

export const preview = writable<Preview | null>(null);

// It goes with the time chosen at once, and the dry run's answer replaces it (da_rls053ol). In a microtask, as a whole
// day clears the time on its way to its pill; the CLI alone places that one. The clock ticks in a page alone (node has no document).
if (browser)
	pointed.subscribe(() =>
		queueMicrotask(() => {
			const [p, c] = [get(preview), get(pointed)];
			if (!p || get(wholeDay)) return;
			const now = !c || (c.rel === 0 && !c.ahead);
			preview.set({ ...p, now, at: now ? Date.now() : +c.at + (c.ahead ? reach(c) : 0) });
		})
	);

/** How opaque a hint's fill is: 70% transparent (vividn, 2026-12-01). */
export const HINT_OPACITY = 0.3;

/**
 * Where the state `p` writes stops, by the marks `root` draws of its field: its next entry after `p.at`, the end of
 * a block holding it, the start of a later one, or a later finding of `check integrity` (a repeated end, da_rs3ek0ga);
 * null where none is drawn.
 */
export function stopOf(root: ParentNode | null | undefined, p: Preview): number | null {
	const t = (el: Element, name: string) => Date.parse(el.getAttribute(name) ?? '');
	const field = CSS.escape(p.field);
	const blocks = [...(root?.querySelectorAll(`:is(.block, .now-chunk)[data-field="${field}"]`) ?? [])].map((m) => (t(m, 'data-from') > p.at ? t(m, 'data-from') : t(m, 'data-to')));
	const errors = [...(root?.querySelectorAll(`.integrity-error[data-field="${field}"]`) ?? [])].map((e) => t(e, 'data-at'));
	const next = [...blocks, ...errors].filter((at) => at > p.at);
	return next.length ? Math.min(...next) : null;
}

const key = runKey();
let asked = 0;

/**
 * Set `preview` to what `argv` would write in `lane`, or to none for `null` or a line the CLI refuses. The newest ask
 * wins. Its time is now where the CLI's clock read it while it ran, a second either side.
 */
export async function previewOf(argv: string[] | null, lane?: Lane): Promise<void> {
	const mine = ++asked;
	if (!argv) return preview.set(null);
	const asking = Date.now();
	const { code, stdout } = await run(dryRunArgv(argv), undefined, undefined, key, undefined, ['DATUM_SHOW=json']);
	if (mine !== asked) return;
	type Doc = EchoDoc & { at?: string | null; dur_seconds?: number | null; state_color?: string | null; field_color?: string | null };
	const doc = code === 0 ? (parseEcho(stdout)?.[0] as Doc | undefined) : undefined;
	const at = Date.parse(doc?.at ?? '');
	if (!doc?.field || !Number.isFinite(at)) return preview.set(null);
	const point = doc.shape === 'MOMENT';
	const [y, height] = lane && Number.isFinite(lane.y) && Number.isFinite(lane.height) ? [lane.y, lane.height] : [0, 1];
	// As datum sizes a dot: the standard one times the field's scale, on its lane's middle.
	const h = point ? STANDARD_DOT * (lane?.dotScale ?? 1) : height;
	preview.set({
		field: doc.field,
		at,
		dur: doc.dur_seconds ?? null,
		point,
		now: at >= asking - 1000 && at <= Date.now() + 1000,
		color: doc.state_color ?? doc.field_color ?? '#ffffff',
		y: y + (height - h) / 2,
		h
	});
}
