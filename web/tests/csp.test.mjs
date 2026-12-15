// datum.day's Content-Security-Policy (da-j9iix, vite.config.ts).
//
// The preview every test runs against enforces the header the Cloudflare rule
// sends, and `stopApp` fails a file whose pages broke it: that is the proof the
// app works under it. This file proves the instrument: the policy is served,
// the shell carries its bootstrap's hash, and a refusal both happens and
// reaches the collector, so a suite with none reported means none happened.

import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { CSP, cspText } from '../scripts/csp.mjs';
import { startApp, stopApp, withApp } from './support/app.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

const refused = () => (globalThis.__DATUM_CSP_VIOLATIONS__ ??= []);
const directive = (r) => String(r['violated-directive'] ?? r['effective-directive']);
/** Wait for a refusal of `name` to reach the collector, and take those alone out of it: any other stays for `stopApp`. */
async function takeRefusal(name) {
	await until(() => refused().filter((r) => directive(r).startsWith(name)).length, (n) => n > 0);
	// In place: the preview's collector holds this very array.
	const all = refused();
	const taken = all.filter((r) => directive(r).startsWith(name));
	all.splice(0, all.length, ...all.filter((r) => !taken.includes(r)));
	return taken;
}

test('the shell is served under the policy, and its meta names the hash of each inline script', async () => {
	// No held clock: its wrapper starts every worker from a `blob:` the preview
	// opens for it alone, so here the app's own workers run under the header's
	// `worker-src 'self'`, and `stopApp` names any refusal.
	await withApp(
		async (app) => {
			const policy = (await app.page.request.get(app.page.url())).headers()['content-security-policy'];
			for (const directive of ["default-src 'self'", "frame-ancestors 'self'", "object-src 'none'", "base-uri 'none'"]) assert.ok(policy.includes(directive), `${directive} in ${policy}`);
			assert.equal((await app.page.evaluate(() => window.datum.run(['moment', 'coffee']))).code, 0);
		},
		{ clock: null }
	);
	const html = readFileSync(fileURLToPath(new URL('../build/index.html', import.meta.url)), 'utf8');
	const scripts = [...html.matchAll(/<script>([\s\S]*?)<\/script>/g)].map((m) => m[1]);
	// kit's bootstrap, and app.html's old-browser line (da_mwfz0vvk) and boot retry (da-13r7d).
	assert.equal(scripts.length, 3);
	const meta = html.match(/<meta http-equiv="content-security-policy" content="([^"]*)"/)?.[1];
	assert.ok(meta, 'a CSP meta tag in the shell');
	for (const script of scripts) assert.ok(meta.includes(`'sha256-${createHash('sha256').update(script).digest('base64')}'`), meta);
	assert.ok(!meta.includes('unsafe-inline'), meta);
});

test('the shell is the one page that may run a script: any other .html in the build is named here, and holds none', () => {
	// A document obeys the header alone unless it carries the shell's meta, and
	// the header's `script-src` has 'unsafe-inline', so a script in any other
	// page would run. A page added to the build fails here until it is read.
	const build = fileURLToPath(new URL('../build/', import.meta.url));
	const pages = readdirSync(build, { recursive: true }).filter((f) => f.endsWith('.html')).sort();
	assert.deepEqual(pages, ['index.html', 'kits/index.html']);
	for (const page of pages.filter((p) => p !== 'index.html')) assert.ok(!/<script/i.test(readFileSync(build + page, 'utf8')), `a script in ${page}`);
});

test('DEPLOY.md hands the Cloudflare rule the policy the preview enforces', () => {
	const deploy = readFileSync(fileURLToPath(new URL('../DEPLOY.md', import.meta.url)), 'utf8');
	assert.ok(deploy.includes(`\`Content-Security-Policy\` = \`${cspText(CSP)}\``), cspText(CSP));
});

test('an inline script injected into the page does not run, and a connection the policy closes is refused and reported', async () => {
	await withApp(async (app) => {
		const ran = await app.page.evaluate(() => {
			const s = document.createElement('script');
			s.textContent = 'window.__injected = true';
			document.head.append(s);
			return window.__injected === true;
		});
		assert.equal(ran, false);
		assert.ok((await takeRefusal('script-src')).length > 0);
		await app.page.evaluate(() => fetch('http://example.invalid/').catch(() => {}));
		await takeRefusal('connect-src');
	});
});

test('another origin cannot frame the app, and the app\'s own origin can', async () => {
	await withApp(async (app) => {
		const home = app.page.url();
		const framing = `<iframe src="${home}"></iframe>`;
		await app.page.context().route('http://elsewhere.test/**', (route) => route.fulfill({ contentType: 'text/html', body: framing }));
		await app.page.context().route(`${home}framing`, (route) => route.fulfill({ contentType: 'text/html', body: framing }));
		const inner = () => app.page.frames().find((f) => f !== app.page.mainFrame());

		// The control: the app framed by its own origin, as the docs frame /demo, boots.
		await app.page.goto(`${home}framing`);
		await until(() => inner().evaluate(() => typeof window.datum).catch(() => 'not yet'), (t) => t === 'object');

		// Chromium sends no report of a `frame-ancestors` refusal: the frame is its error page.
		await app.page.goto('http://elsewhere.test/');
		assert.match(inner().url(), /^chrome-error:/);
	});
});
