// The page before the CLI's first answer (da-bhudz).
//
// vividn, 2026-10-07, on live after a deploy: «it is still blank for me even
// after a minute of waiting … like none of the tabs are even there in header
// bar». Nothing of the shell drew before the CLI answered — and the first
// open after a deploy that bumps the schema upgrades the database inside
// whichever command opens it first, a minute on a big history.
//
// So the CLI is made slow here, not the database big: the worker holds every
// answer it gives for HOLD ms after the page's first request — or after an
// upgrade begins — and the page is timed from its navigation, frame by frame. What runs is the real CLI on
// real OPFS; only the answers wait.

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { inWorker, startApp, stopApp, withApp } from './support/app.mjs';
import { until } from './support/until.mjs';
import { OPFS_DIR } from '../src/lib/databases.ts';
import { LAYOUT_VERSION } from '../src/lib/layout/types.ts';

const HOLD = 3000;

/**
 * Every answer the worker gives held for HOLD ms from `from` — the page's
 * first request, or the moment a schema upgrade begins, which is a slow
 * upgrade as the page sees it. Its notices are not held.
 */
const held = (from) => `
	const post = self.postMessage.bind(self);
	let until = null;
	const queue = [];
	const start = () => (until ??= performance.now() + ${HOLD});
	${from === 'request' ? "self.addEventListener('message', start);" : ''}
	self.postMessage = (message) => {
		if (message && 'notice' in message) {
			if (message.notice === 'upgrading') start();
			return post(message);
		}
		if (!queue.length && !(performance.now() < until)) return post(message);
		if (!queue.length) setTimeout(() => queue.splice(0).forEach((m) => post(m)), until - performance.now());
		queue.push(message);
	};
`;

/** When things first showed, from the navigation: a frame-by-frame watch, kept on `window.__marks`. */
const watch = (context) =>
	context.addInitScript(() => {
		const marks = (window.__marks = { said: [] });
		// When the upgrade was over: the first command's answer after its notice, heard before the app hears it.
		window.Worker = class extends Worker {
			constructor(...args) {
				super(...args);
				let upgrading = false;
				this.addEventListener('message', ({ data }) => {
					if (data.notice === 'upgrading') upgrading = true;
					else if (upgrading && data.cli) marks.over ??= performance.now();
				});
			}
		};
		// The copies of the last visit are in closed shadow roots: kept here as they are made.
		const roots = [];
		const attach = Element.prototype.attachShadow;
		Element.prototype.attachShadow = function (init) {
			const root = attach.call(this, init);
			roots.push(root);
			return root;
		};
		/** How bright `el` is drawn: its opacity times every ancestor's, across a shadow root to its host. */
		const shown = (el) => {
			let o = 1;
			for (; el; el = el.parentElement ?? el.getRootNode().host) o *= Number(getComputedStyle(el).opacity);
			return o;
		};
		const tick = () => {
			const now = performance.now();
			const seen = (key, selector) => marks[key] === undefined && document.querySelector(selector) && (marks[key] = now);
			seen('tab', '.root-bar [role="tab"]');
			seen('pane', 'section.pane');
			seen('prompt', '.prompt-bar input:not([data-starting])');
			if (marks.pane !== undefined && marks.stale === undefined) marks.stale = document.querySelectorAll('[data-stale]').length;
			const copies = roots.flatMap((root) => [...root.querySelectorAll('.stale-copy')]);
			if (marks.copyShown === undefined && copies.length) marks.copyShown = Math.min(...copies.map(shown));
			const line = document.querySelector('.waiting')?.textContent.replace(/\s+/g, ' ').trim();
			if (line) marks.said.push([now, line]);
			if (marks.said.length && !line && marks.quiet === undefined) marks.quiet = now;
			if (now < 30000) requestAnimationFrame(tick);
		};
		tick();
	});

const marksOf = (page) => page.evaluate(() => window.__marks);

/** How long the worker hears nothing from its start, in the tests of input before the CLI is ready. */
const LATE = 6000;

/**
 * The worker's first listener: a message before LATE ms goes no further, and
 * is dispatched again, in order, then. So every command, the boot's own
 * `open` first, runs only then.
 */
const late = `
		const until = performance.now() + ${LATE};
		let queue = [];
		let again = false;
		self.addEventListener('message', (e) => {
			if (again || performance.now() >= until) return;
			e.stopImmediatePropagation();
			if (!queue.length)
				setTimeout(() => {
					again = true;
					for (const data of queue) self.dispatchEvent(new MessageEvent('message', { data }));
					[queue, again] = [[], false];
				}, until - performance.now());
			queue.push(e.data);
		});
	`;

/** The closed shadow roots the copies of the last visit are drawn in, kept on `window.__roots` as they are made. */
const keepRoots = () => {
	const roots = (window.__roots = []);
	const attach = Element.prototype.attachShadow;
	Element.prototype.attachShadow = function (init) {
		const root = attach.call(this, init);
		roots.push(root);
		return root;
	};
};

before(startApp);
after(stopApp);

describe('before the CLI answers', () => {
	test('the shell draws at once, and says what it is waiting for', async () => {
		await withApp(
			async (app) => {
				const marks = await marksOf(app.page);
				// Drawn while the worker still held every answer: the prompt
				// enables on the first one.
				assert.ok(marks.tab < marks.prompt, `tabs at ${marks.tab} ms, the first answer at ${marks.prompt}`);
				assert.ok(marks.pane < marks.prompt, `panes at ${marks.pane} ms, the first answer at ${marks.prompt}`);
				assert.ok(marks.prompt >= HOLD, `the first answer at ${marks.prompt} ms: the hold did not hold`);
				console.log(`# tabs +${Math.round(marks.tab)} ms, panes +${Math.round(marks.pane)} ms, first answer +${Math.round(marks.prompt)} ms`);
				// Said after a second, counting, and gone with the answer.
				const [at, line] = marks.said[0];
				assert.ok(at >= 1000 && at < marks.prompt, `said at ${at} ms`);
				// Its first word says which wait; its last, the seconds.
				assert.match(line, /^Opening\b.* 1 s$/);
				// Counting, never ahead of the clock, and through the hold. No
				// upper bound: how long past the hold the answer takes is the
				// CLI's latency, which a loaded runner stretches («4 s» on CI,
				// da-xldfb). The count trails its clock by up to a 250 ms tick,
				// so at the hold's end it reads at least one second less.
				const counts = marks.said.map(([at, said]) => {
					const n = Number(said.match(/^Opening\b.* (\d+) s$/)?.[1]);
					assert.ok(n <= at / 1000, `«${said}» at ${at} ms`);
					return n;
				});
				assert.ok(counts.every((n, i) => !i || n >= counts[i - 1]), counts.join(' '));
				assert.ok(counts.at(-1) >= HOLD / 1000 - 1, `the count stopped at ${counts.at(-1)} s`);
				// Through the hold, and gone after it: the prompt's own `help --json`
				// is sent only once `open` answers, so it may enable well after.
				assert.ok(marks.quiet !== undefined, 'the line outlived the wait');
				assert.ok(marks.quiet >= HOLD, `the line went at ${marks.quiet} ms, inside the hold`);
			},
			{ prepare: async (context) => (await inWorker(held('request'))(context), await watch(context)) }
		);
	});

	// vremya on #506: with the copy never drawn, every test above still
	// passed. A copy of the last visit, its first tab renamed, tells it from
	// the provisional tree.
	for (const [version, drawn] of [[LAYOUT_VERSION, true], [LAYOUT_VERSION + 1, false]]) {
		test(`a copy of the last visit at version ${version} is ${drawn ? '' : 'not '}what draws first`, async () => {
			await withApp(async (app) => {
				const key = await app.page.evaluate(() => Object.keys(localStorage).find((k) => k.startsWith('datum.layout.shell.v1.')));
				await app.page.evaluate(
					([key, version]) => {
						const copy = JSON.parse(localStorage.getItem(key));
						localStorage.setItem(key, JSON.stringify({ ...copy, version, root: { ...copy.root, tabs: copy.root.tabs.map((t, i) => (i ? t : { ...t, layout: 'from-the-copy' })) } }));
					},
					[key, version]
				);
				await inWorker(held('request'))(app.page.context());
				await watch(app.page.context());
				await app.page.context().addInitScript(() => {
					const tick = () => {
						if ([...document.querySelectorAll('.root-bar [role="tab"]')].some((t) => t.textContent.includes('from-the-copy')))
							return (window.__marks.copy = performance.now());
						if (performance.now() < 30000) requestAnimationFrame(tick);
					};
					tick();
				});
				await app.reload();
				const marks = await marksOf(app.page);
				assert.ok(marks.prompt >= HOLD, `the first answer at ${marks.prompt} ms: the hold did not hold`);
				if (drawn) assert.ok(marks.copy < marks.prompt, `the copy's tab at ${marks.copy} ms, the first answer at ${marks.prompt}`);
				else assert.equal(marks.copy, undefined, 'a copy of another version was drawn');
				assert.ok(marks.tab < marks.prompt, `tabs at ${marks.tab} ms, the first answer at ${marks.prompt}`);
				// The real pass writes a copy of its own, at this version.
				const copy = await app.page.evaluate((key) => JSON.parse(localStorage.getItem(key)), key);
				assert.equal(copy.version, LAYOUT_VERSION);
				assert.ok(!JSON.stringify(copy).includes('from-the-copy'), 'the old copy was kept');
			});
		});
	}

	test('a change made to the early tree outlives the boot, and is written down', async () => {
		await withApp(
			async (app) => {
				const early = await app.page.evaluate(() => window.__early);
				assert.ok(early < 3000, `changed at ${early} ms, after the boot`);
				const settings = await app.page.evaluate(() => {
					const find = (pane) => pane.tabs.flatMap((t) => (t.content.kind ? [t.content] : t.content.children.flatMap(find)));
					return find(window.datum.layout.current().root).find((w) => w.id === 'tail-widget').settings;
				});
				assert.equal(settings.early, true, 'the boot dropped the change');
				assert.match(await app.page.evaluate(() => localStorage.getItem('datum.layout.draft.v1.main') ?? ''), /"early":true/);
			},
			{
				prepare: async (context) => {
					await inWorker(held('request'))(context);
					// While every answer is held: a setting on the tail, through `apply`.
					await context.addInitScript(() => {
						const set = (pane) => ({
							...pane,
							tabs: pane.tabs.map((t) => ({
								...t,
								content: t.content.id === 'tail-widget'
									? { ...t.content, settings: { ...t.content.settings, early: true } }
									: t.content.children ? { ...t.content, children: t.content.children.map(set) } : t.content
							}))
						});
						const tick = () => {
							if (!window.datum?.layout || !document.querySelector('[data-title="tail"]')) return requestAnimationFrame(tick);
							window.datum.layout.apply((l) => ({ ...l, root: set(l.root) }));
							window.__early = performance.now();
						};
						tick();
					});
				}
			}
		);
	});

	test('a schema upgrade says so until it is over, then the panes are its answers', async () => {
		await withApp(
			async (app) => {
				await app.run(['occur', 'coffee']);
				await previousSchema(app.page);
				await app.reload();
				const marks = await marksOf(app.page);
				// Whatever was said before the upgrade began, the upgrade is what
				// was said from then until it was over. The bar may wait on another
				// answer after it, and the line then says «Opening» again; and on a
				// loaded runner the count passes 9 s (da_uupgrbqt).
				const lines = marks.said.map(([, line]) => line);
				const from = lines.findIndex((line) => line.startsWith('Upgrading'));
				assert.ok(from >= 0, `the upgrade was never named: ${lines.join(' | ')}`);
				assert.ok(
					marks.said.slice(from).every(([at, line]) => (at < marks.over ? /^Upgrading\b.* \d+ s$/ : /^Opening\b.* \d+ s$/).test(line)),
					`over at ${marks.over} ms: ${marks.said.map(([at, line]) => `${at} ${line}`).join(' | ')}`
				);
				assert.ok(marks.quiet !== undefined, 'the line stayed after the upgrade');
				const status = await app.run(['db', 'migrate', 'status']);
				// Its first two lines: the schema version, then the binary's target.
				const [current, target] = status.stdout.split('\n').slice(0, 2).map((line) => line.match(/v(\d+)/)?.[1]);
				assert.ok(current !== undefined && current === target, status.stdout);
				assert.equal((await app.run(['tail', '-n', '1'])).stdout.includes('coffee'), true);
			},
			{ prepare: async (context) => (await inWorker(held('upgrade'))(context), await watch(context)) }
		);
	});

	// da_c0irki57: a refold for a new fold rule runs after each command,
	// quietly, so the page never says it waits on one, and goes on from its
	// mark at the next.
	test('a refold on open is quiet and waits for no command', async () => {
		await withApp(
			async (app) => {
				await app.run(['occur', 'coffee']);
				await edited(app.page, "UPDATE _meta SET value = '0' WHERE key = 'fold_rule'");
				await app.reload();
				const lines = (await marksOf(app.page)).said.map(([, line]) => line);
				assert.ok(!lines.some((line) => line.startsWith('Upgrading')), lines.join(' | '));
				await app.run(['tail', '-n', '1']);
				await app.idle();
				// Stamped whole: a number, not `0`, and no mark of a refold part done.
				assert.match(await foldRule(app.page), /^[1-9]\d*$/);
			},
			{ prepare: watch }
		);
	});

	// da-95avu: a file the v75 binary wrote, the time still `occur_time`, a kit's
	// SQL naming it, and another tab open through the upgrade.
	test('a file from before `at` upgrades with its times, another tab open', async () => {
		await withApp(async (app) => {
			const other = await app.newTab();
			await app.run(['occur', 'coffee']);
			await v75File(app.page);
			await app.reload();
			const status = await app.run(['db', 'migrate', 'status']);
			// Its first two lines: the schema version, then the binary's target.
			const [current, target] = status.stdout.split('\n').slice(0, 2).map((line) => line.match(/v(\d+)/)?.[1]);
			assert.ok(current !== undefined && current === target, status.stdout);
			for (const tab of [app, other]) {
				const zoned = await tab.run(['get', 'zoned::at']);
				assert.equal(zoned.stdout.trim(), '2026-10-03T13:00:00Z', zoned.stdout + zoned.stderr);
				const view = await tab.run(['view', 'oldsql']);
				assert.match(view.stdout, /hold.*2026-10-04T10:00:00/, view.stdout + view.stderr);
			}
			const check = await other.run(['sync', 'check']);
			assert.doesNotMatch(check.stdout, /sync_stale_row|sync_orphan_ops/, check.stdout);
			const names = await app.page.evaluate(async (dir) => {
				const files = await (await navigator.storage.getDirectory()).getDirectoryHandle(dir);
				const names = [];
				for await (const name of files.keys()) names.push(name);
				return names;
			}, OPFS_DIR);
			assert.ok(names.some((n) => /^datum\.db\.pre-v75-to-v\d+-/.test(n)), names.join(', '));
			// Written in the upgraded file, read in the tab that sat through it. Its chain is held
			// under another client's key, not through the account door, so it logs (da_rkohls0r).
			const tea = await app.run(['occur', 'tea', '-d', '2026-10-10', '-t', '09:00']);
			assert.equal(tea.code, 0, tea.stderr);
			assert.equal((await other.run(['get', 'tea::at'])).stdout.trim(), '2026-10-10T09:00:00Z');
		});
	});

	// da-hse93: the copy was a file in the process's memory, gone at its exit
	// while the CLI's note said it was saved.
	test('the upgrade keeps a copy of the data as it was, beside it, past a reload', async () => {
		await withApp(async (app) => {
			await app.run(['occur', 'coffee']);
			await previousSchema(app.page);
			await app.reload();
			await app.reload();
			await app.run(['tail', '-n', '1']);
			const names = await app.page.evaluate(async (dir) => {
				const files = await (await navigator.storage.getDirectory()).getDirectoryHandle(dir);
				const names = [];
				for await (const name of files.keys()) names.push(name);
				return names;
			}, OPFS_DIR);
			const kept = names.filter((name) => /^datum\.db\.pre-v54-to-v\d+-\d{8}T\d{6}Z\.bak$/.test(name));
			assert.equal(kept.length, 1, names.join(', '));
			const scratch = await mkdtemp(join(tmpdir(), 'datum-backup-'));
			try {
				const path = join(scratch, kept[0]);
				await writeFile(path, Uint8Array.from(await opfsBytes(app.page, kept[0])));
				const db = new DatabaseSync(path, { readOnly: true });
				assert.equal(db.prepare("SELECT value FROM _meta WHERE key = 'schema_version'").get().value, '54');
				assert.equal(db.prepare("SELECT COUNT(*) AS n FROM entries WHERE field = 'coffee'").get().n, 1);
				db.close();
			} finally {
				await rm(scratch, { recursive: true, force: true });
			}
		});
	});

	// da-nc8i1: a purge leaves nothing of the database, as deleting its file
	// would. Every file the worker keeps for it is read: the database, its
	// journal, and the copy an upgrade kept, which is the whole of it as it was.
	test('a purge leaves none of the data in OPFS: the file, its journal, the copy an upgrade kept', async () => {
		await withApp(async (app) => {
			// Long enough to fill more pages than the new schema takes back:
			// a page it reuses is zeroed whether or not the file is rewritten.
			const mark = 'zebra-marker-77';
			await app.run(['occur', 'coffee', `note=${mark.repeat(8000)}`]);
			await previousSchema(app.page);
			await app.reload();
			await app.run(['tail', '-n', '1']);
			const holding = () =>
				app.page.evaluate(
					([dir, mark]) =>
						navigator.locks.request('datum-cli-files', async () => {
							const files = await (await navigator.storage.getDirectory()).getDirectoryHandle(dir);
							const names = [];
							for await (const [name, file] of files.entries()) {
								const bytes = await (await file.getFile()).arrayBuffer();
								if (new TextDecoder('latin1').decode(bytes).includes(mark)) names.push(name);
							}
							return names.sort();
						}),
					[OPFS_DIR, mark]
				);
			const before = await holding();
			assert.ok(before.includes('datum.db') && before.some((name) => name.endsWith('.bak')), before.join(', '));
			const purged = await app.run(['db', 'purge', '--yes']);
			assert.equal(purged.code, 0, purged.stderr);
			assert.match(purged.stdout, /datum\.db\.pre-v54-to-v\d+-\d{8}T\d{6}Z\.bak/);
			assert.deepEqual(await holding(), []);
			assert.equal((await app.run(['count'])).stdout.trim(), '0');
		});
	});

	test('each pane shows its last output, at full brightness, until its answer lands', async () => {
		await withApp(async (app) => {
			// Through the seam, which refreshes no pane: the reload draws it.
			await app.run(['occur', 'coffee']);
			await app.reload();
			// Kept when the page is left, which a reload is.
			await watch(app.page.context());
			await app.reload();
			const kept = await app.page.evaluate(() => JSON.parse(localStorage.getItem('datum.stale.v1') ?? '{}').copies ?? {});
			assert.ok(Object.values(kept).some((html) => html.includes('coffee')), 'no pane kept the coffee');
			const marks = await marksOf(app.page);
			assert.equal(marks.stale, Object.keys(kept).length, 'a copy for every pane that kept one, drawn with the panes');
			// At full brightness: nothing dims while it waits (da-bqcdi).
			assert.equal(marks.copyShown, 1, 'the copy of the last visit is dimmed');
			// ready() has waited every copy out: none outlives its answer.
			assert.equal(await app.page.locator('[data-stale]').count(), 0);
		});
	});

	// da-qhu1g: a CLI widget asks the CLI nothing, and through `/repl` the tree
	// mounts after the boot's commands have answered, so no queue was left to
	// run dry for it. Beside another tab, because a lone one leads the sync,
	// and its read of the chain took the copy down by accident.
	test('a pane that asks the CLI nothing loses its copy on a tab opened through /repl', async () => {
		await withApp(
			async (app) => {
				// Kept when a tab is left, which a close is.
				await (await app.newTab('cli')).page.close();
				await watch(app.page.context());
				const third = await app.newTab('cli');
				assert.equal((await marksOf(third.page)).stale, 1, 'the copy was not drawn');
				// ready() has waited it out.
				assert.equal(await third.page.locator('[data-stale]').count(), 0);
			},
			{ query: 'cli' }
		);
	});

	// da-xlbte, vividn, 2026-11-30: «You shouldn't have to wait for anything to
	// use the app, it should all just happen in the background and catch up once
	// it is ready». The worker here hears nothing for LATE ms from its start, so
	// every command, the boot's own `open` first, runs only then.
	test('the bar and collect take input, and the tail\'s copy scrolls, before the CLI is ready', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				// Rows enough that the tail's box, short here, scrolls; a moment field for collect.
				for (let h = 8; h < 20; h++) await app.run(['moment', 'filler', '-y', '-t', `${h}:00`]);
				await app.run(['moment', 'coffee', '-yy']);
				// A visit that draws them, and keeps its bar and copies as it is left.
				await app.reload();
				await inWorker(late)(page.context());
				await page.context().addInitScript(keepRoots);
				const reloading = app.reload();
				// Awaited below; a failure before then is the test's, not this one's.
				reloading.catch(() => {});
				const input = page.locator('.prompt-bar input');
				const starting = () => input.evaluate((el) => el.hasAttribute('data-starting'));
				await page.locator('section.pane[data-title="tail"] [data-stale]').waitFor({ state: 'attached' });

				// The tail's copy opens at its newest rows, as the widget was, and scrolls up under the wheel.
				const box = await page.evaluate(() => {
					const scrolls = (el) => el.scrollHeight > el.clientHeight + 4 && /auto|scroll/.test(getComputedStyle(el).overflowY);
					const copy = window.__roots.find((r) => r.host.closest('section.pane[data-title="tail"]'));
					const el = [...copy.querySelectorAll('*')].find(scrolls);
					if (!el) return null;
					window.__tailCopy = el;
					window.__tailOpened = el.scrollTop;
					const r = el.getBoundingClientRect();
					return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
				});
				assert.ok(box, 'the tail\'s copy has nothing to scroll');
				assert.ok(await page.evaluate(() => window.__tailOpened > 0), 'the copy opened at its oldest rows');
				await page.mouse.move(box.x, box.y);
				await page.mouse.wheel(0, -120);
				await page.waitForFunction(() => window.__tailCopy.scrollTop < window.__tailOpened, null, { timeout: 2000 }).catch(() => {});
				assert.ok(await page.evaluate(() => window.__tailCopy.scrollTop < window.__tailOpened), 'the copy did not scroll');

				// A line typed and entered, then a collect tap.
				await input.click();
				await page.keyboard.type('moment early');
				const typed = await page.evaluate(() => Date.now());
				await page.keyboard.press('Enter');
				await page.locator('section.pane[data-title="collect"] [data-field="coffee"]').click();
				const tapped = await page.evaluate(() => Date.now());
				assert.equal(await starting(), true, 'the CLI was ready before the test acted: the hold did not hold');

				await reloading;
				const ready = await page.evaluate(() => Date.now());
				assert.ok(ready - tapped > 1000, `ready ${ready - tapped} ms after the tap: no wait to test`);
				await app.idle();
				const at = async (field) => Date.parse((await app.run(['get', `${field}::at`])).stdout.trim());
				const [early, coffee] = [await at('early'), await at('coffee')];
				// Each at its own moment, in order, and not when it ran.
				assert.ok(early >= typed - 1000 && early <= coffee, `early at ${early}, typed at ${typed}, coffee at ${coffee}`);
				assert.ok(coffee <= tapped + 1000 && coffee < ready - 1000, `coffee at ${coffee}, tapped at ${tapped}, ready at ${ready}`);
			},
			{ clock: null, viewport: { width: 1280, height: 520 } }
		);
	});
});

// da-bwbkv, vividn, 2026-12-01: «I'm a bit confused why the cached copy can't
// still operate on data or why it can't just work». A press on a pane's copy
// of the last visit, made while the CLI hears nothing, is pressed on the widget
// once it runs: on the entry it fell on, the instant it fell on, or the same
// element.
describe('a press on the last visit\'s copy', () => {
	/**
	 * Load with the CLI held back, press the copy in pane `title` where `pick`
	 * (run in the page on the copy) says, and wait for the CLI. `before`, run
	 * once the copy is up, acts first; `doctor(html)`, run in the page on each
	 * stored copy before the load reads it, returns the copy it draws. `press`
	 * presses it, a click where none is given. What `pick` returned is returned.
	 */
	async function pressCopy(app, title, pick, { before, doctor, press = (aim) => app.page.mouse.click(aim.x, aim.y) } = {}) {
		const { page } = app;
		await app.idle();
		// A visit that draws them, and keeps its copies as it is left.
		await app.reload();
		await app.idle();
		await inWorker(late)(page.context());
		await page.context().addInitScript(keepRoots);
		if (doctor)
			await page.context().addInitScript((doctor) => {
				const stored = JSON.parse(localStorage.getItem('datum.stale.v1'));
				for (const [id, html] of Object.entries(stored.copies)) stored.copies[id] = (0, eval)(doctor)(html);
				localStorage.setItem('datum.stale.v1', JSON.stringify(stored));
			}, String(doctor));
		const reloading = app.reload();
		reloading.catch(() => {});
		await page.locator(`section.pane[data-title="${title}"] [data-stale]`).first().waitFor({ state: 'attached' });
		await before?.();
		const aim = await page.evaluate(
			([title, pick]) => {
				// The copy shown: a pane's other tabs keep theirs too.
				const root = window.__roots.find((r) => r.host.closest(`section.pane[data-title="${title}"]`) && r.host.checkVisibility());
				return (0, eval)(pick)(root.querySelector('.stale-copy'));
			},
			[title, String(pick)]
		);
		assert.ok(aim, `nothing to press on ${title}'s copy`);
		await press(aim);
		assert.equal(await page.locator('.prompt-bar input').evaluate((el) => el.hasAttribute('data-starting')), true, 'the CLI was ready before the press: the hold did not hold');
		await reloading;
		return aim;
	}

	/** Where in the copy's picture of time (under `scope`) `fx` along its band falls, and the instant drawn there. */
	const onTime = (fx, scope = '') =>
		`(copy) => {
			const svg = [...copy.querySelectorAll('${scope} svg')].find((s) => s.querySelector('[data-lo]') && s.getBoundingClientRect().width > 0);
			if (!svg) return null;
			const box = svg.getBoundingClientRect();
			const view = svg.viewBox.baseVal;
			const px = (u) => box.left + ((u - view.x) * box.width) / view.width;
			const d = svg.querySelector('[data-lo]');
			const [lo, hi] = [px(Number(d.getAttribute('data-lo'))), px(Number(d.getAttribute('data-hi')))];
			const [from, to] = [Date.parse(d.getAttribute('data-from')), Date.parse(d.getAttribute('data-to'))];
			const x = Math.max(lo, box.left) + ${fx} * (Math.min(hi, box.right) - Math.max(lo, box.left));
			return { x, y: box.top + box.height * 0.8, at: from + ((x - lo) / (hi - lo)) * (to - from) };
		}`;

	const options = { clock: null, viewport: { width: 1280, height: 720 } };

	/** One finger down at `from`, drawn `by` px sideways in six steps a frame apart, held still `still` ms, and lifted. */
	async function fingerDrag(page, from, by, still = 0) {
		const cdp = await page.context().newCDPSession(page);
		const t0 = Date.now() / 1000;
		const x = (i) => from.x + (by * Math.min(i, 6)) / 6;
		const touch = (type, i) =>
			cdp.send('Input.dispatchTouchEvent', { type, touchPoints: type === 'touchEnd' ? [] : [{ id: 1, x: x(i), y: from.y }], timestamp: t0 + (i * 16 + (i > 6 ? still : 0)) / 1000 });
		try {
			await touch('touchStart', 0);
			for (let i = 1; i <= 6; i++) await touch('touchMove', i);
			await touch('touchEnd', 7);
		} finally {
			await cdp.detach();
		}
	}

	/** The nowview's window: the instant at its picture's left edge, and its scale. */
	const windowOf = (page) =>
		page.evaluate(() => {
			const svg = document.querySelector('section.pane[data-title="nowview"] svg.svg:not(.behind svg)');
			const box = svg.getBoundingClientRect();
			const view = svg.viewBox.baseVal;
			const px = (u) => box.left + ((u - view.x) * box.width) / view.width;
			const s = svg.querySelector('[data-lo]');
			const [lo, hi] = ['data-lo', 'data-hi'].map((a) => px(Number(s.getAttribute(a))));
			const [from, to] = ['data-from', 'data-to'].map((a) => Date.parse(s.getAttribute(a)));
			const left = svg.closest('.picture').getBoundingClientRect().left;
			return { from: from + ((left - lo) / (hi - lo)) * (to - from), pxPerMin: (hi - lo) / ((to - from) / 60_000), band: box };
		});

	// vividn, 2026-12-01, on #2245 live: «if you try to drag on the nowview while data is still loading in the background, it
	// switches tabs instead and gets hung up. Then after the app finally loads you can't drag at all on nowview, trying to drag
	// rescales it instead» (da-d0gwy).
	const touch = { ...options, device: { hasTouch: true } };
	const band = (copy) => {
		const r = copy.querySelector('.nowview-band')?.getBoundingClientRect();
		return r && { x: r.x + 30, y: r.y + r.height / 2 };
	};

	test('a drag on the nowview\'s copy is its pan, never the tab swipe', async () => {
		await withApp(
			async (app) => {
				const { page } = app;
				await app.run(['start', 'work', '-q']);
				const selected = () => page.locator('.root-bar [role="tab"][aria-selected="true"]').textContent();
				const was = await selected();
				await pressCopy(app, 'nowview', band, { press: (aim) => fingerDrag(page, aim, -160) });
				assert.equal(await selected(), was, 'the drag on the copy switched the root tab');
			},
			{ ...touch, home: { names: ['main', 'dayview'], active: 0 } }
		);
	});

	test('a drag on the nowview\'s copy is not pressed, and a drag once the CLI answers pans the window and does not scale it', async () => {
		await withApp(async (app) => {
			const { page } = app;
			await app.run(['start', 'work', '-q']);
			// Off the band's left end, where no instant of its window is.
			await pressCopy(app, 'nowview', band, { press: (aim) => fingerDrag(page, aim, -160) });
			await app.idle();
			// Past whatever a replay of it would take.
			await new Promise((resolve) => setTimeout(resolve, 3000));
			const before = await windowOf(page);
			await fingerDrag(page, { x: before.band.x + before.band.width / 3, y: before.band.y + before.band.height / 2 }, 120, 300);
			const after = await until(
				() => windowOf(page),
				(w) => Math.abs(w.from - before.from) > 10 * 60_000 || Math.abs(w.pxPerMin / before.pxPerMin - 1) > 0.05
			);
			assert.ok(after.from < before.from - 10 * 60_000, `the window did not pan into the past: ${new Date(before.from).toISOString()} → ${new Date(after.from).toISOString()}`);
			assert.ok(Math.abs(after.pxPerMin / before.pxPerMin - 1) < 0.05, `the window scaled: ${before.pxPerMin} → ${after.pxPerMin} px a minute`);
		}, touch);
	});

	// da-hbq03, vividn, 2026-12-01: «Can we get it so that nowview and tail can be scrolled even before the wasm cli
	// fully loads (like load in data from a cache and allow scrolling like normal?)»
	/** The nowview's copy as drawn now: the instant at its window's start, and where its picture is. */
	const copyWindow = (page) =>
		page.evaluate(() => {
			const root = window.__roots.find((r) => r.host.closest('section.pane[data-title="nowview"]') && r.host.checkVisibility());
			const svg = root?.querySelector('.nowview-band svg.svg');
			if (!svg) return null;
			const box = svg.getBoundingClientRect();
			const view = svg.viewBox.baseVal;
			const px = (u) => box.left + ((u - view.x) * box.width) / view.width;
			const s = svg.querySelector('[data-lo]');
			const [lo, hi] = ['data-lo', 'data-hi'].map((a) => px(Number(s.getAttribute(a))));
			const [from, to] = ['data-from', 'data-to'].map((a) => Date.parse(s.getAttribute(a)));
			const left = svg.closest('.picture').getBoundingClientRect().left;
			return { from: from + ((left - lo) / (hi - lo)) * (to - from), at: box.left, pxPerMin: (hi - lo) / ((to - from) / 60_000) };
		});
	/** The row at the top of the tail under its header, in the copy or the widget. */
	const topRow = (page, copy) =>
		page.evaluate((copy) => {
			const pane = document.querySelector('section.pane[data-title="tail"]');
			const root = copy ? window.__roots.find((r) => r.host.closest('section.pane[data-title="tail"]')) : pane;
			const table = root.querySelector('table:not(.probe):has(thead)');
			const head = table.querySelector('thead').getBoundingClientRect().bottom;
			return [...table.querySelectorAll('tbody tr[data-hid]')].find((tr) => tr.getBoundingClientRect().bottom > head + 1)?.dataset.hid;
		}, copy);

	for (const [screen, viewport, device] of [
		['desktop', { width: 1000, height: 800 }, undefined],
		['phone', { width: 390, height: 844 }, { hasTouch: true }]
	]) {
		const on = { clock: null, viewport, ...(device && { device }), home: { names: ['collect'], active: 0 } };

		test(`the nowview's copy pans before the CLI answers, and the window opens where it was let go (${screen})`, async () => {
			await withApp(async (app) => {
				const { page } = app;
				await app.run(['start', 'work', '-qq']);
				let [before, panned] = [null, null];
				await pressCopy(
					app,
					'nowview',
					(copy) => {
						const r = copy.querySelector('.nowview-band')?.getBoundingClientRect();
						return r && { x: r.x + r.width / 3, y: r.y + r.height / 2 };
					},
					{
						press: async (aim) => {
							before = await copyWindow(page);
							/** A drag of `by` px along the band, held still before the lift so it does not coast: where the picture was before the lift, on a mouse. */
							const drag = async (by) => {
								if (device) return void (await fingerDrag(page, aim, by, 300));
								await page.mouse.move(aim.x, aim.y);
								await page.mouse.down();
								await page.mouse.move(aim.x + by, aim.y, { steps: 6 });
								await new Promise((resolve) => setTimeout(resolve, 300));
								const held = await copyWindow(page);
								await page.mouse.up();
								return held;
							};
							// Toward the future, past now: it resists, and springs back.
							const held = await drag(-120);
							if (held) assert.ok(held.at < before.at && held.at > before.at - 48, `the copy followed a drag past now: ${held.at - before.at} px`);
							await until(() => copyWindow(page), (w) => Math.abs(w.at - before.at) < 0.5);
							// Into the past.
							await drag(120);
							panned = await copyWindow(page);
						}
					}
				);
				assert.ok(Math.abs(panned.at - before.at - 120) < 2, `the copy's picture moved ${panned.at - before.at} px for a 120 px drag`);
				assert.ok(panned.from < before.from, 'the copy did not pan into the past');
				await app.idle();
				const live = await until(
					() => windowOf(page),
					(w) => Math.abs(w.from - panned.from) < (2 / w.pxPerMin) * 60_000,
					10_000
				).catch(() => windowOf(page));
				const off = (live.from - panned.from) / 60_000;
				assert.ok(Math.abs(off) * live.pxPerMin < 2, `the live window starts ${off.toFixed(2)} min from where the copy was let go`);
			}, on);
		});

		test(`the tail's copy scrolls before the CLI answers, and the same row is at the top once it does (${screen})`, async () => {
			await withApp(async (app) => {
				const { page } = app;
				for (let i = 0; i < 48; i++) await app.run(['moment', 'filler', '-yy', '-t', `${8 + Math.floor(i / 4)}:${String((i % 4) * 15).padStart(2, '0')}`]);
				let [opened, scrolled] = [null, null];
				await pressCopy(
					app,
					'tail',
					(copy) => {
						const r = copy.getBoundingClientRect();
						return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
					},
					{
						press: async (aim) => {
							opened = await topRow(page, true);
							await page.mouse.move(aim.x, aim.y);
							await page.mouse.wheel(0, -200);
							scrolled = await until(
								() => topRow(page, true),
								(hid) => hid !== opened,
								2000
							).catch(() => opened);
						}
					}
				);
				assert.notEqual(scrolled, opened, 'the tail\'s copy did not scroll');
				await app.idle();
				const live = await until(
					() => topRow(page, false),
					(hid) => hid === scrolled,
					10_000
				).catch(() => topRow(page, false));
				assert.equal(live, scrolled, 'the live tail lost the row the copy was scrolled to');
			}, on);
		});
	}

	test('a tail row: that entry is selected, a row logged meanwhile or not', async () => {
		await withApp(async (app) => {
			const { page } = app;
			await app.run(['moment', 'coffee', '-y', '-t', '9:00']);
			await app.run(['moment', 'tea', '-y', '-t', '10:00']);
			const hid = (await app.run(['get', 'coffee::hid'])).stdout.trim();
			// A line run before the press, so the widget lists a row the copy did not.
			const typed = async () => {
				await page.locator('.prompt-bar input').click();
				await page.keyboard.type('moment later');
				await page.keyboard.press('Enter');
			};
			const aim = await pressCopy(
				app,
				'tail',
				(copy) => {
					const row = [...copy.querySelectorAll('tr[data-hid]')].find((r) => r.textContent.includes('coffee'));
					const r = row?.getBoundingClientRect();
					return r && { x: r.x + r.width / 2, y: r.y + r.height / 2, hid: row.dataset.hid };
				},
				{ before: typed }
			);
			assert.ok(hid.startsWith(aim.hid) || aim.hid.startsWith(hid), `pressed ${aim.hid}, coffee is ${hid}`);
			const tail = page.locator('section.pane[data-title="tail"]');
			await tail.locator('tr[data-hid]', { hasText: 'later' }).waitFor();
			await tail.locator('tr.selected').waitFor();
			assert.equal(await tail.locator('tr.selected').getAttribute('data-hid'), aim.hid);
		}, options);
	});

	for (const [title, fx, scope] of [['nowview', 0.4, ''], ['dayview', 0.3, '[data-days-ago="0"]']]) {
		test(`the ${title}: a selection at the instant pressed`, async () => {
			await withApp(async (app) => {
				await app.run(['start', 'work', '-q']);
				const aim = await pressCopy(app, title, onTime(fx, scope));
				const at = await until(
					() => app.page.evaluate(() => window.datum.cursor.at()?.getTime() ?? null),
					(at) => at !== null
				);
				assert.ok(Math.abs(at - aim.at) < 90_000, `selected ${new Date(at).toISOString()}, pressed at ${new Date(aim.at).toISOString()}`);
			}, options);
		});
	}

	test('the CLI: a command\'s ↶ takes it back', async () => {
		await withApp(async (app) => {
			const { page } = app;
			const input = page.locator('.prompt-bar input');
			await input.fill('moment tea');
			await input.press('Enter');
			await until(() => app.run(['get', 'tea::field']), (r) => r.code === 0);
			await pressCopy(app, 'cli', (copy) => {
				const frame = [...copy.querySelectorAll('[data-ran]')].find((f) => f.textContent.includes('moment tea'));
				const r = frame?.querySelector('button.undo')?.getBoundingClientRect();
				return r && { x: r.x + r.width / 2, y: r.y + r.height / 2 };
			});
			await until(() => app.run(['get', 'tea::field']), (r) => r.code !== 0);
		}, options);
	});

	// vremya on #2245: a press that cannot be aimed at what the reader pressed presses nothing.
	test('a list in another order: the same row\'s button, or nothing, never its neighbour\'s', async () => {
		await withApp(async (app) => {
			const input = app.page.locator('.prompt-bar input');
			for (const line of ['moment coffee', 'moment tea']) {
				await input.fill(line);
				await input.press('Enter');
				await until(() => app.run(['get', `${line.split(' ')[1]}::field`]), (r) => r.code === 0);
			}
			// The CLI's frames with no `data-ran`, as a list keyed by nothing, and the two swapped in the copy.
			const doctor = (html) => {
				if (!html.includes('moment tea')) return html;
				const t = document.createElement('template');
				t.innerHTML = html;
				const frames = [...t.content.querySelectorAll('[data-ran]')];
				for (const f of frames) f.removeAttribute('data-ran');
				const [coffee, tea] = ['moment coffee', 'moment tea'].map((c) => frames.find((f) => f.textContent.includes(c)));
				const mark = document.createComment('');
				tea.replaceWith(mark);
				coffee.replaceWith(tea);
				mark.replaceWith(coffee);
				return t.innerHTML;
			};
			await pressCopy(
				app,
				'cli',
				(copy) => {
					const frame = [...copy.querySelectorAll('.entry')].find((f) => f.textContent.includes('moment tea'));
					const r = frame?.querySelector('button.undo')?.getBoundingClientRect();
					return r && { x: r.x + r.width / 2, y: r.y + r.height / 2 };
				},
				{ doctor }
			);
			await app.idle();
			await new Promise((resolve) => setTimeout(resolve, 2000));
			assert.equal((await app.run(['get', 'coffee::field'])).code, 0, 'the neighbour\'s ↶ was pressed');
		}, options);
	});

	test('a picture whose window no longer holds the instant pressed: nothing is selected', async () => {
		await withApp(async (app) => {
			await app.run(['start', 'work', '-q']);
			// The copy's time two days back, which the widget's window does not reach.
			const doctor = (html) =>
				html.replace(/data-(from|to)="([^"]+)"/g, (all, key, at) =>
					Number.isNaN(Date.parse(at)) ? all : `data-${key}="${new Date(Date.parse(at) - 2 * 86_400_000).toISOString()}"`
				);
			await pressCopy(app, 'nowview', onTime(0.4), { doctor });
			await app.idle();
			await new Promise((resolve) => setTimeout(resolve, 2000));
			assert.equal(await app.page.evaluate(() => window.datum.cursor.at()?.toISOString() ?? null), null);
		}, options);
	});
});

// vremya on #485: «the stale cache must never crowd out the reader's own
// layout state». A store the copies have filled to the last character still
// takes the reader's draft: the cache goes first.
describe('the copies from the last visit', () => {
	test('yield the room when the reader\'s own layout state needs it', async () => {
		await withApp(async (app) => {
			const kept = await app.page.evaluate(() => {
				let size = 0;
				for (let step = 1 << 23; step >= 1; step >>= 1) {
					try {
						localStorage.setItem('datum.stale.v1', JSON.stringify({ db: 'datum', copies: { x: 'x'.repeat(size + step) } }));
						size += step;
					} catch {
						// Past the quota: a smaller step.
					}
				}
				localStorage.setItem('datum.stale.v1', JSON.stringify({ db: 'datum', copies: { x: 'x'.repeat(size) } }));
				try {
					localStorage.setItem('datum.probe', 'xx');
					return 'not full';
				} catch {
					return size;
				}
			});
			assert.equal(typeof kept, 'number', 'the store was not filled');
			// A layout edit, which `settle` writes down as the draft.
			await app.page.evaluate(() => {
				const set = (pane) => ({
					...pane,
					tabs: pane.tabs.map((t) => ({
						...t,
						content: t.content.id === 'tail-widget'
							? { ...t.content, settings: { ...t.content.settings, mine: true } }
							: t.content.children ? { ...t.content, children: t.content.children.map(set) } : t.content
					}))
				});
				window.datum.layout.apply((l) => ({ ...l, root: set(l.root) }));
			});
			const draft = await app.page.evaluate(() => localStorage.getItem('datum.layout.draft.v1.main'));
			assert.match(draft ?? '', /"mine":true/, 'the draft was not kept');
			assert.equal(await app.page.evaluate(() => localStorage.getItem('datum.stale.v1')), null, 'the cache did not yield');
		});
	});
});

/** The page's database replaced by the v75 binary's own file (`v75_chain.sql`). */
async function v75File(page) {
	const scratch = await mkdtemp(join(tmpdir(), 'datum-v75-'));
	try {
		const path = join(scratch, 'datum.db');
		const db = new DatabaseSync(path);
		db.exec(await readFile(new URL('../../crates/datum-cli/tests/fixtures/v75_chain.sql', import.meta.url), 'utf8'));
		db.close();
		await replaceDb(page, [...(await readFile(path))]);
	} finally {
		await rm(scratch, { recursive: true, force: true });
	}
}

/**
 * The page's database moved back a schema version, under the worker's own
 * lock, so the next command that opens it upgrades it: v55's own down
 * migration (`down_55_to_54_ops_held`) and its version stamp.
 */
function previousSchema(page) {
	return edited(
		page,
		`DROP INDEX IF EXISTS ops_held;
		 UPDATE _meta SET value = '54' WHERE key = 'schema_version';`
	);
}

/** The page's database with `sql` run on it, under the worker's own lock. */
async function edited(page, sql) {
	const bytes = await opfsBytes(page, 'datum.db');
	const scratch = await mkdtemp(join(tmpdir(), 'datum-schema-'));
	try {
		const path = join(scratch, 'datum.db');
		await writeFile(path, Uint8Array.from(bytes));
		const db = new DatabaseSync(path);
		db.exec(sql);
		db.close();
		await replaceDb(page, [...(await readFile(path))]);
	} finally {
		await rm(scratch, { recursive: true, force: true });
	}
}

/** The page's database's `_meta` `fold_rule`. */
async function foldRule(page) {
	const scratch = await mkdtemp(join(tmpdir(), 'datum-rule-'));
	try {
		const path = join(scratch, 'datum.db');
		await writeFile(path, Uint8Array.from(await opfsBytes(page, 'datum.db')));
		const db = new DatabaseSync(path, { readOnly: true });
		const { value } = db.prepare("SELECT value FROM _meta WHERE key = 'fold_rule'").get();
		db.close();
		return String(value);
	} finally {
		await rm(scratch, { recursive: true, force: true });
	}
}

/** Put `bytes` in the page's database file, under the worker's own lock. */
function replaceDb(page, bytes) {
	return page.evaluate(
		async ([dir, bytes]) =>
			navigator.locks.request('datum-cli-files', async () => {
				const files = await (await navigator.storage.getDirectory()).getDirectoryHandle(dir);
				const writable = await (await files.getFileHandle('datum.db')).createWritable();
				await writable.write(Uint8Array.from(bytes));
				await writable.close();
			}),
		[OPFS_DIR, bytes]
	);
}

/** A file of the worker's in OPFS, read under its lock. */
function opfsBytes(page, name) {
	return page.evaluate(
		([dir, name]) =>
			navigator.locks.request('datum-cli-files', async () => {
				const files = await (await navigator.storage.getDirectory()).getDirectoryHandle(dir);
				const file = await (await files.getFileHandle(name)).getFile();
				return [...new Uint8Array(await file.arrayBuffer())];
			}),
		[OPFS_DIR, name]
	);
}
