// The guides (da-oefd0): how to use datum.day, in plain words a newcomer
// reads. vividn, 2026-11-05: «the help dialogs are too geared towards the
// command line. They should be more about how to use the widgets and web
// site. Each widget should carry with it in the code how to use it, and
// document all of its features».
//
// A widget's guide is its registry entry's `guide` (layout/registry.ts); the
// page's, the Help button's general help, is here. The Help place draws one
// (layout/Guide.svelte), and the docs widget lists them all under its
// contents, as pages of their own.

import { writable } from 'svelte/store';
import { builtinLayout } from './layout/defaults.js';
import { KINDS, titleOf } from './layout/registry.js';
import { demoSrc } from './demo.js';
import { markdown, OUTWARD } from './markdown.js';
import type { Action } from './actions.js';

/**
 * The doc a docs widget is asked to show (da-7dflk): a widget's guide, from its
 * menu's «Documentation» or its tour's «read more» (`openGuide`, help.ts), or a doc
 * at its heading `hash`, with a ‹ to where it was asked from (`openDoc`). The
 * docs widget drawn, or the one that opens, goes to it and clears it.
 */
export const docsAsked = writable<{ doc: string; hash?: string; from?: DocsFrom } | null>(null);

/** Where a doc was asked from: its name, and the way back there. */
export interface DocsFrom {
	label: string;
	back: () => void;
}

/** A guide's page in the docs widget. */
export const guidePath = (name: string) => `widgets/${name}.md`;

/** The page's guide, by the name a kind's goes by. */
export const PAGE = 'page';

export interface Guide {
	title: string;
	/** Markdown. */
	text: string;
	/** The `datum help` page it folds at its end. */
	commands?: string;
}

const PAGE_GUIDE = `datum.day is a page of widgets: each draws something of your data, or is a way to log it. You choose which widgets a page shows, and where; at the foot of every page is the bar, the command line.

## Tabs

The bar of tabs, at the foot of a phone and down the left of a wider screen, holds your pages, the database's name and the clock among them: six at a time on a phone, and down a wider screen as many as fit. The last is a **+**: tap it and choose a layout, and that is a new tab in its place, the **+** moving one on. Tap one to open it; tap the one open for its menu: **Modify layout**, and **Choose layout**, which puts another layout in that tab. On a phone, swipe sideways anywhere on the page to go to the next. With **Wrap tabs when swiping** in **Settings**, a swipe past the last tab goes to the first. With more tabs than fit, the bar has pages: swipe along it, or tap the small triangle at its edge, to turn to the next; they go round as the tabs do. Drag a tab along the bar to move it (on a phone, hold it still first), or onto the **✕** that shows in the middle meanwhile to close it. A tab in italics is not saved yet: tap it while it is open to keep it. An orange dot on a tab says its layout changed and is not saved.

The small dotted **⋯** in the middle of the bar shows every layout there is, those on the bar tinted: **Settings**, the docs, the backups, the day view, the CLI, a layout you saved, or **New layout**, which starts empty. Pick one on the bar and it is opened there; any other, and anything opened from elsewhere, is a temporary tab there, in a dotted outline: it closes by itself 20 seconds after you leave it, as a hand sweeps round behind it. To keep it, hold it until it pops out, and drop it where you want it among the tabs. To open another in its place, tap it while it is open and choose.

## Settings and Help

**Settings**, under the bar's **⋯**, has two tabs. **App** holds signing in, **Reset default layouts**, which puts datum's own tabs back as they shipped and leaves the layouts you saved alone, and the version. **Database** holds the open database's **Sync** and **Backups**, each opening a place of its own (a modal on a desktop, a tab on a phone). The **ⓘ** beside a setting says what it does.

**(?)** is Help. Press it, then tap anything: a command, a pill or a control is explained instead of used, here, and a widget starts its tour. Press it twice for this page. Escape lets it go.

On the right of the top bar, sync says what it is doing: «syncing», «sync paused» (tap to resume), and a ⚠ when a device joined or something needs you.

## Widgets and their menus

Each pane shows a widget, named in its title bar. Tap the name for its menu: **Modify** changes this one widget's pane (below), **Reset widget** puts its options back as it started, then its options, a line each. An option changes what this tab shows on this device, and is kept across a reload; **Save options with layout**, there once you have changed one, writes them into the layout. Then **? help**, the widget's tour: its parts lit one by one, each inviting you to tap, scroll or type there, and how it works with the widgets beside it, ending in **read more**; and **Documentation**, its guide in the docs. In a tour, **skip** goes on without doing what it asks, and **leave** or Escape ends it. The square before the name maximizes the pane to the whole page, and again restores it.

## Modify mode

To change a layout, hold its open tab and let go without moving (or right-click it, press the menu key, or choose **Modify layout** in its menu). The page turns hatched and the widgets go dim and still: nothing logs or edits while you arrange. Every border is a handle to drag, each pane has **+** again, and **×** where it has one tab (a pane of several closes the tab in front from its menu), and the maximize square becomes a handle to move its bar to another edge. A pane's name now opens **Change Widget**, **Rename pane**, **Split** (an arrow each way), **Break out** (into a pane down a whole side), **Widget options ▸** and **Close pane**; holding a pane's name opens Change Widget too. The open tab's name opens **Change Widget**, **Split**, **Taller than the screen** and **Close tab**.

The tab you are changing has **↺** on its left and **✓** on its right, and the bar at the foot says **modify mode** between the same two:

- **✓** (or Enter) applies the change on this device, across reloads. The tab wears an orange dot until **Save** in modify mode writes it into the database, so every device you sync has it.
- **↺** (or Escape) resets the page to how it was.

To change one widget's pane alone, hold its name, or choose **Modify** in its menu. That pane wears **↺** and **✓** either side of its name, and everything else goes dim and still until you choose one.

Modify mode's toolbar, over the tabs and the command line, holds the rest: the layout's icon and name, a tap each to change them; its **⋯**, with **Input bar**, **Save layout as** and the tab's place on the bar; the version laid out, with an arrow back to the ones saved before, and **Factory default** for one datum ships; and **Save** and **Cancel**, or **Back** while nothing changed.

## The bar

The bar's lower row is the command line: the database's mark, the clock, and the box you type in. Enter runs what you typed; ↑ and ↓ walk back through what you ran. Escape clears the pills, then the text.

Flick up on the bar, or on a phone on the strip under it, for what the last command answered, and down to close it; from there, pull up for the whole history, oldest first. On a wide screen the tab at the bar's left edge opens and closes the answer too, and PageUp and PageDown do the same from the box. At the row's left end, **Open CLI** opens the whole history and, open, reads **Close CLI** and goes back to one row, as a swipe down at its top does; **Clear** under it takes the commands off the screen, never your data.

A widget you tap puts **pills** in the box: a time (the next entry is logged then, not now), a length, the entries you selected, or a field the widgets narrow to. Tap a pill to take it away. Hold one still, or right-click it, to lock it: it wears a lock and a white ring, and stays for the next command and after a reload; tap it to unlock it. Escape takes away the pills, then the locked ones, then what you typed.

What you run goes through the same datum as a terminal's, in this browser, on data kept on this device.`;

/** The guide named `name`, the page's or a kind's. */
export const guideOf = (name: string): Guide | undefined =>
	name === PAGE
		? { title: 'Using datum.day', text: PAGE_GUIDE }
		: KINDS[name] && { title: titleOf(name), text: KINDS[name].guide, commands: KINDS[name].commands };

/**
 * The kinds whose guides the docs list: every kind any database offers, and a kit's widget, which
 * the chooser offers by its kit; not the notice a broken layout shows, which no one opens.
 * A function, read once the registry is: the registry imports the docs widget, which reads this.
 */
export const guided = (): string[] => Object.keys(KINDS).filter((kind) => !KINDS[kind].db && (!KINDS[kind].hidden || kind === 'kit'));

/** A line of a guide that is one of its kind's demos (da-2fxiz): `[what it shows](demo:<name>)`. */
export const DEMO = /^\[([^\]]+)\]\(demo:([\w-]+)\)$/gm;
const escape = (text: string) => text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
const attr = (text: string) => escape(text).replace(/"/g, '&quot;');

/** The frame that plays `name` of `kind`'s demos from the `/demo` page at `page`; its words where the kind has none by that name. */
function demoFrame(kind: string, name: string, label: string, page: string): string {
	const demo = KINDS[kind]?.demos?.[name];
	if (!demo) return escape(label);
	return `<iframe class="demo" src="${attr(demoSrc(page, kind, name))}" title="${attr(label)}" width="${demo.width}" height="${demo.height}" loading="lazy"></iframe>`;
}

/**
 * `text` drawn by `draw`, what each of `swaps` matches held out of it and put back as
 * its maker makes it: markdown keeps no link but http, https or mailto (da-hse1u), nor HTML.
 */
function holding(text: string, swaps: [RegExp, (...m: string[]) => string][], draw: (text: string) => string): string {
	const held: string[] = [];
	for (const [pattern, make] of swaps) text = text.replace(pattern, (...m: string[]) => `\u0001${held.push(make(...m)) - 1}\u0001`);
	return draw(text).replace(/\u0001(\d+)\u0001/g, (_, i: string) => held[Number(i)]);
}

/** `text`, the guide of `kind`, drawn by `draw`, each demo line a frame playing it (`demoFrame`). */
export const withDemos = (text: string, kind: string, page: string, draw: (text: string) => string): string =>
	holding(text, [[DEMO, (_, label, name) => demoFrame(kind, name, label, page)]], draw);

/**
 * A guide's Markdown as the Help place draws it (#lib/markdown.ts), the guide of `kind`.
 * A link to one of datum's actions is a button (#lib/actions.ts, da-uzl16), which
 * Guide.svelte wires: `[Open Sync](act:place/sync)` opens it (da-7s7xc), and one to a
 * name no place has is its text. A demo line is a frame playing it, from the `/demo`
 * page at `page` (`withDemos`).
 */
export function guideHtml(text: string, kind = '', page = ''): string {
	const act = (action: Action) => action.kind !== 'place' || builtinLayout(action.name, false) !== null;
	return withDemos(text, kind, page, (text) => markdown(text, { ...OUTWARD, act }));
}
