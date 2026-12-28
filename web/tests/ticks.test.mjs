// The time control's axis (da_ml33pn1s, #lib/ticks.ts), on a 375px phone whose clock is 96px wide in the middle.

import test from 'node:test';
import assert from 'node:assert/strict';
import { axisAt, drawn, lengthAxis, lengthNotch, majorLength, minutesAt, notchAt, onMajor, spot } from '../src/lib/ticks.ts';

const WIDTH = 375;
const digits = { left: WIDTH / 2 - 48, width: 96 };
const at = (i, day) => axisAt(digits.left + (96 * (i + 0.5)) / 8, digits, WIDTH, day);
/** Its last notches lie at the screen's edges. */
const toEdges = (axis, width) =>
	assert.deepEqual([-axis.back, axis.ahead].map((n) => Math.round(axis.zero + spot(axis, n))), [16, width - 16]);
const all = (axis) => Array.from({ length: axis.back + axis.ahead + 1 }, (_, i) => i - axis.back);

test('each region is a step, 30 notches each way and a minute’s 60, to both edges: the inner ones from the middle, the outer ones from the thumb', () => {
	const axes = [0, 1, 3, 4, 6, 7].map((i) => at(i));
	assert.deepEqual(axes.map((a) => a.step), [900, 300, 60, 60, 10, 1]);
	assert.deepEqual(axes.map((a) => [a.back, a.ahead]), [30, 30, 60, 60, 30, 30].map((n) => [n, n]));
	for (const a of axes.slice(1, 5)) assert.equal(a.zero, WIDTH / 2);
	for (const a of axes) toEdges(a, WIDTH);
	const wider = { left: 430 / 2 - 48, width: 96 };
	for (const i of [0, 3, 7]) toEdges(axisAt(wider.left + 12 * (i + 0.5), wider, 430), 430);
	const [hours, seconds] = [axes[0], axes[5]];
	assert.deepEqual([hours.zero, seconds.zero], [digits.left + 6, digits.left + 90]);
	assert.deepEqual([at(6, true).step, at(7, true).step], [60, 60], 'a whole day is dragged by seconds');
});

test('the first notch needs travel, each gap is narrower than the one before, and every notch is landed on, by a whole px where 30 lie', () => {
	for (const width of [320, 375, 1280])
		for (const i of [1, 3, 6]) {
			const box = { left: width / 2 - 48, width: 96 };
			const axis = axisAt(box.left + 12 * (i + 0.5), box, width);
			assert.equal(notchAt(axis, 8), 0);
			assert.equal(notchAt(axis, -8), 0);
			const gaps = Array.from({ length: axis.ahead }, (_, n) => spot(axis, n + 1) - spot(axis, n));
			assert.ok(gaps.every((g, n) => !n || g < gaps[n - 1]), gaps.join());
			// A phone's sixty minutes lie under a px apart at the edge.
			const px = axis.ahead > 30 ? 0.5 : 1;
			const x = box.left + 12 * (i + 0.5);
			const landed = new Set(Array.from({ length: width / px + 1 }, (_, to) => notchAt(axis, to * px - x)));
			for (const n of all(axis)) assert.ok(landed.has(n), `${width}: no px is notch ${n}`);
			assert.equal(notchAt(axis, 9999), axis.ahead);
		}
});

test('far out only the majors are drawn', () => {
	const axis = at(3);
	const major = (n) => onMajor(axis.step, n * axis.step);
	const seen = drawn(axis, major);
	assert.deepEqual(seen.filter((n) => n >= 0 && n <= 5), [0, 1, 2, 3, 4, 5]);
	assert.deepEqual(seen.filter((n) => n > 14), [15, 20, 25, 30, 35, 40, 45, 50, 55, 60]);
});

test('on a wide screen the clock by the rail has its axis clear of it, no wider a side than a phone’s, every notch in the mouse’s reach', () => {
	for (const [left, row] of [[106, 81], [265, 240]])
		for (const i of [0, 1, 3, 6, 7]) {
			const box = { left, width: 80 };
			const x = left + 10 * (i + 0.5);
			const axis = axisAt(x, box, 1280, false, row);
			assert.equal((axis.zero + spot(axis, -axis.back)).toFixed(1), (row + 16).toFixed(1), `${i} of a row at ${row}`);
			assert.equal(spot(axis, axis.ahead).toFixed(1), '171.5');
			if (i === 3) assert.deepEqual([10, 14].map((dx) => notchAt(axis, dx)), [0, 1], 'the first minute is far off');
			assert.deepEqual([16 - x, 1264 - x].map((dx) => notchAt(axis, dx)), [-axis.back, axis.ahead], `${i}`);
		}
});

test('a length’s notches are a minute to 30, then 5, the hour at the left edge from any press, and to the right 20 even minutes', () => {
	assert.deepEqual([1, 29, 30, 31, 36, -31].map(minutesAt), [1, 29, 30, 35, 60, 35]);
	assert.deepEqual([0, 1.5, 30, 32, 35, 60, 90].map(lengthNotch), [0, 1.5, 30, 30.4, 31, 36, 42]);
	assert.deepEqual(Array.from({ length: 37 }, (_, n) => n).map(minutesAt).filter((m) => majorLength(m, -1)), [0, 5, 10, 15, 20, 25, 30, 45, 60]);
	assert.deepEqual([30, 35, 41, -40].map((m) => majorLength(m, 1)), [true, true, false, true]);
	for (const [x, width, row, minors] of [[315, 375, 0, false], [290, 375, 0, false], [265, 320, 0, false], [250, 1280, 81, true]]) {
		const axis = lengthAxis(x, width, row);
		assert.equal(axis.zero, x);
		assert.equal(Math.round(x + spot(axis, -36)), row + 16);
		assert.deepEqual([axis.back, axis.ahead], [36, 20], `${x} of ${width}`);
		assert.equal(Math.round(x + spot(axis, 20)), width - 16);
		for (let n = 1; n <= 20; n++) assert.ok(Math.abs(spot(axis, n) - (n * (width - 16 - x)) / 20) < 1e-6, `${x} of ${width}: ${n} is not even`);
		const landed = new Set(Array.from({ length: width }, (_, to) => notchAt(axis, to - x)));
		for (let n = -36; n <= 20; n++) assert.ok(landed.has(n), `${x} of ${width}: no px is notch ${n}`);
		const right = drawn(axis, (n) => majorLength(n, n)).filter((n) => n > 0);
		assert.deepEqual(right, minors ? Array.from({ length: 20 }, (_, i) => i + 1) : [5, 10, 15, 20]);
	}
});
