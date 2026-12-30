<!--
	«Settings» (da-99g5q), a place: the gear's «Settings» opens it
	(`openPlace`), a modal on a desktop and a tab on a phone, and like any
	widget it can be added from the +. vividn, 2026-11-04: «Let's make a
	settings widget. Move the settings out of gear menu. Instead put a
	settings option in there that opens the settings tab or modal». The gear
	keeps its doors and its facts; a setting added later goes here.

	The gear went with the destination bar (da_ny50xf4t), and its doors and facts came here (vividn,
	2026-12-11: «there can be a dedicated settings tab/widget (which already exists, but should contain
	more)»): Backups (da-9ow8m), Sync (da-s9r58), signing in (da-bdoxu), «Reset default layouts» (da-jbcv),
	and the build with the word on the beta (da-eue7y).

	Two sub-tabs (da_quqiahd2; vividn, 2026-12-30: «much too wordy … maybe we have a DB settings sub tab»): «App» is
	what this browser keeps, for every database; «Database» is the open database's. A setting goes where its value is
	stored. Each is an icon, a name and its control; what it does is said by its ⓘ alone (`WHY`).
-->
<script lang="ts">
	import { untrack } from 'svelte';
	import { browser } from '$app/env';
	import Pane from '#lib/Pane.svelte';
	import { resolve } from '$app/paths';
	import { act } from '#lib/act.ts';
	import { currentDb } from '#lib/database.ts';
	import { icons } from '#lib/dbPool.ts';
	import { factoryReset } from '#lib/factoryReset.ts';
	import { fieldArgv } from '#lib/calls.ts';
	import { run } from '#lib/run.ts';
	import { openBackups } from '#lib/backups.ts';
	import { account } from '#lib/account.ts';
	import { passkeySignIn } from '#lib/sync.ts';
	import { askDeviceName, confirm } from '#lib/confirm.ts';
	import { isDegraded, storage, storageSentence } from '#lib/storageState.ts';
	import { wordPills } from '#lib/wordPills.ts';
	import { press } from './engine.js';
	import { ICONS } from './icons.js';
	import { openPlace, resetDefaults, wrapTabs } from './shell.js';

	interface Props {
		epoch?: number;
		settings?: Record<string, unknown>;
		/** The sub-tab turned to, kept for the session (registry.ts). */
		onchange?: (tab: 'app' | 'database') => void;
	}
	let { epoch = 0, settings = {}, onchange }: Props = $props();

	const tab = $derived(settings.tab === 'database' ? 'database' : 'app');
	const db = currentDb();

	// This page's own drawings, on the tab bar's 24×24 box; not in `ICONS`, whose every name a layout's icon menu offers.
	const DRAWN = {
		key: 'M8 11a4 4 0 1 0 0 8 4 4 0 0 0 0-8M11 12l9-9M16 7l3 3',
		wrap: 'M17 3l4 4-4 4M3 12v-2a3 3 0 0 1 3-3h15M7 21l-4-4 4-4M21 12v2a3 3 0 0 1-3 3H3',
		globe: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18M3 12h18M12 3c-5 5-5 13 0 18M12 3c5 5 5 13 0 18',
		trash: 'M4 7h16M9 7V4h6v3M6 7l1 14h10l1-14M10 11v6M14 11v6',
		info: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18M12 11v5M12 8h.01'
	};

	/** What each setting does, said when its ⓘ is pressed. */
	const WHY = $derived({
		account: 'The account sync joins your devices by.',
		wrap: 'On this device, a swipe past the last tab goes to the first, and past the first to the last.',
		'word-pills': 'On this device, a word you finish typing on the CLI tab (a field, a state, a time) turns into its pill. What runs is the text you typed.',
		layouts: 'Puts back the layouts datum ships with, and the tabs a first visit opens. Your own layouts stay.',
		reset: 'Leaves every sync chain, signs out, and deletes every database and all datum.day keeps in this browser. Asks first, naming what goes.',
		about: `datum.day is early software. ${$storageSentence}`,
		sync: "This database's devices, and how each stands.",
		backups: 'Where backups are planned, made and restored.',
		timezone: "Logs this device's zone to the timezone field, so each entry is read in the zone you were in. Off logs IGNORED."
	});
	/** The setting whose ⓘ is open. */
	let asked: keyof typeof WHY | null = $state(null);

	/**
	 * «Track timezone» (da-yw6o2). vividn, 2026-10-30: «you click on track
	 * timezone and it switches timezone to be the current timezone of the
	 * device. clicking it again IGNOREs the timezone». The zone the field
	 * holds is the CLI's answer, read again on every epoch.
	 */
	let zone: string | null = $state(null);
	const deviceZone = Intl.DateTimeFormat().resolvedOptions().timeZone;
	/** Reads started and the newest one answered: last started wins (see AliasesWidget.svelte). */
	let started = 0;
	let shown = -1;
	$effect.pre(() => {
		void epoch;
		if (browser) untrack(() => void readZone());
	});
	async function readZone() {
		const at = ++started;
		const { code, stdout } = await run(fieldArgv('timezone'));
		if (at < shown || code !== 0) return;
		shown = at;
		try {
			zone = JSON.parse(stdout)[0]?.zone || null;
		} catch {
			// Not the JSON asked for (a process killed mid-write): the button stays as it was.
		}
	}

	/** What signing in found of the account's chains (da-g98tf, da-0u543), or why it failed. */
	let signed = $state({ said: '', ok: true });
	async function signIn() {
		const r = await passkeySignIn(undefined, undefined, askDeviceName);
		if (r) signed = { said: r.said, ok: r.ok };
	}

	/**
	 * «Reset default layouts» (da-jbcv), behind a confirm: it writes, and what it writes over is the
	 * reader's own save of a name datum ships. Its narrow aim is the whole of what it says (da-luwe).
	 */
	async function resetLayouts() {
		const yes = await confirm(
			'Every layout that ships with datum goes back to the way it comes, one you changed included, and the tabs on the bar go back to the ones a first visit opens.\n\n' +
				'Layouts you saved under a name of your own, and layouts a kit installed, are not touched — they stay in the list the bar’s «⋯» opens.',
			'reset'
		);
		if (yes) await resetDefaults();
	}

	/** Why the last factory reset stopped short (another tab holding the files), until the next press. */
	let failed = $state('');
	/** What the reset is doing now, so a chain's leave is never a page doing nothing (da_fxx3ky6v). */
	let step = $state('');
	const reset = () => {
		failed = '';
		factoryReset(resolve('/'), (s) => (step = s))
			.catch((e: Error) => (failed = e.message))
			.finally(() => (step = ''));
	};
</script>

{#snippet icon(path: string)}
	<svg viewBox="0 0 24 24" aria-hidden="true"><path d={path} /></svg>
{/snippet}

{#snippet info(id: keyof typeof WHY, name: string)}
	<button type="button" class="info" aria-label="about {name}" aria-expanded={asked === id} use:act={'show'} onclick={() => (asked = asked === id ? null : id)}
		>{@render icon(DRAWN.info)}</button
	>
	<!-- Entries that would be lost are said unasked. -->
	{#if asked === id || (id === 'about' && isDegraded($storage))}<p class="why">{WHY[id]}</p>{/if}
{/snippet}

{#snippet door(id: string, path: string, name: string, onclick: () => void, why: keyof typeof WHY, disabled = false)}
	<div class="row">
		<button type="button" class="command main" data-setting={id} use:act={'open'} {disabled} {onclick}>{@render icon(path)}<span class="name">{name}</span></button>
		{@render info(why, name)}
	</div>
{/snippet}

<!-- A switch this device keeps. -->
{#snippet device(id: keyof typeof WHY, path: string, name: string, on: boolean, onclick: () => void)}
	<div class="row">
		<button type="button" class="command main" role="switch" aria-checked={on} data-setting={id} {onclick}
			>{@render icon(path)}<span class="name">{name}</span><span class="switch"></span></button
		>
		{@render info(id, name)}
	</div>
{/snippet}

<Pane title="settings">
	<div class="settings">
		<div class="tabs" role="tablist">
			<button type="button" role="tab" aria-selected={tab === 'app'} onclick={() => onchange?.('app')}>App</button>
			<button type="button" role="tab" aria-selected={tab === 'database'} onclick={() => onchange?.('database')}>Database</button>
		</div>
		{#if tab === 'app'}
			<section class="doors">
				{#if $account}
					{@render door('signed-in', DRAWN.key, 'Signed in', () => void openPlace('sync'), 'account')}
				{:else}
					{@render door('sign-in', DRAWN.key, 'Sign in with a passkey', signIn, 'account')}
				{/if}
				{#if signed.said}<p class:failure={!signed.ok} role={signed.ok ? 'status' : 'alert'}>{signed.said}</p>{/if}
			</section>
			<section>
				{@render device('wrap', DRAWN.wrap, 'Wrap tabs when swiping', $wrapTabs, () => ($wrapTabs = !$wrapTabs))}
				{@render device('word-pills', ICONS.prompt, 'Words as pills in the CLI', $wordPills, () => ($wordPills = !$wordPills))}
				{@render door('layouts', ICONS.layout, 'Reset default layouts', resetLayouts, 'layouts')}
			</section>
			<section class="reset">
				{@render door('reset', DRAWN.trash, 'Factory reset…', reset, 'reset', !!step)}
				<p role="status">{step}</p>
				{#if failed}<p class="failure" role="alert">{failed}</p>{/if}
			</section>
			<section class="row about">
				<p class="stamp">{__DATUM_VERSION__} · {__DATUM_COMMIT__}</p>
				{@render info('about', 'datum.day')}
			</section>
		{:else}
			<h3>{@render icon(ICONS[$icons[db] ?? ''] ?? ICONS.database)}{db}</h3>
			<section>
				{@render door('sync', ICONS.sync, 'Sync', () => void openPlace('sync'), 'sync')}
				{@render door('backups', ICONS.box, 'Backups', () => void openBackups(), 'backups')}
			</section>
			<section>
				<div class="row">
					<button type="button" class="command main" role="switch" aria-checked={!!zone} data-setting="timezone" use:act={'run'} onclick={() => void press(['timezone', zone ? 'IGNORED' : deviceZone])}
						>{@render icon(DRAWN.globe)}<span class="name">Track timezone <small>{zone ?? deviceZone}</small></span><span class="switch"></span></button
					>
					{@render info('timezone', 'Track timezone')}
				</div>
			</section>
		{/if}
	</div>
</Pane>

<style>
	.settings {
		max-width: 30rem;
		margin: 0 auto;
	}
	.tabs {
		display: flex;
		margin-bottom: 1rem;
		border-bottom: 1px solid var(--tint);
	}
	.tabs button {
		flex: 1;
		min-height: 44px;
		background: none;
		border: none;
		border-bottom: 2px solid transparent;
		color: var(--ink);
		font: inherit;
		cursor: pointer;
	}
	.tabs button[aria-selected='true'] {
		color: var(--ink-bright);
		border-bottom-color: var(--accent);
	}
	section {
		margin-bottom: 1.25rem;
	}
	h3 {
		display: flex;
		align-items: center;
		gap: 0.6rem;
		margin: 0 0 1rem;
		font-size: 1rem;
		overflow-wrap: anywhere;
	}
	.row {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
	}
	.row + .row {
		margin-top: 0.5rem;
	}
	.main {
		flex: 1;
		min-width: 0;
		min-height: 44px;
		display: flex;
		align-items: center;
		gap: 0.75rem;
		border-radius: 8px;
		text-align: start;
		white-space: normal;
	}
	.name {
		flex: 1;
		min-width: 0;
	}
	small {
		display: block;
		overflow-wrap: anywhere;
	}
	svg {
		flex: none;
		width: 22px;
		height: 22px;
		fill: none;
		stroke: var(--accent);
		stroke-width: 1.6;
		stroke-linecap: round;
		stroke-linejoin: round;
	}
	.switch {
		flex: none;
		width: 2.3rem;
		height: 1.3rem;
		box-sizing: border-box;
		padding: 2px;
		border: 1px solid var(--muted);
		border-radius: 1rem;
	}
	.switch::before {
		content: '';
		display: block;
		height: 100%;
		aspect-ratio: 1;
		border-radius: 50%;
		background: var(--muted);
	}
	[aria-checked='true'] .switch {
		border-color: var(--accent);
		background: var(--accent);
	}
	[aria-checked='true'] .switch::before {
		margin-inline-start: auto;
		background: var(--ground);
	}
	.info {
		width: 44px;
		height: 44px;
		display: grid;
		place-items: center;
		padding: 0;
		background: none;
		border: none;
		cursor: pointer;
	}
	.info svg {
		stroke: var(--muted);
	}
	.info[aria-expanded='true'] svg {
		stroke: var(--accent);
	}
	p {
		margin: 0.3rem 0 0;
		font-size: 0.85rem;
	}
	.why {
		flex-basis: 100%;
	}
	.stamp {
		flex: 1;
		margin: 0;
		color: var(--muted);
	}
	.failure,
	.reset .main {
		color: var(--error);
	}
	.reset .main svg {
		stroke: var(--error);
	}
</style>
