<!--
	«Integrate with AI» (da-rlxux, da-ozti7): the modal the welcome opens, and
	the Sync widget's button under its grid (da_jo4qko08), one component so
	the two never drift. Its code is made with #lib/layout/AgentForm.svelte
	(da-f7orx). vividn, 2026-12-07: «The integrate with AI button is already
	implemented». It opens on its two sections' buttons, one shown at a time
	with a way back to them (da_lbzk9v11).
-->
<script lang="ts">
	import { tick } from 'svelte';
	import { act } from '#lib/act.ts';
	import { focusLine } from '#lib/bar.ts';
	import { labelCheckArgv, renameArgv } from '#lib/calls.ts';
	import { deviceName } from '#lib/clientId.ts';
	import Copyable from '#lib/Copyable.svelte';
	import { cliError } from '#lib/run.ts';
	import Sheet from '#lib/Sheet.svelte';
	import { suggestedLabel } from '#lib/sync.ts';
	import { newInvite, readSync, syncAct } from '#lib/syncView.ts';
	import AgentForm from './AgentForm.svelte';
	import { open as openLayout } from './shell.js';

	let { db, open = $bindable(false), ondone }: { db: string; open?: boolean; ondone?: () => void } = $props();

	/**
	 * The two sections, picked first by a button each, an icon over its title (da_lbzk9v11, vividn, 2026-12-14: «first
	 * be two buttons side by side for the two sections, each with their own icon»): stroked paths on a 48×48 box.
	 */
	const SECTIONS = {
		help: {
			title: 'AI helps with your data',
			// A robot's head, a lightbulb lit over it.
			icon: 'M16 22h16a4 4 0 0 1 4 4v12a4 4 0 0 1-4 4H16a4 4 0 0 1-4-4V26a4 4 0 0 1 4-4zM17 31a2 2 0 1 0 4 0 2 2 0 1 0-4 0M27 31a2 2 0 1 0 4 0 2 2 0 1 0-4 0M20 37h8M12 29h-2v6h2M36 29h2v6h-2M21 16a6.3 6.3 0 1 1 6 0v2h-6zM22 20h4M24 20v2M14 10h2M32 10h2M16.5 3.5 18 5M31.5 3.5 30 5'
		},
		self: {
			title: 'AI collects data on itself',
			// A robot sitting cross-legged, eyes closed, a clock behind its head for a halo.
			icon: 'M19 19.1A9.5 9.5 0 1 1 29 19.1M24 11V5.5M24 11l-4-2.5M24 2.5V4M14.5 11H16M33.5 11H32M21 13h6a2 2 0 0 1 2 2v4a2 2 0 0 1-2 2h-6a2 2 0 0 1-2-2v-4a2 2 0 0 1 2-2zM21 17.5q1 1 2 0M25 17.5q1 1 2 0M24 21v2M20 23h8l1 9h-10zM20 24.5 15 30l4 4M28 24.5 33 30l-4 4M9 40c3-6 12-7 15-4 3-3 12-2 15 4z'
		}
	} as const;

	/** The section open, or none: the two buttons. */
	let section = $state<keyof typeof SECTIONS | null>(null);

	/**
	 * Short: /agents.md does the teaching (da-ozti7). Its whole URL, since an assistant given only «datum.day»
	 * searched for it and found other Datums (da_cfuogjoe).
	 */
	const READ = 'First read all of https://datum.day/agents.md: it has what you need.';
	const HELP = `Please help me collect and analyze data on myself using datum.day. ${READ}`;
	const SELF = `Please start collecting data on yourself using datum.day, and share it with me. ${READ}`;

	/** To the prompt, for what the AI hands over (da_cfuogjoe): Home has none (da_3lfcvrct), and Collect does. */
	async function toPrompt(): Promise<void> {
		open = false;
		await openLayout('collect');
		await tick();
		focusLine();
	}

	/** A code button pressed (da-f7orx, da-ozti7): whether the database is in a sync chain, and the kind of code. */
	let agent = $state<{ chained: boolean; write: boolean } | null>(null);

	/** Why no code can be made: the database's sync state could not be read, so whether it has a chain is not known (da_a4w01ldx). */
	let failure = $state('');

	const generate = async (write: boolean) => {
		const [d] = await readSync([db]);
		failure = d.unread ? `Couldn’t read ${db}’s sync state: ${d.unread}` : '';
		if (failure) return;
		agent = { chained: !!d.chain, write };
	};

	/**
	 * An agent's code needs a chain: a database in none starts one, as it is
	 * first shared, with the name kept in the sync settings (da-5wlnr, da-yts41). Only an invite
	 * starts one, and this one is never shown, so it admits no one: a
	 * reader's, so a secret recovered would admit no more (da-ca5r3).
	 */
	async function chain(): Promise<void> {
		if (!agent || agent.chained) return;
		const ok = async (argv: string[]) => {
			const r = await syncAct(db, argv);
			if (r.code !== 0) throw cliError(r.stderr);
		};
		const name = deviceName();
		const named = name && name !== suggestedLabel(db) ? name : undefined;
		if (named) await ok(labelCheckArgv(named));
		await newInvite(db, true);
		// Started, whatever the rename does: a retry makes no second invite.
		agent.chained = true;
		if (named) await ok(renameArgv(named));
	}
</script>

<Sheet title="Integrate with AI" bind:open onclose={() => ((agent = null), (section = null), (failure = ''))} data-ai>
	{#if !section}
		<div class="pick">
			{#each Object.entries(SECTIONS) as [key, { title, icon }] (key)}
				<button type="button" class="command" use:act={'show'} onclick={() => (section = key as keyof typeof SECTIONS)}>
					<svg viewBox="0 0 48 48" width="64" height="64" aria-hidden="true"><path d={icon} /></svg>
					<span>{title}</span>
				</button>
			{/each}
		</div>
	{:else}
		<button type="button" class="command back" use:act={'show'} onclick={() => ((agent = null), (section = null), (failure = ''))}>‹ back</button>
		<h2>{SECTIONS[section].title}</h2>
	{/if}
	{#if section === 'help'}
		<p>An AI can help you get set up, analyze your data, or build connectors to other data sources.</p>
		<Copyable text={HELP} label="Copy the prompt" />
		<p>If it gives you commands, paste them into the empty row at the bottom of Collect:</p>
		<p><button type="button" class="command" use:act={'open'} onclick={toPrompt}>Open Collect</button></p>
		<p>And give them a code to access your data:</p>
		{#if agent}
			{#if !agent.chained}<p class="quiet">This database syncs with nothing yet: making a code starts its sync chain first, as sharing it would.</p>{/if}
			<AgentForm {db} write={agent.write} before={chain} {ondone} onclose={() => (agent = null)} />
		{:else}
			<p>
				<button type="button" class="command" use:act={'show'} onclick={() => generate(false)}>AI read-only code</button>
				<button type="button" class="command" use:act={'show'} onclick={() => generate(true)}>AI read/write code</button>
			</p>
			{#if failure}<p class="failure selectable" role="alert">{failure}</p>{/if}
		{/if}
	{:else if section === 'self'}
		<p>AI agents love collecting data on themselves too!</p>
		<Copyable text={SELF} label="Copy the prompt" />
	{/if}
</Sheet>

<style>
	p {
		margin: 0 0 0.5rem;
	}
	/* Two large buttons side by side, stacked where both do not fit; each an icon over its title. */
	.pick {
		display: flex;
		flex-wrap: wrap;
		gap: 0.8rem;
	}
	.pick button {
		flex: 1 1 9rem;
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 0.5rem;
		padding: 1rem 0.6rem;
		font-size: 0.95rem;
		white-space: normal;
	}
	/* Home's line icons' weight on the screen: 1.8 on 24 drawn at 22px is 1.65px, so 1.24 on 48 drawn at 64. */
	.pick svg {
		fill: none;
		stroke: currentColor;
		stroke-width: 1.24;
		stroke-linecap: round;
		stroke-linejoin: round;
	}
	.back {
		margin: 0 0 0.6rem;
	}
	h2 {
		margin: 0 0 0.4rem;
		color: var(--ink-bright);
		font-size: 1em;
	}
	.failure {
		color: var(--error);
	}
	.quiet {
		color: var(--quiet);
	}
	button.command {
		border-color: var(--accent);
		color: var(--ink-bright);
	}
</style>
