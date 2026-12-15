// The destination bar's icons (da_ny50xf4t): each a path on a 24×24 box, stroked, drawn by RootBar.svelte.
// A layout's `icon` names one; a layout of the person's own picks it in its settings.

export const ICONS: Record<string, string> = {
	home: 'M3 11 12 4l9 7M6 9.5V20h12V9.5',
	fields: 'M4 6h16M4 12h16M4 18h10',
	collect: 'M12 7v10M7 12h10M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18',
	analyze: 'M4 20h16M7 16v-5M12 16V6M17 16v-8',
	sync: 'M4 12a8 8 0 0 1 14-5.3L20 9M20 4v5h-5M20 12a8 8 0 0 1-14 5.3L4 15M4 20v-5h5',
	// A person and the sync arrows side by side (da_k4l1qvkr): the Account & Sync tab.
	account: 'M5.5 11a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5zM1 18a4.5 4.5 0 0 1 9 0zM13.2 12a4.8 4.8 0 0 1 8.4-3.18l1.2 1.38M22.8 7.2v3h-3M22.8 12a4.8 4.8 0 0 1-8.4 3.18l-1.2-1.38M13.2 16.8v-3h3',
	more: 'M4 12a1.5 1.5 0 1 0 3 0 1.5 1.5 0 1 0-3 0M10.5 12a1.5 1.5 0 1 0 3 0 1.5 1.5 0 1 0-3 0M17 12a1.5 1.5 0 1 0 3 0 1.5 1.5 0 1 0-3 0',
	layout: 'M4 4h16v16H4zM4 10h16M10 10v10',
	star: 'M12 3l2.8 5.8 6.2.9-4.5 4.4 1 6.2-5.5-3-5.5 3 1-6.2L3 9.7l6.2-.9z',
	clock: 'M12 7v5l3 3M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18',
	book: 'M4 5a2 2 0 0 1 2-2h14v16H6a2 2 0 0 0-2 2zM4 21V5',
	heart: 'M12 20s-8-5-8-11a4 4 0 0 1 8-1 4 4 0 0 1 8 1c0 6-8 11-8 11',
	settings: 'M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6M12 2v3M12 19v3M2 12h3M19 12h3M5 5l2 2M17 17l2 2M5 19l2-2M17 7l2-2',
	// The tail's column (da_1xef1n3k): the field pill narrows it, and the selection moves it.
	filter: 'M4 5h16l-6 7.5V19l-4-2v-4.5z',
	target: 'M12 3v4M12 17v4M3 12h4M17 12h4M12 7a5 5 0 1 0 0 10 5 5 0 0 0 0-10',
	list: 'M8 6h12M8 12h12M8 18h12M4 6h.01M4 12h.01M4 18h.01',
	// The tutorial's lessons (da_68h3ifgo): a coffee cup for the moment, a TV for on/off; the change's is `home`.
	cup: 'M4 9h12v5a5 5 0 0 1-5 5H9a5 5 0 0 1-5-5zM16 10.5h1.5a2.5 2.5 0 0 1 0 5H16M8 3v3M12 3v3',
	tv: 'M3 7h18v12H3zM8 3l4 4 4-4M8 22h8',
	// More's prebuilt layouts (da_fm0azkyp): a prompt for the CLI, a box for the backups.
	prompt: 'M4 6l5 6-5 6M12 18h8',
	box: 'M3 4h18v4H3zM5 8v12h14V8M10 12h4'
};

/**
 * The shipped destinations by layout name, the word under each one's icon, in More's order (da_fm0azkyp). A first
 * visit's bar holds the first five (vividn, 2026-12-11: «Home → welcome · Fields → setup · Collect → collect · Analyze
 * → dayview · Account/Sync → sync · More»), Fields its own widget since da_efcuavj2, whose «Track something new» opens
 * setup; the rest are standalone widgets shipped as layouts (vividn, 2026-12-14: «put some of the standalone widgets
 * as prebuilt layouts instead: so dayview, cli, sync, docs, backups, settings»).
 */
export const DESTINATIONS: Record<string, { label: string; icon: string }> = {
	welcome: { label: 'Home', icon: 'home' },
	fieldlist: { label: 'Fields', icon: 'fields' },
	collect: { label: 'Collect', icon: 'collect' },
	dayview: { label: 'Analyze', icon: 'analyze' },
	sync: { label: 'Account & Sync', icon: 'account' },
	cli: { label: 'CLI', icon: 'prompt' },
	docs: { label: 'Docs', icon: 'book' },
	backups: { label: 'Backups', icon: 'box' },
	settings: { label: 'Settings', icon: 'settings' }
};

/** The icon a root tab is drawn with: its own, its destination's, else a layout's. */
export const iconOf = (tab: { layout?: string; icon?: string }): string =>
	ICONS[tab.icon ?? ''] ? (tab.icon as string) : (DESTINATIONS[tab.layout ?? '']?.icon ?? 'layout');
