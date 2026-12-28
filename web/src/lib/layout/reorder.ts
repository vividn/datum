// DRAGGING A ROOT TAB ALONG THE TAB BAR (da-w19ny). vividn: «Let's allow
// dragging to reorder root level tabs».
//
// A press is still a click until it moves: a mouse past `SLOP` picks the
// tab up, and a click, which switches or opens the active tab's menu, is
// what a press that never got that far stays. A FINGER is different: a
// sideways finger turns the bar's page (RootBar.svelte), so a finger picks
// the tab up by holding it still for the app's one hold (`HOLD_MS`,
// #lib/hold.ts), and one that moves first was swiping.
//
// THE TAB LIFTS as the hold is reached, and the others slide apart to leave
// the gap it would fall into (da_zakusoko, vividn, 2026-12-22: «it should pop
// out some to indicate that you can drag and reorder it … have the other
// tabs elastically jump around, leaving space for the popped out dragged tab
// to fall into»). Every tab stands at a PLACE along the bar, a fraction while
// it moves, and springs to the one it is due; the tab that is up is at the
// pointer's. How a place is drawn is the bar's (`seat`).
// Held at the first or last place, it turns the bar's page and goes along
// (da_h0gdlb52, vividn, 2026-12-24: «dragging root tabs to the edges should
// switch to the next page over if it is there so that the tabs don't get
// stuck on their tab page»), and again each `DWELL_MS` it stays there.
// Letting go moves the tab; Escape and a cancelled pointer put it back, the
// same springs taking it there. Either way the click the drag leaves behind
// is swallowed, so a drag never also switches or opens the menu.
//
// A HOLD THAT NEVER MOVES is the other gesture (da-vvcxc): a press held
// for `HOLD_MS` and let go where it was, never having left it — a
// finger's or a mouse's — is `hold`, and so is the `contextmenu` a right
// click, the menu key or Shift+F10 raises on a tab. That is how layout mode is entered. A hold
// that moves is still a drag, exactly as before; the undecided hold is the
// nowview's pattern (`nowpoint.ts`): HOLD, then a drag on a move or the
// hold's own act on the lift.

import { HOLD_MS, swallowTail } from '#lib/hold.ts';

/** How far a mouse moves before a press is a drag, and a finger before it is a swipe. */
const SLOP = 6;
/** How long a tab that is up is held at an end before the page turns. */
const DWELL_MS = 600;
/** The springs, `ω` and `ζ`: a small overshoot, settled in about 250 ms; under `prefers-reduced-motion`, none and shorter. */
const SPRING = [26, 0.6];
const PLAIN = [32, 1];
/** A spring's step, in seconds: small beside its period, however long a frame took. */
const TICK = 1 / 240;

/** A number on its way to another, and how fast. */
interface Sprung {
	at: number;
	speed: number;
}

export interface Reordering {
	/** Which of the node's descendants are the tabs. */
	tabs: string;
	/** Move the tab at `from` so that it ends at `to`, counted without the temporary tab. */
	move: (from: number, to: number) => void;
	/** Turn the page `by`, the tab at `from` going along, drawn before this returns; whether there is one that way. */
	turn: (from: number, by: number) => boolean;
	/** A drag that turned pages was given up: the first page again, the tab in its place. */
	back: () => void;
	/**
	 * A tab held and let go without moving, or asked for its context menu:
	 * whether it acted, since a context menu it did nothing with is left
	 * to the browser.
	 */
	hold?: (tab: HTMLElement) => boolean;
	/**
	 * The tab at `from`, not the temporary one, is up, `over` the bin or not, or, undefined, no longer (da_rdhya8ik):
	 * the bar draws the bin meanwhile, `bin` its element, if any, and the tab at `from` let go on it is closed. While it
	 * is over the bin the bar's other tabs and `places` are those there are without it, its own index kept (da_863v18k2).
	 */
	carry: (over?: boolean, from?: number) => void;
	bin: () => Element | null | undefined;
	close: (from: number) => void;
	/** The place each tab stands at, in their order. */
	places: number[];
	/**
	 * Which of them is the TEMPORARY tab (da_t8tn2xum), -1 for none, and how many places wide it is: it stays where it
	 * is while the others move past it, and dropped anywhere, its own place too, it is moved there.
	 */
	temp: number;
	size: number;
	/** Where the middle begins: a tab that is up reaches it on a page of fewer tabs too. */
	middle: number;
	/** The style of a tab `size` places wide at place `at`, a fraction as it moves, lifted `up` of the way (0 to 1). */
	seat: (at: number, up: number, size: number) => string;
	/** The tabs run down the strip (the side rail) rather than across it: a drag reads y, not x. */
	vertical?: boolean;
}

export function reorders(node: HTMLElement, spec: Reordering) {
	let held = spec;
	let press: { id: number; x: number; y: number; tab: HTMLElement; from: number } | null = null;
	let timer: ReturnType<typeof setTimeout> | undefined;
	let dragging = false;
	/** The press has lasted `HOLD_MS`: let go where it was, it is a hold. */
	let still = false;
	/** The pointer has been past `SLOP` since the press: brought back, it is still no hold (da-y8ccu). */
	let wandered = false;
	/** The pointer along the bar, and the index the tab would land at: `from`, until it moves. */
	let x = 0;
	let to = -1;
	/** The place it was picked up from, whatever page shows now. */
	let origin = 0;
	/** The end it is held at, -1 or 1, the wait there, and whether it has turned a page. */
	let edge = 0;
	let dwell: ReturnType<typeof setTimeout> | undefined;
	let turned = false;
	/** The tab that is up is over the bin. */
	let over = false;
	/** Where place 0 begins along the bar, and how far apart the places are. */
	let first = 0;
	let pitch = 1;
	const reduced = matchMedia('(prefers-reduced-motion: reduce)');
	/** Each tab off its place or lifted, and where it is; none once all are at rest. */
	const moving = new Map<HTMLElement, { place: Sprung; up: Sprung }>();
	let frame = 0;
	let last = 0;

	const all = () => [...node.querySelectorAll<HTMLElement>(held.tabs)];
	const along = (e: PointerEvent) => (held.vertical ? e.clientY : e.clientX);
	/**
	 * Whether a tab that is up is over the bin: the pointer is, since the tab hides what is under it, by where it is
	 * along the bar alone, since a thumb strays off the bar as it drags (da_o1priim9).
	 */
	const binned = (e: PointerEvent) => {
		const box = dragging && press?.from !== held.temp ? held.bin()?.getBoundingClientRect() : undefined;
		if (!box) return false;
		const [start, end] = held.vertical ? [box.top, box.bottom] : [box.left, box.right];
		return along(e) >= start && along(e) <= end;
	};

	/** Every tab a frame nearer the place it is due. */
	function step(now: number) {
		const [stiff, damp] = reduced.matches ? PLAIN : SPRING;
		const passed = Math.min(Math.max((now - last) / 1000, 0), 1);
		last = now;
		/** One spring `passed` on; whether it is still moving. */
		const spring = (s: Sprung, due: number) => {
			for (let left = passed; left > 0; left -= TICK) {
				s.speed += (stiff * stiff * (due - s.at) - 2 * damp * stiff * s.speed) * TICK;
				s.at += s.speed * TICK;
			}
			if (Math.abs(due - s.at) > 0.002 || Math.abs(s.speed) > 0.05) return true;
			[s.at, s.speed] = [due, 0];
			return false;
		};
		const tabs = all();
		// Not one swapped for another element under the press, as the tab in front is.
		const up = tabs.find((t) => t === press?.tab);
		const temp = tabs[held.temp];
		const homes = held.places.filter((_, i) => i !== held.temp && !(over && i === press?.from));
		const order = tabs.filter((t) => t !== temp && (!dragging || t !== up));
		if (dragging && up && up !== temp && !over) order.splice(to, 0, up);
		let busy = false;
		for (const [i, tab] of tabs.entries()) {
			const n = order.indexOf(tab);
			// The temporary tab up, the others close the middle and leave its gap where it would fall.
			const due = n < 0 ? held.places[i] : dragging && up === temp ? n + (n < to ? 0 : held.size) : homes[n];
			let m = moving.get(tab);
			if (!m) moving.set(tab, (m = { place: { at: held.places[i], speed: 0 }, up: { at: 0, speed: 0 } }));
			if (dragging && tab === up) {
				const ends = [held.places[0], Math.max(held.places[tabs.length - 1], held.middle)];
				m.place = { at: Math.min(Math.max(ends[0], origin + (x - begun()) / pitch), ends[1]), speed: 0 };
			} else busy = spring(m.place, due) || busy;
			busy = spring(m.up, tab === up && (still || dragging) ? 1 : 0) || busy;
			// Until it has settled, where `data-dragging` ends as it is let go.
			tab.toggleAttribute('data-lifted', m.up.at !== 0);
			tab.style.cssText = held.seat(m.place.at, m.up.at, tab === temp ? held.size : 1);
		}
		frame = busy ? requestAnimationFrame(step) : 0;
		if (!busy && !press) moving.clear();
	}

	/** Where the press began, along the bar. */
	const begun = () => (held.vertical ? press!.y : press!.x);

	function run() {
		if (frame) return;
		last = performance.now();
		frame = requestAnimationFrame(step);
	}

	function down(event: PointerEvent) {
		if (press || event.button !== 0) return;
		const tab = (event.target as Element).closest<HTMLElement>(held.tabs);
		if (!tab || !node.contains(tab)) return;
		x = along(event);
		press = { id: event.pointerId, x: event.clientX, y: event.clientY, tab, from: all().indexOf(tab) };
		to = rest();
		origin = held.places[press.from];
		const touch = event.pointerType === 'touch';
		timer = setTimeout(() => {
			still = true;
			if (touch) start();
			else lift();
		}, HOLD_MS);
		addEventListener('pointermove', move);
		addEventListener('pointerup', up);
		addEventListener('pointercancel', end);
		addEventListener('keydown', key, true);
	}

	/** The pressed tab's own index as `to` counts, without the temporary tab. */
	const rest = () => press!.from - (held.temp >= 0 && held.temp < press!.from ? 1 : 0);

	/** The tab pops out: it can be moved. */
	function lift() {
		if (press) press.tab.dataset.dragging = '';
		run();
	}

	function start() {
		if (!press) return;
		dragging = true;
		// Captured, so a mouse let go outside the window still says so: else
		// the next press's release would drop a drag nobody was making. On
		// the tab and not the strip, which would take the click off the tab.
		press.tab.setPointerCapture(press.id);
		// Measured from this tab, which may still be settling from the last drag.
		const box = press.tab.getBoundingClientRect();
		const [middle, length] = held.vertical ? [box.top + box.height / 2, press.tab.offsetHeight] : [box.left + box.width / 2, press.tab.offsetWidth];
		// The gap is the bar's: the tabs are cells of its grid, the strip `display: contents`.
		const size = press.from === held.temp ? held.size : 1;
		pitch = length / size + (parseFloat(getComputedStyle(node.parentElement!).rowGap) || 0);
		first = middle - ((moving.get(press.tab)?.place.at ?? held.places[press.from]) + size / 2) * pitch;
		lift();
		track();
		if (press.from !== held.temp) held.carry(false);
	}

	function move(event: PointerEvent) {
		if (!press || event.pointerId !== press.id) return;
		x = along(event);
		const far = Math.hypot(event.clientX - press.x, event.clientY - press.y) > SLOP;
		wandered ||= far;
		if (!dragging) {
			if (!far) return;
			// A finger that moves before its hold has fired is swiping.
			if (event.pointerType === 'touch') return end();
			start();
		}
		if (over !== binned(event)) {
			over = !over;
			held.carry(over, press.from);
			// Lost if the bar's tabs were put in around it.
			press.tab.setPointerCapture(press.id);
		}
		track();
	}

	/** Where the tab would land: past the middle of each other tab's own place, wherever that tab has slid. */
	function track() {
		if (!press) return;
		if (over) {
			clearTimeout(dwell);
			edge = 0;
			return run();
		}
		const { from } = press;
		to = held.places.filter((p, i) => i !== from && i !== held.temp && first + (p + 0.5) * pitch < x).length;
		const at = (x - first) / pitch;
		// Not until it has moved: a tab held still at an end is a hold.
		const end = !wandered ? 0 : at < 1 ? -1 : at >= held.places[held.places.length - 1] ? 1 : 0;
		if (end !== edge) {
			clearTimeout(dwell);
			edge = end;
			if (end) dwell = setTimeout(turn, DWELL_MS);
		}
		run();
	}

	/** Held at an end for `DWELL_MS`: the page turned, if there is one, and the wait begun again. */
	function turn() {
		if (!press || !held.turn(press.from, edge)) return;
		turned = true;
		press.from = all().indexOf(press.tab);
		// Lost if the page's tabs were put in around it.
		press.tab.setPointerCapture(press.id);
		edge = 0;
		track();
	}

	function up(event: PointerEvent) {
		if (!press || event.pointerId !== press.id) return;
		const moved = dragging && (turned || to !== rest() || (press.from === held.temp && wandered)) ? [press.from, to] : null;
		const stayed = still && !wandered && Math.hypot(event.clientX - press.x, event.clientY - press.y) <= SLOP;
		const [tab, dragged, from, bin] = [press.tab, dragging, press.from, over];
		// Let go on the page shown, which `end` would turn back.
		if (moved) turned = false;
		end();
		if (bin) held.close(from);
		else if (moved) held.move(moved[0], moved[1]);
		// A drag's click is swallowed by `end`; a mouse's hold's only where it acted: a slow click on another tab
		// still switches to it, as a loaded runner's click once was (da_ap2uxdt4).
		else if (stayed && held.hold?.(tab) && !dragged) swallowTail();
	}

	function key(event: KeyboardEvent) {
		if (!dragging || event.key !== 'Escape') return;
		event.preventDefault();
		event.stopPropagation();
		end();
	}

	/** The tab let go, for the springs to settle; a drag's click swallowed. */
	function end() {
		clearTimeout(timer);
		clearTimeout(dwell);
		edge = 0;
		over = false;
		if (turned) held.back();
		turned = false;
		if (dragging) {
			swallowTail();
			held.carry();
		}
		if (moving.size || dragging || still) run();
		if (press) delete press.tab.dataset.dragging;
		press = null;
		dragging = false;
		still = false;
		wandered = false;
		removeEventListener('pointermove', move);
		removeEventListener('pointerup', up);
		removeEventListener('pointercancel', end);
		removeEventListener('keydown', key, true);
	}

	/** A tab that is up is the finger's, not the browser's to scroll or to open a menu over. */
	function refuse(event: Event) {
		if (dragging || (press && event.type === 'contextmenu')) event.preventDefault();
	}

	/**
	 * A right click, the menu key, Shift+F10: a hold asked for at once. Not
	 * during a press, whose `contextmenu` is a finger's long press catching
	 * up — that one is `up`'s to decide, by whether the finger moved.
	 */
	function menu(event: MouseEvent) {
		const tab = (event.target as Element).closest<HTMLElement>(held.tabs);
		if (press || !held.hold || !tab || !node.contains(tab)) return refuse(event);
		if (held.hold(tab)) event.preventDefault();
	}

	node.addEventListener('pointerdown', down);
	node.addEventListener('touchmove', refuse, { passive: false });
	node.addEventListener('contextmenu', menu);

	return {
		update: (next: Reordering) => void (held = next),
		destroy() {
			end();
			cancelAnimationFrame(frame);
			node.removeEventListener('pointerdown', down);
			node.removeEventListener('touchmove', refuse);
			node.removeEventListener('contextmenu', menu);
		}
	};
}
