<!--
	«Integrate with AI» (da-rlxux, da-ozti7): the modal the welcome opens, and
	the Sync widget's button under its grid (da_jo4qko08), one component so
	the two never drift. Its code is made with #lib/layout/AgentForm.svelte
	(da-f7orx). vividn, 2026-12-07: «The integrate with AI button is already
	implemented».
-->
<script lang="ts">
	import { act } from '#lib/act.ts';
	import { labelCheckArgv, renameArgv } from '#lib/calls.ts';
	import { deviceName } from '#lib/clientId.ts';
	import Copyable from '#lib/Copyable.svelte';
	import { cliError } from '#lib/run.ts';
	import Sheet from '#lib/Sheet.svelte';
	import { suggestedLabel } from '#lib/sync.ts';
	import { newInvite, readSync, syncAct } from '#lib/syncView.ts';
	import AgentForm from './AgentForm.svelte';

	let { db, open = $bindable(false), ondone }: { db: string; open?: boolean; ondone?: () => void } = $props();

	/** Short: datum.day's head points an agent at /agents.md, which does the teaching (da-ozti7). */
	const HELP = 'Please help me collect and analyze data on myself using datum.day';
	const SELF = 'Please start collecting data on yourself using datum.day, and share it with me';

	/** A code button pressed (da-f7orx, da-ozti7): whether the database is in a sync chain, and the kind of code. */
	let agent = $state<{ chained: boolean; write: boolean } | null>(null);

	const generate = async (write: boolean) => {
		const [d] = await readSync([db]);
		agent = { chained: !!d?.chain, write };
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

<Sheet title="Integrate with AI" bind:open onclose={() => (agent = null)} data-ai>
	<!-- Two sections, each a small header, space and a line between them (da-2bhpz, vividn, 2026-12-07: «they kind
	     of bleed together right now»). -->
	<h2>AI helps with your data</h2>
	<p>An AI can help you get set up, analyze your data, or build connectors to other data sources.</p>
	<Copyable text={HELP} label="Copy the prompt" />
	<p>And give them a code to access your data:</p>
	{#if agent}
		{#if !agent.chained}<p class="quiet">This database syncs with nothing yet: making a code starts its sync chain first, as sharing it would.</p>{/if}
		<AgentForm {db} write={agent.write} before={chain} {ondone} onclose={() => (agent = null)} />
	{:else}
		<p>
			<button type="button" class="command" use:act={'show'} onclick={() => generate(false)}>AI read-only code</button>
			<button type="button" class="command" use:act={'show'} onclick={() => generate(true)}>AI read/write code</button>
		</p>
	{/if}
	<hr />
	<h2>AI collects data on itself</h2>
	<p>AI agents love collecting data on themselves too!</p>
	<Copyable text={SELF} label="Copy the prompt" />
</Sheet>

<style>
	p {
		margin: 0 0 0.5rem;
	}
	/* Two sections: a small header each, a line between. */
	h2 {
		margin: 0 0 0.4rem;
		color: var(--ink-bright);
		font-size: 1em;
	}
	hr {
		margin: 1.2rem 0 0.9rem;
		border: none;
		border-top: 1px solid var(--rule);
	}
	.quiet {
		color: var(--quiet);
	}
	button.command {
		border-color: var(--accent);
		color: var(--ink-bright);
	}
</style>
