// What the page used to own and the panes hang off: the epoch, readiness,
// the widget bar's buttons, and the one path a widget-bar press takes.
//
// `epoch` is a single number. The root reads it once and passes it down
// the tree as a prop; no pane subscribes to changes on its own, so there
// is one refresh path and every pane is on it (the bead's trap list).
//
// `press` is the module-level dispatcher for the collect widget (da-nz29):
// the widget composes an argv and this decides where it runs. With a CLI widget on
// screen the press goes THROUGH it — `runArgv` echoes the executed argv
// into the scrollback and the recall history, which is the teach loop —
// and the CLI widget's own `ran` bumps the epoch. With none mounted (the
// reader closed it) the press runs through the seam directly and bumps
// the epoch itself, so the panes still refresh; the echo is simply
// nowhere to put, and comes back the moment a CLI widget is added.

import { tick } from 'svelte';
import { derived, get, writable } from 'svelte/store';
import { clearUnlockedPills, dropHids, fieldPill, focusLine, pills, setFieldPill, showGhost, text, type Pill } from '#lib/bar.ts';
import { grammarOf, pillWord, type Grammar, type GrammarEntry } from '#lib/commands.ts';
import { withPills } from '#lib/selection.ts';
import { shellJoin, shellSplit } from '#lib/shellSplit.ts';
import { initDb } from '#lib/db.ts';
import { asking, fileCommand } from '#lib/dbio.ts';
import { syncCommand } from '#lib/sync.ts';
import { parseEcho, runEchoed, type EchoDoc } from '#lib/echo.ts';
import { cli as history, marks, record, stepped, wroteBy, type Command } from '#lib/cliStore.ts';
import { keepReads, lastWrite, predict, run, unpredict, type RunResult } from '#lib/run.ts';
import { FROZEN_AT } from '#lib/dbProtocol.ts';
import { onOtherTab } from '#lib/changes.ts';
import { currentDb } from '#lib/database.ts';
import { conflictsArgv, entriesHistoryArgv, fieldsArgv, grammarArgv, nowArgv, recencyArgv, stepArgv, type Reads } from '#lib/calls.ts';
import { listsConflicts, type Conflicted } from '#lib/conflicts.ts';
import { kindAsked } from '#lib/track.ts';
import { openField, specOpens } from '#lib/fieldWidget.ts';
import { openPlace, settledTree } from './shell.js';
import { FIELDS } from './draft.js';
import {
	bumped,
	buttonsFor,
	type FieldButton,
	type FieldListing,
	type NowActive,
	type NowListing,
	type Standings,
	shortest,
	stateKey,
	stateLabel
} from '#lib/fields.ts';

/** Bumped after every command; the panes re-run theirs when it changes. */
export const epoch = writable(0);

/**
 * True once `initDb()` has resolved and the grammar is read: the widgets that
 * ask the CLI mount. Nothing waits for it (da-xlbte): the bar and the collect
 * widget take input from the first paint, and what they run queues in the
 * worker behind its `open`, on the clock it was pressed at (`gesture`).
 */
export const ready = writable(false);

/**
 * The bar as it stood when this database was last left (da-ch6oc): the
 * collect widget is drawn from it, live, before the CLI has answered — a
 * press then is taken, where a dimmed copy of the last visit waited out the
 * boot's queue — and the first refresh replaces it.
 */
function lastBar(): { fields: FieldButton[]; standings: Standings } {
	try {
		const kept = JSON.parse(localStorage.getItem(FIELDS) ?? 'null');
		if (kept?.db === currentDb()) return { fields: kept.fields, standings: new Map(kept.standings) };
	} catch {
		// Refused or unreadable: the bar fills when the CLI answers.
	}
	return { fields: [], standings: new Map() };
}

function keepBar(): void {
	try {
		localStorage.setItem(FIELDS, JSON.stringify({ db: currentDb(), fields: get(fields), standings: [...get(standings)] }));
	} catch {
		// Refused or full: the next load fills the bar when the CLI answers.
	}
}

if (typeof document !== 'undefined') {
	addEventListener('pagehide', keepBar);
	document.addEventListener('visibilitychange', () => document.hidden && keepBar());
}

const last = lastBar();

/** The collect widget's entries — `datum fields --json` and `now --json`, rebuilt on every beat. */
export const fields = writable<FieldButton[]>(last.fields);

/**
 * Each moment field's entry exactly at the selected time, by hid, while a
 * collect widget in 2-click mode stands at that time (da-s8gr7): the command
 * pane's ready command, the field's screen's primary action, deletes it.
 */
export const here = writable<ReadonlyMap<string, string>>(new Map());

/**
 * The entries with sync conflicts — `datum conflicts --json`, read on every
 * beat (da-6cutb): the commands widget's button counts them and the
 * conflicts widget lists them, so the two cannot disagree.
 */
export const conflicts = writable<Conflicted[]>([]);

/**
 * Where each field stood at the last sort (da-xtkcp) — which row of the
 * fields bar it is in and where along it. Written by `resort`, and by a
 * field starting or ending (below).
 */
export const standings = writable<Standings>(last.standings);

// A field that starts or ends was just used (da-lw7ue): it is made the most
// recent, so one that ends takes the first slot of its row in collect.
// Whichever wrote the bar — a refresh or a write's own echo (`guess`).
let wasActive = new Map(get(fields).map((b) => [b.field, b.active]));
fields.subscribe((buttons) => {
	const moved = buttons.filter((b) => wasActive.has(b.field) && wasActive.get(b.field) !== b.active);
	wasActive = new Map(buttons.map((b) => [b.field, b.active]));
	if (moved.length) standings.update((s) => bumped(s, moved));
});

/**
 * Sort the fields bar again: on load, and when the app comes back to the
 * foreground (vividn, 2026-09-24: a stable order, re-sorted at quiet
 * moments, not while in use). `fields --sort recency` is asked here and
 * only here, so the refresh every command sets off never pays for the read
 * — and moves no button but one that started or ended.
 */
export async function resort(): Promise<void> {
	const sorted = await run(recencyArgv());
	try {
		if (sorted.code === 0)
			standings.set(
				new Map(
					(JSON.parse(sorted.stdout) as FieldListing[]).map(({ field, y, last_used }) => [
						field,
						{ y, last: (last_used && Date.parse(last_used)) || 0 }
					])
				)
			);
	} catch {
		// The bar keeps the order it had.
	}
}

export interface CliLike {
	runArgv(argv: string[], line?: string, stdin?: string, env?: string[]): Promise<RunResult>;
}

let cli: CliLike | null = null;

/** The CLI widget on screen announces itself; the newest one mounted wins. */
export function registerCli(instance: CliLike): () => void {
	cli = instance;
	return () => {
		if (cli === instance) cli = null;
	};
}

/**
 * The CLI's command table, `datum help --json` (da-r13j): which command
 * takes an id, which takes `-t`. Null until it is read, or if it could not
 * be — and a press then carries every pill but a selected hid, which no
 * command is known to take.
 */
export const grammar = writable<Grammar | null>(null);

/** Resolved once `boot` has read the grammar, or failed to. */
let booting = () => {};
const booted = new Promise<void>((resolve) => (booting = resolve));

export async function boot(): Promise<void> {
	// A worker that failed to load rejects this. The bar is ready all the
	// same (da-89kom): a command then says what failed, and the next one
	// starts a fresh worker, where a rejection here left «opening database…»
	// up for good.
	await initDb().catch((e) => console.error('datum: the database did not open:', e));
	const help = await run(grammarArgv());
	try {
		if (help.code === 0) grammar.set(grammarOf(JSON.parse(help.stdout) as GrammarEntry[]));
	} catch {
		// No grammar: every command stays active.
	}
	ready.set(true);
	booting();
	// The line takes the typing once datum is ready (da-wnjkf): once, and
	// only where nothing has the focus yet (a line typed early has it) and the
	// pointer is fine — on a phone a focused box is a keyboard over the page.
	// A line the upgrade kept takes the caret there too, with no keyboard (da-3ok3j).
	setTimeout(() => {
		if (document.activeElement !== document.body) return;
		const fine = matchMedia('(pointer: fine)').matches;
		if (fine || get(text)) focusLine(fine);
	});
	await Promise.all([refresh(), resort()]);
	document.addEventListener('visibilitychange', () => {
		if (!document.hidden) void resort();
	});
}

keepReads(fieldsArgv(), nowArgv(), conflictsArgv());

/**
 * The widget's entries are built from `datum fields` — what has been logged
 * and what has been declared — and painted by `datum now`, what is on: so
 * a newly tracked field has to grow one and a started block has to fill,
 * hence a rebuild on the same beat the panes refresh on.
 */
export async function refresh(): Promise<void> {
	// Both asked at once (da-70g2u): `now` waiting for `fields` to answer
	// queued it behind every pane the same beat set off — 14 s on five years.
	const [listed, now, clashing] = await Promise.all([run(fieldsArgv()), run(nowArgv()), run(conflictsArgv())]);
	try {
		if (clashing.code === 0) conflicts.set(JSON.parse(clashing.stdout) as Conflicted[]);
	} catch {
		// The list stays as it was.
	}
	if (listed.code !== 0) return;
	// Guarded like the tail pane's own listing: stdout that is not the JSON
	// asked for (a partial write, a crashed process) keeps the bar it had
	// rather than throwing out of the one refresh path every pane is on.
	try {
		fields.set(buttonsFor(JSON.parse(listed.stdout) as FieldListing[], activeOf(now)));
	} catch {
		// The bar stays as it was.
		return;
	}
	if (!listedOnce) known(new Set(get(fields).map((b) => b.field)));
	listedOnce = true;
}

/**
 * The first listing (da_gb8m39zo): a field pill the load put back (the URL's fragment, a locked
 * pill) naming no field this database has, a link from another or a field since deleted, goes quietly.
 */
let listedOnce = false;
function known(names: Set<string>): void {
	const pill = get(fieldPill);
	if (pill !== null && !names.has(pill)) setFieldPill(null);
}

/** `now --json`'s active fields; none when it failed, so every field is drawn off rather than lost. */
function activeOf(now: RunResult): NowActive[] {
	try {
		return now.code === 0 ? ((JSON.parse(now.stdout) as NowListing).active ?? []) : [];
	} catch {
		return [];
	}
}

/**
 * A command ran, here or in another tab: the panes and the fields bar read
 * again when it CHANGED a database (da-fprk0). By effect — the worker's
 * change counters, `result.changed` — never by command, so no list of which
 * commands write can drift out of step with the CLI, and a failed write that
 * still moved a row counts. A read moves nothing: on the deployed layout
 * one cost nine pane runs, most of a keystroke. Without a result (another
 * tab's write, a seed) something is known to have changed.
 */
export async function ran(result?: RunResult): Promise<void> {
	if (result && !result.changed?.length) return;
	if (result) {
		guess(result);
		followsField(result);
		offersUndo(result);
	}
	// The bar's own reads go into the queue AHEAD of the panes' (da-70g2u):
	// the epoch is bumped after, so what it sets off queues behind them.
	const bar = refresh();
	epoch.update((n) => n + 1);
	await bar;
}

/**
 * A field renamed moves its pill to the new name, and one whose spec is deleted takes it, as part of their own
 * success, before the refresh lists the fields (da_pku64t76): the pill is the Fields page (da_69ufnlrt), and a
 * listing inferring it raced the rename.
 */
function followsField({ argv, code }: RunResult): void {
	const pill = get(fieldPill);
	if (code !== 0 || pill === null || argv.includes('--dry-run') || argv.includes('--state')) return;
	const [old, to] = argv.slice(1).filter((w) => !w.startsWith('-'));
	if (argv[0] === 'rename' && to) movePill(old, to);
	if ((argv[0] === 'setup' || argv[0] === 'spec') && argv.includes('--delete') && old === pill) setFieldPill(null);
}

/** The field pill on `from` put on `to`, its color kept. */
const movePill = (from: string, to: string): void =>
	pills.update((all) => all.map((p) => (p.kind === 'field' && p.text === from ? { ...p, text: to } : p)));

/**
 * The rename a bare `undo` would take back (da_oygk2b8e), offered where it was made (RenameUndo.svelte): a
 * field's, or a state's of `field`. Withdrawn by the next change, here, in another tab or typed into a form and
 * not yet written, which an `undo` would take, or bury, instead; a sync's is on no undo stack, and leaves it.
 */
export type Renamed = { old: string; to: string; field?: string; merge: boolean };
export const renamed = writable<Renamed | null>(null);
onOtherTab(() => renamed.set(null), currentDb());

/** Bumped as an offered rename is undone: a form that read the new name reads its spec again. */
export const unrenamed = writable(0);

function offersUndo({ argv, code }: RunResult): void {
	const was = get(renamed);
	const words = argv.slice(1).filter((w) => !w.startsWith('-'));
	const state = argv.includes('--state');
	const [old, to] = state ? words.slice(1) : words;
	const made = argv[0] === 'rename' && code === 0 && !argv.includes('--dry-run') && !!to;
	renamed.set(made ? { old, to, field: state ? words[0] : undefined, merge: argv.includes('--merge') } : null);
	if (argv[0] !== 'undo' || code !== 0 || !was) return;
	if (!was.field) movePill(was.to, was.old);
	unrenamed.update((n) => n + 1);
}

/** The offered rename taken back by the CLI's `undo`, the pill with it at once, as the views are (`swap`). */
export async function undoRename(): Promise<void> {
	const was = get(renamed);
	if (!was) return;
	if (!was.field) movePill(was.to, was.old);
	if ((await press(['undo'])).code !== 0 && !was.field) movePill(was.old, was.to);
}

/**
 * The bar as the write's own echo says it now stands, at once (da-70g2u;
 * vividn: «the whole app must feel very snappy»): a new entry in `true` or a
 * state turns its field's button on, in the state's colour; one in `false`
 * turns it off; anything else (an occur's `null` or quantity, a point or a
 * record field) changes nothing. A guess — a block with a duration, or a
 * backdated switch, may not be what `now` says — so `refresh` still runs
 * and what it reads wins.
 */
function guess(result: RunResult): void {
	const docs = (parseEcho(result.stdout) ?? []).filter((d) => d.created);
	if (!docs.length) return;
	fields.update((buttons) =>
		buttons.map((b) => {
			const doc = docs.findLast((d) => d.field === b.field);
			if (!doc || b.shape.kind === 'moment' || b.shape.kind === 'record') return b;
			const { state, state_color } = doc;
			if (state === false) return { ...b, active: false, current: undefined, object: undefined };
			if (state === true) return { ...b, active: true, current: true, object: undefined };
			// A state by its label, an object `{balatro}` and the key of its row too (`stateKey`, da-ze020).
			const [label, key] = [stateLabel(state), stateKey(state)];
			if (!label || !key) return b;
			const object = key !== label ? key : undefined;
			const stateColors = state_color ? { ...b.stateColors, [label]: state_color, [key]: state_color } : b.stateColors;
			return { ...b, active: true, current: label, object, stateColors };
		})
	);
}

/**
 * A command from anywhere but a prompt of its own — a widget-bar press,
 * the bottom bar's line (da-0a5o), the browser console's `datum.run`
 * (da-6918) — which is echoed and recalled as typed. Through the CLI widget
 * when there is one; see above. Without one it is recorded here, so the
 * shared history and the bottom bar's receipt still see it, and the epoch
 * is bumped here.
 *
 * `stdin` is what the command reads on its standard input, for a caller
 * that has the bytes already (`db restore -` from the console). Supplying
 * it is also what says the browser's file dialog is not wanted: a file
 * command is only rewritten (#lib/dbio.ts) when the file is still to be
 * chosen.
 *
 * `typed` says the reader typed this at a prompt — only the bottom bar's
 * line is (`pressWithPills`). Everything else showed up without anyone
 * typing it, so the prompt says what ran, as a ghost that fades (da-jprg);
 * a typed line is not echoed back at the person who just typed it.
 *
 * `echo` is what to SAY ran, when that is not the whole argv: the bar's
 * pills go into the argv as words but are shown beside the ghost as pills
 * (da-xfa4), so saying them twice would be saying them twice.
 *
 * Pressed by a person — a tap, Enter, a Save, whose event is still being
 * dispatched — the command runs on a clock frozen at that event's stamp
 * (`gesture`), so what it logs is when they acted.
 */
export function press(argv: string[], line?: string, stdin?: string, typed = false, echo?: string, env = gesture()): Promise<RunResult> {
	const undoing = undoes(argv);
	if (undoing) swap();
	const result = pressing(argv, line, stdin, typed, echo, env);
	if (undoing) void result.then(reconcile, reconcile);
	for (const hear of presses) hear(result);
	return result;
}

const presses = new Set<(result: Promise<RunResult>) => void>();

/**
 * `hear` told of every press as it goes, until the function returned is
 * called (da-2s9im): a tutorial game's round counts what is logged while it
 * runs, whatever logged it — the collect widget, the bar, a typed line
 * (`round.ts`).
 */
export function onPress(hear: (result: Promise<RunResult>) => void): () => void {
	presses.add(hear);
	return () => presses.delete(hear);
}

async function pressing(argv: string[], line: string | undefined, stdin: string | undefined, typed: boolean, echo: string | undefined, env: string[]): Promise<RunResult> {
	// The argv the CALLER asked for, never the one the runner received: the
	// web adds flags of its own on the way through (`--width`), and those
	// are the web's, not a command anyone should be taught to type (da-xfa4).
	//
	// At the PRESS, not when the command lands (da-jrozq): the ghost is the
	// feedback that something was pressed, and it waited out the whole
	// round trip — 1.5s on the deployed app. Its second runs from here, so
	// a slow command's ghost is gone before its result is; vividn chose that:
	// «the output section shows the command that was run again, so it is
	// okay for it to fade before then».
	if (!typed) showGhost(echo ?? line ?? shellJoin(argv));
	// Typed before the tree is filled, the CLI widget it is for may not be
	// mounted yet: wait for the tree, and for that widget to announce itself.
	if (!cli) await settledTree().then(tick);
	const result = await (cli ? cli.runArgv(argv, line, stdin, env) : alone(argv, line, stdin, env));
	// The listing, typed, opens the widget they are resolved in (da-6cutb).
	if (result.code === 0 && listsConflicts(argv)) void openPlace('conflicts');
	// So do `setup` and `setup F` the field widget, on F (da-ez40f).
	const field = specOpens(argv);
	if (result.code === 0 && field !== null) void openField(field);
	return (await answerKind(argv, result)) ?? result;
}

/**
 * What the page runs of its own accord, shown as a press is: the ghost at
 * the prompt, the command and what it printed in the history (da-uzyih.4893;
 * vividn, 2026-10-28: «let's not hide the plumbing»). The tutorial's setup,
 * a game's `track` and `ignore`, its reset. It never waits for the tree, as
 * a press does: the boot still building it runs the setup.
 */
export async function shown(argv: string[], stdin?: string, env: string[] = []): Promise<RunResult> {
	const line = shellJoin(argv);
	showGhost(line);
	return cli ? cli.runArgv(argv, line, stdin, env) : alone(argv, line, stdin, env);
}

/**
 * The CLI's «which kind?» refusal is a question, and the web has somewhere
 * to ask it: `track <field>` on a field with neither a spec nor a log
 * comes back asking for `--kind`, and that is a new field's Basics' own
 * question (da-94q1, da-fu29p). Its Basics open with the field already
 * named, and what a kind chosen there runs REPLACES the refused command — the answer is a
 * `track` with the kind on it, so there is nothing left to retry.
 *
 * Null whenever the result was not that refusal, or the place was left
 * without a kind: the refusal then stands, as any other error does.
 */
async function answerKind(argv: string[], result: RunResult): Promise<RunResult | null> {
	const field = kindAsked(argv, result);
	return field === null ? null : openField(field);
}

/**
 * The keydown being handled, until the next task. Enter submits a form
 * after its keydown, and the `submit` is stamped then, past whatever kept a
 * busy page from handling the key: the person pressed it at the keydown.
 * A tap is its own: a busy page runs a waiting tap ahead of that timer, so
 * its `pointerdown` lets go of the key first, and a key pressed between a
 * tap's down and up, after its `pointerdown`, is not the tap's (da-j0l7r).
 * A click the key made (`detail` 0, Enter on a button) is the key's.
 */
let key: Event | undefined;
globalThis.addEventListener?.(
	'keydown',
	(e) => {
		key = e;
		setTimeout(() => (key = undefined));
	},
	true
);
globalThis.addEventListener?.('pointerdown', () => (key = undefined), true);

/**
 * The CLI's clock frozen at the gesture being dispatched, if one is
 * (da-szzgy): the person's tap or keypress, by the event's own stamp, so
 * neither a busy page nor the worker's queue makes the entry later. `[]`
 * from a console or a timer. On the page's `Date`, which the tests hold.
 *
 * The event is `window.event`, the DOM's current event: legacy, but in the
 * standard and in every engine, and set only while it is dispatched. So a
 * press freezes only when called in its handler, before any await; a caller
 * that awaits first runs on the wall clock, as before (da-szzgy).
 */
function gesture(): string[] {
	const at = gestureAt();
	return at === undefined ? [] : [`${FROZEN_AT}${at}`];
}

/** Presses made on a last visit's copy, dispatched again once the widget runs, by the instant each was made (`Stale.svelte`, da-bwbkv). */
const replays = new WeakMap<Event, number>();

/** `event` dispatches again a press the reader made at `at`: what it logs, it logs then. */
export function replayed(event: Event, at: number): void {
	replays.set(event, at);
}

/** The instant of the gesture being dispatched, which `gesture` freezes the CLI's clock at; none outside one. */
export function gestureAt(): number | undefined {
	const event = (globalThis as { event?: Event }).event;
	if (event && replays.has(event)) return replays.get(event);
	if (!event?.isTrusted) return undefined;
	const age = Math.max(0, performance.now() - (event instanceof MouseEvent && event.detail > 0 ? event : (key ?? event)).timeStamp);
	return Math.round(Date.now() - age);
}

/** With no CLI widget mounted: run it, record it, and bump the epoch here. */
async function alone(argv: string[], line?: string, stdin?: string, env?: string[]): Promise<RunResult> {
	const ranAt = Date.now();
	const result = await ((stdin === undefined ? (fileCommand(argv) ?? syncCommand(argv)) : null) ?? runEchoed(asking(run), argv, stdin, env));
	record(line ?? shellJoin(argv), ranAt, result);
	await ran(result);
	return result;
}

/**
 * Once the tree has mounted and its widgets have asked, past the two frames
 * `Stale.svelte` gives them: what the page asks for itself as it loads waits
 * for this. Its answer empties the CLI's queue, which takes a widget's copy
 * from the last visit down, and on a tab of a CLI widget, which asks nothing,
 * it took it down before it was ever drawn. A tab opened in the background
 * waits for its first frame, so asks once it is seen.
 */
export async function seated(): Promise<void> {
	await settledTree();
	await new Promise<void>((settled) => {
		let off = () => {};
		off = ready.subscribe((on) => {
			if (!on) return;
			settled();
			queueMicrotask(() => off());
		});
	});
	for (let frames = 3; frames > 0; frames--) await new Promise(requestAnimationFrame);
}

/**
 * What this page does as it loads about a device in another zone than the
 * `timezone` field (da-mvt5i): the CLI's question, a dialog like any, or with
 * `timezone_follow = auto` no question, and the switch in the bar and the
 * log. With nothing to do it prints nothing, and nothing shows that it ran.
 */
export async function followZone(): Promise<void> {
	await seated();
	const argv = ['follow-zone'];
	const ranAt = Date.now();
	const result = await runEchoed(asking(run), argv);
	if (result.code === 0 && !result.stdout.trim()) return;
	record(shellJoin(argv), ranAt, result);
	await ran(result);
}

/**
 * A command's undo or redo button (da-25q3k): every entry it wrote stepped
 * back, or forward again, by a `revert` of the hids, each a step along its
 * trail (da-k5vg1). Recorded as OF that command, so the strip marks
 * it there instead of showing a command of its own; the log shows what the
 * CLI printed.
 *
 * Null, running nothing, when an entry's newest change is not this page's.
 */
export async function step(entry: Command): Promise<RunResult | null> {
	const undoing = undoes([], entry);
	if (undoing) swap();
	try {
		const hids = wroteBy(entry);
		if (!(await ours(entry, hids))) return null;
		const argv = stepArgv(hids);
		const ranAt = Date.now();
		const result = await runEchoed(run, argv);
		record(shellJoin(argv), ranAt, result, entry.ranAt);
		await ran(result);
		return result;
	} finally {
		if (undoing) reconcile();
	}
}

/**
 * Each command a button is stepping now, and each a step found changed
 * elsewhere, by when it ran: the box's ↶ and the bar's undo are one button
 * (da_l19cs81q), so a press on either is busy, or refused, on both.
 */
export const steps = writable<ReadonlyMap<number, 'busy' | 'elsewhere'>>(new Map());

/** `step`, held in `steps` (the box's ↶, the bar's undo); false when the entry was changed elsewhere. */
export async function stepButton(entry: Command): Promise<boolean> {
	const mark = (to?: 'busy' | 'elsewhere') =>
		steps.update((m) => {
			const next = new Map(m);
			if (to) next.set(entry.ranAt, to);
			else next.delete(entry.ranAt);
			return next;
		});
	if (get(steps).has(entry.ranAt)) return true;
	mark('busy');
	let ok = true;
	try {
		ok = !!(await step(entry));
	} finally {
		mark(ok ? undefined : 'elsewhere');
	}
	return ok;
}

/**
 * THE BAR'S UNDO (da_l19cs81q): the newest command's ↶, pressed from outside its box, in the strip under a phone's input, right
 * after that command's answer while it shows there (LastStrip.svelte). vividn, 2026-12-23, of the input bar's right side, where
 * it stood until da_wf1dkjjt: «superseded by the new undo button appearing on the rough patch».
 */
export const REFUSED_UNDO = 'cannot undo: changed elsewhere';
/** The command a press found so, a while. */
const refused = writable<Command | null>(null);
/** That press, said over the bar as a notice: a title is never seen on a touch screen (da_sp2xvnjm). */
export const undoRefused = derived(refused, Boolean);

const newest = derived(history, ({ scrollback }) => scrollback.findLast((entry) => !stepped(entry)));

/** The newest command's ↶ is live (it wrote, and is neither undone, buried, nor being stepped), or was just refused. */
export const undoable = derived([newest, marks, steps, refused], ([entry, all, busy, no]) => {
	const mark = entry && all.get(entry);
	return !!entry && (no === entry || (!!mark && !mark.undone && !mark.buried && !busy.has(entry.ranAt)));
});

export async function undoNewest(): Promise<void> {
	const entry = get(newest);
	if (!entry || get(refused) === entry || (await stepButton(entry))) return;
	refused.set(entry);
	setTimeout(() => refused.update((now) => (now === entry ? null : now)), 3000);
}

/**
 * Whether running `argv`, or stepping `entry`, takes back this tab's last
 * write (da-gou47): `undo` any but an undo, which `redo` takes back, neither
 * a dry run; a command's ↶ or ↷ the write that was that command or its last step.
 */
function undoes(argv: string[], entry?: Command): boolean {
	const write = lastWrite();
	if (!write) return false;
	if (entry) {
		const last = get(history).scrollback.findLast((c) => c.result === write);
		return !!last && (last === entry || last.of === entry.ranAt);
	}
	const word = (words: string[]) => words.find((w) => !w.startsWith('-'));
	return !argv.includes('--dry-run') && word(argv) === (word(write.argv) === 'undo' ? 'redo' : 'undo');
}

/**
 * Every view as it stood before the write being taken back, at once: the
 * epoch bumped with their reads answered from what they were (`predict`),
 * since the undo will make them so. A prediction: the undo's own write ends
 * it, and the epoch that write bumps reads datum again.
 */
function swap(): void {
	predict();
	void ran();
}

/** The undo answered. Where it wrote nothing the prediction is still on, and is wrong: datum is read again. */
function reconcile(): void {
	if (unpredict()) void ran();
}

/**
 * Whether each entry's newest change is still the one this page made: the
 * command, or its button's last step (vremya on #1362). A second tab, the
 * terminal or a synced device may have changed one since, which no command
 * here buries and `revert <hid>` would step back instead. Read off the
 * trail's newest version by the words of the line that wrote it, which the
 * CLI quotes in its own way: two writes of the same words, here and elsewhere,
 * are not told apart. An entry gone (`history` exits 1) went elsewhere too.
 */
async function ours(entry: Command, hids: string[]): Promise<boolean> {
	const last = get(history).scrollback.findLast((c) => c.of === entry.ranAt && stepped(c)) ?? entry;
	const { code, stdout } = await run(entriesHistoryArgv(hids));
	if (code !== 0) return false;
	const trails: Reads['entriesHistoryArgv'] = JSON.parse(stdout);
	const newest = trails.map((t) => ('versions' in t ? t.versions[0] : t)).slice(0, hids.length > 1 ? undefined : 1);
	const words = JSON.stringify(shellSplit(last.line));
	return newest.every((v) => typeof v?.raw === 'string' && JSON.stringify(shellSplit(v.raw)) === words);
}

/**
 * A command from the bottom bar's line or the widgets, with the bar's pills
 * — the ones its grammar takes (`withPills` in #lib/selection.ts): a `-t
 * 14:30` cursor after the words, the selected hids right after the
 * command's name. The one path they all take (da-c7u8), so a pill lands on
 * a press exactly as on a typed line. A typed `line` is echoed as typed,
 * with the pills where the argv has them.
 *
 * A SUCCEEDING press clears the unlocked pills it spent, so the bar is
 * ready for the next line; a failure leaves them, so a retry keeps its
 * time. A pill the command did not take stays loaded. An entry the press
 * DELETED leaves the selection, locked or not, even when the run failed.
 *
 * The GHOST is the argv alone: the pills that went with it are drawn as
 * pills beside it and fade with it (da-xfa4, `spent` in #lib/bar.ts).
 *
 * `short`, a field's press (the collect widget's, a field embed's), is run
 * as the shortest line that does the same (`shortest`, da-9frv2): the word
 * is its echo and the entry's input, and a field or state pill it stands
 * for goes into it, gone with no fade. A typed line is never rewritten
 * (vividn, 2026-12-02: «what you type should be exactly what gets fed into
 * the cli»).
 */
export const pressWithPills = async (argv: string[], line?: string, inline: Pill[] = [], short = false): Promise<RunResult> => {
	// Pressed while datum boots (da-ch6oc), a press with pills waits for the
	// grammar that places them; on the clock it was pressed at, either way.
	const env = gesture();
	if (get(pills).length) await booted;
	// A pill the line already says as a word (`inline`, `lineOf` in #lib/bar.ts) is placed by no one else.
	const { argv: composed, used } = withPills(get(grammar), argv, get(pills), inline);
	const { argv: full, cut } = short && line === undefined ? shortest(composed, get(fields)) : { argv: composed, cut: 0 };
	// The word stands for `cut` words of `composed`: the press's own `argv`, then, where `cut` reaches
	// past it, the pills withPills put straight after it, the field's and then its state's. Those pills
	// are the word's now, and go with no fade.
	const pillWords = Math.max(0, cut - argv.length);
	const eaten = [used.find((p) => p.kind === 'field'), used.find((p) => p.kind === 'state')].filter((p): p is Pill => !!p).slice(0, pillWords);
	const pressed = Date.now();
	const result = await press(
		full,
		line === undefined ? undefined : echoed(line, used),
		undefined,
		line !== undefined,
		// The ghost says the press's own words and never a pill's, as before: the word, then what of `argv` it left.
		line ?? shellJoin(cut ? [full[0], ...argv.slice(cut)] : argv),
		env
	);
	if (result.code === 0) {
		// A press nobody typed ghosted when it was pressed, and its pills
		// fade on that ghost's clock; a typed line has no ghost to keep time.
		// `setup F` keeps the field pill it took: it is the field the widget opened on (da-upig4).
		const kept = specOpens(full) === null ? used : used.filter((p) => p.kind !== 'field');
		pills.update((all) => all.filter((p) => p.locked || !eaten.includes(p)));
		clearUnlockedPills([...inline, ...kept.filter((p) => !eaten.includes(p))], line === undefined ? pressed : Date.now());
	}
	// Whatever the exit: a run that wrote and then failed still echoes its
	// writes (da-0uvyr), and `delete <good>,<bad> --no-atomic` has deleted the good one.
	// An undone create is gone as a delete is (da-3mryj).
	const gone = (d: EchoDoc) => d.action === 'DELETE' || d.undid?.action === 'CREATE';
	dropHids((parseEcho(result.stdout) ?? []).filter(gone).map((d) => d.hid));
	return result;
};

/**
 * A typed line with its pills where `withPills` put them: the hids after the first word.
 * The line is as typed, quotes and all; a field pill is ONE token and is quoted, the
 * others are words as the bar holds them (`-t 14:30`), which quoting would join.
 */
function echoed(line: string, used: { kind: string; text: string }[]): string {
	const hid = used.find((p) => p.kind === 'hid');
	const [, word, rest] = /^\s*(\S*)(.*)$/.exec(line) ?? ['', line, ''];
	const head = hid ? `${word} ${hid.text}${rest}` : line;
	return [head, ...used.filter((p) => p !== hid).map((p) => (p.kind === 'field' ? shellJoin([p.text]) : pillWord(p)))].join(' ');
}
