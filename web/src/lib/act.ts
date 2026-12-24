// What a tap on a button DOES, and the one place its outline is decided
// (da-y0ocz). Rule 1 of the design language: the outline says what a tap
// does — DOUBLE, it changes the database now; SINGLE, it arms, opens, fills
// or copies out; NONE, it is display. vividn: «is there anyway to help
// enforce the double line semantic … codewise? like hooking up a button to do
// something automatically gives it a double line», and, narrowing it
// (da-1azds): «that should be reserved for things that affect data in the
// database».
//
// So a button says its KIND — `use:act={kind}` — and never its border: the
// action writes `data-act`, and the double outline is drawn on
// `[data-act='run']` and nowhere else. How it is drawn stays each bar's
// own (`.command:global([data-act='run'])`, in its colour and padding), but
// WHETHER is only ever this. An attribute and not a class, because Svelte
// writes a dynamic `class=` wholesale and would wipe a class put there
// behind its back. `act-guard.test.mjs` holds the source to it and
// `act-taps-*.test.mjs` hold the look to what a tap did.
//
// The same door draws the one other mark (da-vteda): a tap that OPENS a
// modal, a sheet or a confirm wears a trailing chevron `›`, drawn on
// `[data-act='open']` in `app.css` and nowhere else. vividn: «yes I like the
// chevron much better» — than the `…` such a label used to end in. Except a
// `+` face (da-pmmgm), whose `+` says it already: «I would make an
// exception for the + button»; and except the clock (da_xjd6ngg4).

/**
 * `run` — a tap that changes data in the database, or runs a command that
 * may (the bar's run, a kit's command); `copy` — something goes out at once
 * and the database is as it was: a copy to the clipboard, a file downloaded,
 * a backup or its probe sent to a destination (a sign-in or a navigation is
 * neither); `fill` — a line is left in the prompt; `arm` — the next tap means something else; `show` — a list or
 * a form takes the widget's place, or gives way again; `open` — a modal, a
 * sheet or a confirm opens over the page, and the button wears a `›`
 * (a `+` face and the clock excepted).
 */
export type ActKind = 'run' | 'copy' | 'fill' | 'arm' | 'show' | 'open';

/** No kind is display: the attribute is taken off, as a menu's plain item has none. */
export function act(node: HTMLElement, kind?: ActKind) {
	const set = (to?: ActKind) => (to ? (node.dataset.act = to) : delete node.dataset.act);
	set(kind);
	return { update: set };
}

/** What a tap on `node` does, as `act` wrote it: a tour says it (#lib/tour.ts, da-x0xpp). */
export const actOf = (node: Element): ActKind | undefined =>
	node instanceof HTMLElement ? (node.dataset.act as ActKind | undefined) : undefined;
