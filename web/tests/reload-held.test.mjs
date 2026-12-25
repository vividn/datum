// A reload whose files the page before it has not let go of yet (da-lkhwp).
//
// vividn, 2026-12-02, an iPhone's Safari: «the data doesn't seem to persist
// across refreshes? Though I can still see the entries in the output
// section». A page that goes gives up the files' Web Lock with its document,
// and its worker's sync access handles only once that worker is gone; on
// iOS the new page can come between the two. WebKit then refuses a handle
// with InvalidStateError, where Chromium and Firefox say
// NoModificationAllowedError, and only the second was read as «held, wait
// your turn»: the reloaded tab fell to a database in memory at once, and the
// next reload discarded what was typed in it.
//
// Desktop WebKit tears a worker down too promptly to show it by reloading,
// so the page gone is played by a handle taken outside the lock, from
// another page of the origin, and let go of a moment into the reload.
//
// CI launches chromium only, whose busy error was always read as busy; the
// webkit leg runs where webkit is, and is skipped elsewhere with the reason.

import test, { after, before } from 'node:test';
import assert from 'node:assert/strict';
import { chromium, devices, webkit } from 'playwright';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { holdFile } from './support/holdfile.mjs';
import { settingsDoor } from './support/layout.mjs';

async function launchable(engine) {
	try {
		const browser = await engine.launch();
		await browser.close();
		return true;
	} catch {
		return false;
	}
}

before(startApp);
after(stopApp);

/** The beta note's sentence about the data, which Settings says since da_ny50xf4t (`app.bannerText` still reads the gear). */
async function bannerText(page) {
	const note = page.locator('section.pane[data-title="settings"] .about p:not(.stamp)');
	if ((await note.count()) === 0) await settingsDoor(page);
	return note.innerText();
}

/** How long the page gone keeps the file into the reload: well inside the worker's 5 s for a turn. */
const HELD_MS = 1500;

for (const engine of [webkit, chromium]) {
	test(`${engine.name()}: a reload waits for a file still held, opens it, and keeps the entries`, async (t) => {
		if (!(await launchable(engine))) return t.skip(`${engine.name()} cannot be launched here`);
		await withApp(
			async (app) => {
				assert.equal((await app.run(['occur', 'coffee', '-y', '-t', '0700'])).code, 0);

				const free = await holdFile(app);
				const reloading = app.reload();
				await new Promise((resolve) => setTimeout(resolve, HELD_MS));
				await free();
				await reloading;

				// On the file, and saying so: no line over the bar, the note not «memory».
				assert.equal((await app.run(['count', 'coffee'])).stdout.trim(), '1');
				assert.doesNotMatch(await bannerText(app.page), /\bmemory\b/);
				assert.equal(await app.page.locator('.prompt-bar .unsaved').count(), 0);

				// And what is typed now outlives the next reload.
				await app.page.keyboard.press('Escape');
				assert.equal((await app.run(['occur', 'coffee', '-y', '-t', '0800'])).code, 0);
				await app.reload();
				assert.equal((await app.run(['count', 'coffee'])).stdout.trim(), '2');
			},
			{ engine, device: devices['iPhone SE'] }
		);
	});
}
