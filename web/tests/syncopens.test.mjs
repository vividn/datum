// A copy that is behind makes progress on every open of the page, however
// short (da-vvwzl). vividn, 2026-12-07, on a phone: «a user shouldn't need to
// leave the app open so long, it would be nice it the app can start making
// progress much quicker and then be able to gracefully keep making progress
// (even if only a few seconds of progress) every time the app is open».
//
// The page's applies are slowed, as a phone's are (`datum.syncApplyMsPerOp`,
// each `sync pipe apply` waiting before it runs and commits), and it is open
// a few seconds at a time, then reloaded. What it holds after each open is
// what it kept: an apply cut short commits nothing.

import test, { after, before } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp } from './support/app.mjs';
import { backup, countOf, nativeCopy, pairWith, relayed, startRelay, verifyOf, withWallClock } from './support/sync.mjs';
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

/** The native copy's history the page is behind by. */
const N = 2400;
/** A slow phone's apply: N ops take N × this in all, past several opens. */
const MS_PER_OP = 6;
/** How long each open lasts. */
const OPEN_MS = 6000;

const held = async (app) => (await Promise.all(['tea', 'mood', 'work'].map((f) => countOf(app, f)))).reduce((a, b) => a + b);

test('every short open of the page keeps more of a history it is behind on, until it holds it all', async () => {
	const native = await nativeCopy(relay);
	try {
		await withWallClock(
			async (app) => {
				assert.equal((await pairWith(app, native)).verified, true);
				native.spawn(['sync', 'run']);
				await app.page.evaluate((ms) => localStorage.setItem('datum.syncApplyMsPerOp', String(ms)), MS_PER_OP);
				const restored = await native.run(['db', 'restore', '-', '--merge', '-y'], backup(N));
				assert.equal(restored.code, 0, restored.stderr);
				const kept = [await held(app)];
				for (let open = 0; kept.at(-1) < N; open++) {
					assert.ok(open < 20, `still behind after ${open} opens: ${kept.join(' → ')}`);
					await app.reload();
					await new Promise((r) => setTimeout(r, OPEN_MS));
					kept.push(await held(app));
					console.log(`open ${open + 1}: ${kept.at(-1)} of ${N}`);
					assert.ok(kept.at(-1) > kept.at(-2), `an open of ${OPEN_MS} ms kept nothing: ${kept.join(' → ')}`);
				}
				// Whole, and the same as the native copy's.
				const whole = await native.verify();
				await until(() => verifyOf(app), (v) => v === whole, 30_000);
			},
			{ prepare: relayed(relay) }
		);
	} finally {
		await native.close();
	}
});
