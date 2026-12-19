<!--
	The logo, which is also the database switcher (da-y992).

	vividn, 2026-09-16 22:26: "The datum logo, we should remove the '.day' and
	give it a nice font, maybe we start with Geo. then make this logo
	actually a dropdown for selecting different dbs […] And the base color
	of the app changes depending on the db you select. That way it is both a
	logo and functional."

	vividn, on PR #25: "the whole logo should actually just be the database
	name. So when you're in the finance db, there is no datum word down
	there at all". So the mark is the NAME of the database the page is on,
	and the pieces are one thing:

	- it READS the database's name, in Gemunu Libre Light, 300 (vividn on
	  PR #25: "let's use Gemunu Libre", then "increase the font weight to
	  300";
	  SIL OFL, vendored — see app.css). On the default database that is `datum`, for no reason but
	  that the default database is called `datum`: `currentDb()` is the
	  text, with no special case. The product's own name lives in the tab
	  title and in the gear menu's beta note.
	- a name can be long, and it must never cost the prompt beside it any
	  room. So the name does not size the bottom bar's brand block at all —
	  the block is a size container of a FIXED width (PromptBar.svelte) —
	  and the name's type is fitted INTO that width:
	  `100cqi` shared across the name's length, between a floor and the full
	  size. Past the floor the name ellipsizes; the whole name is in the
	  button's title, its label and the menu.
	- a small UP TRIANGLE after the name, always drawn (da_mrpfl0fl, vividn,
	  2026-12-19: «the db name goes on the bottom in the center with a <small
	  up triange> next to it»), turned down while the picker is open. It
	  sits OUTSIDE the ellipsizing box, so a cut name and the triangle never
	  compete for the same pixels.
	- a press SWAPS THE BAR'S TABS FOR THE DATABASES, in the same places
	  (#lib/layout/DbPicker.svelte, which holds what was this logo's menu:
	  whose each is, `new database`), and a second press puts the tabs back.
	  It is no menu: the name and the clock stay where they are, so the same
	  press closes it. Home's big one opens the same picker.
	- it is DRAWN IN the database's colour, which is the whole page's accent
	  and the tint of its grounds (`colorOf`, routes/+layout.svelte, app.css).

	The pool is re-read whenever the logo is pointed at or focused, which is
	just before it can be pressed: a database another tab (or the prompt)
	made a moment ago is in the picker.
-->
<script lang="ts">
	import { onMount } from 'svelte';
	import { currentDb, DEFAULT_DB } from '#lib/database.ts';
	import { picking, refreshPool } from '#lib/dbPool.ts';
	import { page } from '$app/state';
	import { toStore } from 'svelte/store';
	import { flies, type Where } from '#lib/homeName.ts';

	/** Which of the two it is: the bar's, or Home's big one in the middle (da_2gugwb0d), the same picker. */
	let { where = 'bar' }: { where?: Where } = $props();

	const url = toStore(() => page.url);
	const db = $derived($url ? currentDb() : DEFAULT_DB);
	/** Each its own name, so a locator by the bar's finds one chooser (da_68dhq5vo). */
	const label = $derived(where === 'home' ? `database: ${db} — pick a database` : `database: ${db} — choose a database`);

	onMount(refreshPool);
</script>

<div class="brand-menu" class:big={where === 'home'} use:flies={where}>
	<button
		type="button"
		class="plain brand"
		title={label}
		aria-label={label}
		aria-expanded={$picking}
		aria-controls={$picking ? 'db-picker' : undefined}
		style="--len: {db.length}"
		onpointerenter={refreshPool}
		onfocus={refreshPool}
		onclick={() => picking.update((on) => !on)}
		onkeydown={(e) => e.key === 'Escape' && $picking && (picking.set(false), e.preventDefault())}><span class="name">{db}</span></button
	>
</div>

<style>
	/* A fingertip's 24px, on every screen (conventions #12,
	   reachable.test.mjs) — the logo is a control now, not a word. */
	.brand-menu {
		display: flex;
		min-width: 0;
	}

	.brand {
		padding: 0;
		background: none;
		border: none;
		cursor: pointer;
		min-height: 24px;
		position: relative;
		display: flex;
		align-items: center;
		min-width: 0;
		max-width: 100%;
		color: var(--accent);
		font-family: 'Gemunu Libre', ui-rounded, 'Trebuchet MS', Verdana, sans-serif;
		/* Asked for by weight: the vendored face is 300 alone, and a rule
		   that asked for 400 would have the browser synthesise or reach past
		   it into the fallback. */
		font-weight: 300;
		/* The width the block gives (`100cqi`) shared across the name: the
		   face's glyphs average 0.44em at weight 300 (`datum` is 2.2em,
		   measured in Chromium), a little more for a name heavy with `m`
		   and `w`, and the triangle after the name takes most of another em. Full size for a short name, a floor for
		   a long one — and past the floor, the ellipsis below.

		   The full size is 1.15rem rather than the 1.45rem it was: da-ckw3
		   put the mark on ONE row beside the clock, and vividn — "The size of
		   the db/logo can be reduced some to save some space" — asked that
		   row's space back for the box. It went back up on 2026-09-18:
		   "Increase the size of the db/logo, you can sacrifice the margin in
		   between it and the clock more."

		   No `+ 0.8` for the arrow any more: it is out of the flow below, so
		   the name has the whole block and ends where the block ends — which
		   is what puts it beside the clock rather than an arrow's width short
		   of it. */
		font-size: clamp(0.85rem, 100cqi / (var(--len) * 0.46), 1.5rem);
		line-height: 1;
		letter-spacing: 0.02em;
	}

	.brand:hover,
	.brand[aria-expanded='true'] {
		color: var(--accent-bright);
	}

	.brand:focus-visible {
		outline: 1px solid var(--accent);
		outline-offset: 2px;
	}

	/* Cut here, not on the button: the triangle after it keeps its own box. */
	.name {
		min-width: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	/* The triangle: generated content with an empty alternative (`/ ''`), so it is neither in the name's text nor in
	   the button's label. In a monospace face on purpose: Gemunu Libre's latin subset has no `▴` (measured). OUT OF
	   THE FLOW, so it reserves no width and the name keeps the whole block; it hangs just past the name. Always drawn
	   (da_mrpfl0fl), up to open the picker, down while it is open. */
	.brand::after {
		position: absolute;
		left: 100%;
		top: 50%;
		transform: translateY(-50%);
		content: '\25B4' / '';
		margin-left: 0.15em;
		font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
		font-size: 0.6em;
	}

	.brand[aria-expanded='true']::after {
		content: '\25BE' / '';
	}

	/* Home's (da_2gugwb0d): big, its triangle in the flow, in a button's outline, so it reads as the chooser it is
	   (vividn: «with the ▾ "and maybe a button outline"»). */
	.big .brand {
		font-size: clamp(2rem, 80cqi / (var(--len) * 0.46), 4rem);
		padding: 0.1em 0.3em;
		border: 1px solid var(--accent);
		border-radius: 0.2em;
	}
	.big .brand::after {
		position: static;
		transform: none;
	}
</style>
