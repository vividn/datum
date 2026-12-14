<!--
	The tutorial's own widget (da-6cvrd), one per lesson tab: the lesson's
	game in its box and its fields (da-uzyih.4864). What a game
	logs stays: its box's Reset ends the game's states and deletes
	nothing.

	The first lesson, Home, is datum's Home widget in the tutorial's database
	(WelcomeText.svelte, da_26ge15ui), which this kind still draws for a tab saved
	before, whose lesson was the Introduction. Each other lesson ends on a button
	to the next (da-uzyih.4892), but the last.

	A lesson with no fields is a page of text, with nothing to start over.

	A game's tab is five panes, taller than the screen (da-zb1dr), its
	words `text` widgets holding each lesson's markdown (da-s80xg,
	`withNowview` in defaults.ts); the game (GameWidget.svelte, da-2chdp),
	which this kind still draws for a lesson with fields and no part, as a
	tab saved before that kind did; and the collect widget filtered to its
	fields (da-2s9im), which this kind still draws for `part: 'fields'`, as a
	tab saved before did, as it draws a lesson's words for `part: 'about'` and
	`'discuss'` (`lessonText`), a tab a reader saved before shadowing the
	shipped one. The game scores what is logged, whatever logged it
	(`roundOf`).
-->
<script lang="ts">
	import { act } from '#lib/act.ts';
	import Pane from '#lib/Pane.svelte';
	import { lessonNamed } from '#lib/tutorial.ts';
	import { LESSONS, lessonText } from './defaults.js';
	import { open } from './shell.js';
	import GameWidget from './GameWidget.svelte';
	import CollectPane from './CollectPane.svelte';
	import TextWidget from './TextWidget.svelte';
	import WelcomeText from './WelcomeText.svelte';

	let { settings = {} }: { settings?: Record<string, unknown> } = $props();

	const lesson = $derived(lessonNamed(settings.lesson) ?? LESSONS[0]);
	const next = $derived(LESSONS[LESSONS.indexOf(lesson) + 1]);

	/** A game's pane: its fields, its words as a tab saved before had them, or the game itself. */
	const part = $derived(lesson.fields.length ? settings.part : undefined);
</script>

{#if lesson.fields.length && !part}
	<GameWidget {settings} />
{:else if part === 'about' || part === 'discuss'}
	<TextWidget text={lessonText(lesson, part)} />
{:else if lesson === LESSONS[0]}
	<WelcomeText />
{:else}
<Pane title={lesson.title}>
	<div class="tutorial" class:fill={part === 'fields'}>
		{#if part === 'fields'}
			<CollectPane only={lesson.fields} showIgnored />
		{:else if !lesson.fields.length}
			<h1>{lesson.title}</h1>
			{#if lesson.name === 'input-bar'}
				<p>It rests at the bottom of the screen, always there. Everything datum does, you can type into it:</p>
				<ul>
					<li>log data: <code>coffee</code>, or an alias of your own</li>
					<li>manage your databases: sync, backups, <code>db</code></li>
					<li>get help: <code>help</code>, or <code>help</code> and a topic</li>
				</ul>
				<p>
					Every tap shows the command it ran, so the bar teaches you as you go. Swipe up on it for the history and each
					command's full output.
				</p>
			{:else if lesson.name === 'tabs'}
				<p>Tabs run along a bar, at the foot of a phone and down the side of a wider screen; each is a page of widgets. In layout mode you can rearrange a page or build your own.</p>
				<ul>
					<li>Move a tab: drag it. On a phone, hold it first.</li>
					<li>Open a widget, or a tab you closed: More, the bar's last.</li>
					<li>Change a page: hold its tab, or right-click it, for modify mode.</li>
					<li>In modify mode a pane's name splits, changes or closes it.</li>
					<li>Leave by the tab's ✓, which applies, or its ↺, which resets; Save in its menu reaches every device.</li>
				</ul>
			{/if}
		{/if}
		{#if next && !part}
			<button type="button" class="command next" use:act={'open'} onclick={() => void open(next.name)}
				>Next: {next.title}</button
			>
		{/if}
	</div>
</Pane>
{/if}

<style>
	/* Clear of the frame's name over the pane's top edge: the game is the first thing under it. */
	.tutorial {
		max-inline-size: 34rem;
		padding-block-start: 0.5rem;
		line-height: 1.45;
	}

	/* A game's fields take their pane's height and no more, so they are wholly in sight (da-uzyih.4908): its
	   parts are sized from it (`cqb`). */
	.fill {
		box-sizing: border-box;
		block-size: 100%;
		container-type: size;
	}

	h1 {
		margin: 0 0 0.3rem;
		color: var(--ink-bright);
		font-size: 1.4rem;
	}

	code {
		color: var(--ink-bright);
	}

	ul {
		padding-inline-start: 1.4rem;
	}

	button.command {
		border-color: var(--accent);
		color: var(--ink-bright);
	}

	button.next {
		margin-block: 0.8rem 0.5rem;
	}
</style>
