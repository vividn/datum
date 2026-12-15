// src/app.html's old-browser line (da_mwfz0vvk) runs where the app's own
// JavaScript cannot parse, so its script is ES5: an edit that slips in an arrow,
// a `const` or a template string fails here, not on an old phone.

import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';

// acorn is svelte's, not a dependency of our own.
const require = createRequire(import.meta.url);
const { parse } = createRequire(require.resolve('svelte/package.json'))('acorn');

const html = readFileSync(new URL('../src/app.html', import.meta.url), 'utf8');
const line = [...html.matchAll(/<script>([\s\S]*?)<\/script>/g)].map((m) => m[1]).find((s) => s.includes('document.write'));

test("app.html's old-browser line is ES5", () => {
	assert.ok(line, 'the script writing the line');
	parse(line, { ecmaVersion: 5, sourceType: 'script' });
});

test('the ES5 parse refuses what an edit could slip in', () => {
	for (const modern of ['var f = () => 1;', 'const a = 1;', 'var s = `x`;', 'var o = a?.b;'])
		assert.throws(() => parse(modern, { ecmaVersion: 5, sourceType: 'script' }), SyntaxError, modern);
});
