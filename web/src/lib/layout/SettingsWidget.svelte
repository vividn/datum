<!--
	«Settings» (da-99g5q), a place: the gear's «Settings» opens it
	(`openPlace`), a modal on a desktop and a tab on a phone, and like any
	widget it can be added from the +. vividn, 2026-11-04: «Let's make a
	settings widget. Move the settings out of gear menu. Instead put a
	settings option in there that opens the settings tab or modal». The gear
	keeps its doors and its facts; a setting added later goes here, a line
	saying what it does under it.

	The gear went with the destination bar (da_ny50xf4t), and its doors and facts came here (vividn,
	2026-12-11: «there can be a dedicated settings tab/widget (which already exists, but should contain
	more)»): Backups (da-9ow8m), Sync (da-s9r58), signing in (da-bdoxu), «Reset default layouts» (da-jbcv),
	and the build with the word on the beta (da-eue7y).
-->
<script lang="ts">
	import { untrack } from 'svelte';
	import { browser } from '$app/env';
	import Pane from '#lib/Pane.svelte';
	import { resolve } from '$app/paths';
	import { act } from '#lib/act.ts';
	import { factoryReset } from '#lib/factoryReset.ts';
	import { fieldArgv } from '#lib/calls.ts';
	import { run } from '#lib/run.ts';
	import { openBackups } from '#lib/backups.ts';
	import { account } from '#lib/account.ts';
	import { passkeySignIn } from '#lib/sync.ts';
	import { askDeviceName, confirm } from '#lib/confirm.ts';
	import { storageSentence } from '#lib/storageState.ts';
	import { press } from './engine.js';
	import { wordPills } from '#lib/wordPills.ts';
	import { openPlace, resetDefaults, wrapTabs } from './shell.js';

	let { epoch = 0 }: { epoch?: number } = $props();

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

<Pane title="settings">
	<section class="setting doors">
		<button type="button" class="command" data-setting="backups" use:act={'open'} onclick={() => void openBackups()}>Backups</button>
		<button type="button" class="command" data-setting="sync" use:act={'open'} onclick={() => void openPlace('sync')}>Sync</button>
		{#if $account}
			<button type="button" class="command" data-setting="signed-in" use:act={'open'} onclick={() => void openPlace('sync')}>Signed in</button>
		{:else}
			<button type="button" class="command" data-setting="sign-in" use:act={'open'} onclick={signIn}>Sign in with a passkey</button>
		{/if}
		<p>Backups: where backups are planned, made and restored. Sync: this page's devices and how each stands. Signing in is the account sync joins your devices by.</p>
		{#if signed.said}<p class:failure={!signed.ok} role={signed.ok ? 'status' : 'alert'}>{signed.said}</p>{/if}
	</section>
	<section class="setting">
		{#if zone}
			<button type="button" class="command" data-setting="timezone" use:act={'run'} onclick={() => void press(['timezone', 'IGNORED'])}
				>Stop tracking timezone ({zone})</button
			>
		{:else}
			<button type="button" class="command" data-setting="timezone" use:act={'run'} onclick={() => void press(['timezone', deviceZone])}
				>Track timezone ({deviceZone})</button
			>
		{/if}
		<p>Logs this device's zone to the timezone field, so each entry is read in the zone you were in; pressed again, it logs IGNORED and stops.</p>
	</section>
	<section class="setting">
		<label><input type="checkbox" data-setting="wrap" bind:checked={$wrapTabs} /> Wrap tabs when swiping</label>
		<p>On this device, a swipe past the last tab goes to the first, and past the first to the last.</p>
	</section>
	<section class="setting">
		<label><input type="checkbox" data-setting="word-pills" bind:checked={$wordPills} /> Draw words as pills in the CLI</label>
		<p>On this device, a word you finish typing on the CLI tab (a field, a state, a time) turns into its pill. What runs is the text you typed.</p>
	</section>
	<section class="setting">
		<button type="button" class="command" data-setting="layouts" use:act={'open'} onclick={resetLayouts}>Reset default layouts</button>
		<p>Puts back the layouts datum ships with, and the tabs on the bar a first visit opens. Your own layouts stay in the list the bar’s «⋯» opens.</p>
	</section>
	<section class="setting reset">
		<button type="button" class="command" data-setting="reset" use:act={'open'} disabled={!!step} onclick={reset}>Factory reset…</button>
		<p>Leaves every sync chain, signs out, and deletes every database and all datum.day keeps in this browser: a first visit again. Asks first, naming what goes.</p>
		<p class="step" role="status">{step}</p>
		{#if failed}<p class="failure" role="alert">{failed}</p>{/if}
	</section>
	<section class="setting about">
		<p class="stamp">{__DATUM_VERSION__} · {__DATUM_COMMIT__}</p>
		<p>datum.day is early software. {$storageSentence}</p>
	</section>
</Pane>

<style>
	.setting {
		margin: 0 0 1rem;
	}
	.reset {
		margin-top: 2.5rem;
		padding-top: 1rem;
		border-top: 1px solid var(--rule);
	}
	.setting .failure {
		color: var(--error);
	}
	.doors button + button {
		margin-left: 0.4rem;
	}
	.setting p {
		margin: 0.3rem 0 0;
		color: var(--quiet);
		font-size: 0.85rem;
	}
</style>
