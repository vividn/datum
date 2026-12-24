// The layout tree — the shape every part of the flexible dashboard agrees on.
//
// Decided with vividn on 2026-09-10 (the design conversation is in vremya's
// notes, `dashboard-layout-design-2026-09-10.md`). This file is the contract
// between the engine (the renderer and the tree operations), persistence
// (layouts are datum entries in an internal database), the widgets and the
// kits that ship layouts, so that they can be built in parallel. Types and
// the version only: no functions live here.
//
// The words, in vividn's vocabulary: a PANE is a holder, a WIDGET is the
// thing inside it. A pane has one or more TABS; a tab holds either a widget
// or a SPLIT, and a split holds panes — so it is trees all the way down.
// The dashboard's own top-level tabs are simply the root pane's tabs, and a
// saved layout can be embedded in any pane as a widget of kind `layout`.
//
// (The collect widget's own buttons were once called "widgets" too — the
// older sense, da-nz29; they are `FieldButton`s in `fields.ts` now, and the
// widget as a whole is one widget KIND here.)

/** Bumped when the shape below changes. A stored tree carries its version. */
export const LAYOUT_VERSION = 1;

/** Stable within one layout; minted when a node is created, never reused. */
export type NodeId = string;

/** Where a pane's title bar (and its tabs, when it has several) sits. */
export type BarEdge = 'top' | 'bottom' | 'left' | 'right';

/** Where along that edge the title and the tabs are gathered. */
export type BarAlign = 'start' | 'center' | 'end';

export interface Bar {
	edge: BarEdge;
	align: BarAlign;
}

/**
 * A widget instance: a registered kind plus its own settings.
 *
 * `settings` is the widget's to interpret (the day strip's bar height, the
 * custom pane's argv, an embedded layout's name) and is saved with the
 * tree, which is how two day views can differ. Unknown keys are kept, not
 * dropped: a newer app may have written them.
 *
 * What the widget is DRAWN from is this WITH THIS SESSION'S OVER IT
 * (da-vhwq, `session.ts`): a setting changed from the menu, or by the
 * widget itself, is the session's until «Save options with layout» folds
 * it in here. So this is what the LAYOUT says, not what is on the screen.
 */
export interface Widget {
	id: NodeId;
	kind: string;
	settings: Record<string, unknown>;
}

/**
 * A split: panes side by side (`row`) or stacked (`column`).
 *
 * `ratios` has one entry per child and sums to 1; dragging the border
 * between two children moves weight from one to the other and leaves the
 * rest alone. A split always has at least two children — one child is not
 * a split, and the tree operations collapse it (auto-unnest).
 */
export interface Split {
	id: NodeId;
	direction: 'row' | 'column';
	ratios: number[];
	children: Pane[];
}

/** One tab of a pane: a widget, or a split of further panes (nesting). */
export interface Tab {
	id: NodeId;
	/** Shown on the tab; when absent, the widget kind's own title is used. */
	title?: string;
	/**
	 * A per-device lock older trees and drafts carry (da-2a5y). Layout mode
	 * replaced it (da-vvcxc): `inline` and `extract` drop it, nothing reads it.
	 */
	locked?: boolean;
	content: Widget | Split;
	/**
	 * The saved layout this tab holds, inlined (da-0a5o): its content IS
	 * that layout's tree, and the shell saves and restores it by this name.
	 */
	layout?: string;
	/**
	 * A root tab's layout may be TALLER THAN THE SCREEN (da-py6pl): this many
	 * screens tall, at least one, and the page scrolls. A border dragged down
	 * then grows the pane above it and pushes the panes below down, and the
	 * layout's foot grows its last pane. Absent: the layout fits one screen.
	 * Saved on the layout's root pane (`Pane.tall`, `inline` and `extract`),
	 * so a kit's `[[layout]]` can set it.
	 */
	tall?: number;
	/**
	 * A root tab's COMMAND (da-339ec): the prompt bar draws it as a pill
	 * nothing erases, and a line typed there runs as `<command> <typed>` —
	 * so on the setup tab `coffee` is `setup coffee`. Other commands are run
	 * from other tabs, for now. Saved on the layout's root pane, as `tall`.
	 */
	command?: string;
	/**
	 * A root tab's ICON on the destination bar (da_ny50xf4t): a name in `ICONS` (#lib/layout/icons.ts),
	 * which a layout's settings pick. Absent: its destination's, or the generic layout's. Saved as `tall`.
	 */
	icon?: string;
	/** `false`: the control panel is hidden while this root tab is in front (`hidesPanel`, tree.ts). Saved as `tall`. */
	input?: false;
	/** The root bar's one TEMPORARY tab (da_t8tn2xum): in its middle, gone 20 s after it is left. The device's, never saved with the layout. */
	temp?: true;
}

/** What a root tab keeps on its layout's root pane, and the pane gives back (shell.ts). */
export const ROOT_KEYS = ['tall', 'command', 'icon', 'input'] as const;

/**
 * A pane: the holder. Always at least one tab. The bar carries the title
 * when there is one tab and the tab strip when there are more; swiping
 * across the pane's content moves between tabs along the bar's axis.
 */
export interface Pane {
	id: NodeId;
	tabs: Tab[];
	/** Index into `tabs`. */
	active: number;
	bar: Bar;
	/** On a saved layout's root pane only: its tab's `ROOT_KEYS`. */
	tall?: number;
	command?: string;
	icon?: string;
	input?: false;
	/**
	 * An older save's (da-339ec): its root tab's output started closed. Read by nothing and dropped as it
	 * loads, since the output section is open or closed for the whole app now (da-qu9j8).
	 */
	output?: 'closed';
	/**
	 * Takes its content's height (a row's width), not its ratio of the split: its
	 * siblings share what is left. In a tall root's column it is room on top of the
	 * screens, which the siblings take their ratios of (da-83y6w).
	 */
	fit?: boolean;
}

/**
 * A whole layout, as stored: one root pane.
 *
 * `name` is the layout's identity (the datum entry's id); `designedFor`
 * is advisory — any layout may be shown on any device, and vividn wants the
 * choice left to the user, so this only helps a picker sort.
 */
export interface Layout {
	version: typeof LAYOUT_VERSION;
	name: string;
	/** @shallow the page's own tree, read back as it wrote it: no key under it is the CLI's. */
	root: Pane;
	designedFor?: 'mobile' | 'desktop';
}

/**
 * What the registry knows about a widget kind, independent of Svelte.
 *
 * The component that draws the kind is registered beside this in the
 * engine; this is the part persistence, the chooser and the kit tooling can
 * read without importing a component. A kind has no floor: a pane shrinks
 * until only its frame is left (da-zh2o).
 */
export interface WidgetKindMeta {
	kind: string;
	/** The title the pane shows when the tab has none of its own. */
	title: string;
	/** What a fresh instance starts with. */
	defaultSettings: Record<string, unknown>;
	/**
	 * The settings a reader may set from the menu the widget's NAME opens
	 * (da-gvdc, moved out of a modal and into the menu by da-vhwq), one
	 * item each drawn from this list. Each `key` has its default in
	 * `defaultSettings`.
	 */
	options?: WidgetOption[];
}

/**
 * One setting the widget's menu draws: a switch (one item that turns over
 * when pressed) or one of a few named values (a submenu of words).
 *
 * EVERY one of them is THIS SESSION'S (da-vhwq, `session.ts`) — held in
 * memory against the tab, dirtying no draft, and starting back at what the
 * layout says on a reload. `da-xhio` marked the one option that was, with
 * a `session` flag; the flag is gone because there is nothing left for it
 * to tell apart. What writes a setting into the layout is «Save options
 * with layout», and nothing else. Every option declares its default in
 * `defaultSettings`.
 */
/** `glyph`: a character drawn before the label, as a menu item's (PaneMenu.svelte). */
export type WidgetOption = { key: string; label: string; glyph?: string } & (
	| { type: 'boolean' }
	| { type: 'choice'; choices: Choice[] }
	/**
	 * Choices no registry can list — the fields there are, the keys their
	 * entries carry — read as the menu is built, from the settings shown and
	 * what the widgets on the page `offers` now (options.ts, da-xv7ti).
	 * `many`: the value is a LIST of them, each a switch in the submenu.
	 */
	| { type: 'offered'; many?: boolean; choices: (shown: Record<string, unknown>, offers: Offers) => Choice[] }
);

export type Choice = { value: string; label: string };

/** What the widgets on the page offer their menus now, by a name of each kind's own. */
export type Offers = Record<string, Choice[]>;

/** Type guards, so a tab's content can be told apart without a `kind` tag. */
export const isSplit = (content: Widget | Split): content is Split => 'children' in content;
export const isWidget = (content: Widget | Split): content is Widget => 'kind' in content;
