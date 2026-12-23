<!--
	THE DUR BUBBLE (da_soo21fn6), right of the clock, is the length pill and `-m`, which the input bar then leaves out.
	vividn, 2026-12-22: «if the currently selected field already is a MOMENT, then maybe this just always says MOMENT …
	if the currently selected field is a on/off or change, then it can show a right arrow when not interacted with to
	indicate that the change starts and continues, but tapping it changes it to MOMENT or dragging it sets a duration. /
	if no field is selected, then it should say dur, and tapping it switches to moment.»
-->
<script lang="ts">
	import Bubble from './Bubble.svelte';
	import LengthArrow from './LengthArrow.svelte';
	import { pills, removePill } from './bar.js';
	import { MOMENT_ID, setMoment } from './CollectWhen.svelte';
	import { argumentsOf, isLength } from './commands.js';
	import { cursor, lengthArg } from './cursor.js';
	import { fields } from './layout/engine.js';

	const field = $derived(argumentsOf($pills).find((p) => p.kind === 'field')?.text);
	const kind = $derived($fields.find((b) => b.field === field)?.shape.kind);
	const span = $derived($pills.find((p) => p.kind === 'dur'));
	/** As Collect's dur says it: a range's two edges (`start_time=`) as the length between them. */
	const length = $derived(span && (isLength(span) || !$cursor?.span ? span.text.replace(/^dur=/, '') : lengthArg($cursor.span)));
	/** A MOMENT field's is fixed, but for a length already set, which a tap can still dismiss. */
	const fixed = $derived(kind === 'moment' && !span);
	const pill = $derived(fixed ? undefined : (span ?? $pills.find((p) => p.id === MOMENT_ID)));
	const runsOn = $derived(kind === 'on/off' || kind === 'change');
</script>

<Bubble
	data-dur-bubble
	which="dur"
	{pill}
	tap={() => (pill ? removePill(pill.id) : setMoment(true))}
	disabled={fixed}
	data-help="How long what a command logs lasts. Tap it for a moment, with no length; drag it left for a length that ends at the time, right for one that starts there. An arrow says it starts and goes on. A tap on what is chosen takes it off; hold it to lock it for the commands after too."
	title={pill?.text ?? (fixed ? 'a moment has no length' : 'tap for a moment, drag for a length')}
	aria-label={fixed ? undefined : runsOn ? 'no length: it goes on' : 'duration'}
	><span class="said"
		>{#if span}<LengthArrow ahead={length?.startsWith('+')} />{length}{:else if fixed || pill}MOMENT{:else if runsOn}<LengthArrow ahead />{:else}dur{/if}</span
	></Bubble
>

<style>
	.said {
		position: relative;
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 0.2em;
		min-block-size: 1lh;
	}

	/* The other drag mark, as the clock's (TimeBubble.svelte). */
	:global(.set) > .said::before {
		position: absolute;
		inset-inline-start: -0.65em;
		opacity: 0.6;
		content: '‹';
	}
</style>
