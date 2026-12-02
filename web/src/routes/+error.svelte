<!--
	The page, when it could not be drawn (da-pdmc3): under the root bar and
	the bottom bar, which `+layout.svelte` still draws, it says what threw
	(`hooks.client.ts`) and offers a reload. A widget that fails is caught
	by its own pane first (Layout.svelte), so this is for the tree itself.
-->
<script lang="ts">
	import { page } from '$app/state';
	import { act } from '#lib/act.ts';
</script>

<div class="failed" role="alert">
	<p>The page could not be drawn: {page.error?.message ?? page.status}</p>
	<button type="button" class="control" use:act={'show'} onclick={() => location.reload()}>Reload</button>
</div>

<style>
	.failed {
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: 0.5rem;
		padding: 0.75rem;
		color: var(--error);
	}
</style>
