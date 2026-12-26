<!--
	The entry modal (da_0ruluai2; vividn, 2026-12-15: «a nice modal that
	let's you update data, and view past revisions»). The entries selected, three tabs:

	VIEW, each entry readable: its field, time, state and each data key.
	UPDATE, their state and keys as boxes, a key added or taken out, saved as ONE
	`update` of them all (`updateArgv`, #lib/entry.ts), so one undo takes it back.
	A box the entries differ on is blank, and left blank changes none (da_kxl8p21r).
	HISTORY, `history <hids> --json`: each entry's versions, newest first, with the
	line that wrote it and what it changed, and «revert to this»
	(`revert <hid> --to-version N`), itself one more version.

	Write actions are never offered where `writes` is false (a read-only page
	or database): no Update tab, no revert. The writes go through the bar's
	`press`, so they echo there and the bar's undo takes them back.
-->
<script lang="ts">
	import { untrack } from 'svelte';
	import Sheet from './Sheet.svelte';
	import { act } from './act.js';
	import { entriesHistoryArgv, entryArgv, revertToVersionArgv } from './calls.js';
	import { shared, trail, typed, updateArgv, type Version } from './entry.js';
	import { when } from './cursor.js';
	import { run } from './run.js';
	import { shellJoin } from './shellSplit.js';
	import { press } from './layout/engine.js';

	interface Props {
		hids: string[];
		open?: boolean;
		/** Write actions offered: false on a read-only page or database. */
		writes?: boolean;
		/** The tab it opens on (#lib/entryActs.ts). */
		start?: 'view' | 'update' | 'history';
	}

	let { hids, open = $bindable(false), writes = true, start = 'view' }: Props = $props();

	type Entry = { hid: string; field: string; state: unknown; dur: unknown; data: Record<string, unknown> | null; at: { utc: string; timezone?: string } | null };

	let tab = $state<'view' | 'update' | 'history'>(untrack(() => (start === 'view' || writes ? start : 'view')));
	const ids = $derived(hids.join(','));
	let entries = $state.raw<Entry[]>([]);
	let trails = $state.raw<{ hid: string; versions: Version[] }[]>([]);
	let error = $state('');
	/** The edit boxes: key and text, in order; the state's box apart. */
	let rows = $state<{ key: string; text: string }[]>([]);
	let stateText = $state('');
	let busy = $state(false);

	/** The state and data the update starts from, as `updateArgv` compares them. */
	const before = $derived(shared(entries));
	const differs = (key: string) => (entries.length > 1 && before[key] === '' ? 'they differ' : undefined);

	async function load(): Promise<void> {
		// The page's own look at them, so `_LAST` stays where the person left it; `history` never moves it.
		const [got, past] = await Promise.all([
			run(entryArgv(ids), undefined, undefined, undefined, undefined, ['DATUM_NOT_UNDOABLE=1']),
			run(entriesHistoryArgv(hids))
		]);
		if (got.code !== 0) return void (error = got.stderr || `no entry ${ids}`);
		try {
			// A document each, one after another.
			entries = got.stdout.split(/\n(?=\{)/).map((doc) => JSON.parse(doc));
			const read = past.code === 0 ? JSON.parse(past.stdout) : [];
			trails = hids.length > 1 ? read : [{ hid: hids[0], versions: read }];
			error = '';
		} catch {
			return void (error = `could not read entry ${ids}`);
		}
		reset();
	}

	/** The boxes back to the entries as they are. A box emptied takes its key out: the CLI's `key=` (and `key=""`) means that. */
	function reset(): void {
		const { state, ...data } = before;
		stateText = state == null ? '' : typed(state);
		rows = Object.entries(data).map(([key, v]) => ({ key, text: typed(v) }));
	}

	$effect(() => {
		if (open && ids) void load();
	});

	const edited = $derived(
		entries.length
			? updateArgv(ids, before, {
					...(stateText || before.state === '' ? { state: stateText } : {}),
					...Object.fromEntries(rows.filter((r) => r.key.trim()).map((r) => [r.key.trim(), r.text]))
				})
			: null
	);

	async function write(argv: string[]): Promise<void> {
		busy = true;
		error = '';
		try {
			const result = await press(argv);
			if (result.code === 0) await load();
			// The bar is behind the modal, so a refusal is said here.
			else error = result.stderr || 'the write failed';
		} finally {
			busy = false;
		}
	}

	/** A moment holding no state has none to edit. */
	const stateless = $derived(entries.every((e) => e.dur === 'MOMENT' && e.state == null));
	const shown = (v: unknown): string => (v == null ? '—' : typed(v));
</script>

<Sheet title={hids.length > 1 ? `${hids.length} entries` : `entry ${ids.slice(0, 5)}`} bind:open widget data-entry-sheet={ids}>
	<div class="tabs" role="tablist">
		<button type="button" role="tab" aria-selected={tab === 'view'} onclick={() => (tab = 'view')}>view</button>
		{#if writes}<button type="button" role="tab" aria-selected={tab === 'update'} onclick={() => (tab = 'update')}>update</button>{/if}
		<button type="button" role="tab" aria-selected={tab === 'history'} onclick={() => (tab = 'history')}>history ({trails.reduce((n, t) => n + t.versions.length, 0)})</button>
	</div>
	<!-- Said above what it refused, so a refused save keeps its form and edits. -->
	{#if error}<p class="error">{error}</p>{/if}
	{#if !entries.length}
		{#if !error}<p class="quiet">…</p>{/if}
	{:else if tab === 'view'}
		{#each entries as entry (entry.hid)}
			<dl class="keys">
				<dt>field</dt><dd>{entry.field}</dd>
				<dt>at</dt><dd>{entry.at ? `${when(entry.at.utc)}${entry.at.timezone ? ` (${entry.at.timezone})` : ''}` : '—'}</dd>
				{#if typeof entry.dur === 'string' && entry.dur !== 'MOMENT'}<dt>dur</dt><dd>{entry.dur}</dd>{/if}
				<dt>state</dt><dd>{shown(entry.state)}</dd>
				{#each Object.entries(entry.data ?? {}) as [key, v] (key)}<dt>{key}</dt><dd>{shown(v)}</dd>{/each}
			</dl>
		{/each}
	{:else if tab === 'update' && writes}
		<form class="edit" onsubmit={(e) => (e.preventDefault(), edited && void write(edited))}>
			{#if !stateless}<label class="row"><span>state</span><input bind:value={stateText} aria-label="state" placeholder={differs('state')} /></label>{/if}
			{#each rows as row, i (i)}
				<div class="row">
					<input class="key" bind:value={row.key} aria-label="key" placeholder="key" />
					<input bind:value={row.text} aria-label="{row.key || 'new key'} value" placeholder={differs(row.key)} />
					<button type="button" class="command" use:act={'show'} aria-label="take out {row.key}" onclick={() => rows.splice(i, 1)}>×</button>
				</div>
			{/each}
			<button type="button" class="command add" use:act={'show'} onclick={() => rows.push({ key: '', text: '' })}>+ key</button>
			<p class="line">{edited ? shellJoin(edited) : 'no changes'}</p>
			<div class="acts">
				<button type="button" class="command" use:act={'show'} disabled={!edited || busy} onclick={reset}>cancel</button>
				<button type="submit" class="command" use:act={'run'} disabled={!edited || busy}>save</button>
			</div>
		</form>
	{:else if tab === 'history'}
		{#each trails as t (t.hid)}
			{@const changed = trail(t.versions)}
			{#if trails.length > 1}<h4>{entries.find((e) => e.hid === t.hid)?.field} {t.hid.slice(0, 5)}</h4>{/if}
			<ol class="versions">
				{#each t.versions as v, i (v.version)}
					<li data-version={v.version}>
						<div class="head">
							<b>v{v.version}</b> {v.kind} · {when(v.time)}{v.author ? ` · ${v.author}` : ''}
							{#if writes && i > 0}<button type="button" class="command" use:act={'run'} disabled={busy} onclick={() => write(revertToVersionArgv(t.hid, v.version))}>revert to this</button>{/if}
						</div>
						{#if v.raw}<code>{v.raw}</code>{/if}
						<ul>
							{#each changed.get(v.version) ?? [] as c (c.key)}
								<li class:gone={c.gone}
									>{c.gone ? `− ${c.key}: ${shown(c.from)}` : 'from' in c ? `${c.key}: ${shown(c.from)} → ${shown(c.to)}` : `+ ${c.key}: ${shown(c.to)}`}</li
								>
							{/each}
						</ul>
					</li>
				{/each}
			</ol>
		{/each}
	{/if}
</Sheet>

<style>
	.tabs {
		display: flex;
		gap: 0.25rem;
		margin-bottom: 0.75rem;
		border-bottom: 1px solid var(--tint);
	}
	.tabs button {
		background: none;
		border: none;
		border-bottom: 2px solid transparent;
		color: var(--quiet);
		font: inherit;
		padding: 0.25rem 0.6rem;
		cursor: pointer;
	}
	.tabs button[aria-selected='true'] {
		color: var(--ink-bright);
		border-bottom-color: var(--accent);
	}
	.keys {
		display: grid;
		grid-template-columns: max-content 1fr;
		gap: 0.3rem 1rem;
		margin: 0;
	}
	.keys + .keys {
		margin-top: 0.75rem;
		padding-top: 0.75rem;
		border-top: 1px solid var(--tint);
	}
	.keys dt {
		color: var(--quiet);
	}
	.keys dd {
		margin: 0;
		overflow-wrap: anywhere;
	}
	.edit {
		display: flex;
		flex-direction: column;
		gap: 0.4rem;
	}
	.row {
		display: flex;
		gap: 0.4rem;
		align-items: center;
	}
	.row > span,
	.row .key {
		width: 8rem;
		flex: none;
	}
	.row input {
		flex: 1;
		min-width: 0;
		font: inherit;
		background: var(--tint);
		color: var(--ink);
		border: 1px solid var(--rule);
		border-radius: 4px;
		padding: 0.2rem 0.4rem;
	}
	.add {
		align-self: flex-start;
	}
	.line {
		color: var(--quiet);
		font-size: 0.85em;
		margin: 0.4rem 0 0;
		overflow-wrap: anywhere;
	}
	.acts {
		display: flex;
		justify-content: flex-end;
		gap: 0.5rem;
	}
	.versions {
		list-style: none;
		margin: 0;
		padding: 0;
		display: flex;
		flex-direction: column;
		gap: 0.6rem;
	}
	.versions > li {
		border: 1px solid var(--rule);
		border-radius: 6px;
		padding: 0.4rem 0.6rem;
	}
	.versions .head {
		display: flex;
		gap: 0.5rem;
		align-items: center;
		flex-wrap: wrap;
	}
	.versions .head button {
		margin-left: auto;
	}
	.versions code {
		display: block;
		color: var(--quiet);
		font-size: 0.85em;
		overflow-wrap: anywhere;
	}
	.versions ul {
		margin: 0.2rem 0 0;
		padding-left: 0.5rem;
		list-style: none;
	}
	.gone {
		color: var(--quiet);
		text-decoration: line-through;
	}
	.error {
		color: var(--bad, #e66);
	}
	.quiet {
		color: var(--quiet);
	}
</style>
