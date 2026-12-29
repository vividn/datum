// The page's own upgrade (da-ylkin): «↑ new» at the top bar's right (da-qob64, da-jq1g1, da_ny50xf4t)
// once `/_app/version.json` names another build, and pressed, a reload that
// reaches the deployed page past the service worker and its caches.
//
// Served from a plain server, as isolation.test.mjs is, so the test decides
// what version.json says and when the page itself answers. Each HTML response
// carries its number, so a document says which response it was. With the
// origin slower than the worker's 3 s, a reload the worker still controls is
// answered from the shell it cached: the CONTROL step proves that, so the
// upgrade's fresh document is the press's doing.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import http from 'node:http';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';
import './support/tmpdir.mjs';
import { drawn, reloadedAt, SOON, watchReload } from './support/upgrade.mjs';

const build = fileURLToPath(new URL('../build', import.meta.url));
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm', '.json': 'application/json', '.svg': 'image/svg+xml' };

/** What version.json says: the build's own while null. */
let deployed = null;
/** How long each HTML response waits, in ms. */
let slow = 0;
/** HTML responses so far, and version.json requests so far. */
let pages = 0;
let checks = 0;

let server;
let url;
const profile = fs.mkdtempSync(path.join(os.tmpdir(), 'datum-upgrade-'));

before(async () => {
	server = http.createServer(async (req, res) => {
		const where = decodeURIComponent(new URL(req.url, 'http://x').pathname);
		// Isolated from the first byte, so the page never reloads for it.
		const headers = { 'Cross-Origin-Opener-Policy': 'same-origin', 'Cross-Origin-Embedder-Policy': 'require-corp', 'cache-control': 'no-cache' };
		if (where === '/_app/version.json') {
			checks++;
			if (deployed !== null) {
				res.writeHead(200, { ...headers, 'content-type': 'application/json' });
				return res.end(JSON.stringify({ version: deployed }));
			}
		}
		let file = path.join(build, where);
		if (!file.startsWith(build)) return res.writeHead(403).end();
		if (!fs.existsSync(file) || fs.statSync(file).isDirectory()) file = path.join(build, 'index.html');
		if (file.endsWith('.html')) {
			const n = ++pages;
			if (slow) await new Promise((resolve) => setTimeout(resolve, slow));
			res.writeHead(200, { ...headers, 'content-type': 'text/html' });
			return res.end(fs.readFileSync(file, 'utf8').replace('<head>', `<head><meta name="served" content="${n}">`));
		}
		res.writeHead(200, { ...headers, 'content-type': TYPES[path.extname(file)] ?? 'application/octet-stream' });
		fs.createReadStream(file).pipe(res);
	});
	await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
	url = `http://127.0.0.1:${server.address().port}/`;
});
after(() => {
	fs.rmSync(profile, { recursive: true, force: true });
	return new Promise((resolve) => server.close(resolve));
});

const served = (page) => page.evaluate(() => Number(document.querySelector('meta[name=served]')?.content));
const mounted = (page) => page.waitForFunction(() => typeof window.datum?.run === 'function');

/** A version check as the tab takes focus, waited for until the server has answered it. */
async function check(page) {
	const before = checks;
	await page.evaluate(() => dispatchEvent(new Event('focus')));
	for (const t = Date.now(); checks === before; ) {
		assert.ok(Date.now() - t < 10_000, 'no version check reached the server');
		await new Promise((resolve) => setTimeout(resolve, 20));
	}
	// Its answer is read, and drawn, a frame or two later.
	await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))));
}

test('«↑ new» shows for a newer build, and reloads onto the deployed page past the worker', async () => {
	const context = await chromium.launchPersistentContext(profile, {});
	try {
		await watchReload(context);
		const page = context.pages()[0] ?? (await context.newPage());
		await page.goto(url, { waitUntil: 'load' });
		await mounted(page);
		await page.waitForFunction(() => !!navigator.serviceWorker.controller);
		const bar = page.locator('header.top-bar');
		const upgrade = bar.getByRole('button', { name: 'New version: reload to update', exact: true });

		// The (?) is filled with the accent.
		const [fill, accent] = await page.evaluate(() => {
			const probe = document.body.appendChild(document.createElement('i'));
			probe.style.background = 'var(--accent)';
			const colors = [getComputedStyle(document.querySelector('.top-bar button.help')).backgroundColor, getComputedStyle(probe).backgroundColor];
			probe.remove();
			return colors;
		});
		assert.equal(fill, accent);

		// The same build deployed: no button.
		await check(page);
		assert.equal(await upgrade.count(), 0, 'shown with this build deployed');

		// CONTROL: a reload under the worker, with the origin slow, is the cached shell.
		slow = 4000;
		await page.reload({ waitUntil: 'load' });
		await mounted(page);
		assert.notEqual(await served(page), pages, 'the worker let a slow reload reach the origin');

		// A newer build deployed: the button, first of the bar's status, right of the (?).
		deployed = 'newer';
		await check(page);
		await upgrade.waitFor();
		assert.equal((await upgrade.textContent()).trim(), '↑ new', 'the button does not read «↑ new»');
		assert.ok(await upgrade.evaluate((b) => b.parentElement.firstElementChild === b), 'the button is not the status\'s first item');
		const [up, help] = await Promise.all([upgrade, bar.locator('button.help')].map((l) => l.boundingBox()));
		assert.ok(help.x + help.width <= up.x, `help ${help.x}, upgrade ${up.x}`);

		// On a 320 px phone the bar still fits: nothing past the screen's edge, and the brand whole beside the button.
		const { width, height } = page.viewportSize();
		await page.setViewportSize({ width: 320, height: 640 });
		await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))));
		const fit = await bar.evaluate((nav) => ({
			over: nav.scrollWidth - nav.clientWidth,
			right: Math.max(...[...nav.querySelectorAll('.brand, .help, .upgrade')].map((c) => c.getBoundingClientRect().right)),
			brand: nav.querySelector('.brand').getBoundingClientRect().right,
			upgrade: nav.querySelector('.upgrade').getBoundingClientRect().left
		}));
		assert.ok(fit.over <= 0 && fit.right <= 320, `the bar overflows a 320 px screen: ${JSON.stringify(fit)}`);
		assert.ok(fit.brand <= fit.upgrade, `the brand runs under the button at 320 px: ${JSON.stringify(fit)}`);
		await page.setViewportSize({ width, height });

		// A press that fails, here at finding the worker, leaves the button to press again.
		await page.evaluate(() => (navigator.serviceWorker.getRegistration = () => Promise.reject(new Error('refused'))));
		await upgrade.click();
		await bar.locator('button.upgrade:not([disabled])').waitFor();
		await page.evaluate(() => delete navigator.serviceWorker.getRegistration);
		assert.ok(await page.evaluate(async () => !!(await navigator.serviceWorker.getRegistration())), 'a failed press unregistered the worker');

		// Pressed while a write is out to the CLI: held here by the files' lock,
		// which every command takes. Nothing moves until it answers.
		await page.evaluate(
			() => new Promise((granted) => navigator.locks.request('datum-cli-files', () => (granted(), new Promise((release) => (window.release = release)))))
		);
		// A first visit opens on Home, which draws no input bar (da_ny50xf4t): to Collect, which does.
		await page.locator('.root-bar [role="tab"][data-layout="collect"]').click();
		const input = page.locator('.prompt-bar input:not([data-starting])');
		await input.waitFor();
		await input.fill('moment upgradeprobe');
		await input.press('Enter');
		// A line typed and not sent comes back after the upgrade, once (da-3ok3j).
		const unsent = 'note kept_line half typed';
		await page.locator('.prompt-bar input').fill(unsent);
		const asked = pages;
		const still = await drawn(upgrade);
		assert.deepEqual([still.words, still.circle], [true, false]);
		await upgrade.click();
		// A spinning circle in the words' place, the same size; its name says what it waits for.
		const waits = bar.getByRole('button', { name: 'New version: reloads once the command under way has answered' });
		await waits.waitFor();
		const waiting = await drawn(waits);
		assert.deepEqual([waiting.words, waiting.circle, waiting.spins], [false, true, true]);
		assert.equal(waiting.title, waiting.label);
		assert.deepEqual(waiting.box, still.box, 'the button moved or changed size as it waits');
		assert.ok(await bar.locator('button.help').isVisible(), '«? help» gave way');
		await page.emulateMedia({ reducedMotion: 'reduce' });
		const reduced = await drawn(waits);
		assert.deepEqual([reduced.circle, reduced.spins], [true, false], 'the circle spins under reduced motion');
		await page.emulateMedia({ reducedMotion: null });
		// A window for what must NOT happen, not a wait for rest: long enough for an
		// unguarded press to have unregistered and asked the origin for the page,
		// which it holds for `slow`. That path (#lib/upgrade.ts, idle() to
		// location.reload()) takes about 120 ms at most, six runs at once (da-slfj7).
		await page.waitForTimeout(1500);
		assert.equal(pages, asked, 'the page reloaded under an unanswered write');
		assert.ok(await page.evaluate(async () => !!(await navigator.serviceWorker.getRegistration())), 'the worker went before the write answered');

		// Answered: then the page the origin answers, however slow, holding the entry.
		const [released] = await Promise.all([page.evaluate(() => (window.release(), Date.now())), page.waitForEvent('load')]);
		await mounted(page);
		const waited = (await reloadedAt(page)) - released;
		assert.ok(waited < SOON, `${waited} ms from the command's end to the reload`);
		assert.ok((await served(page)) > asked, `served ${await served(page)}, the origin's last before the press ${asked}`);
		const { stdout } = await page.evaluate(() => window.datum.runQuiet(['tail', 'upgradeprobe']));
		assert.match(stdout, /upgradeprobe/, 'the write was lost to the upgrade');
		assert.equal(await input.inputValue(), unsent, 'the upgrade lost the line not yet sent');
		await page.reload({ waitUntil: 'load' });
		await mounted(page);
		assert.equal(await input.inputValue(), '', 'a plain reload after the upgrade brought the line back');
	} finally {
		slow = 0;
		deployed = null;
		await context.close();
	}
});
