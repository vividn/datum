<!--
	Collect's now strip (da-uuzu6): the last half second of today's data layer,
	now at the right edge, sliding with the clock as the nowview's picture
	does, its marks laid as the nowview lays them (`laid`, #lib/nowStrip.ts).
	A state that began within the strip's half second sweeps in from the
	right, and a dot crosses the strip in half a second. `pending` is what a
	tap added before the database answered, drawn in its field's lane of the
	layer, so at its place in the stacking as the layer's own mark is
	(vividn, 2026-11-05: «please keep z ordering during this animation»), and
	over the layer where the layer has no lane of it.

	The marks are laid in px from `origin`, so their numbers stay small, and
	one transform on `.strip-slide` slides them (not `.flow` or `.slide`, the nowview's own): on each frame while an edge is in
	the strip or any part of a dot is (vividn, 2026-11-05: «they should go
	completely off the left side and then be destroyed»), and otherwise not
	until one comes or `origin` is laid again. The stripes do not slide: each
	pattern's copy is moved back as far as the marks move on, so a field's
	stripes stand still on screen while another's state sweeps in (da-5yemo).
	A dot of the layer wholly past
	the left edge is removed. At a selected instant `at` (da-0qdsp) the strip's
	span about it is drawn, still, the instant at the center, the strip `span`
	ms long, which collect zooms out to frame a span selected (da-xqae2).

	The nowview draws it too, in its now section (da-d6vzq): `vertical` where
	time runs down the page, now at the strip's foot, and `prefix` naming its
	copies of the stripes apart from collect's.

	While collect's preview is at now, now stands at the strip's middle
	(`centred`, da-gifvw), so an entry logged appears where its hint stood and
	sweeps on from there. `hint` draws that hint, as the nowview's picture
	draws it (`drawPreview`, #lib/hover.ts): a moment at the middle, a switch
	across the whole strip, a length up to the middle. At a selected instant
	it draws a switch's alone, from the instant at the middle across the far
	half (da_fnkm11vl, vividn, 2026-12-22: «the now section of collect shows the
	exact moment of something happening, in which case it would only be the right half»).
-->
<script lang="ts" module>
	/** Each end's clip, by an id no other strip's takes. */
	let ends = 0;
</script>

<script lang="ts">
	import { untrack } from 'svelte';
	import { LAYER_HEIGHT } from './panes.js';
	import { STRIP_MS, centred, laid, type Mark } from './nowStrip.js';
	import { HINT_OPACITY, preview } from './preview.js';

	let {
		doc,
		pending = [],
		at = null,
		span = STRIP_MS,
		width,
		height,
		mirrored = false,
		vertical = false,
		prefix = 'collect-',
		hint = false
	}: {
		doc: Document | null | undefined;
		pending?: Mark[];
		at?: number | null;
		span?: number;
		width: number;
		height: number;
		mirrored?: boolean;
		vertical?: boolean;
		prefix?: string;
		hint?: boolean;
	} = $props();

	/** How far either side of `origin` a block is laid, and how often `origin` is laid again. */
	const SPAN = 600_000;
	const REBASE = 60_000;
	/** Past anything a lane draws, either way: an end's clip keeps all before its instant. */
	const FAR = 1e6;

	let live = $state(Date.now());
	const origin = $derived(at ?? live);
	let svg = $state<SVGSVGElement>();
	let flow = $state<SVGGElement>();
	let layer = $state<SVGGElement>();
	/** The strip's length along time, and across it. */
	const [along, wide] = $derived(vertical ? [height, width] : [width, height]);
	const k = $derived(along / span);
	const y = $derived(wide / LAYER_HEIGHT);
	/** How far either side of `origin` is laid: past the strip's half, however far it is zoomed out. */
	const reach = $derived(Math.max(SPAN, span));
	const drawn = $derived(laid(doc, origin, k, y, reach, vertical, prefix));
	/** `v` along time and `u` across, as x and y. */
	const xy = (v: number, u: number) => (vertical ? [u, v] : [v, u]);
	/** Each tap's mark as drawn: clamped to `reach` about `origin`, in px from it. */
	const taps = $derived(
		pending.map((m) => {
			const [from, to] = [Math.max(m.from, origin - reach), Math.min(m.to, origin + reach)];
			return { ...m, from, to, x: (from - origin) * k, w: (to - from) * k };
		})
	);

	/** The hint at now, or a switch's at the selected instant, along time and across, in px. */
	const hinted = $derived.by(() => {
		const p = hint ? $preview : null;
		const change = !p?.point && !p?.dur;
		// A preview of the other, now or a selected time, is one not asked again yet.
		if (!p || p.now !== (at === null) || (at !== null && !change)) return null;
		const mid = along / 2;
		const [v0, v1] = change ? [p.now ? 0 : mid, along] : [p.point ? mid : Math.max(0, mid - p.dur! * 1000 * k), mid];
		return { p, v0, v1, u0: p.y * wide, u1: (p.y + p.h) * wide };
	});

	/** `v` along time, as a translation. */
	const to = (v: number) => (vertical ? `translate(0 ${v})` : `translate(${v} 0)`);
	/** The strip's copies of the stripes, a tap's own, and how far `.strip-slide` has moved its marks. */
	let stripes: SVGDefsElement | undefined;
	let tapStripes = $state<SVGDefsElement>();
	let slid = 0;
	/** The marks moved `v` along time, and every stripe moved back as far, so it stands where the layer drew it. */
	function slideTo(v: number) {
		slid = v;
		flow?.setAttribute('transform', to(v));
		for (const p of [...(stripes?.children ?? []), ...(tapStripes?.children ?? [])]) p.setAttribute('patternTransform', `${to(-v)} ${(p as SVGElement).dataset.drawn}`);
	}

	const NS = 'http://www.w3.org/2000/svg';
	const put = <E extends Element>(el: E, attrs: Record<string, string | number | undefined>) => (Object.entries(attrs).forEach(([name, v]) => v !== undefined && el.setAttribute(name, String(v))), el);
	/**
	 * A tap's mark: a dot, or a block. A dot of a field with a glyph is drawn as datum draws it (`push_dot`): its disc
	 * unpainted and the glyph over it, centered, at 1.6 times its radius, so the mark that replaces it looks the same (da-of2g9).
	 */
	function tapMark(m: (typeof taps)[number]): SVGElement {
		const el = document.createElementNS(NS, m.dot ? 'circle' : 'rect');
		const mark = { class: 'pending', 'data-mark': m.field, fill: Array.isArray(m.fill) ? `url(#${striped(m.fill, m.h)})` : (m.fill ?? undefined) };
		if (!m.dot) {
			const [x, ry] = xy(m.x, m.y * y);
			const [w, h] = xy(m.w, m.h * y);
			return put(el, { x, y: ry, width: w, height: h, ...mark });
		}
		const a = m.aspect ?? 1;
		const r = (m.h / 2) * y;
		const [cx, cy] = xy(m.x, (m.y + m.h / 2) * y);
		const transform = a === 1 ? undefined : `matrix(${a} 0 0 1 ${cx * (1 - a)} 0)`;
		put(el, { cx, cy, r, transform, ...mark });
		if (!m.glyph) return el;
		const glyph = put(document.createElementNS(NS, 'text'), { x: cx, y: cy, dy: '0.35em', 'text-anchor': 'middle', 'font-size': r * 1.6, transform, ...mark });
		glyph.textContent = m.glyph;
		const g = document.createElementNS(NS, 'g');
		g.append(put(el, { 'fill-opacity': 0 }), glyph);
		return g;
	}

	/**
	 * A multi-state's stripes as datum draws them (`stripe_pattern_id`): 8 wide a state, in order, turned 45°, the tile
	 * the band's height, so the layer's mark that replaces it is the same stripes where they stand (da-kfc2z).
	 */
	function striped(colors: string[], h: number): string {
		const p = put(document.createElementNS(NS, 'pattern'), { id: `${prefix}tap-${++ends}`, patternUnits: 'userSpaceOnUse', width: 8 * colors.length, height: h });
		p.dataset.drawn = 'rotate(45)';
		p.setAttribute('patternTransform', `${to(-slid)} rotate(45)`);
		p.append(...colors.map((fill, i) => put(document.createElementNS(NS, 'rect'), { x: 8 * i, y: 0, width: 8, height: h, fill })));
		tapStripes?.append(p);
		return p.id;
	}

	// The layer, and each tap's mark at the end of its field's lane in the stretch holding now, the last, a lane of
	// its own over the layer where the layer has none. An end draws nothing: what its lane holds so far is clipped to
	// before its instant, so a bar beneath shows through (da-kqloo, vividn, 2026-11-06: «it should wipe transparent instead»).
	$effect(() => {
		const root = layer;
		if (!root) return;
		root.replaceChildren(drawn.node);
		const lanes = new Map([...root.querySelectorAll('g.strip-field[data-mark]')].map((g) => [g.getAttribute('data-mark'), g]));
		const lane = (field: string) => lanes.get(field) ?? lanes.set(field, root.appendChild(document.createElementNS(NS, 'g'))).get(field)!;
		const undo = taps.map((m) => {
			const into = lane(m.field);
			if (m.fill !== null) {
				const el = into.appendChild(tapMark(m));
				return () => el.remove();
			}
			const clip = document.createElementNS(NS, 'clipPath');
			clip.id = `${prefix}end-${++ends}`;
			const [[x, ry], [w, h]] = [xy(-FAR, -FAR), xy(m.x + FAR, 2 * FAR)];
			clip.append(put(document.createElementNS(NS, 'rect'), { x, y: ry, width: w, height: h }));
			const before = put(document.createElementNS(NS, 'g'), { 'clip-path': `url(#${clip.id})` });
			before.append(...into.childNodes);
			into.append(clip, before);
			return () => (clip.remove(), before.replaceWith(...before.childNodes));
		});
		return () => (undo.reverse().forEach((f) => f()), tapStripes?.replaceChildren());
	});

	/**
	 * Each of the layer's dots from its instant to when it is wholly past the left edge: the strip's span and its half
	 * length later. Read off the page once a layer, and only for a layer with dots: a tap's marks rerun the slide, and
	 * a read there lays the page out in the flush of every tap (da-9f6ob).
	 */
	const layerDots = $derived.by(() => {
		if (!drawn.dots.length) return [];
		// Screen px a unit along time: a nested `<svg>`'s client rect is its content's.
		const ctm = svg?.getScreenCTM();
		const px = (ctm && (vertical ? Math.hypot(ctm.c, ctm.d) : Math.hypot(ctm.a, ctm.b))) || 1;
		const half = (els: Element[]) => Math.max(0, ...els.map((el) => (vertical ? el.getBoundingClientRect().height : el.getBoundingClientRect().width) / 2 / px));
		return drawn.dots.map((d) => ({ ...d, to: d.at + STRIP_MS + half(d.marks) / k }));
	});

	$effect(() => {
		const edges = [...drawn.edges, ...taps.filter((m) => !m.dot).flatMap((m) => [m.from, m.to])];
		const dots = [
			...layerDots,
			...taps.filter((m) => m.dot).map((m) => ({ at: m.from, marks: [], to: m.from + STRIP_MS + ((m.h / 2) * y * (vertical ? 1 : (m.aspect ?? 1))) / k }))
		];
		void along;
		if (at !== null) return void slideTo(along / 2);
		const edge = $centred ? along / 2 : along;
		let frame = 0;
		let timer: ReturnType<typeof setTimeout> | undefined;
		const slide = () => {
			const now = Date.now();
			if (now - origin > REBASE) return void (live = now);
			slideTo(edge - (now - origin) * k);
			for (const d of dots) if (d.to < now) d.marks.forEach((el) => el.remove());
			if (edges.some((e) => e > now - STRIP_MS - 50 && e <= now) || dots.some((d) => d.at <= now && d.to + 50 > now)) frame = requestAnimationFrame(slide);
			else timer = setTimeout(slide, Math.min(origin + REBASE, ...[...edges, ...dots.flatMap((d) => [d.at, d.to])].filter((e) => e > now)) - now + 1);
		};
		untrack(slide);
		return () => {
			cancelAnimationFrame(frame);
			clearTimeout(timer);
		};
	});

	/** The layer's stripes, under ids of the strip's own. */
	function patterns(defs: SVGDefsElement, of: Document | null | undefined) {
		stripes = defs;
		const lay = (of: Document | null | undefined) => {
			defs.replaceChildren(
				...[...(of?.querySelectorAll('pattern[id]') ?? [])].map((p) => {
					const copy = document.importNode(p, true) as SVGElement;
					copy.id = `${prefix}${p.id}`;
					copy.dataset.drawn = p.getAttribute('patternTransform') ?? '';
					return copy;
				})
			);
			slideTo(slid);
		};
		lay(of);
		return { update: lay };
	}
</script>

<svg class="now-strip" class:mirrored {width} {height} aria-hidden="true" bind:this={svg}>
	<defs use:patterns={doc}></defs>
	<defs bind:this={tapStripes}></defs>
	<g class="strip-slide" bind:this={flow}>
		<g bind:this={layer}></g>
	</g>
	{#if hinted}
		{@const { p, v0, v1, u0, u1 } = hinted}
		{@const look = { class: 'preview', fill: p.color, 'fill-opacity': HINT_OPACITY, stroke: '#ffffff', 'stroke-width': 1.5, 'stroke-dasharray': '3 3' }}
		{#if p.point}
			{@const [cx, cy] = xy(v0, (u0 + u1) / 2)}
			<circle {...look} {cx} {cy} r={(u1 - u0) / 2} />
		{:else}
			{@const [x, y0] = xy(v0, u0)}
			{@const [w, h] = xy(v1 - v0, u1 - u0)}
			<rect {...look} {x} y={y0} width={w} height={h} />
		{/if}
	{/if}
</svg>

<style>
	.now-strip {
		position: absolute;
		inset: 0;
		overflow: hidden;
		pointer-events: none;
		background: none;
	}

	.mirrored {
		transform: scaleX(-1);
	}
</style>
