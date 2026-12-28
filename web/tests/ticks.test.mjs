// The time control's axis (da_ml33pn1s, #lib/ticks.ts), on a 375px phone whose clock is 96px wide in the middle.

import test from 'node:test';
import assert from 'node:assert/strict';
import { axisAt, drawn, notchAt, onMajor, spot } from '../src/lib/ticks.ts';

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
	assert.ok(hours.zero + spot(hours.scale, -hours.back) >= 0 && seconds.zero + spot(seconds.scale, seconds.ahead) <= WIDTH);
	assert.deepEqual([at(6, true).step, at(7, true).step], [60, 60], 'a whole day is dragged by seconds');
});

test('the first notch needs travel, each gap is narrower than the one before, and every notch is landed on by a whole px', () => {
	for (const width of [320, 375, 1280])
		for (const i of [1, 3, 6]) {
			const box = { left: width / 2 - 48, width: 96 };
			const axis = axisAt(box.left + 12 * (i + 0.5), box, width);
			assert.equal(notchAt(axis, 8), 0);
			assert.equal(notchAt(axis, -8), 0);
			const gaps = Array.from({ length: 30 }, (_, n) => spot(axis.scale, n + 1) - spot(axis.scale, n));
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
		assert.ok(axis.zero + spot(axis.scale, -axis.back) >= 81, `${i} is under the rail`);
		assert.ok(axis.back >= 5 && x + spot(axis.scale, -axis.back) >= 0, `${i}: ${axis.back} back`);
	}
});
