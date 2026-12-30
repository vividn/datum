// Which words of a typed line are drawn as pills (da_3p53aqmd), in node. How
// they are drawn, and the caret among them, is `wordpills.test.mjs`.

import test, { describe } from 'node:test';
import assert from 'node:assert/strict';
import { resolveLibAsSource } from './support/libhook.mjs';

resolveLibAsSource();
const { marksOf } = await import('../src/lib/wordPills.ts');

const FIELDS = [
	{ field: 'coffee', color: '#ffa500', stateColors: {}, keys: [] },
	{ field: 'mood', color: '#0000ff', stateColors: { happy: '#00aa00', sad: '#aa00aa' }, keys: [] },
	{ field: 'tea', color: '#00ff00', stateColors: {}, keys: [{ name: 'amount', required: true }] }
];
const TAKES = { field: 1, time: true, id: false, more: false, subcommands: [], bare: false, flags: [{ long: 'time', short: 't', takes_value: true }] };

/** Each mark, `kind:text` for a pill and `name=[text]` for a key's box, with the caret at the end or at `caret`. */
const drawn = (line, { caret = line.length, takes = TAKES } = {}) =>
	marksOf(line, caret, FIELDS, takes).map((m) => (m.pill ? `${m.pill.kind}:${m.pill.text}` : `${m.frame.name}=[${line.slice(m.said, m.to)}]`));

describe('a word is a pill', () => {
	test('once a space ends it, and only where it is a token', () => {
		assert.deepEqual(drawn('moment coffee'), []);
		assert.deepEqual(drawn('moment coffee '), ['field:coffee']);
		assert.deepEqual(drawn('moment nosuch '), []);
		assert.deepEqual(drawn('coffee mood ', { takes: null }), [], 'a command the grammar does not know');
	});
	test('a state of its field, one or several; another word is text', () => {
		assert.deepEqual(drawn('change mood happy '), ['field:mood', 'state:happy']);
		assert.deepEqual(drawn('change mood happy,sad '), ['field:mood', 'state:happy,sad']);
		assert.deepEqual(drawn('change mood glum '), ['field:mood']);
		assert.deepEqual(drawn('tail mood happy '), ['field:mood'], 'no log command');
	});
	test('a key=value, and a word that falls to a key', () => {
		assert.deepEqual(drawn('moment coffee cups=2 note="a b" '), ['field:coffee', 'cups=[2]', 'note=["a b"]']);
		assert.deepEqual(drawn('moment tea 3 '), ['field:tea', 'amount=[3]']);
	});
	test('a length, where the CLI reads one', () => {
		assert.deepEqual(drawn('on coffee 1h30m '), ['field:coffee', 'dur:1h30m']);
		assert.deepEqual(drawn('on coffee dur=25m '), ['field:coffee', 'dur:25m']);
		assert.deepEqual(drawn('change mood 25m '), ['field:mood'], 'a change’s first word is its state');
		assert.deepEqual(drawn('on tea 25m '), ['field:tea', 'amount=[25m]'], 'the key takes it first');
	});
	test('a time with its flag, and a day; a time that is none is text', () => {
		assert.deepEqual(drawn('moment coffee -t 14:30 '), ['field:coffee', 'time:-t 14:30']);
		assert.deepEqual(drawn('moment -y coffee '), ['time:-y', 'field:coffee']);
		assert.deepEqual(drawn('moment coffee -t 99:99 '), ['field:coffee']);
	});
	test('but the one the caret is in or just after', () => {
		const line = 'moment coffee cups=2 ';
		assert.deepEqual(drawn(line, { caret: 7 }), ['field:coffee', 'cups=[2]'], 'before it');
		assert.deepEqual(drawn(line, { caret: 10 }), ['cups=[2]']);
		assert.deepEqual(drawn(line, { caret: 13 }), ['cups=[2]']);
		assert.deepEqual(drawn(line, { caret: 14 }), ['field:coffee', 'cups=[2]'], 'after its space');
	});
	test('and none inside an open quote', () => {
		assert.deepEqual(drawn('moment coffee note="a '), ['field:coffee']);
	});
});
