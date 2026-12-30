/**
 * The way back (da-iw3j8). vividn, 2026-12-06: «we need better back functionality in the app. right now back
 * only switches between dbs. The history stack should be more gracefully managed, like switching between tabs,
 * closing modals (though there it should just pop on and off the stack)».
 *
 * So the page keeps a history entry for each step the browser's back undoes, which Android's back and iOS's
 * edge swipe are too: a root tab switched to (`switched`, from the shell) and a modal open (`stepped`, on its
 * `<dialog>`). A modal closed any other way, ×, Escape, the backdrop, a save, takes its entry with it, so a back
 * never lands on one closed already; an entry landed on anyway (a forward, a tab closed since) is passed over.
 * A database is a page of its own, and goes back as any page does.
 *
 * An entry also holds the bar as it was when it was left (da_ui2o5pfc): its pills and the time cursor they are the
 * face of. The field pill is the field whose page the Fields tab has open (da_69ufnlrt), which a field picked there
 * sets as a step of its own (`openPage`). A landing puts its entry's back, so a back undoes the selection whole.
 *
 * The bar as it is now is in the URL's #fragment too (da_gb8m39zo), replaced as it changes, never a step of its own,
 * and read once as the page loads, so a reload, a bookmark or a copied link keeps it. The fragment, never the
 * query: a browser sends no fragment to the host, and a field's name is the person's data.
 *
 * An entry's `page.state` is its index here. A back lands where the state says: every modal above it closes,
 * and its tab comes forward. Each change to the history waits for the one before: a push before a back has
 * landed would be the entry that back takes.
 */
import { browser } from '$app/env';
import { pushState, replaceState } from '$app/navigation';
import { page } from '$app/state';

/** The bar as an entry and the fragment hold it: its pills, and whatever else puts them back. */
type Bar = { pills: readonly { kind?: unknown; text?: unknown }[] };
/** How the bar is taken and put back, the cursor's (#lib/cursor.ts): this module imports none of it, which imports this. */
let bar: { take: () => Bar | undefined; put: (held: Bar, loading: boolean) => void } = { take: () => undefined, put: () => {} };
/** `put` is told `loading` when what it puts is the fragment's at load: there it only fills what storage did not. */
export function holdsBar<T extends Bar>(take: () => T, put: (held: T, loading: boolean) => void): void {
	bar = { take, put: put as (held: Bar, loading: boolean) => void };
	if (browser) restore(fromFragment(), true);
}

/** What a landing puts back beside its tab. */
interface Held {
	bar: Bar | undefined;
}
const held = (): Held => ({ bar: bar.take() });
function restore(h: Held | undefined, loading = false): void {
	if (h?.bar !== undefined) bar.put(h.bar, loading);
}
/** The field pill's field: the Fields tab's page. */
const paged = (): unknown => bar.take()?.pills.find((p) => p.kind === 'field')?.text;

/** The fragment saying `h`: none for a bare bar. */
const fragment = (h: Held): string => (h.bar?.pills.length ? `#${encodeURIComponent(JSON.stringify(h))}` : '');

/** What the URL's fragment holds; one that does not parse is none, and the next write replaces it. */
function fromFragment(): Held | undefined {
	try {
		const h = JSON.parse(decodeURIComponent(location.hash.slice(1)));
		if (Array.isArray(h.bar?.pills)) return h;
	} catch {
		// None, or not ours.
	}
}

/** This URL with the bar's fragment: what every entry is pushed and replaced as. */
const here = (h = held()): string => location.pathname + location.search + fragment(h);

interface Entry {
	/** The root tab in front at this entry. */
	tab?: string;
	/** A modal's entry, and how a back closes it: gone once it is closed. */
	modal?: boolean;
	close?: () => void;
	/** The bar as it was when this entry was last left. */
	held?: Held;
	/** A field's page this entry opened (`openPage`), which its page's own back takes. */
	page?: string;
}

/** This load's: an entry an earlier load of the page pushed is none of these. */
const LOAD = Math.random().toString(36).slice(2);
const entries: Entry[] = [{}];
let at = 0;
let based = false;

let chain: Promise<unknown> = Promise.resolve();
const queue = (op: () => unknown): Promise<void> => (chain = chain.then(op).catch((e) => console.error(e))).then(() => {});

/** How a landing brings a tab forward, the shell's: false where it is gone. */
let show: (tab: string) => boolean = () => true;
export const showTabs = (go: (tab: string) => boolean): void => void (show = go);

/**
 * A back of this page's own, waiting for its landing. Every traversal is one `landed` reads, ours too: a back
 * pressed while ours was on its way may arrive as the same popstate, and `page.state` says where both went.
 */
let ours: (() => void) | null = null;
/**
 * Popstates `landed` has not read yet. SvelteKit sets `page.state` a task or more after the popstate, so a back is
 * done only once `landed` has read it: a push in between would be the entry it lands on (da_mepfza39). Two may come
 * as one landing, the first's dropped for the second's.
 */
let traversals = 0;
/** Backs asked that have not landed, a late one's too, and who waits for them all (`settled`). */
let owed = 0;
const paid: (() => void)[] = [];
if (browser) addEventListener('popstate', () => void traversals++);

/**
 * One entry back, resolved once it has landed, or after a second with no landing: every change behind it waits on
 * this one, a database's load among them, so it never waits for a browser that does not answer (vremya on
 * #2400). A landing that comes later lands where `at` already is, unless a push came first, which lands it before
 * that push: `landed` goes forward again (da_ugb0n3c9), and `settled` waits for both.
 */
const step = (): Promise<void> => (at === 0 ? Promise.resolve() : traverse(at - 1, () => history.back()));

/** Ask the browser for the entry `to`, and be there once it has landed or a second has gone. */
const traverse = (to: number, ask: () => void): Promise<void> =>
	new Promise((done) => {
		const there = () => {
			clearTimeout(late);
			ours = null;
			at = to;
			done();
		};
		const late = setTimeout(() => (console.warn('datum: a back did not land within a second; going on'), there()), 1000);
		ours = there;
		owed++;
		ask();
	});

/** The browser put back at `at`, from below it. */
const forward = (): Promise<void> | undefined => {
	const by = at - (page.state.back ?? 0);
	if (by > 0) return traverse(at, () => history.go(by));
};

async function push(entry: Entry, left: Held): Promise<void> {
	if (entry.modal && !entry.close) return;
	entries[at].held = left;
	// The entry the page loaded on may hold an earlier load's state (a reload): it is this load's base.
	if (!based) await replaceState(here(left), {});
	based = true;
	entry.tab ??= entries[at].tab;
	entries.length = at + 1;
	entries.push(entry);
	at++;
	// A browser still on the entry a late back is to leave gives this one its place, or it would stay behind.
	await (!traversals && page.state.back === at ? replaceState : pushState)(here(), { back: at, load: LOAD });
}

const shut = (entry: Entry | undefined): void => {
	const close = entry?.close;
	if (entry) entry.close = undefined;
	close?.();
};

function land(to: number): void {
	// What is left, before a modal's close can change it.
	if (entries[at]) entries[at].held = held();
	for (let k = at; k > to; k--) shut(entries[k]);
	at = to;
	const entry = entries[to];
	restore(entries[to]?.held);
	const live = entry !== undefined && (entry.modal ? !!entry.close : entry.tab === undefined || show(entry.tab));
	if (!live && to > 0) void queue(async () => (await step(), land(at)));
}

/**
 * The fragment follows the bar, once the router can take a replace: a task after the layout first lands, which
 * is after SvelteKit's start. At most every quarter second, read when it runs, so a drag is a few writes (Safari
 * refuses a page's hundred and first replace in 30 s), and none where the fragment says it already. `now` writes at
 * once, for a pill taken away: a reload right after must not read it back.
 */
let begin: (() => void) | undefined;
const begun = new Promise<void>((done) => (begin = () => setTimeout(done)));
let due = false;
export function follow(now = false): void {
	if (due && !now) return;
	due = true;
	const write = () =>
		void queue(async () => {
			due = false;
			await begun;
			const url = here();
			if (url !== location.pathname + location.search + location.hash) await replaceState(url, page.state);
		});
	if (now) write();
	else setTimeout(write, 250);
}

/** `page.state` changed (routes/+layout.svelte): after a traversal, the entry it landed on. */
export function landed(state: App.PageState): void {
	begin?.();
	begin = undefined;
	if (!traversals) return;
	const n = traversals;
	traversals = 0;
	// One `step` gave up on, another of ours behind it: that one's landing says where the page is.
	if (owed > n) return void (owed -= n);
	// A back `step` gave up on, not one the person pressed.
	const late = !ours && owed >= n;
	ours?.();
	const to = state.back ?? 0;
	if (state.load !== undefined && state.load !== LOAD) history.back();
	// Where `at` is already: a back of our own, which went where it was sent.
	else if (late && to < at) void queue(forward);
	else if (to !== at) land(to);
	owed = Math.max(0, owed - n);
	if (!owed) paid.splice(0).forEach((done) => done());
}

/**
 * The root tab in front is now `tab`. A `step` pushes an entry, unless this one is the tab's already: a back
 * landed there, or a place pushed it before sliding in. To `stand` is no step: a tab closed, the tree built again.
 */
export const switched = (tab: string, how: 'step' | 'stand'): Promise<void> => {
	const left = held();
	return queue(() => {
		if (entries[at]?.tab === tab) return;
		if (how === 'step') return push({ tab }, left);
		entries[at].tab = tab;
	});
};

/** A field picked in the Fields tab: `pill` sets its pill, which opens its page, a step, so a back takes both (da_ui2o5pfc). */
export function openPage(field: string, pill: () => void): void {
	const left = held();
	pill();
	void queue(() => push({ page: field }, left));
}

/** The page's own back (‹ Fields): a back where this entry opened it, else `unpill`, the list with nothing to go back over. */
export const closePage = (unpill: () => void): Promise<void> =>
	queue(async () => {
		if (!entries[at].page || entries[at].page !== paged()) return unpill();
		entries[at].held = held();
		await step();
		restore(entries[at].held);
	});

/**
 * The CLI tab's ‹ (da_l58dtmsw): the browser's back, over what this tab pushed, to the tab in front before it, the
 * bar staying as it is. `otherwise` where no entry of this load has one still `there` (a reload, a page of its own).
 */
export const backToTab = (there: (tab: string) => boolean, otherwise: () => void): Promise<void> =>
	queue(async () => {
		const to = entries.slice(0, at).findLastIndex((e) => !e.modal && e.tab !== undefined && e.tab !== entries[at].tab && there(e.tab));
		if (to < 0) return otherwise();
		await traverse(to, () => history.go(to - at));
		land(to);
	});

/** On a modal `<dialog>` (`{@attach stepped}`): mounted open, it is a step; closed or unmounted, the step goes. */
export function stepped(dialog: HTMLDialogElement): () => void {
	const entry: Entry = { modal: true, close: () => dialog.close() };
	const left = held();
	void queue(() => push(entry, left));
	const release = () => {
		if (!entry.close) return;
		entry.close = undefined;
		// Off every closed modal on top: one closed beneath another waits for that one to close.
		void queue(async () => {
			while (entries[at].modal && !entries[at].close) await step();
		});
	};
	dialog.addEventListener('close', release);
	return release;
}

/** Load `url` once the history has settled: a back still to come would race the load. */
export const leave = (url: string, replace = false): Promise<void> =>
	queue(() => (replace ? location.replace(url) : location.assign(url)));

/**
 * Every change to the history asked for so far, done (da-z4pd8): a navigation of a test's own would race a back
 * still to come, a closed modal's. A frame and a task first: a `<dialog>`'s `close`, which asks for that back, comes with
 * the next frame in Chromium (da_t7rxc5mj), and is a task elsewhere.
 */
export async function settled(): Promise<void> {
	await new Promise((done) => requestAnimationFrame(() => setTimeout(done)));
	for (let was: Promise<unknown> | undefined; was !== chain; ) {
		await (was = chain);
		// A back `step` gave up on after a second still lands (da_pgzu8bj6), and may queue the way forward again.
		if (owed) await new Promise<void>((done) => paid.push(done));
	}
}
