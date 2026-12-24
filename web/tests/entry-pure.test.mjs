// The entry modal's reading of `history --json` and its one `update` (da_0ruluai2), in node.

import test from 'node:test';
import assert from 'node:assert/strict';
import { shared, trail, updateArgv } from '#lib/entry.ts';

test('a create lists its state and data; an update reads as a change from the value before, a key new as new, one taken out as gone, no stamps', () => {
	const t = trail([
		{ version: 3, effect: { set: { modify_time: 't' }, unset: ['data.kind'] } },
		{ version: 2, effect: { set: { content_hash: 'x', modify_time: 't', 'data.cups': 3, 'data.size': 'L' } } },
		{ version: 1, effect: { create: { state: 'on', data: { cups: 2, kind: 'latte' } } } }
	]);
	assert.deepEqual(t.get(1), [
		{ key: 'state', to: 'on' },
		{ key: 'cups', to: 2 },
		{ key: 'kind', to: 'latte' }
	]);
	assert.deepEqual(t.get(2), [
		{ key: 'cups', from: 2, to: 3 },
		{ key: 'size', to: 'L' }
	]);
	assert.deepEqual(t.get(3), [{ key: 'kind', from: 'latte', gone: true }]);
});

test('the edits are one update: changed keys, new keys, `key=` for one taken out, nothing for none', () => {
	const before = { state: 'on', cups: 2, tags: ['a'], kind: 'latte' };
	assert.equal(updateArgv('h', before, { state: 'on', cups: '2', tags: '["a"]', kind: 'latte' }), null);
	assert.deepEqual(updateArgv('h', before, { state: 'off', cups: '3', tags: '["a"]', size: 'L' }), ['update', 'h', 'state=off', 'cups=3', 'size=L', 'kind=']);
});

test('several entries start from what they share, a key they differ on blank: left so it writes nothing, taken out it goes from all', () => {
	const before = shared([
		{ state: 'on', data: { cups: 2, kind: 'latte', size: 'L' } },
		{ state: 'on', data: { cups: 3, kind: 'latte' } }
	]);
	assert.deepEqual(before, { state: 'on', cups: '', kind: 'latte', size: '' });
	assert.equal(updateArgv('a,b', before, { state: 'on', cups: '', kind: 'latte', size: '' }), null);
	assert.deepEqual(updateArgv('a,b', before, { state: 'on', cups: '4', kind: 'latte' }), ['update', 'a,b', 'cups=4', 'size=']);
	assert.deepEqual(shared([{ state: null, data: null }]), {});
});
