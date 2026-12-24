// The destination bar's icons (da_ny50xf4t): each a path on a 24×24 box, stroked, drawn by RootBar.svelte.
// A layout's `icon` names one; a layout of the person's own picks it in its settings.

export const ICONS: Record<string, string> = {
	home: 'M3 11 12 4l9 7M6 9.5V20h12V9.5',
	fields: 'M4 6h16M4 12h16M4 18h10',
	collect: 'M12 7v10M7 12h10M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18',
	analyze: 'M4 20h16M7 16v-5M12 16V6M17 16v-8',
	sync: 'M4 12a8 8 0 0 1 14-5.3L20 9M20 4v5h-5M20 12a8 8 0 0 1-14 5.3L4 15M4 20v-5h5',
	// A person whose head is the sync arrows (da_3cqrtd4x): the Sync tab.
	account: 'M5 22a7 7 0 0 1 14 0zM6.8 7.3a5.2 5.2 0 0 1 9.1-3.44L17.2 5.35M17.2 2.1v3.25h-3.25M17.2 7.3a5.2 5.2 0 0 1-9.1 3.44L6.8 9.25M6.8 12.5v-3.25h3.25',
	more: 'M4 12a1.5 1.5 0 1 0 3 0 1.5 1.5 0 1 0-3 0M10.5 12a1.5 1.5 0 1 0 3 0 1.5 1.5 0 1 0-3 0M17 12a1.5 1.5 0 1 0 3 0 1.5 1.5 0 1 0-3 0',
	layout: 'M4 4h16v16H4zM4 10h16M10 10v10',
	star: 'M12 3l2.8 5.8 6.2.9-4.5 4.4 1 6.2-5.5-3-5.5 3 1-6.2L3 9.7l6.2-.9z',
	clock: 'M12 7v5l3 3M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18',
	book: 'M4 5a2 2 0 0 1 2-2h14v16H6a2 2 0 0 0-2 2zM4 21V5',
	heart: 'M12 20s-8-5-8-11a4 4 0 0 1 8-1 4 4 0 0 1 8 1c0 6-8 11-8 11',
	settings: 'M10.5 5.5L10.7 2.6L13.3 2.6L13.5 5.5L15.6 6.3L17.7 4.4L19.6 6.3L17.7 8.4L18.5 10.5L21.4 10.7L21.4 13.3L18.5 13.5L17.7 15.6L19.6 17.7L17.7 19.6L15.6 17.7L13.5 18.5L13.3 21.4L10.7 21.4L10.5 18.5L8.4 17.7L6.3 19.6L4.4 17.7L6.3 15.6L5.5 13.5L2.6 13.3L2.6 10.7L5.5 10.5L6.3 8.4L4.4 6.3L6.3 4.4L8.4 6.3zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6',
	sun: 'M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6M12 2v3M12 19v3M2 12h3M19 12h3M5 5l2 2M17 17l2 2M5 19l2-2M17 7l2-2',
	// The tail's column (da_1xef1n3k): the field pill narrows it, and the selection moves it.
	filter: 'M4 5h16l-6 7.5V19l-4-2v-4.5z',
	target: 'M12 3v4M12 17v4M3 12h4M17 12h4M12 7a5 5 0 1 0 0 10 5 5 0 0 0 0-10',
	// The entry selected, opened in the entry modal (da_0ruluai2): a page with lines.
	list: 'M8 6h12M8 12h12M8 18h12M4 6h.01M4 12h.01M4 18h.01',
	// The tutorial's lessons (da_68h3ifgo): a coffee cup for the moment, a TV for on/off; the change's is `home`.
	cup: 'M4 9h12v5a5 5 0 0 1-5 5H9a5 5 0 0 1-5-5zM16 10.5h1.5a2.5 2.5 0 0 1 0 5H16M8 3v3M12 3v3',
	tv: 'M3 7h18v12H3zM8 3l4 4 4-4M8 22h8',
	// A prompt, and a box of what was kept: the cli and backups layouts (da_fm0azkyp).
	prompt: 'M4 7l5 5-5 5M12 18h8',
	box: 'M3 4h18v4H3zM5 8v12h14V8M10 12h4',
	// A database's default in the brand's picker (da_2gz885lm): a cylinder.
	database: 'M4 6a8 3 0 1 0 16 0 8 3 0 1 0-16 0M4 6v12a8 3 0 0 0 16 0V6M4 12a8 3 0 0 0 16 0'
};

/**
 * The destinations a first visit's bar holds, by layout name (vividn, 2026-12-11: «Home → welcome · Fields →
 * setup · Collect → collect · Analyze → dayview · Account/Sync → sync · More»), Fields its own widget since da_efcuavj2,
 * Analyze its own since da_xz5pu22k (the day strip still `dayview`, under More),
 * whose «Track something new» opens setup: the word under its icon.
 */
export const DESTINATIONS: Record<string, { label: string; icon: string }> = {
	welcome: { label: 'Home', icon: 'home' },
	fieldlist: { label: 'Fields', icon: 'fields' },
	collect: { label: 'Collect', icon: 'collect' },
	analyze: { label: 'Analyze', icon: 'analyze' },
	sync: { label: 'Sync', icon: 'account' }
};

/**
 * The layouts More lists as shipped (da_fm0azkyp), in its order: the destinations, then the standalone widgets
 * vividn made prebuilt layouts (2026-12-14: «so dayview, cli, sync, docs, backups, settings»), each a layout of its
 * one widget in `BUILTIN` (defaults.ts). Their icons, where the destinations' don't say. The day strip is `dayview`
 * here, Analyze being `analyze` (da_xz5pu22k).
 */
export const SHIPPED = [...Object.keys(DESTINATIONS), 'dayview', 'cli', 'docs', 'backups', 'settings'];
const SHIPPED_ICONS: Record<string, string> = { dayview: 'sun', cli: 'prompt', docs: 'book', backups: 'box', settings: 'settings' };

/** The icon a root tab is drawn with: its own, its destination's or shipped layout's, else a layout's. */
export const iconOf = (tab: { layout?: string; icon?: string }): string =>
	ICONS[tab.icon ?? '']
		? (tab.icon as string)
		: (DESTINATIONS[tab.layout ?? '']?.icon ?? SHIPPED_ICONS[tab.layout ?? ''] ?? 'layout');
