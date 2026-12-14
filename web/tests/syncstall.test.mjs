// datum.day's sync, against a native copy, where the page is slow
// (da_immyclv1): a session whose CLI process outlasts the stall limit ends
// saying where, freeing the turn. A busy refusal is syncgate's (da-dwm2y): a
// second `sync` from this same copy supersedes its first (da-vvwzl), never busy.
// Its own file: it waits out a 25-s limit and a 30-s apply, which the
// sync-native file, split once for the runner's per-file cap, has no room for.

import test, { after, before } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp } from './support/app.mjs';
import { countOf, nativeCopy, pairWith, relayed, startRelay, withWallClock } from './support/sync.mjs';
import { until } from './support/until.mjs';

let relay;
before(async () => {
	await startApp();
	relay = await startRelay();
});
after(async () => {
	await relay?.stop();
	await stopApp();
});

test('a session whose apply outlasts the limit ends saying where, the next is served, and the late apply lands after it, never beside it (da_immyclv1)', async () => {
	const native = await nativeCopy(relay);
	try {
		await withWallClock(
			async (app) => {
				assert.equal((await pairWith(app, native)).verified, true);
				const failed = () => app.page.evaluate(() => window.datum.sync.states().datum?.failed);
				// 30 s an op: past the stall limit, 5 idles of the tests' 5 s.
				await app.page.evaluate(() => localStorage.setItem('datum.syncApplyMsPerOp', '30000'));
				assert.equal((await native.run(['occur', 'held'])).code, 0);
				const began = Date.now();
				const stalls = native.spawn(['sync']);
				await until(() => app.page.evaluate(() => window.datum.sync.states().datum?.applying), Boolean);
				assert.equal(await failed(), undefined);
				const said = await until(failed, (f) => f !== undefined, 60000);
				const [, n] = /stalled in round \d+, apply: (\d+) ops received, 0 of \d+ applied; nothing moved for 25s/.exec(said) ?? [];
				assert.ok(n, said);
				await until(() => stalls.child.exitCode ?? stalls.child.signalCode, (c) => c !== null);
				// The next session is served and applies at once; the abandoned process
				// waits in the database worker's queue, one process at a time.
				await app.page.evaluate(() => localStorage.removeItem('datum.syncApplyMsPerOp'));
				const synced = await native.run(['sync']);
				assert.equal(synced.code, 0, synced.stdout + synced.stderr);
				assert.equal(await failed(), undefined);
				// Once the late apply has run, the op it brings again is one held: one entry, the copies agree.
				await new Promise((r) => setTimeout(r, Math.max(0, began + Number(n) * 30000 + 10000 - Date.now())));
				assert.equal(await countOf(app, 'held'), 1);
				const again = await native.run(['sync']);
				assert.match(again.stdout, /verify ok/, again.stdout + again.stderr);
			},
			{ prepare: relayed(relay) }
		);
	} finally {
		await native.close();
	}
});
