<!--
	`datum.day/sync/dropbox?code=…&state=…` (da-ogywr): where Dropbox's Allow
	screen sends the person back, as registered with the app. As `/sync/login`
	does, it opens the Sync PLACE on the database the connect began on, and the
	page is `/` again; the Sync widget exchanges the code (`dropboxAnswer`).
-->
<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { currentDb, withDb } from '#lib/database.ts';
	import { pendingDb } from '#lib/dropbox.ts';
	import { openPlace } from '#lib/layout/shell.ts';
	import { dropboxAnswer } from '#lib/syncView.ts';

	onMount(async () => {
		if (location.search.length > 1) dropboxAnswer.set(location.search);
		await goto(withDb(resolve('/'), pendingDb() ?? currentDb()), { replace: true });
		await openPlace('sync');
	});
</script>
