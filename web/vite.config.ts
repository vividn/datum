import adapter from '@sveltejs/adapter-static';
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';
import fs from 'node:fs';
import { createHash } from 'node:crypto';
import { fileURLToPath } from 'node:url';
import { sveltekit } from '@sveltejs/kit/vite';
import {
	defineConfig,
	searchForWorkspaceRoot,
	type Plugin,
	type ViteDevServer,
	type PreviewServer
} from 'vite';
import { buildId } from './scripts/build-id.mjs';
import { CSP, cspText } from './scripts/csp.mjs';
import { kitsIndex, repoKits } from './scripts/kits.mjs';
import { LEVERS } from './scripts/levers.mjs';

/**
 * What is actually running, injected at build time: `<major>.<minor>.<height>-beta` and
 * the commit (da-5172a, da-cv118, `scripts/build-id.mjs`). A deployed static bundle is
 * otherwise anonymous — the only way to tell which commit is live would be to
 * compare hashed asset names against a local build.
 */
const build = buildId(fileURLToPath(new URL('.', import.meta.url)), process.env.GITHUB_SHA || undefined);
// A patch of 0 is no count at all: every history has a commit.
if (/^\d+\.\d+\.0\b/.test(build.version)) {
	console.warn(`vite: no whole git history (a shallow clone, or no .git): the version says ${build.version}`);
}

// Cross-origin isolation, which the browser grants a document only when
// its response carries both of these headers.
//
// The database does not depend on it: the CLI runs in a worker
// (#lib/db.worker.ts) on that worker's sync access handles, so entries
// persist with or without isolation, and nothing else needs it either. The
// production site is isolated only by its host's headers (web/DEPLOY.md
// step 4, da-dkq6c); these keep dev and preview where it is today.
const CROSS_ORIGIN_ISOLATION = {
	'Cross-Origin-Opener-Policy': 'same-origin',
	'Cross-Origin-Embedder-Policy': 'require-corp'
};

/**
 * The preview's policy: the header's, opened for the tests alone twice —
 * `connect-src` to their own servers on 127.0.0.1 (relay, S3, WebDAV, pkarr),
 * which speak plain http and ws, and `worker-src` to `blob:`, the wrapper the
 * held clock starts every worker in (`inWorker`, tests/support/app.mjs) — and
 * every violation reported to `/__csp`, kept in
 * `globalThis.__DATUM_CSP_VIOLATIONS__` for the suite to fail on
 * (tests/support/app.mjs). The preview runs in the test's own process.
 */
/**
 * The hash of each inline script app.html carries itself (the boot retry,
 * da-13r7d): `kit.csp`'s hash mode names only the bootstrap it writes, so the
 * shell's meta policy would refuse these on every page.
 */
const SHELL_SCRIPTS = [
	...fs
		.readFileSync(fileURLToPath(new URL('./src/app.html', import.meta.url)), 'utf8')
		.matchAll(/<script>([\s\S]*?)<\/script>/g)
].map((m) => `sha256-${createHash('sha256').update(m[1]).digest('base64')}` as const);

const PREVIEW_CSP = cspText({
	...CSP,
	'connect-src': [...CSP['connect-src'], 'http://127.0.0.1:*', 'ws://127.0.0.1:*'],
	'worker-src': [...CSP['worker-src'], 'blob:'],
	'report-uri': ['/__csp']
});

function contentSecurityPolicy(): Plugin {
	return {
		name: 'datum-csp',
		configurePreviewServer(server) {
			const seen: unknown[] = ((globalThis as Record<string, unknown>).__DATUM_CSP_VIOLATIONS__ ??= []) as unknown[];
			server.middlewares.use((req, res, next) => {
				if (req.url === '/__csp' && req.method === 'POST') {
					let body = '';
					req.on('data', (chunk) => (body += chunk));
					req.on('end', () => {
						try {
							seen.push(JSON.parse(body)['csp-report'] ?? body);
						} catch {
							seen.push(body);
						}
						res.statusCode = 204;
						res.end();
					});
					return;
				}
				// The preview renders the shell and sends `kit.csp`'s policy as a header
				// where the build writes a meta tag: kept beside this one, not over it,
				// so the shell obeys both as a deployed one does. Opened for the held
				// clock's `blob:` workers as above, which inherit the page's policies,
				// kit's too, and so need its leave to compile the CLI: a worker from a
				// URL obeys its own response's header alone (csp.test.mjs, `clock: null`).
				const set = res.setHeader.bind(res);
				res.setHeader = (name, value) =>
					name.toLowerCase() === 'content-security-policy'
						? set(name, [PREVIEW_CSP, `${String(value).replace('script-src', "script-src 'wasm-unsafe-eval'")}; worker-src 'self' blob:`])
						: set(name, value);
				set('Content-Security-Policy', PREVIEW_CSP);
				next();
			});
		}
	};
}

/**
 * Set the isolation headers on every dev and preview response.
 *
 * Vite's `server.headers` option is not enough: it applies to Vite's own
 * static middleware, while SvelteKit's SSR handler writes the HTML response
 * (the one that has to be isolated) with headers of its own. Middleware
 * installed here runs ahead of both.
 *
 * The production bundle is static, so the deployment — Scaleway bucket
 * behind Cloudflare — should emit the same two headers.
 */
function crossOriginIsolation(): Plugin {
	const install = (server: ViteDevServer | PreviewServer) => {
		server.middlewares.use((_req, res, next) => {
			for (const [name, value] of Object.entries(CROSS_ORIGIN_ISOLATION)) {
				res.setHeader(name, value);
			}
			next();
		});
	};

	return {
		name: 'datum-cross-origin-isolation',
		configureServer(server) {
			install(server);
		},
		configurePreviewServer(server) {
			install(server);
		}
	};
}

// Where Vite puts the worker bundle, and the module the service worker
// reads it back from.
const WORKER_DIR = '_app/immutable/workers';
const WORKER_ASSETS_MODULE = fileURLToPath(
	new URL('./src/lib/workerAssets.generated.ts', import.meta.url)
);

/**
 * Hand the service worker the names of the files in Vite's worker bundle.
 *
 * `$app/manifest`'s `immutable` list is derived from the *client* Vite
 * manifest, and Vite compiles workers in a rollup pass of their own whose
 * output never lands in that manifest. So the SQLite worker, its chunks,
 * the OPFS async proxy and sqlite3.wasm — together more than half the
 * payload — were absent from the precache, and the database could not open
 * with no network (da-d1l9): offline the fetch handler fell through to the
 * cached '/' HTML, so a request for a wasm module resolved to a document.
 *
 * Those files *are* in the client build's own bundle, which is what this
 * reads. It writes them before SvelteKit's separate service-worker build
 * imports the module, because that build runs after this one finishes.
 */
function workerPrecache(): Plugin {
	const write = (paths: string[]) =>
		fs.writeFileSync(
			WORKER_ASSETS_MODULE,
			'// AUTO-GENERATED by the datum-worker-precache plugin in vite.config.ts — DO NOT EDIT.\n' +
				'// The files Vite emits for #lib/db.worker.ts, for the service worker to precache.\n\n' +
				`export const workerAssets: string[] = ${JSON.stringify(paths, null, '\t')};\n`
		);

	return {
		name: 'datum-worker-precache',
		buildStart() {
			// `vite dev`, and the first build of a fresh checkout, both need
			// the module to exist before anything imports it.
			if (!fs.existsSync(WORKER_ASSETS_MODULE)) write([]);
		},
		generateBundle(_options, bundle) {
			const paths = Object.keys(bundle)
				.filter((name) => name.startsWith(`${WORKER_DIR}/`))
				.map((name) => `/${name}`)
				.sort();
			// Only the client pass emits these; the server pass must not
			// overwrite the list with its own emptiness.
			if (paths.length > 0) write(paths);
		}
	};
}

/**
 * The repo's kits as files of the site (da-fj3v1): `kits/<name>.toml`, the
 * repo's bytes, and `kits/index.html` listing them. Emitted into the client
 * build, whose output adapter-static copies into `build/`, so the deploy
 * uploads them with everything else.
 */
function repoKitFiles(): Plugin {
	const dir = fileURLToPath(new URL('../kits', import.meta.url));
	return {
		name: 'datum-repo-kits',
		generateBundle() {
			if (this.environment.name !== 'client') return;
			const kits = repoKits(dir);
			for (const { file, bytes } of kits) this.emitFile({ type: 'asset', fileName: `kits/${file}`, source: bytes });
			this.emitFile({ type: 'asset', fileName: 'kits/index.html', source: kitsIndex(kits) });
		}
	};
}

/** A test build's record that it reads the levers, which test.mjs checks before it runs (da_1tt0reyh). */
function leversRecord(): Plugin {
	return {
		name: 'datum-test-levers',
		generateBundle() {
			if (this.environment.name === 'client' && process.env.DATUM_TEST_LEVERS === '1') this.emitFile({ type: 'asset', fileName: LEVERS, source: '1\n' });
		}
	};
}

export default defineConfig({
	// Every `:hover` rule, app.css's and each component's, applies only where the pointer can hover (da_h71t52ut): a phone
	// keeps `:hover` on what a finger last touched, slid off or not. A list's other selectors (`:focus-visible`) stay
	// outside. So a `:hover` rule is written plainly; tests/touch-hover.test.mjs holds the build to it.
	// Not `*:hover` (app.css's scrollbar thumb): Chromium moves a touch to the nearest element that answers a tap or a
	// hover, and that rule makes each one answer, so the swipe strip keeps a finger near its edge (layout-swipe.test.mjs).
	css: {
		postcss: {
			plugins: [
				{
					postcssPlugin: 'datum-hover-guard',
					Once(root, { AtRule }) {
						root.walkRules(/:hover/, (rule) => {
							if (rule.selector === '*:hover') return;
							if (rule.parent?.type === 'atrule' && 'params' in rule.parent && rule.parent.params === '(hover: hover)') return;
							const hovers = rule.selectors.filter((s) => s.includes(':hover'));
							const rest = rule.selectors.filter((s) => !s.includes(':hover'));
							const guard = new AtRule({ name: 'media', params: '(hover: hover)' });
							rule.after(guard.append(rule.clone({ selectors: hovers })));
							if (rest.length) rule.selectors = rest;
							else rule.remove();
						});
					}
				}
			]
		}
	},
	define: {
		__DATUM_VERSION__: JSON.stringify(build.version),
		__DATUM_COMMIT__: JSON.stringify(build.commit),
		// A build made for tests, `pnpm test`'s: only it reads sync's test levers
		// from localStorage (da-ha2pe). A build-time constant, which no storage sets.
		__DATUM_TEST_LEVERS__: JSON.stringify(process.env.DATUM_TEST_LEVERS === '1'),
		// The app key the suite's build offers Dropbox by; kept-build.test.mjs's has none (da_ojulvumx).
		...(process.env.DATUM_TEST_LEVERS === '1' && { 'import.meta.env.VITE_DROPBOX_APP_KEY': JSON.stringify('the-app-key') })
	},
	plugins: [
		sveltekit({
			preprocess: vitePreprocess(),
			// DATUM_BUILD_DIR and DATUM_KIT_OUT: a build beside `build/` and its own
			// `.svelte-kit`, which every other test's `vite preview` serves from
			// (kept-build.test.mjs).
			outDir: process.env.DATUM_KIT_OUT ?? '.svelte-kit',
			adapter: adapter({
				fallback: 'index.html',
				pages: process.env.DATUM_BUILD_DIR ?? 'build',
				assets: process.env.DATUM_BUILD_DIR ?? 'build'
			}),
			// '' at datum.day's root; `/v/<version>` for the build kept at a sync
			// floor (da-ec8y8), which deploy.sh uploads under that path.
			paths: { base: (process.env.DATUM_BASE ?? '') as '' | `/${string}` },
			// The shell's own policy, a meta tag with the hashes of its inline
			// scripts, kit's bootstrap and app.html's own: what lets scripts/csp.mjs's
			// header say 'unsafe-inline' (da-j9iix).
			// No 'wasm-unsafe-eval' here: only the workers compile wasm, and a
			// worker obeys its own response's header, never the page's meta.
			csp: { mode: 'hash', directives: { 'script-src': ['self', ...SHELL_SCRIPTS] } },
			// Runes only: a component in Svelte 4 syntax fails to compile (da-ul23i).
			compilerOptions: { runes: true },
			// The browser's HTTP cache never answers for the worker script or its
			// imports, so a deploy is seen at the next update check (da-v1wqf).
			serviceWorker: { register: true, options: { updateViaCache: 'none' } }
		}),
		crossOriginIsolation(),
		contentSecurityPolicy(),
		workerPrecache(),
		repoKitFiles(),
		leversRecord()
	],
	// The web test map's instrumented run (da-e0gtq) reads its coverage back
	// to source files through these; nothing else builds them.
	build: { sourcemap: process.env.DATUM_TEST_COVERAGE ? 'hidden' : false },
	// The database worker (#lib/db.worker.ts) is a module worker; Vite's
	// default worker format — iife — cannot code-split.
	worker: {
		format: 'es'
	},
	// The DEBUG widget's sample kit is the repo's own `kits/sample.toml`
	// (da-1mkej), imported `?raw` from outside `web/`, which the dev server
	// refuses unless it is named — and naming anything drops the default.
	// The docs widget's pages are the repo's `docs/` (da-0d8l6), the same way.
	server: {
		fs: { allow: [searchForWorkspaceRoot(process.cwd()), '../kits', '../docs'] }
	}
});
