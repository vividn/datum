// Every button in every sheet, dialog and menu the shipped desktop page
// opens, tapped (da-juku7): a double outline is exactly a tap that wrote or
// ran, as on the page itself. The how is `support/taps.mjs`'s `everyLayer`.
//
// This file walks the `rest` of the page's openers; the menus that reshape
// the layout are `act-taps-dialogs-layout` and `act-taps-dialogs-pane`, and
// a widget's options menu `act-taps-dialogs-menu`, a file each for node's
// per-file budget. Desktop alone: a phone walk would
// double the cost again.

import { everyLayer } from './support/taps.mjs';
import { DESKTOP, widgetPane } from './support/layout.mjs';
import { resolveLibAsSource } from './support/libhook.mjs';

resolveLibAsSource();
const { DEFAULT_LAYOUT } = await import('../src/lib/layout/defaults.ts');

// The shipped tree, as act-taps-desktop has it, with the settings widget
// beside it: its doors were the gear's menu, a layer, until da_ny50xf4t, and
// are a place's buttons now, which More opens as a tab no walk follows. Twice, a widget on each of its sub-tabs.
const desk = {
	...DEFAULT_LAYOUT,
	root: {
		id: 'beside',
		tabs: [
			{
				id: 'beside-tab',
				content: { id: 'beside-split', direction: 'row', ratios: [1 / 2, 1 / 4, 1 / 4], children: [DEFAULT_LAYOUT.root, widgetPane('settings', 'settings'), widgetPane('settings-db', 'settings', { tab: 'database' })] }
			}
		],
		active: 0,
		bar: DEFAULT_LAYOUT.root.bar
	}
};

// What the walk has to reach: the sheet «Delete plan» slipped through in
// (#241), its confirm, the root tab's menu, whose «Save layout» writes and
// so is double (da-kk0vr), and the chooser of the bar's «+» (da_18rftrrl).
everyLayer('desktop', { ...DESKTOP, desk }, 'rest', [
	'page: main',
	'page: new tab',
	'settings: Backups',
	'settings: Backups › backups: Delete plan'
]);
