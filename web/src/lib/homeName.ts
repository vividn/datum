// The database's name flies between Home and the input bar (da_2gugwb0d). vividn, 2026-12-11: «When switching to a
// different tab, please animate it going down into the input bar» (and back up on returning Home).
//
// One Brand twice, Home's big and the bar's, and each registers here. When the root tab in front starts or stops being
// Home, the name the reader was looking at is measured BEFORE the page redraws (a store's subscriber runs as the tree
// is set, and Svelte draws on the microtask after), and the other is drawn from there to its own place: a FLIP, so it
// works however the tab changed (a tap, a swipe, a place), in every browser, and whether or not the bar shows on Home.
// Under prefers-reduced-motion nothing moves.

import { layout } from '#lib/layout/current.ts';
import { soleWidgetOf } from '#lib/layout/tree.ts';
import type { Layout } from '#lib/layout/types.ts';

export type Where = 'home' | 'bar';

const names: Partial<Record<Where, HTMLElement>> = {};

/** Whether the root tab in front is Home: the welcome widget, alone. */
const isHome = (l: Layout): boolean => soleWidgetOf(l.root.tabs[l.root.active])?.widget.kind === 'welcome';

const reduced = (): boolean => typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;

/** How long the flight takes, in ms. */
export const FLIGHT_MS = 320;

let home: boolean | undefined;
/** Whether the shell has booted: the trees it draws until then, its last and its real one, are no switch. */
let booted = false;
export const shellBooted = (): void => void (booted = true);
layout.subscribe((l) => {
	const now = isHome(l);
	const was = home;
	home = now;
	if (was === undefined || was === now || !booted || reduced()) return;
	const from = names[was ? 'home' : 'bar']?.getBoundingClientRect();
	if (!from?.width) return;
	requestAnimationFrame(() => {
		const el = names[now ? 'home' : 'bar'];
		const to = el?.getBoundingClientRect();
		if (!el || !to?.width) return;
		const dx = from.left + from.width / 2 - (to.left + to.width / 2);
		const dy = from.top + from.height / 2 - (to.top + to.height / 2);
		// One scale for both axes: the same name in the same face at both ends keeps its aspect.
		// On its way it takes no press: it passes over the root tabs.
		const pointerEvents = 'none';
		el.animate([{ transform: `translate(${dx}px, ${dy}px) scale(${from.height / to.height})`, pointerEvents }, { transform: 'none', pointerEvents }], {
			duration: FLIGHT_MS,
			easing: 'cubic-bezier(0.2, 0.8, 0.2, 1)'
		});
	});
});

/** `use:flies={where}`: this element is the name at `where`. */
export function flies(node: HTMLElement, where: Where): { destroy(): void } {
	names[where] = node;
	return { destroy: () => void (names[where] === node && delete names[where]) };
}
