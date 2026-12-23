// The page's ONE command line, as state (da-0a5o, da-3zon): the text
// being typed, the pills riding after it, the ghost over it, the submit
// that runs it, and the last command run anywhere on the page.
//
// Called `bar.ts` because the bottom bar was its only view. It is not any
// more: an `input` WIDGET is the same command line drawn in a pane
// (da-3zon), so the buffer lives here and both views bind to it — type in
// either and both show it, Enter in either runs it. Two local strings
// synced by effects is how two boxes drift by a keystroke; there is one
// string and it is `text`.
//
// Pills are what the bar is built to receive and nothing here sets: the
// shared time cursor vividn named next — a click on the dayview loading a
// `-t 14:30` pill, x-able — puts them here, and a line submitted from the
// bar, like a press in the collect widget, is what was typed followed by
// the pills' text (`pressWithPills` in layout/engine.ts: the CLI takes no
// flag before its verb). `setPills` and `removePill` are the whole of the
// contract. A LOCKED pill outlives a press, and (da-1py00) a reload too —
// see the section on `PILLS_KEY` below.
//
// `prefill` puts a line into the command line without running it — the
// collect widget's `add <field> ` (da-c7u8), or a command button's `occur `;
// the bar takes the signal and clears it, and `focusLine` decides which box
// the caret lands in and whether the phone's keyboard comes with it.
//
// `last` is every command run anywhere — a widget-bar press, a command
// pane's ▶, the bar itself — because every one
// of them goes through `record` in #lib/cliStore.ts, which tells this
// store. It is what the bar's result area is drawn from (#lib/BarResult
// .svelte): the CLI's own documents, or its own lines when it echoed
// none. Not restored across a reload, unlike the scrollback: a result is
// about the command just run, and on a fresh page none has been.
//
// `ghost` is the narrower thing the prompt itself shows (da-jprg) — see
// below.

import { browser } from '$app/env';
import { derived, get, writable } from 'svelte/store';
import { refsArgv } from './calls.js';
import { onAnyChange } from './changes.js';
import { argumentsOf, hidsOf, pendingCommand, pillWord, roleOf, type LogCommand } from './commands.js';
import { currentDb } from './database.js';
import { infoParts, parseEcho } from './echo.js';
import type { SetupCommand } from './fieldWidget.js';
import type { Word } from './tabWord.js';
import { layout } from './layout/current.js';
import { output } from './log.js';
import { isSplit, type Split, type Widget } from './layout/types.js';
import { pressWithPills } from './layout/engine.js';
import { run, type RunResult } from './run.js';
import { hidPill, pickOf, picked, same, type Refs } from './selection.js';
import { shellJoin, shellSplit } from './shellSplit.js';

/**
 * How long a ghost is on screen, and so how long a spent pill takes to
 * fade with it (da-xfa4). One constant: the fade is in Prompt.svelte's
 * CSS and the two timers that take the ghost and the pills away are both
 * below, and all three have to agree.
 */
export const GHOST_MS = 1000;

export interface Pill {
	id: string;
	/** What goes on the command line, verbatim (`-t 14:30`); a length's key is added there (`pillWord`). */
	text: string;
	/** What kind of thing it is (`time`, `range`), for the bar to colour. */
	kind: string;
	/** A locked pill survives a successful press instead of clearing. */
	locked?: boolean;
	/**
	 * The colour this pill is painted, when its KIND's is not it
	 * (`#rrggbb`).
	 *
	 * One pill per field would otherwise need one CSS rule per field: a
	 * `field` pill is drawn in the FIELD's own colour (da-8810n, vividn:
	 * "let's color them with the field color"), which is
	 * `fields --json`'s resolved `color` and so is data, not a token.
	 * `Pill.svelte` sets `--pill` from it and derives the fill, the ink and
	 * the locked ring from that as it does for every other pill.
	 */
	color?: string;
	/**
	 * How the pill is DRAWN, when that is not its `text`: one pill divided
	 * into sections, each pressable on its own (da-ui4i — the time cursor's
	 * date and its time). Absent, the pill is one section saying `text`.
	 */
	sections?: PillSection[];
	/**
	 * A relative time the nowview picked: now − its minutes, where its dotted
	 * line is, so `retime` takes it from now and not with `-r` (da_z1pd5t35).
	 */
	fromNow?: boolean;
}

/**
 * A pressable part of a pill (da-ui4i).
 *
 * `text` is drawn, never sent: the pill's `text` remains the whole of what
 * the argv gets, so a section is a way of READING the pill, not a second
 * meaning for it. `rest` is what the pill becomes when this section is
 * pressed — without one the press takes the whole pill away, which is what
 * a pill with no sections at all has always done.
 */
export interface PillSection {
	/** What this section says (`-y`, `09:00`). */
	text: string;
	/** The pill left behind by a press here; absent → the pill goes. */
	rest?: { text: string; sections?: PillSection[] };
}

/** The sections a pill is drawn as — a pill without them is one section. */
export const sectionsOf = (pill: Pill): PillSection[] => pill.sections ?? [{ text: pill.text }];

// ---- A LOCKED PILL IS THIS DEVICE'S, AND COMES BACK (da-1py00) --------
//
// vividn, 2026-09-22: «this is a question if the pills should persist across
// reload essentially. Maybe if they are locked? Yeah, let's try that.»
//
// The lock already means «this one stays across presses» (`clearUnlockedPills`
// below). This is that same sentence one scope wider — it stays across
// RELOADS too — and an unlocked pill is still gone with the ghost.
//
// In `localStorage`, because a locked pill is what belongs to this device
// and this device only (§2, the rule `log.ts` and `tuning.ts` each say in
// their own words), and never an entry. NOT the layout: a widget option
// reaches the layout only on ask (da-vhwq), and nothing here asks, so a
// locked pill riding into a saved layout would be a second, quieter way
// for session state to become layout state.
//
// ⚑ It is THE PILLS that come back and not a filter beside them. Every
// reader — the stats widget, the tail table, the pictures — derives from
// this one store, so a restored pill narrows exactly as a freshly minted
// one does by construction, and there is no second path for it to be
// right-looking and wrong in.

/** Where the locked pills are kept (never synced: they are a screen's). */
export const PILLS_KEY = 'datum.bar.pills.v1';

/** Where the page's upgrade leaves the unsent line, in `sessionStorage` (`keepLine`). */
const KEPT_LINE_KEY = 'datum.bar.line.v1';

/** What is written: the lock is implied — only locked pills are stored. */
type KeptPill = Pick<Pill, 'id' | 'kind' | 'text' | 'color'>;

/** What this device already holds, exactly as it was written; none, or unreadable, is null. */
function storedPills(): string | null {
	try {
		return localStorage.getItem(PILLS_KEY);
	} catch {
		// Blocked, or absent (outside a browser).
		return null;
	}
}

/**
 * The locked pills `raw` holds — anything else it holds is dropped.
 *
 * `id`, `kind` and `text` are REQUIRED and `color` is not, because that is
 * the `Pill` contract above: the three are what a pill IS (an id to press,
 * a kind to colour it by, and the word that goes on the command line),
 * while a colour is what a `field` pill alone carries and every other kind
 * takes from its CSS. So a pill missing one of the three is not a pill and
 * goes; one missing a colour is the ordinary case.
 *
 * `sections` are never stored, because nothing that draws them keeps its
 * state in them: the `hid` pill's are redrawn from its text by the
 * subscriber below, and the cursor's pills are the CURSOR's — `#lib/cursor
 * .ts` reconciles them against it on this same load, which is what drops a
 * `time` pill whose cursor did not come back. So bar.ts needs no list of
 * which kinds may be restored; each owner still answers for its own.
 */
function keptPills(raw: string | null): Pill[] {
	if (!raw) return [];
	try {
		const held: unknown = JSON.parse(raw);
		if (!Array.isArray(held)) return [];
		return (held as KeptPill[]).flatMap((p) =>
			p && typeof p.id === 'string' && typeof p.kind === 'string' && typeof p.text === 'string'
				? [
						{
							id: p.id,
							kind: p.kind,
							text: p.text,
							locked: true,
							...(typeof p.color === 'string' ? { color: p.color } : {})
						}
					]
				: []
		);
	} catch {
		// Half-written: none, which is what every load had before this.
		return [];
	}
}

const stored = storedPills();

export const pills = writable<Pill[]>(keptPills(stored));

/**
 * Remember them, whenever the LOCKED ones change.
 *
 * Whenever they change and not on every change to `pills`: the time cursor
 * rewrites its pills on every press on a picture, and none of that is a
 * storage write. So the serialized locked set is compared with what was
 * last written and an identical one costs nothing — the press → feedback
 * chain is measured (da-a39xn), and this sits in it.
 *
 * `written` starts as what the device ALREADY HOLDS, so an ordinary load —
 * where what is stored is what this same code wrote last time — costs no
 * storage write at all, not even the subscriber's first call (canary
 * minimax-m3-preview on PR #86). What is stored and what would be written
 * differ only when storage holds something this build did not write: a
 * half-written or stale-shaped entry that `keptPills` dropped. Then they
 * are unequal, and the first call normalizes the device — which is the
 * behaviour that mattered, and it is kept. Nothing stored reads as `''`
 * rather than null, because an empty locked set is what `''` means below.
 */
let written: string = stored ?? '';

pills.subscribe((all) => {
	const locked: KeptPill[] = all
		.filter((p) => p.locked)
		.map(({ id, kind, text, color }) => ({ id, kind, text, ...(color ? { color } : {}) }));
	const json = locked.length ? JSON.stringify(locked) : '';
	if (json === written) return;
	written = json;
	try {
		if (json) localStorage.setItem(PILLS_KEY, json);
		else localStorage.removeItem(PILLS_KEY);
	} catch {
		// Unremembered is not unusable: they last the visit.
	}
});

export const setPills = (next: Pill[]): void => pills.set(next);

export const removePill = (id: string): void => pills.update((all) => all.filter((p) => p.id !== id));

/**
 * A press on one section of a pill: the pill becomes that section's `rest`,
 * or goes when it has none (da-ui4i). The producer of the pill says what a
 * section leaves behind; whoever derives the pill follows it from here (the
 * time cursor re-reads its instant off the text, #lib/cursor.ts).
 */
export const dropSection = (id: string, index: number): void =>
	pills.update((all) =>
		all.flatMap((p) => {
			if (p.id !== id) return [p];
			const rest = sectionsOf(p)[index]?.rest;
			return rest ? [{ ...p, text: rest.text, sections: rest.sections }] : [];
		})
	);

export const toggleLockPill = (id: string): void =>
	pills.update((all) => all.map((p) => (p.id === id ? { ...p, locked: !p.locked } : p)));

// ---- the FIELD pill (da-8810n) -----------------------------------------
//
// vividn, 2026-09-21: «Create a field pill for this field and let's filter
// widgets accordingly. So stats widget would filter to this field. tail
// widget too. command widget would filter to commands that take fields.»
//
// ONE field at a time, as the time cursor holds one instant: the id is
// fixed, so minting on a second field REPLACES the first rather than
// asking every reader what two of them would mean. Its `text` is the bare
// field name, the word a command's field positional takes — where
// that word lands in an argv, and which commands may have it at all, is
// `fits` and `withPills` (#lib/commands.ts, #lib/selection.ts).
//
// UNLOCKED, because vividn said it behaves like the others: a successful
// press spends it, so running a command drops the filter (`clearUnlockedPills`).

/** The one field pill's id. */
export const FIELD_ID = 'field';

/**
 * The field the bar is narrowed to, or `null`. Every widget that CAN
 * narrow reads this one store — the stats widget, the tail table, and the
 * pictures, which outline that field's own marks instead.
 */
export const fieldPill = derived(pills, (all) => all.find((p) => p.kind === 'field')?.text ?? null);

/**
 * The state the bar holds beside its field, as datum reads a state (the
 * pill's own word unquoted: `happy`, `a,b`, the bracket form), or `null`.
 * The tail lists only the entries in it, an array any of its states (da-w48r3).
 */
export const statePill = derived(pills, (all) => {
	const text = all.find((p) => p.kind === 'state')?.text;
	return text === undefined ? null : (shellSplit(text)[0] ?? null);
});

/**
 * Mint the field pill — `null` takes it away. `color` is the field's own
 * resolved colour, which is what the pill is painted in.
 */
export const setFieldPill = (field: string | null, color?: string): void =>
	pills.update((all) => [
		// A state pill is its field's (da-h3jcu): another field, or none, takes it too.
		...all.filter((p) => p.kind !== 'field' && (p.kind !== 'state' || all.some((f) => f.kind === 'field' && f.text === field))),
		...(field ? [{ id: FIELD_ID, kind: 'field', text: field, ...(color ? { color } : {}) }] : [])
	]);

/**
 * The pills a press has just spent, on their way out (da-xfa4).
 *
 * A SEPARATE store, not a flag on `pills`: a spent pill is no longer in
 * the argv a press builds and no longer the time cursor's other face
 * (#lib/cursor.ts) — it is a receipt fading beside the ghost of the
 * command it went into. Keeping it out of `pills` is what lets both of
 * those readers stay exactly as they were.
 */
export const spent = writable<(Pill & { age: number })[]>([]);

/**
 * After a press SUCCEEDS: unlocked pills clear, locked ones stay for the
 * next line.
 *
 * The cleared ones move to `spent` for what is left of a ghost that
 * started at `since` — vividn: "The pills should be used with the ghost
 * text, so they can be part of it and fade with it" — and are gone with
 * it. The ghost starts at the press and the pills can only be spent once
 * the press has succeeded (da-jrozq), so they join it `age` ms into its
 * fade, and a command slower than the ghost leaves none to fade.
 */
export const clearUnlockedPills = (used: Pill[] = get(pills), since = Date.now()): void => {
	const doomed = used.filter((p) => !p.locked);
	if (!doomed.length) return;
	pills.update((all) => all.filter((p) => !doomed.includes(p)));
	const age = Date.now() - since;
	if (age >= GHOST_MS) return;
	const fading = doomed.map((p) => ({ ...p, age }));
	spent.set(fading);
	setTimeout(() => spent.update((all) => (all === fading ? [] : all)), GHOST_MS - age);
};

/**
 * Escape's turn at the input, once nothing else on the page took the key
 * (da-al892, PromptBar.svelte). vividn: «escape should then clear unlocked
 * pills -> clear locked pills too -> clear typed in text, in that
 * progression». Each press peels the first layer that has anything, and
 * a layer's arguments before its context: a field under an hid goes with
 * the NEXT press, once the hid has gone and it is an argument again.
 *
 * Not `clearUnlockedPills`: that one hands its pills to `spent` to fade
 * with the ghost of the command they went into, and an Escape ran no
 * command — so they go outright. The stored locks follow `pills` (the
 * subscriber above), so a cleared locked pill stays gone on a reload.
 */
export function peel(): void {
	const all = get(pills);
	for (const layer of [all.filter((p) => !p.locked), all]) {
		if (!layer.length) continue;
		// Within a layer, the stack from the top (da-tu30m): the arguments
		// go first, and a context pill under them is an argument again.
		const args = layer.filter((p) => roleOf(p, all) === 'argument');
		const doomed = args.length ? args : layer;
		return pills.set(all.filter((p) => !doomed.includes(p)));
	}
	text.set('');
}

/** The ×'s press: the whole input at once — the text and every pill, locked too. */
export function clearLine(): void {
	pills.set([]);
	text.set('');
	after.set({});
}

/**
 * The selected entries' hids — the `hid` pill's, and none without one
 * (da-r13j, #lib/selection.ts). Every surface that draws an entry reads it,
 * so a selection is shown in tail and on the documents at once.
 */
export const selected = derived(pills, (all) => {
	const pill = all.find((p) => p.kind === 'hid');
	return pill ? hidsOf(pill) : [];
});

// A section dropped from the `hid` pill leaves the others as text alone
// (`hidPill` in #lib/selection.ts): draw them as sections again.
pills.subscribe((all) => {
	const pill = all.find((p) => p.kind === 'hid' && !p.sections);
	if (pill) setHids(hidsOf(pill), !!pill.locked);
});

/** The last entry tapped: where a shift-click's range starts. */
let anchor: string | null = null;

/**
 * Each `_n` and the hid it names (`ids --ref --json`), which label the `hid`
 * pill as the tail's `ref` column labels its rows (da-kjikt). vividn,
 * 2026-11-03: «use this _n id where it exists (but make sure it is auto
 * updated if new data comes in)». Read while the pill is up and again on
 * every write to the database, one read at a time; the pill's text stays
 * the hids, so a press names the same entry however the numbers move.
 */
export const refs = writable<Refs>({});

let readingRefs = false;
let refsAgain = false;
async function readRefs(): Promise<void> {
	if (readingRefs) return void (refsAgain = true);
	readingRefs = true;
	do {
		refsAgain = false;
		const read = await run(refsArgv());
		try {
			refs.set(read.code === 0 ? JSON.parse(read.stdout) : {});
		} catch {
			// Not the map: a hid is labeled by itself, never by a `_n` gone stale.
			refs.set({});
		}
	} while (refsAgain);
	readingRefs = false;
}

let unhearRefs: (() => void) | null = null;
if (browser) {
	selected.subscribe((hids) => {
		if (hids.length && !unhearRefs) {
			unhearRefs = onAnyChange(() => void readRefs(), currentDb());
			void readRefs();
		} else if (!hids.length && unhearRefs) {
			unhearRefs();
			unhearRefs = null;
		}
	});
	refs.subscribe(() => {
		const pill = get(pills).find((p) => p.kind === 'hid');
		if (pill) setHids(hidsOf(pill), !!pill.locked);
	});
}

/** Put `hids` on the `hid` pill, where it was, keeping its lock; none takes it away. */
function setHids(hids: string[], locked: boolean): void {
	const next = hidPill(hids, locked, get(refs));
	pills.update((all) => {
		if (!all.some((p) => p.kind === 'hid')) return next ? [...all, next] : all;
		return all.flatMap((p) => (p.kind !== 'hid' ? [p] : next ? [next] : []));
	});
}

/**
 * A tap on an entry — a tail row, a document, a mark in a picture.
 * `order` is the hids of the entries that surface draws, in its order,
 * for a shift-click's range.
 *
 * The MODIFIERS and not the event: a picture's inspect gesture takes
 * shift for itself and hands this the same press with shift off
 * (`inspectMods`, #lib/inspect.ts), and there is nothing else of an event
 * a selection ever read.
 */
export function select(
	hid: string,
	e: { shiftKey: boolean; ctrlKey: boolean; metaKey: boolean },
	order: string[]
): void {
	const pill = get(pills).find((p) => p.kind === 'hid');
	const locked = !!pill?.locked;
	setHids(picked(get(selected), hid, pickOf(e, locked), order, anchor, locked), locked);
	anchor = hid;
}

/**
 * A long press on an entry (da-x19yo): it is selected and the pill locked,
 * so the taps after it add and remove entries. vividn, 2026-10-22: «If you
 * long press on a piece of data, it locks the pill, letting you then do
 * multi select». Added to a selection already locked; otherwise alone.
 */
export function selectHeld(hid: string): void {
	const pill = get(pills).find((p) => p.kind === 'hid');
	const kept = pill?.locked ? get(selected).filter((h) => !same(h, hid)) : [];
	setHids([...kept, hid], true);
	anchor = hid;
}

/** Entries that are gone (a `delete` ran) leave the selection. */
export const dropHids = (gone: string[]): void => {
	const pill = get(pills).find((p) => p.kind === 'hid');
	if (pill) setHids(hidsOf(pill).filter((h) => !gone.some((g) => same(g, h))), !!pill.locked);
};

/**
 * The command widget slid up over the output section (da-xw655), opened by
 * a pill added and by the setup form's commands (below); the `❯` opens the
 * output instead (da_zyy0ghv5). It closes on Escape, on a run
 * (`pressWithPills`), on a choice that fills the line (CommandPane) and
 * with the output when the `❯` shuts it (Prompt.svelte).
 */
export const commandsOpen = writable(false);

/** What the bar's undo says while a press found its command changed elsewhere (Prompt.svelte). */
export const REFUSED_UNDO = 'cannot undo: changed elsewhere';
/** That press, said over the bar as a notice: a title is never seen on a touch screen (da_sp2xvnjm). */
export const undoRefused = writable(false);

/**
 * The commands of the setup widget in front holding a field, the first its
 * primary, and its `undo` (the form's own); null with none. A copy of the
 * widget writes its own and clears only its own.
 */
export const setupCommands = writable<{ commands: SetupCommand[]; undo: SetupCommand } | null>(null);

// In bar.ts beside the palette, not in #lib/fieldWidget.ts, so neither is read before it is made.
// The palette is open while they are on screen, on a phone tab as on a desktop sheet (da-prs2l), vividn,
// 2026-11-17: «The command pallette should always be open when you are in the manual setup screen». They
// coming opens it; nothing closes it while they stand (a run, a tap, Escape, the `❯` shutting the output: each is opened again);
// their going closes it. A form re-publishing its commands goes through null and back in one effect, so
// the close waits a microtask to see that they are gone for good.
let onScreen = false;
setupCommands.subscribe((setup) => {
	if (setup && !onScreen) commandsOpen.set((onScreen = true));
	else if (!setup && onScreen)
		queueMicrotask(() => {
			if (get(setupCommands) || !onScreen) return;
			onScreen = false;
			commandsOpen.set(false);
		});
});
commandsOpen.subscribe((open) => {
	if (!open && get(setupCommands)) commandsOpen.set(true);
});

// A pill ADDED opens it, and the last one gone closes it (da-lnirx).
// vividn, 2026-10-27: «pills and filters activate the command widget to
// open, so you can easily see the available commands for a given filter
// set», and at 17:39: «all pills and filters open it, clearing the last pill
// closes it». Added is an id the pills did not hold: a pill rewritten in
// place (the time cursor moved, a selection grown) is not added, and the
// locked pills a load brings back are what the pills start as. Not where the
// root tab in front shows a command pane of its own (da_0flbontc): it lists
// them already. Nor while the
// output is closed (da_u6ng35af): the palette is going (vividn, 2026-12-15),
// and over a closed output it would cover the page's foot, collect's lanes.
const commandPane = (c: Widget | Split | undefined): boolean =>
	!!c && (isSplit(c) ? c.children.some((p) => commandPane(p.tabs[p.active]?.content)) : c.kind === 'command');
let held = new Set(get(pills).map((p) => p.id));
pills.subscribe((all) => {
	const ids = new Set(all.map((p) => p.id));
	const front = get(layout).root;
	if (all.some((p) => !held.has(p.id))) {
		if (get(output) && !commandPane(front.tabs[front.active]?.content)) commandsOpen.set(true);
	} else if (!all.length && held.size) commandsOpen.set(false);
	held = ids;
});

/**
 * What is typed at the command line, wherever it is drawn. THE buffer:
 * every `Prompt.svelte` binds its box straight to this store.
 */
export const text = writable(takeKeptLine());

// ---- THE PILLS ARE ELEMENTS OF THE LINE (da-0eqgg) ---------------------
//
// vividn, 2026-11-06: «you should be able to put text on any side of or in
// between the pills, like the pills are just elements in the text. So if I
// click after all the pills the cursor should go there».
//
// So the line is a SEQUENCE: `text`, then each argument pill followed by
// what is typed after it, `after[pill.id]`. `text` stays what it was — the
// line before the first pill, where a command's verb is typed and every
// reader of `text` looks — and `pills` stays which pills there are and in
// what order; the one new thing is the text between and after them. An id
// rather than an index, because the pills are rewritten in place (the time
// cursor) and taken away from anywhere (a ×, a press, another widget).

/** The time cursor's pill, which the clock is (da_utq2we9i, TimeBubble.svelte), so the line leaves it out. */
export const CLOCK_ID = 'cursor';
/** The pill naming a whole day (`pointDay`, #lib/cursor.ts). */
export const DATE_ID = 'date';
/** A pill the clock is: the cursor's time, and a whole day, as which it reads «full day» (da_5ysq837x). */
export const onClock = (p: Pill): boolean => p.id === CLOCK_ID || p.id === DATE_ID || p.kind === 'allday';

const clockLocked = () => get(pills).filter(onClock).every((p) => p.locked);
/** Lock the clock's pills, or unlock them: a whole day beside a time (collect's `-D`) is two, and they go as one. */
export function lockClock(): void {
	const locked = !clockLocked();
	pills.update((all) => all.map((p) => (onClock(p) ? { ...p, locked } : p)));
}
/** A tap on the clock's pills: locked, they unlock; else they go, and it is now again. */
export function tapClock(): void {
	if (clockLocked()) lockClock();
	else get(pills).filter(onClock).forEach((p) => removePill(p.id));
}

/** The argument pills the line holds, in its order. */
export const lineArgs = (all: Pill[]): Pill[] => argumentsOf(all).filter((p) => !onClock(p));

/** What is typed after each argument pill, by its id. */
export const after = writable<Record<string, string>>({});

/** The line's text segments in order: `text`, then what follows each argument pill. */
export const segments = derived([text, after, pills], ([line, tails, all]) => [
	line,
	...lineArgs(all).map((p) => tails[p.id] ?? '')
]);

/** What is typed, every segment in order and no pill: what a reader of the line's WORDS reads. */
export const typed = derived(segments, (segs) => segs.filter((s) => s.trim()).join(' '));

/** Empty what is typed, every segment, and leave the pills. */
export function clearTyped(): void {
	text.set('');
	after.set({});
}

/**
 * Two segments joined where a pill stood: the pill was a word boundary in the
 * line it sent (`lineOf`), so a space stands there unless one side already
 * has one or is empty — `occur`, a pill, `coffee` is `occur coffee` with the
 * pill gone, never `occurcoffee`.
 */
export const joinAt = (before: string, next: string): string =>
	before && next && !/\s$/.test(before) && !/^\s/.test(next) ? `${before} ${next}` : before + next;

// A pill taken away gives its text to the segment before it, as deleting one
// character joins the two runs either side of it.
let standing = lineArgs(get(pills)).map((p) => p.id);
pills.subscribe((all) => {
	const ids = lineArgs(all).map((p) => p.id);
	const tails = { ...get(after) };
	let joined = false;
	standing.forEach((id, i) => {
		if (ids.includes(id) || !(id in tails)) return;
		const before = standing.slice(0, i).findLast((b) => ids.includes(b));
		const tail = tails[id];
		delete tails[id];
		if (before) tails[before] = joinAt(tails[before] ?? '', tail);
		else if (tail) text.update((line) => joinAt(line, tail));
		joined = true;
	});
	standing = ids;
	if (joined) after.set(tails);
});

/**
 * The line Enter runs, from `head` (what is typed before the first pill), and
 * the pills it carries as WORDS: each one with typed text on both sides of it,
 * in the order the reader gave them. A pill with nothing typed before it or
 * after it is placed by `withPills`, as every pill was before — so a pill
 * before the verb follows it (the CLI takes no flag before its verb), and one
 * at the end goes where the command takes it. A field pill with nothing typed
 * before it is the line's head, and then the line is the bar as shown.
 */
export function lineOf(head: string): { line: string; inline: Pill[] } {
	const args = lineArgs(get(pills));
	const segs = [head, ...get(segments).slice(1)];
	const written = segs.map((s) => s.trim() !== '');
	// A field pill with nothing typed before it heads the line (da-6xpff): every
	// pill is a word where it stands, so `hello`, then `-qq`, then `abc=123` runs
	// as it reads, and the field alone runs alone.
	const headed = !written[0] && args[0]?.kind === 'field';
	// Otherwise pill i stands between segments i and i + 1: inline when something is
	// typed at or before i and at or after i + 1. Nothing typed anywhere, none is.
	const inline = headed ? args : args.filter((_, i) => i >= written.indexOf(true) && i < written.lastIndexOf(true));
	const words = segs.flatMap((s, i) => {
		const p = args[i];
		return [s.trim(), p && inline.includes(p) ? (p.kind === 'field' ? shellJoin([p.text]) : pillWord(p)) : ''];
	});
	return { line: words.filter(Boolean).join(' '), inline };
}

/**
 * The page's upgrade keeps the line typed and not sent (da-3ok3j, a pull
 * to refresh's until da-si4bw): `keepLine` just before its reload, and the
 * load after takes it once, so the next reload finds an empty box. The
 * upgrade's alone, so a plain reload still starts empty. A tab's and not a
 * device's, and the reload keeps the tab's `?db=`.
 */
export function keepLine(): void {
	const line = get(text);
	try {
		if (line) sessionStorage.setItem(KEPT_LINE_KEY, line);
	} catch {
		// Unkept is what any other reload does.
	}
}

function takeKeptLine(): string {
	try {
		const line = sessionStorage.getItem(KEPT_LINE_KEY);
		sessionStorage.removeItem(KEPT_LINE_KEY);
		return line ?? '';
	} catch {
		// Blocked, or absent (outside a browser).
		return '';
	}
}

/**
 * Run a line the reader typed — the one submit path, for the bar and for
 * every input widget (da-3zon).
 *
 * `pressWithPills` is the rest of it: the pills go into the argv after the
 * command, the line is echoed as typed, the receipt lands on `last` and in
 * the shared history, and a success spends the unlocked pills. Clearing
 * the box is the caller's, because the box is `text` and both views empty
 * together the moment it is set.
 *
 * The import back into `layout/engine.ts` closes a cycle — engine reads
 * the pills from here — which ESM allows because neither module CALLS the
 * other while it is loading.
 */
export const submitLine = (line: string, inline: Pill[] = []): Promise<RunResult> => {
	const command = get(fixed);
	const full = command && unfixed(line, command) === line ? `${command} ${line}` : line;
	return pressWithPills(shellSplit(full), full, inline);
};

/**
 * The role a screen gives the bar (da_8yxtotzd, vividn, 2026-12-21: «show the input bar again on every screen, it
 * just takes on special roles for some screens. Like for fields it works to filter the list»), or null: the command
 * line. Under a role the box says `placeholder`, Enter calls `enter` instead of running the line, and no history,
 * completion or key frame acts on it; `text` is still the buffer, which the screen reads. One owner at a time: a
 * screen gives it back only while it is still its own.
 */
export const role = writable<{ placeholder: string; enter: () => void } | null>(null);

/**
 * The front root tab's command (da-339ec), or null: drawn as the pill
 * nothing erases at the start of the line, and put before every line typed
 * there by `submitLine`. vividn, 2026-11-09: «while on the setup screen,
 * there should be a special pill that appears, non dismissable at the very
 * begining of the input "setup"».
 */
export const fixed = derived(layout, (l) => l.root.tabs[l.root.active]?.command ?? null);

/**
 * `line` without a leading `command`, so it is never said twice: a history
 * line recalled under it, or one that says it already (the sync widget's
 * `sync status ` prefill), which `submitLine` runs as it is.
 */
export const unfixed = (line: string, command: string | null): string =>
	!command ? line : line === command ? '' : line.startsWith(`${command} `) ? line.slice(command.length + 1) : line;

/**
 * The boxes the command line is drawn in, in the order they mounted: the
 * bar's, and one per input widget on screen.
 *
 * `focusLine` is where a focus that is not a click goes — a `prefill` from
 * the collect widget today. It lands in the last WIDGET mounted, and in the
 * bar when there is none: the box a reader put on the page is the one they
 * are looking at, and the bar is the fallback that is always there.
 */
const lines: { el: HTMLInputElement; widget: boolean }[] = [];

export function registerLine(el: HTMLInputElement, widget: boolean): () => void {
	const entry = { el, widget };
	lines.push(entry);
	return () => {
		const i = lines.indexOf(entry);
		// Guarded: a `splice(-1, 1)` on a second unregister would drop
		// somebody else's box instead of nothing.
		if (i >= 0) lines.splice(i, 1);
	};
}

/**
 * Put the caret in the command line. `keyboard: false` focuses it with
 * `inputmode="none"` (da-k34p): the caret, a hardware key and Enter all
 * work, and a phone's on-screen keyboard stays down — a tap on `occur` is
 * far more often followed by a tap on a field than by typing. The box
 * gives the keyboard back itself (`Prompt.svelte`): on a tap on it, on
 * blur, and whenever the line empties — run, cleared, or a pending command spent.
 */
export const focusLine = (keyboard = true): void => {
	// A widget in a tab behind is mounted too (da-rjmg), and inert: it can
	// take no caret, so the next widget line or the bar's takes it.
	const widgets = lines.filter((l) => l.widget && !l.el.closest('[inert]'));
	const el = (widgets.at(-1) ?? lines.find((l) => !l.widget))?.el;
	if (!el) return;
	if (keyboard) el.removeAttribute('inputmode');
	else el.inputMode = 'none';
	el.focus();
};

/**
 * A line to put in the command line unrun, and whether the person is
 * expected to TYPE next: the collect widget's `add <field> ` is (the
 * keyboard opens), a command button's `occur ` is not (da-k34p).
 */
export const prefill = writable<{ line: string; keyboard: boolean } | null>(null);

/**
 * The command the line is PENDING (da-ltux) — the collect widget
 * filters itself to what that command can be spent on.
 *
 * Derived from `text` and stored nowhere, so a tap on the commands
 * widget's `moment` and a person typing `moment` are the same event: both
 * put the word in the one buffer, and this reads it back. A second store
 * a tap had to remember to set is a second store to fall out of step.
 */
export const pending = derived(typed, pendingCommand);

/**
 * Spend the pending command: the word a tap put in the box has been used, so
 * the box is empty again and the collect widget is whole (C1).
 *
 * Only when the line is that word ALONE. A box with more in it is a line
 * the reader is in the middle of typing, and a press must never take that
 * away (`ghost.test.mjs`: «a line typed while a command is in flight is
 * not overwritten, by the command or by a press»). The command stays pending
 * while the box still says it, which is the same rule read the same way.
 */
export const clearPending = (): void => {
	// The line as `pending` reads it, so a word typed after a pill is spent too (da-0eqgg).
	const line = get(typed).trim();
	if (pendingCommand(line) !== null && !/\s/.test(line)) clearTyped();
};

export type { LogCommand };

export interface Ghost {
	/** The command, as the scrollback echoes it. */
	line: string;
}

/**
 * The last command the reader did NOT type into a prompt — a widget-bar
 * press, the console (`press` in layout/engine.ts, da-jprg).
 *
 * The bar shows it where the placeholder goes, dim, and lets it fade: the
 * GUI teaches the CLI, so a press has to say what it ran, and the CLI widget's
 * scrollback is behind a tab on a phone. Never the input's value — a box
 * that refills itself after Enter reads as text the reader typed and may
 * edit, which is the bug this store replaced. A line the reader typed
 * never comes back to the box at all.
 *
 * A fresh object every time, identical line or not, so a second press
 * restarts the fade instead of riding out the first one's.
 *
 * The timer is HERE, as `spent`'s is, rather than in a view: there is more
 * than one prompt on the page now (da-3zon) and a ghost taken by whichever
 * one mounted first would be a ghost the others never saw.
 */
export const ghost = writable<Ghost | null>(null);

let haunting: ReturnType<typeof setTimeout> | undefined;

/** `press` says a command nobody typed was pressed — at the press, before it runs (da-jrozq). */
export const showGhost = (line: string): void => {
	const next: Ghost = { line };
	ghost.set(next);
	clearTimeout(haunting);
	haunting = setTimeout(() => ghost.update((g) => (g === next ? null : g)), GHOST_MS);
};

export interface LastRun {
	line: string;
	ranAt: number;
	result: RunResult;
}

export const last = writable<LastRun | null>(null);

/** `record` says a command ran. */
export const noteRun = (line: string, ranAt: number, result: RunResult): void => {
	last.set({ line, ranAt, result });
	mark(result);
};

/**
 * How long a command's ACTION words stay on a FOLDED bar (da-ckw3).
 *
 * vividn: "ACTION words should fade, but on a longer timescale than the input
 * text, maybe over 15 seconds or something." The ghost's `GHOST_MS` is the
 * input text's second and is untouched.
 */
export const ACTION_MS = 15_000;

/**
 * And how long a failed command's `ERROR!` stays: "Maybe FAILED should take
 * even longer?" A minute — long enough to come back to the phone and still
 * find out that the thing you logged did not land.
 */
export const ERROR_MS = 60_000;

/**
 * What a folded bar says about the command just run (da-ckw3).
 *
 * `words` is what each document the CLI echoed draws as its action, in the
 * CLI's own order — a new entry's shape, UPDATE, DELETE — each with the colour datum paints it
 * (`action_color`, da-ckw3), and nothing else: a command that echoes
 * no document (a `tail`, a `now`) leaves the corner empty, and the caret is
 * one tap from what it actually answered.
 *
 * `failed` replaces them with one red `ERROR!`, which opens the output on a
 * tap. It does NOT open by itself: vividn chose that word over an automatic
 * unfold, and the whole point of the fold is that the dashboard reflows
 * when a PERSON says so.
 *
 * The timer is here rather than in the view, as `ghost`'s and `spent`'s
 * are: the bar folds and unfolds under it, and a countdown a view owned
 * would start again every time the section it lives in came back.
 */
export interface Marks {
	words: Word[];
	failed: boolean;
}

export const marks = writable<Marks | null>(null);

let fading: ReturnType<typeof setTimeout> | undefined;

function mark(result: RunResult): void {
	clearTimeout(fading);
	const words = (parseEcho(result.stdout) ?? []).map((doc) => ({
		text: doc.action,
		color: doc.action_color,
		// The clock alone, «OCCUR 12:10» (vividn): no seconds, no offset, on each clock a retime's arrow joins.
		time: doc.info_time?.replace(/(\d:\d\d):\d\d(\.\d+)?([+-]\S*)?/g, '$1'),
		// The field and state as the output draws them: chips, a change's before, a period's length.
		what: infoParts(doc).what
	}));
	// Exit 11 with an echoed document is datum's benign re-log, `EXISTS`
	// (da-9sfm, da-97w7z); exit 11 echoing nothing is a slug collision.
	const failed = result.code !== 0 && !(result.code === 11 && words.length);
	if (!failed && !words.length) return marks.set(null);
	// A fresh object every run, identical words or not, so a second command
	// restarts the fade instead of riding out the first one's.
	const next: Marks = { words, failed };
	marks.set(next);
	fading = setTimeout(
		() => marks.update((m) => (m === next ? null : m)),
		failed ? ERROR_MS : ACTION_MS
	);
}
