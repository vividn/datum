// The harness: a real browser, the real built app, one `run(argv)` seam.
//
// Everything here exists to hand a test three things — `run`, `entries` and
// the page — and then get out of the way. The tests are about datum's
// behaviour, not about the harness, so the harness stays a file.
//
// Why a browser at all: the seam's storage is SQLite-wasm on OPFS inside a
// dedicated worker, which exists nowhere else. A node-side stub would test
// a stub, and the assertion this suite most needs to make — that entries
// survive a reload — is only meaningful against real durable storage. It is
// the assertion that would have caught the storage regression in da-5iqw.
//
// The app is served from the *built* output rather than the dev server, so
// what the tests exercise is what deploys: the same worker chunk, the same
// cross-origin-isolation headers (see web/vite.config.ts).

import { after } from 'node:test';
import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { preview } from 'vite';
import { chromium } from 'playwright';
import './tmpdir.mjs';
import { OPFS_DIR } from '../../src/lib/databases.ts';
import { FIRST_TABS } from '../../src/lib/layout/firstTabs.ts';
import { DESK } from './desk.mjs';

const root = fileURLToPath(new URL('../..', import.meta.url));

/** Every entry the tests log lands on this day, in this zone. */
export const TIMEZONE = 'UTC';

/**
 * Today at `hour`:`minute` in the harness's zone, as an instant — for
 * `withApp`'s `clock`.
 *
 * **A test that seeds a time must say which day it means.** A bare
 * `-t 0930` means "today at 09:30" against whatever clock the app is
 * holding, so a suite that does not pin that clock seeds a different
 * instant every hour of the day: before 10:00 local the same seed lands
 * in the FUTURE, `datum now` answers that nothing is current, and the
 * panes that draw a current state draw none. Those tests passed every
 * afternoon and failed every night, and the failure was twice charged to
 * innocent branches (da-ldct).
 *
 * So every app is held — at `HELD_AT` unless a test names another instant
 * here — and seeds against it (da-ydao). Today rather than a fixed calendar
 * date, because the seeds and the clock then move together and there is no
 * date in the file to go stale.
 */
export function todayAt(hour, minute = 0) {
	return Date.UTC(TODAY.getUTCFullYear(), TODAY.getUTCMonth(), TODAY.getUTCDate(), hour, minute);
}

/**
 * The day `todayAt` means, read once when the file loads: a run that
 * crosses midnight would otherwise hold its apps at one day and ask a
 * later `todayAt` for the next (da-ne3oe). `DATUM_TEST_DAY=2026-10-06`
 * stands the run on another day, which is how a test shows it reads the
 * clock the page holds rather than node's.
 */
const TODAY = new Date(process.env.DATUM_TEST_DAY ?? Date.now());

/**
 * Log `lines` and leave the frame showing every one of them.
 *
 * Seeding through `submit` is seeding through the CLI widget, and each one bumps
 * the frame's epoch: every pane re-runs its command on it — the day strip
 * once per band it holds — behind one database lock. A five-line day
 * therefore paid for five whole redraws, when only the last one is ever
 * looked at (da-x6ea).
 *
 * So: all but the last line through the seam's QUIET door, which stores
 * the same row and moves nothing, and the last one through the bar. The
 * one redraw it buys is over all of them, because a pane re-reads the
 * database rather than accumulating what it has been told.
 *
 * Then `idle`, because `submit` returns on the CLI widget's own echo while the
 * pane commands it set off are still in flight — a measurement taken
 * straight after it can be of the pane as it was an entry ago.
 *
 * A line that fails THROWS, naming itself and its code (da-pm48t): a seed
 * refused in silence reads, further on, as data the page failed to draw
 * (da-edr7t). The code and not stderr, which a refusal can leave empty —
 * a duplicate `occur` exits 11 with nothing on it. The bar's line is read
 * back off the bar's own receipt, because its echo looks the same either way.
 */
export async function seedLines(app, lines) {
	if (!lines.length) return;
	const refused = (line, { code, stderr }) => {
		if (code !== 0) throw new Error(`seed line \`${line}\` exited ${code}${stderr ? `: ${stderr}` : ''}`);
	};
	for (const line of lines.slice(0, -1)) refused(line, await app.runLine(line));
	await app.submit(lines.at(-1));
	refused(lines.at(-1), (await app.page.evaluate(() => window.datum.bar.last())).result);
	await app.idle();
}

/**
 * Ask `body` the same question at every screen in `screens`, one app.
 *
 * A subtest per screen, so the report still names the size that failed —
 * but ONE boot behind them all. Opening the app is 2.2 s of wasm compile,
 * database and pane commands; resizing the page is ten milliseconds, and
 * the frame is CSS, which relays itself on a resize exactly as it lays
 * itself out on a boot. Asking four screens for four boots is what made
 * reachable.test.mjs the suite's slowest file at 117 s (da-x6ea).
 *
 * Two animation frames after the resize: a ResizeObserver — the strip's,
 * the tail's — fires on the frame after the layout it observed, so a box
 * read any sooner can be the box from the screen before.
 */
export async function atEachScreen(t, page, screens, body) {
	for (const viewport of screens) {
		await t.test(`${viewport.width}x${viewport.height}`, async () => {
			await page.setViewportSize(viewport);
			await page.evaluate(
				() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))
			);
			await body(viewport);
		});
	}
}

let server;
let browser;
/**
 * How long a file may run on after its last `stopApp`: the suite's one tier
 * (until.mjs). `DATUM_TEST_LINGER_MS` is for lingering.test.mjs, which proves
 * the stop without waiting the tier out.
 */
const LINGER = Number(process.env.DATUM_TEST_LINGER_MS ?? 30_000);
let lingering;

/**
 * Run `prelude` inside the database worker, before the app's own module.
 *
 * Nothing here is a mock of the database: OPFS is real and present and the
 * CLI runs its real course — the prelude only decides what the platform
 * hands it. The app's own worker module is then imported
 * for real; the wrapper has to hold the messages the page posts while that
 * import is in flight, since the module registers its listener at the end
 * of it.
 */
export function inWorker(prelude) {
	return (context) =>
		context.addInitScript((prelude) => {
			// One wrapper, however many preludes: a wrapper around a wrapper
			// buffers each message twice and hands the app both copies. Each
			// prelude is a block of its own, so two may name the same thing.
			const preludes = (window.__datumWorkerPreludes ??= []);
			preludes.push(`{${prelude}}`);
			if (preludes.length > 1) return;
			const Real = Worker;
			window.Worker = class extends Real {
				constructor(url, options) {
					const target = new URL(url, location.href).href;
					// A test's own `blob:` worker (a file holder) runs as it is: the
					// wrapper's `import()` of a `blob:` is a script the CSP refuses
					// (da-j9iix), and the app starts no worker from one.
					if (target.startsWith('blob:')) {
						super(url, options);
						return;
					}
					// What the page knows that a worker cannot read for itself.
					const fromPage = { heldAt: window.__datumHeldAt };
					const source = `
						const fromPage = ${JSON.stringify(fromPage)};
						${preludes.join('\n')}
						const queued = [];
						const buffer = (event) => queued.push(event.data);
						self.addEventListener('message', buffer);
						import(${JSON.stringify(target)}).then(() => {
							self.removeEventListener('message', buffer);
							for (const data of queued) self.dispatchEvent(new MessageEvent('message', { data }));
						});
					`;
					super(URL.createObjectURL(new Blob([source], { type: 'text/javascript' })), options);
					(window.__datumWorkers ??= []).push(this);
				}
			};
		}, prelude);
}

/**
 * The instant every app is held at unless its test names another (da-ydao):
 * today at 15:00, so a `-t 0700` seed is in the past whatever hour the
 * suite happens to run at.
 */
export const HELD_AT = todayAt(15);

/**
 * Hold `Date` at `at` on the page and in every worker it starts.
 *
 * Only `Date`. Timers, animation frames and `performance.now()` stay the
 * browser's own, because Playwright's fake clock replaces
 * `requestAnimationFrame` with a timer and every test that waits on frames
 * would silently wait on something else (measured on PR 27: 14 of 80
 * wheel reads unmoved). And the minute tick (#lib/clock.ts) compares
 * minutes, so a `Date` that never moves never ticks — no redraw can land
 * inside a test's window by the wall clock turning.
 *
 * The CLI runs in the database worker, so the worker is held too. A move
 * reaches the page's own workers by `postMessage`, the port its commands
 * take, so the next command is behind it: over a BroadcastChannel it
 * raced the command, and a run under load wrote at the old time
 * (da-9reef). The channel carries it to the context's OTHER pages, which
 * hand it to their workers the same way. A move is also written down
 * (`localStorage`), because a reload runs these scripts again: the page
 * reads where the clock stands, and hands it to the workers it starts
 * (`fromPage`, `inWorker`), so a reload does not wind time back.
 *
 * `pin: false` leaves the page's `Date` alone, for `holdTimers`, where it
 * is Playwright's.
 */
function holdDate(context, at, pin = true) {
	return Promise.all([
		inWorker(`
			let fixed = fromPage.heldAt;
			// First in line, ahead of the app's listener and the import's buffer.
			self.addEventListener('message', (e) => {
				// A held clock is the CLI's clock, a tap's too: the instant a
				// gesture froze it at (da-szzgy) is the page's \`Date\` less the
				// event's real age, which Playwright's timers move apart from this
				// one. So a frozen command runs at the held instant it reached the
				// worker at, the press's, and not at the one it gets to run at
				// once the files are free (da-4stcb).
				if (Array.isArray(e.data?.env)) e.data.env = e.data.env.map((v) => (v.startsWith('DATUM_WEB_FROZEN_AT=') ? 'DATUM_WEB_FROZEN_AT=' + fixed : v));
				if (e.data?.datumTestClock === undefined) return;
				fixed = e.data.datumTestClock;
				e.stopImmediatePropagation();
			});
			${heldDate}
		`)(context),
		context.addInitScript(`{
			let fixed = ${at};
			try { fixed = Number(localStorage.getItem('datum-test-clock') ?? fixed); } catch {}
			window.__datumHeldAt = fixed;
			const hold = (to) => {
				fixed = window.__datumHeldAt = to;
				for (const worker of (window.__datumWorkers ??= [])) worker.postMessage({ datumTestClock: to });
			};
			// A channel never hears itself, so a move reaches this page once.
			const channel = new BroadcastChannel('datum-test-clock');
			channel.onmessage = (e) => hold(e.data);
			window.__datumMoveClock = (to) => {
				try { localStorage.setItem('datum-test-clock', String(to)); } catch {}
				hold(to);
				channel.postMessage(to);
			};
			${pin ? heldDate : ''}
		}`)
	]);
}

/** `Date`, held at the `fixed` in scope: every other use of it is the real one. */
const heldDate = `
	const Real = Date;
	self.Date = class extends Real {
		constructor(...args) { args.length ? super(...args) : super(fixed); }
		static now() { return fixed; }
	};
`;

/**
 * The one way a test moves time (`app.clock`), on both sides of the seam.
 *
 * `set(ms)` puts the clock at an instant, `forward(ms)` moves it on — and,
 * under `holdTimers`, fires what came due, so a minute forward is a minute
 * tick. The CLI's clock is moved first, so the run a tick starts sees the
 * new minute. `at()` is where it stands, and `reset()` puts it back where
 * the app opened, for a shared app's next test (`empty`).
 */
function clockOf(page, at, holdTimers) {
	let now = at;
	const move = (to) => page.evaluate((to) => window.__datumMoveClock(to), (now = to));
	return {
		at: () => now,
		async set(to) {
			await move(to);
			if (holdTimers) await page.clock.setSystemTime(new Date(to));
		},
		async forward(ms) {
			await move(now + ms);
			if (holdTimers) await page.clock.fastForward(ms);
		},
		async reset() {
			if (now !== at) await this.set(at);
		}
	};
}

/** Build-independent: `npm test` runs `vite build` first (see package.json). */
export async function startApp() {
	clearTimeout(lingering);
	server = await preview({
		root,
		logLevel: 'warn',
		preview: { host: '127.0.0.1', port: 0, strictPort: false }
	});
	// A refused goto reads the same whether the server never listened, closed
	// early or errored; these lines tell the three apart (da-hncoq).
	const say = (what) => process.stderr.write(`${new Date().toISOString()} preview server ${what}\n`);
	say(`listening on ${server.resolvedUrls?.local?.[0]}`);
	server.httpServer.on('close', () => say('close'));
	// Rethrown: with no listener, `emit('error')` throws, and still must.
	server.httpServer.on('error', (e) => {
		say(`error: ${e?.stack ?? e}`);
		throw e;
	});
	browser = await chromium.launch();
}

export async function stopApp() {
	await browser?.close();
	await new Promise((resolve, reject) =>
		server?.httpServer.close((e) => (e ? reject(e) : resolve()))
	);
	// The preview enforces datum.day's CSP and keeps what it refused (vite.config.ts,
	// da-j9iix): a file whose pages broke it fails, its every refusal named, last,
	// so the teardown below still closes and says what else it found.
	const refused = (globalThis.__DATUM_CSP_VIOLATIONS__ ??= []).splice(0);
	const refusals = refused.length
		? `the Content-Security-Policy refused ${refused.length}:\n${refused.map((r) => JSON.stringify(r)).join('\n')}`
		: '';
	// The preview server renders the page in THIS process, so anything the
	// app opens during its server render — a BroadcastChannel, a Worker — is
	// a live handle here, and one that nothing closes keeps node alive after
	// the last test has passed. That is a hang, not a failure, and CI reported
	// it as neither until the job's own timeout (2026-09-09, the change
	// channel of da-eovo). Name it, so the next one is a red line, not a
	// stuck runner.
	const left = process
		.getActiveResourcesInfo()
		.filter((r) => r === 'MessagePort' || r === 'Worker');
	if (left.length) {
		throw new Error(
			`${left.join(', ')} still open after the browser and server closed: ` +
				'something the page does during its server render is holding the process, and the suite will not exit' +
				(refusals && `\n\n${refusals}`)
		);
	}
	// A handle of any other kind shows only as a process that outlives its
	// tests: CI cut layouts.test.mjs at the runner's 300 s with every subtest
	// passed, 205 s after this server closed, and nothing said what held it
	// (da-0co61, not reproduced). So a file still running `LINGER` later says
	// what is open and ends there, red. `startApp` calls it off.
	lingering = setTimeout(() => {
		const handles = process
			._getActiveHandles()
			.map((h) => [h.constructor.name, h.spawnfile, h.pid, h.remoteAddress, h.remotePort, h.fd].filter((x) => x != null).join(' '));
		process.stderr.write(
			`still running ${LINGER / 1000} s after the browser and server closed, held by ` +
				`${process.getActiveResourcesInfo().join(', ')} (${handles.join('; ')})\n`
		);
		process.exit(1);
	}, LINGER).unref();
	if (refusals) throw new Error(refusals);
}

function baseUrl() {
	const url = server.resolvedUrls?.local?.[0];
	if (!url) throw new Error('preview server reported no local URL');
	return url.replace(/\/$/, '');
}

/**
 * Start the next Tab walk at the top of the page. `body.focus()` alone does
 * nothing while an input has the focus, and a blur leaves Chromium walking
 * on from the element that lost it — the prompt, focused on load (da-wnjkf).
 */
export const focusTop = (page) =>
	page.evaluate(() => {
		const body = document.body;
		body.tabIndex = -1;
		body.focus();
		body.removeAttribute('tabindex');
	});

/**
 * Run `fn` against a freshly opened app in its own browser context.
 *
 * A context per test is a database per test: OPFS is partitioned by
 * context, so tests neither see each other's entries nor collide on the
 * UNIQUE slug of a field logged at the same minute.
 *
 * `prepare` gets the context before the first page exists, which is the
 * only moment an init script can beat the app's own code to the browser.
 *
 * `locale` pins the reader's locale, which is otherwise whatever the
 * machine running the suite happens to have. A test about anything the
 * browser formats by locale must set it, or it asserts about the runner
 * rather than about the app (da-6o81).
 *
 * `viewport` is the size of the screen the app is asked to lay itself out
 * on. The default is Playwright's desktop 1280x720, which is a viewport no
 * phone has — a layout test must name the one it means (da-hkpd).
 *
 * `device` is one of Playwright's own device profiles, spread in whole —
 * a phone is not only a small viewport, it is a device pixel ratio, a
 * touch pointer and overlay scrollbars that take no layout width, and a
 * test about what overflows on a phone wants all four (da-45wt). An
 * explicit `viewport` still wins, so a profile can be resized, but only
 * with `resize: true` beside it: a profile carrying a viewport of its own
 * and a `viewport` too is refused otherwise, since a desktop size spread
 * over a phone's options ran its phone arms at 1280 wide (da-9d2jx).
 *
 * `query` is appended to the URL.
 *
 * `timezone` is the reader's zone, and so the `TZ` the CLI is handed. UTC
 * unless a test is about a zone, which UTC's zero offset cannot tell from
 * no zone at all (da-y6ej).
 *
 * `engine` is a Playwright browser type — `webkit` — for a test that has
 * to hold on more than chromium. It gets a browser of its own on a fresh
 * profile (`launchPersistentContext`), torn down with the test.
 *
 * `reducedMotion` is `reduce` for a reader who has asked the system for
 * no animation, which is a different app: what fades for everyone else has
 * to be shown and taken away instead (da-jprg).
 *
 * `home` is the layout this device already has open, as if it had been
 * here before — `main` unless a test says otherwise, because the suite is
 * written against `main` and a FRESH device opens on `welcome` (da-u7vz8). Written
 * only where nothing is stored, so a reload keeps what the test changed.
 * `home: null` is a device that has never opened the site, which opens on
 * `welcome` (da-u7vz8); `home: ON_COLLECT` is that device one tap later.
 * A device that has been here has no new default waiting to be offered
 * (da-cr0w2): the suite's are none unless a test ships some.
 *
 * `desk` is the desktop tree `main` is drawn from: `DESK` (support/desk.mjs),
 * the tree the suite is written against, unless a test says otherwise.
 * `desk: null` is the shipped default (da-ncsyn).
 *
 * `clock` is the instant the app is held at — the page's and, because
 * the CLI runs there, the worker's. EVERY app is held (da-ydao): at
 * `HELD_AT` unless a test names another instant, with `todayAt` above.
 * `clock: null` is the wall clock, for a test about real time passing.
 * `app.clock` moves it (`clockOf`).
 *
 * `syncTimeout` (`SYNC_TIMEOUT_S`) is the seconds the page's sync waits
 * where production waits a minute on a silent peer and 20 s for a departure
 * to be delivered (`shortTimeout` in #lib/sync.ts, da-eqjri), as
 * `DATUM_SYNC_TIMEOUT_S` shortens the CLI's; `syncTimeout: null` is
 * production's.
 *
 * `holdTimers` hands the page's clock to Playwright, which holds its
 * timers too: nothing the page schedules runs until `app.clock.forward`
 * or `page.clock.runFor` says so. For a test that DRIVES time — a minute
 * tick, a fade — and only that, since it also turns animation frames into
 * timers. It holds the boot as well: `page.clock.runFor(200)` and
 * `app.idle()` before asserting, since a pane's box arrives on a timer.
 */
/**
 * A first visit's tabs with `collect` in front (da-u7vz8): the page a fresh
 * device opened alone until then, `mobile`'s tree on a phone. The tabs are
 * the app's own (`FIRST_TABS`), so a shot through it shows the bar a device opens (da_0ccbux5q).
 */
export const ON_COLLECT = { names: [...FIRST_TABS], active: FIRST_TABS.indexOf('collect') };
/** Those tabs with the day strip alone opened into the bar's slot, in front: no longer a destination (da_xz5pu22k). */
export const ON_DAYVIEW = { names: [...FIRST_TABS, 'dayview'], active: FIRST_TABS.length };

export const SYNC_TIMEOUT_S = 5;

export async function withApp(fn, options) {
	const { app, close } = await openApp(options);
	try {
		await fn(app);
	} finally {
		await close();
	}
}

/** `withApp`'s own body: the app, and the one call that takes it down again. */
async function openApp({
	prepare,
	clock = HELD_AT,
	holdTimers = false,
	locale,
	viewport,
	device,
	resize = false,
	query = '',
	engine,
	reducedMotion,
	home = 'main',
	desk = DESK,
	timezone = TIMEZONE,
	origin,
	tour = false,
	syncTimeout = SYNC_TIMEOUT_S
} = {}) {
	if (device?.viewport && viewport && !resize)
		throw new Error(`withApp: a device of ${JSON.stringify(device.viewport)} given a viewport of ${JSON.stringify(viewport)}: say \`resize: true\` to mean it (da-9d2jx)`);
	const options = {
		// An origin of the test's own is served by a route, which a service
		// worker would go around.
		...(origin ? { serviceWorkers: 'block' } : {}),
		...device,
		timezoneId: timezone,
		locale,
		...(reducedMotion ? { reducedMotion } : {}),
		...(viewport ? { viewport } : {})
	};
	const profile = engine && (await mkdtemp(join(tmpdir(), 'datum-profile-')));
	const context = engine
		? await engine.launchPersistentContext(profile, options)
		: await browser.newContext(options);
	// A route handler still waiting when the test ends (`serveAt`'s fetch of
	// a module, the pkarr relay's answer) throws once the context is gone:
	// unrouted first, its error is dropped, never an unhandledRejection that
	// fails the file after every test in it passed (da-y87co).
	const close = async () => {
		await context.unrouteAll({ behavior: 'ignoreErrors' });
		await context.close();
		if (profile) await rm(profile, { recursive: true, force: true });
	};
	try {
		if (clock !== null) {
			await holdDate(context, clock, !holdTimers);
			// Paused, not only installed: an installed clock still runs at the
			// wall's pace, so a test slow to reach its `forward` had the page's
			// timers fire on their own — nowview's ten-second beat landed inside
			// tick.test.mjs's write-and-tick window under load (da-fprk0).
			if (holdTimers) {
				await context.clock.install({ time: new Date(clock) });
				await context.clock.pauseAt(new Date(clock));
			}
		}
		// The shell's own CSP, the meta tag with its bootstrap's hash, can carry no
		// `report-uri`: what it refuses goes to the preview's collector from here.
		// The header's refusals report themselves (da-j9iix).
		await context.addInitScript(() =>
			document.addEventListener('securitypolicyviolation', (e) =>
				!e.originalPolicy.includes('report-uri') &&
				navigator.sendBeacon(
					'/__csp',
					JSON.stringify({ 'csp-report': { 'violated-directive': e.violatedDirective, 'blocked-uri': e.blockedURI, 'document-uri': e.documentURI, 'source-file': e.sourceFile, 'line-number': e.lineNumber, sample: e.sample } })
				)
			)
		);
		if (desk) await context.addInitScript((tree) => (window.__datumDesktopLayout = tree), desk);
		if (home)
			await context.addInitScript((home) => {
				const key = 'datum.layout.root.v1';
				const name = typeof home === 'string' ? home : null;
				window.__datumNewDefaults = [];
				try {
					if (!localStorage.getItem(key))
						localStorage.setItem(key, JSON.stringify(name ? { names: [name], active: 0 } : home));
				} catch {}
			}, home);
		// The first field's tour (da-ii8lo), and the tutorial's welcome and each
		// lesson's «How to play» (da_px5cnwy5), would stand over every test that
		// saves a field or enters the tutorial: this browser has had them, but
		// where a test asks for them.
		if (!tour) await context.addInitScript(() => {
			try {
				for (const key of ['datum.tour', 'datum.tour.welcome', 'datum.tour.play.moment', 'datum.tour.play.on-off', 'datum.tour.play.change'])
					localStorage.setItem(key, 'seen');
			} catch {}
		});
		if (syncTimeout !== null)
			await context.addInitScript((s) => {
				try {
					localStorage.setItem('datum.syncTimeoutS', String(s));
				} catch {}
			}, syncTimeout);
		if (origin) await serveAt(context, origin);
		await prepare?.(context);
		const page = await context.newPage();
		const app = await open(page, query, origin);
		if (clock !== null) app.clock = clockOf(page, clock, holdTimers);
		return { app, close };
	} catch (e) {
		await close();
		throw e;
	}
}

/**
 * ONE app for a whole file, and a ROOM of its own for each test (da-xamd).
 *
 * `withApp` opens a browser context per test, and a context is 2.5 s of
 * wasm compile, database and pane commands (docs/web-conventions.md #21).
 * Six files reach the runner's budget only by sharing one app, and what a
 * shared app costs is shared STATE — for the shell and the layout menu,
 * the layout state a test mutates on its way through.
 *
 * `app().room('acts')` is the answer: `/acts?from=main` opens `main`'s tree
 * as a PREVIEW tab under a name of the test's own (shell.ts), so the test
 * may split it, drag it and save it without the next test ever meeting any
 * of it: entering modify mode keeps it first (da_1519fev6), a save under its
 * name, which the next room's or solo's `wipe` deletes. The room is taken fresh:
 * every root tab but `main` is closed, every layout the reader saved is
 * deleted and every draft this device kept is dropped, so what a
 * test opens onto is the layout world a fresh install has.
 *
 * The DATABASE is one too — one app is one OPFS (da-vk1x) — so `solo` and
 * `room` EMPTY it whenever the test before wrote (`empty`, da-6b3dj), and
 * a test may count rows as it would in a context of its own.
 *
 * So a test in a shared app starts with, whichever door it came in by:
 * - the page at `/`, the screen it opened on, the pointer at the corner, no
 *   menu or modal open, the bar's line and pills and the time cursor empty,
 *   no errors yet, and no command in flight (`home`, `settled`);
 * - no layout of the reader's own and none of their history (`wipe`), the
 *   page out of layout mode (`normal`), and `main` as it ships (`restoreMain`)
 *   — or as `draft` has it (`redraft`), or a room in front of it (`room`);
 * - an empty database and the clock where the app opened (`empty`), and
 *   `spyOnRunner` free to be called again.
 *
 * What they do
 * NOT put back is the rest of the page: the CLI widget's scrollback, a widget
 * option THIS SESSION set on `main`'s own widgets (a room's are new ids, so
 * a test that sets one wants a room), a runner a test installed, and
 * anything in `localStorage` outside the layouts. A test that reads any of
 * those from a fresh device, reloads, navigates elsewhere or opens a second
 * tab still wants `withApp` of its own.
 *
 * Usage: `const shared = sharedApp(DESKTOP)` at the top of a file, then
 * either shape inside a test —
 *
 *     await shared.solo(async (app) => { … })        // `main` alone
 *     await shared.room('acts', async (app, room) => { … })
 *     await shared.fresh(async (app) => { … })       // a room, named for you
 *
 * A test that seeded through the quiet door and wants the panes to show it
 * calls `app.redraw()`, not `reload`: a reload is a boot, and the boot is
 * what sharing the app saves (da-s4i98).
 *
 * — or `await shared()` for the app itself. It opens on the FIRST ask
 * rather than in a `before`, so it cannot race the file's own
 * `before(startApp)`, and it books the `after` that takes it down.
 */
export function sharedApp(options) {
	let shared = null;
	let close = null;
	after(async () => {
		// The browser may already be gone: `after(stopApp)` is registered
		// first and closing a browser closes its contexts.
		await close?.().catch(() => {});
		shared = null;
		close = null;
	});
	// One layout mounted at the root, as before da-tajsm kept the ones once
	// opened: a room is `main`'s tree a second time, and `main` kept behind
	// it would put every pane and the CLI widget on the page twice. A test of the
	// keeping opens an app of its own (`layout-swipe.test.mjs`).
	const prepare = async (context) => {
		await context.addInitScript(() => (window.__datumKeptLayouts = 1));
		await options?.prepare?.(context);
	};
	const open = async () => {
		if (!shared) ({ app: shared, close } = await openApp({ ...options, prepare }));
		return shared;
	};
	/**
	 * `fn` against the shared app with the layout world back to `main` alone —
	 * or to `main` opened from `draft`, a device's stored draft of it (`redraft`).
	 */
	open.solo = async (fn, draft) => fn(await (await open()).solo(draft));
	/**
	 * `fn` against the shared app with every layout this device kept
	 * dropped and the page NOT rebuilt: for a test whose first act is a
	 * navigation, which builds the page itself.
	 */
	open.wipe = async (fn) => fn(await (await open()).wipe());
	/** `fn` against a room of its own; the room's name comes second. */
	open.room = async (name, fn) => {
		const app = await open();
		await app.room(name);
		return fn(app, name);
	};
	/**
	 * `fn` against a room under a name no test before it asked for
	 * (da-s4i98): the same panes as `solo`, but MOUNTED ANEW, for a test
	 * whose widgets keep state of their own between redraws — a panned
	 * nowview, a zoomed strip — which `solo` would hand to the next test.
	 */
	let rooms = 0;
	open.fresh = (fn) => open.room(`fresh-${++rooms}`, fn);
	return open;
}

/**
 * The app at `origin` as well as the preview server's own: `https://datum.day`
 * for a passkey, whose assertion the CLI takes from that origin alone
 * (da-bjxts). Every request there is the preview server's answer, headers
 * and all — the cross-origin isolation the database worker needs included.
 *
 * A fetch the preview server resets is asked again (da-93wj1): under CI
 * load one did (`read ECONNRESET`), the handler threw, the request was
 * never answered, and the page waited for its module until `ready` timed out.
 */
function serveAt(context, origin) {
	return context.route(`${origin}/**`, async (route) => {
		const url = new URL(route.request().url());
		const fetch = (tries) =>
			route
				.fetch({ url: baseUrl() + url.pathname + url.search })
				.catch((e) => (tries > 1 && /ECONNRESET|socket hang up/.test(e.message) ? fetch(tries - 1) : Promise.reject(e)));
		await route.fulfill({ response: await fetch(3) });
	});
}

/**
 * What a boot is waiting on, for the error of one that never became ready
 * (da-hqpe7): the requests still unanswered, those that failed, what the
 * console said, and the page's own words for the wait (Waiting.svelte).
 * A stuck boot is not a slow one — on a loaded runner one context sat 30 s
 * short of an enabled prompt while the next, in the same file, was ready in
 * under 4 — and its bare `TimeoutError` named nothing it waited on.
 * `stuck` rethrows `ready`'s timeout with all of it.
 *
 * And the boot's own state and timings (da-lw42s): CI run 6689 said only
 * «shows null» — no wait line, nothing unanswered, nothing said — which a
 * slow box and a silent stall both print. So `stuck` also says whether the
 * page's main thread still answers, how long after its navigation, when its
 * last request was answered, how far it got (the shell, the seam, the
 * prompt absent, disabled or enabled and not visible, the Damaged screen),
 * and the Web Locks held and asked for, where a worker waiting on the
 * files' lock shows.
 */
function watchBoot(page) {
	const out = new Set();
	const said = [];
	const t0 = Date.now();
	let last = 'no request answered';
	const on = {
		request: (r) => out.add(r),
		requestfinished: (r) => {
			out.delete(r);
			last = `last request answered at ${Date.now() - t0} ms: ${r.url()}`;
		},
		requestfailed: (r) => {
			out.delete(r);
			said.push(`failed ${r.url()}: ${r.failure()?.errorText}`);
		},
		console: (m) => /error|warning/.test(m.type()) && said.push(`${m.type()}: ${m.text()}`),
		// A module SvelteKit's start needs that failed to load says so here and
		// nowhere else (da-13r7d): the page never starts, and waits out the timeout.
		pageerror: (e) => said.push(`threw ${String(e).split('\n')[0]}`)
	};
	for (const [event, fn] of Object.entries(on)) page.on(event, fn);
	const stop = () => {
		for (const [event, fn] of Object.entries(on)) page.off(event, fn);
	};
	const stuck = async (e) => {
		stop();
		if (e?.name !== 'TimeoutError') throw e;
		const shows = await page
			.locator('.waiting')
			.textContent({ timeout: 1000 })
			.catch(() => null);
		const unanswered = [...out].map((r) => `unanswered ${r.url()}`);
		const state = await Promise.race([
			page.evaluate(bootState).catch((e) => `the page threw: ${e.message.split('\n')[0]}`),
			new Promise((resolve) => setTimeout(resolve, 2000, 'the page does not answer in 2 s'))
		]);
		const lines = [`shows ${JSON.stringify(shows)}`, `${state} (${Date.now() - t0} ms after it navigated)`, last];
		e.message += `\nthe boot: ${[...lines, ...unanswered, ...said].join('; ')}`;
		throw e;
	};
	return { stop, stuck };
}

/** In the page: how far its boot got, as one line for `stuck`. */
async function bootState() {
	const ms = (t) => (t ? `${Math.round(t)} ms` : 'not yet');
	const nav = performance.getEntriesByType('navigation')[0];
	const input = document.querySelector('.prompt-bar input');
	const prompt = !input
		? 'absent'
		: input.hasAttribute('data-starting')
			? 'starting'
			: input.checkVisibility()
				? 'ready'
				: 'ready, not visible';
	const locks = await navigator.locks?.query().catch(() => null);
	const named = (list) => (list ?? []).map((l) => l.name).join(', ') || 'none';
	return [
		`the page answers at ${ms(performance.now())}`,
		`its DOM loaded at ${ms(nav?.domContentLoadedEventEnd)}, its load at ${ms(nav?.loadEventEnd)}`,
		`shell ${document.querySelector('.shell') ? 'drawn' : 'absent'}`,
		`seam ${typeof window.datum?.run === 'function' ? 'installed' : 'absent'}`,
		`prompt ${prompt}`,
		...(document.querySelector('.damaged') ? ['the Damaged screen up'] : []),
		`locks held ${named(locks?.held)}, pending ${named(locks?.pending)}`
	].join(', ');
}

/**
 * `navigate`, then `ready` under `watchBoot`: every boot a helper starts — a
 * goto, a reload — fails naming what it waited on (da-11oeu: a reload's said
 * nothing). A navigation waits for its commit alone (`COMMIT`), never `load`,
 * which nothing here needs and `ready` waits past: WebKit once sat 30 s short
 * of `load` in a goto, a timeout that named nothing (da_kzf9y1hm).
 */
const COMMIT = { waitUntil: 'commit' };
async function boot(page, navigate) {
	const watch = watchBoot(page);
	await navigate().catch(watch.stuck);
	await ready(page).catch(watch.stuck);
	watch.stop();
}

/** Navigate to the day frame and wait until the database is open. */
async function open(page, query, origin = baseUrl()) {
	const errors = [];
	page.on('pageerror', (e) => errors.push(String(e)));
	await boot(page, () => page.goto(origin + '/' + query, COMMIT));
	await countRuns(page);
	// What the database's change counter reads as it opened — empty, on a
	// fresh context: `empty` has nothing to do until something writes.
	return app(page, errors, query, await changeCounter(page), await changeCounter(page, '_internal'));
}

/**
 * Count the commands in flight behind the seam, for `idle()`.
 *
 * Installed through `setRunner`, the seam's own extension point — the
 * same hook the wasm CLI arrives through and `spyOnRunner` chains onto —
 * and after `ready`, so the runner it delegates to has been imported.
 * Installed on every open rather than on first use: a count that starts
 * after a command has already begun is a count that reaches zero early.
 */
function countRuns(page) {
	return page.evaluate(() => {
		window.__datumInflight = 0;
		window.__datumStarted = 0;
		const previous = window.datum.setRunner((...args) => {
			window.__datumInflight += 1;
			window.__datumStarted += 1;
			return previous(...args).finally(() => (window.__datumInflight -= 1));
		});
	});
}

/**
 * Every command a tidy set off, run out: two frames for a pane that asks
 * one late — a restored `main`'s nowview does — then nothing in flight, so a
 * test that counts runs counts its own (da-6b3dj).
 */
export async function settled(app) {
	await app.page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
	await app.idle();
}

/** The database the page is on: `?db=`'s, or the default one (da-vk1x). */
const pageDb = (page) => page.evaluate(() => new URLSearchParams(location.search).get('db') || 'datum');

/**
 * Database `db`'s files gone from OPFS, under the worker's own lock: no
 * handle is open there (#lib/cli.ts), and the next command makes it anew.
 */
function removeDb(page, db) {
	return page.evaluate(
		async ([dir, db]) =>
			navigator.storage?.getDirectory &&
			navigator.locks.request('datum-cli-files', async () => {
				const files = await (await navigator.storage.getDirectory()).getDirectoryHandle(dir);
				for (const name of [`${db}.db`, `${db}.db-journal`]) await files.removeEntry(name).catch(() => {});
			}),
		[OPFS_DIR, db]
	);
}

/**
 * Database `db`'s file as bytes, kept in the page (`keep`), or those bytes
 * written back over it and its journal gone (`restore`) — under the
 * worker's own lock, as `removeDb`, so no handle is open there. A restore
 * with nothing kept — another database, a page navigated since, which took
 * the window with it, or a browser with no OPFS — writes nothing and says
 * false.
 */
function snapshotDb(page, db, restore) {
	return page.evaluate(
		async ([dir, db, restore]) =>
			// A browser with no OPFS keeps the database in memory, and has no file to keep.
			!!navigator.storage?.getDirectory &&
			navigator.locks.request('datum-cli-files', async () => {
				const files = await (await navigator.storage.getDirectory()).getDirectoryHandle(dir);
				// Made anew if a tap took it: the bytes written back are the database.
				const file = await files.getFileHandle(`${db}.db`, { create: true });
				window.__datumKept ??= {};
				if (!restore) return void (window.__datumKept[db] = await (await file.getFile()).arrayBuffer());
				if (!window.__datumKept[db]) return false;
				const out = await file.createWritable();
				await out.write(window.__datumKept[db]);
				await out.close();
				await files.removeEntry(`${db}.db-journal`).catch(() => {});
				return true;
			}),
		[OPFS_DIR, db, restore]
	);
}

/** The change counter of the page's database — or of `named` — read under the worker's own lock: 0 with no file, or no folder. */
export function changeCounter(page, named) {
	return page.evaluate(async ([dir, named]) => {
		const db = named ?? (new URLSearchParams(location.search).get('db') || 'datum');
		// A browser with no OPFS keeps the database in memory, and has no file to read.
		if (!navigator.storage?.getDirectory) return 0;
		return navigator.locks.request('datum-cli-files', async () => {
			// No folder either, where the worker was refused the files at boot and is in memory (da_99pz53xx).
			const bytes = await navigator.storage
				.getDirectory()
				.then((root) => root.getDirectoryHandle(dir))
				.then((files) => files.getFileHandle(`${db}.db`))
				.then((f) => f.getFile())
				.then((f) => f.slice(24, 28).arrayBuffer())
				.catch(() => new ArrayBuffer(0));
			return bytes.byteLength === 4 ? new DataView(bytes).getUint32(0) : 0;
		});
	}, [OPFS_DIR, named]);
}

export async function ready(page) {
	// A prompt says it is starting until `initDb()` resolves (it takes input
	// all the same, da-xlbte), so one that does not is the app's own
	// statement that the database is open. The bottom bar's
	// (da-0a5o): it is on every page, whatever layout is in front, though
	// hidden under one with no input bar (Home's, da_ny50xf4t).
	await page.locator('.prompt-bar input:not([data-starting])').waitFor({ state: 'attached' });
	// And the shell has filled the tree: the root bar names a tab.
	await page.locator('.root-bar [role="tab"]').first().waitFor();
	await page.waitForFunction(() => typeof window.datum?.run === 'function');
	// And the tree is the reader's own, not the one drawn before the CLI
	// answered (da-bhudz): the shell's boot is over, and so is a `/<name>`
	// door's, which mounts the tree only as it goes home — until then there
	// is no pane for the waits below to wait on (da-z6nsq).
	await page.evaluate(() => window.datum.shell.settledTree());
	// Every pane is a command that runs on mount (#lib/panes.ts) and shows
	// `…` until it answers. Waiting them out means a command a test runs
	// next is the next command the runner sees, not a race with the frame
	// still settling.
	await page.waitForFunction(() =>
		[...document.querySelectorAll('section.pane .body')].every(
			(body) => body.textContent.trim() !== '…'
		)
	);
	// And no pane still shows its copy from the last visit (da-bhudz,
	// Stale.svelte): a reload draws one over every pane until it answers.
	await page.waitForFunction(() => !document.querySelector('[data-stale]'));
}

/** No command in flight behind the seam. */
const quiet = (page) => page.waitForFunction(() => window.__datumInflight === 0);

/** `app.redraw()`, for a helper that holds the page alone. */
export async function redraw(page) {
	await quiet(page);
	const started = await page.evaluate((db) => {
		const n = window.__datumStarted;
		const channel = new BroadcastChannel('datum-db-changes');
		channel.postMessage({ from: 'test', dbs: [db] });
		channel.close();
		return n;
	}, await pageDb(page));
	await page.waitForFunction((n) => window.__datumStarted > n, started);
	await quiet(page);
}

function app(page, errors, query, clean, internal) {
	/** The layouts of the reader's own the last `wipe` deleted. */
	let wiped = [];
	/** The draft the last `redraft` drew `main` from, and `main`'s tab as it drew it. */
	let drafted = null;
	/** `main`'s tab as the shell holds it, as JSON. */
	const mainTab = () =>
		page.evaluate(() => JSON.stringify(window.datum.layout.current().root.tabs.find((t) => t.layout === 'main') ?? null));
	/** The screen the app opened on, which `home` puts back. */
	const viewport = page.viewportSize();
	/** The bar's pills and the time cursor gone, and the clock back where the app opened (da-ydao). */
	const unpoint = async () => {
		await self.idle();
		await self.clock?.reset();
		await page.evaluate(() => {
			window.datum.bar.setPills([]);
			window.datum.cursor.set(null);
		});
	};
	const self = {
		page,
		/** Uncaught errors the page threw, in order. */
		errors,

		/**
		 * The seam. One command in — and its stdin, if any — one RunResult out.
		 *
		 * The QUIET door (`window.datum.runQuiet`, da-6918), on purpose: a
		 * test uses this to seed and to read, and nothing on the page is to
		 * move because it did. A test about the page reacting drives the
		 * page — `submit`, `pressWidget` — and the console's own loud door
		 * (`window.datum.run`, which goes through `engine.press`) is what
		 * console.test.mjs asserts. Quiet also keeps `db backup -` /
		 * `db restore -` literal: the loud door hands a file command to the
		 * browser's dialog (#lib/dbio.ts), which is not what a test wants.
		 */
		run: (argv, stdin) => page.evaluate(([a, s]) => window.datum.runQuiet(a, s), [argv, stdin]),

		/** The seam's line form, split by the app's own `shellSplit`. Quiet, as `run` is. */
		runLine: (line) => page.evaluate((l) => window.datum.runQuietLine(l), line),

		/**
		 * What a test LOGGED, newest first: the CLI's `db backup -` rows
		 * without the TRACK documents that declare each field on its first
		 * use (da-c8mh), the spec entry that first use writes (da-lc26c),
		 * or an alias entry (da-b3752). Of the database `db` when it is
		 * named, the page's own otherwise.
		 * `allEntries` keeps those.
		 */
		entries: async (limit = 50, db) =>
			(await page.evaluate(([n, d]) => window.datum.entries(n, d), [Math.max(limit * 3, 50), db]))
				.filter((row) => row.extra_metadata?.track === undefined && !['spec', 'alias'].includes(row.field))
				.slice(0, limit),

		/** Every stored row, declarations included. */
		allEntries: (limit = 50) => page.evaluate((n) => window.datum.entries(n), limit),

		/**
		 * Declare `field` quietly, before the command a test is watching.
		 * A field's FIRST log declares it too, in its `following_state`
		 * (da-gvcen), so a test about a plain entry has to say the field
		 * already exists. It writes a spec and no row (da_d2hmrs7h).
		 */
		declare: async (field, verb = 'occur') => {
			const done = await page.evaluate(
				([f, v]) => window.datum.runQuiet(['track', f, '--verb', v]),
				[field, verb]
			);
			if (done.code !== 0) throw new Error(`track ${field} --verb ${verb}: ${done.stderr}`);
		},

		/**
		 * The tail listing as data: the CLI's rows with the colours it
		 * would paint them, and its painted columns. What the tail pane
		 * renders — so a test can hold what is on screen to what datum
		 * said, rather than to a colour written down here.
		 */
		tailRows: () => page.evaluate(() => window.datum.tailRows()),

		/**
		 * The beta note's sentence about the data (da-0a5o: the banner's
		 * text, in the settings widget under the version since da_ny50xf4t).
		 *
		 * The note reads the storage that actually opened, so this is the
		 * app's own on-screen claim about whether entries survive a reload.
		 * Opened if it is not, and left open: a poll reads it again.
		 */
		async bannerText() {
			const note = page.locator('section.pane[data-title="settings"] .about p:not(.stamp)');
			if ((await note.count()) === 0) await (await import('./layout.mjs')).settingsDoor(page);
			return note.innerText();
		},

		/**
		 * Type a line into the bottom bar and submit it, as a user does,
		 * and wait for it in the CLI widget's scrollback — the bar is the CLI widget's
		 * prompt (da-rfs9).
		 *
		 * A wait that runs out says what the page held then (da-5378u): one
		 * did on CI, after 1380 submits here under ten times the load all
		 * landed inside 1.3 s, so 30 s is a stuck page and not a slow one —
		 * and which way it is stuck is the next red's to say: the line still
		 * in the box, the bar's last run, what is in flight, and whether the
		 * echo was there after all.
		 */
		async submit(line) {
			// An echo not there before, not a higher count: a purge empties
			// the scrollback (da-3ni5m), and an entry is a new element.
			await page.evaluate(() => {
				document.querySelectorAll('.cli .echo').forEach((e) => (e.dataset.seen = ''));
				window.__submitLast = window.datum.bar.last();
			});
			const input = page.locator('.prompt-bar input');
			await input.fill(line);
			await input.press('Enter');
			const echoed = () => [...document.querySelectorAll('.cli .echo')].some((e) => !('seen' in e.dataset));
			await page.waitForFunction(echoed).catch(async (e) => {
				const seen = {
					echoed: await page.evaluate(echoed),
					...(await page.evaluate(() => {
						const last = window.datum.bar.last();
						return {
							box: document.querySelector('.prompt-bar input')?.value,
							inflight: window.__datumInflight,
							last: last === window.__submitLast ? 'unchanged' : { line: last?.line, code: last?.result.code, stderr: last?.result.stderr }
						};
					}))
				};
				throw new Error(`\`${line}\` drew no echo: ${JSON.stringify(seen)}`, { cause: e });
			});
		},

		/**
		 * Watch the bar's ghost from BEFORE a press, so a test reads the
		 * ghost it showed even when it is already gone (da-ehpe5): the
		 * ghost lives GHOST_MS from the press, and a loaded runner can take
		 * longer than that to land the press (1490ms seen), so a wait begun
		 * after it waits 30s for a ghost that came and went.
		 *
		 * Hands back `saw(line)`, which waits for a ghost reading `line`
		 * and answers every moment a ghost was in the page: its `line`, the
		 * `left` the pills were placed at beside it, the box's `value`, how
		 * many ghosts were up (`count`) — and `look`, what the ghost element
		 * was as it was INSERTED, read once per element (da-vp0qc): `nth`
		 * says which element, `shade` its colour beside the box's `typed`
		 * and `placeholder`, `animations` and `age` its fade, `fade` that
		 * fade's opacity sought to 350 and 700ms and its `total`, `echoes`
		 * the CLI widget's echo count then. Seeking puts the fade back where it
		 * was, in the same task, so nothing is drawn of it.
		 */
		async watchGhosts() {
			await page.evaluate(() => {
				window.__datumGhostWatch?.disconnect();
				const seen = (window.__datumGhosts = []);
				const looks = new WeakMap();
				let nth = 0;
				const lookOf = (ghost, input) => {
					const fades = ghost.getAnimations();
					const [fade] = fades;
					const look = {
						nth: ++nth,
						shade: getComputedStyle(ghost).color,
						typed: getComputedStyle(input).color,
						placeholder: getComputedStyle(input, '::placeholder').color,
						animations: fades.length,
						age: fade?.currentTime ?? 0,
						echoes: document.querySelectorAll('.cli .echo').length
					};
					if (fade?.currentTime != null) {
						const was = fade.currentTime;
						const at = (ms) => ((fade.currentTime = ms), Number(getComputedStyle(ghost).opacity));
						look.fade = { 350: at(350), 700: at(700), total: fade.effect.getComputedTiming().endTime };
						fade.currentTime = was;
					}
					return look;
				};
				window.__datumGhostWatch = new MutationObserver(() => {
					const ghost = document.querySelector('.prompt-bar .ghost');
					const input = document.querySelector('.prompt-bar input');
					if (!ghost) return;
					if (!looks.has(ghost)) looks.set(ghost, lookOf(ghost, input));
					seen.push({
						line: ghost.textContent,
						// Where the pills after the box start: the box is as wide as the
						// ghost it holds (da-0eqgg), and the pills follow it.
						left: parseFloat(input?.style.width),
						value: input?.value,
						count: document.querySelectorAll('.prompt-bar .ghost').length,
						look: looks.get(ghost)
					});
				});
				window.__datumGhostWatch.observe(document.body, {
					subtree: true,
					childList: true,
					characterData: true,
					attributeFilter: ['style']
				});
			});
			return (line) =>
				page
					.waitForFunction((l) => window.__datumGhosts.some((g) => g.line === l) && window.__datumGhosts, line)
					.then((h) => h.jsonValue());
		},

		/**
		 * Log `field` from the collect widget by `verb`: the verb pending on
		 * the line, and a tap on the field, which then runs at once (a bare
		 * tap only opens it, da-w6437).
		 */
		async pressWidget(field, verb = 'moment') {
			const before = await page.locator('.cli .echo').count();
			await page.locator('.prompt-bar input').fill(`${verb} `);
			await page.locator(`.bar button.widget[data-field="${field}"][data-act="run"]`).click();
			await page.waitForFunction(
				(n) => document.querySelectorAll('.cli .echo').length > n,
				before
			);
		},

		/** The CLI widget's echoed command lines, oldest first, `❯ ` stripped. */
		echoes: async () =>
			(await page.locator('.cli .echo').allInnerTexts()).map((t) =>
				t.replace(/^\s*❯\s*/, '').trim()
			),

		/**
		 * The CLI widget's rendered stdout/stderr blocks, oldest first.
		 *
		 * `pre`, because `pre` is what CliOutput renders. The selector read
		 * `output`, an element the app has never had, so this always
		 * answered `[]` — which nothing noticed, a helper that lies being
		 * silent until someone finally asks it something (da-b049).
		 */
		outputs: () => page.locator('.cli pre').allInnerTexts(),

		/**
		 * The CLI widget's rendered stdout blocks, oldest first.
		 *
		 * What a command PRINTED, without the progress a file command
		 * writes to stderr as it runs (da-h9vj). `outputs()` holds both
		 * streams, so for a `db restore` its last block is
		 * `restore: reading 3/3`, not the summary — the two are plain
		 * `pre` alike, since the error paint follows the exit code and a
		 * successful command's stderr is not an error (da-q15y).
		 */
		stdouts: () => page.locator('.cli pre[data-stream="stdout"]').allInnerTexts(),

		/**
		 * What one of the day frame's panes is showing, by its title.
		 *
		 * Each pane is one datum command rendered as text (#lib/panes.ts),
		 * so this is the command's own output as the reader sees it. A
		 * pane's title is its `data-title` (da-jdop): the h2 when it has one
		 * tab, the active tab's label when it has several — so a pane
		 * behind another tab is not "showing" anything, and is not found.
		 * The tabs behind it are mounted too (da-rjmg): the body read is
		 * the one in front.
		 */
		paneText: (title) =>
			page
				.locator(`section.pane[data-title="${title}"] > .content > .tab-body:not(.behind)`)
				.locator('.body')
				.innerText(),

		/**
		 * A pane's table, as the reader sees it: header words and cell text.
		 *
		 * The tail pane is an HTML `<table>` of the CLI's own cells
		 * (#lib/TailTable.svelte), so this is where a test reads what it
		 * shows. Cell text only — the colour is read separately, off the
		 * spans, because it is a different claim.
		 */
		paneTable: (title) =>
			page
				.locator(`section.pane[data-title="${title}"]`)
				.evaluate((pane) => ({
					headers: [...pane.querySelectorAll('thead th')].map((th) => th.textContent),
					keys: [...pane.querySelectorAll('thead th')].map((th) => th.dataset.key),
					rows: [...pane.querySelectorAll('tbody tr')].map((tr) =>
						[...tr.querySelectorAll('td')].map((td) => td.textContent)
					)
				})),

		/**
		 * The chip colours a pane's table cells are painted with, by column.
		 *
		 * One array per row — a cell can carry more than one chip, because
		 * the CLI's state cell is `[LEAD][state][TRAIL]` and each slot is
		 * its own painted block. Backgrounds only, in DOM order, as the
		 * browser reports them.
		 */
		paneCellColors: (title, key) =>
			page
				.locator(`section.pane[data-title="${title}"]`)
				.evaluate(
					(pane, column) =>
						[...pane.querySelectorAll(`tbody td[data-key="${column}"]`)].map((td) =>
							[...td.querySelectorAll('span')]
								.map((s) => getComputedStyle(s).backgroundColor)
								.filter((c) => c !== 'rgba(0, 0, 0, 0)')
						),
					key
				),

		/**
		 * The SVG a pane is showing, as its markup.
		 *
		 * The visual panes' stdout is an SVG document, which CliOutput
		 * draws inline (da-s5da) — so this is the string `run(argv)`
		 * returned, read back off the screen as the page holds it.
		 *
		 * The last picture in the pane: the day strip stacks the days
		 * before today above it, as many as its box holds (da-zb0d), and
		 * today's band is the one under them all. nowview has one.
		 */
		async paneSvg(title) {
			return page
				.locator(`section.pane[data-title="${title}"]`)
				.locator('svg.svg')
				.last()
				.evaluate((svg) => svg.outerHTML);
		},

		/**
		 * Open a second tab of the app, in the SAME browser context.
		 *
		 * The same context is the whole point: one origin is one OPFS, so
		 * two pages here contend for the single-writer SAH pool exactly as
		 * two real tabs do. Two *contexts* get separate storage and would
		 * never reproduce it (da-60ww).
		 *
		 * `on` is its query, this tab's unless said — `'?db=other'` for the
		 * second tab of another database (da-vk1x), which is the same origin
		 * and so the same OPFS, one file along.
		 */
		async newTab(on = query) {
			return open(await page.context().newPage(), on);
		},

		/**
		 * Every layout this device kept, gone (da-xamd): the reader's saved
		 * layouts and every `datum.layout.*` key, the open list included.
		 *
		 * The page in front of you is NOT rebuilt, which is the point: a test
		 * that is about to NAVIGATE gets its fresh world for nothing, since
		 * the navigation builds the page from what is left — and a rebuild
		 * here would be one day frame drawn for no one. A test that stays on
		 * this page wants `solo`.
		 *
		 * THE INVARIANT, because the deletion goes behind a page that is
		 * still alive: nothing may run a shell act between this and the next
		 * navigation. The open list is written by `settle` on every change to
		 * the tree, so one act in that window would put the stale list back
		 * over the world just wiped. `solo` and `room` are safe by settling
		 * it again on purpose (`settleRoot`); a caller of `wipe` alone must
		 * navigate next.
		 */
		async wipe() {
			// All but which device this is: a boot decides that once (`device`, shell.ts), and
			// this is no boot. The frames' acts asked it again as they were drawn, and as
			// `$derived`s they ask only when a menu reads them (da-g9qi2).
			// The session's options go from the page's copy too (da-fxco2): only its stored one
			// gone, the last test's options stood here until a write read the wiped copy back.
			await page.evaluate(() => {
				window.datum.layout.forgetSession();
				for (const key of Object.keys(localStorage))
					if (key.startsWith('datum.layout.') && key !== 'datum.layout.device.v1') localStorage.removeItem(key);
			});
			// The reader's saves, and their HISTORY with them — a delete
			// leaves a save's versions behind, which a layout saved again
			// under the name would list: `_internal` holds the saves alone and
			// nothing caches them (#lib/layout/store.ts), so its file goes, as
			// `empty` takes the page's database. Only if something was saved
			// since the last wipe, by the same witness `empty` reads; the
			// listing after makes it anew, so the counter it leaves is one no
			// read moves.
			wiped = [];
			if ((await changeCounter(page, '_internal')) === internal) return self;
			wiped = await page.evaluate(async () =>
				(await window.datum.layouts.listLayouts()).filter((l) => l.source === 'user').map((l) => l.name)
			);
			await removeDb(page, '_internal');
			await page.evaluate(() => window.datum.layouts.listLayouts());
			internal = await changeCounter(page, '_internal');
			return self;
		},

		/**
		 * `wipe`, and the page in front of you back to `main` alone, as it
		 * came: every other root tab closed and `main` itself restored if the
		 * test before it left a mark.
		 *
		 * At most ONE frame is drawn — the tabs are closed before the saves
		 * are dropped, and `main` is put back while it is behind another tab
		 * wherever it can be.
		 *
		 * `{ keepDb: true }` leaves the database as it is, for a test that
		 * put the layout back and knows its data is still what it seeded.
		 */
		async solo(draft, { keepDb = false } = {}) {
			await self.home();
			await page.evaluate(async () => {
				const { layout, shell } = window.datum;
				const tabs = () => layout.current().root.tabs;
				for (let i = tabs().length - 1; i >= 0; i--) if (tabs()[i].layout !== 'main') shell.close(i);
			});
			await self.wipe();
			await self.normal();
			// A draft rebuilds `main` whole, so what it was left as is moot.
			if (draft === undefined) await self.restoreMain();
			await self.settleRoot();
			// `main` still the tab the same draft drew is not drawn again
			// (da-m1m9a): the draft goes back where `wipe` took it from, so a
			// reload still opens it.
			if (draft !== undefined && drafted?.draft === draft && drafted.tab === (await mainTab()))
				await page.evaluate((json) => localStorage.setItem('datum.layout.draft.v1.main', json), draft);
			else if (draft !== undefined) await self.redraft(draft);
			if (!keepDb) await self.empty();
			await ready(page);
			await settled(self);
			return self;
		},

		/**
		 * The page out of layout mode (da-vvcxc), keeping what the test
		 * changed for `wipe` and `restoreMain` to put back: the mode is the
		 * page's, so a test that entered it would otherwise hand it on.
		 */
		async normal() {
			await page.evaluate(() => window.datum.mode.accept());
			// The brand's database picker (da_mrpfl0fl) shut, so the tabs are back: by the brand, since a picker sliding
			// out (da_2gz885lm) is still drawn, and a press then would open it again.
			if ((await page.locator('.root-bar .brand').getAttribute('aria-expanded')) === 'true') await page.locator('.root-bar .brand').click();
			await page.locator('.root-bar .dbs').waitFor({ state: 'detached' });
			return self;
		},

		/**
		 * `main` opened again from a DRAFT (`draft` in `support/layout.mjs`,
		 * a `Layout` as JSON), as a device that had it stored opens it
		 * (da-6b3dj) — what an init script writing the draft before the page
		 * loads gives `withApp`, on a page that is already up.
		 *
		 * Through the shell's own door: with `main` closed behind a scratch
		 * preview, the draft is written where boot reads it and
		 * `shell.open('main')` builds the tab from it exactly as boot does,
		 * in the scratch tab's place. `solo` puts `main` back after the test.
		 */
		async redraft(json) {
			await page.evaluate(async () => {
				const { layout, shell } = window.datum;
				const at = (name) => layout.current().root.tabs.findIndex((t) => t.layout === name);
				// Seeded from `input`, which runs nothing: `main` is not drawn twice.
				await shell.openPreview('__redraft', 'input');
				shell.close(at('main'));
			});
			// Emptied now, while only the scratch tab is drawn: the draft's
			// panes then draw once, on the empty database.
			await self.empty();
			await page.evaluate(async (json) => {
				const { layout, shell } = window.datum;
				const at = (name) => layout.current().root.tabs.findIndex((t) => t.layout === name);
				localStorage.setItem('datum.layout.draft.v1.main', json);
				// In the scratch tab's place, the bar's temporary one (da_t8tn2xum), and then kept.
				if (!(await shell.open('main'))) throw new Error('main did not open from its draft');
				await shell.placeTab(layout.current().root.tabs[at('main')].id, 0);
			}, json);
			await ready(page);
			drafted = { draft: json, tab: await mainTab() };
			return self;
		},

		/**
		 * The page's database EMPTIED, and every pane re-drawn from it
		 * (da-6b3dj): what a fresh context gave a test, without a boot.
		 *
		 * The worker opens its files per burst and gives them back under the
		 * `datum-cli-files` Web Lock (#lib/cli.ts), so under that lock no
		 * handle is open and the file can go; the next command makes an
		 * empty one, as on a first visit. The panes hear it the way they
		 * hear another tab's write — the change channel (#lib/changes.ts) —
		 * and this waits for that refresh to start and then to finish.
		 *
		 * Only if something WROTE since it was last empty — or opened: SQLite
		 * bumps its header's change counter (offset 24) on every write, the
		 * same witness `cli.ts` announces changes by, so a counter that has
		 * not moved is a database that is still empty and costs nothing.
		 * `_internal` stays: its layouts are `wipe`'s. The bar's pills and
		 * the time cursor go too, and the clock goes back to where the app
		 * opened (da-ydao); the CLI widget's scrollback does NOT, so a test reads
		 * its own commands from the end.
		 */
		async empty() {
			await unpoint();
			if ((await changeCounter(page)) === clean) return self;
			await removeDb(page, await pageDb(page));
			await self.redraw();
			clean = await changeCounter(page);
			return self;
		},

		/**
		 * The page's database as it now is, kept for `restore` (da-vop9n).
		 *
		 * The file's own bytes rather than a `db backup -`: the undo trail
		 * (`undo_actions`) is a table in the same file and a backup carries
		 * none of it, so `undo` after a restore undoes what it would have.
		 */
		async keep() {
			await self.idle();
			await snapshotDb(page, await pageDb(page), false);
			return self;
		},

		/**
		 * The database back to what `keep` took, byte for byte, and every
		 * pane re-drawn from it: what `empty` and a seed again give, for one
		 * file written. The pills, the cursor and the clock go back as `empty`
		 * takes them. False, with the database untouched, if this page has
		 * kept nothing of it.
		 */
		async restore() {
			await unpoint();
			if (!(await snapshotDb(page, await pageDb(page), true))) return false;
			await self.redraw();
			return true;
		},

		/**
		 * Every pane re-drawn from the page's database as it now is, without
		 * a boot (da-s4i98): for a test that seeded through the QUIET door,
		 * which moves nothing, and wants the panes to show what it stored.
		 *
		 * Announced on the change channel (#lib/changes.ts) as another tab's
		 * write is, which the page answers as it answers a command of its own
		 * — the epoch bumped and the widget bar rebuilt — so the panes draw
		 * what a reload would have drawn them, on a page that keeps its
		 * compiled wasm. Waits for that refresh to start and then to finish.
		 */
		async redraw() {
			await redraw(page);
			return self;
		},

		/**
		 * Back to `/`, if the test before left the app somewhere else — a
		 * notice page (`/nothing`) draws no tree at all.
		 *
		 * The QUERY is kept, because `?db=<name>` is the page's whole state
		 * (da-vk1x) and a navigation that drops it is a navigation into
		 * another database.
		 *
		 * The screen back to the size the app opened on, the pointer at its
		 * corner, the page's errors forgotten, any modal closed and the bar's
		 * line empty, for a shared app's next test
		 * (da-6b3dj).
		 *
		 * And no menu left open over it (da-b7sfp): a pointerdown on the
		 * page's own body is a reader tapping nothing, which closes every
		 * menu (PaneMenu's window listener) and hover card (`away` in
		 * hover.ts) wherever the focus is — a test that ends with the Bar
		 * submenu open handed the next one a menu it never opened.
		 */
		async home() {
			// What a test before may have changed of the page itself: the
			// screen it was resized to, and the errors it has already read.
			if (JSON.stringify(page.viewportSize()) !== JSON.stringify(viewport)) await page.setViewportSize(viewport);
			errors.length = 0;
			// And the pointer off whatever the last test left it hovering.
			await page.mouse.move(0, 0);
			const url = new URL(page.url());
			if (url.pathname !== '/') await self.goto('/' + url.search);
			// A test that went round `goto` — a bare `page.reload()` — left a
			// document with no count behind the seam, and `idle` would wait on it.
			if (await page.evaluate(() => window.__datumInflight === undefined)) await countRuns(page);
			// The last test's pills gone before a room mounts: one that mounted
			// on them followed them and flew back as `empty` dropped them, and
			// could be handed to the test mid-fly (da-puz9x).
			await unpoint();
			// Open again after it only where the test's lever opens it at boot (`withBar`).
			const open = await page.evaluate(() => localStorage.getItem('datum.test.barOpen') === '1');
			await page.evaluate(() => document.body.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true })));
			await page.waitForFunction(() => !document.querySelector('[role="menu"]'));
			// That press closes the bar's output too (da_u6ng35af): open again as the test began.
			if (open && (await page.locator('.prompt-bar input').isVisible())) {
				await (await import('./bar.mjs')).unfold(page);
			}
			// A modal left open (the Track form, the `+N` sheet) takes every
			// pointer on the page: closed as a reader closes one, with Escape.
			for (let i = 0; i < 3 && (await page.locator('dialog[open]').count()) > 0; i++) await page.keyboard.press('Escape');
			// The setup sheet is no modal (da-njt0f): with the focus in the bar, Escape is the bar's, so its ×.
			for (const close of await page.locator('dialog.sheet[open] > .sheet-head > button.close').all()) await close.click();
			await page.waitForFunction(() => !document.querySelector('dialog[open]'));
			// No commands bar left drilled or held: it outlives its widget now,
			// as the line does (da-ria1a), so it is backed out as a reader would.
			const back = page.locator('.bar.commands button[data-back]');
			while ((await back.count()) > 0) await back.first().click();
			// And the bar's line empty: what a test left typed there filters
			// the collect widget for the next one (#lib/bar.ts's `text`).
			const line = page.locator('.prompt-bar input');
			if ((await line.inputValue()) !== '') await line.fill('');
			await line.blur();
			return self;
		},

		/**
		 * Write the open list out again: `wipe` took it with everything else,
		 * and a test that stays on this page wants the device to say what is
		 * actually open. An identity `apply` is the shell's own settle.
		 */
		async settleRoot() {
			await page.evaluate(() => window.datum.layout.apply((l) => l));
			return self;
		},

		/** `main` back to the tree it ships with, if something moved it. Draws nothing on its own. */
		async restoreMain() {
			await page.evaluate(async (saved) => {
				const { layout, shell } = window.datum;
				const day = layout.current().root.tabs.find((t) => t.layout === 'main');
				// A test that SAVED `main` left it drawn from a save `wipe` has
				// just deleted, and a tab that matches its save is not modified
				// — so nothing below would move it (da-6b3dj). The reset makes
				// it differ from that stale baseline; the restore then goes to
				// what `main` means now, the shipped tree.
				if (day && saved) await shell.resetLayout(day.id);
				// Svelte's `get`, by hand: a store calls a new subscriber at
				// once with the value it holds, and `subscribe` hands back the
				// unsubscriber — named here rather than invoked on the same
				// line, which three reviews in a row read as a leak.
				let dirty = false;
				const stop = shell.modified.subscribe((m) => (dirty = !!day && m.has(day.id)));
				stop();
				if (dirty) await shell.restore(day.id);
				// Which tab a pane has open is no edit (da_gx4w2m32), so `modified`
				// does not see it: a pane left on another tab is put back by a reset.
				else if (day) {
					const open = (l) => {
						const ids = {};
						JSON.stringify(l, (_, v) => (v && Array.isArray(v.tabs) && v.id ? ((ids[v.id] = v.active ?? 0), v) : v));
						return ids;
					};
					const now = open(shell.extract(day));
					const shipped = open(shell.shippedTree('main'));
					if (Object.keys(now).some((id) => id in shipped && now[id] !== shipped[id])) await shell.resetLayout(day.id);
				}
			}, wiped.includes('main'));
			return self;
		},

		/**
		 * A ROOM of this test's own in a shared app (da-xamd): `main`'s tree
		 * as a PREVIEW tab called `name`, written nowhere, on a fresh world.
		 *
		 * Whatever the test does in here — split it, drag it, lock it, save
		 * it under its own name — is the room's and not `main`'s, and a
		 * preview leaves no trace at all unless the test asks for one.
		 *
		 * The room is opened FIRST and the world tidied behind it, so ONE
		 * day frame is drawn: the room's. Closing the last test's tabs first
		 * would draw `main` on the way past, which is the whole cost of a
		 * boot again. Closing them AFTER draws nothing: every one of them is
		 * behind the room by then, the renderer draws the active tab alone,
		 * and the tab in front is the same object throughout — `closeTab`
		 * moves the active INDEX when it removes a tab before it, never the
		 * tab, and the strip is keyed by tab id, so nothing remounts.
		 *
		 * A room's panes carry the room's name: the tree is `main`'s inlined
		 * a SECOND time, so `inline` re-mints the ids it already has as
		 * `<id>@<room>` (shell.ts). `inRoom` in `support/layout.mjs` names one.
		 */
		async room(name) {
			await self.home();
			// The route's own door (`routes/[name]/+page.svelte`), called
			// where the route calls it. Not `goto`: a real navigation is a
			// whole boot again — a fresh wasm compile and every pane's first
			// command — which is the cost a shared app is here to avoid.
			// That the URL reaches this is `preview.test.mjs`'s to say.
			//
			// The seed is what `main` RESOLVES to, and a save shadows the
			// shipped tree: so if the test before saved anything, the world is
			// tidied first (da-x92rt) — at the cost, in that case alone, of a
			// frame of `main` put back.
			if ((await changeCounter(page, '_internal')) !== internal) {
				await self.wipe();
				await self.normal();
				await self.restoreMain();
			}
			const missing = await page.evaluate((n) => window.datum.shell.openPreview(n, 'main'), name);
			if (missing !== null) throw new Error(`a room seeded from a layout that is nothing: ${missing}`);
			await page.evaluate(async (keep) => {
				const { layout, shell } = window.datum;
				const tabs = () => layout.current().root.tabs;
				for (let i = tabs().length - 1; i >= 0; i--) {
					const held = tabs()[i].layout;
					if (held !== 'main' && held !== keep) shell.close(i);
				}
			}, name);
			await self.wipe();
			await self.normal();
			await self.restoreMain();
			await self.settleRoot();
			await self.empty();
			await ready(page);
			await settled(self);
			return name;
		},

		/**
		 * Navigate this tab to `path` — `/`, `/input` — and wait for it to
		 * come up. A `/<name>` opens that tab and then the page is `/`
		 * again, or a notice for a name that is nothing (da-0a5o); either
		 * is waited for, so the tab is open by the time this returns.
		 */
		async goto(path) {
			await boot(page, () => page.goto(new URL(path, page.url()).href, COMMIT));
			await page.waitForFunction(() => location.pathname === '/' || !!document.querySelector('main .notice'));
			// A new document: `idle` counts through the runner installed here.
			await countRuns(page);
		},

		/** Reload the page and wait for the app to come back up. */
		async reload() {
			await boot(page, () => page.reload(COMMIT));
			await countRuns(page);
		},

		/**
		 * A load the page starts itself (a click that leaves for another site and
		 * comes back at `url`), waited for as a reload is: a return whose boot
		 * sticks names what it waited on, where a poll saw only a page with no seam.
		 */
		async returns(url, act) {
			await boot(page, () => Promise.all([page.waitForURL(url, COMMIT), act()]));
			await countRuns(page);
		},

		/**
		 * Bring `collect` to the front, and wait for its panes: the page a
		 * first visit has behind `welcome` (da-u7vz8) — which every load is
		 * for a browser that blocks the store.
		 */
		async toCollect() {
			await page.evaluate(() => window.datum.shell.open('collect'));
			await ready(page);
			await self.idle();
		},

		/**
		 * Wait until no command is in flight behind the seam.
		 *
		 * A submit bumps the frame's epoch, and every pane re-runs its
		 * command on it — the strip one per picture it holds — behind one
		 * database lock, so how long the frame takes to settle grows with
		 * how much of it is drawn. Counting the runs through the seam's own
		 * extension point (as `spyOnRunner` does) is exact where a quiet
		 * DOM is a guess: the runs have all started by the time `submit`
		 * returns, because the CLI widget renders its echo and only then says
		 * `ran`, and a pane's screen is a microtask behind its result —
		 * so a poll that sees zero sees every pane drawn.
		 */
		idle: () => quiet(page),

		/**
		 * Record every argv the active runner is handed, then delegate.
		 *
		 * Uses `setRunner`, the seam's own extension point — the same hook
		 * the wasm CLI arrives through — so the spy sees exactly what the
		 * implementation sees and nothing has to be mocked.

		 *
		 * A pane's STANDBY (CliPane's, run under a `…:standby` key: the
		 * nowview's picture on now, kept drawn while panned away, da-y6jzs)
		 * goes to `__datumStandby` instead: it is no picture the pane asked
		 * to show, and a test reading the last nowview asked as the window's
		 * would read it.
		 *
		 * The page's own `follow-zone`, asked once as it loads (`followZone`,
		 * #lib/layout/engine.ts), is no one's: it waits for the tree, `ready`
		 * and three frames, so a loaded runner starts it after a test's first
		 * `idle()`, and it read as the line typed (da_adxt33cs). Nor is the
		 * first read of the layouts the chooser holds (`holdSaves`,
		 * #lib/layout/chooser.ts), which waits for the same: a pane's read of
		 * them before a write here has answered. After one, it is seen.
		 */
		async spyOnRunner() {
			await page.evaluate(async () => {
				// `setRunner` hands back the runner it replaced, and the seam
				// imports its default runner lazily on first use — so something
				// has to have run before there is anything to delegate to.
				// Quiet: priming the runner is not a command the page should
				// show, and the spy is to see the test's commands, not this one's
				// refresh.
				window.__datumSeen = [];
				// Once a page: a shared app's next test asks again, and a
				// second spy over the first would record every argv twice.
				if (window.__datumSpied) return;
				window.__datumSpied = true;
				await window.datum.runQuiet(['tail']);
				window.__datumSeen = [];
				window.__datumStandby = [];
				let wrote = false;
				const previous = window.datum.setRunner(async (argv, ...rest) => {
					const pane = rest[5];
					const loads = argv[0] === 'follow-zone' || (pane && !wrote && /(^| )tail layout /.test(argv.join(' ')));
					if (!loads) (String(rest[2]).endsWith(':standby') ? window.__datumStandby : window.__datumSeen).push(argv);
					const result = await previous(argv, ...rest);
					if (!pane && result.changed?.length) wrote = true;
					return result;
				});
			});
			return () => page.evaluate(() => window.__datumSeen);
		}
	};
	return self;
}
