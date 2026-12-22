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
	stands for a view or a picker (`closes`, `opens`).

	A pill drawn in SECTIONS (da-ui4i: the time cursor's date and its time)
	is a row of buttons, one per section, divided by a hairline: a section
	that leaves something behind presses down to its `rest`, and the one that
	does not — the last — takes the pill away. A pill with no sections IS one
	section, so there is one path here. The lock is a flat SVG in the pill's
	own ink: the emoji clashed with everything around it.

	Its size is the command line's (`--input-font`), because beside the
	caret that is what a pill has to read at; a caller that draws pills
	somewhere else sets that number for itself.
-->
<script lang="ts">
	import { dropSection, pills, removePill, sectionsOf, toggleLockPill, type Pill } from './bar.js';
	import { isLength, saysKey } from './commands.js';
	import { holds } from './hold.js';
	import { fields } from './layout/engine.js';
	import LengthArrow from './LengthArrow.svelte';

	interface Props {
		pill: Pill;
		/**
		 * Drawn as CONTEXT (da-tu30m, `roleOf` in #lib/commands.ts): it narrows
		 * the panes and is in no command, so it is the smaller outline with a
		 * filter mark.
		 */
		context?: boolean;
		/**
		 * The pill as the way out of a view it opened (da-dswuc: collect's
		 * field and entry views): a press anywhere on it is this, and it has
		 * no lock, since it stands for the bar's pill and is not another.
		 */
		closes?: () => void;
		/**
		 * A press on the pill is this, and its × a button of its own that
		 * clears it (`closes`, or the pill taken off the bar): collect's time
		 * section, where a tap on a pill reopens its picker or adds a `y`
		 * (da-m4w0s, vividn, 2026-12-04: «tapping the pill again (not on the
		 * x) reopens the time/date modal»). No lock, as with `closes`.
		 */
		opens?: () => void;
		disabled?: boolean;
	}

	let { pill, context = false, closes, opens, disabled = false }: Props = $props();

	const locked = $derived(!!pill.locked && !closes && !opens);
	/** A length says `dur=25m` under a field with positional keys, `←25m` otherwise (`saysKey`, da-wdcbo). */
	const keyed = $derived(isLength(pill) && saysKey($pills, $fields));
	/** A field's is its listing's now (da_vv2pt60n), read here: a write spends the very pill it took, so none is replaced to recolor it. */
	const color = $derived((pill.kind === 'field' && $fields.find((b) => b.field === pill.text)?.color) || pill.color);
</script>

<span
	class="pill {pill.kind}"
	class:locked
	class:context
	style:--pill={color}
	data-pill={pill.id}
	title={context ? `narrowed to ${pill.text}` : undefined}
	use:holds={{ run: closes || opens ? undefined : () => toggleLockPill(pill.id), still: true }}
	>{#each sectionsOf(pill) as section, i}<button
			type="button"
			class="remove"
			aria-label={opens ? `change ${pill.text}` : closes ? `close ${pill.text}` : locked ? `locked: unlock ${pill.text}` : section.rest ? `drop ${section.text}` : `remove ${pill.text}`}
			aria-pressed={locked || undefined}
			{disabled}
			onclick={() => (opens ? opens() : closes ? closes() : locked ? toggleLockPill(pill.id) : dropSection(pill.id, i))}
			>{#if context}<svg class="glyph funnel" viewBox="0 0 16 16" aria-hidden="true" focusable="false"
					><path d="M2 3h12l-4.5 5.5V13l-3-1.5v-3z" /></svg
				>{/if}{#if isLength(pill) && !keyed}<LengthArrow ahead={pill.text.startsWith('+')} />{/if}<span class="label"
				>{keyed ? 'dur=' : ''}{section.text}</span
			>{#if closes && !opens && !section.rest}<span class="x" aria-hidden="true">×</span>{:else if locked && !section.rest}<svg
					class="glyph lock"
					viewBox="0 0 16 16"
					aria-hidden="true"
					focusable="false"><rect x="3" y="7" width="10" height="7" rx="1.5" /><path d="M5.5 7V5a2.5 2.5 0 0 1 5 0v2" /></svg
				>{/if}</button
		>{/each}{#if opens}<button
			type="button"
			class="clear"
			aria-label="clear {pill.text}"
			{disabled}
			onclick={() => (closes ? closes() : removePill(pill.id))}><span class="x" aria-hidden="true">×</span></button
		>{/if}</span
>

<style>
	/* SOLID, and the size of what is typed beside them. vividn, on the
	   deployed build: "We need to make the pills much more prominent, they
	   are almost invisible right now. Solid background color… increase
	   their font size to be the same as the input bar." So the kind's
	   colour — the colour the outline used to be — FILLS the pill and the
	   page's own ground is the ink on it (`--page`'s contract), which is
	   the one pairing the palette already names.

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
		color: var(--page);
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

	.pill button.clear {
		padding: 0.25rem 0.5rem 0.25rem 0.25rem;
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
		color: var(--pill);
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

	.pill button:hover {
		background: color-mix(in srgb, var(--page) 20%, transparent);
	}
</style>
