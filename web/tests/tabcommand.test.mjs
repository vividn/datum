// A tab's fixed command (da-339ec). vividn, 2026-11-09: «while on the setup
// screen, there should be a special pill that appears, non dismissable at the
// very begining of the input "setup", similarly for some other tabs».
//
// So on the sync tab the line runs as `sync <typed>` and the pill outlives
// Backspace and the clear; a tab with no command is the line it was. (The
// setup tab was the first; it went into the fields widget, da_zv4oi7r4.) Its
// output is the app's, open or closed as on every tab (da-qu9j8, which undid
// the 11-09 «keep the CLI output closed by default on this tab»).

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { DESKTOP } from './support/layout.mjs';
import { unfold } from './support/bar.mjs';

before(startApp);
after(stopApp);

const BAR = '.prompt-bar';

test('the sync tab: `sync` is a pill no key takes, a line runs after it, and its output stays as it was', async () => {
	await withApp(async (app) => {
		const { page } = app;
		const pill = page.locator(`${BAR} .fixed`);
		const output = page.locator(`${BAR} .section.output`);
		const box = page.locator(`${BAR} input`);

		await app.toCollect();
		await unfold(page);
		assert.equal(await pill.count(), 0, 'collect has no command');

		await page.evaluate(() => window.datum.shell.open('sync'));
		await pill.waitFor();
		assert.equal((await pill.innerText()).trim(), 'sync');
		assert.equal(await output.count(), 1, 'arriving on sync closed the output');

		await box.fill('status');
		await box.press('Enter');
		await page.waitForFunction(() => window.datum.bar.last()?.line === 'sync status');
		assert.equal(await page.evaluate(() => window.datum.bar.last().result.code), 0);
		assert.equal(await output.count(), 1, 'the run closed the output on this tab');
		// A line that says the command already (the sync widget's `sync status ` prefill) is not said twice.
		await box.fill('sync status --json');
		await box.press('Enter');
		await page.waitForFunction(() => window.datum.bar.last()?.line !== 'sync status');
		assert.equal(await page.evaluate(() => window.datum.bar.last().line), 'sync status --json', 'a line that says the command was prefixed again');

		// Backspace in an empty box, and Escape, leave it.
		await box.focus();
		await box.press('Backspace');
		await box.fill('tea');
		await box.press('Escape');
		// The peel waits for the key's dispatch to end.
		await page.waitForFunction(() => document.querySelector('.prompt-bar input').value === '');
		assert.equal((await pill.innerText()).trim(), 'sync');
		// The history's line comes back without the command, so it is not said twice.
		await box.press('ArrowUp');
		assert.equal(await box.inputValue(), 'status --json');

		// Back on collect: no pill, the output as it was, and a line as typed.
		await app.toCollect();
		assert.equal(await output.count(), 1);
		assert.equal(await pill.count(), 0);
		await box.fill('moment tea');
		await box.press('Enter');
		await page.waitForFunction(() => window.datum.bar.last()?.line === 'moment tea');
	}, DESKTOP);
});
