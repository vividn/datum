<!--
	A BUBBLE ON THE BAR'S LINE THAT IS A PILL (da_utq2we9i, da_soo21fn6): the time's (TimeBubble.svelte) and the length's
	(DurBubble.svelte). With its pill chosen it is ringed: a tap dismisses it, a still hold or a right click locks it, a
	tap on it locked unlocks it. A drag nudges it (`jog`), the time's by notches (`drags`).
-->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { HTMLButtonAttributes } from 'svelte/elements';
	import { act } from './act.js';
	import { toggleLockPill, type Pill } from './bar.js';
	import { jog } from './when.js';

	interface Props extends HTMLButtonAttributes {
		which: 'time' | 'dur';
		/** The pill it is, with one chosen. */
		pill?: Pill | null;
		/** What it says of its pill, where that is more than its text. */
		says?: string;
		/** A press begun: what its drag does by the px so far, with none its nudge (`jog`), and what its end does. */
		drags?: (e: PointerEvent) => { drag: (dx: number) => void; done: () => void };
		/** Locks its pill, or unlocks it. */
		lock?: () => void;
		/** A tap, its pill not locked. */
		tap: () => void;
		/** The sheet a tap opens with no pill chosen (da_k9wo9i8o): on the click, which would else land in the sheet. */
		opens?: () => void;
		children: Snippet;
	}
	let { which, pill, says, drags, lock = () => pill && toggleLockPill(pill.id), tap, opens, children, 'aria-label': label, ...rest }: Props = $props();

	const held = () => pill && lock();
	const tapped = () => (pill?.locked ? lock() : tap());
	/** The press began with no pill: its click opens the sheet, where the click after a dismissing tap does not. */
	let plain = false;
	function press(e: PointerEvent) {
		plain = !pill;
		// A disabled button's own box still hears a pointer, where a child of it does not.
		if (e.button !== 0 || rest.disabled) return;
		const own = drags?.(e);
		// Dragged, though to no time or back to none, a mouse's click is no tap.
		const drag = own && ((dx: number) => ((plain = false), own.drag(dx)));
		jog(which, e, { tapped, held: pill ? held : undefined, drag, done: own?.done });
	}
	function click(e: MouseEvent) {
		if (opens && !pill) (plain || e.detail === 0) && opens();
		else if (e.detail === 0) tapped();
	}
</script>

<button
	type="button"
	class="bubble"
	class:clock-bubble={which === 'time'}
	class:set={pill}
	class:locked={pill?.locked}
	use:act={opens && !pill ? 'open' : undefined}
	aria-haspopup={opens && !pill ? 'dialog' : undefined}
	data-pans="x"
	data-own-gestures
	aria-label={pill ? `${pill.locked ? 'locked: unlock' : 'remove'} ${says ?? pill.text}` : label}
	aria-pressed={pill?.locked || undefined}
	onmousedown={(e) => e.preventDefault()}
	onpointerdown={press}
	onclick={click}
	oncontextmenu={(e) => (e.preventDefault(), 'pointerType' in e && e.pointerType === 'touch') || held()}
	{...rest}
	>{@render children()}{#if pill?.locked}<svg class="lock" viewBox="0 0 16 16" aria-hidden="true" focusable="false"
			><rect x="3" y="7" width="10" height="7" rx="1.5" /><path d="M5.5 7V5a2.5 2.5 0 0 1 5 0v2" /></svg
		>{/if}</button
>

<style>
	.bubble {
		position: relative;
		display: block;
		padding: var(--bubble-pad, 0.15em 1em);
		border: 0;
		border-radius: 10px;
		background: none;
		color: inherit;
		font: inherit;
		cursor: ew-resize;
		/* The drag and the hold are its own: no pan, selection or callout. */
		touch-action: none;
		user-select: none;
		-webkit-user-select: none;
		-webkit-touch-callout: none;
		-webkit-tap-highlight-color: transparent;
	}

	.bubble:disabled {
		cursor: default;
	}

	/* Touched 44px tall and a little wider than drawn. */
	.bubble::before {
		content: '';
		position: absolute;
		inset: calc(50% - 22px) -4px;
	}

	.bubble.set {
		outline: 1.5px solid var(--accent);
		outline-offset: -1px;
		background: color-mix(in srgb, var(--accent) 16%, var(--ground));
		color: var(--accent-bright);
	}

	/* A locked pill's white ring (Pill.svelte). */
	.bubble.locked {
		outline-color: var(--ink-bright);
	}

	/* One of the pair that says it drags; plain, it wears none (app.css). */
	.bubble.set::after {
		content: '›';
		position: absolute;
		inset-inline-end: 0.35em;
		inset-block-start: calc(50% - 0.5lh);
		opacity: 0.6;
	}

	.bubble.set.locked::after {
		content: none;
	}

	.lock {
		position: absolute;
		inset-inline-end: 0.1em;
		inset-block-start: calc(50% - 0.3em);
		inline-size: 0.6em;
		block-size: 0.6em;
		fill: currentColor;
	}

	.lock path {
		fill: none;
		stroke: currentColor;
		stroke-width: 1.7;
	}
</style>
