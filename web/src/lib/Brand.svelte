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
	- a small DOWN ARROW after the name says it opens, on hover (vividn: "a
	  little down arrow … but only show when hovering over it") and on
	  keyboard focus, which is the keyboard's hover. Its box is always
	  there and only its ink comes and goes, so the name never moves; and it
	  sits OUTSIDE the ellipsizing box, so a cut name and the arrow never
	  compete for the same pixels.
	- it OPENS the pool: every database this device has (#lib/databases.ts),
	  the page's own marked, and `new database` under them. `_internal` is
	  not offered — it is the app's own furniture, and `?db` refuses it
	  anyway (#lib/database.ts).
	- it is DRAWN IN the database's colour, which is the whole page's accent
	  and the tint of its grounds (`colorOf`, routes/+layout.svelte, app.css).

	Signed in, the pool says whose each database is (da-wfa65): the
	account's, which the account's other devices join, local, or shared in a
	chain that is no one's or someone else's, or that it couldn't read, its
	list not answering (busy, refolding, an error: what it said under it, and
	read again at the next open, never taken; da-5k0kz); one the account may take is
	offered under «make one your account's ›», one shared saying it is
	locked for its members. `new database` asks with a switch, on by
	default: the account's, its chain started before the page opens it; a
	name already here opens as it is. vividn, 2026-12-03: «It should be possible with a sign in to
	specify which databases are local and which belong to the chain easily.
	So when you create a new db you should specify that in a toggle switch
	or something».

	Choosing is a FULL navigation, not `goto`. Two listeners are keyed to
	the page's database once, at mount — the root frame's and the shell's
	(`onExternalChange(…, currentDb())`) — so a tab that changed database
	under its own feet would go on hearing the one it left and ignoring the
	one it is on (vremya on #22). The URL is the whole of the state; a load
	is the honest way to change it, and it costs one wasm compile the
	browser has cached anyway.

	The pool is re-read whenever the logo is pointed at or focused, which is
	just before it can be pressed: a database another tab (or the prompt)
	made a moment ago is in the list, and the list an OPEN menu is showing
	updates under the reader rather than going stale.
-->
<script lang="ts">
	import { onMount } from 'svelte';
	import PaneMenu from '#lib/layout/PaneMenu.svelte';
	import type { Item } from '#lib/layout/menu.ts';
	import { currentDb, DEFAULT_DB, INTERNAL_DB, withDb } from '#lib/database.ts';
	import { leave } from '#lib/back.ts';
	import { ask, askSwitch, choose } from '#lib/confirm.ts';
	import { listDatabases } from '#lib/databases.ts';
	import { enterTutorial } from '#lib/tutorial.ts';
	import { TUTORIAL_DB } from '#lib/layout/defaults.ts';
	import { account } from '#lib/account.ts';
	import { chainLists, kindOf, makeAccounts, takeable, type ChainList, type Unread } from '#lib/syncView.ts';
	import { page } from '$app/state';
	import { toStore } from 'svelte/store';
	import { flies, type Where } from '#lib/homeName.ts';

	/** Which of the two it is: the bar's, or Home's big one in the middle (da_2gugwb0d), the same chooser. */
	let { where = 'bar' }: { where?: Where } = $props();

	const url = toStore(() => page.url);
	const db = $derived($url ? currentDb() : DEFAULT_DB);
	/** Each its own name, so a locator by the bar's finds one chooser (da_68dhq5vo). */
	const label = $derived(where === 'home' ? `database: ${db} — switch database` : `database: ${db} — choose a database`);

	/** The pool, as the menu last read it. */
	let pool: string[] = $state([]);
	/** Signed in, each database's chain as the menu last read it. */
	let chains: Record<string, ChainList | Unread> = $state({});

	onMount(refresh);

	async function refresh(): Promise<void> {
		pool = await listDatabases();
	}

	/** Reads begun, so that only the latest one's answer is kept. */
	let reads = 0;

	/**
	 * Signed in, whose each database is, read as the menu opens and never at load (da-14x46): each read opens
	 * its database, which may refold or migrate first, and read at mount they held the bar's first answer
	 * behind every database on the device (da-exk7i). Pane work, so a typed command goes first.
	 */
	async function readChains(): Promise<void> {
		const mine = ++reads;
		await refresh();
		if (!$account) return;
		const listed = names;
		const read = await chainLists(listed, true);
		// A menu opened again meanwhile: the later read's answer stands.
		if (mine === reads) chains = Object.fromEntries(listed.map((name, i) => [name, read[i]]));
	}

	const KIND = { account: 'your account’s', local: 'local', shared: 'shared', unread: 'couldn’t read' };

	/**
	 * The names offered, in one sorted order: the pool, less the app's own,
	 * and always the default and the page's own — the pool is the files
	 * that EXIST, and a database named in the URL has none until something
	 * writes to it.
	 */
	const names = $derived([...new Set([DEFAULT_DB, db, ...pool])]
		.filter((name) => name !== INTERNAL_DB)
		.sort());

	/** The databases the account may take: local, or in a chain with no admin. */
	const takes = $derived($account ? names.filter((name) => name in chains && takeable(chains[name], $account.key)) : []);

	/**
	 * The tick is the paint; `checked` is the fact (PaneMenu's `menuitemradio`). A database whose list did not
	 * answer has what it said under it, on every screen, a phone's included (da-5k0kz).
	 */
	const items = $derived([
		...names.flatMap((name): Item[] => {
			const l = $account && name in chains ? chains[name] : undefined;
			return [
				{
					label: name,
					glyph: name === db ? '✓' : '\u00a0',
					checked: name === db,
					aside: l && $account ? KIND[kindOf(l, $account.key)] : undefined,
					run: () => open(name)
				},
				...(l && 'unread' in l ? [{ label: l.unread, note: true as const }] : [])
			];
		}),
		...(takes.length
			? [{ label: 'make one your account’s', glyph: '\u00a0', list: takes.map((name) => ({ label: (chains[name] as ChainList).chain ? `${name} (shared: locks it for its members)` : name, checked: false, run: () => void taken(name) })) }]
			: []),
		{ label: 'new database', glyph: '\u00a0', act: 'open' as const, run: () => void create() }
	] satisfies Item[]);

	/** This page, on `name`. A load, not a `goto` — see the note above. */
	function open(name: string): void {
		if (name === db) return;
		if (name === TUTORIAL_DB) enterTutorial(db);
		void leave(withDb(location.pathname, name));
	}

	/**
	 * Ask for a name — in the app's own dialog (vividn on PR #25: "lets use
	 * our own dialog") — and go there. The CLI creates the database on the
	 * first command the page runs against it; a name that is not one —
	 * `_internal`, a path — is refused by the page it lands on, which says
	 * so rather than being silently ignored here (routes/+layout.svelte).
	 */
	async function create(): Promise<void> {
		if (!$account) {
			const name = await ask('Name the new database:', 'open it');
			if (name) open(name);
			return;
		}
		const got = await askSwitch(
			'Name the new database:',
			'open it',
			(on) => (on ? 'your account’s: your devices signed in join it' : 'local: only on this device'),
			true
		);
		if (!got) return;
		// Off, or a name already here: it opens as it is, a dialog about a new database taking none (vremya on
		// #2322). Else it opens once taken.
		if (got.on && !names.includes(got.answer) && !(await taken(got.answer))) return;
		open(got.answer);
	}

	/**
	 * `name` made the account's (`makeAccounts`): the passkey asked once, and the account record published. A
	 * failure is said, with a try again. Whether it was made.
	 */
	async function taken(name: string): Promise<boolean> {
		const named = Object.values(chains).flatMap((l) => ('unread' in l ? [] : [...(l.admins ?? []), ...(l.removed_admins ?? [])]));
		for (;;) {
			try {
				await makeAccounts(name, named);
				void readChains();
				return true;
			} catch (e) {
				if (!(await choose(`${name} is not your account’s: ${(e as Error).message}`, ['try again'], 'cancel', 'run'))) return false;
			}
		}
	}
</script>

<div class="brand-menu" class:big={where === 'home'} use:flies={where}>
	<PaneMenu
		{items}
		look="plain"
		class="brand"
		label="databases"
		title={label}
		aria-label={label}
		style="--len: {db.length}"
		onpointerenter={refresh}
		onfocus={refresh}
		onshow={readChains}><span class="name">{db}</span></PaneMenu
	>
</div>

<style>
	/* A fingertip's 24px, on every screen (conventions #12,
	   reachable.test.mjs) — the logo is a control now, not a word. */
	.brand-menu {
		display: flex;
		min-width: 0;
	}

	.brand-menu :global(.brand) {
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
		   and `w`, and the arrow after the name takes most of another em. Full size for a short name, a floor for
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

	.brand-menu :global(.brand:hover),
	.brand-menu :global(.brand[aria-expanded='true']) {
		color: var(--accent-bright);
	}

	.brand-menu :global(.brand:focus-visible) {
		outline: 1px solid var(--accent);
		outline-offset: 2px;
	}

	/* POINTED AT (da-6cvrd): the tutorial's Introduction says this is the
	   way back to «datum», and its «where?» rings it for a moment, pulsing
	   three times (da-uzyih.4869). */
	:global(html[data-point-at='switcher']) .brand-menu:not(.big) :global(.brand) {
		outline: 2px solid var(--accent-bright);
		outline-offset: 3px;
		border-radius: 4px;
		animation: point-at 0.8s ease-in-out 3;
	}

	@keyframes point-at {
		50% {
			outline-color: transparent;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		:global(html[data-point-at='switcher']) .brand-menu:not(.big) :global(.brand) {
			animation: none;
		}
	}

	/* Cut here, not on the button: the arrow after it keeps its own box. */
	.name {
		min-width: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	/* The arrow: generated content with an empty alternative (`/ ''`), so
	   it is neither in the name's text nor in the button's label. In a face
	   of its own on purpose: Gemunu Libre's latin subset has no `▾`
	   (measured), so asking the name's face for it would hand the glyph to
	   whichever fallback happened to have one. It is a control's mark, not
	   a letter of the name, and a monospace triangle is the same shape
	   everywhere. */
	/* OUT OF THE FLOW, so it reserves no width: it is invisible until a
	   pointer is over the name, and a phone has no pointer at all — an arrow
	   nobody will ever see should not push the mark away from the clock
	   (vividn, 2026-09-18). It hangs just past the name, where it was. */
	.brand-menu :global(.brand::after) {
		position: absolute;
		left: 100%;
		top: 50%;
		transform: translateY(-50%);
		content: '\25BE' / '';
		margin-left: 0.15em;
		font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
		font-size: 0.6em;
		opacity: 0;
		transition: opacity 120ms ease-out;
	}

	/* Home's (da_2gugwb0d): big, its ▾ always drawn and in the flow, in a button's outline, so it reads as the
	   chooser it is (vividn: «with the ▾ "and maybe a button outline"»). */
	.big :global(.brand) {
		font-size: clamp(2rem, 80cqi / (var(--len) * 0.46), 4rem);
		padding: 0.1em 0.3em;
		border: 1px solid var(--accent);
		border-radius: 0.2em;
	}
	.big :global(.brand::after) {
		position: static;
		transform: none;
		opacity: 1;
	}

	.brand-menu :global(.brand:hover::after),
	.brand-menu :global(.brand:focus-visible::after) {
		opacity: 1;
	}

	@media (prefers-reduced-motion: reduce) {
		.brand-menu :global(.brand::after) {
			transition: none;
		}
	}
</style>
