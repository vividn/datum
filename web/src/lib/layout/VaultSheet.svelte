<!--
	«Add Sync Vault» (da_v9x8za8k): the Sync widget's third button under its
	grid, a modal that walks this device through connecting its own grant to
	the vault the chain names. vividn, 2026-12-07: «have "Add device"
	"Integrate with AI" "Add Sync Vault" buttons that appear below the sync
	grid, each of which open a modal and walk the user through doing this»;
	and, decided: each device connects its own grant and only the names key
	travels, carried by the chain (da-jwhg0), so nothing is pasted. Store-
	neutral: «I don't want to get to attached to dropbox for the sync vault …
	other user friendly cloud providers and bring your own S3 bucket». So it
	offers every store the page reaches, Dropbox and an S3-compatible bucket
	(docs/sync-vault.md §3.7), and says at each step what is stored where.
-->
<script lang="ts">
	import { act } from '#lib/act.ts';
	import Copyable from '#lib/Copyable.svelte';
	import { APP_KEY, connectDropbox, connectS3, regionOf } from '#lib/dropbox.ts';
	import { corsRules } from '#lib/s3.ts';
	import Sheet from '#lib/Sheet.svelte';

	let { db, chained, open = $bindable(false), ondone }: { db: string; chained: boolean; open?: boolean; ondone: (said: string) => void } = $props();

	/** The store chosen, or none yet. */
	let store = $state<'dropbox' | 's3' | null>(null);
	let appKey = $state(APP_KEY);
	let s3 = $state({ endpoint: '', region: '', bucket: '', prefix: '', access_key_id: '', secret_access_key: '' });
	let busy = $state(false);
	let failure = $state('');

	const reset = () => {
		store = null;
		failure = '';
		s3.secret_access_key = '';
	};

	async function connect(): Promise<void> {
		busy = true;
		failure = '';
		try {
			// Dropbox leaves the page for its Allow screen: the widget finishes it on the way back (`finishDropbox`), so
			// the sheet stays as it is. A bucket is kept here and now.
			if (store === 'dropbox') return await connectDropbox(db, appKey);
			const said = await connectS3(db, s3);
			open = false;
			reset();
			ondone(said);
		} catch (e) {
			failure = (e as Error).message;
		} finally {
			busy = false;
		}
	}
</script>

<Sheet title="Add Sync Vault" bind:open onclose={reset} data-add-vault>
	<p>
		A sync vault keeps {db}’s changes, encrypted, in storage you already have, so your devices sync even when they are never
		online at the same time. The store holds only sealed bundles: it reads none of your data.
	</p>
	<p>
		Each device connects its own access to the same store, and the sync chain carries the vault’s key between them: nothing is
		copied from one device to another. Where another of your devices has connected a vault, connect the same one here; any other
		is refused.
	</p>
	{#if !chained}<p class="quiet unchained selectable">{db} syncs with no other device yet: the vault serves its sync chain, so it waits until {db} is shared.</p>{/if}
	{#if !store}
		<div class="actions stores">
			<button type="button" class="command" data-store="dropbox" use:act={'show'} onclick={() => (store = 'dropbox')}>Dropbox</button>
			<button type="button" class="command" data-store="s3" use:act={'show'} onclick={() => (store = 's3')}>S3-compatible bucket</button>
		</div>
	{:else}
		<form
			class="connect"
			data-store={store}
			onsubmit={(e) => {
				e.preventDefault();
				void connect();
			}}
		>
			{#if store === 'dropbox'}
				<ol>
					<li>Dropbox asks you to allow datum.day into a folder of its own, under Apps, and nothing else in your Dropbox.</li>
					<li>Back here, this device’s grant is kept in this browser’s copy of {db}: never synced, never sent to another device.</li>
					<li>Each of your other devices allows once of its own, the same way.</li>
				</ol>
				{#if !APP_KEY}<label>Dropbox app key <input type="text" bind:value={appKey} spellcheck="false" autocomplete="off" required /></label>{/if}
			{:else}
				<ol>
					<li>Make a bucket (Amazon S3, Cloudflare R2 or any other S3-compatible store) and a key for this device that reaches only it.</li>
					<li>Let this page reach the bucket: give it these CORS rules. <Copyable text={corsRules(location.origin)} label="Copy the CORS rules" /></li>
					<li>
						The key is kept in this browser’s copy of {db}: never synced, never sent to another device. Give each device a key of its
						own, so one is deleted alone.
					</li>
				</ol>
				<label>Endpoint <input type="url" bind:value={s3.endpoint} placeholder="https://<account>.r2.cloudflarestorage.com" required /></label>
				<label>Region <input type="text" bind:value={s3.region} placeholder={s3.endpoint ? regionOf(s3.endpoint) : 'auto'} /></label>
				<label>Bucket <input type="text" bind:value={s3.bucket} spellcheck="false" required /></label>
				<label>Folder in the bucket <input type="text" bind:value={s3.prefix} spellcheck="false" placeholder="none: the whole bucket" /></label>
				<label>Access key id <input type="text" bind:value={s3.access_key_id} spellcheck="false" autocomplete="off" required /></label>
				<label>Secret access key <input type="password" bind:value={s3.secret_access_key} autocomplete="off" required /></label>
			{/if}
			<div class="actions">
				<button type="button" class="command" use:act={'show'} disabled={busy} onclick={reset}>Back</button>
				<button type="submit" class="command" use:act={'open'} disabled={busy}>{store === 'dropbox' ? 'Continue to Dropbox' : 'Connect'}</button>
			</div>
		</form>
	{/if}
	{#if failure}<p class="failure selectable" role="alert">{failure}</p>{/if}
</Sheet>

<style>
	p,
	ol {
		margin: 0 0 0.5rem;
	}
	ol {
		padding-left: 1.4rem;
	}
	label {
		display: flex;
		flex-direction: column;
		gap: 0.2rem;
		margin: 0 0 0.5rem;
	}
	.quiet {
		color: var(--quiet);
	}
	.failure {
		color: var(--error);
	}
	button.command {
		border-color: var(--accent);
		color: var(--ink-bright);
	}
</style>
