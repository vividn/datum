<!--
	The CLI widget's command palette (da_4il7f19w). vividn, 2026-12-30: «You can see all the commands / things
	available to you in an explorative way, but also lower level … think about flowing through commands with this
	palette. Maybe a nice flag interface too (by as a sub menu)».

	Three levels, one at a time: every command under `datum --help`'s own headings; a command (or its subcommand), its
	usage, its flags' door and what can stand next on the line; and its flags. A pick goes into the page's one command
	line (`text`, #lib/bar.ts), which stays the truth: what is chosen here is read back off it, so a line edited by hand
	is what the palette shows. Back goes up a level and leaves the line as it is; another command picked replaces it.

	Nothing here knows a command. The commands, their summaries and flags are `datum help --json`'s (`commandTable`),
	and what can stand next is shell completion's, `datum __complete`.

	The old palette floated over the output and opened by itself on a tapped entry (retired in da_l7mntrg4). This one is
	a part of the CLI widget, opened by its own button or Ctrl+K alone, and a command that runs closes it, so its
	answer is what is seen.
-->
<script lang="ts">
	import { tick } from 'svelte';
	import { act } from './act.js';
	import { after, clearTyped, focusLine, lineArgs, lineOf, pills, segments, text } from './bar.js';
	import { completeArgv } from './calls.js';
	import { flagWord, type CommandOption } from './commands.js';
	import { commandTable, epoch, grammar } from './layout/engine.js';
	import { run } from './run.js';
	import { withPills } from './selection.js';
	import { shellSpans, shellSplit } from './shellSplit.js';

	let { open = $bindable(false) }: { open?: boolean } = $props();

	const id = $props.id();

	interface Row {
		label: string;
		help: string;
		/** The heading it stands under. */
		group: string;
		/** What else a filter finds it by. */
		also?: string[];
		/** A flag on the line, and what it says there: its value in the placeholder's place. */
		on?: boolean;
		said?: string;
		more?: boolean;
		pick: () => void;
	}

	/** How deep the reader has gone; how deep the palette shows is never past what the line says. */
	let depth = $state(0);
	let inFlags = $state(false);
	let query = $state('');
	/** The row the keyboard is on. */
	let at = $state(0);
	let filter: HTMLInputElement | undefined = $state();
	let list: HTMLElement | undefined = $state();
	let root: HTMLElement;

	const named = (word: string | undefined) => (c: { name: string; aliases: string[] }) => c.name === word || c.aliases.includes(word ?? '');
	const words = $derived(shellSplit($text));
	const command = $derived($commandTable.find(named(words[0])));
	const sub = $derived(command?.subcommands.find(named(words[1])));
	const level = $derived(!command ? 0 : Math.min(depth, sub ? 2 : 1));
	const page = $derived(level === 2 ? sub : level ? command : undefined);
	const flagged = $derived(!!page && inFlags);

	/** The line's last segment, after every pill on it: where a pick is written. */
	const last = $derived(lineArgs($pills).at(-1)?.id);
	const seg = $derived($segments.at(-1) ?? '');
	const write = (value: string) => (last ? after.update((tails) => ({ ...tails, [last]: value })) : text.set(value));
	const spaced = (line: string) => (!line || /\s$/.test(line) ? line : `${line} `);

	/** The word being typed at the line's end, past the command's own. */
	const cur = $derived(/\s$/.test(seg) || (!last && words.length <= level) ? undefined : shellSpans(seg).tokens.at(-1));

	// What can stand next, asked of the CLI again as the line changes.
	let next = $state.raw<string[]>([]);
	const asked = $derived.by(() => {
		void [$segments, $epoch];
		if (!open || !page || flagged || (level === 1 && command?.subcommands.length)) return '';
		const { line, inline } = lineOf($text);
		const said = shellSplit(line);
		return JSON.stringify(completeArgv(withPills($grammar, cur ? said.slice(0, -1) : said, $pills, inline).argv, cur?.text ?? ''));
	});
	$effect(() => {
		const words = asked;
		void $epoch;
		if (!words) return void (next = []);
		void run(JSON.parse(words), undefined, undefined, `palette:${id}`, undefined, undefined, true).then((r) => {
			// A line opening with a tab asks a shell for its files.
			if (words === asked && !r.superseded) next = r.stdout.split('\n').filter((l) => l && !l.startsWith('\t'));
		});
	});

	function go(to: number, flags = false): void {
		[depth, inFlags, query, at] = [to, flags, '', 0];
		list?.scrollTo(0, 0);
	}

	/** A command's or a subcommand's words on the line, unless they are there. */
	function choose(to: string[], there: boolean): void {
		if (there) text.set(last ? $text : spaced($text));
		else {
			clearTyped();
			text.set(`${to.join(' ')} `);
		}
		go(to.length);
	}

	function add(word: string): void {
		write(`${spaced(cur ? seg.slice(0, cur.from) : seg)}${word}${word.endsWith('=') ? '' : ' '}`);
		[query, at] = ['', 0];
		if (word.endsWith('=')) focusLine();
	}

	/** Where `o` stands on the line, with its value. */
	function placed(o: CommandOption): { from: number; to: number; value: string } | undefined {
		const { tokens } = shellSpans(seg);
		const i = tokens.findIndex((t) => t.text === `-${o.short}` || (o.long && t.text.split('=')[0] === `--${o.long}`));
		if (i < 0) return;
		const value = o.value && !o.value_optional && !tokens[i].text.includes('=') ? tokens[i + 1] : undefined;
		return { from: tokens[i].from, to: (value ?? tokens[i]).to, value: value?.text ?? '' };
	}

	function toggle(o: CommandOption): void {
		const was = placed(o);
		if (was) return write(seg.slice(0, was.from) + seg.slice(was.to).trimStart());
		write(`${spaced(seg)}${flagWord(o)} `);
		if (o.value && !o.value_optional) focusLine();
	}

	const spelled = (o: CommandOption): string =>
		[o.short && `-${o.short}`, o.long && `--${o.long}`].filter(Boolean).join(', ') + (o.value ? (o.value_optional ? `[=${o.value}]` : ` ${o.value}`) : '');

	const all = $derived.by((): Row[] => {
		if (!page || !command)
			return $commandTable.map((c) => ({ label: c.name, help: c.summary, group: c.category, also: c.aliases, more: true, pick: () => choose([c.name], c === command) }));
		if (flagged)
			return page.options.map((o) => {
				const on = placed(o);
				return { label: spelled(o), help: o.help, group: '', on: !!on, said: on?.value && spelled({ ...o, value: on.value }), pick: () => toggle(o) };
			});
		const flags = page.options.map(flagWord).join(' ');
		return [
			...(flags ? [{ label: 'flags', help: flags, group: '', more: true, pick: () => go(level, true) }] : []),
			...(level === 1 ? command.subcommands : []).map((s) => ({
				label: s.name,
				help: s.usage[0]?.split(' ').slice(3).join(' ') ?? '',
				group: 'SUBCOMMANDS',
				also: s.aliases,
				more: true,
				pick: () => choose([words[0], s.name], s === sub)
			})),
			...next.map((word) => ({ label: word, help: '', group: 'NEXT', pick: () => add(word) }))
		];
	});

	/** Under a filter, a name it begins, then one it is in, then a summary. */
	const rows = $derived.by(() => {
		const q = query.trim().toLowerCase();
		if (!q) return all;
		const rank = ({ label, also = [], help }: Row): number => {
			const names = [label, ...label.split(/[ ,]+-*|^-+/), ...also].map((n) => n.toLowerCase());
			return names.some((n) => n.startsWith(q)) ? 0 : names.some((n) => n.includes(q)) ? 1 : help.toLowerCase().includes(q) ? 2 : 3;
		};
		return [0, 1, 2].flatMap((r) => all.filter((row) => rank(row) === r));
	});
	const lit = $derived(Math.min(at, rows.length - 1));

	/** Up one level: a command's flags, the subcommand, the command, the list. */
	function back(): void {
		if (level) go(flagged ? level : level - 1);
		else open = false;
	}

	const fine = () => matchMedia('(pointer: fine)').matches;
	async function show(): Promise<void> {
		go(0);
		open = true;
		await tick();
		if (fine()) filter?.focus();
	}

	function onWindow(event: KeyboardEvent): void {
		// Of two CLI widgets, the first to hear it opens.
		if (event.defaultPrevented || event.key.toLowerCase() !== 'k' || !(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return;
		if (root.closest('[inert]') || document.querySelector('dialog:modal')) return;
		event.preventDefault();
		if (open) filter?.focus();
		else void show();
	}

	async function onKey(event: KeyboardEvent): Promise<void> {
		const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
		if (step) at = Math.max(0, Math.min(rows.length - 1, lit + step));
		else if (event.key === 'Enter') rows[lit]?.pick();
		else if (event.key === 'Escape' || (event.key === 'Backspace' && !query && level)) back();
		else return;
		event.preventDefault();
		await tick();
		list?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' });
	}
</script>

<svelte:window onkeydown={onWindow} />

<div class="palette" class:open bind:this={root} data-palette={open ? (flagged ? 'flags' : level ? 'command' : 'list') : undefined}>
	{#if !open}
		<button type="button" class="opener" use:act={'show'} title="every command, by name or by what it does (Ctrl+K)" onclick={show}>commands</button>
	{:else}
		<div class="head">
			<button type="button" class="back" use:act={'show'} aria-label={level ? 'back' : 'close the commands'} onclick={back}>{level ? '‹' : '×'}</button>
			<!-- 16px, or an iPhone zooms the page as it takes the focus. -->
			<input
				type="search"
				bind:this={filter}
				bind:value={query}
				oninput={() => (at = 0)}
				onkeydown={onKey}
				placeholder={flagged ? 'find a flag' : level ? 'find what comes next' : 'find a command'}
				aria-label="filter"
				role="combobox"
				aria-expanded="true"
				aria-controls={id}
				autocomplete="off"
				autocapitalize="off"
				spellcheck="false"
			/>
		</div>
		{#if page}
			<div class="about">
				<strong>{words.slice(0, level).join(' ')}</strong>{flagged ? ' · flags' : level === 1 ? ` · ${command?.summary}` : ''}
				{#if !flagged}{#each page.usage.slice(0, 3) as usage (usage)}<code>{usage}</code>{/each}{/if}
			</div>
		{/if}
		<div class="rows" class:flags={flagged} id={id} role="listbox" aria-label={flagged ? 'flags' : 'commands'} bind:this={list}>
			{#each rows as row, i (row.group + row.label)}
				{#if !query.trim() && row.group && row.group !== rows[i - 1]?.group}<h3>{row.group}</h3>{/if}
				<button
					type="button"
					role="option"
					tabindex="-1"
					aria-selected={i === lit}
					class:on={row.on}
					class:door={!row.group && !flagged}
					data-row={row.label}
					use:act={row.group || flagged ? 'fill' : 'show'}
					onmousemove={() => (at = i)}
					onmousedown={(event) => event.preventDefault()}
					onclick={row.pick}
				>
					<span class="label">{#if flagged}<span class="tick">{row.on ? '✓' : ''}</span>{/if}{row.said || row.label}</span>
					{#if row.help}<span class="help">{row.help}</span>{/if}
					{#if row.more}<span class="more" aria-hidden="true">›</span>{/if}
				</button>
			{:else}
				<p>{query ? 'nothing by that name' : $commandTable.length ? 'type the rest on the line' : 'reading the commands…'}</p>
			{/each}
		</div>
	{/if}
</div>

<style>
	.palette {
		--row: 2rem;
		flex: none;
		display: flex;
		flex-direction: column;
		min-height: 0;
		border-top: 1px solid var(--rule);
		background: var(--ground);
		color: var(--ink);
		font-size: 0.85rem;
	}

	/* All of a phone's pane; on a desktop the last answers stay in sight above it. */
	.palette.open {
		flex: 0 1 34rem;
		/* Over the padding a scrollback with no room left still has (Pane.svelte). */
		position: relative;
		margin-top: -0.66rem;
	}

	button {
		font: inherit;
		color: inherit;
		background: none;
		border: none;
		min-height: var(--row);
		cursor: pointer;
	}

	.opener {
		color: var(--accent);
	}

	.head {
		flex: none;
		display: flex;
		gap: 0.4rem;
		padding: 0.3rem 0.4rem;
	}

	@media (pointer: coarse) {
		.palette {
			--row: 2.75rem;
		}

		/* Clear of the frame's corner button, which it reaches there. */
		.head {
			padding-right: 1.6rem;
		}
	}

	.back {
		flex: none;
		width: 2.75rem;
		font-size: 1.3rem;
		color: var(--accent);
	}

	input {
		flex: 1;
		min-width: 0;
		padding: 0 0.6rem;
		font: inherit;
		font-size: 16px;
		color: var(--ink);
		background: var(--page);
		border: 1px solid var(--rule);
		border-radius: 6px;
	}

	.about {
		flex: none;
		padding: 0.1rem 0.8rem 0.4rem;
		color: var(--muted);
	}

	.about strong {
		color: var(--accent);
	}

	code {
		display: block;
		margin-top: 0.2rem;
		font-size: 0.75rem;
		overflow-wrap: anywhere;
	}

	.rows {
		flex: 1;
		min-height: 0;
		overflow-y: auto;
		overscroll-behavior: contain;
		padding-bottom: 0.4rem;
	}

	h3 {
		margin: 0;
		padding: 0.7rem 0.8rem 0.2rem;
		font-size: 0.7rem;
		font-weight: normal;
		letter-spacing: 0.08em;
		color: var(--muted);
	}

	.rows button {
		position: relative;
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		align-content: center;
		gap: 0 0.75rem;
		width: 100%;
		padding: 0.3rem 2rem 0.3rem 0.8rem;
		text-align: left;
	}

	/* The keyboard's row, and the mouse's: a finger has neither. */
	@media (pointer: fine) {
		.rows button[aria-selected='true'] {
			background: var(--tint);
		}
	}

	/* The flags' door says a line of them. */
	.door .help {
		overflow: hidden;
		white-space: nowrap;
		text-overflow: ellipsis;
	}

	.label {
		flex: 0 0 6.5rem;
		font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
		color: var(--accent);
		overflow-wrap: anywhere;
	}

	.flags .label {
		flex-basis: 17rem;
	}

	.tick {
		display: inline-block;
		width: 1.2rem;
	}

	.on .label {
		color: var(--accent-bright);
		font-weight: bold;
	}

	.help {
		flex: 1 1 10rem;
		min-width: 0;
		overflow-wrap: anywhere;
	}

	.flags .help {
		flex-basis: 16rem;
		padding-left: 1.2rem;
	}

	.more {
		position: absolute;
		right: 0.8rem;
		align-self: center;
		color: var(--muted);
	}

	p {
		margin: 0;
		padding: 0.6rem 0.8rem;
		color: var(--muted);
		font-style: italic;
	}
</style>
