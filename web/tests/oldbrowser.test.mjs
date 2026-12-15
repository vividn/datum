// A browser datum.day cannot run reads one plain line, not a blank page
// (da_mwfz0vvk, src/app.html), and the app does not start behind it; a browser
// that can run it never sees the line.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { startApp, stopApp, withApp } from './support/app.mjs';

before(startApp);
after(stopApp);

test('a browser that runs datum.day draws no line; one lacking WebAssembly or module scripts reads it, and the app does not start', async () => {
	await withApp(async (app) => {
		assert.equal(await app.page.locator('#old-browser').count(), 0);
		const url = new URL('/', app.page.url()).href;
		for (const [remove, words] of [
			['delete window.WebAssembly', /can't run WebAssembly\.$/],
			['delete HTMLScriptElement.prototype.noModule', /can't run JavaScript modules\.$/]
		]) {
			// A context of its own: withApp's waits for a boot that never comes.
			const context = await app.page.context().browser().newContext();
			try {
				await context.addInitScript(remove);
				const page = await context.newPage();
				await page.goto(url, { waitUntil: 'load' });
				const line = page.locator('#old-browser');
				assert.ok(await line.isVisible(), remove);
				assert.match(await line.textContent(), /^datum\.day needs a newer browser: /);
				assert.match(await line.textContent(), words);
				// The rest of the page, its module scripts with it, went into the
				// hidden <plaintext>: nothing mounts.
				assert.equal(await page.evaluate(() => typeof window.datum), 'undefined');
				assert.equal(await page.locator('script[type="module"], body div').count(), 0);
			} finally {
				await context.close();
			}
		}
	});
});
