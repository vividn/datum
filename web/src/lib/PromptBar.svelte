<!--
	THE SEAM (da-ckw3, reshaping da-xfa4's bar).

	The bar is the seam between the dashboard and the history, and it reads
	as a terminal does — the history above, the newest answer under it, the
	line being typed at the very bottom:

	    dashboard (the layout)
	    ────────────────────────────────────────────────────  ^
	    older entry …                     ← the log, opened by pulling up
	    older entry
	    OUTPUT   the newest result  ← this IS the log's last entry
	    INPUT    datum  16:09:21  ❯ occur coffee▏ [pills]

	TWO SECTIONS, OUTPUT OVER INPUT. vividn, 2026-10-27: «keep the input bar
	on the bottom, and put the output/return bar above it again … Mimicking
	an actual cli with the input bar on the bottom». (It was input over
	output from 2026-09-17, da-ckw3, until then.) The input is 2.9rem; the
	output took the collect tab's command pane's room (da-mwp4m,
	defaults.ts), and is one strip entry tall (da-7xp82, routes/+layout.svelte).

	- the INPUT section is ONE ROW — on a wide screen the clock, then the `❯`
	  and the box with its pills (Prompt.svelte), and nothing else. The mark
	  moved to the root bar (da_i6mpb36b, RootBar.svelte), and on a phone the
	  clock too, onto the line over the tabs (da_3ly03xq7).
	- the OUTPUT section is THE HISTORY'S LAST ROWS, side by side in one
	  strip the full width of the bar that scrolls sideways (da-qua5g): the
	  newest at the right end, a command a group, drawn with the same
	  `CliEntry.svelte` the log above draws its rows with, so the newest
	  command looks the same whether the log is open or shut (vividn,
	  2026-09-21).

	ON A PAGE THAT IS THE CLI WIDGET ALONE (`/cli`, `/repl`) there is no
	output section: vividn, 2026-10-27, «the output bar is then completely
	gone on this full screen widget, since it basically becomes the output
	section» (`outputless`, #lib/log.ts).

	Both are `--input-height` / `--output-height`, declared together on the
	shell (routes/+layout.svelte) because the dashboard's own height is the
	other side of that sum. vividn: "we may have to play around with the
	heights some" — they are two numbers in one place.

	THE OUTPUT POPS OVER (da_u6ng35af). vividn, 2026-12-14: «Let's make closed
	by default, when it opens it does not shrink the page, when you click off
	of it, it closes again». So every load starts closed, the output and the
	log open over the dashboard and never reflow it, and a press anywhere
	outside the bar, the log and a dialog closes them.

	THREE STATES (da-0b2vy): CLOSED, the SINGLE ROW, and FULLSCREEN, where
	the history fills the page one command a line and the strip gives way to
	it (#lib/log.ts). A drag anywhere on the bar goes a state the way it went
	(#lib/detent.ts). There is no handle (da-pnxug), vividn, 2026-10-28: «it
	actually makes it difficult to grab the nowview handle … the swiping up
	and down on the output section/input section is sufficient here».
	Except CLOSED, where there is no output to swipe (da-d4tqt), vividn,
	2026-10-29: «when the output section is completely hidden, show a little
	^------^ handle in middle above the input bar that reopens it». Then
	(da-k5kwu), 2026-10-30: «let's put it on the far right, and have it
	protruding into the swipe space. make it wide and tall enough for the
	ACTION verb to appear in there». Then (da-sz4f6), 2026-10-31: «leaving that
	tab there too when the output section is open so that you can close and open
	the output section consistently». So it stands on the bar's top edge whatever
	the output's height, in the strip: a press toggles the output, and a drag on
	it is the bar's, as anywhere on the bar. Then (da_yzp8l5zj), 2026-12-19:
	«Let's move it the left hand side rather than the right hand side».

	FOLDED, A COMMAND STILL ANSWERS, in the tab: «ACTION time field state»
	(#lib/tabWord.ts), up to 80% of the bar wide, the field and state cut
	first, the action in the color a document draws it in, fading over `ACTION_MS`
	(#lib/bar.ts), and «recent» once it has gone (no arrow: da_zyy0ghv5). A failed command says a red
	`ERROR!`, for `ERROR_MS`, and a tap on it unfolds the output onto the error
	text. Nothing unfolds by itself.

	THE LOG IS REACHED THROUGH THE BAR. How far open the bar is, is ONE
	number of pixels (#lib/log.ts has the arithmetic and the notch); the
	page itself never scrolls. The two gestures that move that number — a
	drag and a wheel — are `use:grip` (#lib/grip.ts), on this bar; the
	log's rows scroll as a terminal's do.

	The keyboard has the same three states (da-pnxug): on the box, PageUp
	goes closed → row → full and PageDown back, and Escape comes back too.

	THE `❯` OPENS AND CLOSES THE OUTPUT (da_zyy0ghv5), vividn, 2026-12-21: «Right
	now it opens the vestigial of the command palette, but that is rather
	confusing now. Let's instead have it open/close the output bar».

	THE COMMANDS OVER THE OUTPUT (da-xw655): a pill added while the output is
	open slides the command widget (CommandPane)
	up over the output section, at the output's own height, over whatever
	the bar shows there — the row, nothing, or the foot of the full log. It
	slides away on Escape, on a run (`pressWithPills`), whose answer the tab
	says, on a choice that fills the line, and with the output the `❯` shuts.

	Everything the bar already did it still does: the pills, the ghost and
	`spent` are the PROMPT's (Prompt.svelte, one buffer shared with every
	input widget); `prefill` is taken here because the bar is the one view
	always on screen, and `focusLine` decides which box the caret lands in;
	while storage is degraded the border is the panes' alarm orange and the
	title is the storage sentence.
-->
<script lang="ts">
	import { tick, untrack } from 'svelte';
	import { cubicOut } from 'svelte/easing';
	import { on } from 'svelte/events';
	import CliEntry from '#lib/CliEntry.svelte';
	import { clearScrollback, cli, stepped, type Command } from '#lib/cliStore.ts';
	import { ACTION_MS, ERROR_MS, REFUSED_UNDO, commandsOpen, focusLine, marks, peel, pills, prefill, text, undoRefused } from '#lib/bar.ts';
	import CommandPane from '#lib/layout/CommandPane.svelte';
	import { epoch } from '#lib/layout/engine.ts';
	import { progress } from '#lib/dbio.ts';
	import { closeLog, inLog, lifted, lowering, openLog, openOutput, output, outputless, raise, shown, shut } from '#lib/log.ts';
	import { editing, layout } from '#lib/layout/current.ts';
	import { APPLY, RESET, accept, discard } from '#lib/layout/mode.ts';
	import { soleWidgetOf } from '#lib/layout/tree.ts';
	import { grip, picked, swipeAxis } from '#lib/grip.ts';
	import { tabWord } from '#lib/tabWord.ts';
	import Runs from '#lib/Runs.svelte';
	import Prompt from '#lib/Prompt.svelte';
	import { MediaQuery } from 'svelte/reactivity';
	import DurBubble from '#lib/DurBubble.svelte';
	import TimeBubble from '#lib/TimeBubble.svelte';
	import { PHONE_WIDTH } from '#lib/layout/defaults.ts';
	import { MOVED_SENTENCE, isDegraded, move, storage, storageSentence } from '#lib/storageState.ts';

	/** A wide screen, where the destinations are a rail and the clock stands before the `❯` (RootBar.svelte). */
	const wide = new MediaQuery(`(min-width: ${PHONE_WIDTH + 1}px)`);
	let field: HTMLElement;

	$effect.pre(() => {
		const asked = $prefill;
		if (asked !== null) untrack(() => void take(asked));
	});

	/**
	 * The one-shot `prefill` signal is taken HERE because the bar is the one
	 * view always on screen — but where the caret then goes is `focusLine`'s
	 * choice, which is an input widget when the reader has put one on the
	 * page (da-3zon).
	 */
	async function take({ line, keyboard }: { line: string; keyboard: boolean }): Promise<void> {
		prefill.set(null);
		text.set(line);
		await tick();
		focusLine(keyboard);
	}

	/**
	 * A root tab that is the CLI widget ALONE draws no output section: the
	 * widget is the output there (vividn's answer, 2026-10-27). A CLI beside
	 * other panes is not the whole page, and the bar keeps its output.
	 */
	$effect.pre(() => {
		const tab = $layout.root.tabs[$layout.root.active];
		outputless.set(soleWidgetOf(tab)?.widget.kind === 'cli');
	});

	/**
	 * THE STRIP (da-qua5g): the history's last `STRIP` commands, the newest at
	 * the LEFT end, by Open CLI and Clear and under the tab, and the oldest at
	 * the right, in one row that scrolls sideways. vividn, 2026-12-21: «reverse
	 * the order, so the buttons and the most recent entries are on the left
	 * side to match the tab going over there» (da_y1ey0y09).
	 * vividn, 2026-10-27: «when it's just the single row, new commands can
	 * come in and push previous entries to the left forming a little
	 * scrollback». Little: the whole history is the log's.
	 *
	 * MOUNTED NEAR THE VIEW, not all thirty: the bar is on every page, and
	 * thirty groups mounted at every load cost a phone at 4× about 230 ms
	 * of first paint and a long task or two on every command landing
	 * (vremya on #1269). So it mounts the newest `MOUNT`, and `GROW` more
	 * whenever the reader comes within a row's width of the oldest mounted.
	 * `strip` is oldest first; the row draws it reversed.
	 */
	const STRIP = 30;
	const MOUNT = 4;
	const GROW = 6;
	/** How long an arrival's slide plays, in ms. */
	const SLIDE_MS = 260;
	/**
	 * The oldest command mounted, or null for the newest `MOUNT`. An entry
	 * and not a count, so a command landing while the reader is scrolled
	 * back mounts one more rather than unmounting the one being read.
	 * `raw`: a `$state` proxies the object it is given, and the proxy is
	 * found in no list of the entries themselves.
	 */
	let from: Command | null = $state.raw(null);
	/** What the strip can show: a button's undo or redo is a mark on the command it stepped (da-25q3k). */
	const commands = $derived($cli.scrollback.filter((entry) => !stepped(entry)));
	const strip = $derived.by(() => {
		const all = commands;
		const at = from ? all.indexOf(from) : -1;
		return all.slice(at < 0 ? -MOUNT : Math.max(at, all.length - STRIP));
	});
	/** The newest command the strip has drawn, to tell an arrival from a growth. Plain, as `pinned` is. */
	let newest: Command | undefined;

	let roll: HTMLDivElement | undefined = $state();
	let track: HTMLDivElement | undefined = $state();
	/**
	 * Whether the reader is at the newest end — or has never scrolled away
	 * from it. Plain, not `$state`, on purpose: it is read only inside the
	 * effect below and written by the scroll handler, and a write must not
	 * run that effect again.
	 */
	let pinned = true;

	/** At the newest end, the left. */
	const atEnd = (box: HTMLElement): boolean => box.scrollLeft <= 2;
	/** How far the view's right edge stands from the oldest mounted, in px. */
	const beyond = (box: HTMLElement): number => box.scrollWidth - box.clientWidth - box.scrollLeft;

	/**
	 * Where the reader is, read on every scroll — except during a slide:
	 * the track's transform widens what the row can scroll over, so the
	 * jump to the end reads as short of it. Read again as the slide ends.
	 */
	function reread(): void {
		if (roll && !track?.getAnimations().length) pinned = atEnd(roll);
	}

	/**
	 * Mount `GROW` more when less than a row's width of groups is left before
	 * the view. Never during a slide: what it mounts runs the effect again,
	 * and that would take the slide off.
	 */
	function fill(): void {
		if (!roll || track?.getAnimations().length || beyond(roll) >= roll.clientWidth) return;
		const all = commands;
		const at = all.indexOf(strip[0]);
		if (at > 0 && all.length - at < STRIP) from = all[Math.max(0, at - GROW, all.length - STRIP)];
	}

	/**
	 * At the end, the strip settles: and once more than three rows of groups
	 * stand before the view, the oldest goes, one at a time, off screen. The
	 * gap between this and `fill` keeps the two from undoing each other.
	 */
	function rest(): void {
		reread();
		if (roll && pinned && from && strip.length > MOUNT && beyond(roll) > 3 * roll.clientWidth) from = strip[1];
		fill();
	}

	/**
	 * A command lands: the row moves to it, and the rest SLIDE RIGHT to make
	 * room, so it is plain what moved. Not by a smooth scroll — its own
	 * scroll events would read as the reader scrolling away mid-glide — but
	 * by jumping to the start and playing the jump back as a slide of the
	 * whole track (FLIP), measured on the group that was newest before.
	 * Scrolled back too: a new command takes the row to its start and pins it
	 * there (vividn, 2026-11-09: «so that you can see the new entry come
	 * in», da-4fy4c). Older groups mount behind, on the right, and move
	 * nothing in view.
	 */
	$effect.pre(() => {
		const list = strip;
		const arrived = list.at(-1) !== newest;
		newest = list.at(-1);
		const box = roll;
		const anchor = track?.firstElementChild;
		if (!box || !anchor) return;
		// A slide still playing is taken off when the next command lands
		// (canceled, so it re-reads nothing): the place measured is where the
		// row rests, not where an earlier arrival's transform has it.
		if (arrived) for (const slide of track?.getAnimations() ?? []) slide.cancel();
		const before = anchor.getBoundingClientRect().left;
		untrack(() =>
			tick().then(() => {
				if (!anchor.isConnected) return;
				if (!pinned && !arrived) return fill();
				pinned = true;
				box.scrollLeft = 0;
				const moved = anchor.getBoundingClientRect().left - before;
				if (track && arrived && moved > 0 && !matchMedia('(prefers-reduced-motion: reduce)').matches)
					track
						.animate([{ transform: `translateX(${-moved}px)` }, { transform: 'none' }], {
							duration: SLIDE_MS,
							easing: 'ease-out'
						})
						.finished.then(rest, () => {});
				else rest();
			})
		);
	});


	const degraded = $derived(isDegraded($storage));

	/** How long the bar says the entries logged in memory moved into the file. */
	const MOVED_SHOWN_MS = 10_000;

	/** Saying it now (da-lwz1m). */
	let moved = $state(false);
	$effect(() => {
		if ($move !== 'moved') return;
		moved = true;
		const shown = setTimeout(() => (moved = false), MOVED_SHOWN_MS);
		return () => clearTimeout(shown);
	});

	/**
	 * WHO GETS AN ESCAPE, first to last (da-al892). One key, one meaning:
	 * the first of these that has something to close takes it, and marks
	 * it taken with `preventDefault`.
	 *   1. Help, armed — `help.ts` stops the key in the capture phase, so
	 *      nothing below ever hears it;
	 *   2. an open `<dialog>` (Confirm, Ask, Chooser, a
	 *      Sheet) — the browser's own cancel, which marks nothing, so it is
	 *      asked for by looking;
	 *   3. an open menu (PaneMenu), a custom pane's
	 *      editor, a field's state list or its `+` (CollectWidget), a
	 *      command's subcommands (CommandsWidget);
	 *   4. the log, here;
	 *   5. layout mode asks how to leave it (RootBar.svelte, da-vvcxc);
	 *   6. LAST, the input peels one layer (`peel` in #lib/bar.ts).
	 * The window's listeners run in mount order, not in this one, so the
	 * last two wait for the dispatch to finish and read what it left —
	 * and the peel takes only the line the key was pressed on, never one
	 * written since.
	 */
	/** No slide for a reader who asked for no motion. */
	const still = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
	/**
	 * The command widget slid up from behind the input, and back. `fly` reads
	 * the node's computed style as it starts, a forced layout in the flush of
	 * the tap that moved it (da-rh5oa); this reads nothing.
	 */
	const rise = (_: Element) => ({ duration: still() ? 0 : 160, easing: cubicOut, css: (_t: number, u: number) => `transform: translateY(${u * 100}%)` });
	/**
	 * A plain mouse's wheel turns the commands' one row sideways, as a
	 * trackpad's swipe does, so the end of a long list is in reach (da-l4cjg);
	 * a row that fits is left alone. DayStrip.svelte's pan reads it the same way.
	 */
	function sideways(event: WheelEvent): void {
		const row = (event.currentTarget as HTMLElement).querySelector<HTMLElement>('.bar.commands');
		if (!row || Math.abs(event.deltaY) <= Math.abs(event.deltaX) || row.scrollWidth <= row.clientWidth) return;
		event.preventDefault();
		row.scrollLeft += event.deltaY;
	}
	/**
	 * Whether the command widget is drawn: `commandsOpen`, after the paint of
	 * the frame it moved in. A field pill opens it and its last pill closes it
	 * (da-lnirx), so it would mount and slide in the same frame as the tap
	 * on a field that draws its view, and its `redo --dry-run` go ahead of
	 * that view's own commands (da-rh5oa).
	 */
	let commandsShown = $state(false);
	$effect(() => {
		const open = $commandsOpen;
		let timer: ReturnType<typeof setTimeout> | undefined;
		const frame = requestAnimationFrame(() => (timer = setTimeout(() => (commandsShown = open))));
		return () => {
			cancelAnimationFrame(frame);
			clearTimeout(timer);
		};
	});

	/**
	 * TYPE ANYWHERE (da_sq96wcz1). vividn, 2026-12-20: «on desktop, if I start typing and I'm not in some other text
	 * entry field, the text and focus should go to the input bar». A printable key outside a text entry moves the
	 * focus in the capture phase, so the browser's own insertion lands in the box and the first key is kept. Space
	 * presses a focused control, so only one typed on nothing moves; a dialog, the commands or modify mode keep it.
	 */
	const fine = new MediaQuery('(pointer: fine)', false);
	function typeToBar(event: KeyboardEvent): void {
		const at = event.target as HTMLElement;
		const box = field.querySelector('input');
		if (!fine.current || $editing || $commandsOpen || event.key.length !== 1 || event.ctrlKey || event.metaKey || event.altKey) return;
		if (event.isComposing || event.defaultPrevented || !box || box.closest('[inert]') || !box.checkVisibility()) return;
		if (at.isContentEditable || at.closest('input, textarea, select, dialog') || document.querySelector('dialog:modal')) return;
		if (event.key === ' ' && at !== document.body) return;
		box.focus();
		box.setSelectionRange(box.value.length, box.value.length);
	}

	function onKey(event: KeyboardEvent): void {
		// In modify mode the bar is still but for its pill (da-00c29): Escape is the mode's.
		if ($editing) return;
		// PageUp and PageDown on the box move the bar a state, as a swipe does.
		if ((event.key === 'PageUp' || event.key === 'PageDown') && !$outputless && field.contains(event.target as Node)) {
			event.preventDefault();
			if (event.key === 'PageUp') raise();
			else closeLog();
			return;
		}
		if (event.key !== 'Escape' || event.defaultPrevented) return;
		// The commands are on top, so they go first — after the dispatch,
		// since their own subcommands and flags (CommandsWidget) take the
		// key before them and mounted after this listener.
		if ($commandsOpen) {
			if (!document.querySelector('dialog:modal'))
				setTimeout(() => event.defaultPrevented || commandsOpen.set(false));
			return;
		}
		if ($inLog) {
			closeLog();
			event.preventDefault();
			return;
		}
		if (document.querySelector('dialog:modal')) return;
		// What the line SAYS, not its objects: the refs landing relabel the hid
		// pill as a new one, and a peel skipped for that left the key unheard.
		const line = () => JSON.stringify([$pills.map((p) => [p.id, p.text, !!p.locked]), $text]);
		const was = line();
		setTimeout(() => {
			if (!event.defaultPrevented && was === line()) peel();
		});
	}

	/**
	 * ONE AXIS A TOUCH (da-6lqa6, da-868fq): a touch on the output strip whose
	 * move past `SLOP` px goes up or down (`swipeAxis`, #lib/grip.ts) is the
	 * bar's swipe, and the strip does not scroll under it; one that goes across
	 * first is the strip's, and the bar does not move; between the two, neither
	 * moves until it is one of them. Read from TOUCH events: the strip
	 * scrolls natively, and the browser cancels the pointer it pans with.
	 */
	/** How far a finger goes before its axis is known: the bar's own `DRAG_START` (#lib/grip.ts). */
	const SLOP = 8;
	let began: { x: number; y: number } | null = null;
	let upright = false;

	function onTouchStart(event: TouchEvent): void {
		began = { x: event.touches[0].clientX, y: event.touches[0].clientY };
		upright = false;
	}

	function onTouchMove(event: TouchEvent): void {
		const touch = event.touches[0];
		if (began && touch && Math.hypot(touch.clientX - began.x, touch.clientY - began.y) >= SLOP) {
			const axis = swipeAxis(touch.clientX - began.x, touch.clientY - began.y);
			upright = axis !== 'across';
			if (axis) {
				began = null;
				picked(upright);
			}
		}
		if (upright && event.cancelable) event.preventDefault();
	}

	/**
	 * THE TAB'S SWIPE BY AXIS (da_u6ng35af). vividn, 2026-12-15: «yes by axis
	 * sounds right». Across is the swipe strip's, which hears it as its reach
	 * (`data-strip-reach`, PaneFrame.svelte); up or down is the grip's, told
	 * as the output strip tells it.
	 */
	let tabFrom: { x: number; y: number } | null = null;
	function tabAxis(event: TouchEvent): void {
		const t = event.touches[0];
		if (!tabFrom || !t || Math.hypot(t.clientX - tabFrom.x, t.clientY - tabFrom.y) < SLOP) return;
		const axis = swipeAxis(t.clientX - tabFrom.x, t.clientY - tabFrom.y);
		if (!axis) return;
		picked(axis === 'bar');
		tabFrom = null;
	}

	/** How long Clear is held before it clears (da_if7mtkfc). */
	const CLEAR_MS = 4000;
	/** How many times faster the outline drains than it fills. */
	const DRAIN = 10;
	let outline: SVGRectElement | undefined = $state();
	/**
	 * The press on Clear: the outline flowing round it, whose end is what clears, so the two are one clock.
	 * `raw`, as an `Animation` is no plain object. The button stays enabled till the lift, so a held key's
	 * repeats go to it and not to the line.
	 */
	let holding: Animation | null = $state.raw(null);
	function hold(): void {
		if (holding || !outline) return;
		const press = outline.animate({ strokeDashoffset: [1, 0] }, CLEAR_MS);
		press.onfinish = clearScrollback;
		holding = press;
	}
	/** Let go: short of the end the outline drains back; cleared, the caret goes to the line. */
	function letGo(): void {
		const press = holding;
		holding = null;
		if (!press || !outline) return;
		if (press.playState === 'finished') return focusLine(true);
		// Its own animation: a press reversed before its first frame never ends in Chromium.
		const drawn = Number(press.currentTime ?? 0);
		press.cancel();
		outline.animate({ strokeDashoffset: [1 - drawn / CLEAR_MS, 1] }, drawn / DRAIN);
	}
	function holdPointer(event: PointerEvent): void {
		if (event.button !== 0) return;
		// A finger is captured by what it pressed; let go of, sliding off is a `pointerleave` as a mouse's is.
		const button = event.currentTarget as HTMLElement;
		if (button.hasPointerCapture(event.pointerId)) button.releasePointerCapture(event.pointerId);
		hold();
	}
	const holdKey = (event: KeyboardEvent): void => {
		if ((event.key === 'Enter' || event.key === ' ') && !event.repeat) hold();
	};

	/** What the tab says. */
	const said = $derived($marks && tabWord($marks.words, $marks.failed));

	/** Open, a press outside the bar, the log or a dialog closes it all (da_u6ng35af). */
	$effect(() => {
		if (!$output) return;
		return on(window, 'pointerdown', (event) => {
			if (!(event.target as Element).closest?.('.prompt-bar, .log, dialog, [data-time-bubble], [data-dur-bubble]')) shut();
		}, { capture: true });
	});
</script>

<svelte:window onkeydown={onKey} onkeydowncapture={typeToBar} />

<!-- `grip` is the DRAG, and a drag has no keyboard equivalent to offer:
     everything it reaches — the box, the mark, Open CLI, PageUp,
     PageDown, Escape — is a control or a key of its own. The same action is on the log
     (#lib/BarLog.svelte): one handle, one gesture, one number. -->
<!-- In MODIFY MODE (da-00c29) everything here is inert but the «modify mode»
     pill and its ↺ and ✓, at a widget's scope its two ways out again (the tab's are the modify toolbar's, RootBar.svelte). vividn,
     2026-11-10: «we can put a "modify mode" pill along with (:arrow: revert)
     and (:check: accept) buttons down in the input bar, which should
     otherwise be disabled during modify mode». `data-own-gestures` stills
     the grip: no drag or wheel opens the log meanwhile. -->
<footer
	class="prompt-bar"
	class:alarm={degraded}
	class:still={!!$editing}
		title={degraded ? $storageSentence : undefined}
	data-own-gestures={$editing ? '' : undefined}
	use:grip
>
	{#if $editing?.pane}
		<div class="modify" role="group" aria-label="modify mode">
			<button type="button" class="control way-out" aria-label="reset the changes" title="reset the changes (Escape)" onclick={discard}>{RESET}</button>
			<span>modify mode</span>
			<button type="button" class="control way-out apply" aria-label="apply the changes" title="apply the changes (Enter)" onclick={accept}>{APPLY}</button>
		</div>
	{/if}
	<div class="bar-body" inert={!!$editing}>
	{#if $shown > 0 || ($lowering && $lifted)}
		<!-- It OPENS: its height is the first slice of how far the bar is
		     pulled (#lib/log.ts), so a drag grows it smoothly and the notch
		     is where it has finished. Clipped while it is part-way, from the
		     top: what shows first is the foot of the row, next to the input.
		     While the log closes it is laid out unseen where it will rest
		     (`unseen`), for the log's commands to flow to (da-jzvrp). Its top
		     is the swipe strip's reach, `data-strip-reach` (da-2rk14,
		     PaneFrame.svelte): a swipe there that goes across first moves the
		     root's tab. -->
		<div id="bar-output" class="section output selectable" class:unseen={$shown === 0} data-strip-reach>
			<!-- The touch handlers only watch a touch for its axis. -->
			<!-- svelte-ignore a11y_no_static_element_interactions -->
			<div
				class="roll"
				bind:this={roll}
				onscroll={() => (reread(), fill())}
				ontouchstart={onTouchStart}
				data-picks-axis
				{@attach (el) => on(el, 'touchmove', onTouchMove, { passive: false })}
			>
				<div class="track" bind:this={track}>
					<!-- Empty, it says what it is (da-qu9j8), in its own type, and goes with the first command. -->
					{#if !strip.length}
						<p class="empty">Output section: entries and actions appear here as you make them and can be undone.</p>
					{/if}
					<!-- ROWS OF THE HISTORY, not a second rendering of them.
					     vividn, 2026-09-21: "the output section … should actually
					     *be* the first line of the repl. … It should also have the
					     same format as the rest of the repl." So each group mounts
					     the same `CliEntry` the log does — stamp, echo line and
					     all — and the log ends at the row before the newest
					     (`skip={1}` in BarLog.svelte).

					     ONE GROUP A COMMAND, its documents side by side inside it
					     and a rule between it and the next, under the command's
					     own head: vividn, «make sure that it is clear where the
					     boundaries between different commands are». A group is as
					     wide as the documents it echoed (da-7xp82), never wider
					     than the row, where `+N` holds the rest; a
					     command whose answer is printed text — a table, `sync
					     status` — is a chunk a document's size, its first lines
					     and a `…` that opens the whole (RawChunk.svelte,
					     da_hrii1g0k); an error takes a document's width (da-cjxpv),
					     its last `cap` lines standing on the group's foot. -->
					{#each strip.slice().reverse() as entry (entry)}
						<div class="group" data-ran={entry.ranAt}>
							<CliEntry {entry} cap={12} />
						</div>
					{/each}
				</div>
			</div>
			<!-- A command still running says what it is doing, over the strip: a
			     bare `sync`, what it waits for (da_n1n0lfj4); an upload, how far. -->
			{#if $progress}
				<p class="progress" role="status">{$progress}</p>
			{/if}
		</div>
	{/if}

	<div class="section input">
		{#if wide.current}
			<!-- The clock and the dur bubble, before the `❯` on a wide screen (da_3ly03xq7, da_soo21fn6); a phone's are on the root bar's top line. -->
			<span class="stamp"><TimeBubble dated /><DurBubble /></span>
		{/if}
		<!-- The ACTION strip lives INSIDE this block, so it begins exactly at
		     the `❯` — vividn, 2026-09-18: "put them still in bottom part like
		     this, but over by the >. Over on the right side they are hidden."
		     Absolute positioning cannot find the `❯` from the section, because
		     where the row's items fall depends on the mark's and the clock's
		     widths; inside the block that starts there, `left: 0` IS there. -->
		<div class="prompt" bind:this={field}>
			<Prompt />
		</div>
	</div>

	<!-- THE CLI AND ITS CLEAR, one column at the output section's LEFT end (da_y1ey0y09),
	     each half its height (da_1gl60w6z). vividn, 2026-12-16: «the up arrow
	     and clear buttons somehow ended up on the the input bar rather than
	     the expanded output section … They should also be much bigger»; on
	     2026-12-14: «With the REPL history open, keep these two buttons exactly
	     where they were … change the "Open CLI" button to be "Close CLI" with
	     a down arrow icon». So it stands while the output is open, and at the
	     same place over the log's foot while the log is, beside its last row
	     (CliScrollback.svelte). Clear takes the commands on screen, never an
	     entry, and is held `CLEAR_MS` (da_if7mtkfc), vividn, 2026-12-22: «Let's
	     have "hold to clear" on this button and require holding for 4 seconds.
	     While holding an outline flows around the button until it fills out
	     completely». -->
	{#if $output}
		<div class="ends">
			<button
				type="button"
				class="end"
				aria-label={$inLog ? 'Close CLI' : 'Open CLI'}
				title={$inLog ? 'Close CLI' : 'Open CLI'}
				onclick={$inLog ? closeLog : openLog}
				><span class="icon" aria-hidden="true">{$inLog ? '\u2193' : '\u2191'}</span><span class="word">{$inLog ? 'Close CLI' : 'Open CLI'}</span></button
			>
			<button
				type="button"
				class="end hold"
				title="hold for {CLEAR_MS / 1000} seconds to clear the scrollback: the commands on screen, not your data"
				disabled={!$cli.scrollback.length && !holding}
				onpointerdown={holdPointer}
				onpointerup={letGo}
				onpointerleave={letGo}
				onpointercancel={letGo}
				oncontextmenu={(e) => e.preventDefault()}
				onkeydown={holdKey}
				onkeyup={letGo}
				onblur={letGo}
				><span class="icon" aria-hidden="true">&times;</span><span class="word">hold to clear</span><svg class="outline" aria-hidden="true"
					><rect bind:this={outline} width="100%" height="100%" rx="3" pathLength="1" /></svg
				></button
			>
		</div>
	{/if}
	{#if commandsShown}
		<!-- Clipped at the input's top, so it slides out from behind it. Its
		     buttons stand in one row scrolled sideways (da-qzzox), and a swipe
		     or a wheel on them is theirs: the bar's grip leaves it alone (da-m9zo7). -->
		<div class="commands-over" data-own-gestures onwheel={sideways}>
			<div
				id="bar-commands"
				class="commands"
				transition:rise
			>
				<CommandPane epoch={$epoch} key="bar:commands" palette />
			</div>
		</div>
	{/if}
	<!-- THE TAB (da-d4tqt, da-k5kwu, da-sz4f6): a press opens the output or
	     closes it, a swipe up or down on it is the bar's own (`use:grip`), one
	     across the swipe strip's (`tabAxis`), and closed, what the last command
	     said stands in it. -->
	{#if !$outputless && !$inLog}
		<button
			type="button"
			class="reopen"
			class:open={$output}
			class:failed={!$output && $marks?.failed}
			aria-label={$output ? 'hide the output' : 'show the output'}
			title={$output ? 'hide the output' : 'show the output'}
			onclick={$output ? closeLog : $marks?.failed ? openOutput : raise}
			data-strip-reach
			data-picks-axis
			ontouchstart={(e) => (tabFrom = { x: e.touches[0].clientX, y: e.touches[0].clientY })}
			ontouchmove={tabAxis}
		>
			<!-- Keyed on the object, so a second command restarts the fade. -->
			{#key $marks}
				{#if $output || !said}
					<span class="recent">recent</span>
				{:else}
					<span class="said" style="--fade: {$marks?.failed ? ERROR_MS : ACTION_MS}ms">
						{#if said.failed}<span class="chip">ERROR!</span>{:else}{#if said.action}<span
									class="action"
									style:color={said.action.color}>{said.action.text}</span
								>{/if}{#if said.time}<span class="time">{said.time}</span>{/if}<span class="rest"
								>{#each said.parts as part, i (i)}{#if i},{' '}{/if}{#if part.action}<span
											class="action"
											style:color={part.action.color}>{part.action.text}</span
										>{' '}{/if}{#if part.time}{part.time}{' '}{/if}<Runs runs={part.what} />{/each}</span
							>{/if}
					</span>
				{/if}
			{/key}
		</button>
	{/if}
	</div>
	<!-- The storage sentence in words, while entries would not survive a
	     reload: a title is never seen on a phone, and an orange edge says
	     nothing to a reader who has not been told what it means (da-lkhwp). -->
	{#if degraded}
		<p class="unsaved" role="alert">{$storageSentence}</p>
	{:else if $undoRefused}
		<p class="moved undo-refused" role="status">{REFUSED_UNDO}</p>
	{:else if moved}
		<p class="moved" role="status">{MOVED_SENTENCE}</p>
	{/if}
</footer>

<style>
	/* The bar's content, in a box of no box of its own, so `inert` reaches all of it at once. */
	.bar-body {
		display: contents;
	}

	.prompt-bar.still .bar-body > :global(*) {
		opacity: 0.4;
	}

	/* The `❯` is under the pill's ↺, so it goes while the pill shows (da-4ohov):
	   dimmed, half of it peeked out from under the ↺. */
	.prompt-bar.still :global(button.prompt) {
		visibility: hidden;
	}

	/* The pill, over the middle of the input row. */
	.modify {
		position: absolute;
		inset-inline: 0;
		bottom: 0;
		z-index: 2;
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 0.5rem;
		height: var(--input-height);
		pointer-events: none;
	}

	.modify > * {
		pointer-events: auto;
	}

	.modify span {
		padding: 0.15rem 0.7rem;
		border: 1px solid var(--accent);
		border-radius: 999px;
		color: var(--accent);
		background: var(--ground);
		font-size: 0.8rem;
		letter-spacing: 0.06em;
		white-space: nowrap;
	}

	.way-out {
		block-size: 28px;
		min-inline-size: 28px;
		color: var(--accent);
		border-color: var(--accent);
		background: var(--ground);
	}

	.way-out.apply {
		background: var(--accent);
		color: var(--page);
		font-weight: 700;
	}

	.prompt-bar {
		position: relative;
		display: flex;
		flex-direction: column;
		flex: none;
		/* The two sections, summed on the shell — which is also where the
		   dashboard's own height is taken from that sum
		   (routes/+layout.svelte). */
		height: var(--bar-height);
		min-width: 0;
		background: var(--ground);
		border-top: var(--bar-rule) solid var(--rule);
		/* The bar is a vertical handle: the browser may pan it sideways (a
		   long line in the box) but never up and down, which is ours. */
		touch-action: pan-x;
	}

	/* AND AGAIN ON THE BOX, because the box is a scroll container now.
	   `touch-action` is resolved from the touch's target up to the NEAREST
	   SCROLL CONTAINER and no further — so once `.field` became one (the
	   pills ride its run, Prompt.svelte), the bar's own `pan-x` stopped
	   being consulted for a touch that lands on the box, `.field`'s `auto`
	   let the browser claim a vertical pan, and the drag died on the
	   `pointercancel` that followed the first move. vremya measured it on
	   PR #46 with a real finger: seven drags from the box, `pointermove 1,
	   pointercancel 1`, the bar back at 0 every time, while the same drag
	   from the clock or the mark opened the log.

	   `pan-x` is what this box wants anyway — sideways is exactly the scroll
	   the pills are reached by, and up and down is the bar's. */
	.section.input :global(.field) {
		touch-action: pan-x;
	}

	/* Orange rather than red: "your data is not safe yet" is a warning
	   about the future, not a report of a failure. Visible from across a
	   desk (PaneFrame.svelte's alarm). */
	.prompt-bar.alarm {
		border-top-color: var(--alarm);
		box-shadow: 0 -1px 0 var(--alarm) inset;
	}

	/* Over the dashboard's foot, never in the bar's own fixed height; a tap
	   goes through it to what is under. Above the bar's rule and the root's
	   swipe strip where it stands (`--strip-height`, PaneFrame.svelte), which
	   hid the last line on a phone (da-ahwmc). */
	.unsaved,
	.moved {
		position: absolute;
		inset-inline: 0;
		bottom: calc(100% + var(--shown, 0px) + var(--bar-rule) + var(--strip-height, 0px));
		z-index: 3;
		margin: 0;
		padding: 0.2rem 0.5rem;
		background: var(--alarm);
		color: #000;
		font-size: 0.8rem;
		pointer-events: none;
	}

	.moved {
		background: var(--accent);
	}

	/* vividn, 2026-09-18: "decrease margin between db/logo and clock, they are
	   different colors so they can be almost touching". So the row's gap is
	   the SMALL one and the things that do want air ask for it themselves
	   (the box, below) — rather than one generous gap paid for four times. */
	.section {
		display: flex;
		align-items: center;
		/* Between the row's items. It went to almost nothing — vividn, 2026-09-18:
		   "they can be almost touching" — and came back on 2026-09-21, when
		   almost-touching turned out to read as one string on a phone and to
		   put the mark's hover arrow over the clock. */
		gap: 0.5rem;
		min-width: 0;
		padding: 0 0.9rem 0 0.5rem;
	}

	/* A phone's bar keeps the narrow edges it had while the mark and the clock stood in it (da-olnyy), so the
	   output holds two commands abreast at 390px (bar-strip.test.mjs). */
	@media (max-width: 480px) {
		.section {
			gap: 0.4rem;
			padding-inline: 0.25rem 0.4rem;
		}

		.prompt :global(.line) {
			gap: 0.3rem;
			padding-inline: 0;
		}
	}

	.stamp {
		flex: none;
		display: flex;
		align-items: center;
		color: var(--ink-bright);
		font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
		font-size: 1.05rem;
		font-variant-numeric: tabular-nums;
		white-space: nowrap;
	}

	/* A width that holds each of its faces, so the prompt stays put. */
	.stamp :global([data-dur-bubble]) {
		min-inline-size: 10.5ch;
		font-size: 0.85em;
	}

	/* The one seam that still wants air: what is typed, away from the clock. */
	.section.input .prompt {
		margin-left: 0.35rem;
	}

	/* The row's items are CENTRED IN THE WHOLE SECTION. vividn, 2026-09-18:
	   "Right now in the input section, all the text is at the very top of the
	   bar and there is a huge margin on the bottom. Center the text vertically
	   in the input section." They used to centre in what was left above a
	   `padding-bottom` the width of the ACTION strip, which put them a strip's
	   half-height too high and left the strip's whole height empty when no
	   command had answered.

	   So there is no padding, and the strip OVERLAYS the bottom of the row
	   instead — it is 0.7rem type on the last few px of a 2.9rem row, under
	   the line's own descender space and beside nothing, because the words
	   begin at the `❯` and the box's text begins after it. */
	.section.input {
		position: relative;
		flex: none;
		height: var(--input-height);
		padding-block-end: var(--clock-room);
	}

	/* Two big buttons stacked, each half the output section's height, at its
	   left end, under the tab, over the output and over the log's foot alike. */
	.ends {
		position: absolute;
		left: 0;
		bottom: var(--input-height);
		z-index: 21;
		display: flex;
		flex-direction: column;
		box-sizing: border-box;
		width: var(--ends-width);
		height: calc(var(--output-height) - 1px);
		padding: 2px;
		gap: 2px;
		background: var(--output-ground);
		font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
		font-size: 0.7rem;
	}

	.end {
		flex: 1;
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		min-height: 0;
		padding: 0;
		background: var(--ground);
		border: 1px solid var(--rule);
		border-radius: 4px;
		color: var(--muted);
		font: inherit;
		line-height: 1;
		cursor: pointer;
	}

	.end .icon {
		font-size: 1.3rem;
	}

	/* A phone: its words on two lines in the narrower column (`--ends-width`), a step smaller. */
	@media (max-width: 479px) {
		.end {
			font-size: 0.65rem;
		}

		.end .icon {
			font-size: 1rem;
		}
	}

	/* A long press is this button's: no text selected, no callout. */
	.hold {
		position: relative;
		user-select: none;
		-webkit-user-select: none;
		-webkit-touch-callout: none;
	}

	/* On the button's border, from its top left corner clockwise; nothing of it at rest. */
	.outline {
		position: absolute;
		inset: 0;
		width: 100%;
		height: 100%;
		overflow: visible;
		pointer-events: none;
	}

	.outline rect {
		fill: none;
		stroke: var(--accent-bright);
		stroke-width: 2px;
		stroke-dasharray: 1;
		stroke-dashoffset: 1;
	}

	.end:hover:not(:disabled),
	.end:focus-visible {
		color: var(--ink-bright);
		border-color: var(--accent);
	}

	.end:disabled {
		opacity: 0.5;
		cursor: default;
	}

	/* Output only, and the full width of the bar. */
	/* As tall as the bar is open, not a fixed height: the first
	   `--output-height` px of the pull ARE this section growing (`--shown`,
	   set on the shell). Clipped, and anchored at the BOTTOM, so a half-open
	   one shows the foot of what it says, next to the input, rather than
	   squashing it. The rule under it is the seam to the input row. */
	.section.output {
		/* Over the dashboard's foot, never in the bar's height (da_u6ng35af). */
		position: absolute;
		inset-inline: 0;
		bottom: var(--input-height);
		z-index: 20;
		flex-direction: column;
		align-items: stretch;
		justify-content: flex-end;
		height: var(--shown, 0px);
		overflow: hidden;
		border-bottom: 1px solid var(--tint);
		/* SET APART FROM THE INPUT ROW (da-qu9j8): a ground a step towards
		   `--tint`, between two grounds every ink is held legible on
		   (brand.test.mjs). vividn, 2026-11-11: «a background texture/slightly
		   different color to differentiate it more from the input bar». The
		   token is app.css's, so ansi.ts lifts a field's text to read on it. */
		background: var(--output-ground);
	}

	/* Where it rests at the notch, over the input, and not drawn. */
	.section.output.unseen {
		height: var(--output-height);
		visibility: hidden;
		pointer-events: none;
	}

	/* THE STRIP (da-qua5g): one row of commands that scrolls sideways, the
	   row's whole height — the section's, less the rule under it. A size
	   container, so a group is sized in shares of the row (`cqw`) and
	   never by what it holds. `pan-x` again because this is a scroll
	   container, and `touch-action` stops at the nearest one (see `.field`
	   above): sideways is the strip's, up and down the bar's. */
	.roll {
		flex: none;
		box-sizing: border-box;
		height: calc(var(--output-height) - 1px);
		/* The newest stands clear of Open CLI and Clear (`.ends`). */
		margin-left: var(--ends-width);
		padding-block: var(--output-pad);
		/* The strip's type, a step down from the input's (da-7xp82), and the
		   line the section's height is counted in (routes/+layout.svelte). */
		font-size: var(--output-font);
		line-height: 1.35;
		overflow-x: auto;
		overflow-y: hidden;
		overscroll-behavior-x: none;
		scrollbar-width: thin;
		container-type: inline-size;
		touch-action: pan-x;
		position: relative;
		z-index: 1;
		background: var(--output-ground);
		/* What stands on a frame's border hides it with the ground under it (CliEntry.svelte). */
		--ground: var(--output-ground);
	}

	.progress {
		position: absolute;
		inset: auto 0 0 0;
		margin: 0;
		padding: 0.2rem 0.5rem;
		background: var(--output-ground);
		color: var(--muted);
		font-size: var(--output-font);
		overflow: hidden;
		white-space: nowrap;
		text-overflow: ellipsis;
	}

	/* What the section is, while it holds nothing: quiet, and legible. */
	.empty {
		flex: none;
		box-sizing: border-box;
		width: 100cqw;
		align-self: center;
		margin: 0;
		padding-inline: 0.5rem;
		color: var(--muted);
		white-space: normal;
		text-align: center;
	}

	/* At least the row's width, the newest first at its left end. */
	.track {
		display: flex;
		width: max-content;
		min-width: 100%;
		height: 100%;
	}

	/* A COLUMN, because a group is a row of the history (CliEntry.svelte):
	   its head — the command — sits ABOVE what the command
	   answered, exactly as it does in the log, and the entry stands on its
	   foot, as a terminal's last answer stands on the prompt. */
	/* AS WIDE AS WHAT IT SAYS (da-7xp82): vividn, «so that it is not so wide.
	   That way we can fit multiple entries in view more easily on mobile».
	   A group was 21rem a document whatever it held; it is now its
	   documents' own width, never past the row's, and never less than
	   20ch, which leaves its head the command's first words after the `❯`
	   and keeps two whole on a 390px phone. A longer command does not widen it: it is cut. */
	.group {
		display: flex;
		flex-direction: column;
		justify-content: flex-end;
		flex: none;
		width: max-content;
		min-width: min(20ch, 100cqw);
		max-width: 100cqw;
		height: 100%;
		/* Sideways only: the time and the undo stand half out of the frame's
		   foot (CliEntry.svelte), and what overflows it is cut by what holds it. */
		overflow-x: clip;
	}

	/* Neither the command nor what it printed widens a group: an error wraps at the
	   width a document's group takes (da-cjxpv). vividn, 2026-12-06: «when a
	   command errors, it takes up the whole width of the output section.
	   Let's make that much smaller, it should probably be just the size of a
	   standard command output». */
	.group :global(:is(.head, .raw)) {
		width: 0;
		min-width: 100%;
	}

	/* The command's frame is the group's whole height (CliEntry.svelte,
	   da-hxjrk): the head at its top, what the command answered under it,
	   and what does not fit cut by what holds it (`.docs`, and `.raw`,
	   which keeps its last lines): not by the frame, whose command, time
	   and step stand half outside it. */
	.group :global(.frame) {
		display: flex;
		flex-direction: column;
		flex: 1;
		min-height: 0;
		/* A step brighter than the history's, to stand out on the section's ground (da-qu9j8). */
		border-color: var(--muted);
	}

	/* What Docs.svelte measures for its `+N` and its brace is the room the
	   row may give, the row's width, not the documents' own. */
	.group :global(.docs .room) {
		width: 100cqw;
	}

	/* Each document its own width, not an equal share of the group's, and
	   never less than its label's, which stands out of the flow on its border
	   and so widens nothing: the verb, its dot and the hid (Doc.svelte). */
	.group :global(.docs > .doc) {
		flex: 0 1 auto;
		min-width: 8.4em;
	}

	/* The entry's type in the strip (routes/+layout.svelte, da-f5vhr), not the
	   1rem the history reads documents at; the brace's rows keep their own
	   size (Doc.svelte). */
	.group :global(.doc) {
		font-size: var(--output-doc-font);
		line-height: inherit;
	}

	/* The documents take what the head leaves of the frame. */
	.group :global(.frame > .docs) {
		flex: 1;
		min-height: 0;
		height: auto;
	}

	/* A long value is cut, rather than widening its command's group. */
	.group :global(.doc .rows) {
		max-width: 16rem;
	}

	/* THE BOUNDARY between two commands is their frames' (CliEntry.svelte),
	   with a gap between them. */
	.group + .group {
		margin-left: 0.5rem;
	}

	/* The raw lines take what the head leaves and keep the LAST of them:
	   `cap` asks for more than fit, and RawLines' column stands on its foot,
	   so the overflow is cut from the top (one line wrapped past the room,
	   from its end). */
	.group :global(.raw) {
		flex: 0 1 auto;
		min-height: 0;
		overflow: hidden;
	}

	.section.output :global(.result) {
		flex: 1;
		height: 100%;
	}

	/* The rest of the row, and never less than this: a command line you
	   cannot read what you typed in is not a command line (the bead's trap,
	   and fit.test.mjs's claim at rest). 9rem is about thirteen characters
	   at the prompt's own size. */
	/* Stretched and RELATIVE, because the ACTION strip hangs off its bottom
	   edge and the `❯` is its left edge. The line inside still centres. */
	.prompt {
		position: relative;
		display: flex;
		align-items: center;
		align-self: stretch;
		flex: 1;
		min-width: 9rem;
	}

	/* The row's own padding. There is no `border-top: none` here any more:
	   the line no longer draws a rule for this row to take away
	   (Prompt.svelte). An override was the wrong shape — Svelte bumps a
	   scoped selector's specificity, so it lost, and a hairline the code
	   said was gone was drawn from the `❯` to the right edge for as long as
	   something else happened to cover it (vremya on PR #46). It is
	   asserted computed in bar.test.mjs. */
	.prompt :global(.line) {
		flex: 1;
		min-width: 0;
		padding: 0 0.2rem;
	}

	/* The tab: it comes out of the bar's top edge at the far left, its
	   own ground covering the rule under it, and fits its six characters.
	   vividn, 2026-10-30: «It should just come right out of the border of the
	   input widget. The text on it will always have exactly 6 characters so it
	   can be made to fit the text exactly and needs very small margins». No
	   higher than the nowview's handles leave (reachable.test). A finger's
	   24px goes on down into the row unseen, under the box's own controls
	   (Prompt.svelte). */
	.reopen {
		--tab-reach: 10px;
		position: absolute;
		left: 0;
		bottom: calc(var(--input-height) + var(--shown, 0px));
		z-index: 21;
		display: flex;
		align-items: center;
		justify-content: center;
		/* Much wider at rest, and as wide as the action asks up to 80% of the
		   bar (da_u6ng35af). */
		min-width: 9rem;
		max-width: 80%;
		box-sizing: border-box;
		height: 14px;
		padding: 0 0.4rem;
		background: var(--ground);
		border: 1px solid var(--rule);
		border-width: 1px 1px 0 0;
		border-radius: 0 4px 0 0;
		color: var(--quiet);
		font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
		font-size: 0.7rem;
		line-height: 1;
		cursor: grab;
	}
	.reopen::after {
		content: '';
		position: absolute;
		inset: 0 0 calc(-1 * var(--tab-reach));
	}
	/* Open, what is under it is a command, its undo or its words: a finger's
	   reach goes up instead. */
	.reopen.open::after {
		inset: calc(-1 * var(--tab-reach)) 0 0;
	}
	/* vividn, 2026-10-31: «increase the size of the output section tab as well
	   so that the text can be bigger and more readable»: 1.3×, with the swipe
	   strip it stands in, and still a finger's 24px where it is pressed. */
	@media (pointer: coarse) {
		.reopen {
			--tab-reach: 6px;
			height: 18px;
			font-size: 0.91rem;
		}
	}
	/* Held bright for most of its life and then gone: a word that fades
	   evenly from the first second reads as unimportant for fourteen of
	   them. */
	.said {
		display: flex;
		gap: 1ch;
		min-width: 0;
		white-space: nowrap;
		animation: mark-fade var(--fade) ease-out forwards;
	}
	/* The action and the time are never cut; the field and the state are, from the end. */
	.said > :not(.rest) {
		flex: none;
	}
	/* `pre`: the runs are the CLI's, spaces and blank chips (a change's before) included. */
	.rest {
		min-width: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: pre;
		color: var(--ink);
	}
	@keyframes mark-fade {
		0%,
		80% {
			opacity: 1;
		}
		100% {
			opacity: 0;
		}
	}
	/* datum's own color for the tag, inline from `action_color` (da-ckw3);
	   this is the fallback for a module too old to publish one. */
	.action {
		color: var(--accent-bright);
		white-space: nowrap;
	}
	.chip {
		background: var(--error);
		border-radius: 2px;
		color: var(--page);
		font-weight: 700;
	}
	.reopen:hover,
	.reopen:focus-visible {
		color: var(--accent-bright);
	}

	.commands-over {
		position: absolute;
		left: 0;
		right: 0;
		bottom: var(--input-height);
		z-index: 22;
		height: var(--output-height);
		overflow: hidden;
	}

	.commands {
		display: flex;
		height: 100%;
		background: var(--ground);
		border-top: 1px solid var(--accent);
		border-bottom: 1px solid var(--tint);
	}

	/* A scroll that reaches the end of the buttons stops there, and never
	   goes on to the page. */
	.commands :global(.bar) {
		overscroll-behavior: contain;
	}

	/* Shown, then gone at the same moment, for a reader who asked for no
	   animation — the store's timer is what actually takes it away. */
	@media (prefers-reduced-motion: reduce) {
		.said {
			animation: none;
		}
	}

</style>
