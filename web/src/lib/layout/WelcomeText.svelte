<!--
	Home (da_2gugwb0d), the welcome widget's body. vividn's design session,
	2026-12-11: the input bar's «datum», the database's name with its clock,
	«much bigger, directly in the middle», its ▾ in a button's outline so it
	reads as the database chooser it is (Brand.svelte, the same chooser; it
	flies to the bar and back, #lib/homeName.ts); then «dividing the home
	screen into big clickable sections each with their own icon», «start
	tracking ->» filled, on the right, in the middle. The closing lines (local
	first, open source) stay small at the foot.

	Help's front page was these words until then; it has its own now
	(HelpWidget.svelte), so Home's sections are Home's alone.

	In the tutorial's database it is the tutorial's Home, its first tab
	(da_26ge15ui, vividn, 2026-12-14: «rename intro to be "home" … just like
	datum show the db picker … a "back to datum" button where the tutorial
	button was»): «Back to datum» leaves it for the database this tab came
	from, each of `TUTORIAL_SECTIONS` is a button where «Start tracking» is,
	and «Reset the tutorial» starts it again (`resetTutorial`, shell.ts).
-->
<script lang="ts">
	import { browser } from '$app/env';
	import Brand from '#lib/Brand.svelte';
	import Sheet from '#lib/Sheet.svelte';
	import { account } from '#lib/account.ts';
	import { act } from '#lib/act.ts';
	import { clockSecondsLabel, now } from '#lib/clock.ts';
	import { colorOf, currentDb } from '#lib/database.ts';
	import { openField } from '#lib/fieldWidget.ts';
	import { leaveTutorial } from '#lib/tour.ts';
	import { openTutorial } from '#lib/tutorial.ts';
	import { TUTORIAL_DB, TUTORIAL_SECTIONS } from './defaults.js';
	import AiSheet from './AiSheet.svelte';
	import { open, openPlace, resetTutorial } from './shell.js';

	const REPO = 'https://github.com/vividn/datum';
	const db = browser ? currentDb() : '';
	const inTutorial = db === TUTORIAL_DB;
	let ai = $state(false);
	let why = $state(false);
	/** Each section's line describes it to a reader of names alone; a page may hold two Homes. */
	const uid = $props.id();
	/** The tutorial's cap is drawn in the tutorial database's own accent (vividn, 2026-12-14). */
	const tutorial = colorOf(TUTORIAL_DB);

	/** Each section's icon, a 24-unit stroke drawing, by what it opens. */
	const ICON: Record<string, string> = {
		tutorial: 'M2 9l10-5 10 5-10 5zM6 11v5c0 1.5 2.7 3 6 3s6-1.5 6-3v-5M22 9v6',
		docs: 'M4 5a2 2 0 0 1 2-2h13v16H6a2 2 0 0 0-2 2zM4 21V5M8 7h7',
		ai: 'M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8zM19 16l.8 2.2L22 19l-2.2.8L19 22l-.8-2.2L16 19l2.2-.8z',
		account: 'M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4 21a8 8 0 0 1 16 0z',
		setup: 'M4 12h16M14 6l6 6-6 6',
		leave: 'M20 12H4M10 6l-6 6 6 6',
		reset: 'M4 12a8 8 0 1 0 2.3-5.7M4 4v4h4',
		why: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM9.5 9.5a2.5 2.5 0 1 1 3.5 2.3c-.6.3-1 .9-1 1.6V14M12 17.5v.5'
	};

	let resetting = $state(false);
	/** Why the last reset failed, said under the sections: a refusal before any command runs shows nowhere else (da-uzyih.4913). */
	let failed = $state('');
	const reset = (): void => {
		resetting = true;
		failed = '';
		resetTutorial()
			.catch((e) => (failed = e instanceof Error ? e.message : String(e)))
			.finally(() => (resetting = false));
	};

	type Section = { open: string; title: string; line?: string; filled?: boolean; main?: boolean; run: () => void };

	/**
	 * The sections, row by row: «Integrate with AI» is the modal it was since da-rlxux (vividn, 2026-10-21: «It should
	 * be clear on the front page of datum.day that you can point your agent there»); Account & Sync opens the Sync
	 * tab (da_k4l1qvkr), its icon filled once signed in («for now it can just say signed in until the usernames are ready»).
	 */
	const sections: Section[] = $derived(
		inTutorial
			? [
					{ open: 'leave', title: 'Back to datum', line: 'Your own data', run: leaveTutorial },
					...TUTORIAL_SECTIONS.map((s) => ({ open: s.opens, title: s.title, main: true, run: () => void open(s.opens) })),
					{ open: 'reset', title: 'Reset the tutorial', line: 'Start again', run: reset }
				]
			: [
					{ open: 'tutorial', title: 'Tutorial', line: 'Learn by playing', run: openTutorial },
					{ open: 'account', title: 'Account & Sync', line: $account ? 'Signed in' : 'Sign in to sync between devices', filled: !!$account, run: () => void open('sync') },
					{ open: 'docs', title: 'Docs', line: 'Read how it works', run: () => void openPlace('docs') },
					{ open: 'setup', title: 'Start tracking', main: true, run: () => void openField() },
					{ open: 'ai', title: 'Integrate with AI', line: 'Let an agent help', run: () => void (ai = true) },
					{ open: 'why', title: 'Why track?', line: 'What it gives you', run: () => void (why = true) }
				]
	);
</script>

<div class="home selectable">
	<div class="name">
		<Brand where="home" />
		<span class="clock">{clockSecondsLabel($now)}</span>
		<p class="motto">
			{inTutorial ? 'Learn datum by playing. Nothing you log here reaches your own data, and it never syncs.' : 'Record your life, cultivate awareness, and confront the truth.'}
		</p>
	</div>
	<!-- Row by row, two abreast at every width, «start tracking» on the right in the middle. -->
	<nav class="sections" aria-label="home">
		{#each sections as s (s.open)}
			<!-- Each opens something, and wears the `›` that says so, but the main one, Start tracking: its arrow says it, with no line under its name. Reset runs. -->
			<button type="button" class="command" data-open={s.open} aria-label={s.title} aria-describedby={s.line ? `${uid}-${s.open}` : undefined} class:track={s.main} use:act={s.main ? undefined : s.open === 'reset' ? 'run' : 'open'} disabled={s.open === 'reset' && resetting} onclick={s.run}>
				<svg viewBox="0 0 24 24" aria-hidden="true" class:filled={s.filled} class:own={s.open === 'tutorial'} style:--hue={s.open === 'tutorial' ? tutorial.hue : undefined} style:--sat={s.open === 'tutorial' ? tutorial.sat : undefined}><path d={ICON[s.main ? 'setup' : s.open]} /></svg><b
					>{s.title}</b
				>{#if s.line}<span id="{uid}-{s.open}">{s.line}</span>{/if}
			</button>
		{/each}
	</nav>
	{#if failed}<p class="error" role="alert">The tutorial was not reset: {failed}</p>{/if}
	{#if !inTutorial}
	<footer>
		<p>Local first. You own your data. Seamless sync between your devices. No one else sees or can access your data.</p>
		<p>Datum is open source! (AGPL-3.0): <a href={REPO} target="_blank" rel="noopener">github.com/vividn/datum</a></p>
	</footer>
	{/if}
</div>
<AiSheet {db} bind:open={ai} />
<Sheet title="Why track?" bind:open={why} data-why>
	<p>Data are the path to truth. Memory by itself is error-prone. It keeps what stood out and smooths over the rest. It also degrades over time, and is heavily influenced by biases and how you feel right now. Instead, by logging things as they happen, you maintain a record that persists. Later, in review, you can understand where the time goes, how things <i>actually</i> were, and the patterns that drive your life.</p>
	<p>Beyond just the data, however, is the practice. The act of actively tracking data trains you to pay attention, which builds understanding and acceptance. Develop this practice of noticing and tracking, and what follows is mindful insight ~ both in this moment and long after it.</p>
	<p>Datum is a power tool for collecting and analyzing your life data. Track anything you care about, at whatever level of detail suits you: a cup of coffee in the morning, or caffeine to the milligram. Hours spent in the office, or the projects you were working on to the minute. Your day rated 1 to 5, or an hourly palette of emotions that color your world. The choice and the data stay yours.</p>
</Sheet>

<style>
	.home {
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 1rem;
		min-height: 100%;
		padding: 0.75rem 0;
		box-sizing: border-box;
		color: var(--ink);
		line-height: 1.35;
	}

	/* A size container, so the big name is a share of the pane's width, as the bar's is of its block. */
	.name {
		container-type: inline-size;
		inline-size: 100%;
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 0.3rem;
		max-width: 100%;
	}

	/* Under the name, over the motto, half again the text's size (vividn, 2026-12-14: «below the db/title»). */
	.clock {
		font-size: 1.5em;
		color: var(--ink);
		font-variant-numeric: tabular-nums;
	}

	.motto {
		margin: 0.4rem 0 0;
		text-align: center;
	}

	.sections {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: 0.6rem;
		inline-size: min(100%, 34rem);
	}

	/* The icon, its name over its line, and the `›` an opener wears (app.css) at the end. */
	.sections button {
		display: grid;
		grid-template-columns: auto 1fr auto;
		column-gap: 0.6rem;
		align-content: center;
		align-items: center;
		min-height: 4rem;
		padding: 0.5rem 0.6rem;
		text-align: start;
		white-space: normal;
		border-color: var(--accent);
		border-radius: 10px;
		color: var(--ink-bright);
	}
	.sections button::after {
		grid-area: 1 / 3 / 3;
	}
	.sections b,
	.sections span {
		grid-column: 2;
	}
	.sections svg {
		grid-area: 1 / 1 / 3;
		inline-size: 1.6rem;
		block-size: 1.6rem;
		fill: none;
		stroke: var(--accent);
		stroke-width: 1.6;
		stroke-linecap: round;
		stroke-linejoin: round;
	}
	/* Its database's accent, app.css's `--accent` over the `--hue` and `--sat` set on it. */
	.sections svg.own {
		stroke: hsl(var(--hue) calc(100% * max(var(--sat), 0.6)) 74.3%);
	}
	.sections svg.filled {
		fill: var(--accent);
	}
	.sections span {
		font-size: 0.75rem;
		color: var(--ink);
	}

	/* Filled, where its siblings are outlined: what to do first. */
	.sections .track {
		background: var(--accent);
		color: var(--page);
	}
	.sections .track span {
		color: var(--page);
	}
	.sections .track svg {
		stroke: var(--page);
	}
	.sections .track:hover:not(:disabled),
	.sections .track:focus-visible {
		background: var(--accent-bright);
	}

	footer {
		inline-size: min(100%, 34rem);
		font-size: 0.75rem;
		opacity: 0.8;
		text-align: center;
	}
	footer p {
		margin: 0 0 0.3rem;
	}

	a {
		color: var(--accent-bright);
	}

	/* Closer on a phone, whose first screen holds it all over the rough patch (da_su5inevc). */
	@media (max-width: 720px) {
		.home {
			gap: 0.5rem;
			padding-block: 0.25rem;
		}

		.sections {
			gap: 0.4rem;
		}
	}

	/* A line of words, so the bar's lighter red rather than `--error` (RootBar.svelte). */
	.error {
		margin: 0;
		color: #ff7b7b;
	}
</style>
