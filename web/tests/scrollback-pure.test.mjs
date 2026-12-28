// How many of a command's entries stand side by side, in node (da-5iyo).
//
// The widths themselves are measured against the built app
// (`scrollback.test.mjs`); this file is about what the two numbers MEAN:
// as many as fit at the width an entry wants, and never fewer than two
// where two can be read.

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

const { GAP, MIN, WANT, columnsIn } = await import('../src/lib/scrollback.ts');

describe('how many columns a box holds', () => {
	test('is one until two of them can be read', () => {
		assert.equal(columnsIn(2 * MIN + GAP - 1), 1);
		assert.equal(columnsIn(2 * MIN + GAP), 2);
	});

	test('is two for as long as two is all that fits at the width an entry wants', () => {
		assert.equal(columnsIn(2 * MIN + GAP), 2);
		assert.equal(columnsIn(2 * WANT + GAP), 2);
		assert.equal(columnsIn(3 * WANT + 2 * GAP - 1), 2);
	});

	test('is as many as fit at that width once there is room for three', () => {
		assert.equal(columnsIn(3 * WANT + 2 * GAP), 3);
		assert.equal(columnsIn(4 * WANT + 3 * GAP), 4);
	});

	test('is one for a box too narrow, and for a box not measured yet', () => {
		assert.equal(columnsIn(MIN), 1);
		assert.equal(columnsIn(0), 1);
	});
});
