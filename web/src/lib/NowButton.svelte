<!--
	NOW, between the time and the dur controls while a time is chosen (da_zceqyelw): a tap clears it. vividn, 2026-12-28:
	«a yellow now button appears between time and dur controls when a time is entered in», with «a little arrow on the now
	button, just like many of the other now buttons in the app». The arrow is the way to now from the time.
-->
<script lang="ts">
	import { onClock, pills, toNow } from './bar.js';
	import { now } from './clock.js';
	import { pointed, wholeDay } from './cursor.js';
	import { jog } from './when.js';

	/** By the press, as the controls beside it: after one tap has taken it away, Chromium gives the next no click. A drag does nothing. */
	const press = (e: PointerEvent) => e.button === 0 && jog(e, { tapped: toNow, drag: () => {} });
	/** A finger's click would land on what is under the button, gone by then. Listened to by hand: Svelte's own goes with the button, before the `touchend`. */
	const noClick = (el: HTMLElement) => el.addEventListener('touchend', (e) => e.preventDefault());
	const ahead = $derived(+($wholeDay ?? $pointed?.at ?? 0) > +$now);
</script>

{#if $pills.some(onClock)}
	<button type="button" data-now-button title="back to now" {@attach (el) => void noClick(el)} onmousedown={(e) => e.preventDefault()} onpointerdown={press} onclick={(e) => e.detail === 0 && toNow()}>{ahead ? '← now' : 'now →'}</button>
{/if}

<style>
	/* The nowview's now (NowviewWidget.svelte). */
	button {
		position: relative;
		padding: 3px 5px;
		border: none;
		border-radius: 4px;
		background: #ffcc00;
		color: #000000;
		font: inherit;
		font-size: 0.7rem;
		font-weight: 600;
		line-height: 1.2;
		letter-spacing: -0.03em;
		white-space: nowrap;
		cursor: pointer;
		touch-action: manipulation;
	}

	/* Between a phone's controls it is as narrow as its word, the arrow on a line of its own. */
	@media (max-width: 720px) {
		button {
			inline-size: min-content;
			padding: 1px 2px;
			line-height: 1;
			white-space: normal;
		}
	}

	/* Touched 44px tall, as the controls beside it are (Bubble.svelte). */
	button::before {
		content: '';
		position: absolute;
		inset: calc(50% - 22px) -2px;
	}
</style>
