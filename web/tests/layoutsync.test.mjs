// «Synchronize changes to this layout» (da_lir27l76), vividn, 2026-12-14: «one of the layout options can be
// "synchronize changes to this layout" (only show if syncing is set up), this setting alone determines if changes
// are synchronized (whether or not the layout is saved in the db directly or in a local db)». Without sync the
// toolbar's ⋯ has no such switch (layout-mode.test.mjs lists it whole). Here a page in a chain with a native copy:
// on, a save lands in the data database and the other copy holds it; off, it lands in `_internal`, and the
// other copy keeps the tree it had.

import test, { after, before } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp } from './support/app.mjs';
import { DESKTOP, enterLayoutMode, leaveLayoutMode, modifyBar } from './support/layout.mjs';
import { nativeCopy, pairWith, relayed, startRelay, withWallClock } from './support/sync.mjs';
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

const SWITCH = 'Synchronize changes to this layout';

/** The open tab's layout, and its root as `run` reads it from the database `--db` names (none: the data one). */
const rootIn = async (run, name, db = []) => {
	const { rows } = JSON.parse((await run([...db, 'tail', 'layout', '--json', '-n', '100'])).stdout);
	return JSON.stringify(rows.find((r) => r.slug === `layout:${name}`)?.data?.root ?? null);
};

test('on, a save lands in the database and reaches the other copy; off, it stays on this device', async () => {
	const native = await nativeCopy(relay);
	try {
		await withWallClock(
			async (app) => {
				const { page } = app;
				const run = (argv) => app.run(argv);
				assert.equal((await pairWith(app, native)).verified, true);
				native.spawn(['sync', 'run']);
				const name = await page.evaluate(() => window.datum.layout.current().root.tabs[window.datum.layout.current().root.active].layout);
				const flip = async (to) => {
					await enterLayoutMode(page);
					await modifyBar(page).getByRole('button', { name: 'layout settings' }).click();
					const item = page.getByRole('menuitemcheckbox', { name: SWITCH });
					assert.equal(await item.getAttribute('aria-checked'), String(!to));
					await item.click();
					await until(() => page.evaluate((n) => window.datum.layouts.synced(n), name), (on) => on === to);
					await page.keyboard.press('Escape');
				};

				const versions = () => page.evaluate((n) => window.datum.layouts.versions(n), name);
				// Saved here first: turning sync on carries those saves across, each a version ← still reaches.
				await enterLayoutMode(page);
				await page.getByRole('button', { name: 'close the tail pane' }).click();
				await leaveLayoutMode(page, 'save');
				const kept = await rootIn(run, name, ['--db', '_internal']);
				const trail = (await versions()).length;
				assert.ok(trail >= 1);
				await flip(true);
				assert.equal(await rootIn(run, name), kept);
				assert.equal(await rootIn(run, name, ['--db', '_internal']), 'null');
				assert.ok((await versions()).length >= trail, 'turning sync on lost the local saves');

				// On, then a change saved: the data database holds it, `_internal` nothing, and so does the other copy.
				await enterLayoutMode(page);
				await modifyBar(page).getByRole('button', { name: 'Factory default' }).click();
				await leaveLayoutMode(page, 'save');
				const shared = await rootIn(run, name);
				assert.notEqual(shared, kept);
				assert.equal(await rootIn(run, name, ['--db', '_internal']), 'null');
				await until(
					async () => (await app.run(['sync']), rootIn(native.run, name)),
					(r) => r === shared
				);

				// A copy under a new name, as a rename makes, keeps the switch.
				const copied = await page.evaluate(async (n) => {
					await window.datum.layouts.saveAs(await window.datum.layouts.loadLayout(n), `${n} copy`);
					return window.datum.layouts.synced(`${n} copy`);
				}, name);
				assert.equal(copied, true);

				// Off, then a change saved: `_internal` holds it, and the other copy keeps the synced tree.
				await flip(false);
				await enterLayoutMode(page);
				await page.getByRole('button', { name: 'close the tail pane' }).click();
				await leaveLayoutMode(page, 'save');
				const local = await rootIn(run, name, ['--db', '_internal']);
				assert.notEqual(local, shared);
				assert.equal(await rootIn(run, name), shared);
				await app.run(['sync']);
				assert.equal(await rootIn(native.run, name), shared);

				// A layout a kit installed: the database holds it already, so no switch, and a save of it is this
				// device's own, the kit's row as it was.
				const kitRow = await page.evaluate(async (n) => {
					const tree = window.datum.shell.shippedTree(n);
					await window.datum.layouts.installKitLayout({ ...tree, name: 'kitted' }, 'mykit');
					await window.datum.layouts.refreshKits();
					await window.datum.shell.open('kitted');
					return JSON.stringify(window.datum.layouts.kitLayout('kitted').root);
				}, name);
				await enterLayoutMode(page);
				await modifyBar(page).getByRole('button', { name: 'layout settings' }).click();
				await page.getByRole('menuitem', { name: 'Save layout as' }).waitFor();
				assert.equal(await page.getByRole('menuitemcheckbox', { name: SWITCH }).count(), 0);
				await page.keyboard.press('Escape');
				await page.getByRole('button', { name: 'close the tail pane' }).click();
				await leaveLayoutMode(page, 'save');
				assert.equal(await rootIn(run, 'kitted'), kitRow, 'a save changed the kit’s row');
				assert.notEqual(await rootIn(run, 'kitted', ['--db', '_internal']), 'null');
				assert.equal(await page.evaluate(() => window.datum.layouts.synced('kitted')), false);
				const refused = await page.evaluate(() => window.datum.shell.syncLayout('kitted', true).then(() => '', (e) => e.message));
				assert.match(refused, /kit/);
				assert.equal(await rootIn(run, 'kitted'), kitRow);
			},
			{ prepare: relayed(relay), ...DESKTOP }
		);
	} finally {
		await native.close();
	}
});
