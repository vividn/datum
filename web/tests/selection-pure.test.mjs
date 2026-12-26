// The pills a command takes, and the selection a tap makes, in node (da-r13j).
//
// `takesOf` reads the CLI's own usage lines — the ones below are copied
// from `datum help --json` — and `withPills` / `commandsUnder` decide from
// that what a press runs and which buttons are active. `picked` and
// `hidPill` are the selection, which lives nowhere but the `hid` pill. The
// same rules as a reader meets them are `selection.test.mjs`.

import test, { describe } from 'node:test';
import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';

registerHooks({
	resolve(specifier, context, next) {
		if (/^\.\/.*\.js$/.test(specifier) && context.parentURL?.includes('/src/lib/'))
			return next(specifier.replace(/\.js$/, '.ts'), context);
		return next(specifier, context);
	}
});

const { COMMANDS, argumentsOf, commandsUnder, fires, fits, grammarOf, roleOf, takesOf } = await import(
	'../src/lib/commands.ts'
);
const { hidPill, picked, pickOf, withPills } = await import('../src/lib/selection.ts');
const { relArg } = await import('../src/lib/nowpoint.ts');
const { shortest } = await import('../src/lib/fields.ts');

const entry = (name, usage, flags = [], aliases = []) => ({ name, aliases, usage, flags });
const T = { short: 't', long: 'time', takes_value: true };
const Y = { short: 'y', long: 'yesterday', takes_value: false };

/** A slice of `datum help --json`, verbatim where it matters. */
const GRAMMAR = grammarOf([
	entry('moment', ['datum moment <FIELD> [VALUE | KEY=VALUE]...'], [T]),
	entry('change', ['datum change <FIELD> [STATE] [VALUE | KEY=VALUE]... [DUR]'], [T], ['switch']),
	entry(
		'off',
		['datum off <FIELD> [VALUE | KEY=VALUE]... [DUR]'],
		[T, Y, { short: 'L', long: 'ensure-last-state', takes_value: true }],
		['end', 'stop']
	),
	entry(
		'tail',
		['datum tail [FIELD]'],
		[T, Y, { short: 'n', long: '', takes_value: true }, { short: 'w', long: 'watch', takes_value: true, value_optional: true }]
	),
	entry('now', ['datum now [FIELD,...] [-A] [--bare]']),
	entry('get', ['datum get <ID_OR_SLUG> [--pretty]']),
	entry('update', ['datum update <ID_OR_SLUG[,ID_OR_SLUG]...> [VALUE | KEY=VALUE]...']),
	entry('retime', [
		'datum retime [SLUG[,SLUG]...] [T]',
		'datum retime [SLUG[,SLUG]...] [-r] [-t T] [-y]... [-q]... [-d D]'
	]),
	entry('history', ['datum history <ID_OR_SLUG> [--version N | --diff A B]']),
	entry('delete', ['datum delete [ID_OR_SLUG[,ID_OR_SLUG]...] [--dry-run] [--all-or-nothing]'], [], ['del']),
	entry('undo', ['datum undo [--skip-changed]']),
	entry('revert', ['datum revert <ID_OR_SLUG[,ID_OR_SLUG]...> [--to-version N]', 'datum revert <FIELD[,FIELD]...>']),
	entry('flag', ['datum flag <FIELD> [COMMENT...]']),
	entry('reparse', ['datum reparse <HID>... [--fix]']),
	entry('conflicts', ['datum conflicts resolve <HID> [--use-a | --use-b | --prefer-a | --prefer-b | --merge] [KEY=a|b|VALUE…]']),
	// The field pill's own cases (da-8810n): a field at slot 1, a field
	// behind a SUBCOMMAND at slot 2, a field behind a FLAG (not a slot at
	// all), and `stats`, whose `<FIELD[:STATE]>` must not read as one.
	entry('stats', ['datum stats <FIELD[:STATE]> [SLICE] [--since TIME]']),
	entry('meta', ['datum meta show <FIELD>']),
	// da-ez40f: `setup` has no subcommands; its field is the first word.
	entry('setup', ['datum setup [--tag T]', 'datum setup <FIELD> [--json]']),
	entry('grep', ['datum grep <PATTERN>... [-f FIELD]']),
	entry('count', ['datum count [FIELD] [--group-by KEY]'])
]);

const time = { id: 'c', kind: 'time', text: '-t 14:30' };
const one = hidPill(['abcde12345xy']);
const two = hidPill(['abcde12345xy', 'fghij']);
/** The field pill a hold on `mood` mints (da-8810n): the bare field name. */
const mood = { id: 'field', kind: 'field', text: 'mood', color: '#dc27c0' };

describe('what the grammar says a command takes', () => {
	test('an id right after the name — one, or a comma list', () => {
		const id = (name) => GRAMMAR.get(name).id;
		assert.deepEqual(
			['get', 'history', 'reparse', 'revert', 'update', 'retime', 'delete', 'del'].map(id),
			['one', 'one', 'one', 'list', 'list', 'list', 'list', 'list']
		);
		// A FIELD is not an id, and neither is an id behind a subcommand.
		assert.deepEqual(['moment', 'flag', 'now', 'conflicts'].map(id), [false, false, false, false]);
	});

	test('-t from the flag table or from a usage line, aliases included', () => {
		const t = (name) => GRAMMAR.get(name).time;
		assert.deepEqual(['moment', 'end', 'tail', 'retime'].map(t), [true, true, true, true]);
		assert.deepEqual(['now', 'get', 'delete'].map(t), [false, false, false]);
	});

	test('takesOf reads one entry', () => {
		assert.deepEqual(takesOf(entry('history', ['datum history <ID_OR_SLUG> [--version N | --diff A B]'])), {
			id: 'one',
			time: false,
			field: false,
			more: false,
			subcommands: [],
			bare: false,
			flags: []
		});
	});

	// da-8810n. The SLOT, not a boolean: a field pill's word has to land in
	// the positional the command keeps for it, and `meta show <FIELD>` keeps
	// the second.
	test('a FIELD is the positional it sits at — 1, or 2 behind a subcommand', () => {
		const field = (name) => GRAMMAR.get(name).field;
		assert.deepEqual(['moment', 'end', 'tail', 'flag', 'stats', 'count', 'setup', 'now'].map(field), [1, 1, 1, 1, 1, 1, 1, 1]);
		assert.equal(field('meta'), 2, 'the field is behind `show`');
		// Not a positional at all: a bare word in `grep`'s place is a second
		// PATTERN, and `get` names no field.
		assert.deepEqual(['grep', 'get', 'delete'].map(field), [false, false, false]);
	});
});

// da-3lxol. Which taps RUN is read off the same grammar, never listed:
// an id command runs on a selected hid unless its usage has a word still
// to come after the id — `update`'s VALUE, `retime`'s T, which a time
// pill supplies and nothing else does.
describe('what a tap runs rather than fills', () => {
	const firing = (pills) => COMMANDS.map((c) => c.name).filter((n) => fires(GRAMMAR.get(n), pills));

	test('the word after the id is read as a word, a flag group is not', () => {
		const more = (name) => GRAMMAR.get(name).more;
		assert.deepEqual(['update', 'retime'].map(more), [true, true]);
		assert.deepEqual(['get', 'history', 'delete', 'revert', 'reparse'].map(more), [false, false, false, false, false]);
	});

	// Review 6642/6673: a stray closer must not take the depth below zero,
	// where whitespace stops splitting and the VALUE after it would be glued
	// onto the flag before it — read as a flag, and `more` lost.
	test('a stray closer does not glue the words after it into one', () => {
		assert.equal(takesOf(entry('x', ['datum x <HID> [--fix]] VALUE'])).more, true);
	});

	test('one hid: delete, revert, get, history run; update and retime fill', () => {
		assert.deepEqual(firing([one]), ['delete', 'revert', 'get', 'history']);
		assert.deepEqual(firing([two]), ['delete', 'revert'], 'only a comma list takes two');
	});

	test('a time beside the hid completes retime, and only a command that takes -t', () => {
		assert.deepEqual(firing([one, time]), ['retime']);
	});

	test('nothing fires without an hid', () => {
		assert.deepEqual(firing([]), []);
		assert.deepEqual(firing([time]), []);
		assert.deepEqual(firing([mood]), []);
		assert.equal(fires(undefined, [one]), false, 'a command the grammar does not know');
	});
});

describe('what a press runs with the pills', () => {
	test('the hid goes right after the name, -t after the words', () => {
		assert.deepEqual(withPills(GRAMMAR, ['retime', '-5'], [one, time]).argv, [
			'retime',
			'abcde12345xy',
			'-5',
			'-t',
			'14:30'
		]);
		assert.deepEqual(withPills(GRAMMAR, ['delete'], [two]).argv, ['delete', 'abcde12345xy,fghij']);
	});

	// da-1f9d5: retime reads a time flag from now, `-r` from the entry's own time.
	test('a time that is a shift goes to retime with -r, a clock without it', () => {
		const pill = (text) => ({ id: 'cursor', kind: 'time', text });
		// Every word a relative selection is spelt with (`relArg`), not shapes picked by hand.
		const rels = [5, 10, 20, 7, 1, 25, 125, 1 / 3, 7.5, 61.25].map(relArg);
		assert.ok(rels.some((t) => t.startsWith('-q')) && rels.some((t) => t.endsWith('s')), rels.join(' | '));
		for (const text of rels)
			assert.deepEqual(withPills(GRAMMAR, ['retime'], [one, pill(text)]).argv, ['retime', 'abcde12345xy', '-r', ...text.split(' ')], text);
		for (const text of ['-t 14:30', '-y', '-D'])
			assert.deepEqual(withPills(GRAMMAR, ['retime'], [one, pill(text)]).argv, ['retime', 'abcde12345xy', ...text.split(' ')], text);
		assert.deepEqual(withPills(GRAMMAR, ['tail'], [pill('-q')]).argv, ['tail', '-q'], 'only retime');
		// da_z1pd5t35: the nowview's relative time is its dotted line, read from now.
		for (const text of rels)
			assert.deepEqual(withPills(GRAMMAR, ['retime'], [one, { ...pill(text), fromNow: true }]).argv, ['retime', 'abcde12345xy', ...text.split(' ')], text);
	});

	// `update A B note=x` takes B as a STATE (measured, vremya 09-17): several
	// hids are one comma-joined word, never words of their own.
	test('several hids are ONE word, joined by commas', () => {
		assert.deepEqual(withPills(GRAMMAR, ['update', 'note=x'], [two]).argv, ['update', 'abcde12345xy,fghij', 'note=x']);
	});

	// da-8ru0m: a tap writes a LOCKED hid into the line and it stays loaded,
	// so the Enter after must not put it there a second time.
	test('an hid already on the line is not added again, nor spent', () => {
		const locked = { ...two, locked: true };
		const { argv, used } = withPills(GRAMMAR, ['update', 'abcde12345xy,fghij', 'note=x'], [locked, time]);
		assert.deepEqual(argv, ['update', 'abcde12345xy,fghij', 'note=x']);
		assert.deepEqual(used, [], 'update takes no -t, and its hid is on the line already');
	});

	// da-8810n. The field goes in the command's OWN field slot — after
	// `meta show`, not after `meta` — and BEFORE the other pills, since
	// `tail -t 14:30 mood` is not the command `tail mood -t 14:30` is.
	test('a field pill fills the field slot, wherever that is, ahead of the other pills', () => {
		assert.deepEqual(withPills(GRAMMAR, ['tail'], [mood]).argv, ['tail', 'mood']);
		assert.deepEqual(withPills(GRAMMAR, ['meta', 'show'], [mood]).argv, ['meta', 'show', 'mood']);
		assert.deepEqual(withPills(GRAMMAR, ['setup'], [mood]).argv, ['setup', 'mood']);
		assert.deepEqual(withPills(GRAMMAR, ['stats'], [mood]).argv, ['stats', 'mood']);
		assert.deepEqual(withPills(GRAMMAR, ['tail'], [mood, time]).argv, ['tail', 'mood', '-t', '14:30']);
	});

	// THE SILENT ONE. The field is a line's first positional, so `moment coffee` with a
	// `mood` pill on the bar would log `mood` as coffee's STATE — a wrong
	// row, not an error. The slot is taken, so the pill is refused and stays.
	test('a command that already names a field does not get a second one', () => {
		const { argv, used } = withPills(GRAMMAR, ['moment', 'coffee'], [mood, time]);
		assert.deepEqual(argv, ['moment', 'coffee', '-t', '14:30']);
		assert.deepEqual(used, [time], 'the field pill was spent on a filled slot');
		assert.deepEqual(withPills(GRAMMAR, ['setup', 'coffee'], [mood]).argv, ['setup', 'coffee']);
	});

	// da-e9e5g. A flag's value is not a positional: `datum help --json`
	// says which flags take one (`takes_value`), so `-n 20` is one flag and
	// the slot after `tail` is still open — attached, clustered, or a value
	// that itself starts with a dash (`-t -8`).
	test('a field pill is placed past a flag and its value', () => {
		for (const line of [['tail', '-n', '20'], ['tail', '-n20'], ['tail', '-yt', '-8'], ['tail', '--time=-8'], ['stop', '-L=x'], ['stop', '-L', 'x']])
			assert.deepEqual(withPills(GRAMMAR, line, [mood]).argv, [...line, 'mood'], line.join(' '));
		const { argv, used } = withPills(GRAMMAR, ['tail', '-n', '20', 'coffee'], [mood]);
		assert.deepEqual([argv, used], [['tail', '-n', '20', 'coffee'], []], 'a flag does not hide a field already there');
	});

	// Where the grammar cannot say which words are a flag's, the pill is
	// refused — visible, where a misplacement would be a wrong row. A bare
	// `-w` may or may not own the word after it, so an optional-value flag
	// is refused bare; a value flag with nothing after
	// it would take the pill as its value; a flag the table does not list,
	// or a negative number, could be either. Canary deepseek, PR #62.
	test("and refused where a flag's words cannot be told apart", () => {
		for (const line of [
			['stop', '-L'],
			['tail', '-w', '5'],
			['tail', '-n'],
			['tail', '--db', 'x'],
			['tail', '--'],
			['tail', '-5']
		]) {
			const { argv, used } = withPills(GRAMMAR, line, [mood]);
			assert.deepEqual([argv, used], [line, []], line.join(' '));
		}
	});

	// The same refusal the hid has (review 1498), for the same reason.
	test('a first word the grammar does not know gets no field pill either', () => {
		const { argv, used } = withPills(GRAMMAR, ['coffee'], [mood, time]);
		assert.deepEqual(argv, ['coffee', '-t', '14:30']);
		assert.deepEqual(used, [time]);
		assert.deepEqual(withPills(null, ['tail'], [mood]).argv, ['tail']);
	});

	test('a pill the command does not take is not given, and not spent', () => {
		const { argv, used } = withPills(GRAMMAR, ['moment', 'coffee'], [one, time]);
		assert.deepEqual(argv, ['moment', 'coffee', '-t', '14:30']);
		assert.deepEqual(used, [time]);
		assert.deepEqual(withPills(GRAMMAR, ['undo'], [time]).argv, ['undo']);
	});

	// Review 1498: `coffee <hid>` logs the hid as coffee's STATE. A first
	// word the grammar does not know gets the time cursor, never the hid.
	test('a first word it does not know — or no grammar — gets every pill but the hid', () => {
		for (const [argv, want] of [
			[['mood', 'happy'], ['mood', 'happy', '-t', '14:30']],
			[['coffee'], ['coffee', '-t', '14:30']],
			[['myalias', 'x'], ['myalias', 'x', '-t', '14:30']]
		]) {
			const { argv: got, used } = withPills(GRAMMAR, argv, [one, time]);
			assert.deepEqual(got, want, argv.join(' '));
			assert.deepEqual(used, [time], 'the hid is not spent');
		}
		assert.deepEqual(withPills(null, ['get'], [one, time]).argv, ['get', '-t', '14:30']);
	});
});

describe('which commands are active under the pills', () => {
	/** The commands drawn, among those the slice above describes. */
	const active = (pills) =>
		commandsUnder(GRAMMAR, pills)
			.map((c) => c.name)
			.filter((name) => GRAMMAR.has(name));

	test('no pills, or no grammar and no hid: all of them, in the usual order', () => {
		assert.deepEqual(commandsUnder(GRAMMAR, []), COMMANDS);
		assert.deepEqual(commandsUnder(null, [time]), COMMANDS);
		// No grammar says who takes an id, so nothing is offered one — but
		// Help, which takes no pill and explains them all (da-vjwid).
		assert.deepEqual(commandsUnder(null, [one]).map((c) => c.name), ['help']);
	});

	test('no pill hides Help', () => {
		for (const pills of [[one], [two], [time], [mood], [mood, time]])
			assert.ok(commandsUnder(GRAMMAR, pills).some((c) => c.name === 'help'), JSON.stringify(pills));
	});

	// In the flat order (da-fg4w4): write's edits as vividn named them, then read's.
	test('one hid: the id commands, the rest hidden', () => {
		assert.deepEqual(active([one]), ['update', 'retime', 'delete', 'revert', 'get', 'history']);
		assert.equal(active([one]).includes('moment'), false);
	});

	test('two hids: what takes a comma list', () => {
		assert.deepEqual(active([two]), ['update', 'retime', 'delete', 'revert']);
	});

	test('a -t pill: what takes -t', () => {
		const names = active([time]);
		for (const n of ['moment', 'off', 'retime', 'tail']) assert.ok(names.includes(n), n);
		for (const n of ['now', 'get', 'delete', 'undo', 'revert']) assert.ok(!names.includes(n), n);
	});

	// da-8810n, and the trap the bead names: `fits` FAILS OPEN, so a kind it
	// has not been taught leaves every command visible and the filter
	// silently does nothing. What is held here is the HIDING.
	test('a field pill: what names a field — and `setup`, which the spec editor is reached by', () => {
		const names = active([mood]);
		for (const n of ['moment', 'off', 'tail', 'flag', 'stats', 'count', 'setup', 'now'])
			assert.ok(names.includes(n), `${n} takes a field and was hidden`);
		for (const n of ['get', 'delete', 'update', 'retime', 'grep', 'conflicts'])
			assert.ok(!names.includes(n), `${n} takes no field and was not hidden`);
	});

	// da-us1n1: collect's `-D` is no `-t`: only a command listing `--full-day` takes it.
	test('a -D pill: a command listing --full-day, not every command taking -t', () => {
		const D = { short: 'D', long: 'full-day', takes_value: false };
		const allday = { id: 'allday', kind: 'allday', text: '-D' };
		const grammar = grammarOf([entry('moment', ['datum moment <FIELD>'], [T, D]), entry('tail', ['datum tail [FIELD]'], [T]), entry('get', ['datum get <ID_OR_SLUG>'])]);
		assert.deepEqual([...grammar.keys()].filter((name) => fits(grammar.get(name), allday)), ['moment']);
		// The date bubble's, a day's pill (da_5ysq837x).
		const day = { id: 'date', kind: 'time', text: '-D' };
		assert.deepEqual([...grammar.keys()].filter((name) => fits(grammar.get(name), day)), ['moment']);
	});

	test('a field pill and a -t pill compose: both filters apply', () => {
		const names = active([mood, time]);
		for (const n of ['moment', 'off', 'tail']) assert.ok(names.includes(n), n);
		// `flag` names a field and takes no -t; `retime` takes -t and names
		// no field. Each pill hides the other's.
		for (const n of ['flag', 'retime']) assert.ok(!names.includes(n), n);
	});
});

// da-tu30m. vividn: «we need to somehow maintain the field filter, but have
// active in the input bar only the hid». A field pill beside an hid is
// CONTEXT: it narrows the panes, and no command sees it.
describe('a pill’s role: argument or context', () => {
	const active = (pills) =>
		commandsUnder(GRAMMAR, pills)
			.map((c) => c.name)
			.filter((name) => GRAMMAR.has(name));

	test('a field beside an hid is context; everything else is an argument', () => {
		assert.equal(roleOf(mood, [mood, one]), 'context');
		assert.equal(roleOf(mood, [one, mood, time]), 'context');
		assert.equal(roleOf(one, [mood, one]), 'argument');
		assert.equal(roleOf(time, [mood, one, time]), 'argument');
		// No hid: the field is the argument it always was.
		assert.equal(roleOf(mood, [mood]), 'argument');
		assert.equal(roleOf(mood, [mood, time]), 'argument');
		assert.deepEqual(argumentsOf([mood, one, time]), [one, time]);
	});

	test('with a context field, the hid’s commands come back', () => {
		// The positive arm: without roles a field and an hid leave Help alone, and
		// `revert`, whose grammar has a place for either.
		assert.deepEqual(
			[...GRAMMAR.keys()].filter((name) => [mood, one].every((p) => fits(GRAMMAR.get(name), p))),
			['revert']
		);
		const names = active([mood, one]);
		assert.deepEqual(names, active([one]));
		for (const n of ['get', 'delete', 'retime', 'history']) assert.ok(names.includes(n), n);
		assert.equal(fires(GRAMMAR.get('delete'), [mood, one]), true);
		assert.equal(fires(GRAMMAR.get('get'), [mood, one]), true);
	});

	test('a press carries no field while it is context, and does not spend it', () => {
		const { argv, used } = withPills(GRAMMAR, ['get'], [mood, one]);
		assert.deepEqual(argv, ['get', one.text]);
		assert.deepEqual(used, [one]);
		// `tail` takes a field, and still gets none: context is in no argv.
		assert.deepEqual(withPills(GRAMMAR, ['tail'], [mood, one]).argv, ['tail']);
	});

	// da_rj11gztd: `change outside`, its field left behind, turns on a new field named `outside`.
	test('a state goes only with its field: beside an hid a log takes both, any other command neither', () => {
		const state = { id: 'state', kind: 'state', text: 'happy' };
		assert.deepEqual(withPills(GRAMMAR, ['change'], [one, mood, state]), { argv: ['change', 'mood', 'happy'], used: [mood, state] });
		assert.deepEqual(withPills(GRAMMAR, ['get'], [one, mood, state]).argv, ['get', one.text]);
		assert.deepEqual(withPills(GRAMMAR, ['change'], [state]).argv, ['change']);
		assert.deepEqual(withPills(GRAMMAR, ['change', 'work'], [mood, state]).argv, ['change', 'work']);
	});
});

describe('the selection a tap makes', () => {
	const order = ['a1', 'b2', 'c3', 'd4', 'e5'];
	const tap = (current, hid, pick, anchor = null, locked = false) => picked(current, hid, pick, order, anchor, locked);

	test('a plain tap replaces; the same one again clears', () => {
		assert.deepEqual(tap(['a1', 'b2'], 'c3', 'replace'), ['c3']);
		assert.deepEqual(tap(['c3'], 'c3', 'replace'), []);
	});

	test('ctrl toggles; shift takes the range from the last tap', () => {
		assert.deepEqual(tap(['a1'], 'c3', 'toggle'), ['a1', 'c3']);
		assert.deepEqual(tap(['a1', 'c3'], 'a1', 'toggle'), ['c3']);
		assert.deepEqual(tap(['a1'], 'd4', 'range', 'a1'), ['a1', 'b2', 'c3', 'd4']);
		assert.deepEqual(tap(['e5'], 'b2', 'range', 'd4'), ['b2', 'c3', 'd4']);
	});

	test('a locked pill: a plain tap toggles, a range adds', () => {
		assert.equal(pickOf({ shiftKey: false, ctrlKey: false, metaKey: false }, true), 'toggle');
		assert.equal(pickOf({ shiftKey: false, ctrlKey: false, metaKey: true }, false), 'toggle');
		assert.deepEqual(tap(['e5'], 'c3', 'range', 'b2', true), ['e5', 'b2', 'c3']);
	});

	test('a short hid and a whole one are the same entry', () => {
		assert.deepEqual(picked(['abcde12345xy'], 'abcde', 'replace', [], null, false), []);
	});

	test('the pill: its text the hids, one ✕-able section each', () => {
		assert.equal(two.text, 'abcde12345xy,fghij');
		assert.deepEqual(
			two.sections.map((s) => s.text),
			['abcde', 'fghij']
		);
		assert.deepEqual(two.sections[0].rest, { text: 'fghij' });
		assert.deepEqual(one.sections, [{ text: 'abcde' }]);
		assert.equal(hidPill([]), null);
	});
});

// da-9frv2: a press is said the shortest way that runs the same line, by the
// words `fields --json` resolves through the CLI's own alias index.
describe('a press said the shortest way', () => {
	const fields = [
		{ field: 'smoke', words: [{ word: 'smoke', runs: ['moment', 'smoke'] }] },
		{ field: 'work', words: [{ word: 'work', runs: ['on', 'work'] }, { word: 'worke', runs: ['off', 'work'] }] },
		{
			field: 'posture',
			words: [
				{ word: 'posture', runs: ['change', 'posture'] },
				{ word: 'ochair', runs: ['change', 'posture', 'ochair'] }
			]
		},
		// Its word a user alias took: `fields --json` lists none.
		{ field: 'tea' }
	];
	const said = (argv) => shortest(argv, fields);

	test('the word its alias index says runs the head, the rest after it', () => {
		assert.deepEqual(said(['moment', 'smoke']), { argv: ['smoke'], cut: 2 });
		assert.deepEqual(said(['moment', 'smoke', '-t', '14:30']), { argv: ['smoke', '-t', '14:30'], cut: 2 });
		assert.deepEqual(said(['on', 'work']).argv, ['work']);
		assert.deepEqual(said(['off', 'work', 'dur=5']).argv, ['worke', 'dur=5']);
	});

	test('the longest head wins: a state’s word over its field’s', () => {
		assert.deepEqual(said(['change', 'posture', 'ochair']), { argv: ['ochair'], cut: 3 });
		assert.deepEqual(said(['change', 'posture', 'stand']).argv, ['posture', 'stand']);
	});

	test('no word that runs it: the command as it was', () => {
		for (const argv of [['moment', 'tea'], ['off', 'smoke'], ['moment', '-q', 'smoke'], ['record', 'other']])
			assert.deepEqual(said(argv), { argv, cut: 0 });
	});

	test('a state pill goes straight after its field, so its word runs the head', () => {
		const state = { id: 'state', kind: 'state', text: 'ochair' };
		const field = { id: 'field', kind: 'field', text: 'posture' };
		const { argv } = withPills(GRAMMAR, ['change'], [time, field, state]);
		assert.deepEqual(argv, ['change', 'posture', 'ochair', '-t', '14:30']);
		assert.deepEqual(said(argv).argv, ['ochair', '-t', '14:30']);
	});
});
