<!--
	Text to copy in its box, the copy icon inside at the right (da-2bhpz,
	vividn, 2026-12-07: «let's change them to just be a copy icon and put
	inside the code block on the righthand side so they don't take up so much
	space»). The text wraps short of the icon and never runs under it. A copy
	does not change the database, so it is a `copy` and wears no double
	outline (da-1azds).
-->
<script lang="ts">
	import { act } from './act.js';
	let { text, label }: { text: string; label: string } = $props();
	/** The button reads «Copied ✓» for two seconds after a copy, at the button (da_z6l4j335); a refusal is said under the box. */
	let copied = $state(false);
	let refused = $state('');
	let timer: ReturnType<typeof setTimeout> | undefined;
	const copy = () =>
		(navigator.clipboard?.writeText(text) ?? Promise.reject()).then(
			() => {
				[copied, refused] = [true, ''];
				clearTimeout(timer);
				timer = setTimeout(() => (copied = false), 2000);
			},
			() => ([copied, refused] = [false, 'This browser did not let the page copy it: select it instead.'])
		);
	$effect(() => () => clearTimeout(timer));
</script>

<div class="copyable">
	<pre class="selectable">{text}</pre>
	<button type="button" class:copied use:act={'copy'} aria-label={label} title={label} onclick={copy}
		><span class="said" role="status">{copied ? 'Copied ✓' : ''}</span>{#if !copied}<svg
				viewBox="0 0 16 16"
				width="16"
				height="16"
				aria-hidden="true"
				fill="none"
				stroke="currentColor"
				stroke-width="1.4"
				><rect x="5.5" y="5.5" width="8" height="8" rx="1.5" /><path d="M10.5 3.5V3a1 1 0 0 0-1-1h-6a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h.5" /></svg
			>{/if}</button
	>
</div>
<p class="refused" role="status">{refused}</p>

<style>
	.copyable {
		position: relative;
	}
	/* Selectable as one, wrapped short of the icon. */
	pre {
		margin: 0;
		padding: 0.5rem 2.2rem 0.5rem 0.5rem;
		border: 1px solid var(--rule);
		border-radius: 4px;
		white-space: pre-wrap;
		overflow-wrap: anywhere;
		user-select: all;
		font-size: inherit;
	}
	button {
		position: absolute;
		top: 0.25rem;
		right: 0.25rem;
		display: flex;
		align-items: center;
		justify-content: center;
		width: 1.8rem;
		height: 1.8rem;
		padding: 0;
		border: none;
		border-radius: 3px;
		background: none;
		color: var(--muted);
		cursor: pointer;
	}
	button:hover,
	button:focus-visible {
		color: var(--ink-bright);
		background: var(--tint);
	}
	/* Copied: the button grows leftward over the box and says so in the accent. */
	button.copied {
		width: auto;
		padding: 0 0.4rem;
		color: var(--accent);
		background: var(--page);
		outline: 1px solid var(--accent);
		font: inherit;
		white-space: nowrap;
	}
	.refused {
		margin: 0.2rem 0 0.5rem;
		color: var(--muted);
	}
	/* Always there, so a refusal is announced as a change; empty, it takes no room. */
	.refused:empty {
		margin: 0;
	}
</style>
