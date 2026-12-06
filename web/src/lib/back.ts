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
 * An entry's `page.state` is its index here. A back lands where the state says: every modal above it closes,
 * and its tab comes forward. Each change to the history waits for the one before: a push before a back has
 * landed would be the entry that back takes.
 */
import { browser } from '$app/env';
import { pushState, replaceState } from '$app/navigation';

interface Entry {
	/** The root tab in front at this entry. */
	tab?: string;
	/** A modal's entry, and how a back closes it: gone once it is closed. */
	modal?: boolean;
	close?: () => void;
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
 * A back of this page's own, waiting for its popstate. Every traversal is one `landed` reads, ours too: a back
 * pressed while ours was on its way may arrive as the same popstate, and `page.state` says where both went.
 */
let ours: (() => void) | null = null;
let traversed = false;
if (browser)
	addEventListener('popstate', () => {
		traversed = true;
		ours?.();
	});

/**
 * One entry back, resolved once there, or after a second with no popstate: every change behind it waits on
 * this one, a database's load among them, so it never waits for a browser that does not answer (vremya on
 * #2400). A popstate that comes later lands where `at` already is.
 */
const step = (): Promise<void> =>
	at === 0
		? Promise.resolve()
		: new Promise((done) => {
				const there = () => {
					clearTimeout(late);
					ours = null;
					at--;
					done();
				};
				const late = setTimeout(() => (console.warn('datum: a back did not land within a second; going on'), there()), 1000);
				ours = there;
				history.back();
			});

async function push(entry: Entry): Promise<void> {
	if (entry.modal && !entry.close) return;
	// The entry the page loaded on may hold an earlier load's state (a reload): it is this load's base.
	if (!based) await replaceState('', {});
	based = true;
	entry.tab ??= entries[at].tab;
	entries.length = at + 1;
	entries.push(entry);
	at++;
	await pushState('', { back: at, load: LOAD });
}

const shut = (entry: Entry | undefined): void => {
	const close = entry?.close;
	if (entry) entry.close = undefined;
	close?.();
};

function land(to: number): void {
	for (let k = at; k > to; k--) shut(entries[k]);
	at = to;
	const entry = entries[to];
	const live = entry !== undefined && (entry.modal ? !!entry.close : entry.tab === undefined || show(entry.tab));
	if (!live && to > 0) void queue(async () => (await step(), land(at)));
}

/** `page.state` changed (routes/+layout.svelte): after a traversal, the entry it landed on. */
export function landed(state: App.PageState): void {
	if (!traversed) return;
	traversed = false;
	const to = state.back ?? 0;
	if (state.load !== undefined && state.load !== LOAD) history.back();
	// Where `at` is already: a back of our own, which went where it was sent.
	else if (to !== at) land(to);
}

/**
 * The root tab in front is now `tab`. A `step` pushes an entry, unless this one is the tab's already: a back
 * landed there, or a place pushed it before sliding in. A place `leave`s by closing, so its entry goes: back to
 * the tab under it, else the new tab's. To `stand` is no step: a tab closed, the tree built again.
 */
export const switched = (tab: string, how: 'step' | 'leave' | 'stand'): Promise<void> =>
	queue(() => {
		if (entries[at]?.tab === tab) return;
		if (how === 'leave' && entries[at - 1]?.tab === tab) return step();
		if (how === 'step') return push({ tab });
		entries[at].tab = tab;
	});

/** On a modal `<dialog>` (`{@attach stepped}`): mounted open, it is a step; closed or unmounted, the step goes. */
export function stepped(dialog: HTMLDialogElement): () => void {
	const entry: Entry = { modal: true, close: () => dialog.close() };
	void queue(() => push(entry));
	const release = () => {
		if (!entry.close) return;
		entry.close = undefined;
		void queue(() => entries.indexOf(entry) === at && step());
	};
	dialog.addEventListener('close', release);
	return release;
}

/** Load `url` once the history has settled: a back still to come would race the load. */
export const leave = (url: string, replace = false): Promise<void> =>
	queue(() => (replace ? location.replace(url) : location.assign(url)));

/**
 * Every change to the history asked for so far, done (da-z4pd8): a navigation of a test's own would race a back
 * still to come, a closed modal's. A task first, since a `<dialog>`'s `close`, which asks for that back, is one.
 */
export async function settled(): Promise<void> {
	await new Promise((done) => setTimeout(done));
	for (let was: Promise<unknown> | undefined; was !== chain; ) await (was = chain);
}
