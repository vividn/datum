<!--
	The app's own question with a typed answer (da-y992) — what the browser's
	`prompt()` was for, drawn by the app. vividn on PR #25: "lets use our own
	dialog" for `new database`.

	A sibling of Confirm.svelte rather than a mode of it: Confirm is the
	dialog for an act that DESTROYS or trusts (its border and its button are
	`--error`), and a name for something new is neither. The same `<dialog>`
	underneath, so the browser does what it already does well: `showModal`
	puts focus in the field, Enter in the field submits the form, Escape
	cancels, and closing hands focus back to whatever held it before — the
	control the question was asked from.

	`onclose` gets the trimmed answer, or null for Escape, cancel or an
	empty field. An empty answer is refused QUIETLY: the button that would
	take it is disabled, so Enter on an empty field does nothing at all —
	unless the question is `optional`, where an empty field is an answer of
	its own (`Rename tab` / `Rename pane`: back to the name the tab is
	given, da-6ji5, da-s7sdm).
	`value` is what the field starts with.

	`toggle`, given, draws a switch under the field, on as `on` says, its words
	what the switch means as it stands: `new database`'s, signed in, the
	account's or local (da-wfa65). `onclose` hears where it was left.
-->
<script lang="ts">
	import { stepped } from '#lib/back.ts';
	import { onMount, untrack } from 'svelte';

	interface Props {
		text: string;
		action: string;
		value?: string;
		optional?: boolean;
		toggle?: (on: boolean) => string;
		on?: boolean;
		onclose: (answer: string | null, on: boolean) => void;
	}

	let {
		text,
		action,
		value = '',
		optional = false,
		toggle,
		on = $bindable(false),
		onclose
	}: Props = $props();

	const OK = 'ok';
	let dialog: HTMLDialogElement;
	// The field starts at `value`; the reader's typing owns it after that.
	let typed = $state(untrack(() => value));

	const answer = $derived(typed.trim());

	onMount(() => dialog.showModal());
</script>

<dialog
	class="ask"
	bind:this={dialog} {@attach stepped}
	onclose={() => onclose(dialog.returnValue === OK && (answer || optional) ? answer : null, on)}
>
	<form method="dialog">
		<label>
			<span>{text}</span>
			<input type="text" bind:value={typed} spellcheck="false" autocapitalize="none" autocomplete="off" autocorrect="off" />
		</label>
		{#if toggle}
			<label class="switch"><input type="checkbox" role="switch" bind:checked={on} /> {toggle(on)}</label>
		{/if}
		<div class="buttons">
			<button value={OK} disabled={!answer && !optional}>{action}</button>
			<button type="button" onclick={() => dialog.close()}>cancel</button>
		</div>
	</form>
</dialog>

<style>
	.ask {
		max-width: min(26rem, calc(100vw - 2rem));
		background: var(--ground);
		color: var(--ink-bright);
		border: 1px solid var(--accent);
		border-radius: 6px;
		font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
		font-size: 0.9rem;
	}

	.ask::backdrop {
		background: rgb(0 0 0 / 0.6);
	}

	label span {
		display: block;
	}

	input,
	button {
		background: var(--tint);
		border: 1px solid var(--rule);
		color: inherit;
		font: inherit;
	}

	input[type='text'] {
		display: block;
		width: 100%;
		box-sizing: border-box;
		margin-top: 0.4rem;
	}

	input:focus-visible {
		outline: 1px solid var(--accent);
	}

	.switch {
		display: flex;
		gap: 0.5rem;
		align-items: center;
		margin-top: 0.6rem;
		min-height: 24px;
	}

	.switch input {
		margin: 0;
		accent-color: var(--accent);
	}

	.buttons {
		display: flex;
		gap: 0.5rem;
		margin-top: 0.75rem;
	}

	button {
		border-radius: 4px;
		padding: 0.2rem 0.8rem;
		cursor: pointer;
	}

	button[value] {
		border-color: var(--accent);
		color: var(--accent);
	}

	button:disabled {
		border-color: var(--rule);
		color: var(--quiet);
		cursor: default;
	}
</style>
