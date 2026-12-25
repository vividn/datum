<!--
	THE command line: the caret, the box, the pills that ride after what is
	typed in it, and the Enter that runs it.

	It is drawn in two places and it is ONE line (da-3zon): the bottom bar
	(PromptBar.svelte) and every `input` widget on the page
	(layout/InputWidget.svelte). The box binds straight to `text` in
	#lib/bar.ts and Enter calls `submitLine` there, so nothing here is a
	copy of anything — type in either and both show it, Enter in either
	runs it, and both empty together. Two local strings synced by effects is
	how two boxes drift by a keystroke.

	The clock left in da-xfa4: it is BESIDE the logo now (da-ckw3), on this
	one row, almost touching it — vividn: "decrease margin between db/logo and
	clock, they are different colors so they can be almost touching".

	Enter empties the box the way a shell consumes a line. Up and down walk
	the history every prompt shares (#lib/cliStore.ts), shell-style: the
	draft you were typing is kept and handed back when you walk past the
	newest entry — kept per BOX, since it is what this reader was in the
	middle of typing here.

	THERE IS NO PLACEHOLDER while the database is open. vividn, 2026-09-14:
	"Let's get rid of the always present placeholder `occur coffee cups=2`,
	that doesn't add to the experience for new users and is annoying for
	non-new users." This supersedes da-e5u7, which chose that text after
	the one before it (`occur coffee 2 cups`) turned out not to parse: the
	worked examples the empty CLI widget offers are still there, run by
	`hints.test.mjs`, and they are where a first command comes from now.
	`starting…` stays: that one says STATE, not example, and the box takes
	input under it all the same, run once datum is ready (da-xlbte).

	`ghost` is a command the reader did not type, shown for about a second
	where the placeholder was and fading out of it (da-jprg). A span over
	the box rather than the placeholder itself because Firefox animates
	neither a transition nor a keyframe on `::placeholder` — measured
	2026-09-14 on chromium 1223, webkit 2336 and firefox 1538, where only
	the first two interpolate. It is never the input's value: the box is
	the reader's, and the moment they touch a key the ghost is gone.

	THE PILLS ride just after the typed text (da-xfa4). vividn: "move the -t
	pills to be just slightly to the right of the >, so that they are
	visible as you type text (they can move to the right as you type more
	text)". Following the text needs the text's width, and `field-sizing:
	content` is not everywhere it has to work — measured 2026-09-14:
	chromium 1223 has it, webkit 2336 and firefox 1538 do not — so the
	width comes from a hidden MIRROR span in the box's own font, which
	every engine can measure. The mirror carries the ghost's line while a
	ghost is up, so the pills are part of the ghost and go back leftward
	when it fades. Each instance measures its OWN text, so a widget's pills
	sit past what was typed in the widget.

	THE PILLS ARE ELEMENTS OF THE LINE (da-0eqgg). vividn, 2026-11-06: «you
	should be able to put text on any side of or in between the pills, like
	the pills are just elements in the text. So if I click after all the
	pills the cursor should go there», and «pressing backspace when the cursor
	is immediately after a pill should delete it». The line is `text`, then
	each argument pill and what is typed after it (`after`, #lib/bar.ts). ONE
	box still holds the caret, wherever it stands: it is the segment the caret
	is in, put among the pills by its flex `order`, and every other segment is
	drawn as text that a press moves the box into. One element, so every
	caller of the box — `focusLine`, a test's `.prompt-bar input` — keeps
	finding the one it found. A pill is one character to the caret: an arrow
	at a segment's edge crosses it, Backspace after it takes it, and its text
	joins the segment before. A selection stays within one segment.

	A CHOSEN FIELD HEADS THE LINE (da_ljl0j4av): with nothing typed before it,
	it and its state are the bar's first sections (`head`, Segments.svelte) and
	the caret starts after them, so what is typed is the field's argument and
	the bar as shown is still what runs (da-6xpff). Words typed before it, or
	the caret put there by an arrow, stand before it, and it is the same
	section after them, in the line.

	When text and pills outgrow the box the pills KEEP following: they go
	off the right edge, and the reader scrolls the line rightward to reach
	them, exactly as they would to read the end of what they typed. vividn,
	2026-09-18: "They should never go over the > at all. They should be to
	right, and just go off the right edge of the screen." Text and pills are
	ONE STRIP in one scrollport (`.field` and `.run` below), so that is one
	scroll and not two. (Two earlier rules stood here and he has ruled out
	both: parking the pills at the box's right edge, and letting them reach
	back over the `❯` that stood before the line.)

	The time's and a whole day's pills, the length and `-m` are not here: the bubbles are them (`bubbled`, #lib/bar.ts).

	ITS KEYS ARE BOXES after it (da_ljl0j4av), vividn, 2026-12-24: «if it has
	required or optional keys they also appear as boxes afterwards. (required
	with a solid border), optional with dotted (and ghost text default if a
	default exists) the name of the key appears on the top border of these
	boxes». The segment after the heads is still one text, the words that run;
	it is drawn a word at a time (`tokens`), and the box is the word the caret
	is in, so a space goes on to the next key's and an arrow or Backspace at
	its start back to the one before.

	THE KEY FRAMES (da-31d1d, #lib/keyframes.ts): on `occur|start|add
	<field>` or `switch <field> <state>` (never `end`, da-o4jaa) for a field
	whose spec declares keys, each key written on the line — a bare value,
	which the CLI binds in order (da-p3hxn), or a `key=value` — is outlined
	where it stands, drawn over the text by a copy of it in the box's font,
	and each key still to write waits in a frame after the text, before the
	pills — its name, and a default as ghost text. An assigned key is fixed
	and gets none. A required key's frame is solid in the accent, the rest
	dashed in the quiet line. A space in an empty frame skips it, but not
	inside quotes; Enter takes an empty `key=` off, and the CLI fills the
	defaults.

	A PASTE OF SEVERAL LINES runs them (da-jxfdw): an agent that cannot run
	commands writes its person a setup to paste here, and a one-line box
	would join it into one line that fails. Each line runs in order as if
	typed and entered, blank lines and `#` lines skipped; the first that
	fails stops it, and stays in the box with the lines after it held
	behind it (`+N`), so Enter, once it is fixed, goes on from there.

	THE × CLEARS THE LINE, the text and every pill, locked too (`clearLine`,
	da-al892), and stands before it while either is there. It was the bar's
	`❯`, a button that opened the output (da-xw655, da_zyy0ghv5) and unfolded
	into the × over text (da-gf5xx), vividn, 2026-11-07: «Then we can remove the
	clearing x on the right side», so it is the line's only clear, and stayed as
	the `❯` went (da_dkv7xpp7), vividn, 2026-12-24: «Let's remove the (>) on the
	input bar. I always really liked it, but I think is its time to go. the
	output section can instead be opened by flicking up on the input/output
	preview bar» (PromptBar.svelte). An input widget's `❯` stays the mark it
	was: the widget is over nothing.
-->
<script lang="ts">
	import { onMount, tick, untrack } from 'svelte';
	import { MediaQuery } from 'svelte/reactivity';
	import { act } from '#lib/act.ts';
	import {
		after,
		bubbled,
		CLOCK_ID,
		clearLine,
		fixed,
		ghost,
		joinAt,
		lineArgs,
		lineOf,
		pills,
		registerLine,
		removePill,
		role as barRole,
		segments,
		spent,
		submitLine,
		text,
		typed as words,
		unfixed,
		type Pill as Chosen
	} from '#lib/bar.ts';
	import { fits, roleOf, valuedFlags } from '#lib/commands.ts';
	import { PHONE_WIDTH } from '#lib/layout/defaults.ts';
	import Pill from '#lib/Pill.svelte';
	import Segments from '#lib/Segments.svelte';
	import { fields, grammar, ready } from '#lib/layout/engine.ts';
	import { advance, complete, framesOf, writes, type Frame } from '#lib/keyframes.ts';
	import { cursor as pointedTo, pointAt, timeArg, type Cursor } from '#lib/cursor.ts';
	import { DATUM_SPACE, shellJoin, shellSpans, shellSplit } from '#lib/shellSplit.ts';
	import { readTime } from '#lib/timeRead.ts';
	import { cli } from '#lib/cliStore.ts';

	let {
		/**
		 * True in an input widget. It is where a focus that nobody clicked
		 * goes while one is on screen (`focusLine` in #lib/bar.ts).
		 */
		widget = false,
		/** The pills that head the line, which the bar draws at its own left edge. */
		head = $bindable([])
	}: { widget?: boolean; head?: Chosen[] } = $props();

	/** The ×: there is text or a pill on the line. A bubble's pill is not on it. */
	const clears = $derived(!widget && (!!$text || $pills.some((p) => !bubbled(p))));

	/** The air between what is typed and the first pill. */
	const GAP = 10;
	/** Room for the caret past the last character, so it is never clipped. */
	const CARET = 3;

	/** Index into the history, or -1 while editing a fresh line. */
	let cursor = -1;
	let draft = '';
	/** A pasted block's lines after the one in the box, which Enter runs next. */
	let held: string[] = $state([]);

	let box: HTMLInputElement;
	/** The scrollport: `.field`, which the run is longer than. */
	let port: HTMLElement;
	let textWidth = $state(0);
	let lineWidth = $state(0);

	onMount(() => registerLine(box, widget));

	/**
	 * The keyboard back (da-k34p). A command button focuses the box with
	 * `inputmode="none"` (`focusLine`); a `none` left behind is a prompt
	 * nobody can type in on a phone. So it goes on pointerdown — before the
	 * browser handles the tap, so the keyboard opens on THAT tap — on blur,
	 * and whenever the line is empty again.
	 */
	const keyboard = () => box?.removeAttribute('inputmode');
	$effect.pre(() => {
		if (!$text) untrack(keyboard);
	});
	$effect.pre(() => {
		if (!$text) held = [];
	});

	/**
	 * The pills by ROLE (da-tu30m): context stands before the box like a
	 * breadcrumb — where the line is, not what is in it — and the
	 * arguments ride after the text, where they go into the argv. A phone's
	 * bar has its context in the strip under it (LastStrip.svelte).
	 */
	const wide = new MediaQuery(`(min-width: ${PHONE_WIDTH + 1}px)`);
	const context = $derived(widget || wide.current ? $pills.filter((p) => roleOf(p, $pills) === 'context') : []);
	const args = $derived(lineArgs($pills));

	/**
	 * Where the box stands (da-0eqgg): after the pill with this id, before
	 * every pill (null), or at the line's start (undefined), which is after
	 * the pills that head it. An id, so a pill taken away elsewhere does not
	 * move the caret to another segment; one gone puts it back at the start.
	 */
	let seatId: string | null | undefined = $state();
	const segOf = (i: number): string => $segments[i] ?? '';
	/** The bar under a screen's role (`role`, #lib/bar.ts): its text is no command, so nothing of a command's reads it. */
	const roled = $derived(!!$barRole && !widget);
	/** The field with no words before it, and its state with none between. */
	const heads = $derived.by(() => {
		if (args[0]?.kind !== 'field' || (!roled && ($text.trim() || seatId === null))) return [];
		return args.slice(0, args[1]?.kind === 'state' && !segOf(1).trim() ? 2 : 1);
	});
	$effect.pre(() => void (head = heads));
	// Before a field that is gone is no place: the next one heads the line.
	$effect.pre(() => {
		if (seatId === null && args[0]?.kind !== 'field') seatId = undefined;
	});
	const seat = $derived(Math.max(roled ? 0 : heads.length, seatId ? args.findIndex((p) => p.id === seatId) + 1 : 0));
	/** The first segment after the heads, a command's words: `text` where nothing heads the line. */
	const base = $derived(roled ? 0 : heads.length);
	/** What the heads stand for before it, as the command its keys are typed after. */
	const prefix = $derived.by(() => {
		const kind = base && $fields.find((b) => b.field === heads[0].text)?.shape.kind;
		return kind ? [kind === 'on/off' ? 'on' : kind, shellJoin([heads[0].text]), ...heads.slice(1).map((p) => p.text), ''].join(' ') : '';
	});
	/** The flags whose next word is their value, which no key's frame takes. */
	const valued = $derived(valuedFlags($grammar?.get((prefix || $text).trimStart().split(/\s/)[0])));
	const keys = $derived(prefix ? framesOf(prefix + segOf(base), $fields, valued) : null);
	/** That segment's words where the field has keys, the empty one at its end too, each with the key it falls to; a `key=` is its box's name, not its text. */
	const tokens = $derived.by(() => {
		if (!keys) return null;
		const line = prefix + segOf(base);
		const { tokens: all, quoted } = shellSpans(line);
		const out: { from: number; to: number; frame?: Frame }[] = all
			.filter((t) => t.from >= prefix.length)
			.map((t) => {
				const frame = keys.find((f) => f.from === t.from);
				const named = frame && line.startsWith(writes(frame), t.from) ? writes(frame).length : 0;
				return { from: t.from + named - prefix.length, to: t.to - prefix.length, frame };
			});
		const end = segOf(base).length;
		if (!quoted && DATUM_SPACE.test(line.slice(-1)))
			out.push({ from: end, to: end, frame: valued.includes(all.at(-1)!.text) ? undefined : keys.find((f) => f.from === undefined) });
		return out;
	});
	/** The word the box is in, by its place; the last unless the caret went back to another. */
	let chosen: number | undefined = $state();
	const at = $derived(tokens && seat === base ? Math.min(chosen ?? Infinity, tokens.length - 1) : -1);
	const open = $derived(tokens?.[at]);
	/** Where the box's text starts in its segment, and that text. */
	const from = $derived(open?.from ?? 0);
	const boxed = $derived(open ? segOf(seat).slice(open.from, open.to) : segOf(seat));
	const setBoxed = (value: string): void => setSeg(seat, open ? segOf(seat).slice(0, open.from) + value + segOf(seat).slice(open.to) : value);
	/** The caret's place in its segment. */
	const offset = (): number => (box.selectionStart ?? 0) - lead.length + from;

	/** The segment left of the box: the heads are crossed as one. */
	const left = $derived(seat === heads.length ? 0 : seat - 1);
	const idOf = (i: number): string | null => (i ? args[i - 1].id : null);
	function setSeg(i: number, value: string): void {
		if (!i) $text = value;
		else after.update((tails) => ({ ...tails, [args[i - 1].id]: value }));
	}

	/**
	 * A pill's stand-in in the box (da-tv0ba): a phone keyboard's cursor drag
	 * (iOS's held space bar, Gboard's swipe) moves the caret through the
	 * selection and sends no key, and a caret stops at the ends of the box's
	 * value. So the value is the segment between a zero-width space for each
	 * pill beside it, which the caret can step onto, and `moved` crosses the
	 * pill when it does. Never in what is stored or run: `typed` takes them
	 * off, and only them, since a field name may hold one (`my\u200Bcoffee` in
	 * tests/fixtures/field-name.json, which fieldname.test.mjs types here).
	 * Only on a touch screen, where such a keyboard is: elsewhere the box holds
	 * its text alone, as it always did, and the arrows cross (`onKey`).
	 */
	const STAND_IN = '\u200b';
	const touch = typeof navigator !== 'undefined' && navigator.maxTouchPoints > 0;
	const lead = $derived(touch && seat > 0 ? STAND_IN : '');
	const tail = $derived(touch && (seat < args.length || (open && at < tokens!.length - 1)) ? STAND_IN : '');
	/**
	 * The box's value less its stand-ins: the first for the pill before, the
	 * last for the one after, wherever a key typed beside them landed (a tap
	 * can put the caret past one before `moved` puts it back).
	 */
	function typed(value: string): string {
		const v = lead ? value.replace(STAND_IN, '') : value;
		const i = tail ? v.lastIndexOf(STAND_IN) : -1;
		return i < 0 ? v : v.slice(0, i) + v.slice(i + 1);
	}
	/** Where the caret stood at the last selection change, and the value it stood in. */
	let was: { at: number; value: string } | null = null;
	const stood = (): typeof was =>
		box.selectionStart === box.selectionEnd ? { at: box.selectionStart ?? 0, value: box.value } : null;

	/** Put the caret `offset` into segment `i`. Focused at once, so a phone's keyboard comes with the tap. */
	async function moveTo(i: number, offset: number): Promise<void> {
		seatId = idOf(i);
		if (i === base && tokens) {
			const word = Math.max(0, tokens.findLastIndex((t) => t.from <= offset));
			chosen = word === tokens.length - 1 ? undefined : word;
		}
		box.focus();
		await tick();
		const to = offset - from + lead.length;
		box.setSelectionRange(to, to);
		was = stood();
	}

	/** Over the edge of the box: to the next key's word, else across the pill there. */
	function cross(by: -1 | 1): void {
		const word = open && tokens?.[at + by];
		if (word) void moveTo(seat, by < 0 ? word.to : word.from);
		else if (by < 0) void moveTo(left, segOf(left).length);
		else void moveTo(seat + 1, 0);
	}

	/** Backspace at the box's start: the space or the `key=` before a key's word, else the pill before it. */
	function back(): boolean {
		if (unlift()) return true;
		if (!seat || box.selectionStart !== box.selectionEnd || box.selectionStart !== lead.length) return false;
		const before = open && tokens?.[at - 1];
		if (before) {
			setSeg(seat, segOf(seat).slice(0, before.to) + segOf(seat).slice(open.from));
			void moveTo(seat, before.to);
		} else if (from) setSeg(seat, segOf(seat).slice(from));
		else drop(seat - 1);
		return true;
	}

	/**
	 * The selection moved, by anything. A caret that STEPS from the segment's
	 * edge onto a stand-in, the text unchanged, crosses its pill, as an arrow
	 * does; any other way there (a key, a tap, the value set anew, which puts
	 * the caret at its end) is put back inside, as is a selection, so Home,
	 * End and a press stay in the segment as they did.
	 */
	function moved(): void {
		if (document.activeElement !== box) return void (was = null);
		const [s, e] = [box.selectionStart ?? 0, box.selectionEnd ?? 0];
		const [first, last] = [lead.length, box.value.length - tail.length];
		const step = s === e && was?.value === box.value;
		if (step && s < first && was?.at === first) return cross(-1);
		if (step && s > last && was?.at === last) return cross(1);
		const inside = (n: number) => Math.max(first, Math.min(last, n));
		if (inside(s) !== s || inside(e) !== e) box.setSelectionRange(inside(s), inside(e));
		was = stood();
	}
	onMount(() => {
		document.addEventListener('selectionchange', moved);
		return () => document.removeEventListener('selectionchange', moved);
	});

	/** A press on a segment drawn as text: the box moves there, the caret under the press. */
	function press(i: number, event: PointerEvent, token?: { from: number; to: number }): void {
		event.preventDefault();
		keyboard();
		const typed = (event.currentTarget as HTMLElement).firstElementChild!.getBoundingClientRect();
		const start = token?.from ?? 0;
		const length = (token?.to ?? segOf(i).length) - start;
		// One face, so every character is one width.
		const at = length ? Math.round(((event.clientX - typed.left) / typed.width) * length) : 0;
		void moveTo(i, start + Math.max(0, Math.min(length, at)));
	}

	/** A press on a key still to write: the caret in its box, the ones before it left out. */
	function begin(key: Frame, event: PointerEvent): void {
		event.preventDefault();
		keyboard();
		const line = segOf(base).trimEnd();
		setSeg(base, `${line && `${line} `}${key === keys?.find((f) => f.from === undefined) ? '' : writes(key)}`);
		void moveTo(base, segOf(base).length);
	}

	/** A pill is one character to the caret: the arrows cross it, Backspace after it takes it. */
	function onKey(event: KeyboardEvent): void {
		// A key moved the caret, not a drag: `moved` crosses a pill only for a
		// caret moved with no key or press behind it.
		was = null;
		if (!roled) recall(event);
		if (event.defaultPrevented || event.shiftKey || event.altKey || event.ctrlKey || event.metaKey) return;
		const caret = box.selectionStart;
		if (caret !== box.selectionEnd) return;
		if (event.key === 'Backspace' && back()) return event.preventDefault();
		const start = caret === lead.length && seat > 0;
		const end = caret === box.value.length - tail.length && (seat < args.length || (open && at < tokens!.length - 1));
		if (event.key === 'ArrowLeft' && start) cross(-1);
		else if (event.key === 'ArrowRight' && end) cross(1);
		else return;
		event.preventDefault();
	}

	/**
	 * Take the pill after segment `i`; what followed it joins `i` (`joinAt`),
	 * and the caret stays just before that text, where it stood after the pill.
	 */
	function drop(i: number): void {
		const tail = segOf(i + 1);
		const seam = joinAt(segOf(i), tail).length - tail.length;
		removePill(args[i].id);
		void moveTo(i, seam);
	}

	const frames = $derived(roled || base ? null : framesOf($text, $fields, valued));
	/** The keys still to write, waiting in their frames after the text. */
	const waiting = $derived((frames ?? keys)?.filter((f) => f.from === undefined && !tokens?.some((t) => t.frame === f)) ?? []);
	/** An optional key written with nothing in it yet, at the end: its default is ghosted after it. */
	const trailing = $derived(frames?.find((f) => f.value === '' && f.default !== undefined && f.to === $text.length));
	/** The line cut at the frames, for the copy that draws them. */
	const pieces = $derived(cut($text, frames ?? []));

	function cut(line: string, frames: Frame[]): { text: string; frame?: Frame }[] {
		const out: { text: string; frame?: Frame }[] = [];
		let at = 0;
		for (const frame of frames.filter((f) => f.from !== undefined).sort((a, b) => a.from! - b.from!)) {
			out.push({ text: line.slice(at, frame.from) }, { text: line.slice(frame.from, frame.to), frame });
			at = frame.to!;
		}
		return [...out, { text: line.slice(at) }];
	}

	/**
	 * A TIME TYPED IS THE TIME PILL (da_utq2we9i), vividn, 2026-12-22: «when you hit space afterwards, it should go
	 * into the time pill automatically (but still let you go and edit it if you hit backspace to start correcting
	 * it». The `-t` value a space has just ended.
	 */
	function timeTyped(line: string): { from: number; value: string } | null {
		const { tokens, quoted } = shellSpans(line);
		const [flag, value] = tokens.slice(-2);
		if (roled || quoted || !value || value.to !== line.length - 1 || !/^(-t|--time)$/.test(flag.text)) return null;
		const command = $grammar?.get(shellSplit($words)[0]);
		// Left as typed where the pill would say another thing: a command with no `-t`, a day beside it, a shift (`-r`).
		if (command && !fits(command, { id: CLOCK_ID, kind: 'time', text: '' })) return null;
		if ($pills.some((p) => p.kind === 'time' && p.id !== CLOCK_ID) || tokens.some((t) => /^(-r|--relative)$/.test(t.text))) return null;
		return { from: flag.from, value: value.text };
	}
	/** The time last lifted into the clock: where its text stood, and the selection it made. */
	let lifted: { seatId: string | null | undefined; at: number; said: string; made: Cursor | null } | null = null;

	/** `line`, the segment up to the caret, ends its time with a space: the time goes to the clock, as the CLI reads it. */
	async function lift(line: string): Promise<void> {
		const time = DATUM_SPACE.test(line.slice(-1)) && timeTyped(line);
		if (!time) return;
		const id = seatId;
		const read = await readTime(time.value);
		if (!read || seatId !== id || !segOf(seat).startsWith(line)) return;
		const at = new Date(read.at);
		// A day with no clock keeps now's, to the millisecond, and is a whole day; a clock the day reads twice is asked about.
		if (at.toTimeString() + at.getMilliseconds() === new Date(read.now).toTimeString() + new Date(read.now).getMilliseconds()) return;
		if (/[+-]\d\d:\d\d$/.test(timeArg(at))) return;
		const caret = offset();
		setSeg(seat, line.slice(0, time.from) + segOf(seat).slice(line.length));
		pointAt({ ...$pointedTo, at, rel: undefined, from: undefined, step: 1 });
		lifted = { seatId: id, at: time.from, said: line.slice(time.from, -1), made: $pointedTo };
		if (document.activeElement === box) void moveTo(seat, Math.max(time.from, caret - (line.length - time.from)));
	}

	/** Backspace where a lifted time stood: its text again, the caret after it, and no pill. */
	function unlift(): boolean {
		const was = lifted;
		if (!was || was.seatId !== seatId || was.made !== $pointedTo || box.selectionStart !== box.selectionEnd || offset() !== was.at) return false;
		lifted = null;
		pointAt(null);
		setSeg(seat, segOf(seat).slice(0, was.at) + was.said + segOf(seat).slice(was.at));
		void moveTo(seat, was.at + was.said.length);
		return true;
	}

	/** Space advances to the next key's frame — at the end of the line, outside quotes. */
	async function space(event: InputEvent): Promise<void> {
		// A phone's keyboard sends its Backspace here, and no key `onKey` knows.
		if (event.inputType === 'deleteContentBackward' && back()) return event.preventDefault();
		const line = segOf(base);
		if (seat === base && event.data === ' ' && timeTyped(line + ' ')) return;
		if (roled || event.inputType !== 'insertText' || event.data !== ' ') return;
		if (seat !== base || box.selectionStart !== box.selectionEnd || offset() !== line.length) return;
		const next = advance(prefix + line, $fields, valued)?.slice(prefix.length);
		if (next === undefined) return;
		event.preventDefault();
		setSeg(base, next);
		await moveTo(base, next.length);
	}

	/** The segment up to the caret as last typed: read as the box says it, which a space empties for the next word.
	    Written here and read by `oninput`, since Svelte runs a binding's setter before the element's own handler. */
	let upTo = '';
	function onType(value: string): void {
		upTo = segOf(seat).slice(0, from) + typed(value).slice(0, (box.selectionStart ?? 0) - lead.length);
		setBoxed(typed(value));
		if (tokens && seat === base && tokens.findLastIndex((t) => t.from <= upTo.length) !== at) void moveTo(seat, upTo.length);
	}

	/** What the box is as wide as: what is typed in its segment, or the ghost while one is up. */
	const mirrored = $derived(
		boxed ? boxed + (seat ? '' : (trailing?.default ?? '')) : (open?.frame?.default ?? (seat === base && $ghost && !tokens ? $ghost.line : ''))
	);
	/**
	 * THE LINE IS ONE SCROLLING RUN: the box, a gap, then the pills.
	 *
	 * vividn, 2026-09-18: "They should never go over the > at all. They should
	 * be to right, and just go off the right edge of the screen. The user can
	 * scroll to the right when input text gets long, so it should be
	 * equivalently present in this rightwards scroll."
	 *
	 * So the pills are not an overlay pinned over the box any more — they are
	 * the far end of the line itself. `.field` is the scrollport, `.run` is
	 * the line inside it, and the pills sit at the end of the run. What goes
	 * past the right edge is reached by scrolling right, which is the same
	 * gesture that reaches the end of a long command, and the two are the
	 * same scroll because they are the same strip.
	 *
	 * The BOX takes what is left of the row and never less than the text, so
	 * the caret is always inside it and the browser keeps the caret on screen
	 * by scrolling the run — never by scrolling the text out from under the
	 * pills. That was the fault in the first build of this rule: the box
	 * reserved the pills' width as its own right padding, and a border-box
	 * element cannot be narrower than its padding, so on a 390px phone two
	 * pills made the box 365px wide inside a 211px slot. Everything typed was
	 * drawn off the right of the screen. Measured, and in the PR.
	 *
	 * Two earlier rules vividn has ruled out: standing the pills at the box's
	 * RIGHT EDGE when they outgrow it, and (this bead's own, which vremya
	 * asked for and he overruled) letting them reach leftward over the `❯`.
	 */
	/**
	 * The box: as wide as what is in it, and the LAST segment takes what is
	 * left of the row (`.last`), so a press past every pill is a press in it.
	 * Never under the text, so the caret is always inside the box and the box
	 * itself never scrolls — the ONE scroll is the run's, which is what makes
	 * the pills part of the same gesture.
	 */
	const inputWidth = $derived(textWidth + CARET);
	$effect.pre(() => {
		void inputWidth;
		void seat;
		untrack(() => void follow());
	});

	/**
	 * Keep the caret on the screen after the box has been RESIZED.
	 *
	 * The browser does reveal a caret by scrolling the scrollport — but it
	 * does it on the keystroke, with the width the box had before it grew for
	 * the character just typed. And the box grows a beat later still: its
	 * width comes from the mirror, which is measured by a resize observer and
	 * not by the keystroke. So the browser's scroll is always a character or
	 * two behind, and on a long line the tail is drawn off the right edge.
	 *
	 * Hence: react to the WIDTH, not to the keystroke, and put a caret at the
	 * END of the line back at the edge — which is where a terminal keeps it.
	 * A caret in the middle is left to the browser, whose error there is one
	 * character and invisible. Nothing happens unless this box has the focus,
	 * so a pill appearing beside an idle prompt moves nothing.
	 */
	async function follow(): Promise<void> {
		await tick();
		if (!port || !box || document.activeElement !== box) return;
		if (box.selectionStart !== box.value.length - tail.length) return;
		// An EMPTY box before the pills is at its start, whatever the run is
		// long: a ghost is what widens it there (the mirror carries the
		// ghost's line), and a ghost the reader did not type is no reason to
		// scroll their caret off the left edge (canary on PR #46).
		if (!segOf(seat)) return void (seat > heads.length || (port.scrollLeft = 0));
		const caret = box.offsetLeft + parseFloat(getComputedStyle(box).paddingLeft) + inputWidth + CARET;
		port.scrollLeft = Math.max(0, caret - port.clientWidth);
	}

	function submit(): void {
		if (roled) return $barRole!.enter();
		if (base) setSeg(base, complete(prefix + segOf(base), $fields, valued).slice(prefix.length));
		const { line, inline } = lineOf(base ? $text : complete($text, $fields, valued));
		if (!line.trim()) return;
		if (held.length) return void runLines([line, ...held], inline);
		$text = '';
		after.set({});
		seatId = chosen = undefined;
		draft = '';
		cursor = -1;
		void submitLine(line, inline);
	}

	/** A paste with a line break in it is a block of commands, put where the caret is. */
	function paste(event: ClipboardEvent): void {
		const pasted = event.clipboardData?.getData('text/plain') ?? '';
		if (!/[\r\n]/.test(pasted) || seat > base) return;
		event.preventDefault();
		const { value, selectionStart, selectionEnd } = box;
		const pastedIn = typed(value.slice(0, selectionStart ?? value.length) + pasted + value.slice(selectionEnd ?? value.length));
		const block = segOf(seat).slice(0, from) + pastedIn + segOf(seat).slice(open?.to ?? Infinity);
		void runLines(block.split(/\r\n|\r|\n/));
	}

	/** Run each line in turn; the first that fails stays in the box, the rest held behind it. */
	async function runLines(lines: string[], inline: typeof args = []): Promise<void> {
		const todo = lines.filter((l) => l.trim() && !l.trimStart().startsWith('#'));
		$text = '';
		after.set({});
		seatId = chosen = undefined;
		draft = '';
		cursor = -1;
		for (const [i, line] of todo.entries()) {
			if ((await submitLine(line, i ? [] : inline)).code === 0) continue;
			$text = line;
			held = todo.slice(i + 1);
			return;
		}
	}

	function recall(event: KeyboardEvent): void {
		// The box is the reader's the moment they type in it.
		if ($ghost) ghost.set(null);
		const { history } = $cli;
		if (event.key === 'ArrowUp') {
			const next = cursor === -1 ? history.length - 1 : cursor - 1;
			if (next < 0) return;
			if (cursor === -1) draft = $text;
			event.preventDefault();
			seatId = undefined;
			cursor = next;
			$text = unfixed(history[cursor], $fixed);
		} else if (event.key === 'ArrowDown') {
			if (cursor === -1) return;
			event.preventDefault();
			cursor += 1;
			if (cursor >= history.length) {
				cursor = -1;
				$text = draft;
			} else {
				$text = unfixed(history[cursor], $fixed);
			}
		}
	}

	/**
	 * A spent pill fades on its ghost's own clock (da-d7ndh). The delay of
	 * `-age` says where the ghost was when the press landed, but each
	 * animation starts at the next frame it gets, and on a loaded CI runner
	 * that left the pill 53ms behind its ghost. Taking the ghost's start
	 * time leaves nothing to drift. A ghost just drawn has none until its
	 * animation is ready, so the pill waits for that: left to start by itself
	 * it began up to 200ms behind (da_43wrgj63). A ghost gone first rejects.
	 * With no ghost up, or no motion (no animations at all), the delay stands.
	 */
	function withGhost(node: HTMLElement): void {
		const ghost = node.closest('.run')?.querySelector('.ghost')?.getAnimations()[0];
		const fade = node.getAnimations()[0];
		if (!fade || !ghost) return;
		fade.effect?.updateTiming({ delay: 0 });
		ghost.ready.then(() => (fade.startTime = ghost.startTime), () => {});
	}
</script>

<!-- A word of a field's with keys, where the caret is not: its key's box, or plain text. -->
{#snippet word(token: { from: number; to: number; frame?: Frame }, onpointerdown = (event: PointerEvent) => press(base, event, token))}
	{@const said = segOf(base).slice(token.from, token.to)}
	{#if said || token.frame}
		<span
			class={token.frame ? 'box' : 'word'}
			class:required={token.frame?.required}
			data-key={token.frame?.name}
			style:--chars={token.frame?.name.length}
			style:order={2 * base}
			aria-hidden="true"
			{onpointerdown}
			><span class:default={!said}>{said || (token.frame?.default ?? '')}</span>{#if token.frame}<span class="name">{token.frame.name}</span>{/if}</span
		>
	{/if}
{/snippet}

<form class="line" class:keyed={tokens} bind:clientWidth={lineWidth} style:--within={widget && lineWidth ? `${lineWidth}px` : undefined} style:--gap="{GAP}px" style:--caret="{CARET}px" onsubmit={(event) => (event.preventDefault(), submit())}>
	{#if widget}
		<Segments pills={heads} />
		<span class="prompt">❯</span>
	{:else if clears}
		<!-- Its mousedown's default is the focus moving, so preventing it leaves
		     the focus — and a phone's keyboard, open or shut — where it was. -->
		<button
			type="button"
			class="clear"
			use:act={'fill'}
			aria-label="clear the input"
			title="clear the input"
			onmousedown={(event) => event.preventDefault()}
			onclick={clearLine}
			><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4 4 12 12M4 12 12 4" /></svg></button
		>
	{/if}
	<!-- The tab's command (da-339ec): first in the line, and no key or ×
	     takes it — the line runs as `<command> <typed>` (`submitLine`). -->
	{#if $fixed}
		<span class="fixed" title="a line typed on this tab runs as {$fixed} <line>">{$fixed}</span>
	{/if}
	{#if context.length}
		<span class="context">
			{#each context as pill (pill.id)}
				<Pill {pill} context />
			{/each}
			<span class="crumb" aria-hidden="true">›</span>
		</span>
	{/if}
	<span class="field" bind:this={port}>
		<!-- A segment's `order` is twice its index and a pill's one more, so
		     the box, wherever it is in the markup, stands where its segment is. -->
		<span class="run">
		{#each tokens?.slice(0, open ? at : undefined) ?? [] as token (token.from)}{@render word(token)}{/each}
		{#if open?.frame}
			<!-- The box is the key's: its name, and its default while it is empty, stand over it. -->
			<span class="tag" aria-hidden="true" style:order={2 * base}
				><span class="name">{open.frame.name}</span>{#if !boxed && open.frame.default !== undefined}<span class="default">{open.frame.default}</span>{/if}</span
			>
		{/if}
		<input
			type="text"
			style="width: {inputWidth}px; order: {2 * seat}"
			class:after={seat > base}
			class:last={seat === args.length && !tokens}
			class:easing={!segOf(seat) && !tokens}
			class:box={open?.frame}
			class:required={open?.frame?.required}
			style:--chars={open?.frame?.name.length}
			aria-label={open?.frame?.name}
			bind:this={box}
			bind:value={() => lead + boxed + tail, onType}
			onkeydown={onKey}
			onbeforeinput={space}
			oninput={(event: Event) => event instanceof InputEvent && event.inputType.startsWith('insert') && void lift(upTo)}
			onpaste={paste}
			onpointerdown={() => (keyboard(), (was = null))}
			onblur={() => (keyboard(), $text.trim() || seatId !== null || (seatId = undefined))}
			data-starting={$ready ? undefined : ''}
			placeholder={!$ready ? 'starting…' : widget ? '' : ($barRole?.placeholder ?? '')}
			spellcheck="false"
			autocapitalize="none"
			autocomplete="off"
			autocorrect="off"
		/>
		{#each open ? tokens!.slice(at + 1) : [] as token (token.from)}{@render word(token)}{/each}
		<!-- The box's own font, out of the flow and out of the way: only its
		     width is wanted. -->
		<span class="mirror" aria-hidden="true" bind:clientWidth={textWidth}>{mirrored}</span>
		<!-- Keyed on the object, so a second press restarts the fade rather
		     than joining the first one's. Hidden while there is anything in
		     the box: the ghost has the placeholder's slot and nothing else. -->
		<!-- The key frames, drawn over the text by a copy of it: only the
		     outlines and a default's ghost are seen. One line, so no
		     whitespace of the template's lands in a `pre`; and in ONE inline
		     span, since a flex container drops the spaces between frames. -->
		{#if frames}
			<span class="frames" aria-hidden="true"><span>{#each pieces as piece}{#if piece.frame}<span class="frame" class:required={piece.frame.required} data-key={piece.frame.name}>{piece.text}{#if piece.frame === trailing}<span class="default">{trailing.default}</span>{/if}</span>{:else}{piece.text}{/if}{/each}</span></span>
		{/if}
		{#if $ghost && !$text && !$words}
			{#key $ghost}
				<span class="ghost" aria-hidden="true">{$ghost.line}</span>
			{/key}
		{/if}
		{#each $segments as segment, i}
			{#if i !== seat && i >= heads.length && !(tokens && i === base)}
				<!-- The press is the box's to take: the caret goes where it lands. -->
				<span
					class="segment"
					class:after={i > base}
					class:last={i === args.length}
					style:order={2 * i}
					aria-hidden="true"
					onpointerdown={(event) => press(i, event)}
					><span>{segment}</span>{#if !i && trailing}<span class="pad">{trailing.default}</span>{/if}</span
				>
			{/if}
			{#if i === base}
				{#if held.length}
					<span class="held" style:order={2 * i} title={held.join('\n')}>+{held.length}</span>
				{/if}
				{#each tokens ? waiting : [] as key (key.name)}
					{@render word({ from: 0, to: 0, frame: key }, (event) => begin(key, event))}
				{/each}
				{#each tokens ? [] : waiting as key (key.name)}
					<span class="key" class:required={key.required} data-key={key.name}
						>{key.name}{#if key.default !== undefined}<span class="default">{key.default}</span>{/if}</span
					>
				{/each}
			{/if}
			<!-- One pill is `Pill.svelte`, which the nowview's margin draws
			     too (da-rskp): one store, two places to see it, and the same
			     press in either. -->
			{#if args[i] && i >= heads.length}
				{@const pointed = args[i].kind === 'field' || (args[i].kind === 'state' && args[i - 1]?.kind === 'field')}
				<span class="slot" class:pointed style:order={2 * i + 1}><Pill pill={args[i]} {pointed} /></span>
			{/if}
		{/each}
		{#if tokens && base === args.length}
			<!-- The rest of the row is the last word's to press. -->
			<span
				class="segment last"
				style:order={2 * base}
				aria-hidden="true"
				onpointerdown={(event) => (event.preventDefault(), keyboard(), void moveTo(base, segOf(base).length))}><span></span></span
			>
		{/if}
		<span class="slot" style:order={2 * args.length + 1}>
			<!-- Spent, not live: no × and no lock, out of the argv and out of
			     the time cursor, fading with the ghost of the command it went
			     into. A different class for a different thing, so a reader of
			     `.pill` — a test included — is never handed one. A field and
			     its state slide out instead (Segments.svelte). -->
			{#each $spent.filter((p) => !bubbled(p) && p.kind !== 'field' && p.kind !== 'state') as pill (pill.id)}
				<span class="spent {pill.kind}" style:--pill={pill.color} style:animation-delay="-{pill.age}ms"
					use:withGhost
					>{pill.text}</span
				>
			{/each}
		</span>
		</span>
	</span>
	<!-- SEND (da-1pzwl): Enter without a keyboard. vividn: «Let's add a
	     Enter/Send button on the right side of the input box so that you
	     don't have to open the keyboard and hit enter». It calls Enter's own
	     `submit`. NOT a submit button: that turns every Enter into a
	     synthetic click on it, and with one here Enter after dragging the
	     log open ran nothing (barlog.test.mjs; a click after a drag is
	     what #lib/grip.ts swallows). Shown only when Enter would run
	     something — the verb is always typed, so pills alone are not a
	     line. It acts at once, so the DOUBLE outline; the mousedown
	     is prevented as the ×'s is, so the focus and the keyboard stay put.
	     It is drawn, HIDDEN, while a pill is up and there is nothing to
	     run, so the line keeps its width as a run leaves a locked pill.
	     Like the ×, it is inside the bar's drag handle, so a tap within
	     300ms of letting go of a drag is taken as that drag's click and
	     does nothing (#lib/grip.ts). Every input widget draws one too: it
	     is the same line in a second place, so its Send runs it. -->
	{#if $text || $pills.length}
		<button
			type="button"
			class="send"
			use:act={'run'}
			class:idle={!$segments.some((segment) => segment.trim()) && args[0]?.kind !== 'field'}
			aria-label="run the line"
			title="run the line"
			onmousedown={(event) => event.preventDefault()}
			onclick={submit}>➤</button
		>
	{/if}
</form>

<style>
	/* NO RULE ABOVE IT. The line used to draw its own `border-top`, which
	   is a claim about what is ABOVE it — and the line does not know: in the
	   bar's input row nothing is (da-ckw3), and in an input widget the
	   receipt is. So the rule belongs to the surface, and the one that wants
	   it draws it (InputWidget.svelte).

	   It was not a free leftover in the bar. Svelte bumps a scoped
	   selector's specificity by repeating the class — `.line.svelte-x
	   .svelte-x.svelte-x` — so PromptBar's `.prompt :global(.line)` override
	   could not win, and a hairline the code said was gone was drawn from
	   the `❯` to the right edge (vremya on PR #46). An override that loses
	   is worth less than the declaration never being made. */
	.line {
		/* What is typed, and so what a pill beside it reads at — vividn asked
		   for the two to be one size (da-tnv3), so they are one number. A
		   step up on 2026-09-18: "increase fontsize of input bar slightly". */
		--input-font: 1.25rem;
		/* A context pill (da-tu30m): its size, and how much of a name it
		   shows before it is cut. The two numbers to adjust. */
		--context-font: 0.8rem;
		--context-max: 12ch;
		display: flex;
		align-items: center;
		gap: 0.5rem;
		--edge: 0.6rem;
		--edge-block: 0.45rem;
		padding: var(--edge-block) var(--edge);
		font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
	}

	.prompt {
		color: var(--accent);
	}

	/* The circle, 24px at the least (conventions #12). */
	.clear {
		flex: none;
		display: grid;
		place-items: center;
		width: 1.75rem;
		height: 1.75rem;
		padding: 0;
		border: 1.5px solid var(--accent);
		border-radius: 50%;
		background: none;
		color: var(--accent);
		cursor: pointer;
	}

	.clear svg {
		width: 1rem;
		height: 1rem;
	}

	.clear path {
		fill: none;
		stroke: currentColor;
		stroke-width: 2.25;
		stroke-linecap: round;
	}

	/* The tab's command (da-339ec), vividn: «unrounded corners on the left
	   side and have a colored background». Out of the scrollport, as the
	   context is. */
	.fixed {
		flex: none;
		padding: 0.1rem 0.5rem;
		border-radius: 0 0.75rem 0.75rem 0;
		background: var(--accent);
		color: var(--ground);
		font-size: var(--context-font);
		font-weight: 600;
	}

	/* Its own size, out of the scrollport: it stays put while the line
	   scrolls under what is typed. */
	.context {
		flex: none;
		display: flex;
		align-items: center;
		gap: 0.25rem;
		font-size: var(--context-font);
	}

	.crumb {
		color: var(--quiet);
	}

	/* A phone: the context keeps its first letters, and the line its room. */
	@media (max-width: 480px) {
		.line {
			--context-max: 3ch;
		}
	}

	/* Over the foot of the closed output's tab, a wide screen's (PromptBar.svelte); a phone's open output covers it. */
	@media (min-width: 721px) {
		.send {
			position: relative;
			z-index: 22;
		}
	}

	.send {
		flex: none;
		min-width: 28px;
		min-height: 28px;
		margin-left: 0.25rem;
		padding: 0 0.3rem;
		border-radius: 3px;
		background: transparent;
		color: var(--ink-bright);
		font: inherit;
		line-height: 1;
		cursor: pointer;
	}

	/* Runs at once, so the double outline (#lib/act.ts). */
	.send:global([data-act='run']) {
		border: 3px double var(--accent);
	}

	.send:hover,
	.send:focus-visible {
		border-color: var(--accent-bright);
	}

	/* Nothing to run: out of sight and out of reach, but still in its place. */
	.send.idle {
		visibility: hidden;
	}

	/* THE SCROLLPORT: what of the line is on the screen. What runs past its
	   right edge — the end of a long command, a pill, both — is reached by
	   scrolling it right, which is the one gesture vividn asked for. Its bar is
	   hidden: this is a 24px row, and a scrollbar drawn in it would be half
	   the row. */
	.field {
		position: relative;
		flex: 1;
		align-self: stretch;
		min-width: 0;
		overflow-x: auto;
		overflow-y: hidden;
		scrollbar-width: none;
	}

	.field::-webkit-scrollbar {
		display: none;
	}

	/* THE LINE ITSELF, as long as it is: its segments and its pills, and
	   never shorter than the row. The ghost and the mirror hang off it too,
	   so they scroll with the text they belong to rather than standing still
	   over it. */
	.run {
		position: relative;
		display: flex;
		align-items: center;
		min-width: 100%;
		width: max-content;
		height: 100%;
	}

	/* A segment, the box's or one drawn as text: half the air between text
	   and a pill on each side of it, so an empty one between two pills is
	   still somewhere to press. Only the last grows, to the end of the row:
	   a box that grew to the scrollport before its pills would put them past
	   the right edge. */
	input,
	.segment {
		flex: none;
		box-sizing: content-box;
		padding: 0 calc(var(--gap) / 2) 0 0;
		font: inherit;
		font-size: var(--input-font);
	}

	input.after,
	.segment.after {
		padding-left: calc(var(--gap) / 2);
	}

	input.last,
	.segment.last {
		flex: 1 0 auto;
	}

	input {
		min-width: 0;
		background: transparent;
		border: none;
		outline: none;
		color: var(--ink-bright);
	}

	/* Drawn as the box draws it, with room for the caret it would hold, and
	   the row's whole height: an empty one has no line box to be tall by. */
	.segment {
		align-self: stretch;
		display: flex;
		align-items: center;
		padding-right: calc(var(--gap) / 2 + var(--caret));
		color: var(--ink-bright);
		white-space: pre;
		cursor: text;
	}

	.segment .pad {
		visibility: hidden;
	}

	.slot {
		display: inline-flex;
		gap: 0.3rem;
	}

	/* A field or its state after words typed before it: the bar's section, in the line. */
	.slot.pointed {
		--point: 1.25rem;
		align-self: stretch;
		align-items: center;
	}

	/* An EMPTY box changes width only as a ghost comes or goes, and is SEEN
	   doing it, the pills after it going back leftward with it (vividn: "then
	   they can go to the left back towards the start of the input box"); a
	   box being typed in follows the text at once. */
	input.easing {
		transition: width 120ms ease-out;
	}

	/* Where the placeholder is, in the placeholder's font — the same
	   position, no second row, no layout shift — and out of the way of the
	   caret and of a click. It arrives near the brightness of a typed line
	   (vividn: "a slightly dimmed version") and fades to nothing: arriving
	   dim and fading dimmer is a change too small to read. */
	.ghost {
		position: absolute;
		inset: 0;
		display: flex;
		align-items: center;
		overflow: hidden;
		white-space: nowrap;
		pointer-events: none;
		color: var(--ink);
		font-size: var(--input-font);
		animation: ghost-fade 1s forwards;
	}

	/* The copy the frames are drawn on: the box's text, where the box has
	   it, and invisible — only the outlines and a default are seen. */
	.frames {
		position: absolute;
		inset: 0;
		display: flex;
		align-items: center;
		white-space: pre;
		pointer-events: none;
		color: transparent;
		font-size: var(--input-font);
	}

	/* A key: solid in the accent when the log cannot do without it, dashed
	   in the quiet line when it has a default or may be left out. An
	   outline, so a frame takes no room from the text it is drawn round,
	   and INSIDE the text's box: the scrollport clips what stands past it. */
	.frame {
		border-radius: 3px;
		outline: 1px dashed var(--quiet);
		outline-offset: -1px;
	}

	.frame.required {
		outline: 1px solid var(--accent);
	}

	/* A key still to write: its name, small, in its frame. */
	.key {
		padding: 0.1rem 0.35rem;
		border: 1px dashed var(--quiet);
		border-radius: 3px;
		color: var(--quiet);
		font-size: calc(var(--input-font) * 0.7);
		line-height: 1.2;
		white-space: nowrap;
	}

	.key.required {
		border: 1px solid var(--accent);
		color: var(--accent);
	}

	/* A KEY'S BOX after the field (da_ljl0j4av): 42px of the bar's 52, a step
	   lower than its middle for the name on its top border, which cuts it with
	   the bar's ground, and never narrower than that name. The whole line is set at the boxes'
	   size, so what stands beside them matches. */
	.keyed {
		--input-font: 1.0625rem;
	}

	.run > .box,
	.tag {
		flex: none;
		height: calc(var(--input-height) * 42 / 52 - 2px);
		margin-top: 4px;
	}

	.run > .box {
		position: relative;
		box-sizing: content-box;
		display: flex;
		align-items: center;
		min-width: calc(var(--chars) * 0.46rem);
		margin-right: 0.3rem;
		padding: 0 0.5rem;
		border: 1px dotted var(--quiet);
		border-radius: 4px;
		color: var(--ink-bright);
		font-size: var(--input-font);
		white-space: pre;
		cursor: text;
	}

	.run > .box.required {
		border: 1px solid var(--accent);
	}

	.name {
		position: absolute;
		top: 0;
		left: 0.3rem;
		padding: 0 0.2rem;
		background: var(--ground);
		color: var(--muted);
		font-size: 0.75rem;
		line-height: 1;
		transform: translateY(-55%);
	}

	/* The box's own, which can hold no element: no room of its own, over it. */
	.tag {
		position: relative;
		z-index: 1;
		width: 0;
		display: flex;
		align-items: center;
		font-size: var(--input-font);
		white-space: pre;
		pointer-events: none;
	}

	.tag .default {
		padding-left: calc(0.5rem + 1px);
	}

	.word {
		margin-right: 0.6rem;
		color: var(--ink-bright);
		font-size: var(--input-font);
		white-space: pre;
		cursor: text;
	}

	/* An optional key's default, as ghost text: what the line will say if it is left alone. */
	.default {
		color: var(--quiet);
	}

	.key .default {
		margin-left: 0.4em;
	}

	/* Measured, never seen: the same face, size and spacing as the box, so
	   its width is the text's width in the box. */
	.mirror {
		position: absolute;
		top: 0;
		left: 0;
		visibility: hidden;
		pointer-events: none;
		white-space: pre;
		font: inherit;
		font-size: var(--input-font);
	}

	/* SOLID, and the size of what is typed beside them. vividn, on the
	   deployed build: "We need to make the pills much more prominent, they
	   are almost invisible right now. Solid background color… increase
	   their font size to be the same as the input bar." So the kind's
	   colour — the colour the outline used to be — FILLS the pill and the
	   page's own ground is the ink on it (`--page`'s contract), which is
	   the one pairing the palette already names.

	   `--pill` is that colour, and the only thing a kind sets: the fill,
	   the ink and the locked ring are all derived from it here, so a new
	   kind stays one line. */
	.spent {
		--pill: var(--accent);
		display: inline-flex;
		align-items: center;
		border: none;
		border-radius: 999px;
		color: var(--page);
		background: var(--pill);
		font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
		font-size: var(--input-font);
		line-height: 1;
		white-space: nowrap;
	}

	.spent {
		gap: 0.3em;
		padding: 0.25rem 0.55rem;
		pointer-events: none;
		opacity: 0.6;
		animation: spent-fade 1s forwards;
	}

	/* HELD, then gone (da-jrozq). vividn: "stay fully opaque for 250-500 ms,
	   and then quickly fade rather than starting to fade immediately". So
	   400ms at full strength and an ease-in over the rest, which keeps it
	   near full and drops it at the end. The SHAPE only: the whole is still
	   GHOST_MS (#lib/bar.ts), which the timers taking it away keep to. */
	@keyframes ghost-fade {
		0%,
		40% {
			opacity: 1;
			animation-timing-function: ease-in;
		}
		100% {
			opacity: 0;
		}
	}

	/* From the spent pill's own opacity, not from 1: it is a receipt
	   fading, and it never brightens on its way out. The ghost's shape, so
	   the two go together — and a pill spent after the press joins the
	   ghost part-way through: on the ghost's own clock (`withGhost`),
	   or by a negative delay of its `age` when no ghost is up. */
	@keyframes spent-fade {
		0%,
		40% {
			opacity: 0.6;
			animation-timing-function: ease-in;
		}
		100% {
			opacity: 0;
		}
	}

	/* No fade for a reader who asked for no motion: it is shown, and the
	   store's own timer takes it away at the same moment (#lib/bar.ts). */
	@media (prefers-reduced-motion: reduce) {
		.ghost,
		.spent {
			animation: none;
		}
		input.easing {
			transition: none;
		}
	}

	.held,
	.key {
		margin-right: 0.3rem;
	}

	.held {
		color: var(--quiet);
		white-space: nowrap;
	}

	input::placeholder {
		color: var(--quiet);
	}

	input:disabled {
		opacity: 0.5;
	}
</style>
