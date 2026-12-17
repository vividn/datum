// What the output's tab says about a command (da_u6ng35af): «ACTION time field state», an action or a
// time every document shares said once, a failure first.
import test from 'node:test';
import assert from 'node:assert/strict';
import { tabWord } from '../src/lib/tabWord.ts';

const w = (text, time, field, state) => ({
	text,
	color: `#${text}`,
	time,
	what: [field, state].filter(Boolean).map((t) => ({ text: t, color: null }))
});
/** The tab's words in order, as it draws them. */
const said = (out) =>
	out.failed
		? 'ERROR!'
		: [
				out.action?.text,
				out.time,
				out.parts.map((p) => [p.action?.text, p.time, p.what.map((r) => r.text).join(' ')].filter(Boolean).join(' ')).join(', ')
			]
				.filter(Boolean)
				.join(' ');

for (const [name, words, failed, want] of [
	['nothing', [], false, ''],
	['one', [w('MOMENT', '12:10', 'coffee')], false, 'MOMENT 12:10 coffee'],
	['a state', [w('CHANGE', '12:10', 'mood', 'happy')], false, 'CHANGE 12:10 mood happy'],
	['a shared action and time', [w('MOMENT', '12:10', 'coffee'), w('MOMENT', '12:10', 'tea')], false, 'MOMENT 12:10 coffee, tea'],
	['a shared action, two times', [w('MOMENT', '12:10', 'coffee'), w('MOMENT', '12:15', 'tea')], false, 'MOMENT 12:10 coffee, 12:15 tea'],
	['two actions, a shared time', [w('MOMENT', '12:10', 'coffee'), w('CHANGE', '12:10', 'mood', 'ok')], false, 'MOMENT 12:10 coffee, CHANGE mood ok'],
	['a failure', [w('MOMENT', '12:10', 'coffee')], true, 'ERROR!'],
	['a FAILED document goes first', [w('MOMENT', '12:10', 'coffee'), w('FAILED', '12:10', 'tea')], false, 'FAILED 12:10 tea, MOMENT coffee']
])
	test(`${name} says «${want}»`, () => assert.equal(said(tabWord(words, failed)), want));

test("each action keeps its own color", () => {
	const out = tabWord([w('MOMENT', '1', 'a'), w('CHANGE', '1', 'b')], false);
	assert.deepEqual(out.parts.map((p) => p.action?.color), ['#MOMENT', '#CHANGE']);
});
