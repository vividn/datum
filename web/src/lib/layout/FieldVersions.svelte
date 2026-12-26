<!--
	One page of a field's own versions (da_4v2q53wd), at the foot of its Basics, Appearance, Data and Aliases: of the
	spec's history, what touched a key the page shows (#lib/fieldPages.ts), newest first, each with its time, who made
	it and the line that did, and, opened, the page's keys as it left them. vividn, 2026-12-22: «each page can have it's
	own versioning system that let's you explore how it has changed reliably», and of a change that set another page's
	keys too: «maybe we put a warning in the version explorer that a given change "also changes appearance"».

	«revert to this» writes back the page's keys alone, as ONE `setup F` naming what differs, itself one more version;
	edits held are written first, so that they are one too, and on the newest version it drops them instead. «redo»
	walks forward again from there, to where the reverting began; an edit ends the walk.
-->
<script lang="ts">
	import { act } from '#lib/act.ts';
	import { specDiffArgv, specHistoryArgv, type SpecDiff, type SpecVersion } from '#lib/calls.ts';
	import { when } from '#lib/cursor.ts';
	import { typed } from '#lib/entry.ts';
	import { alsoChanges, pageKeys, putBackArgv, stored, touched, versionsOf, type Page } from '#lib/fieldPages.ts';
	import { knowReadOnly, readOnly } from '#lib/readonly.ts';
	import { run } from '#lib/run.ts';
	import { shellJoin } from '#lib/shellSplit.ts';
	import { verbOfKind, type Spec } from '#lib/track.ts';
	import { flush, hold } from './basics.js';
	import { press } from './engine.js';

	let { field, page, epoch, held, reload }: { field: string; page: Page; epoch: number; /** Edits on the page are not written yet. */ held: boolean; /** Read the spec again and draw the page from it. */ reload: () => Promise<void> } = $props();

	let open = $state(false);
	let all: SpecVersion[] = $state.raw([]);
	/** The spec now and as the version opened left it. */
	let shown: { version: number; now: Spec; then: Spec } | null = $state.raw(null);
	let walk: { along: SpecVersion[]; at: number } | null = $state.raw(null);
	let busy = $state(false);

	/** A record's Data is its Appearance: which kind it is, by its newest version that says. */
	const verb = $derived.by(() => {
		for (const { effect } of all) {
			const said = effect?.set?.['data.verb'] ?? (effect?.create?.data as Spec | undefined)?.verb;
			if (said) return `${said}`;
		}
		return '';
	});
	const versions = $derived(versionsOf(all, page, verb));

	async function read<T>(argv: string[]): Promise<T | null> {
		const r = await run(argv);
		try {
			return r.code === 0 ? JSON.parse(r.stdout) : null;
		} catch {
			return null;
		}
	}
	async function load(): Promise<void> {
		all = (await read<SpecVersion[]>(specHistoryArgv(field))) ?? [];
		if (shown) shown = await asOf(shown);
	}
	$effect(() => {
		void epoch;
		if (open) void load();
	});
	$effect(() => void (open && knowReadOnly()));
	$effect(() => {
		if (held) walk = null;
	});

	/** The spec now, and as `v` left it. */
	async function asOf({ version }: { version: number }) {
		const both = await read<SpecDiff>(specDiffArgv(field, all[0].version, version));
		return both && { version, now: stored(both.a.snapshot.data), then: stored(both.b.snapshot.data) };
	}
	const look = async (v: SpecVersion) => (shown = shown?.version === v.version ? null : await asOf(v));

	async function revert(v: SpecVersion): Promise<void> {
		busy = true;
		try {
			if (held && v === versions[0]) hold(field, null);
			else {
				await flush();
				await load();
				const along = walk?.along.some((w) => w.version === v.version) ? walk.along : versions;
				const spec = await asOf(v);
				const argv = spec && putBackArgv({ ...spec.now, field }, spec.then, page);
				if (!spec || (argv && (await press(argv)).code !== 0)) return;
				walk = { along, at: along.findIndex((w) => w.version === v.version) };
				await load();
			}
			shown = null;
			await reload();
		} finally {
			busy = false;
		}
	}
</script>

<section class="versions" data-versions={page}>
	<div class="head">
		<button type="button" use:act={'show'} aria-expanded={open} onclick={() => (open = !open)}>{open ? '▾' : '▸'} versions</button>
		{#if open && $readOnly === false}
			<button type="button" data-redo use:act={'run'} disabled={busy || held || !walk?.at} title="the version after the one reverted to" onclick={() => revert(walk!.along[walk!.at - 1])}>redo</button>
		{/if}
	</div>
	{#if open}
		<ol>
			{#each versions as v, i (v.version)}
				{@const also = alsoChanges(v, page, verb)}
				{@const spec = shown?.version === v.version ? shown : null}
				<li data-version={v.version}>
					<button type="button" class="line" use:act={'show'} aria-expanded={!!spec} onclick={() => look(v)}>
						<span>{when(v.time)} · {v.author ?? v.device}</span>
						{#if v.raw}<code>{v.raw}</code>{/if}
						{#if also.length}<span class="also" data-also>also changes {also.join(', ')}</span>{/if}
					</button>
					{#if spec}
						{@const changed = touched(v)}
						<dl>
							{#each pageKeys(spec.then, page) as key (key)}
								<dt class:changed={changed.includes(key)}>{key === 'verb' ? 'kind' : key.replaceAll('_', ' ')}</dt>
								<dd>{key === 'verb' ? verbOfKind(spec.then.verb)?.what : typed(spec.then[key])}</dd>
							{:else}
								<dt>nothing set</dt>
							{/each}
						</dl>
						{#if $readOnly === false && (i > 0 || held)}
							{@const argv = putBackArgv({ ...spec.now, field }, spec.then, page)}
							{#if argv || held}
								<button type="button" data-revert use:act={'run'} disabled={busy} title={argv ? shellJoin(argv) : 'drop the edits not saved yet'} onclick={() => revert(v)}>revert to this</button>
							{:else}
								<span>as it is now</span>
							{/if}
						{/if}
					{/if}
				</li>
			{:else}
				<li>none yet</li>
			{/each}
		</ol>
	{/if}
</section>

<style>
	.versions {
		border-block-start: 1px solid var(--rule);
		padding-block-start: 0.5rem;
		color: var(--ink);
		font-size: 0.85rem;
	}

	.head {
		display: flex;
		justify-content: space-between;
	}

	button {
		min-block-size: 44px;
		background: var(--raised);
		border: 1px solid var(--rule);
		border-radius: 6px;
		padding: 0.2rem 0.8rem;
		color: var(--ink-bright);
		font: inherit;
		cursor: pointer;
	}

	button:global([data-act='run']) {
		border: 3px double var(--accent);
	}

	button:disabled {
		opacity: 0.4;
		cursor: default;
	}

	ol {
		display: flex;
		flex-direction: column;
		gap: 0.5rem;
		margin: 0.5rem 0 0;
		padding: 0;
		list-style: none;
	}

	.line {
		display: flex;
		flex-direction: column;
		gap: 0.2rem;
		inline-size: 100%;
		text-align: start;
	}

	/* A premade's line holds its whole spec, and an icon is an <svg>: the start of each. */
	code,
	dd {
		display: -webkit-box;
		overflow: hidden;
		-webkit-box-orient: vertical;
		-webkit-line-clamp: 3;
		line-clamp: 3;
		overflow-wrap: anywhere;
	}

	.also {
		color: var(--accent);
	}

	dl {
		display: grid;
		grid-template-columns: max-content 1fr;
		gap: 0.3rem 1rem;
		margin: 0.5rem 0.8rem;
	}

	dt.changed {
		color: var(--ink-bright);
		font-weight: 600;
	}

	dd {
		margin: 0;
	}
</style>
