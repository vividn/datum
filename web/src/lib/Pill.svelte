<!--
	ONE pill, wherever a pill is drawn.

	Lifted out of Prompt.svelte (da-rskp) so the nowview's margin can show
	the time and length pills beside the instants they name without copying
	the markup or the CSS: there is one store of pills, two places that draw
	them, and a press in either is the same press.

	NO × AND NO LOCK BUTTON (da_vnwsjf0c). vividn, 2026-12-22: «let's remove
	the x and the lock symbol on pills. tapping still dismisses them, holding
	the pill (without dragging) should lock them. Show a lock icon when they
	are locked , but no icon when it is unlocked. tapping on a locked pill
	unlocks it.» The hold is the app's one (#lib/hold.ts), so a right click
	and the menu key toggle the lock too. A × is left only on a pill that
	stands for a view (`closes`).

	A pill drawn in SECTIONS (da-ui4i: the time cursor's date and its time)
	is a row of buttons, one per section, divided by a hairline: a section
	that leaves something behind presses down to its `rest`, and the one that
	does not — the last — takes the pill away. A pill with no sections IS one
	section, so there is one path here. The lock is a flat SVG in the pill's
	own ink: the emoji clashed with everything around it.

	THE ENTRY PILL (the `hid` kind, da_z5tzbnl4) is taller and says more.
	vividn, 2026-12-24: «The entry pill includes a lot more information, even
	though on the cli it condenses down just to the hid reference»; «The
	picture should actually render more though, like the actual block colors
	before and after rather than monochrome»; «increase the height of the
	picture some, it can have just a thin border of the pill around it. for
	PERIOD show the time and then the dur, so 15:30  <-90m»; «for multiple
	pills condensed, show them comma separated horizontally. and the picture
	is not necessary». So: the ref on a dark stub, a picture of the entry in
	its states' colors, and its field, state and time (`entryWords` and
	`entryPicture`, #lib/selection.ts); several entries are one pill with no
	picture. Then, 2026-12-28 (da_klr7u6jb): «their height is fine, but much
	too wide»; «condense the text better, so that it utilizes the vertical
	space of the pill more»; for a change with a state, «show field in the
	upper line, and have the pill have an outer layer that is the color of the
	field and then the main part of the fill shows the state color» (`--rim`
	and `--fill`); «the actual ref (e.g. _3) is very difficult to see
	currently». Then, 2026-12-29 (da_jjy4z2ma): «on the entry pill move the time
	above the picture. This aligns with how absolute times are displayed
	elsewhere in the app. if there is a dur, show it below the picture», so the
	words beside a picture are the field over the state. What goes on the line is still the hid. Until datum has said the
	entries (`entries`, #lib/bar.ts) it is the stub alone.

	POINTED, it is no pill but a section of the prompt (da_ljl0j4av): a chosen
	field, square on the left and a point on the right, and its state, a rounded
	rectangle's end on the right, a multi-state cut on the diagonal as collect's are.
	vividn, 2026-12-24: «I'm thinking for field pills that they will look much
	less like pills and more like a section on the prompt. so when they are
	selected they slide in on the input bar from the left, take up the whole
	height and have a triangle end to them»; of a long name, «shrink I guess up
	to a point, then truncate»; and «a chosen state should be a second segment,
	maybe only taking up like 80% of the height though», then «or 90%»; of the
	point, «the triangle seems too pointy somehow», «yeah rounded tip»; and
	«for multi state, use the diagonal lines so they look like the multi pills
	in the state selection view of the collect widget. Let's also make the
	state end rounded rather than pointed»; then, 2026-12-29 (da_qx9jzycl):
	«for the state indicator in the input bar, let's use a rounded rectangle end
	rather than the circle end». Its press, hold and lock are any pill's.

	STILL, it is shown and not pressed: the state an open field is in, in
	collect's head row (da_37iind1m), and a word typed on the CLI tab, whose
	press is the line's (da_3p53aqmd, Prompt.svelte).

	Its size is the command line's (`--input-font`), because beside the
	caret that is what a pill has to read at; a caller that draws pills
	somewhere else sets that number for itself.
-->
<script lang="ts">
	import { fieldInk, inkOn } from './ansi.js';
	import { dropSection, entries, fieldPill, pills, removePill, sectionsOf, toggleLockPill, type Pill } from './bar.js';
	import { hidsOf, isLength, saysKey } from './commands.js';
	import { stripes } from './fields.js';
	import { holds } from './hold.js';
	import { fields } from './layout/engine.js';
	import LengthArrow from './LengthArrow.svelte';
	import { entryFill, entryPicture, entryWords, same } from './selection.js';
	import { shellSplit } from './shellSplit.js';
	import StateParts from './StateParts.svelte';

	interface Props {
		pill: Pill;
		/**
		 * Drawn as CONTEXT (da-tu30m, `roleOf` in #lib/commands.ts): it narrows
		 * the panes and is in no command, so it is the smaller outline with a
		 * filter mark.
		 */
		context?: boolean;
		/** Drawn as a section of the bar: a field, or its state. */
		pointed?: boolean;
		/** The field a state is of, where it is not the bar's chosen one's. */
		of?: string;
		/**
		 * The pill as the way out of a view it opened (da-dswuc: collect's
		 * field and entry views): a press anywhere on it is this, and it has
		 * no lock, since it stands for the bar's pill and is not another.
		 */
		closes?: () => void;
		/** Shown alone: no button, no lock. */
		still?: boolean;
		disabled?: boolean;
	}

	let { pill, context = false, pointed = false, of, closes, still = false, disabled = false }: Props = $props();

	const locked = $derived(!!pill.locked && !closes);
	/** A length says `dur=25m` under a field with positional keys, `←25m` otherwise (`saysKey`, da-wdcbo). */
	const keyed = $derived(isLength(pill) && saysKey($pills, $fields));
	const entry = $derived(pill.kind === 'hid' && !context);
	/** Each selected entry as datum says it, none until all of them are read. */
	const docs = $derived.by(() => {
		const all = entry ? hidsOf(pill).map((h) => $entries.find((d) => same(h, d.hid))) : [];
		return all.filter((d) => !!d).length === all.length ? all.map((d) => d!) : [];
	});
	const words = $derived(docs.length ? entryWords(docs) : null);
	/** One entry's field's states, each in its color. */
	const stateColors = $derived($fields.find((b) => b.field === docs[0]?.field)?.stateColors ?? {});
	const drawn = $derived(docs.length === 1 ? entryPicture(docs[0], stateColors) : null);
	const fill = $derived(docs.length === 1 ? entryFill(docs[0], stateColors) : null);
	/** An entry's is its field's, and the ink's where they are several fields'. */
	const entryColor = $derived(docs.length ? (docs.every((d) => d.field === docs[0].field) ? docs[0].field_color : 'var(--ink)') : undefined);
	/** A field's is its listing's now (da_vv2pt60n), read here: a write spends the very pill it took, so none is replaced to recolor it. */
	const button = $derived($fields.find((b) => b.field === (pill.kind === 'field' ? pill.text : (of ?? $fieldPill))));
	/** A pointed state's name, and its states where it is several, each a listed one. */
	const said = $derived(pointed && pill.kind === 'state' ? (shellSplit(pill.text)[0] ?? '') : '');
	const parts = $derived.by(() => {
		const colors = button?.stateColors ?? {};
		const states = said in colors ? [] : said.split(',');
		return states.length > 1 && states.every((state) => state in colors) ? states.map((state) => ({ state, color: colors[state] })) : null;
	});
	const color = $derived(
		(pill.kind === 'field' && button?.color) || parts?.[0].color || entryColor || pill.color || (said && (button?.stateColors[said] ?? button?.color)) || undefined
	);
	/** The ink for what the words stand on: a change's state, a multi-state's last, or the pill's color; context has no fill, and stands on the page. */
	const ink = $derived.by(() => {
		const under = (fill ?? [parts?.at(-1)?.color ?? color]).filter((c) => c?.startsWith('#')) as string[];
		return under.length ? (context ? fieldInk(under[0]) : inkOn(...under)) : undefined;
	});
</script>

{#snippet lock()}<svg class="glyph lock" viewBox="0 0 16 16" aria-hidden="true" focusable="false"
		><rect x="3" y="7" width="10" height="7" rx="1.5" /><path d="M5.5 7V5a2.5 2.5 0 0 1 5 0v2" /></svg
	>{/snippet}
{#snippet saying()}{#if words}{@const below = drawn ? words.state : [words.when, words.dur].filter(Boolean).join(' ')}<span class="said"
			><span><b>{words.field}</b>{drawn || !words.state ? '' : ` ${words.state}`}</span>{#if below}<span class="below">{below}</span>{/if}</span
		>{/if}{/snippet}

<span
	class="pill {pill.kind}"
	class:entry
	class:locked
	class:context
	class:pointed
	class:still
	class:multi={parts}
	style:--last={parts?.at(-1)?.color}
	style:--chars={pointed ? [...pill.text].length : undefined}
	style:--pill={color}
	style:--fill={fill && stripes(fill)}
	style:--rim={fill && color}
	style:--over={ink}
	data-pill={pill.id}
	title={context ? `narrowed to ${pill.text}` : undefined}
	use:holds={{ run: closes || still ? undefined : () => toggleLockPill(pill.id), still: true }}
	>{#if still}<span class="face">{#if isLength(pill) && !keyed}<LengthArrow ahead={pill.text.startsWith('+')} />{/if}<span class="label">{#if parts}<StateParts {parts} />{:else}{sectionsOf(pill)[0].text}{/if}</span></span>{:else}{#each sectionsOf(pill) as section, i}{#if entry && i}<span class="comma">{', '}</span>{/if}<button
			type="button"
			class="remove"
			aria-label={closes ? `close ${pill.text}` : locked ? `locked: unlock ${pill.text}` : section.rest ? `drop ${section.text}` : `remove ${pill.text}`}
			aria-pressed={locked || undefined}
			{disabled}
			onclick={() => (closes ? closes() : locked ? toggleLockPill(pill.id) : dropSection(pill.id, i))}
			>{#if context}<svg class="glyph funnel" viewBox="0 0 16 16" aria-hidden="true" focusable="false"
					><path d="M2 3h12l-4.5 5.5V13l-3-1.5v-3z" /></svg
				>{/if}{#if isLength(pill) && !keyed}<LengthArrow ahead={pill.text.startsWith('+')} />{/if}<span class="label"
				style:color={docs.length > 1 && docs[i].field_color ? fieldInk(docs[i].field_color!) : undefined}>{#if parts}<StateParts {parts} />{:else}{keyed ? 'dur=' : ''}{section.text}{/if}</span
			>{#if !section.rest}{#if drawn}<span class="view"
						>{#if words?.when}<span class="edge">{words.when}</span>{/if}<span class="window" aria-hidden="true"
						>{#if 'dot' in drawn}<i class="dot" style:background={drawn.dot}></i>{:else}{#each drawn.blocks as block}<i style:background={block}
								></i>{/each}{/if}</span
					>{#if words?.dur}<span class="edge">{words.dur}</span>{/if}</span
					>{/if}{@render saying()}{#if closes && !pointed}<span class="x" aria-hidden="true">×</span>{:else if locked}{@render lock()}{/if}{/if}</button
		>{/each}{/if}{#if docs.length > 1}<button
			type="button"
			class="all"
			aria-label={closes ? `close ${pill.text}` : locked ? `locked: unlock ${pill.text}` : `remove ${pill.text}`}
			{disabled}
			onclick={() => (closes ? closes() : locked ? toggleLockPill(pill.id) : removePill(pill.id))}
			>{@render saying()}{#if closes}<span class="x" aria-hidden="true">×</span>{:else if locked}{@render lock()}{/if}</button
		>{/if}{#if pointed && pill.kind === 'field'}<svg class="tip" viewBox="0 0 20 52" preserveAspectRatio="none" aria-hidden="true"
			><path d="M0 0C3 0 5 1 7 4L18 22C20 25 20 27 18 30L7 48C5 51 3 52 0 52Z" /></svg
		>{/if}</span
>

<style>
	/* SOLID, and the size of what is typed beside them. vividn, on the
	   deployed build: "We need to make the pills much more prominent, they
	   are almost invisible right now. Solid background color… increase
	   their font size to be the same as the input bar." So the kind's
	   colour — the colour the outline used to be — FILLS the pill and the
	   page's own ground is the ink on it (`--page`'s contract), which is
	   the one pairing the palette already names. A stored color may be as
	   dark as the page, so the ink on one is `--over` (da_iqee9uu7).

	   `--pill` is that colour, and the only thing a kind sets: the fill,
	   the ink and the locked ring are all derived from it here, so a new
	   kind stays one line. A pill carrying its OWN colour sets the same
	   property inline (`pill.color`, da-8810n: a field pill is drawn in the
	   field's colour, which is data and cannot be a token), so that case
	   costs no rule either. */
	.pill {
		--pill: var(--accent);
		display: inline-flex;
		align-items: center;
		border: none;
		border-radius: 999px;
		/* So a button's hover wash is clipped to the pill's own edge. */
		overflow: hidden;
		color: var(--over, var(--page));
		background: var(--pill);
		font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
		font-size: var(--input-font, 1rem);
		line-height: 1;
		white-space: nowrap;
		/* A finger held on it locks it, and selects or calls out nothing. */
		user-select: none;
		-webkit-user-select: none;
		-webkit-touch-callout: none;
	}

	.pill button {
		display: flex;
		align-items: center;
		gap: 0.3em;
		background: none;
		border: none;
		padding: 0.25rem 0.55rem;
		font: inherit;
		color: inherit;
		cursor: pointer;
	}

	.pill button:not(:last-child) {
		padding-right: 0.3rem;
	}

	/* The divider between two sections of one pill: a hairline in the
	   pill's own ink, thin enough to read as a seam in one pill rather than
	   as the gap between two. */
	.pill button.remove + button.remove {
		border-left: 1px solid color-mix(in srgb, var(--page) 45%, transparent);
		padding-left: 0.45rem;
	}

	.pill .x {
		opacity: 0.65;
	}

	/* Flat and one colour, drawn in the pill's ink. */
	.glyph {
		display: block;
		width: 0.8em;
		height: 0.8em;
		fill: currentColor;
	}

	.glyph path {
		fill: none;
		stroke: currentColor;
		stroke-width: 1.7;
		stroke-linecap: round;
	}

	/* A locked pill stands out: it will not clear on its own after a press.
	   A white ring, the page's ground, then the fill: white against the
	   ground reads whatever the field's color, a dark one's own would not.
	   Inside the pill, as the bar's scrollport clips what is outside. */
	.pill.locked {
		box-shadow:
			inset 0 0 0 2px var(--ink-bright),
			inset 0 0 0 4px var(--page);
	}

	/* CONTEXT: the field's colour as an outline, no fill, a step smaller,
	   and a long name cut to its first letters. The two sizes are the
	   caller's to set (`--context-font`, `--context-max` on Prompt.svelte's
	   `.line`) — vividn expects to try a few. */
	.pill.context {
		color: var(--over, var(--pill));
		background: none;
		box-shadow: inset 0 0 0 1px var(--pill);
		font-size: var(--context-font, 0.8rem);
	}

	/* The same ring, in the outline's place. */
	.pill.context.locked {
		box-shadow: inset 0 0 0 2px var(--ink-bright);
	}

	.pill.context button {
		gap: 0.25em;
		padding: 0.2rem 0.45rem;
	}

	.pill.context .label {
		max-width: var(--context-max, 12ch);
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.pill.context .funnel path {
		fill: currentColor;
		stroke: none;
	}

	.pill.context button:hover {
		background: color-mix(in srgb, var(--pill) 20%, transparent);
	}

	/* THE SECTION. The faces are monospace, 0.61em a character at the widest,
	   so the size that fits the name in the segment's 40% of the bar
	   (`--within`, its width) is arithmetic: never under 75%, and then cut.
	   `--under` is what of its left end the field's point covers. */
	.pill.pointed {
		--most: calc(0.4 * var(--within, 100cqw));
		--taken: calc(var(--point) + 1.25rem);
		box-sizing: border-box;
		min-width: 0;
		max-width: var(--most);
		height: 100%;
		border-radius: 0;
		font-size: clamp(0.75 * var(--input-font), (var(--most) - var(--taken)) / (var(--chars) * 0.61), var(--input-font));
		font-weight: 700;
	}

	.pill.pointed.locked {
		--taken: calc(var(--point) + 1.25rem + 1.1 * var(--input-font));
		box-shadow: none;
	}

	.face {
		display: flex;
		align-items: center;
		gap: 0.3em;
		padding: 0.25rem 0.55rem;
	}

	.pill.pointed :is(button, .face) {
		min-width: 0;
		height: 100%;
		padding: 0 0.25rem 0 0.65rem;
	}

	/* The point is a shape of its own after the fill, a hair under it so no seam shows. */
	.pill.pointed.field {
		background: linear-gradient(var(--pill) 0 0) no-repeat left / calc(100% - var(--point) + 0.5px) 100%;
	}

	.tip {
		flex: none;
		width: var(--point);
		height: 100%;
		fill: var(--pill);
		pointer-events: none;
	}

	.pill.pointed.state {
		height: 90%;
		border-radius: 0 0.75rem 0.75rem 0;
	}

	.pill.pointed.state :is(button, .face) {
		padding: 0 0.9rem 0 calc(var(--under, 0px) + 0.35rem);
	}

	.pill.pointed .label {
		min-width: 0;
		overflow-x: clip;
		text-overflow: ellipsis;
		line-height: calc(0.9 * var(--input-height));
	}

	/* Each state's color runs the segment's height, and the last one's to its end, under the lock. */
	.pill.multi {
		background: var(--last);
	}

	.pill.pointed.multi :is(button, .face) {
		padding-left: 0;
	}

	.pill.multi .label {
		position: relative;
		isolation: isolate;
		padding-left: calc(var(--under, 0px) + 0.35rem);
		background: var(--pill);
	}

	.pill.pointed .lock {
		flex: none;
	}

	.pill button:hover {
		background: color-mix(in srgb, var(--page) 20%, transparent);
	}

	/* THE ENTRY PILL: 48px, its picture what the time above it and a duration below it leave, in the input's 52px row (`--input-height`, routes/+layout.svelte). */
	.pill.entry {
		position: relative;
		align-items: stretch;
		max-inline-size: 100%;
		block-size: 48px;
		background: var(--fill, var(--pill));
	}

	.pill.entry button {
		min-inline-size: 0;
		gap: 0;
		padding: 0;
	}

	/* Several's refs stand whole; their words are what is cut. */
	.pill.entry button.remove:not(:only-child),
	.pill.entry .comma {
		flex: none;
	}

	/* The stub, torn off along its right edge: one entry's is its label, several's their buttons. */
	.pill.entry .label {
		display: flex;
		align-items: center;
		align-self: stretch;
		padding-inline: 10px 5px;
		border-right: 2px dashed var(--pill);
	}

	/* The page's own ink on its own ground, which reads whatever the field's color. */
	.pill.entry .label,
	.pill.entry .comma {
		background: var(--page);
		color: var(--ink-bright);
		font-size: 16px;
		font-weight: 700;
	}

	.pill.entry .comma {
		display: flex;
		align-items: center;
		white-space: pre;
	}

	.pill.entry button.remove:not(:first-child) .label {
		padding-inline-start: 0;
	}

	.pill.entry button.remove:has(+ .comma) .label {
		padding-inline-end: 0;
		border-right: none;
	}

	/* The time, the picture and a duration, inside the pill's rim, and a locked one's ring. */
	.view {
		box-sizing: border-box;
		display: flex;
		flex: none;
		flex-direction: column;
		align-items: center;
		block-size: 48px;
		padding-block: 4px;
		margin-inline-start: 5px;
	}

	.pill.locked .view {
		padding-block: 6px;
	}

	.edge {
		font-size: 11px;
		line-height: 10px;
	}

	/* Framed, as a block may be the pill's own color; the baseline shows where one is null. */
	.window {
		box-sizing: border-box;
		display: flex;
		flex: 1;
		min-block-size: 0;
		border: 2px solid var(--page);
		inline-size: 40px;
		border-radius: 6px;
		overflow: hidden;
		background: linear-gradient(color-mix(in srgb, var(--ink) 35%, transparent) 0 0) center / 100% 1.5px no-repeat var(--page);
	}

	.window i {
		flex: 1;
	}

	/* A dot needs no more than the time above it takes. */
	.window:has(.dot) {
		inline-size: 34px;
	}

	/* A period's own block, between the two states around it. */
	.window i:nth-child(2):not(:last-child) {
		flex: 2;
	}

	/* The entry's instant. */
	.window i:last-child:not(.dot) {
		border-inline-start: 2px solid #fff;
	}

	.window .dot {
		flex: none;
		margin: auto;
		inline-size: 16px;
		block-size: 16px;
		border-radius: 50%;
	}

	/* Cut short where the pill has less room than it wants (collect's card), so the × stays in view. */
	.said {
		display: grid;
		min-inline-size: 0;
		padding-inline: 6px 11px;
		text-align: start;
		font-size: 15px;
		line-height: 19px;
	}

	.said > span {
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.said .below {
		font-size: 14px;
	}

	.pill.entry .glyph,
	.pill.entry .x {
		flex: none;
		margin-inline-end: 14px;
	}

	/* A rim in the field's color, wider round a change's state, and the locked ring outside it, go over the stub and the picture. */
	.pill.entry.locked {
		box-shadow: none;
	}

	.pill.entry::after {
		content: '';
		position: absolute;
		inset: 0;
		border-radius: inherit;
		box-shadow:
			inset 0 0 0 2px var(--pill),
			inset 0 0 0 4px var(--rim, transparent);
		pointer-events: none;
	}

	.pill.entry.locked::after {
		box-shadow:
			inset 0 0 0 2px var(--ink-bright),
			inset 0 0 0 4px var(--page),
			inset 0 0 0 6px var(--rim, transparent);
	}

	/* The whole of a section, its point too. */
	.pill.pointed button:hover {
		background: none;
	}

	.pill.pointed:not(.still):hover {
		filter: brightness(0.85);
	}
</style>
