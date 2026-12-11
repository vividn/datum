<!--
	The welcome's words (da-u7vz8), apart from its frame, so the Help place
	can show them as its front page while nothing is explained (vividn,
	2026-10-14). Short since da-uzyih.19, vividn, 2026-10-22: «It can have the
	first bit, a link to the tutorial, and then a link to further
	documentation for those who prefer docs instead of tutorials, but it
	should mostly just welcome you, give a tag line, tell you to point your
	agent there, maybe link to the repo? and give docs». What it taught is
	the tutorial's and docs/basics.md's now, but for local first and
	what a field is, which came back (da-uzyih.4869, vividn, 2026-10-27:
	«The track what matters to you paragraph can go back on the main welcome
	page»).
-->
<script lang="ts">
	import { browser } from '$app/env';
	import { account } from '#lib/account.ts';
	import { act } from '#lib/act.ts';
	import { askDeviceName } from '#lib/confirm.ts';
	import { currentDb } from '#lib/database.ts';
	import { passkeySignIn } from '#lib/sync.ts';
	import { openTutorial } from '#lib/tutorial.ts';
	import AccountSheet from './AccountSheet.svelte';
	import AiSheet from './AiSheet.svelte';
	import { open, openPlace } from './shell.js';

	const REPO = 'https://github.com/vividn/datum';
	let ai = $state(false);
	let accountOpen = $state(false);
	const db = browser ? currentDb() : '';
	/** Signing in with a passkey (da-zkmjo): the Sync widget's sign-in, what it says of a failure, and of the chains it found (da-hapmy, da-0u543). */
	let signing = $state(false);
	let signFailure = $state('');
	let signSaid = $state('');
	const signIn = async () => {
		signing = true;
		signFailure = '';
		try {
			signSaid = (await passkeySignIn(undefined, undefined, askDeviceName))?.said ?? '';
		} catch (e) {
			signFailure = (e as Error).message;
		} finally {
			signing = false;
		}
	};
</script>

<div class="welcome selectable">
	<h1 class="name">datum</h1>
	<p class="motto">Record your life, cultivate awareness, and confront the truth.</p>
	<p>Track what matters to you. Pay attention, record it here, and see your days as they really were.</p>
	<!-- vividn, 2026-11-10: «Above the Tutorial, let's add a filled in button. "track something" that redirects you to
	     the setup tab.» (da-a6xba) -->
	<p>
		<button type="button" class="command track" data-open="setup" use:act={'open'} onclick={() => void open('setup')}>Track something</button>
	</p>
	<p>New here? Learn how by playing in the tutorial db</p>
	<!-- The way into the tutorial (da-6cvrd), a database of its own: practice never lands in yours. -->
	<p>
		<button type="button" class="command" data-open="tutorial" use:act={'open'} onclick={openTutorial}>Tutorial</button>
	</p>
	<!-- The docs, read in the page (da-0d8l6): the docs place, on their contents. -->
	<p>Rather read than practice?</p>
	<p>
		<button type="button" class="command" data-open="docs" use:act={'open'} onclick={() => void openPlace('docs')}>Read the docs</button>
	</p>
	<!-- vividn, 2026-10-21: «It should be clear on the front page of datum.day that you can point your agent there
	     to help you get setup with your data.» Since 2026-11-12 a button opening a modal (da-rlxux), its code made
	     with the Sync widget's own form (da-f7orx), and since 2026-12-07 his words alone, vividn: «It is much too
	     wordy» (da-ozti7). -->
	<p>
		<button type="button" class="command" data-open="ai" use:act={'open'} onclick={() => (ai = true)}>Integrate with AI</button>
	</p>
	<AiSheet {db} bind:open={ai} />
	<!-- Under the AI button, right above open source (vividn, 2026-11-10, da-a6xba). -->
	<p>Local first. You own your data. Seamless sync between your devices. No one else sees or can access your data.</p>
	<!-- vividn, 2026-11-13: «Let's also add a login button on the welcome screen rather than burying it only in sync»
	     (da-zkmjo). Signed out alone; «New passkey» stays in Sync. -->
	{#if !$account}
		<p>
			<button type="button" class="command" use:act={'open'} disabled={signing} onclick={signIn}>Sign in with a passkey</button>
		</p>
		{#if signFailure}<p class="failure" role="alert">{signFailure}</p>{/if}
	{/if}
	<!-- The account, signed in or not (da_2k5n0l1i): create one, sign in, or sign out. -->
	<p>
		<button type="button" class="command" data-open="account" use:act={'open'} onclick={() => (accountOpen = true)}>Account</button>
	</p>
	<AccountSheet bind:open={accountOpen} />
	<!-- Signed in by then, so outside the sign-in's block; gone once signed out. -->
	{#if signSaid && $account}<p class="said" role="status">{signSaid}</p>{/if}
	<p>Datum is open source! (AGPL-3.0): <a href={REPO} target="_blank" rel="noopener">github.com/vividn/datum</a></p>
</div>

<style>
	/* Read, not scanned: a measure a sentence fits, wrapped like the Help place's. */
	.welcome {
		max-inline-size: 34rem;
		color: var(--ink);
		line-height: 1.45;
	}

	p {
		margin: 0 0 0.5rem;
	}

	/* The one thing to do next, so it is drawn in the accent before it is
	   pointed at: a phone has no hover to light it (vividn, 10-14: «very
	   invisible right now»). */
	button.command {
		border-color: var(--accent);
		color: var(--ink-bright);
	}

	/* Filled, where its siblings are outlined: what to do first. */
	button.track {
		background: var(--accent);
		color: var(--page);
	}
	button.track:hover:not(:disabled),
	button.track:focus-visible {
		background: var(--accent-bright);
		color: var(--page);
	}

	.name {
		margin: 0 0 0.3rem;
		color: var(--ink-bright);
		font-size: 1.6rem;
		letter-spacing: 0.02em;
	}

	a {
		color: var(--accent-bright);
	}

	.failure {
		color: var(--error);
	}
</style>
