// The browser console's handle on datum.
//
// `window.datum` publishes the app's command line on the window, so it can
// be driven and inspected from a prompt the way the CLI is, plus two reads
// of what got stored. It adds no behaviour: both reads are CLI commands the
// app already runs, `db backup -` and `tail --json`, and `layouts` is the
// layout store (#lib/layout/store.ts), itself nothing but CLI commands.
//
// `run`/`runLine` are the page's own path, `engine.press` (da-6918): the
// command goes through the mounted CLI widget, is echoed into the scrollback and
// receipted on the bottom bar, and the epoch is bumped so every pane
// re-reads. A hand at the console gets what a hand at the prompt gets. The
// literal seam is still here under `runQuiet`/`runQuietLine`, for the
// caller that wants a write and no refresh — but it is the exception and
// says so in its name; it used to be `run`, and a silent `run` cost a
// false bug report on 2026-09-11.
//
// It is also what web/tests binds to. A stable, named handle is what keeps
// the tests from reaching into a module graph whose filenames change with
// every build.

import { run, runLine, setRunner, type CommandRunner, type RunResult } from './run.js';
import { syncAct } from './syncView.js';
import { connectDropbox } from './dropbox.js';
import { press } from './layout/engine.js';
import { storedEntries, type StoredEntry } from './backup.js';
import { tailListing, type TailColumn, type TailRow } from './tail.js';
import * as layouts from './layout/store.js';
import * as shell from './layout/shell.js';
import * as mode from './layout/mode.js';
import { commandsOpen, last, pills, removePill, setPills, type LastRun, type Pill } from './bar.js';
import { cursor, pointAt, setCursor, type Cursor } from './cursor.js';
import { shellSplit } from './shellSplit.js';
import { openField } from './fieldWidget.js';
import { pickField } from './fieldPicker.js';
import { openRetime } from './layout/RetimeSheet.svelte';
import { explainCommand } from './help.js';
import type { Example, Verb } from './track.js';
import { get } from 'svelte/store';
import { apply, editing, layout } from './layout/current.js';
import { forgetSession, keyOf, session, withSession } from './layout/session.js';
import { findTab, soleWidgetOf } from './layout/tree.js';
import type { Layout, WidgetKindMeta } from './layout/types.js';
import { KINDS } from './layout/registry.js';
import { LESSONS, type Lesson } from './layout/defaults.js';
import { startOver } from './tutorial.js';
import { settled } from './back.js';
import * as house from './house.js';
import * as cafe from './cafe.js';
import { DEN, type Round } from './den.js';
import { KINDS as BACKUP_KINDS, type DestinationKind } from './backups.js';
import { accountJoin, readRecordSigned, type AccountRead, syncAccountRecord, syncConnect, syncLeads, syncOffer, syncLogin, syncSignIn, syncStates, type Invite, type SyncState } from './sync.js';
import type { SyncReport } from './syncProtocol.js';

export interface DatumConsole {
	/** Run one command as the page does — echoed, receipted, panes refreshed. Argv without the program name. */
	run(argv: string[], stdin?: string): Promise<RunResult>;
	/** Shell-split a line and run it, exactly as typing it into the bar does. */
	runLine(line: string): Promise<RunResult>;
	/** The seam alone: the command runs and stores, and nothing on the page moves. For a caller that wants no refresh. */
	runQuiet(argv: string[], stdin?: string): Promise<RunResult>;
	/** `runQuiet`'s line form: shell-split, run, nothing moves. */
	runQuietLine(line: string): Promise<RunResult>;
	/** Swap the active runner; returns the one replaced. */
	setRunner(next: CommandRunner): CommandRunner | null;
	/** The most recent entries as the CLI stores them, newest first — of `db` when named. */
	entries(limit?: number, db?: string): Promise<StoredEntry[]>;
	/** `datum tail --json`: the rows and the painted columns the tail pane lays out. */
	tailRows(): Promise<{ rows: TailRow[]; columns: TailColumn[] }>;
	/** The layout store: the person's own in `_internal` and a kit's in the data db (da-gg0v). */
	layouts: typeof layouts;
	/**
	 * Easy Sync (da-6kpj5): each database's state as its leading tab posts
	 * it, and the doors the Sync widget pairs through — a ticket to hand
	 * another copy, and a ticket from one to redeem.
	 */
	sync: {
		states(): Record<string, SyncState>;
		/** The databases whose sync THIS tab leads. */
		leads(): string[];
		offer(db: string, invite?: Invite): Promise<string>;
		connect(db: string, ticket: string): Promise<SyncReport>;
		/** Sign in to sync (da-nf1p4): with a passkey, or a PRF output already had. */
		signIn(make?: string, secret?: string): Promise<string>;
		/** Sign in the `datum sync login` a link names to this tab's account (da-mzqs4). */
		login(link: string): Promise<void>;
		/** Join the account's `chain` through `members` (addresses as JSON), with no invite. */
		accountJoin(db: string, chain: string, members: string[], prf: string): Promise<SyncReport>;
		/** Read the account record, join what it lists, publish it again (da-rnxp4), with the passkey's PRF output (da-k04lr); whether the relay held one when read. */
		accountRecord(prf: string): Promise<AccountRead>;
		/** Read when the relay's account record was signed, no passkey asked (da-6vmak): the Sync widget's half-hourly read. */
		recordSigned(): Promise<void>;
		/** `datum --db <db> <argv>`, a `sync` act, approved with a passkey when the chain is locked (`syncAct`). */
		act(db: string, argv: string[]): Promise<RunResult>;
		/** Connect the sync vault's Dropbox (da-ogywr), out of the Sync widget until «Add Sync Vault» (da_jo4qko08). */
		vault: { connect: typeof connectDropbox };
	};
	/**
	 * The live tree (da-jdop): what is on screen, and the one way to change
	 * it — plus what THIS SESSION has set over it (da-vhwq), key by key, so
	 * a test can say that a tab's settings were forgotten when it closed.
	 */
	layout: {
		current(): Layout;
		apply(op: (layout: Layout) => Layout): void;
		kinds(): WidgetKindMeta[];
		session(): Record<string, Record<string, unknown>>;
		/** Everything this session set, forgotten, the copy this device keeps included. */
		forgetSession(): void;
		/** What the widget in tab `tabId` is DRAWN from: the tree's settings with this session's over them. */
		settings(tabId: string): Record<string, unknown> | undefined;
	};
	/** The root tabs (da-0a5o): open a layout by name, save, restore, save as. */
	shell: typeof shell;
	/** The page's history (#lib/back.ts): `settled` once every back and push it asked for has landed. */
	history: { settled(): Promise<void> };
	/** Layout mode (da-vvcxc): whether it is on, and its doors in and out. */
	mode: { on(): boolean; enter(): void; accept(): void; discard(): void };
	/**
	 * The bottom bar's pills: what the time cursor will set, and a test does.
	 * And `last`, the bar's receipt: the newest command recorded and its
	 * result, whichever door it came in by. And `commands`, whether the command widget over the output is up, and
	 * with `open` it put up or away: a pill added opens it, and the `❯` no longer does (da_zyy0ghv5).
	 */
	bar: { pills(): Pill[]; setPills(next: Pill[]): void; removePill(id: string): void; last(): LastRun | null; commands(open?: boolean): boolean };
	/**
	 * The time cursor (da-wnt2): the instant the page is pointed at, as a
	 * click on a day sets it. `of()` is the whole SELECTION (da-rskp) — its
	 * `rel` when it is relative and its `span` when it is a range — and
	 * `point()` is the one door that sets any of those.
	 */
	cursor: {
		at(): Date | null;
		set(at: Date | null): void;
		of(): Cursor | null;
		point(sel: (Partial<Cursor> & { at?: Date }) | null): void;
	};
	/**
	 * Open the setup widget (da-fu29p) on `field` — none is a new one,
	 * `verb` its kind chosen, `brought` from another pane or filled with an
	 * `example` — resolving with what its place's next save ran, or null
	 * when it is left without one.
	 */
	field(field?: string, verb?: Verb | null, options?: { brought?: boolean; example?: Example }): Promise<RunResult | null>;
	/** The fields list as a popup (da_lib652vs): the field tapped, or null. */
	pickField(title?: string, readonly?: boolean): Promise<string | null>;
	/** The retime widget opened on an entry, as the tail menu's «retime to…» will (da_q4pvbwkd). */
	retime(hid: string): void;
	/** The backup destinations' kinds (#lib/backups.ts), by name: what a plan's `kind` opens. */
	backupKinds: Record<string, DestinationKind>;
	/** `datum help <name>` in the Help place, as the Help button opens it (da-efruz). */
	help(name?: string): Promise<void>;
	/**
	 * The tutorial's lessons (da-6cvrd), the very objects its tabs read, a game's Reset, which ends the active states of the fields it is given (da-uzyih.4864), and Home's reset, refused outside the tutorial (da-uzyih.4893).
	 * `cafe` is the occur lesson's scene (da-nl1co) and `house` the switch lesson's (da-uzyih.4867), each: `round.seed` its next round (null, a fresh one each), `scene` what a seed scripts. `den` is «On and off»'s round, which a test shortens (da-rru2t).
	 */
	tutorial: { lessons: Lesson[]; startOver(fields: string[]): Promise<void>; reset(): Promise<void>; cafe: typeof cafe; house: typeof house; den: Round };
}

/** Publish the handle on `target` (the window, in the app). */
export function installConsole(target: Record<string, unknown>): void {
	const handle: DatumConsole = {
		// No pills (the bottom bar's time cursor is the bar's, not a
		// console line's): what is typed here is what runs.
		run: (argv, stdin) => press(argv, undefined, stdin),
		runLine: (line) => press(shellSplit(line), line),
		runQuiet: run,
		runQuietLine: runLine,
		setRunner,
		entries: storedEntries,
		tailRows: tailListing,
		layouts,
		layout: {
			current: () => get(layout),
			apply,
			kinds: () => Object.values(KINDS).map((k) => k.meta),
			session: () => get(session),
			forgetSession,
			settings: (tabId) => {
				const tree = get(layout);
				// A root tab of one widget answers for its pane's (da-7nh4l).
				const sole = soleWidgetOf(findTab(tree, tabId));
				return sole && withSession(sole.widget.settings, get(session)[keyOf(tree, sole.tab.id)]);
			}
		},
		shell,
		history: { settled },
		mode: { on: () => get(editing) !== null, enter: mode.enter, accept: mode.accept, discard: mode.discard },
		sync: { states: () => get(syncStates), leads: syncLeads, offer: syncOffer, connect: syncConnect, signIn: syncSignIn, login: syncLogin, accountJoin, accountRecord: syncAccountRecord, recordSigned: readRecordSigned, act: syncAct, vault: { connect: connectDropbox } },
		bar: { pills: () => get(pills), setPills, removePill, last: () => get(last), commands: (open) => (open === undefined || commandsOpen.set(open), get(commandsOpen)) },
		cursor: { at: () => get(cursor)?.at ?? null, set: setCursor, of: () => get(cursor), point: pointAt },
		field: openField,
		pickField,
		retime: openRetime,
		backupKinds: BACKUP_KINDS,
		help: explainCommand,
		tutorial: { lessons: LESSONS, startOver, reset: shell.resetTutorial, cafe, house, den: DEN }
	};
	target.datum = handle;
}
