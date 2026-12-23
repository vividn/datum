<!-- What is wrong with a new field's name as typed (#lib/fieldName.ts), and the nearest one that works, taken by a tap. -->
<script lang="ts">
	import { fieldNameHint, suggestFieldName } from './fieldName.js';

	let { name = $bindable() }: { name: string } = $props();

	const hint = $derived(name.trim() === '' ? null : fieldNameHint(name.trim()));
	const fixed = $derived(hint === null ? null : suggestFieldName(name.trim()));
</script>

{#if hint}
	<p class="hint">
		{hint}{#if fixed}
			{' '}<button type="button" onclick={() => (name = fixed)}>use {fixed}</button>{/if}
	</p>
{/if}

<style>
	.hint {
		margin: 0;
		color: var(--quiet);
		font-size: 0.8rem;
		font-style: italic;
	}

	button {
		box-sizing: border-box;
		min-block-size: 24px;
		margin-inline-start: 0.4rem;
		background: var(--raised);
		border: 1px solid var(--rule);
		border-radius: 4px;
		padding: 0.2rem 0.8rem;
		color: inherit;
		font: inherit;
		font-size: 0.75rem;
		font-style: normal;
		cursor: pointer;
	}
</style>
