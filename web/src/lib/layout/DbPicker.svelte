<!--
	THE DATABASES IN THE BAR'S PLACES (da_mrpfl0fl). vividn, 2026-12-19: «If you click on that then a db selector pops
	up, with dbs listed instead of the pages … each db has a logo and a color, and that makes it easy to select», and
	«keeping the grid positioning when you open the database selector is a good idea». The brand's ▴ (#lib/Brand.svelte)
	puts these where the tabs stand, the brand kept, and a second press puts the tabs back.

	Each database is its LOGO: its name in the brand's face, in the accent `colorOf` gives it (the formula of
	app.css's `--accent`), the page's own marked. The last place is «⋯»: what the logo's menu held, every database
	(those the places could not hold among them) and, signed in, whose each is (da-wfa65): the account's, local, shared,
	or that its list couldn't be read (what it said under it, read again at the next open; da-5k0kz); «make one your
	account's ›»; and `new database`, with its account switch (vividn, 2026-12-03). Fewer databases than places leave
	the rest empty. `_internal` is the app's own furniture and never offered; `?db` refuses it anyway.

	Choosing is a FULL navigation, not `goto`. Two listeners are keyed to the page's database once, at mount — the
	root frame's and the shell's (`onExternalChange(…, currentDb())`) — so a tab that changed database under its own
	feet would go on hearing the one it left (vremya on #22). The URL is the whole of the state; a load is the honest
	way to change it.

	Each wears its icon over its name (da_2gz885lm; vividn, 2026-12-21: «The default can just be a database icon, though
	dbs should be configurable with their own icon»): `db config icon`, a setting, so it syncs with the database; «⋯»'s
	«icon» sets the open one's. This device keeps each as it last read it (`icons`, #lib/dbPool.ts). The places slide
	up from the bar as the picker opens and back down as it closes, still under `prefers-reduced-motion`.
-->
<script lang="ts">
	import { onMount, tick } from 'svelte';
	import { cubicOut } from 'svelte/easing';
	import { ICONS } from './icons.js';
	import PaneMenu from './PaneMenu.svelte';
	import type { Item } from './menu.ts';
	import { colorOf, currentDb, DEFAULT_DB, INTERNAL_DB, withDb } from '#lib/database.ts';
	import { icons, picking, pool, readIcon, refreshPool } from '#lib/dbPool.ts';
	import { leave } from '#lib/back.ts';
	import { ask, askSwitch, choose } from '#lib/confirm.ts';
	import { enterTutorial } from '#lib/tutorial.ts';
	import { TUTORIAL_DB } from './defaults.ts';
	import { account } from '#lib/account.ts';
	import { chainLists, kindOf, makeAccounts, takeable, type ChainList, type Unread } from '#lib/syncView.ts';

	/** The bar's places, and where and how each stands (RootBar's `area` and `seat`). */
	let { places, area, seat }: { places: number; area: (p: number) => string; seat: (p: number) => string } = $props();

	const db = currentDb();
	let group: HTMLElement | undefined = $state();

	onMount(() => {
		void refreshPool();
		void readIcon();
	});

	/** The icon `name` is drawn with: its own where this device knows one it can draw, else the default. */
	const iconOf = (name: string): string => (ICONS[$icons[name] ?? ''] ? $icons[name] : 'database');

	/**
	 * The places rising from the bar, or sinking back: `.dbs` draws no box (`display: contents`), so each place moves.
	 * The transform is taken off at rest, since one would hold «⋯»'s menu inside its place. Leaving, the places are
	 * inert and hidden, so nothing presses or finds them beside the tabs coming back.
	 */
	function slide(node: HTMLElement, _: unknown, { direction }: { direction: 'in' | 'out' }) {
		const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
		// An outro the picker reopened during plays back in on the same places.
		for (const c of node.children as HTMLCollectionOf<HTMLElement>) {
			c.inert = direction === 'out';
			if (direction === 'out') c.setAttribute('aria-hidden', 'true');
			else c.removeAttribute('aria-hidden');
		}
		return {
			duration: still ? 0 : 160,
			easing: cubicOut,
			tick: (t: number) => {
				for (const c of node.children as HTMLCollectionOf<HTMLElement>) {
					c.style.transform = t < 1 ? `translateY(${(1 - t) * 100}%)` : '';
					c.style.opacity = t < 1 ? `${t}` : '';
				}
			}
		};
	}

	/** The names offered, sorted: the pool less the app's own, and always the default and the page's own, which has no file until something writes to it. */
	const names = $derived([...new Set([DEFAULT_DB, db, ...$pool])].filter((name) => name !== INTERNAL_DB).sort());
	/** The places' own, the last place being «⋯». */
	const shown = $derived(names.slice(0, Math.max(0, places - 1)));

	/** The accent the page would wear on `name` (app.css's `--accent`). */
	function accentOf(name: string): string {
		const { hue, sat } = colorOf(name);
		return `hsl(${hue} ${100 * Math.max(sat, 0.6)}% 74.3%)`;
	}

	/** Signed in, each database's chain as «⋯» last read it. */
	let chains: Record<string, ChainList | Unread> = $state({});
	/** Reads begun, so that only the latest one's answer is kept. */
	let reads = 0;

	/**
	 * Signed in, whose each database is, read as «⋯» opens and never at load (da-14x46): each read opens its
	 * database, which may refold or migrate first (da-exk7i).
	 */
	async function readChains(): Promise<void> {
		const mine = ++reads;
		await refreshPool();
		if (!$account) return;
		const listed = names;
		const read = await chainLists(listed, true);
		if (mine === reads) chains = Object.fromEntries(listed.map((name, i) => [name, read[i]]));
	}

	const KIND = { account: 'your account’s', local: 'local', shared: 'shared', unread: 'couldn’t read' };

	/** The databases the account may take: local, or in a chain with no admin. */
	const takes = $derived($account ? names.filter((name) => name in chains && takeable(chains[name], $account.key)) : []);

	/** «⋯»'s: the tick is the paint, `checked` the fact (PaneMenu's `menuitemradio`). */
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
		{
			label: 'icon',
			icon: iconOf(db),
			items: Object.keys(ICONS).map((icon) => ({ label: icon, icon, checked: icon === iconOf(db), run: () => void readIcon(icon) }))
		},
		{ label: 'new database', glyph: '\u00a0', act: 'open' as const, run: () => void create() }
	] satisfies Item[]);

	/** This page, on `name`. A load, not a `goto` — see the note above. */
	function open(name: string): void {
		if (name === db) return;
		if (name === TUTORIAL_DB) enterTutorial(db);
		void leave(withDb(location.pathname, name));
	}

	/**
	 * Ask for a name, in the app's own dialog, and go there. The CLI creates the database on the first command the
	 * page runs against it; a name that is not one is refused by the page it lands on (routes/+layout.svelte).
	 */
	async function create(): Promise<void> {
		// The tabs back under the dialog: a name given is a load, and one dismissed leaves the page as it was, the
		// focus back on the brand, which the dialog returns it to.
		document.querySelector<HTMLElement>('.root-bar .brand')?.focus();
		// «⋯»'s menu shut first: it stands outside the places, and one shut as they slide out stays until they are gone.
		await tick();
		picking.set(false);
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
		// Off, or a name already here: it opens as it is (vremya on #2322). Else it opens once taken.
		if (got.on && !names.includes(got.answer) && !(await taken(got.answer))) return;
		open(got.answer);
	}

	/** `name` made the account's (`makeAccounts`): the passkey asked once, the record published; a failure said, with a try again. */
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

<!-- Escape puts the tabs back, the focus on the brand; one a menu took (PaneMenu's, «⋯» open) closes that alone. -->
<svelte:window
	onkeydown={(e) => {
		if (e.key !== 'Escape' || e.defaultPrevented || !group?.contains(e.target as Node)) return;
		document.querySelector<HTMLElement>('.root-bar .brand')?.focus();
		picking.set(false);
	}}
/>
<div class="dbs" id="db-picker" role="group" aria-label="databases on this device" bind:this={group} in:slide|global out:slide|global>
	{#each shown as name, p (name)}
		<button
			type="button"
			class="control tab db {seat(p)}"
			data-db={name}
			aria-current={name === db ? 'page' : undefined}
			title={name === db ? `${name}, the database open` : `open ${name}`}
			style:grid-area={area(p)}
			style:color={accentOf(name)}
			onclick={() => open(name)}
			><svg class="icon" viewBox="0 0 24 24" width="22" height="22" aria-hidden="true" data-icon={iconOf(name)}><path d={ICONS[iconOf(name)]} /></svg><span class="name"
				>{name}</span
			></button
		>
	{/each}
	<PaneMenu {items} look="tab" above onshow={readChains} label="databases" aria-label="more databases" title="every database, and a new one" class="more {seat(places - 1)}"
		style="grid-area: {area(places - 1)}"
		data-help="Every database on this device, whose each is when signed in, and a new database.">⋯</PaneMenu
	>
</div>

<style>
	/* It draws nothing: each place is a cell of the bar's grid, as the tabs are. */
	.dbs {
		display: contents;
	}

	/* The logo, small: the name in the brand's face, cut where it is long, whole in its title. */
	/* `button.` and `:global` outweigh RootBar's `.root-bar .tab`, which a scoped class only ties. */
	.dbs :global(button.db) {
		font-family: 'Gemunu Libre', ui-rounded, 'Trebuchet MS', Verdana, sans-serif;
		font-weight: 300;
		font-size: 1.2rem;
		line-height: 1;
	}

	.dbs :global(button.db .name) {
		max-inline-size: 100%;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.dbs :global(button.db[aria-current='page']) {
		background: color-mix(in srgb, currentColor 16%, transparent);
		border-color: currentColor;
	}

	.dbs :global(button.db:hover),
	.dbs :global(button.db:focus-visible) {
		filter: brightness(1.15);
	}

	.dbs :global(button.more) {
		justify-content: center;
		padding: 0;
		color: var(--muted);
		font-size: 1.2rem;
		letter-spacing: 0.1em;
	}
</style>
