// What a tap adds to the now strips before the database answers (`pendingOf`), in node (da-kfc2z).
//
// vividn, 2026-11-30: «when turning a field off it shows the color of the field while sweeping, rather than
// transparency; stripes aren't swept appropriately». Collect turns a change field off as `change <field> false`, and
// a multi-state is `change <field> a,b`: neither is one state with a color.

import test from 'node:test';
import assert from 'node:assert/strict';
import { resolveLibAsSource } from './support/libhook.mjs';

resolveLibAsSource();
const { pendingOf } = await import('../src/lib/nowStrip.ts');

const mood = { field: 'mood', y: 0.2, height: 0.1, color: '#dc27c0', stateColors: { happy: '#ffcc00' } };
const posture = { field: 'posture', y: 0.5, height: 0.1, color: '#2facb7', stateColors: { vertical: '#10a020', sit: '#a02010' } };
const work = { field: 'work', y: 0.6, height: 0.1, color: '#2050e0', stateColors: {} };
// An object state's color keyed by its label, `{hades}`, as `fields --json` keys it (da-65mbu).
const game = { field: 'game', y: 0.7, height: 0.1, color: '#dc27c0', stateColors: { '{hades}': '#e04020', sad: '#3050a0', 'a,b': '#20a060', c: '#a0a020' } };
const fields = [mood, posture, work, game];
const fill = (...argv) => pendingOf(argv, fields, 1000)?.fill;

test('a change to off is an end, its lane clipped, as off is: false as collect sends it, and every spelling datum reads as off', () => {
	for (const off of ['false', 'False', 'TRACKED', 'off', 'end', 'stop']) assert.equal(fill('change', 'mood', off), null, off);
	assert.equal(fill('switch', 'mood', 'false'), null, 'switch, the old word');
});

test("a change to several states is striped in each state's color, in order, an off member unpainted", () => {
	assert.deepEqual(fill('change', 'posture', 'vertical,sit'), ['#10a020', '#a02010']);
	assert.deepEqual(fill('change', 'posture', 'sit,vertical'), ['#a02010', '#10a020']);
	assert.deepEqual(fill('change', 'posture', 'sit,lie'), ['#a02010', '#2facb7'], "a state with no color takes the field's");
	assert.deepEqual(fill('change', 'posture', 'sit,false'), ['#a02010', 'none']);
	assert.equal(fill('change', 'posture', 'sit, lie'), '#2facb7', 'a comma before a space is text: one state');
});

test("a change to one state is that state's color, the field's where it has none", () => {
	assert.equal(fill('change', 'mood', 'happy'), '#ffcc00');
	assert.equal(fill('change', 'mood', 'meh'), '#dc27c0');
	assert.equal(fill('change', 'mood', 'sit,'), '#dc27c0', 'a trailing comma is dropped');
});

test('on, off and a moment are as they were', () => {
	assert.equal(fill('on', 'work'), '#2050e0');
	assert.equal(fill('start', 'work'), '#2050e0');
	assert.equal(fill('off', 'work'), null);
	assert.equal(fill('end', 'work'), null);
	const dot = pendingOf(['moment', 'mood'], fields, 1000);
	assert.equal(dot.fill, '#dc27c0');
	assert.equal(dot.dot, true);
	assert.equal(dot.from, dot.to);
	assert.equal(pendingOf(['change', 'mood'], fields, 1000), null, 'a change with no state');
	assert.equal(pendingOf(['change', 'mood', 'happy', '-t', '9'], fields, 1000), null, 'a time with it');
	assert.equal(pendingOf(['change', 'nobody', 'happy'], fields, 1000), null, 'no such field');
});

test("a JSON-form state is read as the CLI reads it, not split on every comma (da-492mp)", () => {
	const hades = '{"id":"hades","medium":"videogame"}';
	assert.equal(fill('change', 'game', hades), '#e04020', "an object in its id's color");
	assert.deepEqual(fill('change', 'game', `[${hades},sad]`), ['#e04020', '#3050a0'], 'a set of an object and a word, as collect builds it');
	assert.deepEqual(fill('change', 'game', '["a,b","c"]'), ['#20a060', '#a0a020'], 'a member holding a comma is one stripe');
	assert.deepEqual(fill('change', 'game', '[sad,false]'), ['#3050a0', 'none'], 'an off member unpainted');
	assert.equal(fill('change', 'game', '{"id":"zagreus"}'), '#dc27c0', "an object with no color of its own takes the field's");
	assert.equal(fill('change', 'game', '{not json'), '#dc27c0', 'a state that does not parse is read as before');
});
