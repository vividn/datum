// While a copy's first sync in over an hour runs, every pane stays whole,
// bright and answering, and the day view draws the stretch since its last
// sync as it draws any other (da-g5jjp dimmed it; da-bqcdi, vividn,
// 2026-11-30: «let's get rid of the dimming feature in general, even when
// loading data, or syncing, or loading the app. Everything should be full
// brightness and still interactable.»).
//
// The page's clock is held at the wall clock's, as a native copy runs on it,
// and moved on two hours to make the last sync two hours old.

import test, { after, before } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { backup, countOf, nativeCopy, relayed, startRelay } from './support/sync.mjs';
import { shownAt } from './support/daystrip.mjs';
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

const HOUR = 3_600_000;
/**
 * The page and a native copy paired and synced, the native one then
 * serving (`sync run`), and `body` run.
 */
async function paired(body) {
	const native = await nativeCopy(relay);
	try {
		await withApp(
			async (app) => {
				const inviting = native.spawn(['sync', 'chain', 'invite']);
				const said = await until(() => /datum sync chain join '([^']+)'/.exec(inviting.stdout), Boolean);
				const report = await app.page.evaluate((t) => window.datum.sync.connect('datum', t), said[1]);
				assert.equal(report.verified, true, JSON.stringify(report));
				inviting.child.kill();
				native.spawn(['sync', 'run']);
				await body(app, native);
			},
			{ clock: Date.now(), prepare: relayed(relay) }
		);
	} finally {
		await native.close();
	}
}

/**
 * What another device wrote meanwhile: `n` entries the native copy pushes
 * as it writes them, waited for until the open tab applies them, so the
 * reload cuts that session short.
 */
async function wrote(app, native, n) {
	assert.equal((await native.run(['db', 'restore', '-', '--merge', '-y'], backup(n))).code, 0);
	await until(() => app.page.evaluate(() => window.datum.sync.states().datum?.applying), Boolean);
}

/** How `title`'s pane shows: through every ancestor's opacity, and whether anything over it takes its input. */
const look = (app, title) =>
	app.page.evaluate((t) => {
		const pane = document.querySelector(`[data-title="${t}"]`);
		let opacity = 1;
		let inert = false;
		for (let e = pane.querySelector('table, pre, svg'); e; e = e.parentElement) {
			opacity *= +getComputedStyle(e).opacity;
			inert ||= e.inert;
		}
		return { opacity, inert, stale: !!pane.querySelector('[data-stale]') };
	}, title);

test('while the first sync runs, every pane stays whole, bright and answering (da-xzty6, da-bqcdi)', async () => {
	await paired(async (app, native) => {
		// vividn: «while syncing tail is dimmed and unusable … the two widgets
		// should still be useable and act as normal».
		await wrote(app, native, 3000);
		// Each check below wants the sync under way: held after its first
		// apply until they are done, or a fast runner lands it between polls
		// (da-rn8fs).
		await app.page.evaluate(() => localStorage.setItem('datum.syncGateApplyAfter', '1'));
		await app.clock.forward(2 * HOUR);
		await app.reload();
		const syncing = async (what) => {
			const n = await countOf(app, 'tea');
			assert.ok(n < 1000, `${what} only once the sync was over`);
		};
		// Under way: the first of what the other device wrote has landed.
		await until(() => countOf(app, 'tea'), (n) => n > 0, 60_000);
		await syncing('the sync began');
		// The dayview draws the two hours since the last sync plain, from now
		// until the sync is over: looked at again and again, since a dim
		// would come with the leader's word, after the first picture.
		await app.page.locator('.band[data-days-ago="0"] svg.svg').waitFor();
		// An instant of that stretch on today's band: an hour back, or half way
		// since midnight when the hour back is yesterday's (the page in UTC, its
		// clock two hours past the wall's, so from 22:00 to 23:00 every day).
		const now = app.clock.at();
		const at = Math.max(now - HOUR, (new Date(now).setUTCHours(0, 0, 0, 0) + now) / 2);
		const looks = [];
		const missed = [];
		let looking = true;
		const watching = (async () => {
			while (looking) {
				looks.push(await shownAt(app, at).catch((e) => (missed.push(e.message), null)));
				await new Promise((r) => setTimeout(r, 100));
			}
		})();
		try {
			assert.deepEqual(await look(app, 'tail'), { opacity: 1, inert: false, stale: false });
			await app.submit('occur coffee');
			await app.page.locator('[data-title="tail"] tr', { hasText: 'coffee' }).waitFor();
			await syncing('the typed line was listed');

			// A tap's time on the nowview: its picture of it lands, and the one on
			// screen is never dimmed meanwhile (da-ygpto).
			const old = await app.page.locator('[data-title="nowview"] svg.svg').elementHandle();
			await app.page.evaluate((at) => window.datum.cursor.set(new Date(at)), Date.now() - HOUR);
			assert.equal((await look(app, 'nowview')).opacity, 1);
			await app.page.waitForFunction((svg) => !svg.isConnected, old, { timeout: 60_000 });
			await syncing('the nowview drew the tapped time');
			assert.equal((await look(app, 'nowview')).opacity, 1);

			await app.page.evaluate(() => localStorage.removeItem('datum.syncGateApplyAfter'));
			await until(() => countOf(app, 'tea'), (n) => n === 1000, 120_000);
		} finally {
			looking = false;
			await watching;
		}
		const seen = looks.filter(Boolean);
		assert.ok(seen.length >= 10, `the stretch was looked at ${seen.length} times${missed.length ? `; the first miss: ${missed[0]}` : ''}`);
		const dimmed = seen.filter((look) => look.over.length || look.opacity !== 1);
		assert.deepEqual(dimmed, [], `the stretch since the last sync was dimmed in ${dimmed.length} of ${seen.length} looks`);
	});
});
