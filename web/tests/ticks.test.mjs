// The time control's axis (da_ml33pn1s, #lib/ticks.ts), on a 375px phone whose clock is 96px wide in the middle.

import test from 'node:test';
import assert from 'node:assert/strict';
import { axisAt, drawn, lengthAxis, lengthNotch, majorLength, minutesAt, notchAt, onMajor, spot } from '../src/lib/ticks.ts';

const WIDTH = 375;
const digits = { left: WIDTH / 2 - 48, width: 96 };
const at = (i, day) => axisAt(digits.left + (96 * (i + 0.5)) / 8, digits, WIDTH, day);
const all = (axis) => Array.from({ length: axis.back + axis.ahead + 1 }, (_, i) => i - axis.back);

test('each region is a step: the inner ones 30 notches each way from the middle, the outer ones from the thumb, as many as fit', () => {
	const axes = [0, 1, 3, 4, 6, 7].map((i) => at(i));
	assert.deepEqual(axes.map((a) => a.step), [900, 300, 60, 60, 10, 1]);
	for (const a of axes.slice(1, 5)) assert.deepEqual([a.zero, a.back, a.ahead], [WIDTH / 2, 30, 30]);
	const [hours, seconds] = [axes[0], axes[5]];
	assert.deepEqual([hours.zero, seconds.zero], [digits.left + 6, digits.left + 90]);
	assert.deepEqual([hours.ahead, seconds.back], [30, 30]);
	assert.ok(hours.back > 5 && hours.back < 30 && seconds.ahead === hours.back, `${hours.back} and ${seconds.ahead}`);
	assert.ok(hours.zero + spot(hours, -hours.back) >= 0 && seconds.zero + spot(seconds, seconds.ahead) <= WIDTH);
	assert.deepEqual([at(6, true).step, at(7, true).step], [60, 60], 'a whole day is dragged by seconds');
});

test('the first notch needs travel, each gap is narrower than the one before, and every notch is landed on by a whole px', () => {
	for (const width of [320, 375, 1280])
		for (const i of [1, 3, 6]) {
			const box = { left: width / 2 - 48, width: 96 };
			const axis = axisAt(box.left + 12 * (i + 0.5), box, width);
			assert.equal(notchAt(axis, 8), 0);
			assert.equal(notchAt(axis, -8), 0);
			const gaps = Array.from({ length: 30 }, (_, n) => spot(axis, n + 1) - spot(axis, n));
			assert.ok(gaps.every((g, n) => !n || g < gaps[n - 1]), gaps.join());
			const landed = new Set(Array.from({ length: width }, (_, x) => notchAt(axis, x - width / 2)));
			for (const n of all(axis)) assert.ok(landed.has(n), `${width}: no px is notch ${n}`);
			assert.equal(notchAt(axis, 9999), 30);
		}
});

test('far out only the majors are drawn', () => {
	const axis = at(3);
	const major = (n) => onMajor(axis.step, n * axis.step);
	const seen = drawn(axis, major);
	assert.deepEqual(seen.filter((n) => n >= 0 && n <= 5), [0, 1, 2, 3, 4, 5]);
	assert.deepEqual(seen.filter((n) => n > 14), [15, 20, 25, 30]);
});

test('on a wide screen the clock by the rail has its axis clear of it, the notches still in the mouse’s reach', () => {
	const box = { left: 106, width: 80 };
	for (const i of [0, 1, 3, 6, 7]) {
		const x = box.left + 10 * (i + 0.5);
		const axis = axisAt(x, box, 1280, false, 81);
		assert.ok(axis.zero + spot(axis, -axis.back) >= 81, `${i} is under the rail`);
		assert.ok(axis.back >= 5 && x + spot(axis, -axis.back) >= 0, `${i}: ${axis.back} back`);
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
