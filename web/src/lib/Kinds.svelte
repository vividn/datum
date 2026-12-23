<!--
	The five kinds as buttons, each its pictogram, name and what it is (`VERBS`, #lib/track.ts): a field's
	basics' question (layout/FieldBasics.svelte, da_pdggtk45), a new one's too. `ink` is
	what its pictograms and the chosen one's outline are drawn in: the field's own.
-->
<script lang="ts">
	import { VERBS, type Verb, type VerbChoice } from './track.js';

	let { verb, ink, disabled = false, onpick }: { verb: Verb | null; ink: string; disabled?: boolean; onpick: (choice: VerbChoice) => void } = $props();
</script>

<div class="verbs" role="radiogroup" aria-label="kind" style:--kind-ink={ink}>
	{#each VERBS as choice (choice.verb)}
		<button
			type="button"
			class="verb"
			class:picked={verb === choice.verb}
			role="radio"
			aria-checked={verb === choice.verb}
			data-verb={choice.verb}
			{disabled}
			onclick={() => onpick(choice)}
		>
			<span class="glyph">{choice.glyph}</span>
			<span class="name">{choice.label}</span>
			<span class="line">{choice.line}</span>
		</button>
	{/each}
</div>

<style>
	/* Two across where two fit a shape's line, else one: five fingertips,
	   not a list of words with a picture beside each. */
	.verbs {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(9.5rem, 1fr));
		gap: 0.4rem;
	}

	/* The pictogram beside the shape's name and line, so five fit over the
	   name box on a phone. */
	.verb {
		display: grid;
		grid-template-columns: auto 1fr;
		align-items: center;
		align-content: center;
		column-gap: 0.5rem;
		box-sizing: border-box;
		min-block-size: 24px;
		background: var(--raised);
		border: 1px solid var(--rule);
		border-radius: 6px;
		padding: 0.25rem 0.5rem;
		color: var(--ink);
		font: inherit;
		cursor: pointer;
		text-align: start;
	}

	/* The pictogram is the point of the question: big enough to be a picture
	   rather than a character that happens to be in front of the word. */
	.glyph {
		grid-row: span 2;
		font-size: 1.6rem;
		line-height: 1.1;
		color: var(--kind-ink);
	}

	.name {
		font-size: 0.8rem;
		color: var(--ink-bright);
	}

	.line {
		font-size: 0.65rem;
		line-height: 1.2;
		color: var(--ink);
	}

	.verb:disabled {
		opacity: 0.5;
		cursor: default;
	}

	.verb:hover:enabled,
	.verb:focus-visible {
		border-color: var(--kind-ink);
	}

	.verb.picked {
		border-color: var(--kind-ink);
		box-shadow: 0 0 0 1px var(--kind-ink);
	}
</style>
