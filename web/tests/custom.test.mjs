// The custom widget: a pane whose command the reader types (da-wb2n).
//
// A prototype of a pane that can run any datum command, so what is tested
// is what such a pane owes the reader whatever it runs: it follows the
// database like the other panes, a command that WRITES runs once and then
// only when asked, the command survives a reload (and a blocked store costs
// only that), a drawn view is asked for at the pane's size, and a command
// that fails says so without taking the pane or its neighbours with it.
//
// Content assertions throughout — which entry the pane shows, how many
// `tea` rows are stored, the width in the SVG — never "more than before".

import test, { before, after, describe } from 'node:test';
import assert from 'node:assert/strict';
import { sharedApp, startApp, stopApp, withApp } from './support/app.mjs';
import { until } from './support/until.mjs';

before(startApp);
after(stopApp);

// ONE APP for the tests that neither reload nor resize (da-6b3dj, sharedApp
// in support/app.mjs). The pane's line is kept in `localStorage`
// (`datum.command-pane.v1`), which `solo` does not clear, so each of them
// sets its own line before it asserts anything. What reloads, blocks the
// store or opens on another screen opens an app of its own.
const shared = sharedApp();

/** The custom pane: the one with an edit affordance or an open editor. */
const PANE = 'section.pane:has(.own button.edit, .own input.command)';

/** Type `line` into the pane's editor, as a reader does. */
async function setCommand(page, line) {
	await page.locator(`${PANE} button.edit`).click();
	const input = page.locator(`${PANE} input.command`);
	await input.fill(line);
	await input.press('Enter');
	await page.locator(`${PANE} .own`, { hasText: line }).waitFor();
}

/** Wait until the pane's body matches `re`, and return its text. */
async function shows(page, re) {
	await page.waitForFunction(
		([pane, source]) => new RegExp(source).test(document.querySelector(`${pane} .body`)?.innerText ?? ''),
		[PANE, re.source]
	);
	return page.locator(`${PANE} .body`).innerText();
}

/** How many `field` rows are stored, by the CLI's own backup. */
const count = async ({ entries }, field) =>
	(await entries(500)).filter((e) => e.field === field).length;

describe('the custom pane', () => {
	test('follows the database like the other panes', async () => {
		await shared.solo(async (app) => {
			await setCommand(app.page, 'tail -n 1');
			await app.submit('occur coffee');
			assert.match(await shows(app.page, /coffee/), /coffee/);

			await app.submit('occur tea');
			const text = await shows(app.page, /tea/);
			assert.doesNotMatch(text, /coffee/, `tail -n 1 still shows coffee:\n${text}`);
		});
	});

	// vividn, 2026-11-30: «let's get rid of the dimming feature in general»
	// (da-bqcdi): what is on screen stays as it is until the new one replaces it.
	test('keeps its last output at full brightness while the next command is on its way', async () => {
		await shared.solo(async (app) => {
			const { page } = app;
			await app.submit('occur coffee');
			await setCommand(page, 'tail -n 1');
			await shows(page, /coffee/);
			// The next command's run held in the page, as a slow CLI holds it.
			await page.evaluate(() => {
				const post = (window.__post = Worker.prototype.postMessage);
				window.__held = [];
				Worker.prototype.postMessage = function (message, ...rest) {
					if (message?.argv?.[0] === 'count') return void window.__held.push([this, [message, ...rest]]);
					return post.call(this, message, ...rest);
				};
			});
			try {
				await setCommand(page, 'count');
				await page.waitForFunction(() => window.__held.length > 0);
				const opacity = await page.locator(`${PANE} .body pre`).evaluate((el) => {
					let o = 1;
					for (; el; el = el.parentElement) o *= Number(getComputedStyle(el).opacity);
					return o;
				});
				assert.match(await page.locator(`${PANE} .body`).innerText(), /coffee/, 'the last output went before the next landed');
				assert.equal(opacity, 1, 'the last output is dimmed while the next is on its way');
			} finally {
				await page.evaluate(() => {
					Worker.prototype.postMessage = window.__post;
					for (const [worker, args] of window.__held.splice(0)) window.__post.apply(worker, args);
				});
			}
			assert.match(await shows(page, /^\s*\d+\s*$/), /\d/);
		});
	});

	test('runs a command that writes once, then only on ▶', async () => {
		await shared.solo(async (app) => {
			await setCommand(app.page, 'occur tea');
			await app.page.locator(`${PANE} button.play`).waitFor();
			assert.equal(await app.page.locator(`${PANE} .body p.quiet button.play`).count(), 1, 'the notice that it writes holds its ▶');
			assert.equal(await count(app, 'tea'), 1);

			// An epoch bump. By the time the tail table shows the coffee the
			// panes have all been told; any run the custom pane started on
			// it is ahead of the count in the worker's queue.
			await app.submit('occur coffee');
			await app.page.locator('section.pane td', { hasText: 'coffee' }).first().waitFor();
			assert.equal(await count(app, 'tea'), 1, 'the pane ran `occur tea` again on an epoch');

			// A second on: the clock is held, and a second `tea` at the same
			// instant would be the first one again.
			await app.clock.forward(1000);
			await app.page.locator(`${PANE} button.play`).click();
			await until(() => count(app, 'tea'), (n) => n === 2);
		});
	});

	// da-f5pg2: on a stale `_LAST` the pane's first run of `retime` stops at
	// the CLI's question, which a refresh cannot answer — so the pane goes on
	// ▶, and ▶ asks it in the page's confirm.
	test('a command that stops to ask goes on ▶, and ▶ asks in a confirm', async () => {
		await shared.solo(async (app) => {
			await app.submit('occur coffee');
			const coffee = async () => JSON.stringify((await app.entries(500)).filter((e) => e.field === 'coffee'));
			const before = await coffee();
			await app.clock.forward(16 * 60 * 1000);

			await setCommand(app.page, 'retime -t +5');
			await app.page.locator(`${PANE} button.play`).waitFor();
			assert.equal(await coffee(), before, 'the unanswered run retimed nothing');

			await app.page.locator(`${PANE} button.play`).click();
			const dialog = app.page.locator('dialog.confirm');
			await dialog.waitFor();
			assert.match(await dialog.locator('p').innerText(), /coffee/, 'the question shows the entry it would retime');
			await dialog.getByRole('button', { name: 'retime', exact: true }).click();
			await until(coffee, (now) => now !== before);
		});
	});

	// The pane learns a command writes by running it (da-v36y). The command
	// survives a reload, so the knowledge must too: a mount that learns it
	// again writes once more. Counted in the database, since the pane's text
	// is redrawn either way, and over two reloads, since one cannot tell
	// "once more" from "once per mount".
	test('does not run a restored command that writes again on a reload', async () => {
		await withApp(async (app) => {
			assert.equal(await count(app, 'kettle'), 0);
			await setCommand(app.page, 'occur kettle');
			await app.page.locator(`${PANE} button.play`).waitFor();
			assert.equal(await count(app, 'kettle'), 1);

			for (const reload of [1, 2]) {
				await app.reload();
				await app.idle();
				await app.page.locator(`${PANE} button.play`).waitFor();
				assert.equal(await count(app, 'kettle'), 1, `reload ${reload} ran \`occur kettle\` again`);
			}

			// Escape still leaves the command be, and still unrun.
			await app.page.locator(`${PANE} button.edit`).click();
			await app.page.locator(`${PANE} input.command`).press('Escape');
			await app.page.locator(`${PANE} .own`, { hasText: 'occur kettle' }).waitFor();
			await app.idle();
			assert.equal(await count(app, 'kettle'), 1);
		});
	});

	test('keeps its command across a reload', async () => {
		await withApp(async (app) => {
			await setCommand(app.page, 'tail -n 1');
			await app.submit('occur coffee');
			await shows(app.page, /coffee/);

			await app.reload();
			await app.page.locator(`${PANE} .own`, { hasText: 'tail -n 1' }).waitFor();
			assert.match(await shows(app.page, /coffee/), /coffee/);
		});
	});

	// The kind was `command` until da-zqop renamed it `custom`; the pane's
	// own key was not renamed with it, because a line a reader saved under
	// the old build has to come back under the new one. The key is asserted
	// by name so that renaming it later is a deliberate act.
	test('keeps its line under the key that predates the name', async () => {
		await withApp(async (app) => {
			await setCommand(app.page, 'tail -n 1');
			assert.equal(
				await app.page.evaluate(() => localStorage.getItem('datum.command-pane.v1')),
				'tail -n 1'
			);

			// Written by a build that called the widget `command`, read by this one.
			await app.page.evaluate(() => localStorage.setItem('datum.command-pane.v1', 'tail -n 2'));
			await app.reload();
			await app.page.locator(`${PANE} .own`, { hasText: 'tail -n 2' }).waitFor();
		});
	});

	test('works for the visit when the store is blocked', async () => {
		await withApp(
			async (app) => {
				const logged = [];
				app.page.on('console', (m) => m.type() === 'error' && logged.push(m.text()));

				// Nothing remembers a visit, so each load is a first one, on
				// `welcome` (da-u7vz8): the pane is a tab away.
				await app.toCollect();
				await setCommand(app.page, 'tail -n 1');
				await app.submit('occur coffee');
				await shows(app.page, /coffee/);

				await app.reload();
				await app.toCollect();
				await app.page.locator(`${PANE} .own`, { hasText: 'custom' }).waitFor();
				await app.page.locator(`${PANE} .body p.quiet`).waitFor(); // its empty state: nothing remembered, nothing broken
				assert.deepEqual(app.errors, [], `the blocked store threw at the page: ${app.errors[0]}`);
				assert.deepEqual(logged, [], `the blocked store logged an error: ${logged[0]}`);
			},
			{
				prepare: (context) =>
					context.addInitScript(() => {
						Object.defineProperty(window, 'localStorage', {
							configurable: true,
							get() {
								throw new DOMException('storage is blocked', 'SecurityError');
							}
						});
					})
			}
		);
	});

	test('draws dayview at its own width, and again when the window changes', async () => {
		await withApp(
			async (app) => {
				/** The SVG's authored width against the pane's content box. */
				const widths = () =>
					app.page.evaluate((pane) => {
						const body = document.querySelector(`${pane} .body`);
						const style = getComputedStyle(body);
						const src = body.querySelector('svg.svg')?.outerHTML ?? '';
						return {
							svg: Number(src.match(/<svg[^>]*\swidth="([\d.]+)"/)?.[1]),
							// From the box's own fractional width, as the pane floors it: `clientWidth` rounds, and the rail beside
							// the page (da_ny50xf4t) leaves the pane a fraction wide.
							box: Math.floor(
								body.getBoundingClientRect().width -
									['borderLeftWidth', 'borderRightWidth', 'paddingLeft', 'paddingRight'].reduce((sum, k) => sum + parseFloat(style[k]), 0) -
									(body.offsetWidth - body.clientWidth - parseFloat(style.borderLeftWidth) - parseFloat(style.borderRightWidth))
							)
						};
					}, PANE);
				const drawnAt = (box) =>
					app.page.waitForFunction(
						([pane, box]) =>
							(document.querySelector(`${pane} svg.svg`)?.outerHTML ?? '').includes(`width="${box}"`),
						[PANE, box]
					);

				await setCommand(app.page, 'dayview');
				await app.page.locator(`${PANE} svg.svg`).waitFor();
				let { box } = await widths();
				await drawnAt(box);
				const wide = await widths();
				assert.equal(wide.svg, wide.box, `dayview drew ${wide.svg}px into a ${wide.box}px pane`);
				assert.ok(wide.svg < 2000, 'the pane took datum’s 2000px default');

				await app.page.setViewportSize({ width: 800, height: 600 });
				await app.page.waitForFunction(
					([pane, was]) => {
						const body = document.querySelector(`${pane} .body`);
						return body.clientWidth < was;
					},
					[PANE, wide.box]
				);
				({ box } = await widths());
				await drawnAt(box);
				const narrow = await widths();
				assert.equal(narrow.svg, narrow.box, `dayview kept ${narrow.svg}px in a ${narrow.box}px pane`);
				assert.ok(narrow.svg < wide.svg);
			},
			{ viewport: { width: 1280, height: 900 } }
		);
	});

	test('shows a failing command’s own error and stays editable', async () => {
		await shared.solo(async (app) => {
			const said = await app.run(['foo']);
			assert.notEqual(said.code, 0, `datum foo succeeded: ${said.stdout}`);
			const first = said.stderr.replace(/\x1b\[[0-9;]*m/g, '').split('\n')[0];

			await setCommand(app.page, 'foo');
			await app.page.locator(`${PANE} pre.error`).waitFor();
			assert.ok(
				(await app.page.locator(`${PANE} pre.error`).innerText()).includes(first),
				`the pane did not show the CLI's own error: ${first}`
			);

			// The neighbours never saw it, and still follow the database.
			await app.submit('occur coffee');
			await app.page.locator('section.pane td', { hasText: 'coffee' }).first().waitFor();
			assert.equal(await app.page.locator('section.pane pre.error').count(), 1);
			await app.page
				.locator('section.pane[data-title="nowview"]')
				.locator('svg.svg')
				.waitFor();

			// And the pane is still a pane: its command can be changed.
			await setCommand(app.page, 'tail -n 1');
			await app.page.locator(`${PANE} pre.error`).waitFor({ state: 'detached' });
			await shows(app.page, /coffee/);
		});
	});
});
