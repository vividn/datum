<!--
	NOW, the one button in the bar, between the time and the dur controls while a time is chosen (da_zceqyelw), and in the
	middle of the clock's time section (TimePicker.svelte), where the bar's is hidden: a tap clears the time. vividn,
	2026-12-28: «a yellow now button appears between time and dur controls when a time is entered in». Its arrow went on
	2026-12-29 (da_vlk3aa3y): the word alone, a little bigger, the same in both places. `--now` is its size.
-->
<script lang="ts">
	import { act } from './act.js';
	import { onClock, pills, toNow } from './bar.js';
	import { jog } from './when.js';

	/** By the press, as the controls beside it: after one tap has taken it away, Chromium gives the next no click. A drag does nothing. */
	const press = (e: PointerEvent) => e.button === 0 && jog(e, { tapped: toNow, drag: () => {} });
	/** A finger's click would land on what is under the button, gone by then. Listened to by hand: Svelte's own goes with the button, before the `touchend`. */
	const noClick = (el: HTMLElement) => el.addEventListener('touchend', (e) => e.preventDefault());
</script>

<button type="button" data-now-button use:act={'fill'} disabled={!$pills.some(onClock)} title="back to now" {@attach (el) => void noClick(el)} onmousedown={(e) => e.preventDefault()} onpointerdown={press} onclick={(e) => e.detail === 0 && toNow()}>now</button>

<style>
	/* The nowview's now (NowviewWidget.svelte). */
	button {
		position: relative;
		flex: none;
		box-sizing: border-box;
		inline-size: var(--now, 34px);
		block-size: var(--now, 34px);
		padding: 0;
		border: 1px solid #ffcc00;
		border-radius: 50%;
		background: #ffcc00;
		color: #000000;
		font: inherit;
		font-size: calc(var(--now, 34px) * 0.4);
		font-weight: 600;
		line-height: 1;
		letter-spacing: -0.03em;
		white-space: nowrap;
		pointer-events: auto;
		cursor: pointer;
		touch-action: manipulation;
	}

	button:disabled {
		opacity: 0.4;
		cursor: default;
	}

	/* Touched 44px tall, as the controls beside it are (Bubble.svelte). */
	button::before {
		content: '';
		position: absolute;
		inset: min(0px, calc(50% - 22px)) 0;
	}
</style>
