// The analyze widget's bins and its mean, in node (da_xz5pu22k): the only
// arithmetic the Analyze tab does itself. Its counts and hours are the CLI's,
// asserted against a seeded database in `analyze.test.mjs`.

import test from 'node:test';
import assert from 'node:assert/strict';
import { resolveLibAsSource } from './support/libhook.mjs';

resolveLibAsSource();
const { spansOf, spansOver, talliesOf, trailingMean } = await import('../src/lib/analyze.ts');

/** A date as the lived day number the widget counts in. */
const day = (iso) => Date.parse(`${iso}T00:00Z`) / 86_400_000;

test('a trailing mean of three: null until three bars, then each with the two before it', () => {
	assert.deepEqual(trailingMean([0, 0, 0, 0, 2, 1, 0], 3), [null, null, 0, 0, 2 / 3, 1, 1]);
	assert.deepEqual(trailingMean([4, 2], 0), [null, null], 'none drawn');
	assert.deepEqual(trailingMean([4, 2], 1), [4, 2]);
});

test('month bins are whole calendar months, their widths 28 to 31 days, the current one last', () => {
	assert.deepEqual(
		spansOf(day('2026-03-10'), 'month', 3).map(({ since, until }) => [since, until]),
		[
			['2026-01-01', '2026-01-31'],
			['2026-02-01', '2026-02-28'],
			['2026-03-01', '2026-03-31']
		]
	);
});

test('week bins run Monday to Sunday', () => {
	// 2026-12-15 is a Tuesday.
	assert.deepEqual(
		spansOf(day('2026-12-15'), 'week', 2).map(({ since, until }) => [since, until]),
		[
			['2026-12-07', '2026-12-13'],
			['2026-12-14', '2026-12-20']
		]
	);
});

test('a bin’s hours leave out the gaps and the statuses', () => {
	const states = ['false', 'null', 'IGNORED', 'TRACKED', 'happy', 'sad'].map((state, i) => ({ state, count: 1, duration_seconds: 60 * (i + 1) }));
	assert.deepEqual(talliesOf({ bins: [{ since: '2026-12-15', count: 6, states }, { since: '2026-12-16', count: 0, states: [] }] }), [
		{ x: day('2026-12-15'), count: 6, seconds: { happy: 300, sad: 360 } },
		{ x: day('2026-12-16'), count: 0, seconds: {} }
	]);
});

test('a window draws every bin it touches: 1W is seven days, or the two weeks its days fall in', () => {
	assert.equal(spansOver(day('2026-12-15'), 'day', '1W').length, 7);
	assert.deepEqual(
		spansOver(day('2026-12-15'), 'week', '1W').map(({ since }) => since),
		['2026-12-07', '2026-12-14']
	);
	assert.deepEqual(
		spansOver(day('2026-12-15'), 'month', '3M').map(({ since }) => since),
		['2026-09-01', '2026-10-01', '2026-11-01', '2026-12-01']
	);
});
