// Cross-origin isolation is the host's alone (da-dkq6c). The service worker
// adds no COOP/COEP: nothing in the app needs `crossOriginIsolated`, and a
// desktop password manager's passkey prompt may not reach a page under COEP.
// So a host sending no headers (a bare bucket) serves a page that is never
// isolated and never reloaded, and a host that sends them (datum.day's
// Cloudflare rule) stays isolated through the worker, which is what lets the
// rule switch isolation on and off.
//
// The dev and preview servers add COOP/COEP to every response
// (vite.config.ts), so this serves the build from a plain
// `http.createServer` that sends exactly the headers a test asks for.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import http from 'node:http';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';
import './support/tmpdir.mjs';

const build = fileURLToPath(new URL('../build', import.meta.url));
const TYPES = {
	'.html': 'text/html',
	'.js': 'text/javascript',
	'.mjs': 'text/javascript',
	'.css': 'text/css',
	'.wasm': 'application/wasm',
	'.svg': 'image/svg+xml',
	'.json': 'application/json',
	'.webmanifest': 'application/manifest+json',
	'.png': 'image/png',
	'.ico': 'image/x-icon',
	'.txt': 'text/plain'
};

let server;
let url;
/** Every visit's browser profile is made in here, removed after the file (da-yqc4v). */
const profiles = fs.mkdtempSync(path.join(os.tmpdir(), 'datum-coi-'));
/** The isolation headers the server sends, as the Cloudflare rule does; none by default. */
let sent = {};

before(async () => {
	server = http.createServer(async (req, res) => {
		let file = path.join(build, decodeURIComponent(new URL(req.url, 'http://x').pathname));
		if (!file.startsWith(build)) {
			res.writeHead(403);
			res.end();
			return;
		}
		// The bucket serves index.html for unknown paths; so does this.
		if (!fs.existsSync(file) || fs.statSync(file).isDirectory()) file = path.join(build, 'index.html');
		res.writeHead(200, { 'content-type': TYPES[path.extname(file)] ?? 'application/octet-stream', ...sent });
		fs.createReadStream(file).pipe(res);
	});
	await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
	url = `http://127.0.0.1:${server.address().port}/`;
});
after(() => {
	fs.rmSync(profiles, { recursive: true, force: true });
	return new Promise((resolve) => server.close(resolve));
});

async function visit(options, where = '') {
	const dir = fs.mkdtempSync(path.join(profiles, 'visit-'));
	const context = await chromium.launchPersistentContext(dir, options);
	const page = context.pages()[0] ?? (await context.newPage());
	let loads = 0;
	page.on('load', () => loads++);
	await page.goto(url + where, { waitUntil: 'load' });
	return { context, page, loads: () => loads };
}

/** The layout has mounted: `window.datum` is installed by its onMount (+layout.svelte). */
async function mounted(page) {
	await page.waitForLoadState('load');
	await page.waitForFunction(() => typeof window.datum?.run === 'function');
}

/** A page a worker controls, reached by a navigation the worker answered. */
async function controlled(page) {
	await page.waitForFunction(() => !!navigator.serviceWorker.controller);
	await page.goto(url, { waitUntil: 'load' });
	await mounted(page);
}

describe('cross-origin isolation is the host\'s, never the service worker\'s', () => {
	test('a host sending no headers: never isolated, never reloaded', async () => {
		const { context, page, loads } = await visit({});
		// try/finally, because a browser left open on a failed assertion keeps
		// the process alive and turns a red test into a hung job.
		try {
			await mounted(page);
			await page.waitForFunction(() => !!navigator.serviceWorker.controller);
			assert.equal(loads(), 1, 'the worker taking control reloads nothing');
			assert.equal(await page.evaluate(() => crossOriginIsolated), false);
			await controlled(page);
			assert.equal(await page.evaluate(() => crossOriginIsolated), false, 'the worker added the isolation headers');
		} finally {
			await context.close();
		}
	});

	test('a host sending COOP/COEP: isolated from the first load, and through the worker', async () => {
		sent = { 'Cross-Origin-Opener-Policy': 'same-origin', 'Cross-Origin-Embedder-Policy': 'require-corp' };
		const { context, page, loads } = await visit({});
		try {
			await mounted(page);
			assert.equal(await page.evaluate(() => crossOriginIsolated), true);
			await controlled(page);
			assert.equal(await page.evaluate(() => crossOriginIsolated), true, "the worker dropped the host's headers");
			assert.equal(loads(), 2, 'one load, one navigation, no reload');

			// The rule switched off: the next navigation is not isolated, though
			// the worker cached the shell while the headers were on.
			sent = {};
			await page.goto(url, { waitUntil: 'load' });
			assert.equal(await page.evaluate(() => crossOriginIsolated), false, 'the switch did not reach the page');
		} finally {
			sent = {};
			await context.close();
		}
	});

	// da-amhrv. A join or approve link: the route reads the `#` and drops it
	// from the URL, so a reload has only the link the tab holds (syncView's
	// heldInTab), which shows the card until it is dismissed.
	const T = 'MFRGGZDFMZTWQ2LKNNWG23TPOBYXE43UOV3HO6DZPJQWEY3EMVTGO2DJNJVWY3LONZXXA4LSON2HK5TXPB4XU';
	for (const [where, card] of [
		[`sync/join#${T}`, '.card.join'],
		['sync/approve#eyJ9', '.card.approve']
	])
		test(`/${where.split('#')[0]}#… shows its card across a reload, until dismissed`, async () => {
			const { context, page } = await visit({}, where);
			try {
				await page.locator(card).waitFor();
				await page.waitForFunction(() => !location.hash);
				await page.reload({ waitUntil: 'load' });
				await mounted(page);
				await page.locator(card).waitFor();

				await page.locator(`${card} button.close`).click();
				await page.reload({ waitUntil: 'load' });
				await mounted(page);
				assert.deepEqual(
					await page.evaluate(() => Object.keys(sessionStorage).filter((k) => k.startsWith('datum-sync-'))),
					[],
					'the dismissed link is still held in the tab'
				);
				assert.equal(await page.locator(card).count(), 0, 'a dismissed card came back on a reload');
			} finally {
				await context.close();
			}
		});
});
