/**
 * Who under a finger can take its motion: a pane frame's swipe asks before
 * claiming one (PaneFrame.svelte), and `holdPage` before letting a pull down
 * reach the browser.
 */

/** The page is pinch-zoomed: a drag in it pans the zoomed view (da_qy7a92jo). */
export const pinched = (): boolean => (globalThis.visualViewport?.scale ?? 1) > 1.01;

/**
 * Everything between `target` and `root` that may take motion along
 * `axis`: a scroller with somewhere to go, and any element that says it
 * takes the axis itself with `data-pans` — the nowview's band, and a
 * dayview pan when it comes. One attribute, and no import either way.
 */
export function pannersUnder(target: EventTarget | null, root: HTMLElement, axis: 'x' | 'y'): HTMLElement[] {
	const found: HTMLElement[] = [];
	for (let el = target as HTMLElement | null; el && el !== root; el = el.parentElement) {
		if ((el.dataset.pans ?? '').includes(axis)) {
			found.push(el);
			continue;
		}
		const style = getComputedStyle(el);
		const overflow = axis === 'x' ? style.overflowX : style.overflowY;
		if (overflow !== 'auto' && overflow !== 'scroll') continue;
		if (axis === 'x' ? el.scrollWidth > el.clientWidth : el.scrollHeight > el.clientHeight) found.push(el);
	}
	return found;
}

/**
 * Can `el` still go the way the finger is going, from where it is? A
 * finger moving one way drags the content that way, so the scroller
 * goes the other. One pixel of slack: a fractional `scrollWidth` never
 * quite reaches its end. An element that declares the axis can, but at
 * an end it names in `data-pan-stop` — `start`, `end` or both, a day
 * strip's hour window (da-xg1vi).
 */
export function takes(el: HTMLElement, axis: 'x' | 'y', along: number): boolean {
	if ((el.dataset.pans ?? '').includes(axis)) return !(el.dataset.panStop ?? '').includes(along > 0 ? 'start' : 'end');
	const at = axis === 'x' ? el.scrollLeft : el.scrollTop;
	const box = axis === 'x' ? el.clientWidth : el.clientHeight;
	const whole = axis === 'x' ? el.scrollWidth : el.scrollHeight;
	return along > 0 ? at > 0 : at + box < whole - 1;
}

/** How far outside selected text a finger still has hold of it: iOS draws its handles there. */
const HANDLE_PX = 24;

/**
 * Is there selected text under a finger at (x, y) on `target`? A long
 * press's word is, by the time the finger drags (da_7uxf3xht). `target` is
 * asked too, as a tab behind keeps its selection where the front one draws.
 */
export function selectedAt(target: EventTarget | null, x: number, y: number): boolean {
	const selection = getSelection();
	if (!selection || selection.isCollapsed) return false;
	const range = selection.getRangeAt(0);
	return (
		range.intersectsNode(target as Node) &&
		[...range.getClientRects()].some(
			(r) => x >= r.left - HANDLE_PX && x <= r.right + HANDLE_PX && y >= r.top - HANDLE_PX && y <= r.bottom + HANDLE_PX
		)
	);
}

/**
 * A pull down begun in a pane never reaches the browser (da-q8n7f): iOS
 * Safari hands a drag nothing under the finger can scroll to the page,
 * which refreshes, `overscroll-behavior: none` on the root or not. vividn,
 * 2026-12-02: «if I get it to the end and then try dragging down again it
 * start trying to refresh the page». So a move mostly down, from a touch
 * that began inside a pane, where no scroller or panner between the finger
 * and the root can go up, is cancelled. A drag begun outside every pane is
 * left to the browser. `overscroll-behavior: contain` on the panes would
 * also stop a drag reaching a tall layout's own scroller (da-atwj6); this
 * asks the scrollers above the pane too. Pinch-zoomed, a pull down is how the
 * view pans back up, so it is the browser's until the view is at the page's
 * top (da_b90rexya).
 */
export function holdPage(): () => void {
	let from: { x: number; y: number; target: EventTarget | null } | null = null;
	const start = (event: TouchEvent) => {
		const t = event.touches[0];
		// What is under the point, which the browser scrolls: a touch's target
		// may be snapped to a handle nearby, a day strip's divider over a band.
		const target = document.elementFromPoint(t.clientX, t.clientY) ?? (event.target as Element | null);
		const inPane = event.touches.length === 1 && target?.closest('[data-pane]');
		from = inPane ? { x: t.clientX, y: t.clientY, target } : null;
	};
	const move = (event: TouchEvent) => {
		if (!from || !event.cancelable || event.defaultPrevented || event.touches.length !== 1) return;
		const dx = event.touches[0].clientX - from.x;
		const dy = event.touches[0].clientY - from.y;
		if (dy <= Math.abs(dx)) return;
		if (pinched() && visualViewport!.pageTop > 0) return;
		if (pannersUnder(from.target, document.documentElement, 'y').some((el) => takes(el, 'y', dy))) return;
		event.preventDefault();
	};
	addEventListener('touchstart', start, { capture: true, passive: true });
	addEventListener('touchmove', move, { passive: false });
	return () => {
		removeEventListener('touchstart', start, { capture: true });
		removeEventListener('touchmove', move);
	};
}
