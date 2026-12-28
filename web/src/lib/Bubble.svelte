<!--
	A BUBBLE ON THE BAR'S LINE THAT IS A PILL (da_utq2we9i, da_soo21fn6): the time's (TimeBubble.svelte) and the length's
	(DurBubble.svelte). With its pill chosen it is ringed: a still hold or a right click locks it or unlocks it. A tap
	dismisses it, or unlocks it locked; the clock's opens the time menu, always (`opens`, da_zceqyelw). A drag moves it by
	notches (`drags`): its row is their axis (TickAxis.svelte) and what is being set stands over it, in the rough patch; a
	press held says its step there for a moment, vividn, 2026-12-28 (da_ml33pn1s, da_1j47wl8w).
-->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { HTMLButtonAttributes } from 'svelte/elements';
	import { act } from './act.js';
	import { toggleLockPill, type Pill } from './bar.js';
	import TickAxis from './TickAxis.svelte';
	import { notchAt, type Axis } from './ticks.js';
	import { jog, type Notches } from './when.js';

	interface Props extends HTMLButtonAttributes {
		which: 'time' | 'dur';
		/** The pill it is, with one chosen. */
		pill?: Pill | null;
		/** What it says of its pill, where that is more than its text. */
		says?: string;
		/** A press begun, its row's left on the screen `left`: its drag's axis and notches, and the screen's x what is set stands over. */
		drags: (e: PointerEvent, left: number) => Notches & { axis: Axis; middle: number };
		/** What stands over it dragged back to 0. */
		over: string;
		/** Locks its pill, or unlocks it. */
		lock?: () => void;
		/** A tap, its pill not locked, where none `opens`. */
		tap?: () => void;
		/** What a tap opens instead: on the click, which would else land in it. */
		opens?: () => void;
		children: Snippet;
	}
	let { which, pill, says, drags, over, lock = () => pill && toggleLockPill(pill.id), tap, opens, children, 'aria-label': label, ...rest }: Props = $props();

	/** The press is a tap so far, no hold or drag: its click `opens`. */
	let plain = false;
	const held = () => pill && ((plain = false), lock());
	const tapped = () => (pill?.locked ? lock() : tap?.());
	/** Ms a press is held before it says its step. */
	const FLASH_MS = 150;
	/** The drag under way: the axis, its row's left on the screen, the notch it is on, and its notches. */
	let dragged = $state.raw<({ axis: Axis; left: number; n: number } & Omit<Notches, 'set'>) | null>(null);
	let flash = $state<string | null>(null);
	/** Where in the row what is set stands. */
	let middle = $state(0);
	function press(e: PointerEvent) {
		plain = true;
		// A disabled button's own box still hears a pointer, where a child of it does not.
		if (e.button !== 0 || rest.disabled) return;
		const { left } = (e.currentTarget as Element).closest('.time-row, .section')!.getBoundingClientRect();
		const { axis, middle: x, set, ...notches } = drags(e, left);
		middle = x - left;
		const timer = setTimeout(() => (flash = notches.step(-1)), FLASH_MS);
		const quiet = () => (clearTimeout(timer), (flash = null));
		const drag = (dx: number) => {
			// Dragged, though to no time or back to none, a mouse's click is no tap.
			plain = false;
			quiet();
			const n = notchAt(axis, dx);
			if (n !== (dragged?.n ?? 0)) {
				set(n);
				navigator.vibrate?.(n && notches.major(n) ? 25 : 8);
			}
			dragged = { axis, left, n, ...notches };
		};
		jog(e, { tapped: opens ? undefined : tapped, held: pill ? held : undefined, drag, done: () => (quiet(), (dragged = null)) });
	}
	function click(e: MouseEvent) {
		if (opens) (plain || e.detail === 0) && opens();
		else if (e.detail === 0) tapped();
	}
</script>

<button
	type="button"
	class="bubble"
	class:clock-bubble={which === 'time'}
	class:set={pill}
	class:locked={pill?.locked}
	use:act={opens ? 'open' : undefined}
	aria-haspopup={opens ? 'dialog' : undefined}
	data-pans="x"
	data-own-gestures
	aria-label={opens ? (pill ? `${pill.locked ? 'locked ' : ''}${says ?? pill.text}: change` : label) : pill ? `${pill.locked ? 'locked: unlock' : 'remove'} ${says ?? pill.text}` : label}
	aria-pressed={pill?.locked || undefined}
	onmousedown={(e) => e.preventDefault()}
	onpointerdown={press}
	onclick={click}
	oncontextmenu={(e) => (e.preventDefault(), 'pointerType' in e && e.pointerType === 'touch') || held()}
	{...rest}
	>{@render children()}{#if pill?.locked}<svg class="lock" viewBox="0 0 16 16" aria-hidden="true" focusable="false"
			><rect x="3" y="7" width="10" height="7" rx="1.5" /><path d="M5.5 7V5a2.5 2.5 0 0 1 5 0v2" /></svg
		>{/if}</button
>{#if dragged}<TickAxis {...dragged} />{/if}{#if dragged || flash}<span class="over" class:flash={flash} data-time-over style:left="{middle}px" aria-hidden="true"
		>{flash ?? (dragged?.n ? dragged.say(dragged.n) : over)}</span
	>{/if}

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

	/* Over the row, in the rough patch (`.swipe-strip`). */
	.over {
		position: absolute;
		inset-block-end: 100%;
		/* Over the output's tab too, a wide screen's. */
		z-index: 30;
		padding: 0 0.6em;
		border-radius: 6px;
		background: var(--ground);
		color: var(--accent-bright);
		line-height: 1.2;
		pointer-events: none;
		translate: -50%;
	}

	.flash {
		animation: flash 0.7s ease-in forwards;
	}

	@keyframes flash {
		60% {
			opacity: 1;
		}
		100% {
			opacity: 0;
		}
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
