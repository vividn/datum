// «Add agent» in the Sync widget (da-bdyor): the code it makes restores a
// native copy of the agent from nothing, at the level chosen, and the
// agent's device row is marked as one.

import test, { after, before } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp } from './support/app.mjs';
import { nativeCopy, relayed, startRelay, withWallClock } from './support/sync.mjs';
import { DESKTOP, WIDGET, drawn } from './support/syncactions.mjs';
import { until } from './support/until.mjs';
import { SHAPES } from './support/iphone.mjs';

let relay;
before(async () => {
	await startApp();
	relay = await startRelay();
});
after(async () => {
	await relay?.stop();
	await stopApp();
});

for (const { name, options, skip } of SHAPES)
test(`${name}: «Add agent» makes a code a fresh native copy restores from, and marks the agent’s row`, { skip }, async () => {
	await withWallClock(
		async (app) => {
			// One native copy a code: the writer's, and the reader's.
			const writer = await nativeCopy(relay);
			const reader = await nativeCopy(relay);
			try {
				await app.run(['occur', 'coffee']);
				await app.run(['occur', 'water']);
				await app.goto('/sync');
				const widget = app.page.locator(WIDGET);
				// Shared once, the database is in a chain, which an agent's code needs.
				await widget.locator('.ways[data-db="datum"]').getByRole('button', { name: 'Share write access' }).click();
				await drawn(widget);
				const card = widget.locator('.card.agent');
				const make = (name) => card.getByRole('button', { name, exact: true });
				/** «Add agent» unfolded, named, at `level`, of `fields` alone where any, its code made by `button`: the code. */
				async function code(name, level, button, fields = []) {
					await widget.getByRole('button', { name: 'Add agent ▾' }).click();
					await card.getByLabel('Name').fill(name);
					await card.getByLabel('read access:').selectOption(level);
					if (fields.length) {
						await card.getByRole('button', { name: 'all fields' }).click();
						for (const f of fields) await card.getByLabel('fields', { exact: true }).getByLabel(f, { exact: true }).check();
						assert.equal((await card.locator('button.filter').textContent()).trim(), fields.join(', '));
					}
					await make(button).click();
					return (await widget.locator('.agentcode .ticket').textContent()).trim();
				}

				// Two buttons make the code, no checkbox (da-de9rp, vividn, 2026-11-30); what it changes is a line of
				// its own, its own entries unless any is chosen, the words saying what that allows (da-10145).
				await widget.getByRole('button', { name: 'Add agent ▾' }).click();
				assert.equal(await card.getByRole('checkbox').count(), 0);
				const changes = card.getByLabel('write access:');
				assert.equal(await changes.inputValue(), 'own');
				assert.deepEqual(await changes.locator('option').allTextContents(), ['its own entries', 'any entry, yours too']);
				// In a chain with no admin a full agent writes too: as a writer, its own entries alone (da-10145).
				const access = card.getByLabel('read access:');
				assert.deepEqual(await access.locator('option').allTextContents(), ['all time', 'recent', 'write only']);
				assert.equal(await access.inputValue(), 'full');
				assert.equal(await make('make read-only code').isEnabled(), true);
				assert.equal(await make('make read/write code').isEnabled(), true);
				assert.equal(await card.getByText('it needs an admin first').count(), 0);
				// At write only, one button, and it writes.
				await access.selectOption('write');
				assert.deepEqual(await card.locator('button[type="submit"]').allTextContents(), ['make write-only code']);
				// Recent, how far back right after it (da-9ov2k, vividn, 2026-12-01).
				assert.equal(await card.getByLabel('how recent').count(), 0);
				await access.selectOption('light');
				assert.deepEqual(await card.getByLabel('how recent').locator('option').allTextContents(), ['1 day', '1 week', '30 days', '60 days', '90 days', 'custom…']);
				// The filter lists this database's fields, each chosen on its own.
				await card.getByRole('button', { name: 'all fields' }).click();
				const listed = card.getByLabel('fields', { exact: true });
				await until(() => listed.locator('label').allTextContents(), (l) => l.map((t) => t.trim()).includes('coffee'));
				await listed.getByLabel('coffee', { exact: true }).check();
				await listed.getByLabel('water', { exact: true }).check();
				assert.equal((await card.locator('button.filter').textContent()).trim(), 'coffee, water');
				// A code lapses in 90 days unless chosen otherwise (da-4cw3v, da-ozti7), its date said on the card.
				assert.equal(await card.getByLabel('expiry:').inputValue(), '90d');
				await card.getByRole('button', { name: 'Cancel' }).click();

				const writes = await code('claude', 'light', 'make read/write code');
				assert.match(writes, /^datum-agent:[A-Z2-7]+$/);
				assert.equal(
					(await widget.locator('.agentcode .can').textContent()).trim(),
					'A writer: it reads the last 1 day of every field and field setups and writes entries. It changes and deletes only the entries it made.'
				);
				const on = await app.page.evaluate(() => new Date(Date.now() + 90 * 864e5).toLocaleDateString([], { dateStyle: 'medium' }));
				assert.ok((await widget.locator('.agentcode').textContent()).includes(on), on);
				await widget.locator('.agentcode').getByRole('button', { name: 'Done' }).click();
				// A reader of coffee alone (da-9ov2k).
				const reads = await code('scout', 'light', 'make read-only code', ['coffee']);
				assert.equal((await widget.locator('.agentcode .can').textContent()).trim(), 'A reader: it reads the last 1 day of coffee and field setups and writes nothing.');
				await widget.locator('.agentcode').getByRole('button', { name: 'Done' }).click();
				// «any entry» grants it the person's entries too, and its code says so.
				await widget.getByRole('button', { name: 'Add agent ▾' }).click();
				await card.getByLabel('Name').fill('mover');
				await card.getByLabel('read access:').selectOption('write');
				await card.getByLabel('write access:').selectOption('any');
				await make('make write-only code').click();
				assert.equal(
					(await widget.locator('.agentcode .can').textContent()).trim(),
					'A writer: it reads nothing and writes entries in any field. It may change and delete any entry it writes, yours too.'
				);

				for (const [native, code] of [
					[writer, writes],
					[reader, reads]
				]) {
					const restored = await native.run(['sync', 'restore', code]);
					assert.equal(restored.code, 0, restored.stderr);
					assert.match(restored.stdout, /lost with this sandbox$/);
					assert.equal(await native.count('coffee'), 1);
				}
				// The reader's code reads coffee alone; the writer's every field.
				assert.equal(await writer.count('water'), 1);
				assert.equal(await reader.count('water'), 0);
				// The writer writes; the reader writes nothing.
				const tea = await writer.run(['occur', 'tea']);
				assert.equal(tea.code, 0, tea.stderr);
				assert.notEqual((await reader.run(['occur', 'tea'])).code, 0);
				// The writer changes only its own entries: the person's coffee is refused it (da-10145).
				const theirs = await writer.run(['delete', 'coffee']);
				assert.match(theirs.stderr, /it changes only the entries it created/);

				const row = widget.locator('.grid tbody tr', { hasText: 'claude' });
				await until(() => row.locator('.kind').allInnerTexts(), (k) => k.includes('agent') && k.includes('own entries'));
			} finally {
				await writer.close();
				await reader.close();
			}
		},
		{ prepare: relayed(relay), ...(options.device ? options : { viewport: DESKTOP }) }
	);
});
