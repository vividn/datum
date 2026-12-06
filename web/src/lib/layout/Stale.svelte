<!--
	A widget's output from the last visit, laid over it until the fresh one
	lands (da-bhudz).

	vividn, 2026-10-07: «ideally there would be no loading spinner at all. Just
	get the most recent data painted immediately somehow.» So every widget's
	drawn content is kept when the page is hidden or left — the database's
	last left, by widget id — and drawn over the widget, at full brightness, with the tree:
	nothing dims while it waits (da-bqcdi). The widget
	itself mounts once the bar can take a command (`live`, Layout.svelte);
	from then, the first change to its content after the CLI has answered
	anything takes the copy away, and so does the CLI's queue running dry:
	a widget whose fresh answer draws exactly what it drew before has
	nothing to change. A queue ALREADY dry two frames after the widget went
	live is the same news (da-qhu1g): a CLI widget asks the CLI nothing, and on a
	tab opened through `/repl` the tree mounts after the boot's commands have
	answered, so nothing was coming to run dry — unless the tab led the sync,
	whose own read took the copy down by accident, which is why it stayed
	only beside another tab. Two frames, because a widget that measures its
	box before it asks (the tail, the strip) asks in the first.

	The copy is in a CLOSED shadow root, adopting the page's own rules:
	nothing that queries the document — the app, or a test's locator — can find a stale row and take it for a live one, and the
	copy's ids cannot collide with the live widget's. Not `inert` (da-xlbte;
	vividn, 2026-11-30: «You shouldn't have to wait for anything to use the
	app»): the reader scrolls it as they would the widget, and the widget
	lands where they scrolled it. And presses it (da-bwbkv): every press on
	the copy that does not travel is kept, a tap, a hold, a right click (a
	drag is the reader working the copy, da-d0gwy), and once the widget has
	drawn its answer is pressed on it, in order and at its own pace, logging
	at the instant it was made — on
	the entry or command it fell on, the instant it fell on in a picture of
	time, or else the same element. Nothing is drawn as done before the
	widget does it, and a press that cannot be aimed at what was pressed
	presses nothing (vremya on #2245): an entry the widget no longer lists,
	an instant no window holds, or an element by path that is not the same
	(its tags, and the words of it and of each level that is one of several, a list's row). Past 10 s of a busy queue the presses go
	ahead anyway: by then each is aimed at what was pressed or dropped.
-->
<script module lang="ts">
	import { get } from 'svelte/store';
	import { currentDb } from '#lib/database.ts';
	import { dry } from '#lib/db.ts';
	import { first, idle } from '#lib/waiting.ts';
	import { STALE } from './draft.js';

	/**
	 * The most the copies may take of `localStorage`, in characters, the largest
	 * going first: one database's at a time, under one key, so this is the
	 * whole of the cache — and `draft.ts` drops it when the reader's own
	 * layout state cannot be written (vremya on #485).
	 */
	const CAP = 1_500_000;

	/** The copies as last read, and the database they are of: `?db=` may change without a reload. */
	let kept: { db: string; copies: Record<string, string> } | null = null;

	function load(): Record<string, string> {
		const db = currentDb();
		if (kept?.db !== db) {
			let copies: Record<string, string> = {};
			try {
				const stored = JSON.parse(localStorage.getItem(STALE) ?? 'null');
				if (stored?.db === db) copies = stored.copies ?? {};
			} catch {
				// Refused or unreadable: nothing from the last visit.
			}
			kept = { db, copies };
		}
		return kept.copies;
	}

	/** Every widget's content as drawn now, for the next load: a copy still showing keeps its own. */
	function keep(): void {
		if (!get(first)) return;
		const next: Record<string, string> = {};
		for (const body of document.querySelectorAll<HTMLElement>('[data-kept]')) {
			const id = body.dataset.kept as string;
			const html = body.querySelector(':scope > [data-stale]') ? load()[id] : drawn(body);
			if (html) next[id] = html;
		}
		let size = Object.values(next).reduce((sum, html) => sum + html.length, 0);
		for (const [id, html] of Object.entries(next).sort(([, a], [, b]) => b.length - a.length)) {
			if (size <= CAP) break;
			delete next[id];
			size -= html.length;
		}
		kept = { db: currentDb(), copies: next };
		try {
			localStorage.setItem(STALE, JSON.stringify(kept));
		} catch {
			// Refused or full: the next load draws each widget when it answers.
		}
	}

	/**
	 * `body`'s content, less a command's that printed a secret (`data-secret`,
	 * da-odkpz), each element scrolled saying where (`data-scrolled`), which
	 * markup alone does not: the copy opens scrolled as the widget was, the
	 * tail at its newest rows and not its oldest (da-hbq03).
	 *
	 * Copied into a document of no window, where an image loads nothing: a clone
	 * here started each `<img>` again, and one cloned as the page went (`pagehide`)
	 * Chromium checks against the CSP's `connect-src`, refusing a kept image's
	 * `data:` (da-j9iix).
	 */
	function drawn(body: HTMLElement): string {
		const copy = document.implementation.createHTMLDocument('').importNode(body, true);
		const [all, mirror] = [body, copy].map((el) => el.querySelectorAll('*'));
		all.forEach((el, i) => (el.scrollTop || el.scrollLeft) && mirror[i].setAttribute('data-scrolled', `${el.scrollLeft} ${el.scrollTop}`));
		for (const secret of copy.querySelectorAll('[data-secret]')) secret.remove();
		return copy.innerHTML;
	}

	/**
	 * Where the reader left a copy, by its widget's body (da-hbq03): the row at
	 * the top of a list scrolled, `y` px under the top of what scrolls it, and
	 * the instant at the start of a picture of time panned. A widget that says
	 * it keeps its place (`data-keeps-place`) reads it as it first draws.
	 */
	type Left = { row?: { hid: string; y: number }; at?: number };
	const left = new WeakMap<Element, Left>();

	/** Where the reader left the copy over the widget `el` is in, taken once. */
	export function carried(el: Element): Left | undefined {
		const body = el.closest('[data-kept]');
		const was = body ? left.get(body) : undefined;
		if (body) left.delete(body);
		return was;
	}
	/** The page's own rules, for a shadow root to adopt: read again only when a sheet is added. */
	let sheets: { count: number; adopted: CSSStyleSheet[] } | null = null;

	function styles(): CSSStyleSheet[] {
		const count = document.styleSheets.length;
		if (sheets?.count !== count) {
			const own = new CSSStyleSheet();
			own.replaceSync('.stale-copy { display: flex; flex-direction: column; flex: 1; min-height: 0; }');
			const adopted = [...document.styleSheets].flatMap((sheet) => {
				try {
					const copy = new CSSStyleSheet();
					copy.replaceSync([...sheet.cssRules].map((rule) => rule.cssText).join('\n'));
					return [copy];
				} catch {
					return []; // Another origin's (a font's): its faces reach the shadow tree anyway.
				}
			});
			sheets = { count, adopted: [...adopted, own] };
		}
		return sheets.adopted;
	}

	if (typeof document !== 'undefined') {
		addEventListener('pagehide', keep);
		document.addEventListener('visibilitychange', () => document.hidden && keep());
	}
</script>

<script lang="ts">
	import { onMount, tick } from 'svelte';
	import { instantOn, msPerPx, timeAt, timeAxis } from '#lib/hover.ts';
	import { replayed } from './engine.js';
	import { SLOP_PX } from '#lib/nowpoint.ts';
	import { speedOver, tracked, type Sample } from '#lib/grip.ts';

	interface Props {
		/** The widget's id, which is what its copy is kept under. */
		id: string;
		/** Whether the widget is mounted: a change to its content counts from then on. */
		live?: boolean;
	}

	let { id, live = false }: Props = $props();
	let watch: (() => void) | undefined = $state();
	$effect.pre(() => {
		if (live && watch) void tick().then(watch);
	});

	let host = $state<HTMLElement>();
	let gone = $state(false);

	/**
	 * Where a press on the copy is aimed in the widget (da-bwbkv): the entry
	 * (`data-hid`) or the command (`data-ran`) it fell on where it fell on one,
	 * else the instant under it on a picture of time, else the same element;
	 * `fx`, `fy`, where in it. `same` is what the element is by path: each
	 * level's tag, and from the element up to the first one repeated among its
	 * siblings (a list's row) what each says (`said`).
	 */
	type Aim = {
		path: number[];
		same: string[];
		fx: number;
		fy: number;
		key?: { selector: string; path: number[] };
		time?: { at: number; svg: number[]; cross: number };
	};
	/**
	 * One event of a press, `held` when a pointer was already down, `at` the
	 * instant it was made; `pointer` when it was a PointerEvent, as a click is
	 * in Chromium, so a handler reading its `pointerType` reads the same.
	 * `gesture` counts the presses: each first pointer down begins one, and
	 * every event until the next is part of it.
	 */
	type Press = { type: string; pointer: boolean; init: PointerEventInit; t: number; held: boolean; at: number; aim: Aim; gesture: number };
	/**
	 * The events kept: a pointer's, which are aimed at a point and so can be
	 * aimed again at what lay under it, and only a press's that stayed where
	 * it went down (da-d0gwy): a drag is dropped whole, as it travels past
	 * `SLOP_PX`, since its pan, swipe or range is about what was drawn then,
	 * and half of one replayed leaves the widget's gesture open. Not the
	 * wheel: a scroll is carried as where it ended (`carry`), not replayed.
	 * Not the keyboard: a key goes to the focus, and nothing focused in the
	 * copy is the widget's to give it to; the bar, where a key is typed, runs
	 * from the first paint (#2232).
	 */
	const PRESSES = ['pointerdown', 'pointermove', 'pointerup', 'pointercancel', 'mousedown', 'mouseup', 'click', 'dblclick', 'contextmenu'];
	/** The most a quiet stretch between two presses is replayed as: longer than a double tap, so two taps stay two. */
	const BETWEEN_MS = 500;
	/** The most a gap inside a gesture, a pointer down, is replayed as: past `HOLD_MS` (#lib/hold.ts), so a long press still reads as one, and no hold through a slow boot is slept through whole. */
	const HELD_MS = 1500;

	const frame = () => new Promise((go) => requestAnimationFrame(go));
	const sleep = (ms: number) => new Promise((go) => setTimeout(go, ms));
	const outermost = (el: Element) => {
		let svg = el.closest('svg');
		while (svg?.ownerSVGElement) svg = svg.ownerSVGElement;
		return svg;
	};
	/** Where `x`, `y` falls in `el`, as fractions of its box. */
	const within = (el: Element, x: number, y: number) => {
		const r = el.getBoundingClientRect();
		return { fx: r.width ? (x - r.x) / r.width : 0.5, fy: r.height ? (y - r.y) / r.height : 0.5 };
	};
	/** What an element says it is: its label, title, `data-*` and text. */
	const said = (el: Element) =>
		[el.getAttribute('aria-label'), el.getAttribute('title'), ...[...el.attributes].filter((a) => a.name.startsWith('data-')).map((a) => `${a.name}=${a.value}`).sort(), el.textContent?.replace(/\s+/g, ' ').trim()].join('\u0000');
	const point = (el: Element, fx: number, fy: number) => {
		const r = el.getBoundingClientRect();
		return { el, x: r.x + fx * r.width, y: r.y + fy * r.height };
	};
	/** A replayed press's pointer is long gone: capturing it, or letting it go, throws, and must not stop the handler. */
	function uncaptured(dispatch: () => void): void {
		const { setPointerCapture: set, releasePointerCapture: release } = Element.prototype;
		const quiet = (f: (id: number) => void) =>
			function (this: Element, id: number) {
				try {
					f.call(this, id);
				} catch {
					// No such pointer any more.
				}
			};
		Object.assign(Element.prototype, { setPointerCapture: quiet(set), releasePointerCapture: quiet(release) });
		try {
			dispatch();
		} finally {
			Object.assign(Element.prototype, { setPointerCapture: set, releasePointerCapture: release });
		}
	}

	onMount(() => {
		const body = host!.parentElement as HTMLElement;
		body.dataset.kept = id;
		const forget = () => delete body.dataset.kept;
		const html = load()[id];
		if (!html) {
			gone = true;
			return forget;
		}
		const root = host!.attachShadow({ mode: 'closed' });
		root.adoptedStyleSheets = styles();
		const copy = Object.assign(document.createElement('div'), { className: 'stale-copy', innerHTML: html });
		root.append(copy);
		/** Where `el` is under `from`, as child indices. */
		const pathOf = (el: Element, from: Element = copy) => {
			const path: number[] = [];
			for (let at = el; at !== from; at = at.parentElement!) path.unshift([...at.parentElement!.children].indexOf(at));
			return path;
		};
		/** The element at `path` under `from`, or, with none, the widget's own at the copy's `path`. */
		const atPath = (path: number[], from?: Element): Element | undefined => {
			const [first, ...rest] = from ? [0, ...path] : path;
			const start = from ? [from] : [...body.children].filter((c) => c !== host);
			return path.length || from ? rest.reduce<Element | undefined>((at, i) => at?.children[i], start[first]) : body;
		};

		/** Each element from under `top` down to `el`. */
		const levelsOf = (el: Element, top: Element) => {
			const levels: Element[] = [];
			for (let at = el; at !== top; at = at.parentElement!) levels.unshift(at);
			return levels;
		};
		/**
		 * Each level's tag, and what it says for the element itself and every
		 * level that is one of several of its tag (a list's row, a chip among
		 * chips), so a list whose rows moved presses no neighbour's control.
		 */
		const sameOf = (el: Element) =>
			levelsOf(el, copy).map((at, i, levels) =>
				i === levels.length - 1 || [...at.parentElement!.children].some((c) => c !== at && c.tagName === at.tagName) ? `${at.tagName}\u0000${said(at)}` : at.tagName
			);
		/** Whether `el`, in the widget, is what `same` says the copy's was, level by level. */
		const isSame = (el: Element, same: string[]) => {
			const levels = levelsOf(el, body);
			return levels.length === same.length && levels.every((at, i) => same[i] === (same[i].includes('\u0000') ? `${at.tagName}\u0000${said(at)}` : at.tagName));
		};

		// Scrolled where the widget was, which is no scroll of the reader's.
		const put = new Map<Element, string>();
		const at = (el: Element) => `${el.scrollLeft} ${el.scrollTop}`;
		for (const el of copy.querySelectorAll<HTMLElement>('[data-scrolled]')) {
			const [x, y] = el.dataset.scrolled!.split(' ').map(Number);
			el.scrollTo(x, y);
			// Not the widget's markup: a press is aimed by what an element says (`said`).
			el.removeAttribute('data-scrolled');
			put.set(el, at(el));
		}
		// What the reader scrolled in the copy, put on the same element of the
		// widget as it takes over: by its top row, in a list that keeps its place.
		const scrolled = new Set<Element>();
		root.addEventListener(
			'scroll',
			(e) => {
				const el = e.target as Element;
				if (put.get(el) === at(el)) return;
				scrolled.add(el);
				const top = el.getBoundingClientRect().top;
				const row = [...el.querySelectorAll('[data-keeps-place] tr[data-hid]')].find((tr) => tr.getBoundingClientRect().bottom > top);
				if (row) left.set(body, { row: { hid: row.getAttribute('data-hid')!, y: row.getBoundingClientRect().top - top } });
			},
			true
		);
		const carry = () => {
			for (const el of scrolled) if (!el.querySelector('[data-keeps-place]')) atPath(pathOf(el))?.scrollTo(el.scrollLeft, el.scrollTop);
		};

		// A drag along a picture of time that keeps its place (the now view's)
		// slides it as the widget's pan would, and a flick coasts: over what the
		// copy drew, never past either end of it nor, where it showed now, past
		// now; past them it resists and springs back. The widget opens where it
		// was let go (da-hbq03).
		let coast = 0;
		root.addEventListener(
			'pointerdown',
			(e) => {
				const down = e as PointerEvent;
				const band = (down.target as Element).closest<HTMLElement>('[data-slides][data-keeps-place]');
				const svg = band?.querySelector<SVGSVGElement>('svg:has([data-lo])');
				const boxes = [...(band?.querySelectorAll<HTMLElement>('.slide') ?? [])];
				const days = [...(svg?.querySelectorAll<SVGElement>('[data-lo]') ?? [])];
				const axes = days.flatMap((d) => timeAxis(svg!, Date.parse(d.dataset.from!)) ?? []);
				if (!band || !down.isPrimary || down.button || !axes.length) return;
				cancelAnimationFrame(coast);
				const y = axes[0].y;
				const along = (e: MouseEvent) => (y ? e.clientY : e.clientX);
				// The window is the picture's box, which the band pads.
				const box = (svg!.closest('.picture') ?? band).getBoundingClientRect();
				const [start, end] = y ? [box.top, box.bottom] : [box.left, box.right];
				const from = parseFloat(boxes[0]?.style.translate.split(' ')[y ? 1 : 0]) || 0;
				// The instant at the window's start, the flowing data's slide added, as the widget reads it.
				const a = axes.find((a) => a.lo <= start && start <= a.hi) ?? axes[0];
				const { from: f, to: t, lo: l, hi: h } = days[0].dataset;
				const flowed = Number(/translate[XY]\((-?[\d.e+-]+)px\)/.exec(svg!.querySelector<SVGElement>('.flow')?.style.transform ?? '')?.[1] ?? 0);
				const startAt = instantOn(a, start) - (flowed * (Date.parse(t!) - Date.parse(f!))) / (Number(h) - Number(l));
				const now = svg!.querySelector('[data-now]')?.getBoundingClientRect();
				const showsNow = !!now && (y ? now.top : now.left) >= start && (y ? now.top : now.left) <= end;
				const hi = from + start - Math.min(...axes.map((a) => a.lo));
				const lo = Math.max(from + end - Math.max(...axes.map((a) => a.hi)), showsNow ? from : -Infinity);
				const resist = (over: number) => over / (1 + over / 48);
				let [o, track] = [from, [] as Sample[]];
				const slide = (to: number) => {
					o = to;
					for (const b of boxes) b.style.translate = y ? `0 ${o}px` : `${o}px 0`;
					left.set(body, { at: startAt - (o - from) * msPerPx(a) });
				};
				const moved = (e: PointerEvent) => {
					if (e.pointerId !== down.pointerId) return;
					const raw = from + along(e) - along(down);
					track = tracked(track, raw, e.timeStamp);
					if (Math.abs(raw - from) > SLOP_PX || o !== from) slide(raw > hi ? hi + resist(raw - hi) : raw < lo ? lo - resist(lo - raw) : raw);
				};
				// A finger's pan, once begun, is the copy's and not the browser's, as the widget's is.
				const mine = (t: Event) => o !== from && t.preventDefault();
				const lifted = (e: PointerEvent) => {
					if (e.pointerId !== down.pointerId) return;
					removeEventListener('pointermove', moved);
					removeEventListener('pointerup', lifted);
					removeEventListener('pointercancel', lifted);
					root.removeEventListener('touchmove', mine, true);
					if (o === from) return;
					// Coasting as the widget's does (`glide`): slowing by e every 325 ms, and past an end braked and eased back to it.
					let [v, then] = [e.type === 'pointerup' ? speedOver(track, from + along(e) - along(down), e.timeStamp) : 0, performance.now()];
					const frame = (t: number) => {
						const dt = Math.min(t - then, 64);
						then = t;
						const limit = o > hi ? hi : o < lo ? lo : null;
						v *= Math.exp(-dt / (limit === null ? 325 : 40));
						slide(limit === null ? o + v * dt : limit + (o - limit) * Math.exp(-dt / 80) + v * dt);
						if (Math.abs(v) >= 0.02 || o > hi + 0.5 || o < lo - 0.5) coast = requestAnimationFrame(frame);
					};
					coast = requestAnimationFrame(frame);
				};
				// On the window, which hears the moves and the lift wherever the pointer goes.
				addEventListener('pointermove', moved);
				addEventListener('pointerup', lifted);
				addEventListener('pointercancel', lifted);
				root.addEventListener('touchmove', mine, { capture: true, passive: false });
			},
			true
		);

		// A drag on the copy is what the widget's own would be: the pan of the
		// element it fell in where that pans (`data-pans`), never a frame's tab
		// swipe, which reads the host and not what is under it (da-d0gwy).
		root.addEventListener(
			'touchstart',
			(e) => {
				const pans = (e.target as Element).closest<HTMLElement>('[data-pans]');
				Object.assign(host!.dataset, { pans: pans?.dataset.pans ?? '', panStop: pans?.dataset.panStop ?? '' });
			},
			true
		);

		// What the reader pressed on the copy, kept to press on the widget once it runs (da-bwbkv).
		const presses: Press[] = [];
		/** Each pointer down, and where it went down. */
		const downs = new Map<number, { x: number; y: number }>();
		let gesture = 0;
		let dragged = -1;
		function aim(el: Element, x: number, y: number): Aim {
			const keyed = el.closest('[data-hid], [data-ran]');
			const name = keyed?.hasAttribute('data-hid') ? 'data-hid' : 'data-ran';
			const svg = outermost(el);
			const at = svg && timeAt(el, x, y);
			const axis = svg && timeAxis(svg);
			const box = svg?.getBoundingClientRect();
			return {
				path: pathOf(el),
				same: sameOf(el),
				...within(el, x, y),
				key: keyed ? { selector: `${keyed.localName}[${name}="${CSS.escape(keyed.getAttribute(name)!)}"]`, path: pathOf(el, keyed) } : undefined,
				time: at && axis && box ? { at: +at, svg: pathOf(svg), cross: axis.y ? (x - box.x) / box.width : (y - box.y) / box.height } : undefined
			};
		}
		function hold(e: Event): void {
			if (!(e instanceof MouseEvent) || !(e.target instanceof Element)) return;
			const pointer = e instanceof PointerEvent ? e : null;
			if (e.type === 'pointermove' && !downs.has(pointer!.pointerId)) return;
			const held = downs.size > 0;
			if (e.type === 'pointerdown') {
				if (!held) gesture++;
				downs.set(pointer!.pointerId, { x: e.clientX, y: e.clientY });
			}
			const from = pointer && downs.get(pointer.pointerId);
			if (e.type === 'pointerup' || e.type === 'pointercancel') downs.delete(pointer!.pointerId);
			if (dragged === gesture) return;
			if (from && Math.hypot(e.clientX - from.x, e.clientY - from.y) > SLOP_PX) {
				dragged = gesture;
				for (let i = presses.length; i--; ) if (presses[i].gesture === gesture) presses.splice(i, 1);
				return;
			}
			const { button, buttons, detail, shiftKey, ctrlKey, altKey, metaKey } = e;
			const init: PointerEventInit = { button, buttons, detail, shiftKey, ctrlKey, altKey, metaKey };
			if (pointer) Object.assign(init, { pointerId: pointer.pointerId, pointerType: pointer.pointerType, isPrimary: pointer.isPrimary, width: pointer.width, height: pointer.height, pressure: pointer.pressure });
			// `window.event` is hidden in a shadow tree, so the instant is the event's own stamp, as `gestureAt` reads it.
			const at = Math.round(Date.now() - Math.max(0, performance.now() - e.timeStamp));
			presses.push({ type: e.type, pointer: !!pointer, init, t: e.timeStamp, held, at, aim: aim(e.target, e.clientX, e.clientY), gesture });
		}
		for (const type of PRESSES) root.addEventListener(type, hold, true);

		/**
		 * Where a press lands in the widget now; none when the entry or command
		 * it fell on is not there, the instant is outside every window, or the
		 * element by path is not the one pressed: nothing else is pressed for it.
		 */
		function aimed(a: Aim): { el: Element; x: number; y: number } | null {
			if (a.key) {
				const keyed = body.querySelector(a.key.selector);
				return keyed && point(atPath(a.key.path, keyed) ?? keyed, a.fx, a.fy);
			}
			if (a.time) {
				const { at, cross } = a.time;
				const svgs = [atPath(a.time.svg), ...body.querySelectorAll('svg')].filter((s): s is SVGSVGElement => s instanceof SVGSVGElement);
				// Only a picture whose window holds the instant, and only a mark of a picture of that time: else nothing.
				const holds = (svg: SVGSVGElement | null) => {
					const axis = svg && timeAxis(svg, at);
					return axis && axis.from <= at && at <= axis.to ? axis : null;
				};
				const svg = svgs.find(holds);
				const axis = svg && holds(svg);
				if (!svg || !axis) return null;
				const along = axis.lo + ((at - axis.from) / (axis.to - axis.from)) * (axis.hi - axis.lo);
				const box = svg.getBoundingClientRect();
				const [x, y] = axis.y ? [box.x + cross * box.width, along] : [along, box.y + cross * box.height];
				const hit = document.elementFromPoint(x, y);
				return hit && body.contains(hit) && holds(outermost(hit)) ? { el: hit, x, y } : null;
			}
			const el = atPath(a.path);
			return el && isSame(el, a.same) ? point(el, a.fx, a.fy) : null;
		}
		/**
		 * The presses, in order and at their own pace, once the widget has drawn
		 * its answer. A press on the live widget meanwhile lands first, before
		 * those kept: nothing the reader pressed is swallowed (da-bwbkv), so the
		 * kept ones are not dropped for it, and their order is kept among
		 * themselves, not across the two.
		 *
		 * A gesture is aimed once, at its first press, and every event of it
		 * goes there, so no pointer down is pressed without its lift (da-d0gwy):
		 * the widget would hold that pointer down for good, and read the
		 * reader's next as a second finger. One still down as the copy goes is
		 * not pressed at all.
		 */
		async function replay(): Promise<void> {
			const open = downs.size ? gesture : -1;
			const kept = presses.splice(0).filter((press) => press.gesture !== open);
			if (!kept.length) return;
			const until = performance.now() + 10_000;
			for (let still = 0; still < 3 && performance.now() < until; still = dry() ? still + 1 : 0) await frame();
			let last: Press | undefined;
			let target: ReturnType<typeof aimed> = null;
			for (const press of kept) {
				if (last) await sleep(Math.min(press.t - last.t, press.held ? HELD_MS : BETWEEN_MS));
				if (press.gesture !== last?.gesture) target = body.isConnected ? aimed(press.aim) : null;
				last = press;
				if (!target) continue;
				const Kind = press.pointer ? PointerEvent : MouseEvent;
				// A constructed event's coordinates are cut to whole pixels: the nearest, not the one below.
				const [clientX, clientY] = [Math.round(target.x), Math.round(target.y)];
				const event = new Kind(press.type, { ...press.init, clientX, clientY, bubbles: true, cancelable: true, composed: true, view: window });
				replayed(event, press.at);
				const { el } = target;
				uncaptured(() => el.dispatchEvent(event));
			}
		}

		const observer = new MutationObserver(() => get(first) && done());
		let unsubscribe: (() => void) | undefined;
		watch = () => {
			if (unsubscribe) return;
			observer.observe(body, { subtree: true, childList: true, characterData: true });
			const drained = get(idle);
			unsubscribe = idle.subscribe((n) => n !== drained && done());
			requestAnimationFrame(() => requestAnimationFrame(() => dry() && done()));
		};
		function done() {
			cancelAnimationFrame(coast);
			if (!gone) {
				carry();
				void replay();
			}
			gone = true;
			observer.disconnect();
			unsubscribe?.();
		}
		return () => {
			done();
			forget();
		};
	});
</script>

{#if !gone}
	<div bind:this={host} class="stale" data-stale title="from your last visit"></div>
{/if}

<style>
	.stale {
		position: absolute;
		inset: 0;
		z-index: 1;
		display: flex;
		flex-direction: column;
		background: var(--ground);
		overflow: hidden;
	}
</style>
