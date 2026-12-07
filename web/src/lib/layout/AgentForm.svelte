<!--
	«Add agent» (da-bdyor): the form an agent's code is chosen in, and the code
	it makes, with what the code lets the agent do and until when (da-4cw3v).
	One component for the Sync widget and the welcome's «Integrate with AI»
	modal (da-f7orx), so the two never drift: `before` is the modal's chain,
	started where there is none, as a first share starts one. The modal's two
	buttons say the kind of code, `write` (da-ozti7): read-only has no write
	line and no «write only»; unset, the Sync widget's, it offers both.
-->
<script lang="ts">
	import { act } from '#lib/act.ts';
	import { agentArgv, fieldsArgv, type AgentAsk, type AgentCode } from '#lib/calls.ts';
	import { cliError, run } from '#lib/run.ts';
	import { syncOffer } from '#lib/sync.ts';
	import { syncAct } from '#lib/syncView.ts';

	let {
		db,
		disabled = false,
		write,
		before,
		ondone,
		onclose
	}: {
		db: string;
		disabled?: boolean;
		/** The kind of code it makes: read/write, read-only, or either where unset. */
		write?: boolean;
		/** Run before the code is made. */
		before?: () => Promise<void>;
		/** An attempt ended, made or failed. */
		ondone?: () => void;
		/** Cancel, or Done once the code is copied. */
		onclose?: () => void;
	} = $props();

	/** How far back «recent» reads, as `--window` reads it (da-9ov2k, vividn, 2026-12-01). */
	const RECENT: Record<string, string> = { '1d': '1 day', '7d': '1 week', '30d': '30 days', '60d': '60 days', '90d': '90 days', custom: 'custom…' };

	const ask = $state<Required<Omit<AgentAsk, 'write' | 'fields' | 'anyEntry'>>>({ level: 'full', window: '1d', expires: '90d', label: 'agent' });
	/** The expiry typed when «after…» is chosen, as `--expires` reads it (da-4cw3v). */
	let own = $state('');
	/** The window typed when «custom…» is chosen. */
	let ownWindow = $state('');
	/** Where it writes, what it may change and delete: its own entries, or any, the person's grant (da-10145). */
	let changes = $state<'own' | 'any'>('own');
	/** The fields it reads, or at «write only» writes: none chosen, all of them. */
	let chosen = $state<string[]>([]);
	/** This database's fields, read as the filter first opens; why they could not be, if not. */
	let listed = $state<string[] | null>(null);
	let unlisted = $state('');
	let filtering = $state(false);
	const fieldsWord = $derived(chosen.length === 0 ? 'all fields' : chosen.length <= 2 ? chosen.join(', ') : `${chosen.length} fields`);

	async function filter(): Promise<void> {
		filtering = !filtering;
		if (!filtering || listed) return;
		unlisted = '';
		const r = await run(['--db', db, ...fieldsArgv()]);
		if (r.code === 0) listed = (JSON.parse(r.stdout) as { field: string }[]).map((f) => f.field);
		else unlisted = cliError(r.stderr).message;
	}
	let made = $state<{ label: string; code: string; until: string | null; can: string } | null>(null);
	let busy = $state(false);
	let failure = $state('');
	let copied = $state('');

	/** What the code lets the agent do: its role, and what it reads and writes. */
	function can(a: AgentCode, window: string): string {
		const of = a.fields?.length ? a.fields.join(', ') : null;
		const reads = a.level === 'full' ? (of ? `only ${of}` : 'everything') : a.level === 'light' ? `the last ${RECENT[window] ?? window} of ${of ?? 'every field'} and field setups` : 'nothing';
		const writes = a.role === 'reader' ? 'nothing' : of ? `only ${of}` : a.level === 'write' ? 'entries in any field' : 'entries';
		const changes = a.role === 'reader' ? '' : a.any_entry ? ' It may change and delete any entry it writes, yours too.' : ' It changes and deletes only the entries it made.';
		return `A ${a.role === 'reader' ? 'reader' : 'writer'}: it reads ${reads} and writes ${writes}.${changes}`;
	}

	/** The code, writing where `write` and the level lets it: the button pressed says which (da-de9rp). */
	async function make(write: boolean): Promise<void> {
		busy = true;
		failure = copied = '';
		try {
			await before?.();
			const expires = (ask.expires === 'custom' ? own.trim() : ask.expires) || undefined;
			const window = ask.window === 'custom' ? ownWindow.trim() : ask.window;
			const fields = chosen.join(',');
			const r = await syncAct(db, agentArgv({ ...ask, window, fields, write, anyEntry: write && changes === 'any', expires, label: ask.label.trim() || undefined }));
			if (r.code !== 0) throw cliError(r.stderr);
			const a: AgentCode = JSON.parse(r.stdout.split('\n')[0]);
			const ticket = await syncOffer(db, { secret: a.secret, expires: a.expires ?? '', id: '', role: a.role, agent: a.agent });
			const until = a.expires ? new Date(a.expires).toLocaleDateString([], { dateStyle: 'medium' }) : null;
			made = { label: a.agent, code: `datum-agent:${ticket}`, until, can: can(a, window) };
		} catch (e) {
			failure = (e as Error).message;
		} finally {
			busy = false;
			ondone?.();
		}
	}

	const copy = (what: string, text: string) =>
		(navigator.clipboard?.writeText(text) ?? Promise.reject()).then(
			() => (copied = `Copied the ${what}.`),
			() => (copied = `This browser did not let the page copy the ${what}.`)
		);
</script>

{#if made}
	<section class="card agentcode" data-db={db}>
		<p class="head">Code for {made.label}: the agent runs <code>datum sync restore '…'</code> with it.</p>
		<p class="head">
			<span class="can">{made.can}</span>
			{#if made.until}Anyone with it is this agent until {made.until}; Remove in Sync revokes it.{:else}Anyone with it is this agent until you Remove it in Sync.{/if}
		</p>
		<code class="code ticket">{made.code}</code>
		<div class="actions">
			<button type="button" class="command" use:act={'run'} onclick={() => made && copy('code', made.code)}>Copy code</button>
			<button type="button" class="command" use:act={'run'} onclick={() => made && copy('CLI command', `datum sync restore '${made.code}'`)}>Copy CLI command</button>
			<button type="button" class="command" use:act={'show'} onclick={() => onclose?.()}>Done</button>
		</div>
		{#if copied}<p class="quiet copied" role="status">{copied}</p>{/if}
	</section>
{:else}
	<form
		class="card agent"
		data-db={db}
		onsubmit={(e) => {
			e.preventDefault();
			void make((e.submitter as HTMLButtonElement | null)?.value === 'write');
		}}
	>
		<label class="line">Name <input type="text" bind:value={ask.label} spellcheck="false" autocomplete="off" /></label>
		<!-- Each on its own line, none a sentence that breaks on a phone (da-9ov2k, vividn, 2026-12-01). -->
		<div class="line">
			<label
				>read access: <select bind:value={ask.level}>
					<option value="full">all time</option>
					<option value="light">recent</option>
					{#if write !== false}<option value="write">write only</option>{/if}
				</select></label
			>
			{#if ask.level === 'light'}<select aria-label="how recent" bind:value={ask.window}>
					{#each Object.entries(RECENT) as [value, word] (value)}<option {value}>{word}</option>{/each}
				</select>{/if}
			<!-- What it reads, or at write only writes: every field unless some are chosen. -->
			<button type="button" class="filter" aria-expanded={filtering} title={ask.level === 'write' ? 'The fields it writes' : 'The fields it reads'} onclick={() => void filter()}
				><svg viewBox="0 0 16 16" width="12" height="12" aria-hidden="true"><path d="M1 2h14l-5.5 6.5V14l-3-1.5V8.5z" fill="currentColor" /></svg>
				{fieldsWord}</button
			>
		</div>
		{#if ask.level === 'light' && ask.window === 'custom'}<label class="line"
				>the last <input type="text" bind:value={ownWindow} required pattern={'\\S+'} placeholder="14d, 12h" spellcheck="false" autocomplete="off" /></label
			>{/if}
		{#if filtering}
			<fieldset class="fields" aria-label="fields">
				{#if unlisted}<span class="failure">The fields could not be read: {unlisted}</span>
				{:else if listed === null}<span class="quiet">Reading the fields…</span>
				{:else if listed.length === 0}<span class="quiet">No fields yet: it gets all of them.</span>
				{:else}
					{#each listed as field (field)}<label><input type="checkbox" value={field} bind:group={chosen} /> {field}</label>{/each}
				{/if}
			</fieldset>
		{/if}
		<!-- An agent that writes changes only the entries it made, unless this grants it any: a line as the others, no
		     checkbox (da-de9rp, da-9ov2k; da-10145), right under read access, expiry last (da-ozti7). A read-only code has none. -->
		{#if write !== false}<label class="line" title="Where it writes: any entry lets it change and delete your entries too, for a migration"
			>write access: <select bind:value={changes}>
				<option value="own">its own entries</option>
				<option value="any">any entry, yours too</option>
			</select></label
			>{/if}
		<!-- A code is its device's secret, so it lapses unless asked not to (da-4cw3v); Remove revokes it sooner. -->
		<label class="line"
			>expiry: <select bind:value={ask.expires}>
				<option value="30d">in 30 days</option>
				<option value="60d">in 60 days</option>
				<option value="90d">in 90 days</option>
				<option value="6mo">in 6 months</option>
				<option value="1y">in a year</option>
				<option value="never">never</option>
				<option value="custom">after…</option>
			</select></label
		>
		{#if ask.expires === 'custom'}<label class="line"
				>After <input type="text" bind:value={own} required pattern={'\\S+'} placeholder="45d, 3mo, 12h" spellcheck="false" autocomplete="off" /></label
			>{/if}
		<div class="actions">
			<!-- Buttons, not a checkbox (da-de9rp, vividn, 2026-11-30): the first, which Enter presses, reads alone; the
			     modal's chose its kind already, so one (da-ozti7). -->
			{#if write !== true && ask.level !== 'write'}<button type="submit" class="command" use:act={'run'} disabled={busy || disabled}>make read-only code</button>{/if}
			{#if write !== false}<button type="submit" class="command" value="write" use:act={'run'} disabled={busy || disabled}
					>{ask.level === 'write' ? 'make write-only code' : 'make read/write code'}</button
				>{/if}
			<button type="button" class="command close" use:act={'show'} onclick={() => onclose?.()}>Cancel</button>
		</div>
		{#if busy}<p class="quiet waiting" role="status">Making the code…</p>{/if}
		{#if failure}<p class="failure" role="alert">{failure}</p>{/if}
	</form>
{/if}

<style>
	.card {
		margin: 0 0 0.5rem;
		padding: 0.5rem;
		border: 1px solid var(--rule);
	}
	.head {
		margin: 0;
		color: var(--ink-bright);
	}
	.code {
		display: block;
		margin-top: 0.3rem;
		user-select: all;
		font-size: 0.8em;
		overflow-wrap: anywhere;
	}
	.actions {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.4rem;
		margin-top: 0.5rem;
	}
	/* The Sync widget's own fields (`.join input` there), since the form opens inside it: never the browser's white. */
	input[type='text'],
	select {
		background: var(--page);
		border: 1px solid var(--rule);
		border-radius: 4px;
		padding: 0.2rem 0.4rem;
		color: var(--ink-bright);
		font: inherit;
	}
	.quiet {
		color: var(--muted);
	}
	.line {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.3rem 0.4rem;
		margin: 0 0 0.35rem;
	}
	/* A line may wrap between its parts, never inside one (da-9ov2k). */
	.line > *,
	.line label {
		white-space: nowrap;
	}
	.filter {
		display: inline-flex;
		align-items: center;
		gap: 0.3rem;
		background: var(--page);
		border: 1px solid var(--rule);
		border-radius: 4px;
		padding: 0.2rem 0.4rem;
		color: var(--ink-bright);
		font: inherit;
		cursor: pointer;
	}
	.fields {
		display: flex;
		flex-wrap: wrap;
		gap: 0.2rem 0.8rem;
		margin: 0 0 0.35rem;
		padding: 0.3rem 0.4rem;
		border: 1px solid var(--rule);
		border-radius: 4px;
		max-height: 10rem;
		overflow-y: auto;
	}
	.fields label {
		white-space: nowrap;
	}
	.failure {
		color: var(--error);
	}
</style>
