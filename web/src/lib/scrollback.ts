// How many of ONE COMMAND's entries stand side by side in the history
// (da-5iyo, da_oiyj7dr9).
//
// vividn, 2026-09-21: «the output of a single entry should be narrow enough
// to comfortably fit 2 on mobile side by side.» And 2026-12-28, of two
// commands sharing a row: «if a command generates multiple entires, then
// those entries can be side by side. Individual commands should always be on
// a new line though». So a command is a row (CliScrollback.svelte), and its
// entries are the columns in it (Docs.svelte).
//
// THE TWO WIDTHS BELOW ARE MEASURED AND NOT CHOSEN, of an entry's own frame
// (Doc.svelte), and `tests/scrollback.test.mjs` takes both again against the
// built app, so a change to how an entry is drawn cannot quietly leave the
// numbers behind.

/**
 * The narrowest an entry reads in, in px: narrowed 5px at a time, its label's
 * hid is first cut at 125. A 390px phone gives a command's entries 320px, and
 * 307 beside a scrollbar, so two of them have 146 at the least.
 */
export const MIN = 135;

/**
 * The width an entry WANTS, in px: the widest an ordinary one's lines ask for
 * before they wrap is 152 (`mood  happy`), and the 28 above it are room for
 * datum to reword an echo. A longer field or state wraps, which here costs
 * nothing.
 */
export const WANT = 180;

/** The air between two columns, in px. */
export const GAP = 14;

/** How many columns of `each` px, plus their gaps, fit in `width`. */
const fit = (width: number, each: number): number => Math.floor((width + GAP) / (each + GAP));

/**
 * How many entries stand side by side in a box `width` px wide: as many as
 * fit at the width an entry wants, and never fewer than two where two can be
 * read, which is what a phone gets. A box not measured yet (0) is one column.
 */
export function columnsIn(width: number): number {
	return Math.max(1, fit(width, WANT), fit(width, MIN) >= 2 ? 2 : 1);
}
