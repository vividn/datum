// «Add agent» in the Sync widget (da-bdyor): the code it makes restores a
// native copy of the agent from nothing, at the level chosen, and the
// agent's device row is marked as one.

import test, { after, before } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp } from './support/app.mjs';
import { nativeCopy, relayed, startRelay, withWallClock } from './support/sync.mjs';
import { DESKTOP, WIDGET } from './support/syncactions.mjs';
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

test('«Add agent» makes a code a fresh native copy restores from, and marks the agent’s row', async () => {
	await withWallClock(
		async (app) => {
			// One native copy a code: the writer's, and the reader's.
			const writer = await nativeCopy(relay);
			const reader = await nativeCopy(relay);
			try {
				await app.run(['occur', 'coffee']);
				await app.goto('/sync');
				const widget = app.page.locator(WIDGET);
				// Shared once, the database is in a chain, which an agent's code needs.
				await widget.locator('.ways[data-db="datum"]').getByRole('button', { name: 'Share write access' }).click();
				await widget.locator('.offer .qr svg').waitFor();
				const card = widget.locator('.card.agent');
				const make = (name) => card.getByRole('button', { name, exact: true });
				/** «Add agent» unfolded, named, at `level`, its code made by `button`: the code. */
				async function code(name, level, button) {
					await widget.getByRole('button', { name: 'Add agent ▾' }).click();
					await card.getByLabel('Name').fill(name);
					await card.getByLabel('It gets').selectOption(level);
					await make(button).click();
					return (await widget.locator('.agentcode .ticket').textContent()).trim();
				}

				// Two buttons make the code, no checkbox (da-de9rp, vividn, 2026-11-30).
				await widget.getByRole('button', { name: 'Add agent ▾' }).click();
				assert.equal(await card.getByRole('checkbox').count(), 0);
				// The chain has no admin, so a full agent cannot write (ístina's F19): the CLI refuses that member.
				assert.equal(await card.getByLabel('It gets').inputValue(), 'full');
				assert.equal(await make('Make a code that reads').isEnabled(), true);
				assert.equal(await make('Make a code that reads and writes').isDisabled(), true);
				assert.equal(await card.getByText('To write too, it needs an admin first (Add admin, in Sync).').count(), 1);
				// At nothing, one button, and it writes.
				await card.getByLabel('It gets').selectOption('write');
				assert.deepEqual(await card.locator('button[type="submit"]').allTextContents(), ['Make a code that writes']);
				await card.getByLabel('It gets').selectOption('light');
				assert.equal(await card.getByText('it needs an admin first').count(), 0);
				// A code lapses in 30 days unless chosen otherwise, its date said on the card (da-4cw3v).
				assert.equal(await card.getByLabel('It expires').inputValue(), '30d');
				await card.getByRole('button', { name: 'Cancel' }).click();

				const writes = await code('claude', 'light', 'Make a code that reads and writes');
				assert.match(writes, /^datum-agent:[A-Z2-7]+$/);
				const on = await app.page.evaluate(() => new Date(Date.now() + 30 * 864e5).toLocaleDateString([], { dateStyle: 'medium' }));
				assert.ok((await widget.locator('.agentcode').textContent()).includes(on), on);
				await widget.locator('.agentcode').getByRole('button', { name: 'Done' }).click();
				const reads = await code('scout', 'light', 'Make a code that reads');

				for (const [native, code] of [
					[writer, writes],
					[reader, reads]
				]) {
					const restored = await native.run(['sync', 'restore', code]);
					assert.equal(restored.code, 0, restored.stderr);
					assert.match(restored.stdout, /lost with this sandbox$/);
					assert.equal(await native.count('coffee'), 1);
				}
				// The writer writes; the reader writes nothing.
				const tea = await writer.run(['occur', 'tea']);
				assert.equal(tea.code, 0, tea.stderr);
				assert.notEqual((await reader.run(['occur', 'tea'])).code, 0);

				const row = widget.locator('.grid tbody tr', { hasText: 'claude' });
				await until(() => row.locator('.kind').allInnerTexts(), (k) => k.includes('agent'));
			} finally {
				await writer.close();
				await reader.close();
			}
		},
		{ prepare: relayed(relay), viewport: DESKTOP }
	);
});
