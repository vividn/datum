// No keyboard respells what is typed where a datum line, a field, state, key
// or alias name, or a time is typed (da-8sgnf, vividn, 2026-12-01: «prevent
// respelling valid nonword aliases»). Each such input says so four ways:
// spellcheck and autocapitalize for every browser, autocorrect="off" for
// Safari's keyboard and, through Chromium's IME flags, Gboard's (it drops
// EditorInfo's TYPE_TEXT_FLAG_AUTO_CORRECT), and autocomplete="off", which
// Chromium on Android passes as TYPE_TEXT_FLAG_NO_SUGGESTIONS.
// Read from each component's markup, by the svelte compiler's own parse.

import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { parse } from 'svelte/compiler';

const LITERAL = { spellcheck: 'false', autocapitalize: 'none', autocomplete: 'off', autocorrect: 'off' };

/** Every `<input>` in a component, as its static attributes (a dynamic one is `{…}`). */
function inputs(file) {
	const found = [];
	const walk = (node) => {
		if (!node || typeof node !== 'object') return;
		if (Array.isArray(node)) return node.forEach(walk);
		if (node.type === 'RegularElement' && node.name === 'input') {
			const attrs = {};
			for (const a of node.attributes) {
				if (a.type !== 'Attribute') continue;
				attrs[a.name] = a.value === true ? '' : Array.isArray(a.value) && a.value.every((v) => v.type === 'Text') ? a.value.map((v) => v.data).join('') : '{…}';
			}
			found.push(attrs);
		}
		for (const [k, v] of Object.entries(node)) if (k !== 'parent') walk(v);
	};
	walk(parse(readFileSync(join(import.meta.dirname, '..', 'src', 'lib', file), 'utf8'), { modern: true }).fragment);
	return found;
}

// [component, which inputs (an attribute and its value, or every input), how many]
const LITERAL_INPUTS = [
	['Prompt.svelte', ['type', 'text'], 1],
	['CustomPane.svelte', ['class', 'command'], 1],
	['layout/SetupHome.svelte', ['class', 'field'], 1],
	['layout/FieldBasics.svelte', ['class', 'field'], 1],
	// A state's name; the aliases tab's name and expansion went with the hand list (da-oklbf).
	['FieldForm.svelte', ['class', 'name'], 1],
	['FieldForm.svelte', ['class', 'rename-to'], 1],
	['FieldForm.svelte', ['class', 'lookup'], 1],
	['DataKeys.svelte', ['aria-label', "the key's name"], 1],
	// The time typed in collect's time picker (da-m4w0s: the `-t` box it replaced).
	['TimePicker.svelte', ['data-picker-typed', ''], 1],
	['CollectWhen.svelte', ['data-type-dur', ''], 1],
	// The name typed, not `new database`'s switch beside it (da-wfa65).
	['Ask.svelte', ['type', 'text'], 1],
	['Confirm.svelte', null, 1],
	['layout/ConflictsWidget.svelte', ['placeholder', 'a, b or a value'], 1],
];

for (const [file, which, count] of LITERAL_INPUTS) {
	const named = which ? `${which[0]}="${which[1]}"` : 'its input';
	test(`${file}: ${named} asks every keyboard not to correct, suggest or capitalize`, () => {
		const picked = inputs(file).filter((a) => !which || a[which[0]] === which[1]);
		assert.equal(picked.length, count, `${count} input(s) by ${named}`);
		for (const attrs of picked) for (const [k, v] of Object.entries(LITERAL)) assert.equal(attrs[k], v, `${named}: ${k}`);
	});
}

test("a description, a field's or a state's, is prose and keeps the keyboard's correction", () => {
	const prose = ['layout/FieldBasics.svelte', 'FieldForm.svelte'].flatMap(inputs).filter((a) => a.class === 'description' || a.class === 'meaning');
	assert.equal(prose.length, 2);
	for (const attrs of prose) assert.equal(attrs.autocorrect, undefined);
});
